//! One bounded, non-destructive memory-correction module.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::future::Future;
use std::pin::Pin;

use engram_core::claim::{
    AuthorityReceipt, Claim, ClaimProposition, ClaimProvenance, ClaimStatus, ExactTimestamp,
    NewClaim, Predicate, Proposer, ProposerVersion, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    ClaimRelationKind, EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey,
    EvidenceRelationKind, NewClaimEvidenceRelation, NewClaimRelation,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, ScopeValue};
use engram_core::event::{correction_schema_registration, SchemaAdmission};
use engram_core::proto::{
    scalar_value, CorrectMemoryRequest, PrivacyClass as ProtoPrivacyClass, Scope, TimeInterval,
};
use prost::Message;
use uuid::Uuid;

use crate::claims::{ClaimStoreContext, ClaimStoreError};

pub(crate) mod image;
mod postgres;

pub use postgres::CorrectionStore;

const CORRECTION_PROPOSER_VERSION: &str = "engram-hub/correction-candidate-v1";

/// Stable failures at the correction seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CorrectionError {
    InvalidEvent,
    InvalidRequest,
    AuthorityUnavailable,
    Unauthorized,
    NotFound,
    Conflict,
    Database,
    InvalidStoredState,
}

impl Display for CorrectionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidEvent => "correction Event is invalid",
            Self::InvalidRequest => "correction request is invalid",
            Self::AuthorityUnavailable => "correction authority is unavailable",
            Self::Unauthorized => "correction is not authorized",
            Self::NotFound => "correction prerequisite was not found",
            Self::Conflict => "correction conflicts with immutable history",
            Self::Database => "correction database operation failed",
            Self::InvalidStoredState => "correction durable state is invalid",
        })
    }
}

impl Error for CorrectionError {}

impl From<ClaimStoreError> for CorrectionError {
    fn from(value: ClaimStoreError) -> Self {
        match value {
            ClaimStoreError::InvalidContext | ClaimStoreError::InvalidRequest => {
                Self::InvalidRequest
            }
            ClaimStoreError::LocalDatabaseRequired | ClaimStoreError::Database => Self::Database,
            ClaimStoreError::NotFound => Self::NotFound,
            ClaimStoreError::Conflict => Self::Conflict,
            ClaimStoreError::InvalidStoredState => Self::InvalidStoredState,
        }
    }
}

/// Current Authority evaluation input. Caller assertions never construct a grant.
pub struct CorrectionAuthorizationInput<'a> {
    candidate: &'a CorrectionCandidate,
    target: Option<&'a Claim>,
    stage: CorrectionAuthorizationStage,
    transaction: Option<&'a tokio_postgres::Transaction<'a>>,
}

impl<'a> CorrectionAuthorizationInput<'a> {
    pub(crate) const fn new(
        candidate: &'a CorrectionCandidate,
        target: Option<&'a Claim>,
        stage: CorrectionAuthorizationStage,
    ) -> Self {
        Self {
            candidate,
            target,
            stage,
            transaction: None,
        }
    }

    fn in_transaction(
        candidate: &'a CorrectionCandidate,
        target: Option<&'a Claim>,
        transaction: &'a tokio_postgres::Transaction<'a>,
    ) -> Self {
        let stage = if target.is_some() {
            CorrectionAuthorizationStage::CorrectTarget
        } else {
            CorrectionAuthorizationStage::TargetDiscovery
        };
        Self {
            candidate,
            target,
            stage,
            transaction: Some(transaction),
        }
    }

    /// The scoped write transaction, when checking durable authority.
    #[must_use]
    pub const fn transaction(&self) -> Option<&'a tokio_postgres::Transaction<'a>> {
        self.transaction
    }

    #[must_use]
    pub const fn subject(&self) -> EntityId {
        self.candidate.subject
    }

    #[must_use]
    pub const fn target_claim_id(&self) -> ClaimId {
        self.candidate.target_claim_id()
    }

    #[must_use]
    pub const fn event_content_hash(&self) -> &[u8; 32] {
        self.candidate.event_content_hash()
    }

    #[must_use]
    pub const fn context(&self) -> &ClaimStoreContext {
        self.candidate.context()
    }

