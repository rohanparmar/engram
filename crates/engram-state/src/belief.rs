//! Exact value, lineage, and snapshot outputs for deterministic Belief projection.

use std::{cmp::Ordering, fmt};

use engram_core::{
    claim::{ExactTimestamp, RecordedTime, ScalarValue, Sha256Digest},
    claim_edge::{ClaimRelationKind, EdgeId, EventEvidenceReferenceKey, EvidenceRelationKind},
    entity::ClaimId,
};

/// Version of the pure starter Belief projection contract.
pub const STARTER_BELIEF_PROJECTION_VERSION: &str = "engram-state/starter-belief-projector/v1";
/// Version of the starter `owned_by` adjudication policy.
pub const OWNED_BY_STARTER_ADJUDICATOR_VERSION: &str = "engram-state/owned-by-starter/v1";
/// Stable EMP artifact name for the pure starter projector.
pub const STARTER_PROJECTION_ARTIFACT_NAME: &str = "engram.state.starter-belief-projector";
/// Exact bounded semantic descriptor whose SHA-256 identifies the projection artifact.
pub const STARTER_PROJECTION_ARTIFACT_DESCRIPTOR: &[u8] =
    b"name=engram.state.starter-belief-projector\nversion=engram-state/starter-belief-projector/v1\ninput=canonical-claims+claim-relations+evidence-relations+bound-validator-results\ntarget=subject+predicate+scope+profile+evaluated-at\ntimeline=all-claim-boundaries-half-open\noutput=current+history+complete-lineage\ncanonicalization=length-prefixed-sorted-exact-v1\n";
/// SHA-256 of [`STARTER_PROJECTION_ARTIFACT_DESCRIPTOR`].
pub const STARTER_PROJECTION_ARTIFACT_SHA256: [u8; 32] = [
    0x63, 0xfb, 0x48, 0xfc, 0xcf, 0x88, 0x6a, 0x96, 0x1b, 0xdf, 0x76, 0xd5, 0x56, 0xcd, 0xa0, 0x32,
    0x8a, 0xb8, 0x29, 0xcb, 0x48, 0x44, 0x04, 0x8f, 0x78, 0x64, 0x85, 0x3f, 0x90, 0x5e, 0x5f, 0x52,
];
/// Stable EMP artifact name for the starter `owned_by` adjudicator.
pub const STARTER_ADJUDICATOR_ARTIFACT_NAME: &str = "engram.state.owned-by-starter-adjudicator";
/// Exact bounded semantic descriptor whose SHA-256 identifies the adjudicator artifact.
pub const STARTER_ADJUDICATOR_ARTIFACT_DESCRIPTOR: &[u8] =
    b"name=engram.state.owned-by-starter-adjudicator\nversion=engram-state/owned-by-starter/v1\npredicate=owned_by\nclaim-status=raw+proposed+provisional+corroborated+disputed-eligible;rejected+superseded-contradicted;stale+redacted-unresolved\nbase-required=schema+signature+source-registration-support\ncurrent-required=expiry-support-at-evaluated-at\nunknown=never-promoted\nstatus=zero-unknown+one-provisional+many-disputed\nprobability=max-selected-initial-confidence\nreplacement=corrects-or-supersedes-mask-overlap-only\n";
/// SHA-256 of [`STARTER_ADJUDICATOR_ARTIFACT_DESCRIPTOR`].
pub const STARTER_ADJUDICATOR_ARTIFACT_SHA256: [u8; 32] = [
    0x4a, 0x2f, 0x19, 0xf8, 0x11, 0x76, 0x66, 0x6d, 0x2a, 0xee, 0xb1, 0x16, 0x47, 0xcf, 0xf9, 0x22,
    0x43, 0x28, 0x46, 0xf5, 0x4e, 0xae, 0x51, 0x9b, 0x69, 0x89, 0x74, 0xee, 0xb0, 0x92, 0x76, 0x37,
];

