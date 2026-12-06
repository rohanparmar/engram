//! Deterministic state projections derived from immutable Engram history.

pub mod belief;
pub mod starter;

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

use serde::Serialize;

pub const OWNERSHIP_PROJECTION_VERSION: &str = "engram-state/ownership-projector-v0";
pub const OWNERSHIP_ADJUDICATOR_VERSION: &str = "engram-state/owned-by-starter-v0";

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct ClaimId([u8; 16]);

impl ClaimId {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn into_bytes(self) -> [u8; 16] {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct EntityId([u8; 16]);

impl EntityId {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn into_bytes(self) -> [u8; 16] {
        self.0
    }
}

/// Exact prototype world time. Adapters must not populate this from a lossy
/// database timestamp while claiming nanosecond preservation.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct WorldTime(i64);

impl WorldTime {
    #[must_use]
    pub const fn from_unix_nanos(unix_nanos: i64) -> Self {
        Self(unix_nanos)
    }

    #[must_use]
    pub const fn unix_nanos(self) -> i64 {
        self.0
    }
}

/// Exact prototype record time, kept distinct from [`WorldTime`] by type.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct RecordedTime(i64);

impl RecordedTime {
    #[must_use]
    pub const fn from_unix_nanos(unix_nanos: i64) -> Self {
        Self(unix_nanos)
    }

    #[must_use]
    pub const fn unix_nanos(self) -> i64 {
        self.0
    }
}

/// A world-valid interval with inclusive start and exclusive optional end.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ValidTime {
    start: WorldTime,
    end: Option<WorldTime>,
}

impl ValidTime {
    #[must_use]
    pub const fn new(start: WorldTime, end: Option<WorldTime>) -> Self {
        Self { start, end }
    }

    #[must_use]
    pub const fn starting_at(start: WorldTime) -> Self {
        Self { start, end: None }
    }

    #[must_use]
    pub const fn start(self) -> WorldTime {
        self.start
    }

    #[must_use]
    pub const fn end(self) -> Option<WorldTime> {
        self.end
    }

    fn is_well_formed(self) -> bool {
        match self.end {
            Some(end) => self.start < end,
            None => true,
        }
    }

    fn contains(self, time: WorldTime) -> bool {
        self.start <= time
            && match self.end {
                Some(end) => time < end,
                None => true,
            }
    }
}

/// One immutable candidate assertion for the fixed `owned_by` predicate.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct OwnershipClaim {
    claim_id: ClaimId,
    subject_entity_id: EntityId,
    owner_entity_id: EntityId,
    valid_time: ValidTime,
    recorded_at: RecordedTime,
}

impl OwnershipClaim {
    #[must_use]
    pub const fn new(
        claim_id: ClaimId,
        subject_entity_id: EntityId,
        owner_entity_id: EntityId,
        valid_time: ValidTime,
        recorded_at: RecordedTime,
    ) -> Self {
        Self {
            claim_id,
            subject_entity_id,
            owner_entity_id,
            valid_time,
            recorded_at,
        }
    }

    #[must_use]
    pub const fn recorded_at(&self) -> RecordedTime {
        self.recorded_at
    }
}

/// Explicit lineage: the newer claim supersedes the older claim.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct OwnershipTransfer {
    superseding_claim_id: ClaimId,
    superseded_claim_id: ClaimId,
}

impl OwnershipTransfer {
    #[must_use]
    pub const fn new(superseding_claim_id: ClaimId, superseded_claim_id: ClaimId) -> Self {
        Self {
            superseding_claim_id,
            superseded_claim_id,
        }
    }
}

/// All inputs required by the deterministic ownership projection seam.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnershipProjectionRequest {
    subject_entity_id: EntityId,
    world_at: WorldTime,
    claims: Vec<OwnershipClaim>,
    transfers: Vec<OwnershipTransfer>,
}

