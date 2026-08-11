//! Pure immutable Claim-lineage and Evidence-relation invariants.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use prost::Message;

use crate::claim::{
    AuthorityReceipt, ClaimProvenance, RecordedTime, ScopeId, Sha256Digest, StructuredValue,
    MAX_STRUCTURED_VALUE_BYTES,
};
use crate::entity::{ClaimId, EventId, ScopeValue, SiteId};

/// Highest zero-based Event evidence-reference ordinal admitted by M1-005.
pub const MAX_EVENT_EVIDENCE_REFERENCE_ORDINAL: u32 = 255;
/// Maximum internal canonical bytes for either relation append shape.
pub const MAX_CANONICAL_EDGE_BYTES: usize = MAX_STRUCTURED_VALUE_BYTES + 8 * 1024;

/// Stable failures at the immutable Claim-edge domain seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ClaimEdgeError {
    /// An Edge identifier was not an RFC 4122-variant `UUIDv7`.
    InvalidUuidV7,
    /// A persisted Claim-relation kind was outside the closed internal set.
    UnknownClaimRelationKind,
    /// A persisted Evidence-relation kind was outside the closed internal set.
    UnknownEvidenceRelationKind,
    /// An Event evidence-reference ordinal exceeded the admitted Event bound.
    EvidenceReferenceOrdinalOutOfRange,
    /// A Claim relation attempted to relate one Claim to itself.
    SelfLoop,
}

impl Display for ClaimEdgeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidUuidV7 => "claim edge identifier is not UUIDv7",
            Self::UnknownClaimRelationKind => "claim relation kind is unknown",
            Self::UnknownEvidenceRelationKind => "claim evidence relation kind is unknown",
            Self::EvidenceReferenceOrdinalOutOfRange => {
                "claim evidence reference ordinal is out of range"
            }
            Self::SelfLoop => "claim relation cannot be a self-loop",
        })
    }
}

impl Error for ClaimEdgeError {}

/// A validated immutable Claim-lineage or Evidence-relation identity.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EdgeId([u8; 16]);

impl EdgeId {
    /// Validates and retains an RFC 4122-variant `UUIDv7`.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimEdgeError::InvalidUuidV7`] for any other byte layout.
    pub const fn from_bytes(bytes: [u8; 16]) -> Result<Self, ClaimEdgeError> {
        if bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2 {
            Ok(Self(bytes))
        } else {
            Err(ClaimEdgeError::InvalidUuidV7)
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

impl Debug for EdgeId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("EdgeId([REDACTED])")
    }
}

/// Directed-cycle family used by traversal and storage cycle guards.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ClaimCycleFamily {
    /// `SUPERSEDES` and `CORRECTS` replacement history.
    Replacement,
    /// `DERIVED_FROM` and `DEPENDS_ON` input lineage.
    Dependency,
    /// `SUPPORTS` epistemic support lineage.
    Support,
    /// `NARROWS_SCOPE_OF` scope refinement lineage.
    Scope,
}

impl ClaimCycleFamily {
    /// Exact database spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Replacement => "REPLACEMENT",
            Self::Dependency => "DEPENDENCY",
            Self::Support => "SUPPORT",
            Self::Scope => "SCOPE",
        }
    }
}

/// Typed relationship between two immutable Claims.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ClaimRelationKind {
    /// The source Claim supplies support for the target Claim.
    Supports,
    /// The two Claims contradict each other; endpoints are canonically ordered.
    Contradicts,
    /// The source Claim supersedes the target Claim without deleting it.
    Supersedes,
    /// The source Claim corrects the target Claim without deleting it.
    Corrects,
    /// The source Claim was derived from the upstream target Claim.
    DerivedFrom,
    /// The source Claim depends on the target Claim as a premise.
    DependsOn,
    /// The two Claims express the same proposition; endpoints are canonically ordered.
    SamePropositionAs,
    /// The source Claim narrows the applicability scope of the target Claim.
    NarrowsScopeOf,
}

