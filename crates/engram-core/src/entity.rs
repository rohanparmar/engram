//! Pure identity and reversible entity-history invariants.

use std::collections::BTreeSet;
use std::fmt::{self, Debug, Formatter};

/// Maximum UTF-8 bytes in one exact Scope token.
pub const MAX_SCOPE_VALUE_BYTES: usize = 256;
/// Maximum exact values in one Scope collection.
pub const MAX_SCOPE_VALUES: usize = 256;
/// Maximum UTF-8 bytes in one exact Entity alias value.
pub const MAX_ALIAS_VALUE_BYTES: usize = 1024;
/// Maximum candidates retained in one identity hypothesis.
pub const MAX_IDENTITY_CANDIDATES: usize = 256;
/// Maximum evidence/Claim/entity links retained in one history record.
pub const MAX_ENTITY_HISTORY_LINKS: usize = 256;
/// Strict internal candidate bound for probability comparisons.
///
/// This is not a released EMP semantic.
pub const MAX_PROBABILITY_TOLERANCE: f64 = 0.000_001;

/// Validation failures at the entity-domain seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum EntityError {
    /// An identifier was not an RFC 4122-variant `UUIDv7`.
    InvalidUuidV7,
    /// A persisted entity type is outside the closed draft EMP set.
    UnknownEntityType,
    /// A persisted entity status is outside the closed draft EMP set.
    UnknownEntityStatus,
    /// A persisted alias kind is outside the closed draft EMP set.
    UnknownAliasKind,
    /// A persisted identity status is outside the closed draft EMP set.
    UnknownIdentityHypothesisStatus,
    /// A Scope value was empty, unbounded, or contained a non-ASCII-graphic byte.
    InvalidScopeValue,
    /// A Scope collection had no values.
    EmptyPrivacyScope,
    /// A Scope collection repeated an exact value.
    DuplicateScopeValue,
    /// A Scope collection exceeded its bounded value count.
    TooManyScopeValues,
    /// A merged Entity omitted its target or a non-merged Entity supplied one.
    InvalidMergeTarget,
    /// An Entity attempted to merge into itself.
    SelfMerge,
    /// An alias value was empty or only whitespace.
    EmptyAliasValue,
    /// An alias value exceeded its storage-bound byte budget or carried controls.
    InvalidAliasValue,
    /// An alias version used the reserved zero value.
    InvalidAliasVersion,
    /// A probability or confidence was non-finite or outside `[0, 1]`.
    InvalidProbability,
    /// A probability comparison tolerance was non-finite or outside the candidate bound.
    InvalidProbabilityTolerance,
    /// An identity distribution had no candidates or exceeded its bound.
    InvalidIdentityCandidateCount,
    /// An identity distribution did not sum to one within its explicit tolerance.
    InvalidProbabilityMass,
    /// An identity distribution omitted the required `NEW_ENTITY` arm.
    MissingNewEntityCandidate,
    /// An identity distribution repeated an Entity or `NEW_ENTITY` arm.
    DuplicateIdentityCandidate,
    /// An identity distribution proposed its unresolved observation as its own match.
    ObservedEntityCandidate,
    /// A human resolution did not match the exact immutable hypothesis.
    InvalidIdentityResolution,
    /// A human merge selected an Entity absent from the immutable hypothesis.
    IdentityResolutionCandidateMissing,
    /// An automatic-merge threshold was zero, non-finite, or above one.
    InvalidMergeThreshold,
    /// An evidence lineage collection was empty or exceeded its bound.
    InvalidEvidenceSegmentCount,
    /// An evidence lineage collection repeated a segment.
    DuplicateEvidenceSegment,
    /// A merge source collection was empty or exceeded its bound.
    InvalidMergeSourceCount,
    /// A merge repeated a source Entity.
    DuplicateMergeSource,
    /// A merge source status cannot be restored by this bounded automatic workflow.
    InvalidMergeSourceStatus,
    /// A split target collection was empty or exceeded its bound.
    InvalidSplitTargetCount,
    /// A split repeated a target Entity.
    DuplicateSplitTarget,
    /// An affected-Claim collection was empty or exceeded its bound.
    InvalidAffectedClaimCount,
    /// An affected-Claim collection repeated a Claim.
    DuplicateAffectedClaim,
    /// A split and the merge it references belong to different sites.
    HistorySiteMismatch,
    /// A split did not restore the exact source Entities and affected Claims.
    SplitDoesNotReverseMerge,
    /// A compensating split reused the merge's source Event.
    ReusedHistoryEvent,
    /// A merge did not match the source hypothesis and automatic-merge policy.
    AutomaticMergeNotAuthorized,
    /// A merge confidence did not match the selected candidate probability.
    MergeConfidenceMismatch,
    /// A merge confidence was below its snapshotted policy threshold.
    MergeConfidenceBelowThreshold,
}

macro_rules! uuid_v7_id {
    ($name:ident, $description:literal) => {
        #[doc = $description]
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name([u8; 16]);

        impl $name {
            /// Validates and retains an RFC 4122-variant `UUIDv7`.
            ///
            /// # Errors
            ///
            /// Returns [`EntityError::InvalidUuidV7`] for any other byte layout.
            pub const fn from_bytes(bytes: [u8; 16]) -> Result<Self, EntityError> {
                if bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2 {
                    Ok(Self(bytes))
                } else {
                    Err(EntityError::InvalidUuidV7)
                }
            }

            /// Returns the exact validated bytes.
            #[must_use]
            pub const fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }

            /// Consumes the identifier and returns its exact bytes.
            #[must_use]
            pub const fn into_bytes(self) -> [u8; 16] {
                self.0
            }
        }
    };
}

uuid_v7_id!(SiteId, "A validated site identity.");
uuid_v7_id!(EntityId, "A validated persistent Entity identity.");
uuid_v7_id!(EventId, "A validated immutable Event identity.");
uuid_v7_id!(ActorId, "A validated actor identity.");
uuid_v7_id!(ClaimId, "A validated immutable Claim identity.");
uuid_v7_id!(
    EvidenceSegmentId,
    "A validated normalized Evidence-reference segment identity."
);
uuid_v7_id!(AliasId, "A validated scoped alias identity.");
uuid_v7_id!(HypothesisId, "A validated identity-hypothesis identity.");
uuid_v7_id!(
    ResolutionId,
    "A validated immutable identity-resolution identity."
);
uuid_v7_id!(MergeId, "A validated immutable Entity-merge identity.");
uuid_v7_id!(SplitId, "A validated compensating Entity-split identity.");

macro_rules! closed_enum {
    (
        $(#[$meta:meta])*
        $name:ident, $error:ident,
        {$($variant:ident => $wire:literal),+ $(,)?}
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub enum $name {
            $(
                #[doc = concat!("Draft EMP `", $wire, "`.")]
                $variant,
            )+
        }

        impl $name {
            /// Returns the exact draft EMP/database spelling.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire,)+
                }
            }
        }

        impl TryFrom<&str> for $name {
            type Error = EntityError;

            fn try_from(value: &str) -> Result<Self, Self::Error> {
                match value {
                    $($wire => Ok(Self::$variant),)+
                    _ => Err(EntityError::$error),
                }
            }
        }
    };
}

closed_enum!(
    /// Closed Entity types from the draft EMP contract.
    EntityType,
    UnknownEntityType,
    {
        Person => "PERSON",
        Robot => "ROBOT",
        ObjectInstance => "OBJECT_INSTANCE",
        Place => "PLACE",
        Container => "CONTAINER",
        Device => "DEVICE",
        Task => "TASK",
        Skill => "SKILL",
        Procedure => "PROCEDURE",
        Policy => "POLICY",
        Organization => "ORGANIZATION",
        Site => "SITE",
        ExternalSystem => "EXTERNAL_SYSTEM",
    }
);

closed_enum!(
    /// Closed Entity lifecycle statuses from the draft EMP contract.
    EntityStatus,
    UnknownEntityStatus,
    {
        Active => "ACTIVE",
        Unresolved => "UNRESOLVED",
        Merged => "MERGED",
        Split => "SPLIT",
        Retired => "RETIRED",
        Redacted => "REDACTED",
    }
);

closed_enum!(
    /// Closed alias kinds from the draft EMP contract.
    AliasKind,
    UnknownAliasKind,
    {
        Name => "NAME",
        UserPhrase => "USER_PHRASE",
        Barcode => "BARCODE",
        Rfid => "RFID",
        SerialNumber => "SERIAL_NUMBER",
        DeviceId => "DEVICE_ID",
        ExternalSystemId => "EXTERNAL_SYSTEM_ID",
        VisualTrackId => "VISUAL_TRACK_ID",
    }
);