/// Internal Draft world semantics; the existing ownership artifact is unchanged.
pub const WORLD_ADJUDICATOR_VERSION: &str = "engram-state/world-starter/v1";
/// Exact versioned descriptor; changing these semantics requires a new artifact.
pub const WORLD_ADJUDICATOR_DESCRIPTOR: &[u8] = b"name=engram.state.world-starter-adjudicator\nversion=engram-state/world-starter/v1\nparent=engram-state/owned-by-starter/v1@4a2f19f81176666d2aeeb11647cff922432846f54eae519b698974eeb0927637\nentity-profiles=NORMAL_LOCATION_V1:normal_location,OBSERVED_AT_V1:observed_at,INSIDE_V1:inside,ON_V1:on,IN_ROOM_V1:in_room\nboolean-profile=TRAVERSABLE_V1:traversable:finite-world-interval\nvalues=unitless\nevidence=exact-lineage-required-per-claim\ninference=none\nobserved-at=last-seen-anchor-not-eternal-location\nnormal-location=preference-not-observation\n";

/// Receipt for closed evidence-backed world profiles, not a production approval.
#[must_use]
pub fn world_adjudicator_artifact_receipt() -> StarterArtifactReceipt {
    StarterArtifactReceipt::new(
        "engram.state.world-starter-adjudicator",
        WORLD_ADJUDICATOR_VERSION,
        Sha256Digest::digest(WORLD_ADJUDICATOR_DESCRIPTOR).into_bytes(),
    )
}

/// Exact EMP-compatible artifact receipt without an invented UUID identity.
#[derive(Clone, Eq, PartialEq)]
pub struct StarterArtifactReceipt {
    name: &'static str,
    version: &'static str,
    content_hash: Sha256Digest,
}

impl StarterArtifactReceipt {
    const fn new(name: &'static str, version: &'static str, content_hash: [u8; 32]) -> Self {
        Self {
            name,
            version,
            content_hash: Sha256Digest::from_bytes(content_hash),
        }
    }
    /// Stable artifact name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }
    /// Stable semantic artifact version.
    #[must_use]
    pub const fn version(&self) -> &'static str {
        self.version
    }
    /// SHA-256 of the exact public semantic descriptor bytes.
    #[must_use]
    pub const fn content_hash(&self) -> Sha256Digest {
        self.content_hash
    }
}

impl fmt::Debug for StarterArtifactReceipt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("StarterArtifactReceipt([REDACTED])")
    }
}

/// Receipt for the exact-v1 pure projection artifact.
#[must_use]
pub const fn starter_projection_artifact_receipt() -> StarterArtifactReceipt {
    StarterArtifactReceipt::new(
        STARTER_PROJECTION_ARTIFACT_NAME,
        STARTER_BELIEF_PROJECTION_VERSION,
        STARTER_PROJECTION_ARTIFACT_SHA256,
    )
}

/// Receipt for the exact-v1 starter `owned_by` adjudicator artifact.
#[must_use]
pub const fn starter_adjudicator_artifact_receipt() -> StarterArtifactReceipt {
    StarterArtifactReceipt::new(
        STARTER_ADJUDICATOR_ARTIFACT_NAME,
        OWNED_BY_STARTER_ADJUDICATOR_VERSION,
        STARTER_ADJUDICATOR_ARTIFACT_SHA256,
    )
}

/// Exact typed Belief value, compared by its pinned Draft Protobuf bytes.
#[derive(Clone)]
pub struct ExactBeliefValue {
    value: ScalarValue,
    canonical_bytes: Vec<u8>,
    sha256: Sha256Digest,
}

impl ExactBeliefValue {
    /// Retains the Scalar arm without lossy conversion.
    #[must_use]
    pub fn new(value: ScalarValue) -> Self {
        let canonical_bytes = value.draft_protobuf_bytes();
        let sha256 = Sha256Digest::digest(&canonical_bytes);
        Self {
            value,
            canonical_bytes,
            sha256,
        }
    }

    /// Original validated Scalar value.
    #[must_use]
    pub const fn value(&self) -> &ScalarValue {
        &self.value
    }