impl OwnershipProjectionRequest {
    #[must_use]
    pub const fn new(
        subject_entity_id: EntityId,
        world_at: WorldTime,
        claims: Vec<OwnershipClaim>,
        transfers: Vec<OwnershipTransfer>,
    ) -> Self {
        Self {
            subject_entity_id,
            world_at,
            claims,
            transfers,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ValidatorVerdict {
    Support,
    Contradict,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OwnershipValidationReason {
    UncontestedOwnershipClaim,
    ValidOwnershipTransfer,
    SupersededAtLaterWorldTime,
    ConflictingActiveOwnership,
    InvalidWorldValidInterval,
    TransferNotLaterInWorldTime,
    SubjectMismatch,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ClaimValidation {
    pub claim_id: ClaimId,
    pub verdict: ValidatorVerdict,
    pub reason_codes: Vec<OwnershipValidationReason>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OwnershipBeliefStatus {
    Unknown,
    Provisional,
    Disputed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OwnershipBeliefSnapshot {
    pub subject_entity_id: EntityId,
    pub selected_owner_entity_id: Option<EntityId>,
    pub alternative_owner_entity_ids: Vec<EntityId>,
    pub status: OwnershipBeliefStatus,
    pub valid_time: ValidTime,
    pub supporting_claim_ids: Vec<ClaimId>,
    pub contradicting_claim_ids: Vec<ClaimId>,
    pub projection_version: &'static str,
    pub adjudicator_version: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OwnershipProjection {
    pub current: OwnershipBeliefSnapshot,
    pub history: Vec<OwnershipBeliefSnapshot>,
    pub validations: Vec<ClaimValidation>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OwnershipProjectionError {
    ConflictingClaimIdentity(ClaimId),
    SelfTransfer(ClaimId),
    UnknownSupersedingClaim(ClaimId),
    UnknownSupersededClaim(ClaimId),
    TransferSubjectMismatch,
}

impl fmt::Display for OwnershipProjectionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConflictingClaimIdentity(_) => {
                formatter.write_str("one claim ID names different immutable ownership claims")
            }
            Self::SelfTransfer(_) => {
                formatter.write_str("an ownership claim cannot supersede itself")
            }
            Self::UnknownSupersedingClaim(_) => {
                formatter.write_str("ownership lineage references an unknown superseding claim")
            }
            Self::UnknownSupersededClaim(_) => {
                formatter.write_str("ownership lineage references an unknown superseded claim")
            }
            Self::TransferSubjectMismatch => {
                formatter.write_str("ownership lineage crosses subject entities")
            }
        }
    }
}

impl Error for OwnershipProjectionError {}

#[derive(Clone, Debug)]
struct Assessment {
    verdict: ValidatorVerdict,
    reasons: BTreeSet<OwnershipValidationReason>,
    usable: bool,
}

/// Validate and project the complete fixed-predicate ownership claim set.
///
/// The implementation canonicalizes set inputs before adjudication. Record
/// time remains lineage metadata and never breaks a world-state tie.
///
/// # Errors
///
/// Returns [`OwnershipProjectionError`] when claim identities conflict or
/// transfer lineage is self-referential, dangling, or crosses subjects.
pub fn project_ownership(
    request: OwnershipProjectionRequest,
) -> Result<OwnershipProjection, OwnershipProjectionError> {
    let OwnershipProjectionRequest {
        subject_entity_id,
        world_at,
        mut claims,
        mut transfers,
    } = request;

    claims.sort();
    claims = unique_claims(&claims)?;
    transfers.sort();
    transfers.dedup();

    let mut assessments = assess_claims(subject_entity_id, &claims);
    let effective_ends = apply_transfers(&claims, &transfers, &mut assessments)?;

    let mut boundaries = BTreeSet::new();
    for (index, claim) in claims.iter().enumerate() {
        if assessments[index].usable {
            boundaries.insert(claim.valid_time.start());
            if let Some(end) = effective_ends[index] {
                boundaries.insert(end);
            }
        }
    }
    let boundaries = boundaries.into_iter().collect::<Vec<_>>();
    let mut history = Vec::new();
    for (position, start) in boundaries.iter().copied().enumerate() {
        let end = boundaries.get(position + 1).copied();
        let active = claims
            .iter()
            .enumerate()
            .filter_map(|(index, claim)| {
                (assessments[index].usable
                    && claim.valid_time.start() <= start
                    && effective_ends[index].is_none_or(|claim_end| start < claim_end))
                .then_some(index)
            })
            .collect::<Vec<_>>();
        if active.is_empty() {
            continue;
        }
        history.push(snapshot(
            subject_entity_id,
            ValidTime::new(start, end),
            &active,
            &claims,
            &mut assessments,
        ));
    }

    let current = history
        .iter()
        .find(|snapshot| snapshot.valid_time.contains(world_at))
        .cloned()
        .unwrap_or_else(|| {
            let next_boundary = boundaries
                .iter()
                .copied()
                .find(|boundary| *boundary > world_at);
            OwnershipBeliefSnapshot {
                subject_entity_id,
                selected_owner_entity_id: None,
                alternative_owner_entity_ids: Vec::new(),
                status: OwnershipBeliefStatus::Unknown,
                valid_time: ValidTime::new(world_at, next_boundary),
                supporting_claim_ids: Vec::new(),
                contradicting_claim_ids: Vec::new(),
                projection_version: OWNERSHIP_PROJECTION_VERSION,
                adjudicator_version: OWNERSHIP_ADJUDICATOR_VERSION,
            }
        });
    let validations = claims
        .iter()
        .zip(assessments)
        .map(|(claim, assessment)| ClaimValidation {
            claim_id: claim.claim_id,
            verdict: assessment.verdict,
            reason_codes: assessment.reasons.into_iter().collect(),
        })
        .collect();

    Ok(OwnershipProjection {
        current,
        history,
        validations,
    })
}

fn assess_claims(subject_entity_id: EntityId, claims: &[OwnershipClaim]) -> Vec<Assessment> {
    claims
        .iter()
        .map(|claim| {
            if claim.subject_entity_id != subject_entity_id {
                Assessment {
                    verdict: ValidatorVerdict::Unknown,
                    reasons: BTreeSet::from([OwnershipValidationReason::SubjectMismatch]),
                    usable: false,
                }
            } else if !claim.valid_time.is_well_formed() {
                Assessment {
                    verdict: ValidatorVerdict::Contradict,
                    reasons: BTreeSet::from([OwnershipValidationReason::InvalidWorldValidInterval]),
                    usable: false,
                }
            } else {
                Assessment {
                    verdict: ValidatorVerdict::Support,
                    reasons: BTreeSet::from([OwnershipValidationReason::UncontestedOwnershipClaim]),
                    usable: true,
                }
            }
        })
        .collect()
}

fn apply_transfers(
    claims: &[OwnershipClaim],
    transfers: &[OwnershipTransfer],
    assessments: &mut [Assessment],
) -> Result<Vec<Option<WorldTime>>, OwnershipProjectionError> {
    let claim_indexes = claims
        .iter()
        .enumerate()
        .map(|(index, claim)| (claim.claim_id, index))
        .collect::<BTreeMap<_, _>>();
    let mut valid_transfers = Vec::new();
    for transfer in transfers {
        if transfer.superseding_claim_id == transfer.superseded_claim_id {
            return Err(OwnershipProjectionError::SelfTransfer(
                transfer.superseding_claim_id,
            ));
        }
        let &superseding_index = claim_indexes.get(&transfer.superseding_claim_id).ok_or(
            OwnershipProjectionError::UnknownSupersedingClaim(transfer.superseding_claim_id),
        )?;
        let &superseded_index = claim_indexes.get(&transfer.superseded_claim_id).ok_or(
            OwnershipProjectionError::UnknownSupersededClaim(transfer.superseded_claim_id),
        )?;
        let superseding = &claims[superseding_index];
        let superseded = &claims[superseded_index];
        if superseding.subject_entity_id != superseded.subject_entity_id {
            return Err(OwnershipProjectionError::TransferSubjectMismatch);
        }
        if superseding.valid_time.start() <= superseded.valid_time.start() {
            let assessment = &mut assessments[superseding_index];
            assessment.verdict = ValidatorVerdict::Contradict;
            assessment.reasons =
                BTreeSet::from([OwnershipValidationReason::TransferNotLaterInWorldTime]);
            assessment.usable = false;
            continue;
        }
        valid_transfers.push((superseding_index, superseded_index));
    }

    let mut effective_ends = claims
        .iter()
        .map(|claim| claim.valid_time.end())
        .collect::<Vec<_>>();
    for (superseding_index, superseded_index) in valid_transfers {
        if !assessments[superseding_index].usable || !assessments[superseded_index].usable {
            continue;
        }
        let transfer_time = claims[superseding_index].valid_time.start();
        if effective_ends[superseded_index].is_none_or(|end| transfer_time < end) {
            effective_ends[superseded_index] = Some(transfer_time);
        }
        assessments[superseding_index]
            .reasons
            .insert(OwnershipValidationReason::ValidOwnershipTransfer);
        assessments[superseded_index]
            .reasons
            .insert(OwnershipValidationReason::SupersededAtLaterWorldTime);
    }
    Ok(effective_ends)
}

fn unique_claims(
    claims: &[OwnershipClaim],
) -> Result<Vec<OwnershipClaim>, OwnershipProjectionError> {
    let mut unique = Vec::with_capacity(claims.len());
    let mut index = 0;
    while index < claims.len() {
        let claim_id = claims[index].claim_id;
        let mut next = index + 1;
        while next < claims.len() && claims[next].claim_id == claim_id {
            next += 1;
        }
        if claims[index..next]
            .iter()
            .any(|candidate| candidate != &claims[index])
        {
            return Err(OwnershipProjectionError::ConflictingClaimIdentity(claim_id));
        }
        unique.push(claims[index].clone());
        index = next;
    }
    Ok(unique)
}

fn snapshot(
    subject_entity_id: EntityId,
    valid_time: ValidTime,
    active: &[usize],
    claims: &[OwnershipClaim],
    assessments: &mut [Assessment],
) -> OwnershipBeliefSnapshot {
    let owners = active
        .iter()
        .map(|index| claims[*index].owner_entity_id)
        .collect::<BTreeSet<_>>();
    if owners.len() == 1 {
        OwnershipBeliefSnapshot {
            subject_entity_id,
            selected_owner_entity_id: owners.first().copied(),
            alternative_owner_entity_ids: Vec::new(),
            status: OwnershipBeliefStatus::Provisional,
            valid_time,
            supporting_claim_ids: active.iter().map(|index| claims[*index].claim_id).collect(),
            contradicting_claim_ids: Vec::new(),
            projection_version: OWNERSHIP_PROJECTION_VERSION,
            adjudicator_version: OWNERSHIP_ADJUDICATOR_VERSION,
        }
    } else {
        for index in active {
            let assessment = &mut assessments[*index];
            assessment.verdict = ValidatorVerdict::Unknown;
            assessment
                .reasons
                .remove(&OwnershipValidationReason::UncontestedOwnershipClaim);
            assessment
                .reasons
                .insert(OwnershipValidationReason::ConflictingActiveOwnership);
        }
        OwnershipBeliefSnapshot {
            subject_entity_id,
            selected_owner_entity_id: None,
            alternative_owner_entity_ids: owners.into_iter().collect(),
            status: OwnershipBeliefStatus::Disputed,
            valid_time,
            supporting_claim_ids: Vec::new(),
            contradicting_claim_ids: active.iter().map(|index| claims[*index].claim_id).collect(),
            projection_version: OWNERSHIP_PROJECTION_VERSION,
            adjudicator_version: OWNERSHIP_ADJUDICATOR_VERSION,
        }
    }
}

pub mod registry;
pub use registry::{PredicateRegistry, PredicateSpec};