impl ClaimRelationKind {
    /// Exact internal wire and database spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Supports => "SUPPORTS",
            Self::Contradicts => "CONTRADICTS",
            Self::Supersedes => "SUPERSEDES",
            Self::Corrects => "CORRECTS",
            Self::DerivedFrom => "DERIVED_FROM",
            Self::DependsOn => "DEPENDS_ON",
            Self::SamePropositionAs => "SAME_PROPOSITION_AS",
            Self::NarrowsScopeOf => "NARROWS_SCOPE_OF",
        }
    }

    /// Whether endpoint order has no semantic direction and must be canonical.
    #[must_use]
    pub const fn is_symmetric(self) -> bool {
        matches!(self, Self::Contradicts | Self::SamePropositionAs)
    }

    /// Directed graph family in which this kind must remain acyclic.
    #[must_use]
    pub const fn cycle_family(self) -> Option<ClaimCycleFamily> {
        match self {
            Self::Supersedes | Self::Corrects => Some(ClaimCycleFamily::Replacement),
            Self::DerivedFrom | Self::DependsOn => Some(ClaimCycleFamily::Dependency),
            Self::Supports => Some(ClaimCycleFamily::Support),
            Self::NarrowsScopeOf => Some(ClaimCycleFamily::Scope),
            Self::Contradicts | Self::SamePropositionAs => None,
        }
    }

    /// Whether the Hub must reject an edge that closes a directed family cycle.
    #[must_use]
    pub const fn requires_acyclic_graph(self) -> bool {
        self.cycle_family().is_some()
    }
}

impl TryFrom<&str> for ClaimRelationKind {
    type Error = ClaimEdgeError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "SUPPORTS" => Ok(Self::Supports),
            "CONTRADICTS" => Ok(Self::Contradicts),
            "SUPERSEDES" => Ok(Self::Supersedes),
            "CORRECTS" => Ok(Self::Corrects),
            "DERIVED_FROM" => Ok(Self::DerivedFrom),
            "DEPENDS_ON" => Ok(Self::DependsOn),
            "SAME_PROPOSITION_AS" => Ok(Self::SamePropositionAs),
            "NARROWS_SCOPE_OF" => Ok(Self::NarrowsScopeOf),
            _ => Err(ClaimEdgeError::UnknownClaimRelationKind),
        }
    }
}

/// Typed relationship between one Claim and exact Event Evidence.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum EvidenceRelationKind {
    /// The referenced Evidence supports the Claim.
    Supports,
    /// The referenced Evidence contradicts the Claim.
    Contradicts,
    /// The Claim was derived from the referenced Evidence.
    DerivedFrom,
    /// The Claim depends on the referenced Evidence as an input.
    DependsOn,
}

impl EvidenceRelationKind {
    /// Exact internal wire and database spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Supports => "SUPPORTS",
            Self::Contradicts => "CONTRADICTS",
            Self::DerivedFrom => "DERIVED_FROM",
            Self::DependsOn => "DEPENDS_ON",
        }
    }
}

impl TryFrom<&str> for EvidenceRelationKind {
    type Error = ClaimEdgeError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "SUPPORTS" => Ok(Self::Supports),
            "CONTRADICTS" => Ok(Self::Contradicts),
            "DERIVED_FROM" => Ok(Self::DerivedFrom),
            "DEPENDS_ON" => Ok(Self::DependsOn),
            _ => Err(ClaimEdgeError::UnknownEvidenceRelationKind),
        }
    }
}

/// Exact zero-based key of one reference in an immutable Event's Evidence list.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EventEvidenceReferenceKey {
    event_id: EventId,
    reference_ordinal: u32,
}