    #[must_use]
    pub const fn target(&self) -> Option<&Claim> {
        self.target
    }

    /// Whether Authority is gating target discovery or the exact correction.
    #[must_use]
    pub const fn stage(&self) -> CorrectionAuthorizationStage {
        self.stage
    }

    #[must_use]
    pub const fn corrected_owner(&self) -> EntityId {
        self.candidate.corrected_owner()
    }

    #[must_use]
    pub const fn valid_time(&self) -> WorldValidInterval {
        self.candidate.valid_time()
    }
}

/// The two current-Authority decisions required around protected target lookup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CorrectionAuthorizationStage {
    /// Grants permission to learn whether the scoped target exists.
    TargetDiscovery,
    /// Grants the exact correction after the target is known.
    CorrectTarget,
}

impl Debug for CorrectionAuthorizationInput<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CorrectionAuthorizationInput([REDACTED])")
    }
}

/// Boxed current-Authority result so production adapters may perform I/O.
pub type CorrectionAuthorizationFuture<'a> =
    Pin<Box<dyn Future<Output = Result<AuthorityReceipt, CorrectionError>> + Send + 'a>>;

/// Current, scoped correction-Authority seam.
pub trait CorrectionAuthorizationPolicy: Send + Sync {
    fn authorize<'a>(
        &'a self,
        input: CorrectionAuthorizationInput<'a>,
    ) -> CorrectionAuthorizationFuture<'a>;
}

/// Production default until an accepted current-Authority adapter exists.
#[derive(Clone, Copy, Debug, Default)]
pub struct DenyAllCorrectionAuthorizationPolicy;

impl CorrectionAuthorizationPolicy for DenyAllCorrectionAuthorizationPolicy {
    fn authorize<'a>(
        &'a self,
        _input: CorrectionAuthorizationInput<'a>,
    ) -> CorrectionAuthorizationFuture<'a> {
        Box::pin(async { Err(CorrectionError::AuthorityUnavailable) })
    }
}

/// Exact affected projection key emitted only after canonical commit.
#[derive(Clone)]
pub struct CorrectionProjectionRequest {
    context: ClaimStoreContext,
    subject: EntityId,
    scope: engram_core::claim::ClaimScope,
    target_claim_id: ClaimId,
    new_claim_id: ClaimId,
    corrects_edge_id: EdgeId,
    corrected_valid_time: WorldValidInterval,
}

impl CorrectionProjectionRequest {
    pub(crate) fn new(candidate: &CorrectionCandidate, target: &Claim) -> Self {
        Self {
            context: candidate.context.clone(),
            subject: target.proposition().subject(),
            scope: target.scope().clone(),
            target_claim_id: target.claim_id(),
            new_claim_id: candidate.ids.new_claim_id,
            corrects_edge_id: candidate.ids.corrects_edge_id,
            corrected_valid_time: candidate.valid_time,
        }
    }

    #[must_use]
    pub const fn context(&self) -> &ClaimStoreContext {
        &self.context
    }

    #[must_use]
    pub const fn subject(&self) -> EntityId {
        self.subject
    }

    #[must_use]
    pub const fn scope(&self) -> &engram_core::claim::ClaimScope {
        &self.scope
    }

    #[must_use]
    pub const fn target_claim_id(&self) -> ClaimId {
        self.target_claim_id
    }

    #[must_use]
    pub const fn new_claim_id(&self) -> ClaimId {
        self.new_claim_id
    }

    #[must_use]
    pub const fn corrects_edge_id(&self) -> EdgeId {
        self.corrects_edge_id
    }

    #[must_use]
    pub const fn corrected_valid_time(&self) -> WorldValidInterval {
        self.corrected_valid_time
    }
}

impl Debug for CorrectionProjectionRequest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CorrectionProjectionRequest([REDACTED])")
    }
}

/// Post-commit projection state reported to the correction caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CorrectionProjectionStatus {
    Projected,
    AcceptedPendingProjection,
}

pub type CorrectionProjectionFuture<'a> =
    Pin<Box<dyn Future<Output = Result<CorrectionProjectionStatus, CorrectionError>> + Send + 'a>>;