closed_enum!(
    /// Closed identity-hypothesis statuses from the draft EMP contract.
    IdentityHypothesisStatus,
    UnknownIdentityHypothesisStatus,
    {
        Unresolved => "UNRESOLVED",
        Resolved => "RESOLVED",
        Rejected => "REJECTED",
    }
);

/// One exact, non-empty ASCII-graphic Scope value.
#[derive(Clone, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ScopeValue(String);

impl Debug for ScopeValue {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("ScopeValue([REDACTED])")
    }
}

impl ScopeValue {
    /// Retains an exact ASCII-graphic Scope value without case folding.
    ///
    /// # Errors
    ///
    /// Returns [`EntityError::InvalidScopeValue`] for empty, whitespace,
    /// non-ASCII, invisible, or over-budget input.
    pub fn new(value: impl Into<String>) -> Result<Self, EntityError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > MAX_SCOPE_VALUE_BYTES
            || !value.as_bytes().iter().all(u8::is_ascii_graphic)
        {
            Err(EntityError::InvalidScopeValue)
        } else {
            Ok(Self(value))
        }
    }

    /// Returns the exact retained value.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A non-empty set of exact privacy Scope values, in caller order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrivacyScope(Vec<ScopeValue>);

impl PrivacyScope {
    /// Validates a non-empty collection without normalizing its values.
    ///
    /// # Errors
    ///
    /// Returns a stable error when the collection is empty or repeats an exact value.
    pub fn new(values: Vec<ScopeValue>) -> Result<Self, EntityError> {
        if values.is_empty() {
            return Err(EntityError::EmptyPrivacyScope);
        }
        if values.len() > MAX_SCOPE_VALUES {
            return Err(EntityError::TooManyScopeValues);
        }
        let mut unique = BTreeSet::new();
        if values.iter().any(|value| !unique.insert(value.as_str())) {
            return Err(EntityError::DuplicateScopeValue);
        }
        Ok(Self(values))
    }

    /// Iterates over exact values in caller order.
    #[must_use]
    pub fn values(&self) -> impl ExactSizeIterator<Item = &ScopeValue> {
        self.0.iter()
    }
}

/// One persistent Entity projection validated for storage or rehydration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entity {
    id: EntityId,
    site_id: SiteId,
    kind: EntityType,
    status: EntityStatus,
    merge_target: Option<EntityId>,
    privacy_scope: PrivacyScope,
}

impl Entity {
    /// Validates one Entity projection, including merge-target consistency.
    ///
    /// # Errors
    ///
    /// A `MERGED` Entity must name a different target; every other status must omit it.
    pub fn new(
        entity_id: EntityId,
        site_id: SiteId,
        entity_type: EntityType,
        status: EntityStatus,
        merge_target: Option<EntityId>,
        privacy_scope: PrivacyScope,
    ) -> Result<Self, EntityError> {
        if status == EntityStatus::Merged {
            match merge_target {
                Some(target) if target == entity_id => return Err(EntityError::SelfMerge),
                Some(_) => {}
                None => return Err(EntityError::InvalidMergeTarget),
            }
        } else if merge_target.is_some() {
            return Err(EntityError::InvalidMergeTarget);
        }
        Ok(Self {
            id: entity_id,
            site_id,
            kind: entity_type,
            status,
            merge_target,
            privacy_scope,
        })
    }

    /// Persistent identity.
    #[must_use]
    pub const fn entity_id(&self) -> EntityId {
        self.id
    }

    /// Site that owns this projection.
    #[must_use]
    pub const fn site_id(&self) -> SiteId {
        self.site_id
    }

    /// Closed Entity type.
    #[must_use]
    pub const fn entity_type(&self) -> EntityType {
        self.kind
    }

    /// Current projected lifecycle status.
    #[must_use]
    pub const fn status(&self) -> EntityStatus {
        self.status
    }

    /// Target projection for a merged Entity.
    #[must_use]
    pub const fn merge_target(&self) -> Option<EntityId> {
        self.merge_target
    }

    /// Exact privacy Scope projection.
    #[must_use]
    pub const fn privacy_scope(&self) -> &PrivacyScope {
        &self.privacy_scope
    }
}

/// One scoped, versioned Entity alias.
#[derive(Clone, Eq, PartialEq)]
pub struct EntityAlias {
    alias_id: AliasId,
    site_id: SiteId,
    entity_id: EntityId,
    kind: AliasKind,
    value: String,
    scope: PrivacyScope,
    source_event_id: EventId,
    version: u32,
}

impl Debug for EntityAlias {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EntityAlias")
            .field("alias_id", &self.alias_id)
            .field("site_id", &self.site_id)
            .field("entity_id", &self.entity_id)
            .field("kind", &self.kind)
            .field("value", &"[REDACTED]")
            .field("scope_values", &self.scope.values().len())
            .field("source_event_id", &self.source_event_id)
            .field("version", &self.version)
            .finish()
    }
}

impl EntityAlias {
    /// Validates one alias for creation or stored-state rehydration.
    ///
    /// # Errors
    ///
    /// The exact value must contain a non-whitespace character and version must be nonzero.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        alias_id: AliasId,
        site_id: SiteId,
        entity_id: EntityId,
        kind: AliasKind,
        value: impl Into<String>,
        scope: PrivacyScope,
        source_event_id: EventId,
        version: u32,
    ) -> Result<Self, EntityError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(EntityError::EmptyAliasValue);
        }
        if value.len() > MAX_ALIAS_VALUE_BYTES || value.chars().any(char::is_control) {
            return Err(EntityError::InvalidAliasValue);
        }
        if version == 0 {
            return Err(EntityError::InvalidAliasVersion);
        }
        Ok(Self {
            alias_id,
            site_id,
            entity_id,
            kind,
            value,
            scope,
            source_event_id,
            version,
        })
    }

    /// Alias identity.
    #[must_use]
    pub const fn alias_id(&self) -> AliasId {
        self.alias_id
    }

    /// Owning site identity.
    #[must_use]
    pub const fn site_id(&self) -> SiteId {
        self.site_id
    }

    /// Aliased Entity identity.
    #[must_use]
    pub const fn entity_id(&self) -> EntityId {
        self.entity_id
    }

    /// Closed alias kind.
    #[must_use]
    pub const fn kind(&self) -> AliasKind {
        self.kind
    }

    /// Exact alias value.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Exact alias Scope.
    #[must_use]
    pub const fn scope(&self) -> &PrivacyScope {
        &self.scope
    }

    /// Immutable source Event.
    #[must_use]
    pub const fn source_event_id(&self) -> EventId {
        self.source_event_id
    }

    /// Positive alias version.
    #[must_use]
    pub const fn version(&self) -> u32 {
        self.version
    }
}

/// A validated probability or confidence in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Probability(f64);

impl Probability {
    /// Validates a finite value in `[0, 1]`.
    ///
    /// # Errors
    ///
    /// Returns [`EntityError::InvalidProbability`] otherwise.
    pub fn new(value: f64) -> Result<Self, EntityError> {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(EntityError::InvalidProbability)
        }
    }

    /// Exact retained floating-point value.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// An explicit tolerance for probability-mass and tie comparisons.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct ProbabilityTolerance(f64);

impl ProbabilityTolerance {
    /// Validates a finite tolerance in `[0, MAX_PROBABILITY_TOLERANCE]`.
    ///
    /// # Errors
    ///
    /// Returns [`EntityError::InvalidProbabilityTolerance`] otherwise.
    pub fn new(value: f64) -> Result<Self, EntityError> {
        if value.is_finite() && (0.0..=MAX_PROBABILITY_TOLERANCE).contains(&value) {
            Ok(Self(value))
        } else {
            Err(EntityError::InvalidProbabilityTolerance)
        }
    }

    /// Exact retained tolerance.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// One mutually exclusive identity candidate.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum IdentityCandidate {
    /// An existing persistent Entity.
    Known(EntityId),
    /// The observation may represent an Entity not yet registered.
    NewEntity,
}

/// One weighted identity candidate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IdentityCandidateProbability {
    candidate: IdentityCandidate,
    probability: Probability,
}

impl IdentityCandidateProbability {
    /// Validates one candidate probability.
    ///
    /// # Errors
    ///
    /// Returns [`EntityError::InvalidProbability`] for a non-finite or out-of-range value.
    pub fn new(candidate: IdentityCandidate, probability: f64) -> Result<Self, EntityError> {
        Ok(Self {
            candidate,
            probability: Probability::new(probability)?,
        })
    }

    /// Candidate arm.
    #[must_use]
    pub const fn candidate(&self) -> IdentityCandidate {
        self.candidate
    }