impl EventEvidenceReferenceKey {
    /// Retains an Event reference only within the M1-005 admitted list bound.
    ///
    /// # Errors
    ///
    /// Returns [`ClaimEdgeError::EvidenceReferenceOrdinalOutOfRange`] above 255.
    pub const fn new(event_id: EventId, reference_ordinal: u32) -> Result<Self, ClaimEdgeError> {
        if reference_ordinal > MAX_EVENT_EVIDENCE_REFERENCE_ORDINAL {
            Err(ClaimEdgeError::EvidenceReferenceOrdinalOutOfRange)
        } else {
            Ok(Self {
                event_id,
                reference_ordinal,
            })
        }
    }

    #[must_use]
    pub const fn event_id(self) -> EventId {
        self.event_id
    }

    #[must_use]
    pub const fn reference_ordinal(self) -> u32 {
        self.reference_ordinal
    }
}

impl Debug for EventEvidenceReferenceKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("EventEvidenceReferenceKey([REDACTED])")
    }
}

/// Exact tenant, Site, and single-purpose admission scope for one edge.
#[derive(Clone, Eq, PartialEq)]
pub struct EdgeScope {
    tenant_id: ScopeId,
    site_id: SiteId,
    purpose: ScopeValue,
}

impl EdgeScope {
    #[must_use]
    pub const fn new(tenant_id: ScopeId, site_id: SiteId, purpose: ScopeValue) -> Self {
        Self {
            tenant_id,
            site_id,
            purpose,
        }
    }

    #[must_use]
    pub const fn tenant_id(&self) -> ScopeId {
        self.tenant_id
    }

    #[must_use]
    pub const fn site_id(&self) -> SiteId {
        self.site_id
    }

    #[must_use]
    pub const fn purpose(&self) -> &ScopeValue {
        &self.purpose
    }
}

/// Required generator provenance plus an optional historical Authority receipt.
#[derive(Clone, Eq, PartialEq)]
pub struct EdgeProvenance {
    claim_provenance: ClaimProvenance,
    authority_receipt: Option<AuthorityReceipt>,
}

impl EdgeProvenance {
    /// Retains the same Event, Actor, and Proposer receipt required for Claims.
    #[must_use]
    pub const fn new(
        claim_provenance: ClaimProvenance,
        authority_receipt: Option<AuthorityReceipt>,
    ) -> Self {
        Self {
            claim_provenance,
            authority_receipt,
        }
    }

    #[must_use]
    pub const fn claim_provenance(&self) -> &ClaimProvenance {
        &self.claim_provenance
    }

    /// Historical receipt only; it never grants current Authority.
    #[must_use]
    pub const fn authority_receipt(&self) -> Option<AuthorityReceipt> {
        self.authority_receipt
    }
}

/// Validated Claim-to-Claim append content before recorder-owned system time.
#[derive(Clone, PartialEq)]
pub struct NewClaimRelation {
    edge_id: EdgeId,
    source_claim_id: ClaimId,
    target_claim_id: ClaimId,
    kind: ClaimRelationKind,
    provenance: EdgeProvenance,
    scope: EdgeScope,
    metadata: StructuredValue,
}

impl NewClaimRelation {
    /// Builds one immutable relation, rejecting self-loops and canonicalizing
    /// endpoint order only for symmetric kinds.
    ///
    /// Directed kinds always mean that `source_claim_id` acts on or derives
    /// from `target_claim_id`, exactly as documented on [`ClaimRelationKind`].
    ///
    /// # Errors
    ///
    /// Returns [`ClaimEdgeError::SelfLoop`] when both Claim IDs are equal.
    pub fn new(
        edge_id: EdgeId,
        mut source_claim_id: ClaimId,
        mut target_claim_id: ClaimId,
        kind: ClaimRelationKind,
        provenance: EdgeProvenance,
        scope: EdgeScope,
        metadata: StructuredValue,
    ) -> Result<Self, ClaimEdgeError> {
        if source_claim_id == target_claim_id {
            return Err(ClaimEdgeError::SelfLoop);
        }
        if kind.is_symmetric() && target_claim_id < source_claim_id {
            std::mem::swap(&mut source_claim_id, &mut target_claim_id);
        }
        Ok(Self {
            edge_id,
            source_claim_id,
            target_claim_id,
            kind,
            provenance,
            scope,
            metadata,
        })
    }

