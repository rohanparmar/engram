//! Pure exact-v1 starter Belief projector over immutable Claim inputs.

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

use engram_core::{
    claim::{Claim, ClaimScope, ClaimStatus, ExactTimestamp, Predicate, ScalarKind, Sha256Digest},
    claim_edge::{ClaimEvidenceRelation, ClaimRelation, ClaimRelationKind, EdgeId},
    entity::{ClaimId, EntityId},
};
use engram_validators::contract::{ValidatorKind, ValidatorResult, ValidatorVerdict};

use crate::belief::{
    starter_adjudicator_artifact_receipt, starter_projection_artifact_receipt,
    world_adjudicator_artifact_receipt, BeliefInterval, BeliefLineage, BeliefProbability,
    ClaimRelationLineage, EvidenceLineage, ExactBeliefValue, StarterArtifactReceipt,
    StarterBeliefSnapshot, StarterBeliefStatus, ValidationLineage,
};

/// Closed starter adjudication profiles.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum StarterProfile {
    OwnedByV1,
    NormalLocationV1,
    ObservedAtV1,
    InsideV1,
    OnV1,
    InRoomV1,
    TraversableV1,
}

impl StarterProfile {
    /// Exact closed persistence spelling, never inferred from an arbitrary predicate.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OwnedByV1 => "OWNED_BY_V1",
            Self::NormalLocationV1 => "NORMAL_LOCATION_V1",
            Self::ObservedAtV1 => "OBSERVED_AT_V1",
            Self::InsideV1 => "INSIDE_V1",
            Self::OnV1 => "ON_V1",
            Self::InRoomV1 => "IN_ROOM_V1",
            Self::TraversableV1 => "TRAVERSABLE_V1",
        }
    }

    /// Decodes only supported exact profile spellings.
    #[must_use]
    pub fn from_name(value: &str) -> Option<Self> {
        match value {
            "OWNED_BY_V1" => Some(Self::OwnedByV1),
            "NORMAL_LOCATION_V1" => Some(Self::NormalLocationV1),
            "OBSERVED_AT_V1" => Some(Self::ObservedAtV1),
            "INSIDE_V1" => Some(Self::InsideV1),
            "ON_V1" => Some(Self::OnV1),
            "IN_ROOM_V1" => Some(Self::InRoomV1),
            "TRAVERSABLE_V1" => Some(Self::TraversableV1),
            _ => None,
        }
    }

    /// The one predicate accepted by this profile.
    #[must_use]
    pub const fn predicate(self) -> &'static str {
        match self {
            Self::OwnedByV1 => "owned_by",
            Self::NormalLocationV1 => "normal_location",
            Self::ObservedAtV1 => "observed_at",
            Self::InsideV1 => "inside",
            Self::OnV1 => "on",
            Self::InRoomV1 => "in_room",
            Self::TraversableV1 => "traversable",
        }
    }

    /// Exact admissible Scalar arm; units are forbidden for all starter profiles.
    #[must_use]
    pub const fn value_kind(self) -> ScalarKind {
        match self {
            Self::TraversableV1 => ScalarKind::Boolean,
            _ => ScalarKind::Entity,
        }
    }

    /// Versioned semantic artifact retained in every current and historical snapshot.
    #[must_use]
    pub fn adjudicator_artifact(self) -> StarterArtifactReceipt {
        match self {
            Self::OwnedByV1 => starter_adjudicator_artifact_receipt(),
            _ => world_adjudicator_artifact_receipt(),
        }
    }
}

/// Exact subject, predicate, scope, profile and evaluation-time projection target.
#[derive(Clone, Eq, PartialEq)]
pub struct StarterProjectionTarget {
    subject: EntityId,
    predicate: Predicate,
    scope: ClaimScope,
    profile: StarterProfile,
    evaluated_at: ExactTimestamp,
}

impl StarterProjectionTarget {
    /// Retains the complete explicit projection context.
    #[must_use]
    pub const fn new(
        subject: EntityId,
        predicate: Predicate,
        scope: ClaimScope,
        profile: StarterProfile,
        evaluated_at: ExactTimestamp,
    ) -> Self {
        Self {
            subject,
            predicate,
            scope,
            profile,
            evaluated_at,
        }
    }
    #[must_use]
    pub const fn subject(&self) -> EntityId {
        self.subject
    }
    #[must_use]
    pub const fn predicate(&self) -> &Predicate {
        &self.predicate
    }
    #[must_use]
    pub const fn scope(&self) -> &ClaimScope {
        &self.scope
    }
    #[must_use]
    pub const fn profile(&self) -> StarterProfile {
        self.profile
    }
    #[must_use]
    pub const fn evaluated_at(&self) -> ExactTimestamp {
        self.evaluated_at
    }
    /// Stable current-Belief key bytes excluding the evaluation timestamp.
    #[must_use]
    pub fn canonical_key_bytes(&self) -> Vec<u8> {
        canonical_target_bytes(self)
    }
    /// SHA-256 of [`Self::canonical_key_bytes`].
    #[must_use]
    pub fn key_hash(&self) -> Sha256Digest {
        Sha256Digest::digest(&self.canonical_key_bytes())
    }
    /// Canonical target bytes including the exact evaluation timestamp.
    #[must_use]
    pub fn canonical_evaluation_target_bytes(&self) -> Vec<u8> {
        canonical_evaluation_target_bytes(self)
    }
    /// SHA-256 of [`Self::canonical_evaluation_target_bytes`].
    #[must_use]
    pub fn evaluation_target_hash(&self) -> Sha256Digest {
        Sha256Digest::digest(&self.canonical_evaluation_target_bytes())
    }
}