    /// Exact validated probability.
    #[must_use]
    pub const fn probability(&self) -> f64 {
        self.probability.get()
    }
}

/// A bounded identity distribution retaining observation-to-candidate lineage.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentityHypothesis {
    hypothesis_id: HypothesisId,
    observation_event_id: EventId,
    observed_entity_id: EntityId,
    proposed_by_actor_id: ActorId,
    status: IdentityHypothesisStatus,
    probability_tolerance: ProbabilityTolerance,
    candidates: Vec<IdentityCandidateProbability>,
    evidence_segment_ids: Vec<EvidenceSegmentId>,
}

impl IdentityHypothesis {
    /// Validates one stored or proposed identity distribution.
    ///
    /// Exactly one `NEW_ENTITY` arm is required. Existing Entity candidates
    /// must be unique and total probability mass must equal one within the
    /// caller's explicit tolerance.
    ///
    /// # Errors
    ///
    /// Returns a stable validation error when any distribution invariant fails.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        hypothesis_id: HypothesisId,
        observation_event_id: EventId,
        observed_entity_id: EntityId,
        proposed_by_actor_id: ActorId,
        status: IdentityHypothesisStatus,
        candidates: Vec<IdentityCandidateProbability>,
        evidence_segment_ids: Vec<EvidenceSegmentId>,
        tolerance: ProbabilityTolerance,
    ) -> Result<Self, EntityError> {
        if candidates.is_empty() || candidates.len() > MAX_IDENTITY_CANDIDATES {
            return Err(EntityError::InvalidIdentityCandidateCount);
        }
        let mut unique = BTreeSet::new();
        if candidates
            .iter()
            .any(|candidate| !unique.insert(candidate.candidate()))
        {
            return Err(EntityError::DuplicateIdentityCandidate);
        }
        if !unique.contains(&IdentityCandidate::NewEntity) {
            return Err(EntityError::MissingNewEntityCandidate);
        }
        if unique.contains(&IdentityCandidate::Known(observed_entity_id)) {
            return Err(EntityError::ObservedEntityCandidate);
        }
        let total = candidates
            .iter()
            .map(IdentityCandidateProbability::probability)
            .sum::<f64>();
        if (total - 1.0).abs() > tolerance.get() {
            return Err(EntityError::InvalidProbabilityMass);
        }
        validate_unique_evidence(&evidence_segment_ids)?;
        Ok(Self {
            hypothesis_id,
            observation_event_id,
            observed_entity_id,
            proposed_by_actor_id,
            status,
            probability_tolerance: tolerance,
            candidates,
            evidence_segment_ids,
        })
    }

    /// Durable hypothesis identity.
    #[must_use]
    pub const fn hypothesis_id(&self) -> HypothesisId {
        self.hypothesis_id
    }

    /// Immutable observation Event that proposed these candidates.
    #[must_use]
    pub const fn observation_event_id(&self) -> EventId {
        self.observation_event_id
    }

    /// Unresolved observed Entity projection.
    #[must_use]
    pub const fn observed_entity_id(&self) -> EntityId {
        self.observed_entity_id
    }

    /// Actor that proposed this distribution.
    #[must_use]
    pub const fn proposed_by_actor_id(&self) -> ActorId {
        self.proposed_by_actor_id
    }

    /// Current auditable hypothesis status.
    #[must_use]
    pub const fn status(&self) -> IdentityHypothesisStatus {
        self.status
    }

    /// Tolerance used to validate this recorded distribution's probability mass.
    #[must_use]
    pub const fn probability_tolerance(&self) -> ProbabilityTolerance {
        self.probability_tolerance
    }

    /// Iterates over candidates in recorded order.
    #[must_use]
    pub fn candidates(&self) -> impl ExactSizeIterator<Item = &IdentityCandidateProbability> {
        self.candidates.iter()
    }

    /// Iterates over exact normalized Evidence references in recorded order.
    #[must_use]
    pub fn evidence_segment_ids(&self) -> impl ExactSizeIterator<Item = &EvidenceSegmentId> {
        self.evidence_segment_ids.iter()
    }
}

/// One explicit human outcome for an immutable identity hypothesis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HumanIdentityOutcome {
    /// Preserve the ambiguity without selecting an Entity.
    RemainUnresolved,
    /// Confirm that the observed unresolved Entity is a new persistent Entity.
    ConfirmNewEntity,
    /// Merge the observed Entity into one exact known candidate.
    MergeExistingEntity(EntityId),
}

/// One immutable, auditable human resolution derived from an exact hypothesis.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentityResolution {
    resolution_id: ResolutionId,
    resolution_event_id: EventId,
    actor_id: ActorId,
    hypothesis_id: HypothesisId,
    observed_entity_id: EntityId,
    outcome: HumanIdentityOutcome,
    selected_probability: Option<Probability>,
}

impl IdentityResolution {
    /// Validates a human outcome against the exact immutable candidate distribution.
    ///
    /// # Errors
    ///
    /// Rejects non-unresolved hypotheses, reused observation Events, and merge
    /// targets absent from the hypothesis.
    pub fn new(
        resolution_id: ResolutionId,
        resolution_event_id: EventId,
        actor_id: ActorId,
        hypothesis: &IdentityHypothesis,
        outcome: HumanIdentityOutcome,
    ) -> Result<Self, EntityError> {
        if hypothesis.status != IdentityHypothesisStatus::Unresolved
            || resolution_event_id == hypothesis.observation_event_id
        {
            return Err(EntityError::InvalidIdentityResolution);
        }
        let selected_candidate = match outcome {
            HumanIdentityOutcome::RemainUnresolved => None,
            HumanIdentityOutcome::ConfirmNewEntity => Some(IdentityCandidate::NewEntity),
            HumanIdentityOutcome::MergeExistingEntity(entity_id) => {
                Some(IdentityCandidate::Known(entity_id))
            }
        };
        let selected_probability = selected_candidate
            .map(|selected| {
                hypothesis
                    .candidates
                    .iter()
                    .find(|candidate| candidate.candidate == selected)
                    .map(|candidate| candidate.probability)
                    .ok_or(EntityError::IdentityResolutionCandidateMissing)
            })
            .transpose()?;
        Ok(Self {
            resolution_id,
            resolution_event_id,
            actor_id,
            hypothesis_id: hypothesis.hypothesis_id,
            observed_entity_id: hypothesis.observed_entity_id,
            outcome,
            selected_probability,
        })
    }

    #[must_use]
    pub const fn resolution_id(&self) -> ResolutionId {
        self.resolution_id
    }

    #[must_use]
    pub const fn resolution_event_id(&self) -> EventId {
        self.resolution_event_id
    }

    #[must_use]
    pub const fn actor_id(&self) -> ActorId {
        self.actor_id
    }

    #[must_use]
    pub const fn hypothesis_id(&self) -> HypothesisId {
        self.hypothesis_id
    }

    #[must_use]
    pub const fn observed_entity_id(&self) -> EntityId {
        self.observed_entity_id
    }

    #[must_use]
    pub const fn outcome(&self) -> HumanIdentityOutcome {
        self.outcome
    }

    #[must_use]
    pub const fn selected_probability(&self) -> Option<f64> {
        match self.selected_probability {
            Some(value) => Some(value.get()),
            None => None,
        }
    }
}

fn validate_unique_evidence(evidence: &[EvidenceSegmentId]) -> Result<(), EntityError> {
    if evidence.is_empty() || evidence.len() > MAX_ENTITY_HISTORY_LINKS {
        return Err(EntityError::InvalidEvidenceSegmentCount);
    }
    let mut unique = BTreeSet::new();
    if evidence.iter().any(|segment| !unique.insert(*segment)) {
        return Err(EntityError::DuplicateEvidenceSegment);
    }
    Ok(())
}

/// Fail-closed automatic-merge outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutomaticMergeDecision {
    /// A single known Entity cleared the configured threshold.
    MergeInto(EntityId),
    /// No automatic merge may be recorded.
    RemainUnresolved,
}

/// Validated automatic-merge policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MergePolicy {
    threshold: Probability,
    tolerance: ProbabilityTolerance,
}

impl MergePolicy {
    /// Validates an effective nonzero threshold and explicit tie tolerance.
    ///
    /// # Errors
    ///
    /// Returns [`EntityError::InvalidMergeThreshold`] for zero, non-finite, or
    /// above-one thresholds.
    pub fn new(threshold: f64, tolerance: ProbabilityTolerance) -> Result<Self, EntityError> {
        let threshold =
            Probability::new(threshold).map_err(|_| EntityError::InvalidMergeThreshold)?;
        if threshold.get() == 0.0 {
            return Err(EntityError::InvalidMergeThreshold);
        }
        Ok(Self {
            threshold,
            tolerance,
        })
    }