/// Post-commit adapter seam; failure preserves canonical correction history.
///
/// Implementations may return [`CorrectionProjectionStatus::Projected`] only
/// after a durable current read proves the corrected value, new Claim, and
/// exact `CORRECTS` lineage. Missing inputs or an unproven postcondition must
/// return `AcceptedPendingProjection` or an error.
pub trait CorrectionProjector: Send {
    fn project(&mut self, request: CorrectionProjectionRequest) -> CorrectionProjectionFuture<'_>;
}

/// Explicit no-projector adapter used until trusted validator loading is wired.
#[derive(Clone, Copy, Debug, Default)]
pub struct PendingCorrectionProjector;

impl CorrectionProjector for PendingCorrectionProjector {
    fn project(&mut self, _request: CorrectionProjectionRequest) -> CorrectionProjectionFuture<'_> {
        Box::pin(async { Ok(CorrectionProjectionStatus::AcceptedPendingProjection) })
    }
}

/// Whether this invocation created canonical history or matched an exact retry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CorrectionCanonicalStatus {
    Accepted,
    Duplicate,
}

/// Redacted durable correction result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CorrectionReceipt {
    correction_event_id: EventId,
    new_claim_id: ClaimId,
    target_claim_id: ClaimId,
    corrects_edge_id: EdgeId,
    canonical_status: CorrectionCanonicalStatus,
    projection_status: CorrectionProjectionStatus,
}

impl CorrectionReceipt {
    pub(crate) const fn new(
        candidate: &CorrectionCandidate,
        canonical_status: CorrectionCanonicalStatus,
        projection_status: CorrectionProjectionStatus,
    ) -> Self {
        Self {
            correction_event_id: candidate.correction_event_id,
            new_claim_id: candidate.ids.new_claim_id,
            target_claim_id: candidate.target_claim_id,
            corrects_edge_id: candidate.ids.corrects_edge_id,
            canonical_status,
            projection_status,
        }
    }

    #[must_use]
    pub const fn correction_event_id(self) -> EventId {
        self.correction_event_id
    }

    #[must_use]
    pub const fn new_claim_id(self) -> ClaimId {
        self.new_claim_id
    }

    #[must_use]
    pub const fn target_claim_id(self) -> ClaimId {
        self.target_claim_id
    }

    #[must_use]
    pub const fn corrects_edge_id(self) -> EdgeId {
        self.corrects_edge_id
    }

    #[must_use]
    pub const fn canonical_status(self) -> CorrectionCanonicalStatus {
        self.canonical_status
    }

    #[must_use]
    pub const fn projection_status(self) -> CorrectionProjectionStatus {
        self.projection_status
    }
}

/// Exact optional Evidence relation identity retained across retries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CorrectionEvidence {
    edge_id: EdgeId,
    reference: EventEvidenceReferenceKey,
}

impl CorrectionEvidence {
    #[must_use]
    pub const fn new(edge_id: EdgeId, reference: EventEvidenceReferenceKey) -> Self {
        Self { edge_id, reference }
    }

    #[must_use]
    pub const fn edge_id(self) -> EdgeId {
        self.edge_id
    }

    #[must_use]
    pub const fn reference(self) -> EventEvidenceReferenceKey {
        self.reference
    }
}

/// Caller-selected immutable identities absent from the current Draft request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CorrectionIds {
    new_claim_id: ClaimId,
    corrects_edge_id: EdgeId,
    evidence: Option<CorrectionEvidence>,
}

impl CorrectionIds {
    /// Retains complete retry identities and rejects duplicate Edge IDs.
    ///
    /// # Errors
    ///
    /// Returns [`CorrectionError::InvalidRequest`] when the correction and
    /// optional Evidence relation reuse one Edge identity.
    pub fn new(
        new_claim_id: ClaimId,
        corrects_edge_id: EdgeId,
        evidence: Option<CorrectionEvidence>,
    ) -> Result<Self, CorrectionError> {
        if evidence.is_some_and(|value| value.edge_id == corrects_edge_id) {
            return Err(CorrectionError::InvalidRequest);
        }
        Ok(Self {
            new_claim_id,
            corrects_edge_id,
            evidence,
        })
    }

    #[must_use]
    pub const fn new_claim_id(self) -> ClaimId {
        self.new_claim_id
    }