    /// Exact deterministic Draft Protobuf bytes.
    #[must_use]
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_bytes
    }

    /// SHA-256 of the exact canonical bytes.
    #[must_use]
    pub const fn sha256(&self) -> Sha256Digest {
        self.sha256
    }
}

impl PartialEq for ExactBeliefValue {
    fn eq(&self, other: &Self) -> bool {
        self.canonical_bytes == other.canonical_bytes
    }
}

impl Eq for ExactBeliefValue {}

impl PartialOrd for ExactBeliefValue {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ExactBeliefValue {
    fn cmp(&self, other: &Self) -> Ordering {
        self.canonical_bytes.cmp(&other.canonical_bytes)
    }
}

impl fmt::Debug for ExactBeliefValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ExactBeliefValue([REDACTED])")
    }
}

/// Exact deterministic probability retained as IEEE-754 bits.
#[derive(Clone, Copy)]
pub struct BeliefProbability(f64);

impl BeliefProbability {
    pub(crate) fn from_validated(value: f64) -> Self {
        Self(value)
    }

    /// Retained probability in `[0, 1]`.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl PartialEq for BeliefProbability {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for BeliefProbability {}

impl fmt::Debug for BeliefProbability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BeliefProbability([REDACTED])")
    }
}

/// Starter projection status. `UNKNOWN` is never promoted implicitly.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum StarterBeliefStatus {
    /// No eligible value can be selected.
    Unknown,
    /// Exactly one eligible value is selected without independence proof.
    Provisional,
    /// Multiple distinct eligible values remain unresolved.
    Disputed,
}

impl StarterBeliefStatus {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Provisional => "PROVISIONAL",
            Self::Disputed => "DISPUTED",
        }
    }
}

/// Exact half-open interval for one materialized Belief snapshot.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BeliefInterval {
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
}

impl BeliefInterval {
    pub(crate) const fn new(start: ExactTimestamp, end: Option<ExactTimestamp>) -> Self {
        Self { start, end }
    }

    /// Inclusive interval start.
    #[must_use]
    pub const fn start(self) -> ExactTimestamp {
        self.start
    }

    /// Exclusive interval end, or open ended.
    #[must_use]
    pub const fn end(self) -> Option<ExactTimestamp> {
        self.end
    }
}

/// Canonical Claim-to-Claim lineage consumed by a snapshot.
#[derive(Clone, Eq, PartialEq)]
pub struct ClaimRelationLineage {
    edge_id: EdgeId,
    source_claim_id: ClaimId,
    target_claim_id: ClaimId,
    kind: ClaimRelationKind,
    append_fingerprint: Sha256Digest,
    recorded_at: RecordedTime,
}

impl fmt::Debug for ClaimRelationLineage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ClaimRelationLineage([REDACTED])")
    }
}

impl ClaimRelationLineage {
    pub(crate) const fn new(
        edge_id: EdgeId,
        source_claim_id: ClaimId,
        target_claim_id: ClaimId,
        kind: ClaimRelationKind,
        append_fingerprint: Sha256Digest,
        recorded_at: RecordedTime,
    ) -> Self {
        Self {
            edge_id,
            source_claim_id,
            target_claim_id,
            kind,
            append_fingerprint,
            recorded_at,
        }
    }

    /// Stable immutable edge identity.
    #[must_use]
    pub const fn edge_id(&self) -> EdgeId {
        self.edge_id
    }
    /// Source Claim acting on the target Claim.
    #[must_use]
    pub const fn source_claim_id(&self) -> ClaimId {
        self.source_claim_id
    }
    /// Target Claim acted on by the source Claim.
    #[must_use]
    pub const fn target_claim_id(&self) -> ClaimId {
        self.target_claim_id
    }
    /// Typed Claim relation.
    #[must_use]
    pub const fn kind(&self) -> ClaimRelationKind {
        self.kind
    }
    /// Hash of immutable append content.
    #[must_use]
    pub const fn append_fingerprint(&self) -> Sha256Digest {
        self.append_fingerprint
    }
    /// Exact recorder timestamp.
    #[must_use]
    pub const fn recorded_at(&self) -> RecordedTime {
        self.recorded_at
    }
}