    /// Configured minimum candidate probability.
    #[must_use]
    pub const fn threshold(self) -> f64 {
        self.threshold.get()
    }

    /// Configured tie tolerance.
    #[must_use]
    pub const fn tolerance(self) -> ProbabilityTolerance {
        self.tolerance
    }

    /// Selects a unique known candidate or preserves unresolved identity.
    #[must_use]
    pub fn automatic_merge(self, hypothesis: &IdentityHypothesis) -> AutomaticMergeDecision {
        if hypothesis.status != IdentityHypothesisStatus::Unresolved {
            return AutomaticMergeDecision::RemainUnresolved;
        }
        let highest = hypothesis
            .candidates
            .iter()
            .map(IdentityCandidateProbability::probability)
            .fold(0.0_f64, f64::max);
        let mut contenders = hypothesis
            .candidates
            .iter()
            .filter(|candidate| (candidate.probability() - highest).abs() <= self.tolerance.get());
        let Some(candidate) = contenders.next() else {
            return AutomaticMergeDecision::RemainUnresolved;
        };
        if contenders.next().is_some() || highest < self.threshold.get() {
            return AutomaticMergeDecision::RemainUnresolved;
        }
        match candidate.candidate() {
            IdentityCandidate::Known(entity_id) => AutomaticMergeDecision::MergeInto(entity_id),
            IdentityCandidate::NewEntity => AutomaticMergeDecision::RemainUnresolved,
        }
    }
}

/// One Entity source and the exact status restored by compensation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MergeSource {
    entity_id: EntityId,
    prior_status: EntityStatus,
}

impl MergeSource {
    /// Validates a source status that can be restored by compensation.
    ///
    /// # Errors
    ///
    /// Merged, split, retired, and redacted projections cannot enter this
    /// bounded automatic-merge workflow.
    pub const fn new(entity_id: EntityId, prior_status: EntityStatus) -> Result<Self, EntityError> {
        match prior_status {
            EntityStatus::Active | EntityStatus::Unresolved => Ok(Self {
                entity_id,
                prior_status,
            }),
            EntityStatus::Merged
            | EntityStatus::Split
            | EntityStatus::Retired
            | EntityStatus::Redacted => Err(EntityError::InvalidMergeSourceStatus),
        }
    }

    /// Source Entity identity.
    #[must_use]
    pub const fn entity_id(&self) -> EntityId {
        self.entity_id
    }

    /// Exact status to restore during compensation.
    #[must_use]
    pub const fn prior_status(&self) -> EntityStatus {
        self.prior_status
    }
}

/// An immutable Entity-merge history record derived from one hypothesis.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MergeDecisionBasis {
    /// Threshold-and-tie policy selected the target.
    Automatic,
    /// A human selected one exact known candidate.
    Human,
}

/// An immutable Entity-merge history record derived from one hypothesis.
#[derive(Clone, Debug, PartialEq)]
pub struct EntityMerge {
    merge_id: MergeId,
    observation_event_id: EventId,
    source_event_id: EventId,
    source_hypothesis_id: HypothesisId,
    decision_basis: MergeDecisionBasis,
    resolution_id: Option<ResolutionId>,
    automatic_merge_policy: Option<MergePolicy>,
    site_id: SiteId,
    sources: Vec<MergeSource>,
    target_entity_id: EntityId,
    evidence_segment_ids: Vec<EvidenceSegmentId>,
    actor_id: ActorId,
    confidence: Probability,
    affected_claim_ids: Vec<ClaimId>,
}

impl EntityMerge {
    /// Validates a bounded append-only merge record for storage or rehydration.
    ///
    /// # Errors
    ///
    /// Sources, Evidence references, and affected Claims must be non-empty,
    /// bounded, unique collections. No source may equal the target and
    /// confidence must be finite in `[0, 1]`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        merge_id: MergeId,
        source_event_id: EventId,
        source_hypothesis: &IdentityHypothesis,
        merge_policy: MergePolicy,
        site_id: SiteId,
        sources: Vec<MergeSource>,
        target_entity_id: EntityId,
        evidence_segment_ids: Vec<EvidenceSegmentId>,
        actor_id: ActorId,
        confidence: f64,
        affected_claim_ids: Vec<ClaimId>,
    ) -> Result<Self, EntityError> {
        validate_merge_sources(&sources, target_entity_id)?;
        validate_unique_evidence(&evidence_segment_ids)?;
        validate_unique_claims(&affected_claim_ids)?;
        let confidence = Probability::new(confidence)?;
        if confidence.get() < merge_policy.threshold() {
            return Err(EntityError::MergeConfidenceBelowThreshold);
        }
        if source_event_id == source_hypothesis.observation_event_id {
            return Err(EntityError::ReusedHistoryEvent);
        }
        if sources.len() != 1
            || sources[0].entity_id != source_hypothesis.observed_entity_id
            || sources[0].prior_status != EntityStatus::Unresolved
            || merge_policy.automatic_merge(source_hypothesis)
                != AutomaticMergeDecision::MergeInto(target_entity_id)
        {
            return Err(EntityError::AutomaticMergeNotAuthorized);
        }
        let selected_probability = source_hypothesis
            .candidates
            .iter()
            .find(|candidate| candidate.candidate() == IdentityCandidate::Known(target_entity_id))
            .map(IdentityCandidateProbability::probability)
            .ok_or(EntityError::AutomaticMergeNotAuthorized)?;
        if (confidence.get() - selected_probability).abs() > merge_policy.tolerance.get() {
            return Err(EntityError::MergeConfidenceMismatch);
        }
        Ok(Self {
            merge_id,
            observation_event_id: source_hypothesis.observation_event_id,
            source_event_id,
            source_hypothesis_id: source_hypothesis.hypothesis_id,
            decision_basis: MergeDecisionBasis::Automatic,
            resolution_id: None,
            automatic_merge_policy: Some(merge_policy),
            site_id,
            sources,
            target_entity_id,
            evidence_segment_ids,
            actor_id,
            confidence,
            affected_claim_ids,
        })
    }

    /// Builds a human merge without applying automatic threshold or tie rules.
    ///
    /// The persisted confidence is the selected probability recorded in the
    /// immutable hypothesis, never a fabricated human confidence.
    ///
    /// # Errors
    ///
    /// Rejects a non-merge resolution, inexact hypothesis lineage, a source
    /// other than the observed unresolved Entity, or invalid evidence/Claims.
    #[allow(clippy::too_many_arguments)]
    pub fn human(
        merge_id: MergeId,
        resolution: &IdentityResolution,
        source_hypothesis: &IdentityHypothesis,
        site_id: SiteId,
        sources: Vec<MergeSource>,
        evidence_segment_ids: Vec<EvidenceSegmentId>,
        affected_claim_ids: Vec<ClaimId>,
    ) -> Result<Self, EntityError> {
        let HumanIdentityOutcome::MergeExistingEntity(target_entity_id) = resolution.outcome else {
            return Err(EntityError::InvalidIdentityResolution);
        };
        if resolution.hypothesis_id != source_hypothesis.hypothesis_id
            || resolution.observed_entity_id != source_hypothesis.observed_entity_id
            || resolution.resolution_event_id == source_hypothesis.observation_event_id
            || sources.len() != 1
            || sources[0].entity_id != source_hypothesis.observed_entity_id
            || sources[0].prior_status != EntityStatus::Unresolved
        {
            return Err(EntityError::InvalidIdentityResolution);
        }
        validate_merge_sources(&sources, target_entity_id)?;
        validate_unique_evidence(&evidence_segment_ids)?;
        validate_unique_claims(&affected_claim_ids)?;
        let expected_evidence = source_hypothesis
            .evidence_segment_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if evidence_segment_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != expected_evidence
        {
            return Err(EntityError::InvalidIdentityResolution);
        }
        let selected_probability = resolution
            .selected_probability
            .ok_or(EntityError::InvalidIdentityResolution)?;
        Ok(Self {
            merge_id,
            observation_event_id: source_hypothesis.observation_event_id,
            source_event_id: resolution.resolution_event_id,
            source_hypothesis_id: source_hypothesis.hypothesis_id,
            decision_basis: MergeDecisionBasis::Human,
            resolution_id: Some(resolution.resolution_id),
            automatic_merge_policy: None,
            site_id,
            sources,
            target_entity_id,
            evidence_segment_ids,
            actor_id: resolution.actor_id,
            confidence: selected_probability,
            affected_claim_ids,
        })
    }

    /// Durable merge identity.
    #[must_use]
    pub const fn merge_id(&self) -> MergeId {
        self.merge_id
    }

    /// Observation Event that produced the source hypothesis.
    #[must_use]
    pub const fn observation_event_id(&self) -> EventId {
        self.observation_event_id
    }

    /// Event that recorded this merge.
    #[must_use]
    pub const fn source_event_id(&self) -> EventId {
        self.source_event_id
    }

    /// Identity hypothesis from which this merge was derived.
    #[must_use]
    pub const fn source_hypothesis_id(&self) -> HypothesisId {
        self.source_hypothesis_id
    }

    /// Exact automatic-merge policy snapshot used for this decision.
    #[must_use]
    pub const fn decision_basis(&self) -> MergeDecisionBasis {
        self.decision_basis
    }

    /// Resolution lineage for a human merge.
    #[must_use]
    pub const fn resolution_id(&self) -> Option<ResolutionId> {
        self.resolution_id
    }

    /// Automatic policy snapshot, absent for human resolution.
    #[must_use]
    pub const fn automatic_merge_policy(&self) -> Option<MergePolicy> {
        self.automatic_merge_policy
    }

    /// Owning site identity.
    #[must_use]
    pub const fn site_id(&self) -> SiteId {
        self.site_id
    }

    /// Iterates over merged source Entities and their exact prior statuses.
    #[must_use]
    pub fn sources(&self) -> impl ExactSizeIterator<Item = &MergeSource> {
        self.sources.iter()
    }

    /// Resulting target Entity.
    #[must_use]
    pub const fn target_entity_id(&self) -> EntityId {
        self.target_entity_id
    }

    /// Iterates over exact normalized Evidence references in recorded order.
    #[must_use]
    pub fn evidence_segment_ids(&self) -> impl ExactSizeIterator<Item = &EvidenceSegmentId> {
        self.evidence_segment_ids.iter()
    }

    /// Actor or algorithm identity that recorded the merge.
    #[must_use]
    pub const fn actor_id(&self) -> ActorId {
        self.actor_id
    }

    /// Exact validated merge confidence.
    #[must_use]
    pub const fn confidence(&self) -> f64 {
        self.confidence.get()
    }

    /// Iterates over affected immutable Claims in recorded order.
    #[must_use]
    pub fn affected_claim_ids(&self) -> impl ExactSizeIterator<Item = &ClaimId> {
        self.affected_claim_ids.iter()
    }
}