    #[must_use]
    pub const fn corrects_edge_id(self) -> EdgeId {
        self.corrects_edge_id
    }

    #[must_use]
    pub const fn evidence(self) -> Option<CorrectionEvidence> {
        self.evidence
    }
}

/// Schema-valid but not yet integrity/source/Authority-admitted correction.
pub struct CorrectionCandidate {
    context: ClaimStoreContext,
    exact_event_wire: Box<[u8]>,
    correction_event_id: EventId,
    event_content_hash: [u8; 32],
    trace_id: Option<[u8; 16]>,
    target_claim_id: ClaimId,
    subject: EntityId,
    corrected_owner: EntityId,
    valid_time: WorldValidInterval,
    requested_scope: Scope,
    rationale: String,
    ids: CorrectionIds,
}

impl CorrectionCandidate {
    /// Decodes the exact Event through the registered correction schema and
    /// binds every duplicated identity/Scope assertion before database access.
    ///
    /// This stage is schema validation only. Integrity, source policy, current
    /// Authority, and durable admission remain later fail-closed stages.
    ///
    /// # Errors
    ///
    /// Rejects malformed Event/payload bytes, mismatched Actor or Scope facts,
    /// invalid typed identities, or an unsupported correction profile.
    pub fn decode(
        exact_event_wire: Vec<u8>,
        actor_id: ActorId,
        ids: CorrectionIds,
    ) -> Result<Self, CorrectionError> {
        let registrations = [correction_schema_registration()];
        let admission =
            SchemaAdmission::new(&registrations).map_err(|_| CorrectionError::InvalidEvent)?;
        let validated = admission
            .decode(&exact_event_wire)
            .map_err(|_| CorrectionError::InvalidEvent)?;
        let event = validated.event();
        let payload = CorrectMemoryRequest::decode(
            event
                .payload
                .as_ref()
                .ok_or(CorrectionError::InvalidEvent)?
                .value
                .as_slice(),
        )
        .map_err(|_| CorrectionError::InvalidEvent)?;
        let request_context = payload
            .context
            .as_ref()
            .ok_or(CorrectionError::InvalidRequest)?;
        let requested_scope = payload
            .scope
            .clone()
            .ok_or(CorrectionError::InvalidRequest)?;
        let actor_uuid = Uuid::from_bytes(actor_id.into_bytes());
        let tenant_id = uuid_v7(&request_context.tenant_id)?;
        let site_id = uuid_v7(&request_context.site_id)?;
        if event.tenant_id.as_slice() != tenant_id.as_bytes()
            || event.site_id.as_slice() != site_id.as_bytes()
            || event.source_actor_id.as_slice() != actor_uuid.as_bytes()
            || request_context.principal_id.as_slice() != actor_uuid.as_bytes()
            || !request_context.on_behalf_of_id.is_empty()
            || request_context.trace_id != event.trace_id
        {
            return Err(CorrectionError::InvalidRequest);
        }
        let context = ClaimStoreContext::new(
            tenant_id,
            site_id,
            actor_uuid,
            request_context.purpose.clone(),
        )?;
        let correction = payload
            .correction
            .as_ref()
            .ok_or(CorrectionError::InvalidRequest)?;
        let corrected_owner = match correction
            .corrected_value
            .as_ref()
            .and_then(|value| value.value.as_ref())
        {
            Some(scalar_value::Value::EntityId(value)) => entity_id(value)?,
            _ => return Err(CorrectionError::InvalidRequest),
        };
        let correction_event_id = event_id(&event.event_id)?;
        let target_claim_id = claim_id(
            payload
                .target_claim_ids
                .first()
                .ok_or(CorrectionError::InvalidRequest)?,
        )?;
        let subject = entity_id(&correction.subject_entity_id)?;
        let valid_time = world_valid_interval(
            payload
                .valid_time
                .as_ref()
                .ok_or(CorrectionError::InvalidRequest)?,
        )?;
        let event_content_hash = event
            .content_hash
            .as_slice()
            .try_into()
            .map_err(|_| CorrectionError::InvalidEvent)?;
        let trace_id = if event.trace_id.is_empty() {
            None
        } else {
            Some(
                event
                    .trace_id
                    .as_slice()
                    .try_into()
                    .map_err(|_| CorrectionError::InvalidEvent)?,
            )
        };
        Ok(Self {
            context,
            exact_event_wire: exact_event_wire.into_boxed_slice(),
            correction_event_id,
            event_content_hash,
            trace_id,
            target_claim_id,
            subject,
            corrected_owner,
            valid_time,
            requested_scope,
            rationale: payload.reason,
            ids,
        })
    }