impl fmt::Debug for StarterProjectionTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("StarterProjectionTarget([REDACTED])")
    }
}

/// Exact immutable object to which one validator result is bound.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ValidationTarget {
    Claim(ClaimId),
    ClaimPair {
        first: ClaimId,
        second: ClaimId,
        relation_edge_id: Option<EdgeId>,
    },
}

impl ValidationTarget {
    #[must_use]
    pub const fn claim(claim_id: ClaimId) -> Self {
        Self::Claim(claim_id)
    }
    /// Canonicalizes pair ordering while retaining an optional exact relation identity.
    ///
    /// # Errors
    ///
    /// Returns [`StarterProjectionError::InvalidValidationTarget`] for a self-pair.
    pub fn claim_pair(
        first: ClaimId,
        second: ClaimId,
        relation_edge_id: Option<EdgeId>,
    ) -> Result<Self, StarterProjectionError> {
        if first == second {
            return Err(StarterProjectionError::InvalidValidationTarget);
        }
        let (first, second) = if first < second {
            (first, second)
        } else {
            (second, first)
        };
        Ok(Self::ClaimPair {
            first,
            second,
            relation_edge_id,
        })
    }
    #[must_use]
    pub const fn claim_id(self) -> Option<ClaimId> {
        if let Self::Claim(id) = self {
            Some(id)
        } else {
            None
        }
    }
    #[must_use]
    pub const fn claim_pair_ids(self) -> Option<(ClaimId, ClaimId)> {
        if let Self::ClaimPair { first, second, .. } = self {
            Some((first, second))
        } else {
            None
        }
    }
    #[must_use]
    pub const fn relation_edge_id(self) -> Option<EdgeId> {
        if let Self::ClaimPair {
            relation_edge_id, ..
        } = self
        {
            relation_edge_id
        } else {
            None
        }
    }
    /// Stable target-only bytes excluding evaluation time and result content.
    #[must_use]
    pub fn canonical_bytes(self) -> Vec<u8> {
        let mut bytes = CanonicalBytes::new();
        bytes.field(b"engram.state.validation-target.v1");
        match self {
            Self::Claim(id) => {
                bytes.field(b"CLAIM");
                bytes.field(id.as_bytes());
            }
            Self::ClaimPair {
                first,
                second,
                relation_edge_id,
            } => {
                bytes.field(b"CLAIM_PAIR");
                bytes.field(first.as_bytes());
                bytes.field(second.as_bytes());
                bytes.optional(
                    relation_edge_id
                        .map(|id| id.into_bytes().to_vec())
                        .as_deref(),
                );
            }
        }
        bytes.finish()
    }
    /// SHA-256 of [`Self::canonical_bytes`].
    #[must_use]
    pub fn sha256(self) -> Sha256Digest {
        Sha256Digest::digest(&self.canonical_bytes())
    }
}

impl fmt::Debug for ValidationTarget {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ValidationTarget([REDACTED])")
    }
}

/// One deterministic M2-005 result bound to its exact object and evaluation time.
#[derive(Clone, Eq, PartialEq)]
pub struct BoundValidatorResult {
    target: ValidationTarget,
    evaluated_at: ExactTimestamp,
    result: ValidatorResult,
}

impl BoundValidatorResult {
    #[must_use]
    pub const fn new(
        target: ValidationTarget,
        evaluated_at: ExactTimestamp,
        result: ValidatorResult,
    ) -> Self {
        Self {
            target,
            evaluated_at,
            result,
        }
    }
    #[must_use]
    pub const fn target(&self) -> ValidationTarget {
        self.target
    }
    #[must_use]
    pub const fn evaluated_at(&self) -> ExactTimestamp {
        self.evaluated_at
    }
    #[must_use]
    pub const fn result(&self) -> &ValidatorResult {
        &self.result
    }
    /// Canonical bytes binding target, exact time and stable result snapshot.
    #[must_use]
    pub fn canonical_binding(&self) -> Vec<u8> {
        let mut bytes = CanonicalBytes::new();
        bytes.field(b"engram.state.bound-validator-result.v1");
        bytes.field(&self.target.canonical_bytes());
        bytes.timestamp(self.evaluated_at);
        bytes.field(self.result.canonical_snapshot().as_bytes());
        bytes.finish()
    }
    /// SHA-256 of the complete target, time, and result binding.
    #[must_use]
    pub fn input_hash(&self) -> Sha256Digest {
        Sha256Digest::digest(&self.canonical_binding())
    }
}

impl fmt::Debug for BoundValidatorResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BoundValidatorResult([REDACTED])")
    }
}

/// Complete pure input to the starter projector.
#[derive(Clone)]
pub struct StarterProjectionRequest {
    target: StarterProjectionTarget,
    claims: Vec<Claim>,
    relations: Vec<ClaimRelation>,
    evidence_relations: Vec<ClaimEvidenceRelation>,
    validator_results: Vec<BoundValidatorResult>,
}

impl fmt::Debug for StarterProjectionRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("StarterProjectionRequest([REDACTED])")
    }
}