/// An immutable compensating split that reverses one exact merge.
#[derive(Clone, Debug, PartialEq)]
pub struct EntitySplit {
    split_id: SplitId,
    source_event_id: EventId,
    site_id: SiteId,
    reversed_merge_id: MergeId,
    source_entity_id: EntityId,
    target_entity_ids: Vec<EntityId>,
    evidence_segment_ids: Vec<EvidenceSegmentId>,
    actor_id: ActorId,
    confidence: Probability,
    affected_claim_ids: Vec<ClaimId>,
}

impl EntitySplit {
    /// Validates a compensating split against its exact immutable merge record.
    ///
    /// # Errors
    ///
    /// The split must use the same site, start from the merge target, restore
    /// exactly its source Entities and affected Claims, carry Evidence,
    /// and be recorded by a different Event.
    #[allow(clippy::too_many_arguments)]
    pub fn compensate(
        split_id: SplitId,
        source_event_id: EventId,
        site_id: SiteId,
        reversed_merge: &EntityMerge,
        source_entity_id: EntityId,
        target_entity_ids: Vec<EntityId>,
        evidence_segment_ids: Vec<EvidenceSegmentId>,
        actor_id: ActorId,
        confidence: f64,
        affected_claim_ids: Vec<ClaimId>,
    ) -> Result<Self, EntityError> {
        validate_split_targets(&target_entity_ids)?;
        validate_unique_evidence(&evidence_segment_ids)?;
        validate_unique_claims(&affected_claim_ids)?;
        let confidence = Probability::new(confidence)?;
        if site_id != reversed_merge.site_id {
            return Err(EntityError::HistorySiteMismatch);
        }
        if source_event_id == reversed_merge.source_event_id
            || source_event_id == reversed_merge.observation_event_id
        {
            return Err(EntityError::ReusedHistoryEvent);
        }
        let targets = target_entity_ids.iter().copied().collect::<BTreeSet<_>>();
        let merge_sources = reversed_merge
            .sources
            .iter()
            .map(|source| source.entity_id)
            .collect::<BTreeSet<_>>();
        let claims = affected_claim_ids.iter().copied().collect::<BTreeSet<_>>();
        let merge_claims = reversed_merge
            .affected_claim_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if source_entity_id != reversed_merge.target_entity_id
            || targets != merge_sources
            || claims != merge_claims
        {
            return Err(EntityError::SplitDoesNotReverseMerge);
        }
        Ok(Self {
            split_id,
            source_event_id,
            site_id,
            reversed_merge_id: reversed_merge.merge_id,
            source_entity_id,
            target_entity_ids,
            evidence_segment_ids,
            actor_id,
            confidence,
            affected_claim_ids,
        })
    }

    /// Durable split identity.
    #[must_use]
    pub const fn split_id(&self) -> SplitId {
        self.split_id
    }

    /// Event that recorded this compensation.
    #[must_use]
    pub const fn source_event_id(&self) -> EventId {
        self.source_event_id
    }

    /// Owning site identity.
    #[must_use]
    pub const fn site_id(&self) -> SiteId {
        self.site_id
    }

    /// Exact merge identity being reversed.
    #[must_use]
    pub const fn reversed_merge_id(&self) -> MergeId {
        self.reversed_merge_id
    }

    /// The merge target being split.
    #[must_use]
    pub const fn source_entity_id(&self) -> EntityId {
        self.source_entity_id
    }

    /// Iterates over restored source Entities in recorded order.
    #[must_use]
    pub fn target_entity_ids(&self) -> impl ExactSizeIterator<Item = &EntityId> {
        self.target_entity_ids.iter()
    }

    /// Iterates over compensation Evidence in recorded order.
    #[must_use]
    pub fn evidence_segment_ids(&self) -> impl ExactSizeIterator<Item = &EvidenceSegmentId> {
        self.evidence_segment_ids.iter()
    }

    /// Actor that recorded the compensation.
    #[must_use]
    pub const fn actor_id(&self) -> ActorId {
        self.actor_id
    }

    /// Exact validated split confidence.
    #[must_use]
    pub const fn confidence(&self) -> f64 {
        self.confidence.get()
    }

    /// Iterates over exactly reprojected Claims in recorded order.
    #[must_use]
    pub fn affected_claim_ids(&self) -> impl ExactSizeIterator<Item = &ClaimId> {
        self.affected_claim_ids.iter()
    }
}

fn validate_merge_sources(sources: &[MergeSource], target: EntityId) -> Result<(), EntityError> {
    if sources.is_empty() || sources.len() > MAX_ENTITY_HISTORY_LINKS {
        return Err(EntityError::InvalidMergeSourceCount);
    }
    let mut unique = BTreeSet::new();
    for source in sources {
        if source.entity_id == target {
            return Err(EntityError::SelfMerge);
        }
        if !unique.insert(source.entity_id) {
            return Err(EntityError::DuplicateMergeSource);
        }
    }
    Ok(())
}

fn validate_split_targets(targets: &[EntityId]) -> Result<(), EntityError> {
    if targets.is_empty() || targets.len() > MAX_ENTITY_HISTORY_LINKS {
        return Err(EntityError::InvalidSplitTargetCount);
    }
    let mut unique = BTreeSet::new();
    if targets.iter().any(|target| !unique.insert(*target)) {
        return Err(EntityError::DuplicateSplitTarget);
    }
    Ok(())
}