    #[must_use]
    pub const fn context(&self) -> &ClaimStoreContext {
        &self.context
    }

    #[must_use]
    pub fn exact_event_wire(&self) -> &[u8] {
        &self.exact_event_wire
    }

    #[must_use]
    pub const fn correction_event_id(&self) -> EventId {
        self.correction_event_id
    }

    #[must_use]
    pub const fn event_content_hash(&self) -> &[u8; 32] {
        &self.event_content_hash
    }

    #[must_use]
    pub const fn trace_id(&self) -> Option<&[u8; 16]> {
        self.trace_id.as_ref()
    }

    #[must_use]
    pub const fn target_claim_id(&self) -> ClaimId {
        self.target_claim_id
    }

    #[must_use]
    pub const fn corrected_owner(&self) -> EntityId {
        self.corrected_owner
    }

    #[must_use]
    pub const fn valid_time(&self) -> WorldValidInterval {
        self.valid_time
    }

    #[must_use]
    pub fn rationale(&self) -> &str {
        &self.rationale
    }

    #[must_use]
    pub const fn ids(&self) -> CorrectionIds {
        self.ids
    }

    /// Evaluates current correction Authority and only then derives immutable
    /// append content. A historical receipt cannot bypass this seam.
    ///
    /// # Errors
    ///
    /// Returns the authorization failure unchanged, or rejects an invalid
    /// target/correction pairing before any append content is returned.
    pub async fn authorize_and_prepare<A>(
        &self,
        target: &Claim,
        authorization: &A,
    ) -> Result<PreparedCorrection, CorrectionError>
    where
        A: CorrectionAuthorizationPolicy,
    {
        let receipt = self.authorize_target(target, authorization).await?;
        self.prepare(target, receipt)
    }

    /// Requires a target-blind current-Authority grant before protected lookup.
    ///
    /// A successful result grants disclosure of target existence only. It is
    /// discarded and cannot authorize the later correction write.
    ///
    /// # Errors
    ///
    /// Returns the current policy's unavailable or denied result unchanged.
    pub async fn authorize_target_discovery<A>(
        &self,
        authorization: &A,
    ) -> Result<(), CorrectionError>
    where
        A: CorrectionAuthorizationPolicy,
    {
        authorization
            .authorize(CorrectionAuthorizationInput::new(
                self,
                None,
                CorrectionAuthorizationStage::TargetDiscovery,
            ))
            .await
            .map(drop)
    }

    async fn authorize_target<A>(
        &self,
        target: &Claim,
        authorization: &A,
    ) -> Result<AuthorityReceipt, CorrectionError>
    where
        A: CorrectionAuthorizationPolicy,
    {
        authorization
            .authorize(CorrectionAuthorizationInput::new(
                self,
                Some(target),
                CorrectionAuthorizationStage::CorrectTarget,
            ))
            .await
    }