impl StarterProjectionRequest {
    #[must_use]
    pub const fn new(
        target: StarterProjectionTarget,
        claims: Vec<Claim>,
        relations: Vec<ClaimRelation>,
        evidence_relations: Vec<ClaimEvidenceRelation>,
        validator_results: Vec<BoundValidatorResult>,
    ) -> Self {
        Self {
            target,
            claims,
            relations,
            evidence_relations,
            validator_results,
        }
    }
    #[must_use]
    pub const fn target(&self) -> &StarterProjectionTarget {
        &self.target
    }
    #[must_use]
    pub fn claims(&self) -> &[Claim] {
        &self.claims
    }
    #[must_use]
    pub fn relations(&self) -> &[ClaimRelation] {
        &self.relations
    }
    #[must_use]
    pub fn evidence_relations(&self) -> &[ClaimEvidenceRelation] {
        &self.evidence_relations
    }
    #[must_use]
    pub fn validator_results(&self) -> &[BoundValidatorResult] {
        &self.validator_results
    }
}

/// Pure deterministic current snapshot, history and content hash.
#[derive(Clone, Eq, PartialEq)]
pub struct StarterProjection {
    target: StarterProjectionTarget,
    current: StarterBeliefSnapshot,
    history: Vec<StarterBeliefSnapshot>,
    canonical_input_v1_bytes: Vec<u8>,
    input_hash: Sha256Digest,
    canonical_v1_bytes: Vec<u8>,
    projection_hash: Sha256Digest,
}

impl fmt::Debug for StarterProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("StarterProjection([REDACTED])")
    }
}

impl StarterProjection {
    #[must_use]
    pub const fn target(&self) -> &StarterProjectionTarget {
        &self.target
    }
    #[must_use]
    pub const fn current(&self) -> &StarterBeliefSnapshot {
        &self.current
    }
    #[must_use]
    pub fn history(&self) -> &[StarterBeliefSnapshot] {
        &self.history
    }
    /// Exact canonical bytes whose SHA-256 is [`Self::input_hash`].
    #[must_use]
    pub fn canonical_input_v1_bytes(&self) -> &[u8] {
        &self.canonical_input_v1_bytes
    }
    /// Hash of every canonicalized immutable projection input.
    #[must_use]
    pub const fn input_hash(&self) -> Sha256Digest {
        self.input_hash
    }
    /// Exact bytes whose SHA-256 is [`Self::projection_hash`].
    #[must_use]
    pub fn canonical_v1_bytes(&self) -> &[u8] {
        &self.canonical_v1_bytes
    }
    #[must_use]
    pub const fn projection_hash(&self) -> Sha256Digest {
        self.projection_hash
    }
}

/// Closed fail-closed structural projection errors with no sensitive payloads.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum StarterProjectionError {
    UnsupportedProfile,
    TargetPredicateMismatch,
    EmptyClaimInput,
    ClaimTargetMismatch,
    ClaimValueMismatch,
    ClaimEvidenceMissing,
    UnboundedTemporaryObservation,
    ConflictingClaimIdentity,
    RelationClaimMissing,
    RelationScopeMismatch,
    ConflictingRelationIdentity,
    ConflictingEdgeIdentity,
    EvidenceClaimMissing,
    EvidenceScopeMismatch,
    ConflictingEvidenceIdentity,
    InvalidValidationTarget,
    ValidationTimeMismatch,
    ValidationTargetMissing,
    ValidationKindTargetMismatch,
    ValidationRelationMismatch,
    ConflictingValidationIdentity,
    ReplacementCycle,
}

impl fmt::Debug for StarterProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("StarterProjectionError([REDACTED])")
    }
}

impl fmt::Display for StarterProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("starter belief projection input is invalid")
    }
}
impl Error for StarterProjectionError {}

/// Projects exact starter `owned_by` Beliefs without clocks, storage, I/O or randomness.
///
/// # Errors
///
/// Returns [`StarterProjectionError`] when immutable identities conflict or
/// any Claim, edge, scope, validator target, or evaluation time is inconsistent.
pub fn project_owned_by(
    request: &StarterProjectionRequest,
) -> Result<StarterProjection, StarterProjectionError> {
    if request.target.profile != StarterProfile::OwnedByV1 {
        return Err(StarterProjectionError::UnsupportedProfile);
    }
    project_beliefs(request)
}