/// Canonical Claim-to-Evidence lineage consumed by a snapshot.
#[derive(Clone, Eq, PartialEq)]
pub struct EvidenceLineage {
    edge_id: EdgeId,
    claim_id: ClaimId,
    evidence_reference: EventEvidenceReferenceKey,
    kind: EvidenceRelationKind,
    append_fingerprint: Sha256Digest,
    recorded_at: RecordedTime,
}

impl fmt::Debug for EvidenceLineage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EvidenceLineage([REDACTED])")
    }
}

impl EvidenceLineage {
    pub(crate) const fn new(
        edge_id: EdgeId,
        claim_id: ClaimId,
        evidence_reference: EventEvidenceReferenceKey,
        kind: EvidenceRelationKind,
        append_fingerprint: Sha256Digest,
        recorded_at: RecordedTime,
    ) -> Self {
        Self {
            edge_id,
            claim_id,
            evidence_reference,
            kind,
            append_fingerprint,
            recorded_at,
        }
    }

    /// Stable immutable edge identity.
    #[must_use]
    pub const fn edge_id(&self) -> EdgeId {
        self.edge_id
    }
    /// Claim related to exact Event Evidence.
    #[must_use]
    pub const fn claim_id(&self) -> ClaimId {
        self.claim_id
    }
    /// Exact Event ID plus evidence ordinal.
    #[must_use]
    pub const fn evidence_reference(&self) -> EventEvidenceReferenceKey {
        self.evidence_reference
    }
    /// Typed evidence relationship.
    #[must_use]
    pub const fn kind(&self) -> EvidenceRelationKind {
        self.kind
    }
    /// Hash of immutable append content.
    #[must_use]
    pub const fn append_fingerprint(&self) -> Sha256Digest {
        self.append_fingerprint
    }
    /// Exact recorder timestamp.
    #[must_use]
    pub const fn recorded_at(&self) -> RecordedTime {
        self.recorded_at
    }
}

/// Canonical consumed validator binding retained for replay audit.
#[derive(Clone, Eq, PartialEq)]
pub struct ValidationLineage {
    canonical_binding: Vec<u8>,
    canonical_result_snapshot: String,
}

impl fmt::Debug for ValidationLineage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ValidationLineage([REDACTED])")
    }
}

impl ValidationLineage {
    pub(crate) fn new(canonical_binding: Vec<u8>, canonical_result_snapshot: String) -> Self {
        Self {
            canonical_binding,
            canonical_result_snapshot,
        }
    }

    /// Canonical target, time, kind and result binding bytes.
    #[must_use]
    pub fn canonical_binding(&self) -> &[u8] {
        &self.canonical_binding
    }
    /// Stable M2-005 validator result snapshot.
    #[must_use]
    pub fn canonical_result_snapshot(&self) -> &str {
        &self.canonical_result_snapshot
    }
}

/// Full auditable lineage for one snapshot.
#[derive(Clone, Eq, PartialEq)]
pub struct BeliefLineage {
    supporting_claim_ids: Vec<ClaimId>,
    contradicting_claim_ids: Vec<ClaimId>,
    unresolved_claim_ids: Vec<ClaimId>,
    claim_relations: Vec<ClaimRelationLineage>,
    evidence_relations: Vec<EvidenceLineage>,
    validations: Vec<ValidationLineage>,
}

impl fmt::Debug for BeliefLineage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BeliefLineage([REDACTED])")
    }
}

impl BeliefLineage {
    pub(crate) fn new(
        supporting_claim_ids: Vec<ClaimId>,
        contradicting_claim_ids: Vec<ClaimId>,
        unresolved_claim_ids: Vec<ClaimId>,
        claim_relations: Vec<ClaimRelationLineage>,
        evidence_relations: Vec<EvidenceLineage>,
        validations: Vec<ValidationLineage>,
    ) -> Self {
        Self {
            supporting_claim_ids,
            contradicting_claim_ids,
            unresolved_claim_ids,
            claim_relations,
            evidence_relations,
            validations,
        }
    }