    /// Derives immutable Claim and lineage append content from one exact target.
    ///
    /// # Errors
    ///
    /// Rejects any target-ID, axis, Scope, value-shape, unchanged-value, or
    /// retry-identity mismatch. The target is borrowed and never mutated.
    fn prepare(
        &self,
        target: &Claim,
        authorization_receipt: AuthorityReceipt,
    ) -> Result<PreparedCorrection, CorrectionError> {
        let proposition = target.proposition();
        if target.claim_id() != self.target_claim_id
            || self.ids.new_claim_id == target.claim_id()
            || proposition.subject() != self.subject
            || proposition.predicate().as_str() != "owned_by"
            || proposition.unit().is_some()
            || !intervals_overlap(self.valid_time, target.valid_time())
            || !scope_matches(&self.requested_scope, target.scope())
            || Uuid::from_bytes(target.scope().tenant_id().into_bytes()) != self.context.tenant_id()
            || Uuid::from_bytes(target.scope().site_id().into_bytes()) != self.context.site_id()
            || target.scope().purpose().as_str() != self.context.purpose()
        {
            return Err(CorrectionError::InvalidRequest);
        }
        let previous_owner = match proposition.value() {
            engram_core::claim::ScalarValue::Entity(value) => *value,
            _ => return Err(CorrectionError::InvalidRequest),
        };
        if previous_owner == self.corrected_owner {
            return Err(CorrectionError::InvalidRequest);
        }

        let provenance = ClaimProvenance::new(
            self.correction_event_id,
            ActorId::from_bytes(*self.context.actor_id().as_bytes())
                .map_err(|_| CorrectionError::InvalidRequest)?,
            Proposer::Human(
                ProposerVersion::new(CORRECTION_PROPOSER_VERSION)
                    .map_err(|_| CorrectionError::InvalidRequest)?,
            ),
        );
        let metadata = StructuredValue::empty();
        let claim = NewClaim::new(
            self.ids.new_claim_id,
            ClaimProposition::new(
                self.subject,
                Predicate::new("owned_by").map_err(|_| CorrectionError::InvalidRequest)?,
                engram_core::claim::ScalarValue::Entity(self.corrected_owner),
                None,
            ),
            self.valid_time,
            provenance.clone(),
            target.scope().clone(),
            target.embodiment_constraints().clone(),
            Some(authorization_receipt),
            target.initial_confidence(),
            ClaimStatus::Proposed,
            metadata.clone(),
        )
        .map_err(|_| CorrectionError::InvalidRequest)?;
        let edge_scope = EdgeScope::new(
            target.scope().tenant_id(),
            target.scope().site_id(),
            target.scope().purpose().clone(),
        );
        let edge_provenance = EdgeProvenance::new(provenance, Some(authorization_receipt));
        let relation = NewClaimRelation::new(
            self.ids.corrects_edge_id,
            self.ids.new_claim_id,
            target.claim_id(),
            ClaimRelationKind::Corrects,
            edge_provenance.clone(),
            edge_scope.clone(),
            metadata.clone(),
        )
        .map_err(|_| CorrectionError::InvalidRequest)?;
        let evidence_relation = self.ids.evidence.map(|evidence| {
            NewClaimEvidenceRelation::new(
                evidence.edge_id,
                self.ids.new_claim_id,
                evidence.reference,
                EvidenceRelationKind::Supports,
                edge_provenance,
                edge_scope,
                metadata,
            )
        });
        Ok(PreparedCorrection {
            claim,
            relation,
            evidence_relation,
        })
    }
}

impl Debug for CorrectionCandidate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CorrectionCandidate")
            .field("context", &"[REDACTED]")
            .field("exact_event_wire", &"[REDACTED]")
            .field("correction_event_id", &"[REDACTED]")
            .field("event_content_hash", &"[REDACTED]")
            .field("trace_id", &"[REDACTED]")
            .field("target_claim_id", &"[REDACTED]")
            .field("subject", &"[REDACTED]")
            .field("corrected_owner", &"[REDACTED]")
            .field("valid_time", &"[REDACTED]")
            .field("requested_scope", &"[REDACTED]")
            .field("rationale", &"[REDACTED]")
            .field("ids", &"[REDACTED]")
            .finish()
    }
}

/// Fully derived immutable append content after current authorization.
pub struct PreparedCorrection {
    claim: NewClaim,
    relation: NewClaimRelation,
    evidence_relation: Option<NewClaimEvidenceRelation>,
}

impl PreparedCorrection {
    #[must_use]
    pub const fn claim(&self) -> &NewClaim {
        &self.claim
    }

    #[must_use]
    pub const fn relation(&self) -> &NewClaimRelation {
        &self.relation
    }

    #[must_use]
    pub const fn evidence_relation(&self) -> Option<&NewClaimEvidenceRelation> {
        self.evidence_relation.as_ref()
    }
}

impl Debug for PreparedCorrection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("PreparedCorrection([REDACTED])")
    }
}