/// Projects one exact closed profile without I/O, inference or authority grants.
///
/// # Errors
/// Rejects mismatched targets, values, missing world evidence, open-ended
/// temporary traversability and all invalid immutable lineage or validation.
pub fn project_beliefs(
    request: &StarterProjectionRequest,
) -> Result<StarterProjection, StarterProjectionError> {
    validate_target(&request.target)?;
    let claims = canonical_claims(&request.claims, &request.target)?;
    let relations = canonical_relations(&request.relations, &claims, &request.target)?;
    let evidence = canonical_evidence(&request.evidence_relations, &claims, &request.target)?;
    if relations
        .keys()
        .any(|edge_id| evidence.contains_key(edge_id))
    {
        return Err(StarterProjectionError::ConflictingEdgeIdentity);
    }
    let validations = canonical_validations(
        &request.validator_results,
        &claims,
        &relations,
        request.target.evaluated_at,
    )?;
    validate_replacement_acyclic(&relations)?;

    let mut boundaries = BTreeSet::new();
    for claim in claims.values() {
        boundaries.insert(claim.valid_time().start());
        if let Some(end) = claim.valid_time().end() {
            boundaries.insert(end);
        }
    }
    let boundaries = boundaries.into_iter().collect::<Vec<_>>();
    let mut history = Vec::new();
    let mut current = None;
    if boundaries
        .first()
        .is_none_or(|start| request.target.evaluated_at < *start)
    {
        current = Some(project_segment(
            request.target.evaluated_at,
            boundaries.first().copied(),
            request.target.evaluated_at,
            &claims,
            &relations,
            &evidence,
            &validations,
        ));
    }
    for (index, start) in boundaries.iter().copied().enumerate() {
        let end = boundaries.get(index + 1).copied();
        let snapshot = project_segment(
            start,
            end,
            request.target.evaluated_at,
            &claims,
            &relations,
            &evidence,
            &validations,
        );
        if start <= request.target.evaluated_at
            && end.is_none_or(|end| request.target.evaluated_at < end)
        {
            current = Some(snapshot);
        } else if end.is_some_and(|end| end <= request.target.evaluated_at) {
            history.push(snapshot);
        }
    }
    let current = current.unwrap_or_else(|| {
        project_segment(
            request.target.evaluated_at,
            None,
            request.target.evaluated_at,
            &claims,
            &relations,
            &evidence,
            &validations,
        )
    });
    let adjudicator_version = request.target.profile.adjudicator_artifact().version();
    let current = current.with_adjudicator_version(adjudicator_version);
    let history = history
        .into_iter()
        .map(|snapshot| snapshot.with_adjudicator_version(adjudicator_version))
        .collect::<Vec<_>>();
    let canonical_input_v1_bytes = canonical_input_bytes(
        &request.target,
        &claims,
        &relations,
        &evidence,
        &validations,
    );
    let input_hash = Sha256Digest::digest(&canonical_input_v1_bytes);
    let canonical_v1_bytes =
        canonical_projection_bytes(&request.target, input_hash, &current, &history);
    let projection_hash = Sha256Digest::digest(&canonical_v1_bytes);
    Ok(StarterProjection {
        target: request.target.clone(),
        current,
        history,
        canonical_input_v1_bytes,
        input_hash,
        canonical_v1_bytes,
        projection_hash,
    })
}

fn validate_target(target: &StarterProjectionTarget) -> Result<(), StarterProjectionError> {
    if target.predicate.as_str() != target.profile.predicate() {
        return Err(StarterProjectionError::TargetPredicateMismatch);
    }
    Ok(())
}

fn canonical_claims<'a>(
    input: &'a [Claim],
    target: &StarterProjectionTarget,
) -> Result<BTreeMap<ClaimId, &'a Claim>, StarterProjectionError> {
    if input.is_empty() {
        return Err(StarterProjectionError::EmptyClaimInput);
    }
    let mut claims = BTreeMap::new();
    for claim in input {
        if claim.proposition().subject() != target.subject
            || claim.proposition().predicate() != &target.predicate
            || claim.scope() != &target.scope
        {
            return Err(StarterProjectionError::ClaimTargetMismatch);
        }
        if claim.proposition().value().kind() != target.profile.value_kind()
            || claim.proposition().unit().is_some()
        {
            return Err(StarterProjectionError::ClaimValueMismatch);
        }
        if target.profile == StarterProfile::TraversableV1 && claim.valid_time().end().is_none() {
            return Err(StarterProjectionError::UnboundedTemporaryObservation);
        }
        if let Some(previous) = claims.insert(claim.claim_id(), claim) {
            if previous.append_fingerprint() != claim.append_fingerprint()
                || previous.recorded_at() != claim.recorded_at()
            {
                return Err(StarterProjectionError::ConflictingClaimIdentity);
            }
        }
    }
    Ok(claims)
}

fn edge_scope_matches(
    scope: &engram_core::claim_edge::EdgeScope,
    target: &StarterProjectionTarget,
) -> bool {
    scope.tenant_id() == target.scope.tenant_id()
        && scope.site_id() == target.scope.site_id()
        && scope.purpose() == target.scope.purpose()
}

fn canonical_relations<'a>(
    input: &'a [ClaimRelation],
    claims: &BTreeMap<ClaimId, &'a Claim>,
    target: &StarterProjectionTarget,
) -> Result<BTreeMap<EdgeId, &'a ClaimRelation>, StarterProjectionError> {
    let mut relations = BTreeMap::new();
    for relation in input {
        if !claims.contains_key(&relation.source_claim_id())
            || !claims.contains_key(&relation.target_claim_id())
        {
            return Err(StarterProjectionError::RelationClaimMissing);
        }
        if !edge_scope_matches(relation.scope(), target) {
            return Err(StarterProjectionError::RelationScopeMismatch);
        }
        if let Some(previous) = relations.insert(relation.edge_id(), relation) {
            if previous.append_fingerprint() != relation.append_fingerprint()
                || previous.recorded_at() != relation.recorded_at()
            {
                return Err(StarterProjectionError::ConflictingRelationIdentity);
            }
        }
    }
    Ok(relations)
}