    /// Claims supporting the selected or disputed candidate set.
    #[must_use]
    pub fn supporting_claim_ids(&self) -> &[ClaimId] {
        &self.supporting_claim_ids
    }
    /// Claims explicitly contradicted, masked, or in unresolved value conflict.
    #[must_use]
    pub fn contradicting_claim_ids(&self) -> &[ClaimId] {
        &self.contradicting_claim_ids
    }
    /// Claims whose required validation remained `UNKNOWN` or absent.
    #[must_use]
    pub fn unresolved_claim_ids(&self) -> &[ClaimId] {
        &self.unresolved_claim_ids
    }
    /// Claim relation lineage consumed by adjudication.
    #[must_use]
    pub fn claim_relations(&self) -> &[ClaimRelationLineage] {
        &self.claim_relations
    }
    /// Exact Evidence lineage for participating Claims.
    #[must_use]
    pub fn evidence_relations(&self) -> &[EvidenceLineage] {
        &self.evidence_relations
    }
    /// Validator bindings consumed by adjudication.
    #[must_use]
    pub fn validations(&self) -> &[ValidationLineage] {
        &self.validations
    }
}

/// One exact deterministic Belief snapshot.
#[derive(Clone, Eq, PartialEq)]
pub struct StarterBeliefSnapshot {
    selected: Option<ExactBeliefValue>,
    alternatives: Vec<ExactBeliefValue>,
    probability: BeliefProbability,
    status: StarterBeliefStatus,
    valid_time: BeliefInterval,
    projection_version: &'static str,
    adjudicator_version: &'static str,
    lineage: BeliefLineage,
}

impl fmt::Debug for StarterBeliefSnapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("StarterBeliefSnapshot([REDACTED])")
    }
}

impl StarterBeliefSnapshot {
    pub(crate) fn with_adjudicator_version(mut self, version: &'static str) -> Self {
        self.adjudicator_version = version;
        self
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        selected: Option<ExactBeliefValue>,
        alternatives: Vec<ExactBeliefValue>,
        probability: BeliefProbability,
        status: StarterBeliefStatus,
        valid_time: BeliefInterval,
        lineage: BeliefLineage,
    ) -> Self {
        Self {
            selected,
            alternatives,
            probability,
            status,
            valid_time,
            projection_version: STARTER_BELIEF_PROJECTION_VERSION,
            adjudicator_version: OWNED_BY_STARTER_ADJUDICATOR_VERSION,
            lineage,
        }
    }

    /// Selected value when adjudication produced exactly one eligible candidate.
    #[must_use]
    pub const fn selected(&self) -> Option<&ExactBeliefValue> {
        self.selected.as_ref()
    }
    /// Canonically sorted unselected or disputed values.
    #[must_use]
    pub fn alternatives(&self) -> &[ExactBeliefValue] {
        &self.alternatives
    }
    /// Stable probability derived only from retained Claim confidence.
    #[must_use]
    pub const fn probability(&self) -> BeliefProbability {
        self.probability
    }
    /// Closed starter status.
    #[must_use]
    pub const fn status(&self) -> StarterBeliefStatus {
        self.status
    }
    /// Exact half-open world-valid segment.
    #[must_use]
    pub const fn valid_time(&self) -> BeliefInterval {
        self.valid_time
    }
    /// Pure projector version.
    #[must_use]
    pub const fn projection_version(&self) -> &'static str {
        self.projection_version
    }
    /// Starter adjudication policy version.
    #[must_use]
    pub const fn adjudicator_version(&self) -> &'static str {
        self.adjudicator_version
    }
    /// Complete retained lineage.
    #[must_use]
    pub const fn lineage(&self) -> &BeliefLineage {
        &self.lineage
    }
}