    #[must_use]
    pub const fn edge_id(&self) -> EdgeId {
        self.edge_id
    }

    #[must_use]
    pub const fn source_claim_id(&self) -> ClaimId {
        self.source_claim_id
    }

    #[must_use]
    pub const fn target_claim_id(&self) -> ClaimId {
        self.target_claim_id
    }

    #[must_use]
    pub const fn kind(&self) -> ClaimRelationKind {
        self.kind
    }

    #[must_use]
    pub const fn provenance(&self) -> &EdgeProvenance {
        &self.provenance
    }

    #[must_use]
    pub const fn scope(&self) -> &EdgeScope {
        &self.scope
    }

    #[must_use]
    pub const fn metadata(&self) -> &StructuredValue {
        &self.metadata
    }

    /// Deterministic internal v1 append-content bytes, excluding record time.
    ///
    /// This is not the unreleased Draft EMP `ClaimEdge` encoding: that message
    /// cannot express `CORRECTS`, full provenance, scope, or Authority receipt.
    #[must_use]
    pub fn canonical_v1_bytes(&self) -> Vec<u8> {
        let mut bytes = CanonicalBytes::new();
        bytes.field(b"engram.claim-relation.append.v1");
        bytes.field(self.edge_id.as_bytes());
        bytes.field(self.source_claim_id.as_bytes());
        bytes.field(self.target_claim_id.as_bytes());
        bytes.field(self.kind.as_str().as_bytes());
        bytes.provenance(&self.provenance);
        bytes.scope(&self.scope);
        bytes.field(&self.metadata.as_struct().encode_to_vec());
        let output = bytes.finish();
        debug_assert!(output.len() <= MAX_CANONICAL_EDGE_BYTES);
        output
    }

    /// SHA-256 of [`Self::canonical_v1_bytes`].
    #[must_use]
    pub fn append_fingerprint(&self) -> Sha256Digest {
        Sha256Digest::digest(&self.canonical_v1_bytes())
    }
}

/// Fully recorded immutable Claim-to-Claim relation.
#[derive(Clone, PartialEq)]
pub struct ClaimRelation {
    append_content: NewClaimRelation,
    recorded_at: RecordedTime,
}

impl ClaimRelation {
    /// Finalizes validated append content with recorder-owned system time.
    #[must_use]
    pub const fn record(append_content: NewClaimRelation, recorded_at: RecordedTime) -> Self {
        Self {
            append_content,
            recorded_at,
        }
    }

    #[must_use]
    pub const fn append_content(&self) -> &NewClaimRelation {
        &self.append_content
    }

    #[must_use]
    pub const fn edge_id(&self) -> EdgeId {
        self.append_content.edge_id()
    }

    #[must_use]
    pub const fn source_claim_id(&self) -> ClaimId {
        self.append_content.source_claim_id()
    }

    #[must_use]
    pub const fn target_claim_id(&self) -> ClaimId {
        self.append_content.target_claim_id()
    }

    #[must_use]
    pub const fn kind(&self) -> ClaimRelationKind {
        self.append_content.kind()
    }

    #[must_use]
    pub const fn provenance(&self) -> &EdgeProvenance {
        self.append_content.provenance()
    }

    #[must_use]
    pub const fn scope(&self) -> &EdgeScope {
        self.append_content.scope()
    }

    #[must_use]
    pub const fn metadata(&self) -> &StructuredValue {
        self.append_content.metadata()
    }

    #[must_use]
    pub const fn recorded_at(&self) -> RecordedTime {
        self.recorded_at
    }

    #[must_use]
    pub fn canonical_v1_bytes(&self) -> Vec<u8> {
        self.append_content.canonical_v1_bytes()
    }