fn validate_unique_claims(claims: &[ClaimId]) -> Result<(), EntityError> {
    if claims.is_empty() || claims.len() > MAX_ENTITY_HISTORY_LINKS {
        return Err(EntityError::InvalidAffectedClaimCount);
    }
    let mut unique = BTreeSet::new();
    if claims.iter().any(|claim| !unique.insert(*claim)) {
        return Err(EntityError::DuplicateAffectedClaim);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        ActorId, AliasId, AliasKind, AutomaticMergeDecision, Entity, EntityAlias, EntityError,
        EntityId, EntityStatus, EntityType, EventId, EvidenceSegmentId, HumanIdentityOutcome,
        HypothesisId, IdentityCandidate, IdentityCandidateProbability, IdentityHypothesis,
        IdentityHypothesisStatus, IdentityResolution, MergeDecisionBasis, MergeId, MergePolicy,
        MergeSource, PrivacyScope, ProbabilityTolerance, ResolutionId, ScopeValue, SiteId, SplitId,
    };

    #[test]
    fn identifiers_require_rfc4122_uuid_v7_bytes() {
        assert!(EntityId::from_bytes(uuid_v7(1)).is_ok());
        assert_eq!(
            EntityId::from_bytes([0; 16]),
            Err(EntityError::InvalidUuidV7)
        );

        let mut wrong_variant = uuid_v7(2);
        wrong_variant[8] = 0b1100_0000;
        assert_eq!(
            EntityId::from_bytes(wrong_variant),
            Err(EntityError::InvalidUuidV7)
        );
    }

    #[test]
    fn entity_contract_is_closed_and_preserves_exact_nonempty_scope() {
        let privacy_scope = PrivacyScope::new(vec![
            ScopeValue::new("household").expect("scope"),
            ScopeValue::new("Household").expect("exact scope"),
        ])
        .expect("privacy scope");
        let entity = Entity::new(
            EntityId::from_bytes(uuid_v7(1)).expect("entity"),
            SiteId::from_bytes(uuid_v7(2)).expect("site"),
            EntityType::ObjectInstance,
            EntityStatus::Unresolved,
            None,
            privacy_scope,
        )
        .expect("entity");

        assert_eq!(entity.entity_type().as_str(), "OBJECT_INSTANCE");
        assert_eq!(entity.status().as_str(), "UNRESOLVED");
        assert_eq!(
            entity
                .privacy_scope()
                .values()
                .map(ScopeValue::as_str)
                .collect::<Vec<_>>(),
            ["household", "Household"]
        );
        assert_eq!(
            EntityType::try_from("future_type"),
            Err(EntityError::UnknownEntityType)
        );
        assert_eq!(EntityStatus::try_from("ACTIVE"), Ok(EntityStatus::Active));
        assert_eq!(AliasKind::Rfid.as_str(), "RFID");
        assert_eq!(
            IdentityHypothesisStatus::try_from("REJECTED"),
            Ok(IdentityHypothesisStatus::Rejected)
        );
    }

    #[test]
    fn scope_rejects_empty_collections_values_and_duplicates() {
        assert_eq!(ScopeValue::new(""), Err(EntityError::InvalidScopeValue));
        assert_eq!(
            ScopeValue::new(" household"),
            Err(EntityError::InvalidScopeValue)
        );
        assert_eq!(
            ScopeValue::new("house\nold"),
            Err(EntityError::InvalidScopeValue)
        );
        for hostile in [
            "house hold",
            "house\u{00a0}hold",
            "house\u{200b}hold",
            "house\u{202e}hold",
            "houséhold",
        ] {
            assert_eq!(
                ScopeValue::new(hostile),
                Err(EntityError::InvalidScopeValue),
                "hostile or non-ASCII Scope token must fail closed"
            );
        }
        assert!(ScopeValue::new("HOUSEHOLD:*").is_ok());
        assert_eq!(
            PrivacyScope::new(Vec::new()),
            Err(EntityError::EmptyPrivacyScope)
        );
        let repeated = ScopeValue::new("household").expect("scope");
        assert_eq!(
            PrivacyScope::new(vec![repeated.clone(), repeated]),
            Err(EntityError::DuplicateScopeValue)
        );
        let too_many = (0..=super::MAX_SCOPE_VALUES)
            .map(|index| ScopeValue::new(format!("scope-{index}")).expect("scope"))
            .collect();
        assert_eq!(
            PrivacyScope::new(too_many),
            Err(EntityError::TooManyScopeValues)
        );
    }

    #[test]
    fn merge_target_and_alias_rehydration_fail_closed() {
        let entity_id = EntityId::from_bytes(uuid_v7(1)).expect("entity");
        let target = EntityId::from_bytes(uuid_v7(2)).expect("target");
        let site = SiteId::from_bytes(uuid_v7(3)).expect("site");
        let scope = || {
            PrivacyScope::new(vec![ScopeValue::new("household").expect("scope")])
                .expect("privacy scope")
        };
        assert_eq!(
            Entity::new(
                entity_id,
                site,
                EntityType::ObjectInstance,
                EntityStatus::Merged,
                None,
                scope(),
            ),
            Err(EntityError::InvalidMergeTarget)
        );
        let merged = Entity::new(
            entity_id,
            site,
            EntityType::ObjectInstance,
            EntityStatus::Merged,
            Some(target),
            scope(),
        )
        .expect("merged Entity");
        assert_eq!(merged.merge_target(), Some(target));

        let alias = EntityAlias::new(
            AliasId::from_bytes(uuid_v7(4)).expect("alias"),
            site,
            entity_id,
            AliasKind::Barcode,
            " 01234 ",
            scope(),
            EventId::from_bytes(uuid_v7(5)).expect("event"),
            1,
        )
        .expect("alias");
        assert_eq!(alias.value(), " 01234 ");
        assert_eq!(alias.version(), 1);
        assert_eq!(
            EntityAlias::new(
                AliasId::from_bytes(uuid_v7(4)).expect("alias"),
                site,
                entity_id,
                AliasKind::Barcode,
                "barcode",
                scope(),
                EventId::from_bytes(uuid_v7(5)).expect("event"),
                0,
            ),
            Err(EntityError::InvalidAliasVersion)
        );
    }

    #[test]
    fn unresolved_hypothesis_preserves_observation_candidate_lineage() {
        let observation = EventId::from_bytes(uuid_v7(1)).expect("event");
        let observed = EntityId::from_bytes(uuid_v7(2)).expect("observed entity");
        let known = EntityId::from_bytes(uuid_v7(3)).expect("known entity");
        let tolerance = ProbabilityTolerance::new(0.000_001).expect("tolerance");
        let hypothesis = IdentityHypothesis::new(
            HypothesisId::from_bytes(uuid_v7(6)).expect("hypothesis"),
            observation,
            observed,
            ActorId::from_bytes(uuid_v7(4)).expect("actor"),
            IdentityHypothesisStatus::Unresolved,
            vec![
                IdentityCandidateProbability::new(IdentityCandidate::Known(known), 0.61)
                    .expect("known candidate"),
                IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.39)
                    .expect("new candidate"),
            ],
            vec![EvidenceSegmentId::from_bytes(uuid_v7(7)).expect("evidence")],
            tolerance,
        )
        .expect("valid unresolved hypothesis");

        assert_eq!(hypothesis.observation_event_id(), observation);
        assert_eq!(hypothesis.observed_entity_id(), observed);
        assert_eq!(hypothesis.status(), IdentityHypothesisStatus::Unresolved);
        assert_eq!(hypothesis.probability_tolerance(), tolerance);
        assert_eq!(hypothesis.candidates().len(), 2);
        assert!(hypothesis
            .candidates()
            .any(|candidate| candidate.candidate() == IdentityCandidate::NewEntity));

        let rehydrated_with_different_tolerance = IdentityHypothesis::new(
            hypothesis.hypothesis_id(),
            observation,
            observed,
            hypothesis.proposed_by_actor_id(),
            IdentityHypothesisStatus::Unresolved,
            hypothesis.candidates().copied().collect(),
            hypothesis.evidence_segment_ids().copied().collect(),
            ProbabilityTolerance::new(0.0).expect("zero tolerance"),
        )
        .expect("same exact distribution remains valid");
        assert_ne!(hypothesis, rehydrated_with_different_tolerance);
    }

    #[test]
    fn hypothesis_rejects_invalid_distribution_or_candidate_identity() {
        let known = EntityId::from_bytes(uuid_v7(3)).expect("known entity");
        let duplicate = vec![
            IdentityCandidateProbability::new(IdentityCandidate::Known(known), 0.5)
                .expect("candidate"),
            IdentityCandidateProbability::new(IdentityCandidate::Known(known), 0.25)
                .expect("duplicate"),
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.25).expect("new"),
        ];
        assert_eq!(
            hypothesis(duplicate),
            Err(EntityError::DuplicateIdentityCandidate)
        );
        assert_eq!(
            hypothesis(vec![IdentityCandidateProbability::new(
                IdentityCandidate::Known(known),
                1.0
            )
            .expect("known")]),
            Err(EntityError::MissingNewEntityCandidate)
        );
        assert_eq!(
            hypothesis(vec![
                IdentityCandidateProbability::new(IdentityCandidate::Known(known), 0.2)
                    .expect("known"),
                IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.2).expect("new"),
            ]),
            Err(EntityError::InvalidProbabilityMass)
        );
        assert_eq!(
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, f64::NAN),
            Err(EntityError::InvalidProbability)
        );
        assert_eq!(
            ProbabilityTolerance::new(1.0),
            Err(EntityError::InvalidProbabilityTolerance)
        );
        assert!(ProbabilityTolerance::new(super::MAX_PROBABILITY_TOLERANCE).is_ok());
        assert_eq!(
            ProbabilityTolerance::new(super::MAX_PROBABILITY_TOLERANCE + f64::EPSILON),
            Err(EntityError::InvalidProbabilityTolerance)
        );
        let observed = EntityId::from_bytes(uuid_v7(2)).expect("observed entity");
        assert_eq!(
            hypothesis(vec![
                candidate(observed, 0.5),
                IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.5).expect("new"),
            ]),
            Err(EntityError::ObservedEntityCandidate)
        );
    }

    #[test]
    fn automatic_merge_fails_closed_below_threshold_and_on_ties() {
        let first = EntityId::from_bytes(uuid_v7(3)).expect("first");
        let second = EntityId::from_bytes(uuid_v7(4)).expect("second");
        let strict = MergePolicy::new(
            0.8,
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
        .expect("policy");
        let permissive = MergePolicy::new(
            0.6,
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
        .expect("policy");
        let below = hypothesis(vec![
            candidate(first, 0.79),
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.21).expect("new"),
        ])
        .expect("hypothesis");
        let unique = hypothesis(vec![
            candidate(first, 0.61),
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.39).expect("new"),
        ])
        .expect("hypothesis");
        let tied = hypothesis(vec![
            candidate(first, 0.4),
            candidate(second, 0.4),
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.2).expect("new"),
        ])
        .expect("hypothesis");

        assert_eq!(
            strict.automatic_merge(&below),
            AutomaticMergeDecision::RemainUnresolved
        );
        assert_eq!(
            permissive.automatic_merge(&unique),
            AutomaticMergeDecision::MergeInto(first)
        );
        assert_eq!(
            permissive.automatic_merge(&tied),
            AutomaticMergeDecision::RemainUnresolved
        );
    }

    #[test]
    fn merge_and_compensating_split_preserve_append_only_lineage() {
        let site = SiteId::from_bytes(uuid_v7(1)).expect("site");
        let first = EntityId::from_bytes(uuid_v7(2)).expect("source");
        let target = EntityId::from_bytes(uuid_v7(4)).expect("target");
        let evidence = EvidenceSegmentId::from_bytes(uuid_v7(5)).expect("evidence");
        let claim = super::ClaimId::from_bytes(uuid_v7(6)).expect("claim");
        let source_hypothesis = hypothesis_for_merge(first, target);
        let merge = super::EntityMerge::new(
            MergeId::from_bytes(uuid_v7(7)).expect("merge"),
            EventId::from_bytes(uuid_v7(8)).expect("event"),
            &source_hypothesis,
            merge_policy(),
            site,
            vec![MergeSource::new(first, EntityStatus::Unresolved).expect("source")],
            target,
            vec![evidence],
            ActorId::from_bytes(uuid_v7(9)).expect("actor"),
            0.9,
            vec![claim],
        )
        .expect("merge");
        let split = super::EntitySplit::compensate(
            SplitId::from_bytes(uuid_v7(10)).expect("split"),
            EventId::from_bytes(uuid_v7(11)).expect("event"),
            site,
            &merge,
            target,
            vec![first],
            vec![EvidenceSegmentId::from_bytes(uuid_v7(12)).expect("evidence")],
            ActorId::from_bytes(uuid_v7(13)).expect("actor"),
            1.0,
            vec![claim],
        )
        .expect("compensating split");

        assert_eq!(
            merge
                .sources()
                .map(MergeSource::entity_id)
                .collect::<Vec<_>>(),
            [first]
        );
        assert_eq!(
            merge.observation_event_id(),
            source_hypothesis.observation_event_id()
        );
        assert_eq!(merge.target_entity_id(), target);
        assert_eq!(split.reversed_merge_id(), merge.merge_id());
        assert_eq!(split.source_entity_id(), target);
        assert_eq!(
            split.target_entity_ids().copied().collect::<Vec<_>>(),
            [first]
        );
        assert_eq!(
            split.affected_claim_ids().copied().collect::<Vec<_>>(),
            [claim]
        );
    }

    #[test]
    fn merge_rejects_empty_duplicate_or_self_references() {
        let target = EntityId::from_bytes(uuid_v7(4)).expect("target");
        assert_eq!(
            merge(Vec::new(), target),
            Err(EntityError::InvalidMergeSourceCount)
        );
        assert_eq!(merge(vec![target], target), Err(EntityError::SelfMerge));
        let source = EntityId::from_bytes(uuid_v7(2)).expect("source");
        assert_eq!(
            merge(vec![source, source], target),
            Err(EntityError::DuplicateMergeSource)
        );
        let another = EntityId::from_bytes(uuid_v7(3)).expect("another source");
        assert_eq!(
            merge(vec![source, another], target),
            Err(EntityError::AutomaticMergeNotAuthorized)
        );
    }

    #[test]
    fn merge_sources_retain_only_reversible_prior_statuses() {
        let source = EntityId::from_bytes(uuid_v7(2)).expect("source");
        let active = MergeSource::new(source, EntityStatus::Active).expect("active source");
        assert_eq!(active.entity_id(), source);
        assert_eq!(active.prior_status(), EntityStatus::Active);
        assert!(MergeSource::new(source, EntityStatus::Unresolved).is_ok());
        for irreversible in [
            EntityStatus::Merged,
            EntityStatus::Split,
            EntityStatus::Retired,
            EntityStatus::Redacted,
        ] {
            assert_eq!(
                MergeSource::new(source, irreversible),
                Err(EntityError::InvalidMergeSourceStatus)
            );
        }
        let target = EntityId::from_bytes(uuid_v7(4)).expect("target");
        assert_eq!(
            merge_record(vec![active], target),
            Err(EntityError::AutomaticMergeNotAuthorized)
        );
    }

    #[test]
    fn merge_binds_threshold_tolerance_and_selected_candidate_confidence() {
        let source = EntityId::from_bytes(uuid_v7(2)).expect("source");
        let target = EntityId::from_bytes(uuid_v7(4)).expect("target");
        let source_hypothesis = hypothesis_for_merge(source, target);
        let args = || {
            (
                MergeId::from_bytes(uuid_v7(7)).expect("merge"),
                EventId::from_bytes(uuid_v7(8)).expect("event"),
                SiteId::from_bytes(uuid_v7(1)).expect("site"),
                vec![MergeSource::new(source, EntityStatus::Unresolved).expect("source")],
                vec![EvidenceSegmentId::from_bytes(uuid_v7(5)).expect("evidence")],
                ActorId::from_bytes(uuid_v7(9)).expect("actor"),
                vec![super::ClaimId::from_bytes(uuid_v7(6)).expect("claim")],
            )
        };
        let (merge_id, event_id, site_id, sources, evidence, actor, claims) = args();
        let below = MergePolicy::new(
            0.95,
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
        .expect("policy");
        assert_eq!(
            super::EntityMerge::new(
                merge_id,
                event_id,
                &source_hypothesis,
                below,
                site_id,
                sources,
                target,
                evidence,
                actor,
                0.9,
                claims,
            ),
            Err(EntityError::MergeConfidenceBelowThreshold)
        );

        let (merge_id, event_id, site_id, sources, evidence, actor, claims) = args();
        assert_eq!(
            super::EntityMerge::new(
                merge_id,
                event_id,
                &source_hypothesis,
                merge_policy(),
                site_id,
                sources,
                target,
                evidence,
                actor,
                0.8,
                claims,
            ),
            Err(EntityError::MergeConfidenceMismatch)
        );

        let (merge_id, event_id, site_id, sources, evidence, actor, claims) = args();
        let threshold_above_confidence = MergePolicy::new(
            0.900_000_5,
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
        .expect("policy");
        assert_eq!(
            super::EntityMerge::new(
                merge_id,
                event_id,
                &source_hypothesis,
                threshold_above_confidence,
                site_id,
                sources,
                target,
                evidence,
                actor,
                0.9,
                claims,
            ),
            Err(EntityError::MergeConfidenceBelowThreshold)
        );
    }

    #[test]
    fn human_resolution_preserves_every_outcome_without_forcing_identity() {
        let observed = EntityId::from_bytes(uuid_v7(2)).expect("observed");
        let target = EntityId::from_bytes(uuid_v7(4)).expect("target");
        let hypothesis = hypothesis_for_merge(observed, target);
        let resolution = |outcome| {
            IdentityResolution::new(
                ResolutionId::from_bytes(uuid_v7(18)).expect("resolution"),
                EventId::from_bytes(uuid_v7(19)).expect("event"),
                ActorId::from_bytes(uuid_v7(20)).expect("actor"),
                &hypothesis,
                outcome,
            )
        };

        let unresolved = resolution(HumanIdentityOutcome::RemainUnresolved).expect("unresolved");
        assert_eq!(unresolved.selected_probability(), None);
        let confirmed = resolution(HumanIdentityOutcome::ConfirmNewEntity).expect("new entity");
        assert_eq!(confirmed.selected_probability(), Some(0.1));
        let merged = resolution(HumanIdentityOutcome::MergeExistingEntity(target)).expect("merge");
        assert_eq!(merged.selected_probability(), Some(0.9));
        assert_eq!(
            merged.outcome(),
            HumanIdentityOutcome::MergeExistingEntity(target)
        );

        let absent = EntityId::from_bytes(uuid_v7(21)).expect("absent");
        assert_eq!(
            resolution(HumanIdentityOutcome::MergeExistingEntity(absent)),
            Err(EntityError::IdentityResolutionCandidateMissing)
        );
    }

    #[test]
    fn human_merge_uses_the_recorded_candidate_probability_without_automatic_threshold() {
        let site = SiteId::from_bytes(uuid_v7(1)).expect("site");
        let source = EntityId::from_bytes(uuid_v7(2)).expect("source");
        let target = EntityId::from_bytes(uuid_v7(4)).expect("target");
        let hypothesis = IdentityHypothesis::new(
            HypothesisId::from_bytes(uuid_v7(14)).expect("hypothesis"),
            EventId::from_bytes(uuid_v7(15)).expect("observation"),
            source,
            ActorId::from_bytes(uuid_v7(16)).expect("actor"),
            IdentityHypothesisStatus::Unresolved,
            vec![
                candidate(target, 0.2),
                IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.8).expect("new"),
            ],
            vec![EvidenceSegmentId::from_bytes(uuid_v7(17)).expect("evidence")],
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
        .expect("hypothesis");
        let resolution = IdentityResolution::new(
            ResolutionId::from_bytes(uuid_v7(18)).expect("resolution"),
            EventId::from_bytes(uuid_v7(19)).expect("event"),
            ActorId::from_bytes(uuid_v7(20)).expect("actor"),
            &hypothesis,
            HumanIdentityOutcome::MergeExistingEntity(target),
        )
        .expect("resolution");
        let merge = super::EntityMerge::human(
            MergeId::from_bytes(uuid_v7(21)).expect("merge"),
            &resolution,
            &hypothesis,
            site,
            vec![MergeSource::new(source, EntityStatus::Unresolved).expect("source")],
            vec![EvidenceSegmentId::from_bytes(uuid_v7(17)).expect("evidence")],
            vec![super::ClaimId::from_bytes(uuid_v7(6)).expect("claim")],
        )
        .expect("human merge");

        assert_eq!(merge.decision_basis(), MergeDecisionBasis::Human);
        assert_eq!(merge.resolution_id(), Some(resolution.resolution_id()));
        assert_eq!(merge.automatic_merge_policy(), None);
        assert!((merge.confidence() - 0.2).abs() < f64::EPSILON);

        let split = super::EntitySplit::compensate(
            SplitId::from_bytes(uuid_v7(22)).expect("split"),
            EventId::from_bytes(uuid_v7(23)).expect("compensation event"),
            site,
            &merge,
            target,
            vec![source],
            vec![EvidenceSegmentId::from_bytes(uuid_v7(24)).expect("review evidence")],
            resolution.actor_id(),
            merge.confidence(),
            merge.affected_claim_ids().copied().collect(),
        )
        .expect("incorrect twin-object merge should be exactly reversible");
        assert_eq!(split.reversed_merge_id(), merge.merge_id());
        assert_eq!(
            split.target_entity_ids().copied().collect::<Vec<_>>(),
            vec![source]
        );
    }

    #[test]
    fn split_must_restore_exact_merge_sources_and_affected_claims() {
        let site = SiteId::from_bytes(uuid_v7(1)).expect("site");
        let source = EntityId::from_bytes(uuid_v7(2)).expect("source");
        let target = EntityId::from_bytes(uuid_v7(4)).expect("target");
        let merge = merge(vec![source], target).expect("merge");
        let wrong = EntityId::from_bytes(uuid_v7(3)).expect("wrong target");
        assert_eq!(
            super::EntitySplit::compensate(
                SplitId::from_bytes(uuid_v7(10)).expect("split"),
                EventId::from_bytes(uuid_v7(11)).expect("event"),
                site,
                &merge,
                target,
                vec![wrong],
                vec![EvidenceSegmentId::from_bytes(uuid_v7(12)).expect("evidence")],
                ActorId::from_bytes(uuid_v7(13)).expect("actor"),
                1.0,
                merge.affected_claim_ids().copied().collect(),
            ),
            Err(EntityError::SplitDoesNotReverseMerge)
        );
        assert_eq!(
            super::EntitySplit::compensate(
                SplitId::from_bytes(uuid_v7(10)).expect("split"),
                merge.observation_event_id(),
                site,
                &merge,
                target,
                vec![source],
                vec![EvidenceSegmentId::from_bytes(uuid_v7(12)).expect("evidence")],
                ActorId::from_bytes(uuid_v7(13)).expect("actor"),
                1.0,
                merge.affected_claim_ids().copied().collect(),
            ),
            Err(EntityError::ReusedHistoryEvent)
        );
    }

    fn merge(sources: Vec<EntityId>, target: EntityId) -> Result<super::EntityMerge, EntityError> {
        let sources = sources
            .into_iter()
            .map(|entity_id| MergeSource::new(entity_id, EntityStatus::Unresolved).expect("source"))
            .collect();
        merge_record(sources, target)
    }

    fn merge_record(
        sources: Vec<MergeSource>,
        target: EntityId,
    ) -> Result<super::EntityMerge, EntityError> {
        let mut observed = sources.first().map_or_else(
            || EntityId::from_bytes(uuid_v7(2)).expect("fallback observed Entity"),
            MergeSource::entity_id,
        );
        if observed == target {
            observed = EntityId::from_bytes(uuid_v7(2)).expect("distinct observed Entity");
        }
        let source_hypothesis = hypothesis_for_merge(observed, target);
        super::EntityMerge::new(
            MergeId::from_bytes(uuid_v7(7)).expect("merge"),
            EventId::from_bytes(uuid_v7(8)).expect("event"),
            &source_hypothesis,
            merge_policy(),
            SiteId::from_bytes(uuid_v7(1)).expect("site"),
            sources,
            target,
            vec![EvidenceSegmentId::from_bytes(uuid_v7(5)).expect("evidence")],
            ActorId::from_bytes(uuid_v7(9)).expect("actor"),
            0.9,
            vec![super::ClaimId::from_bytes(uuid_v7(6)).expect("claim")],
        )
    }

    fn hypothesis_for_merge(observed: EntityId, target: EntityId) -> IdentityHypothesis {
        IdentityHypothesis::new(
            HypothesisId::from_bytes(uuid_v7(14)).expect("hypothesis"),
            EventId::from_bytes(uuid_v7(15)).expect("observation"),
            observed,
            ActorId::from_bytes(uuid_v7(16)).expect("actor"),
            IdentityHypothesisStatus::Unresolved,
            vec![
                candidate(target, 0.9),
                IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.1).expect("new"),
            ],
            vec![EvidenceSegmentId::from_bytes(uuid_v7(17)).expect("evidence")],
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
        .expect("source hypothesis")
    }

    fn merge_policy() -> MergePolicy {
        MergePolicy::new(
            0.8,
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
        .expect("policy")
    }

    fn hypothesis(
        candidates: Vec<IdentityCandidateProbability>,
    ) -> Result<IdentityHypothesis, EntityError> {
        IdentityHypothesis::new(
            HypothesisId::from_bytes(uuid_v7(6)).expect("hypothesis"),
            EventId::from_bytes(uuid_v7(1)).expect("event"),
            EntityId::from_bytes(uuid_v7(2)).expect("observed"),
            ActorId::from_bytes(uuid_v7(5)).expect("actor"),
            IdentityHypothesisStatus::Unresolved,
            candidates,
            vec![EvidenceSegmentId::from_bytes(uuid_v7(7)).expect("evidence")],
            ProbabilityTolerance::new(0.000_001).expect("tolerance"),
        )
    }

    fn candidate(entity_id: EntityId, probability: f64) -> IdentityCandidateProbability {
        IdentityCandidateProbability::new(IdentityCandidate::Known(entity_id), probability)
            .expect("candidate")
    }

    const fn uuid_v7(suffix: u8) -> [u8; 16] {
        [
            0x01, 0x92, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix,
        ]
    }
}