fn canonical_evidence<'a>(
    input: &'a [ClaimEvidenceRelation],
    claims: &BTreeMap<ClaimId, &'a Claim>,
    target: &StarterProjectionTarget,
) -> Result<BTreeMap<EdgeId, &'a ClaimEvidenceRelation>, StarterProjectionError> {
    let mut evidence = BTreeMap::new();
    for relation in input {
        if !claims.contains_key(&relation.claim_id()) {
            return Err(StarterProjectionError::EvidenceClaimMissing);
        }
        if !edge_scope_matches(relation.scope(), target) {
            return Err(StarterProjectionError::EvidenceScopeMismatch);
        }
        if let Some(previous) = evidence.insert(relation.edge_id(), relation) {
            if previous.append_fingerprint() != relation.append_fingerprint()
                || previous.recorded_at() != relation.recorded_at()
            {
                return Err(StarterProjectionError::ConflictingEvidenceIdentity);
            }
        }
    }
    if target.profile != StarterProfile::OwnedByV1
        && claims.keys().any(|claim_id| {
            !evidence
                .values()
                .any(|relation| relation.claim_id() == *claim_id)
        })
    {
        return Err(StarterProjectionError::ClaimEvidenceMissing);
    }
    Ok(evidence)
}

fn canonical_validations<'a>(
    input: &'a [BoundValidatorResult],
    claims: &BTreeMap<ClaimId, &'a Claim>,
    relations: &BTreeMap<EdgeId, &'a ClaimRelation>,
    evaluated_at: ExactTimestamp,
) -> Result<BTreeMap<Vec<u8>, &'a BoundValidatorResult>, StarterProjectionError> {
    let mut results = BTreeMap::new();
    for bound in input {
        if bound.evaluated_at != evaluated_at {
            return Err(StarterProjectionError::ValidationTimeMismatch);
        }
        match (bound.result.validator_kind(), bound.target) {
            (
                ValidatorKind::Schema
                | ValidatorKind::Signature
                | ValidatorKind::SourceRegistration
                | ValidatorKind::Expiry,
                ValidationTarget::Claim(id),
            ) => {
                if !claims.contains_key(&id) {
                    return Err(StarterProjectionError::ValidationTargetMissing);
                }
            }
            (
                ValidatorKind::ExactContradiction,
                ValidationTarget::ClaimPair {
                    first,
                    second,
                    relation_edge_id: Some(edge_id),
                },
            ) => {
                let relation = relations
                    .get(&edge_id)
                    .ok_or(StarterProjectionError::ValidationRelationMismatch)?;
                let mut endpoints = [relation.source_claim_id(), relation.target_claim_id()];
                endpoints.sort_unstable();
                if relation.kind() != ClaimRelationKind::Contradicts || endpoints != [first, second]
                {
                    return Err(StarterProjectionError::ValidationRelationMismatch);
                }
            }
            (
                ValidatorKind::SimpleTemporal,
                ValidationTarget::ClaimPair {
                    first,
                    second,
                    relation_edge_id,
                },
            ) => {
                if !claims.contains_key(&first) || !claims.contains_key(&second) {
                    return Err(StarterProjectionError::ValidationTargetMissing);
                }
                if let Some(edge_id) = relation_edge_id {
                    let relation = relations
                        .get(&edge_id)
                        .ok_or(StarterProjectionError::ValidationRelationMismatch)?;
                    let mut endpoints = [relation.source_claim_id(), relation.target_claim_id()];
                    endpoints.sort_unstable();
                    if endpoints != [first, second] {
                        return Err(StarterProjectionError::ValidationRelationMismatch);
                    }
                }
            }
            _ => return Err(StarterProjectionError::ValidationKindTargetMismatch),
        }
        let key = binding_identity(bound);
        if let Some(previous) = results.insert(key, bound) {
            if previous.result != bound.result {
                return Err(StarterProjectionError::ConflictingValidationIdentity);
            }
        }
    }
    Ok(results)
}

fn binding_identity(bound: &BoundValidatorResult) -> Vec<u8> {
    let mut bytes = CanonicalBytes::new();
    bytes.field(bound.result.validator_kind().as_str().as_bytes());
    match bound.target {
        ValidationTarget::Claim(id) => {
            bytes.field(b"C");
            bytes.field(id.as_bytes());
        }
        ValidationTarget::ClaimPair {
            first,
            second,
            relation_edge_id,
        } => {
            bytes.field(b"P");
            bytes.field(first.as_bytes());
            bytes.field(second.as_bytes());
            bytes.optional(
                relation_edge_id
                    .map(|id| id.into_bytes().to_vec())
                    .as_deref(),
            );
        }
    }
    bytes.timestamp(bound.evaluated_at);
    bytes.finish()
}

fn validate_replacement_acyclic(
    relations: &BTreeMap<EdgeId, &ClaimRelation>,
) -> Result<(), StarterProjectionError> {
    let adjacency = relations
        .values()
        .filter(|edge| {
            matches!(
                edge.kind(),
                ClaimRelationKind::Corrects | ClaimRelationKind::Supersedes
            )
        })
        .fold(BTreeMap::<ClaimId, Vec<ClaimId>>::new(), |mut map, edge| {
            map.entry(edge.source_claim_id())
                .or_default()
                .push(edge.target_claim_id());
            map
        });
    let mut visiting = BTreeSet::new();
    let mut done = BTreeSet::new();
    if adjacency
        .keys()
        .copied()
        .any(|id| visit_replacement(id, &adjacency, &mut visiting, &mut done))
    {
        Err(StarterProjectionError::ReplacementCycle)
    } else {
        Ok(())
    }
}