    /// The append fingerprint deliberately excludes [`Self::recorded_at`].
    #[must_use]
    pub fn append_fingerprint(&self) -> Sha256Digest {
        self.append_content.append_fingerprint()
    }
}

/// Validated Claim-to-Evidence append content before recorder-owned system time.
#[derive(Clone, PartialEq)]
pub struct NewClaimEvidenceRelation {
    edge_id: EdgeId,
    claim_id: ClaimId,
    evidence_reference: EventEvidenceReferenceKey,
    kind: EvidenceRelationKind,
    provenance: EdgeProvenance,
    scope: EdgeScope,
    metadata: StructuredValue,
}

impl NewClaimEvidenceRelation {
    /// Builds one immutable relation to an exact zero-based Event Evidence entry.
    ///
    /// `SUPPORTS` and `CONTRADICTS` describe what the referenced Evidence does
    /// to the Claim. `DERIVED_FROM` and `DEPENDS_ON` describe what the Claim
    /// does relative to the referenced Evidence.
    #[must_use]
    pub const fn new(
        edge_id: EdgeId,
        claim_id: ClaimId,
        evidence_reference: EventEvidenceReferenceKey,
        kind: EvidenceRelationKind,
        provenance: EdgeProvenance,
        scope: EdgeScope,
        metadata: StructuredValue,
    ) -> Self {
        Self {
            edge_id,
            claim_id,
            evidence_reference,
            kind,
            provenance,
            scope,
            metadata,
        }
    }

    #[must_use]
    pub const fn edge_id(&self) -> EdgeId {
        self.edge_id
    }

    #[must_use]
    pub const fn claim_id(&self) -> ClaimId {
        self.claim_id
    }

    #[must_use]
    pub const fn evidence_reference(&self) -> EventEvidenceReferenceKey {
        self.evidence_reference
    }

    #[must_use]
    pub const fn kind(&self) -> EvidenceRelationKind {
        self.kind
    }

    #[must_use]
    pub const fn provenance(&self) -> &EdgeProvenance {
        &self.provenance
    }

    #[must_use]
    pub const fn scope(&self) -> &EdgeScope {
        &self.scope
    }

    #[must_use]
    pub const fn metadata(&self) -> &StructuredValue {
        &self.metadata
    }

    /// Deterministic internal v1 append-content bytes, excluding record time.
    ///
    /// This is not Draft EMP Protobuf because the current public message has no
    /// Claim-to-Evidence relation shape.
    #[must_use]
    pub fn canonical_v1_bytes(&self) -> Vec<u8> {
        let mut bytes = CanonicalBytes::new();
        bytes.field(b"engram.claim-evidence-relation.append.v1");
        bytes.field(self.edge_id.as_bytes());
        bytes.field(self.claim_id.as_bytes());
        bytes.field(self.evidence_reference.event_id().as_bytes());
        bytes.field(&self.evidence_reference.reference_ordinal().to_be_bytes());
        bytes.field(self.kind.as_str().as_bytes());
        bytes.provenance(&self.provenance);
        bytes.scope(&self.scope);
        bytes.field(&self.metadata.as_struct().encode_to_vec());
        let output = bytes.finish();
        debug_assert!(output.len() <= MAX_CANONICAL_EDGE_BYTES);
        output
    }

    /// SHA-256 of [`Self::canonical_v1_bytes`].
    #[must_use]
    pub fn append_fingerprint(&self) -> Sha256Digest {
        Sha256Digest::digest(&self.canonical_v1_bytes())
    }
}

/// Fully recorded immutable Claim-to-Evidence relation.
#[derive(Clone, PartialEq)]
pub struct ClaimEvidenceRelation {
    append_content: NewClaimEvidenceRelation,
    recorded_at: RecordedTime,
}