fn scope_matches(requested: &Scope, target: &engram_core::claim::ClaimScope) -> bool {
    let dimensions = target.dimensions();
    requested.tenant_id.as_slice() == target.tenant_id().as_bytes()
        && requested.site_id.as_slice() == target.site_id().as_bytes()
        && optional_scope_matches(&requested.organization_id, dimensions.organization_id())
        && optional_scope_matches(&requested.household_id, dimensions.household_id())
        && optional_scope_matches(&requested.user_id, dimensions.user_id())
        && optional_scope_matches(&requested.robot_id, dimensions.robot_id())
        && optional_scope_matches(&requested.task_id, dimensions.task_id())
        && requested.purpose == target.purpose().as_str()
        && scope_valid_time_matches(requested.valid_time.as_ref(), target.valid_time())
        && requested
            .visibility_groups
            .iter()
            .map(String::as_str)
            .eq(target.visibility_groups().map(ScopeValue::as_str))
        && privacy_matches(requested.privacy_class, target.privacy())
}

fn scope_valid_time_matches(
    requested: Option<&TimeInterval>,
    target: Option<WorldValidInterval>,
) -> bool {
    match requested {
        None => target.is_none(),
        Some(requested) => world_valid_interval(requested).is_ok_and(|value| Some(value) == target),
    }
}

fn intervals_overlap(first: WorldValidInterval, second: WorldValidInterval) -> bool {
    first.end().is_none_or(|end| end > second.start())
        && second.end().is_none_or(|end| end > first.start())
}

fn optional_scope_matches(value: &[u8], expected: Option<engram_core::claim::ScopeId>) -> bool {
    match expected {
        Some(expected) => value == expected.as_bytes(),
        None => value.is_empty(),
    }
}

fn privacy_matches(value: i32, expected: engram_core::claim::PrivacyClass) -> bool {
    let Ok(value) = ProtoPrivacyClass::try_from(value) else {
        return false;
    };
    matches!(
        (value, expected),
        (
            ProtoPrivacyClass::Public,
            engram_core::claim::PrivacyClass::Public
        ) | (
            ProtoPrivacyClass::SiteInternal,
            engram_core::claim::PrivacyClass::SiteInternal
        ) | (
            ProtoPrivacyClass::Personal,
            engram_core::claim::PrivacyClass::Personal
        ) | (
            ProtoPrivacyClass::SensitivePersonal,
            engram_core::claim::PrivacyClass::SensitivePersonal
        ) | (
            ProtoPrivacyClass::RestrictedOperational,
            engram_core::claim::PrivacyClass::RestrictedOperational
        ) | (
            ProtoPrivacyClass::SafetyCritical,
            engram_core::claim::PrivacyClass::SafetyCritical
        )
    )
}

fn world_valid_interval(value: &TimeInterval) -> Result<WorldValidInterval, CorrectionError> {
    let start = exact_timestamp(
        value
            .start
            .as_ref()
            .ok_or(CorrectionError::InvalidRequest)?,
    )?;
    let end = value.end.as_ref().map(exact_timestamp).transpose()?;
    WorldValidInterval::new(start, end).map_err(|_| CorrectionError::InvalidRequest)
}

fn exact_timestamp(value: &prost_types::Timestamp) -> Result<ExactTimestamp, CorrectionError> {
    let nanos = u32::try_from(value.nanos).map_err(|_| CorrectionError::InvalidRequest)?;
    ExactTimestamp::new(value.seconds, nanos).map_err(|_| CorrectionError::InvalidRequest)
}

fn uuid_v7(value: &[u8]) -> Result<Uuid, CorrectionError> {
    let uuid = Uuid::from_slice(value).map_err(|_| CorrectionError::InvalidRequest)?;
    let bytes = uuid.as_bytes();
    if bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2 {
        Ok(uuid)
    } else {
        Err(CorrectionError::InvalidRequest)
    }
}

fn claim_id(value: &[u8]) -> Result<ClaimId, CorrectionError> {
    ClaimId::from_bytes(*uuid_v7(value)?.as_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn entity_id(value: &[u8]) -> Result<EntityId, CorrectionError> {
    EntityId::from_bytes(*uuid_v7(value)?.as_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn event_id(value: &[u8]) -> Result<EventId, CorrectionError> {
    EventId::from_bytes(*uuid_v7(value)?.as_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}