fn visit_replacement(
    node: ClaimId,
    adjacency: &BTreeMap<ClaimId, Vec<ClaimId>>,
    visiting: &mut BTreeSet<ClaimId>,
    done: &mut BTreeSet<ClaimId>,
) -> bool {
    if done.contains(&node) {
        return false;
    }
    if !visiting.insert(node) {
        return true;
    }
    if adjacency.get(&node).is_some_and(|next| {
        next.iter()
            .any(|id| visit_replacement(*id, adjacency, visiting, done))
    }) {
        return true;
    }
    visiting.remove(&node);
    done.insert(node);
    false
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Eligibility {
    Eligible,
    Contradicted,
    Unresolved,
}

fn claim_eligibility(
    claim: &Claim,
    current: bool,
    validations: &BTreeMap<Vec<u8>, &BoundValidatorResult>,
) -> Eligibility {
    match claim.status() {
        ClaimStatus::Rejected | ClaimStatus::Superseded => return Eligibility::Contradicted,
        ClaimStatus::Stale | ClaimStatus::Redacted => return Eligibility::Unresolved,
        ClaimStatus::Raw
        | ClaimStatus::Proposed
        | ClaimStatus::Provisional
        | ClaimStatus::Corroborated
        | ClaimStatus::Disputed => {}
    }
    let claim_id = claim.claim_id();
    let required: &[ValidatorKind] = if current {
        &[
            ValidatorKind::Schema,
            ValidatorKind::Signature,
            ValidatorKind::SourceRegistration,
            ValidatorKind::Expiry,
        ]
    } else {
        &[
            ValidatorKind::Schema,
            ValidatorKind::Signature,
            ValidatorKind::SourceRegistration,
        ]
    };
    let mut unresolved = false;
    for kind in required {
        let result = validations.values().find(|bound| {
            bound.target == ValidationTarget::Claim(claim_id)
                && bound.result.validator_kind() == *kind
        });
        match result.map(|bound| bound.result.verdict()) {
            Some(ValidatorVerdict::Support) => {}
            Some(ValidatorVerdict::Contradict) => return Eligibility::Contradicted,
            Some(ValidatorVerdict::Unknown) | None => unresolved = true,
        }
    }
    if unresolved {
        Eligibility::Unresolved
    } else {
        Eligibility::Eligible
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "the full segment adjudication stays visible as one deterministic policy"
)]
fn project_segment(
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
    evaluated_at: ExactTimestamp,
    claims: &BTreeMap<ClaimId, &Claim>,
    relations: &BTreeMap<EdgeId, &ClaimRelation>,
    evidence: &BTreeMap<EdgeId, &ClaimEvidenceRelation>,
    validations: &BTreeMap<Vec<u8>, &BoundValidatorResult>,
) -> StarterBeliefSnapshot {
    let current = start <= evaluated_at && end.is_none_or(|end| evaluated_at < end);
    let active = claims
        .values()
        .filter(|claim| claim.valid_time().contains(start))
        .copied()
        .collect::<Vec<_>>();
    let mut eligible = Vec::new();
    let mut contradicted = Vec::new();
    let mut unresolved = Vec::new();
    for claim in &active {
        match claim_eligibility(claim, current, validations) {
            Eligibility::Eligible => eligible.push(*claim),
            Eligibility::Contradicted => contradicted.push(claim.claim_id()),
            Eligibility::Unresolved => unresolved.push(claim.claim_id()),
        }
    }
    let active_eligible_ids = eligible
        .iter()
        .map(|claim| claim.claim_id())
        .collect::<BTreeSet<_>>();
    let masked = relations
        .values()
        .filter(|edge| {
            matches!(
                edge.kind(),
                ClaimRelationKind::Corrects | ClaimRelationKind::Supersedes
            ) && active_eligible_ids.contains(&edge.source_claim_id())
                && active_eligible_ids.contains(&edge.target_claim_id())
        })
        .map(|edge| edge.target_claim_id())
        .collect::<BTreeSet<_>>();
    eligible.retain(|claim| !masked.contains(&claim.claim_id()));
    contradicted.extend(masked);

    let mut by_value = BTreeMap::<ExactBeliefValue, Vec<&Claim>>::new();
    for claim in eligible {
        by_value
            .entry(ExactBeliefValue::new(claim.proposition().value().clone()))
            .or_default()
            .push(claim);
    }
    let eligible_ids = by_value
        .values()
        .flatten()
        .map(|claim| claim.claim_id())
        .collect::<BTreeSet<_>>();
    let pair_unknown_ids = validations
        .values()
        .filter(|bound| bound.result.verdict() == ValidatorVerdict::Unknown)
        .filter_map(|bound| bound.target.claim_pair_ids())
        .filter(|(first, second)| eligible_ids.contains(first) && eligible_ids.contains(second))
        .flat_map(|(first, second)| [first, second])
        .collect::<BTreeSet<_>>();
    unresolved.extend(pair_unknown_ids.iter().copied());
    let (selected, alternatives, probability, status, supporting) = match by_value.len() {
        0 => (
            None,
            Vec::new(),
            0.0,
            StarterBeliefStatus::Unknown,
            Vec::new(),
        ),
        1 if !pair_unknown_ids.is_empty() => (
            None,
            Vec::new(),
            0.0,
            StarterBeliefStatus::Unknown,
            Vec::new(),
        ),
        1 => {
            let (value, supporters) = by_value.into_iter().next().expect("one value");
            let p = supporters
                .iter()
                .map(|claim| claim.initial_confidence().get())
                .max_by(f64::total_cmp)
                .unwrap_or(0.0);
            let ids = supporters.iter().map(|claim| claim.claim_id()).collect();
            (
                Some(value),
                Vec::new(),
                p,
                StarterBeliefStatus::Provisional,
                ids,
            )
        }
        _ => {
            let alternatives = by_value.keys().cloned().collect();
            let ids = by_value
                .values()
                .flatten()
                .map(|claim| claim.claim_id())
                .collect::<Vec<_>>();
            contradicted.extend(ids.iter().copied());
            (None, alternatives, 0.0, StarterBeliefStatus::Disputed, ids)
        }
    };
    let participating = active
        .iter()
        .map(|claim| claim.claim_id())
        .collect::<BTreeSet<_>>();
    let claim_lineage = relations
        .values()
        .filter(|edge| {
            participating.contains(&edge.source_claim_id())
                || participating.contains(&edge.target_claim_id())
        })
        .map(|edge| {
            ClaimRelationLineage::new(
                edge.edge_id(),
                edge.source_claim_id(),
                edge.target_claim_id(),
                edge.kind(),
                edge.append_fingerprint(),
                edge.recorded_at(),
            )
        })
        .collect();
    let evidence_lineage = evidence
        .values()
        .filter(|edge| participating.contains(&edge.claim_id()))
        .map(|edge| {
            EvidenceLineage::new(
                edge.edge_id(),
                edge.claim_id(),
                edge.evidence_reference(),
                edge.kind(),
                edge.append_fingerprint(),
                edge.recorded_at(),
            )
        })
        .collect();
    let validation_lineage = validations
        .values()
        .filter(|bound| match bound.target {
            ValidationTarget::Claim(id) => {
                participating.contains(&id)
                    && (current || bound.result.validator_kind() != ValidatorKind::Expiry)
            }
            ValidationTarget::ClaimPair { first, second, .. } => {
                participating.contains(&first) && participating.contains(&second)
            }
        })
        .map(|bound| {
            ValidationLineage::new(bound.canonical_binding(), bound.result.canonical_snapshot())
        })
        .collect();
    let mut supporting = supporting;
    supporting.sort_unstable();
    supporting.dedup();
    contradicted.sort_unstable();
    contradicted.dedup();
    unresolved.sort_unstable();
    unresolved.dedup();
    StarterBeliefSnapshot::new(
        selected,
        alternatives,
        BeliefProbability::from_validated(probability),
        status,
        BeliefInterval::new(start, end),
        BeliefLineage::new(
            supporting,
            contradicted,
            unresolved,
            claim_lineage,
            evidence_lineage,
            validation_lineage,
        ),
    )
}

fn canonical_target_bytes(target: &StarterProjectionTarget) -> Vec<u8> {
    let mut bytes = CanonicalBytes::new();
    bytes.field(b"engram.state.starter-belief-target.v1");
    bytes.field(target.subject.as_bytes());
    bytes.field(target.predicate.as_str().as_bytes());
    bytes.scope(&target.scope);
    bytes.field(target.profile.as_str().as_bytes());
    bytes.finish()
}

fn canonical_evaluation_target_bytes(target: &StarterProjectionTarget) -> Vec<u8> {
    let mut bytes = CanonicalBytes::new();
    bytes.field(b"engram.state.starter-belief-evaluation-target.v1");
    bytes.field(&canonical_target_bytes(target));
    bytes.timestamp(target.evaluated_at);
    bytes.finish()
}

fn canonical_input_bytes(
    target: &StarterProjectionTarget,
    claims: &BTreeMap<ClaimId, &Claim>,
    relations: &BTreeMap<EdgeId, &ClaimRelation>,
    evidence: &BTreeMap<EdgeId, &ClaimEvidenceRelation>,
    validations: &BTreeMap<Vec<u8>, &BoundValidatorResult>,
) -> Vec<u8> {
    let mut bytes = CanonicalBytes::new();
    bytes.field(b"engram.state.starter-belief-input.v1");
    bytes.field(&canonical_evaluation_target_bytes(target));
    bytes.collection(b"CLAIMS", claims.values(), |bytes, claim| {
        bytes.field(claim.claim_id().as_bytes());
        bytes.field(claim.append_fingerprint().as_bytes());
        bytes.timestamp(claim.recorded_at().timestamp());
    });
    bytes.collection(b"CLAIM_RELATIONS", relations.values(), |bytes, relation| {
        bytes.field(relation.edge_id().as_bytes());
        bytes.field(relation.append_fingerprint().as_bytes());
        bytes.timestamp(relation.recorded_at().timestamp());
    });
    bytes.collection(
        b"EVIDENCE_RELATIONS",
        evidence.values(),
        |bytes, relation| {
            bytes.field(relation.edge_id().as_bytes());
            bytes.field(relation.append_fingerprint().as_bytes());
            bytes.timestamp(relation.recorded_at().timestamp());
        },
    );
    bytes.collection(b"VALIDATIONS", validations.values(), |bytes, validation| {
        bytes.field(&validation.canonical_binding());
    });
    bytes.finish()
}

fn canonical_projection_bytes(
    target: &StarterProjectionTarget,
    input_hash: Sha256Digest,
    current: &StarterBeliefSnapshot,
    history: &[StarterBeliefSnapshot],
) -> Vec<u8> {
    let mut bytes = CanonicalBytes::new();
    bytes.field(b"engram.state.starter-belief-projection.v1");
    bytes.artifact_receipt(&starter_projection_artifact_receipt());
    bytes.artifact_receipt(&target.profile.adjudicator_artifact());
    bytes.field(&canonical_evaluation_target_bytes(target));
    bytes.field(input_hash.as_bytes());
    bytes.field(b"CURRENT");
    bytes.snapshot(current);
    bytes.collection(b"HISTORY", history.iter(), CanonicalBytes::snapshot);
    bytes.finish()
}

struct CanonicalBytes(Vec<u8>);
impl CanonicalBytes {
    fn new() -> Self {
        Self(Vec::new())
    }
    fn finish(self) -> Vec<u8> {
        self.0
    }
    fn field(&mut self, value: &[u8]) {
        self.0
            .extend_from_slice(&u64::try_from(value.len()).unwrap_or(u64::MAX).to_be_bytes());
        self.0.extend_from_slice(value);
    }
    fn optional(&mut self, value: Option<&[u8]>) {
        match value {
            Some(value) => {
                self.0.push(1);
                self.field(value);
            }
            None => self.0.push(0),
        }
    }
    fn collection<'a, T: 'a>(
        &mut self,
        label: &[u8],
        values: impl ExactSizeIterator<Item = T>,
        mut encode: impl FnMut(&mut Self, T),
    ) {
        self.field(label);
        self.field(
            &u64::try_from(values.len())
                .unwrap_or(u64::MAX)
                .to_be_bytes(),
        );
        for value in values {
            encode(self, value);
        }
    }
    fn timestamp(&mut self, value: ExactTimestamp) {
        self.field(&value.seconds().to_be_bytes());
        self.field(&value.nanos().to_be_bytes());
    }
    fn interval(&mut self, value: BeliefInterval) {
        self.timestamp(value.start());
        match value.end() {
            Some(end) => {
                self.0.push(1);
                self.timestamp(end);
            }
            None => self.0.push(0),
        }
    }
    fn artifact_receipt(&mut self, receipt: &StarterArtifactReceipt) {
        self.field(receipt.name().as_bytes());
        self.field(receipt.version().as_bytes());
        self.field(receipt.content_hash().as_bytes());
    }
    fn scope(&mut self, scope: &ClaimScope) {
        self.field(scope.tenant_id().as_bytes());
        self.field(scope.site_id().as_bytes());
        let dimensions = scope.dimensions();
        self.optional(
            dimensions
                .organization_id()
                .map(|id| id.into_bytes().to_vec())
                .as_deref(),
        );
        self.optional(
            dimensions
                .household_id()
                .map(|id| id.into_bytes().to_vec())
                .as_deref(),
        );
        self.optional(
            dimensions
                .user_id()
                .map(|id| id.into_bytes().to_vec())
                .as_deref(),
        );
        self.optional(
            dimensions
                .robot_id()
                .map(|id| id.into_bytes().to_vec())
                .as_deref(),
        );
        self.optional(
            dimensions
                .task_id()
                .map(|id| id.into_bytes().to_vec())
                .as_deref(),
        );
        self.field(scope.purpose().as_str().as_bytes());
        match scope.valid_time() {
            Some(interval) => {
                self.0.push(1);
                self.timestamp(interval.start());
                match interval.end() {
                    Some(end) => {
                        self.0.push(1);
                        self.timestamp(end);
                    }
                    None => self.0.push(0),
                }
            }
            None => self.0.push(0),
        }
        let groups = scope.visibility_groups();
        self.collection(b"VISIBILITY_GROUPS", groups, |bytes, group| {
            bytes.field(group.as_str().as_bytes());
        });
        self.field(scope.privacy().as_str().as_bytes());
    }
    fn snapshot(&mut self, snapshot: &StarterBeliefSnapshot) {
        self.field(snapshot.projection_version().as_bytes());
        self.field(snapshot.adjudicator_version().as_bytes());
        self.field(snapshot.status().as_str().as_bytes());
        self.interval(snapshot.valid_time());
        self.field(&snapshot.probability().get().to_bits().to_be_bytes());
        self.optional(snapshot.selected().map(ExactBeliefValue::canonical_bytes));
        self.collection(
            b"ALTERNATIVES",
            snapshot.alternatives().iter(),
            |bytes, value| bytes.field(value.canonical_bytes()),
        );
        let lineage = snapshot.lineage();
        self.collection(
            b"SUPPORTING_CLAIMS",
            lineage.supporting_claim_ids().iter(),
            |bytes, id| bytes.field(id.as_bytes()),
        );
        self.collection(
            b"CONTRADICTING_CLAIMS",
            lineage.contradicting_claim_ids().iter(),
            |bytes, id| bytes.field(id.as_bytes()),
        );
        self.collection(
            b"UNRESOLVED_CLAIMS",
            lineage.unresolved_claim_ids().iter(),
            |bytes, id| bytes.field(id.as_bytes()),
        );
        self.collection(
            b"CLAIM_RELATIONS",
            lineage.claim_relations().iter(),
            |bytes, edge| {
                bytes.field(edge.edge_id().as_bytes());
                bytes.field(edge.append_fingerprint().as_bytes());
                bytes.timestamp(edge.recorded_at().timestamp());
            },
        );
        self.collection(
            b"EVIDENCE_RELATIONS",
            lineage.evidence_relations().iter(),
            |bytes, edge| {
                bytes.field(edge.edge_id().as_bytes());
                bytes.field(edge.append_fingerprint().as_bytes());
                bytes.timestamp(edge.recorded_at().timestamp());
            },
        );
        self.collection(
            b"VALIDATIONS",
            lineage.validations().iter(),
            |bytes, validation| bytes.field(validation.canonical_binding()),
        );
    }
}