impl ClaimEvidenceRelation {
    /// Finalizes validated append content with recorder-owned system time.
    #[must_use]
    pub const fn record(
        append_content: NewClaimEvidenceRelation,
        recorded_at: RecordedTime,
    ) -> Self {
        Self {
            append_content,
            recorded_at,
        }
    }

    #[must_use]
    pub const fn append_content(&self) -> &NewClaimEvidenceRelation {
        &self.append_content
    }

    #[must_use]
    pub const fn edge_id(&self) -> EdgeId {
        self.append_content.edge_id()
    }

    #[must_use]
    pub const fn claim_id(&self) -> ClaimId {
        self.append_content.claim_id()
    }

    #[must_use]
    pub const fn evidence_reference(&self) -> EventEvidenceReferenceKey {
        self.append_content.evidence_reference()
    }

    #[must_use]
    pub const fn kind(&self) -> EvidenceRelationKind {
        self.append_content.kind()
    }

    #[must_use]
    pub const fn provenance(&self) -> &EdgeProvenance {
        self.append_content.provenance()
    }

    #[must_use]
    pub const fn scope(&self) -> &EdgeScope {
        self.append_content.scope()
    }

    #[must_use]
    pub const fn metadata(&self) -> &StructuredValue {
        self.append_content.metadata()
    }

    #[must_use]
    pub const fn recorded_at(&self) -> RecordedTime {
        self.recorded_at
    }

    #[must_use]
    pub fn canonical_v1_bytes(&self) -> Vec<u8> {
        self.append_content.canonical_v1_bytes()
    }

    /// The append fingerprint deliberately excludes [`Self::recorded_at`].
    #[must_use]
    pub fn append_fingerprint(&self) -> Sha256Digest {
        self.append_content.append_fingerprint()
    }
}

impl Debug for EdgeScope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("EdgeScope([REDACTED])")
    }
}

impl Debug for EdgeProvenance {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("EdgeProvenance([REDACTED])")
    }
}

impl Debug for NewClaimRelation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("NewClaimRelation([REDACTED])")
    }
}

impl Debug for ClaimRelation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("ClaimRelation([REDACTED])")
    }
}

impl Debug for NewClaimEvidenceRelation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("NewClaimEvidenceRelation([REDACTED])")
    }
}

impl Debug for ClaimEvidenceRelation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("ClaimEvidenceRelation([REDACTED])")
    }
}

struct CanonicalBytes(Vec<u8>);

impl CanonicalBytes {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn finish(self) -> Vec<u8> {
        self.0
    }

    fn marker(&mut self, present: bool) {
        self.0.push(u8::from(present));
    }

    fn field(&mut self, value: &[u8]) {
        let length = u64::try_from(value.len()).unwrap_or(u64::MAX);
        self.0.extend_from_slice(&length.to_be_bytes());
        self.0.extend_from_slice(value);
    }

    fn provenance(&mut self, value: &EdgeProvenance) {
        let claim = value.claim_provenance();
        let proposer = claim.proposer();
        self.field(claim.source_event_id().as_bytes());
        self.field(claim.proposed_by_actor_id().as_bytes());
        self.field(proposer.proposer_type().as_str().as_bytes());
        self.field(proposer.version().as_str().as_bytes());
        match proposer.model() {
            Some(model) => {
                self.marker(true);
                self.field(model.model_id().as_bytes());
                self.field(model.content_hash().as_bytes());
                self.field(model.input_hash().as_bytes());
                self.field(model.prompt_hash().as_bytes());
            }
            None => self.marker(false),
        }
        match value.authority_receipt() {
            Some(receipt) => {
                self.marker(true);
                self.field(receipt.authority_id().as_bytes());
                self.field(&receipt.epoch().get().to_be_bytes());
            }
            None => self.marker(false),
        }
    }

    fn scope(&mut self, value: &EdgeScope) {
        self.field(value.tenant_id().as_bytes());
        self.field(value.site_id().as_bytes());
        self.field(value.purpose().as_str().as_bytes());
    }
}
