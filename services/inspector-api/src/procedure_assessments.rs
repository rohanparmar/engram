use std::collections::HashSet;
use std::error::Error;
use std::fmt;

use chrono::{DateTime, Utc};
use engram_execution::ProcedureEffectVerdict;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[path = "procedure_assessment_workspace.rs"]
pub(crate) mod workspace;

const SCHEMA_VERSION: u8 = 1;
pub(crate) const MAX_PROJECTION_REVISION: u64 = 9_007_199_254_740_991;
const LATE_SUPPORTS: &str = "LATE_EVIDENCE_SUPPORTS_EFFECT";
const LATE_CONTRADICTS: &str = "LATE_EVIDENCE_CONTRADICTS_EFFECT";
const LATE_INCONCLUSIVE: &str = "LATE_EVIDENCE_INCONCLUSIVE";
const MAY_CHANGE: [&str; 3] = [
    "EFFECT_VERDICTS",
    "COMPENSATION_NEEDED",
    "CURRENT_ASSURANCE",
];
const CANNOT_CHANGE: [&str; 3] = [
    "ACTION_OUTCOME_STATUS",
    "EXECUTION_HISTORY",
    "RECORDED_TERMINATION",
];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProcedureOperatorProjection {
    pub(crate) schema_version: u8,
    pub(crate) revision: u64,
    pub(crate) termination: ProcedureOperatorTermination,
    pub(crate) effect_verdict_at_termination: ProcedureEffectVerdict,
    pub(crate) effects: Vec<ProcedureOperatorEffect>,
    pub(crate) compensation: ProcedureCompensationProjection,
    pub(crate) late_evidence: ProcedureLateEvidenceProjection,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum ProcedureOperatorTermination {
    Completed,
    SafeStopped {
        cancellation_id: String,
        evidence_ref: String,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProcedureOperatorEffect {
    pub(crate) sequence: u32,
    pub(crate) effect: String,
    pub(crate) expected: bool,
    pub(crate) verdict: String,
    pub(crate) reason_code: String,
    pub(crate) evidence_refs: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProcedureCompensationProjection {
    pub(crate) needed: String,
    pub(crate) reason_codes: Vec<String>,
    pub(crate) action_authorized: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProcedureLateEvidenceProjection {
    pub(crate) apply_as: String,
    pub(crate) fresh_authorization_required: bool,
    pub(crate) may_change: Vec<String>,
    pub(crate) cannot_change: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectionCursor {
    pub(crate) revision: u64,
    pub(crate) projection_hash: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AppendAssessmentCommand {
    pub(crate) assessment_id: Uuid,
    pub(crate) execution_id: Uuid,
    pub(crate) based_on: ProjectionCursor,
    pub(crate) effect_refinements: Vec<EffectRefinement>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EffectRefinement {
    pub(crate) sequence: u32,
    pub(crate) verdict: ProcedureEffectVerdict,
    pub(crate) reason_code: String,
    pub(crate) evidence_refs: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssessmentProvenance {
    pub(crate) actor_id: Uuid,
    pub(crate) projector_id: String,
    pub(crate) projector_version: String,
    pub(crate) recorded_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProcedureAssessmentRecord {
    pub(crate) assessment_id: Uuid,
    pub(crate) execution_id: Uuid,
    pub(crate) revision: u64,
    pub(crate) based_on: ProjectionCursor,
    pub(crate) command_hash: String,
    pub(crate) projection_hash: String,
    pub(crate) actor_id: Uuid,
    pub(crate) projector_id: String,
    pub(crate) projector_version: String,
    pub(crate) recorded_at: DateTime<Utc>,
    pub(crate) effect_refinements: Vec<EffectRefinement>,
    pub(crate) resulting_projection: ProcedureOperatorProjection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum AssessmentAppend {
    Appended(ProcedureAssessmentRecord),
    Replayed(ProcedureAssessmentRecord),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum AssessmentError {
    InvalidRevisionZero,
    InvalidHistory,
    InvalidMetadata,
    ExecutionMismatch,
    EmptyRefinements,
    DuplicateSequence(u32),
    UnknownSequence(u32),
    EmptyEvidence(u32),
    DuplicateEvidence(u32),
    UnknownRevisionZeroEvidence {
        sequence: u32,
        evidence_ref: String,
    },
    InvalidReasonVerdict(u32),
    IdempotencyConflict(Uuid),
    StaleCursor {
        current: ProjectionCursor,
        supplied: ProjectionCursor,
    },
    RevisionOverflow,
    Hashing,
}

impl fmt::Display for AssessmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidRevisionZero => "invalid procedure assessment revision zero",
            Self::InvalidHistory => "invalid procedure assessment history",
            Self::InvalidMetadata => "invalid procedure assessment metadata",
            Self::ExecutionMismatch => "procedure assessment execution mismatch",
            Self::EmptyRefinements => "procedure assessment has no effect refinements",
            Self::DuplicateSequence(_) => "procedure assessment repeats an effect sequence",
            Self::UnknownSequence(_) => "procedure assessment names an unknown effect sequence",
            Self::EmptyEvidence(_) => "procedure assessment refinement has no evidence",
            Self::DuplicateEvidence(_) => {
                "procedure assessment refinement repeats an evidence reference"
            }
            Self::UnknownRevisionZeroEvidence { .. } => {
                "procedure assessment cites evidence absent from revision zero"
            }
            Self::InvalidReasonVerdict(_) => "procedure assessment reason and verdict disagree",
            Self::IdempotencyConflict(_) => "procedure assessment idempotency conflict",
            Self::StaleCursor { .. } => "procedure assessment projection cursor is stale",
            Self::RevisionOverflow => "procedure assessment revision overflow",
            Self::Hashing => "procedure assessment hashing failed",
        })
    }
}

impl Error for AssessmentError {}

pub(crate) fn projection_hash(
    projection: &ProcedureOperatorProjection,
) -> Result<String, AssessmentError> {
    canonical_hash("engram.procedure.operator-projection.v1", projection)
}

pub(crate) fn command_hash(command: &AppendAssessmentCommand) -> Result<String, AssessmentError> {
    let mut canonical = command.clone();
    for refinement in &mut canonical.effect_refinements {
        refinement.evidence_refs.sort_unstable();
    }
    canonical
        .effect_refinements
        .sort_unstable_by_key(|refinement| refinement.sequence);
    canonical_hash("engram.procedure.assessment-command.v1", &canonical)
}

pub(crate) fn projection_cursor(
    projection: &ProcedureOperatorProjection,
) -> Result<ProjectionCursor, AssessmentError> {
    Ok(ProjectionCursor {
        revision: projection.revision,
        projection_hash: projection_hash(projection)?,
    })
}

pub(crate) fn fold_assessments(
    execution_id: Uuid,
    revision_zero: &ProcedureOperatorProjection,
    records: &[ProcedureAssessmentRecord],
) -> Result<ProcedureOperatorProjection, AssessmentError> {
    validate_projection(revision_zero, 0).map_err(|()| AssessmentError::InvalidRevisionZero)?;
    let mut current = revision_zero.clone();
    let mut seen = HashSet::new();
    for record in records {
        if record.execution_id != execution_id
            || !valid_uuid_v7(record.assessment_id)
            || !valid_uuid_v7(record.execution_id)
            || !seen.insert(record.assessment_id)
        {
            return Err(AssessmentError::InvalidHistory);
        }
        let expected_revision = current
            .revision
            .checked_add(1)
            .ok_or(AssessmentError::RevisionOverflow)?;
        let based_on = projection_cursor(&current)?;
        if record.revision != expected_revision || record.based_on != based_on {
            return Err(AssessmentError::InvalidHistory);
        }
        let effect_refinements = canonical_refinements(revision_zero, &record.effect_refinements);
        if record.effect_refinements != effect_refinements {
            return Err(AssessmentError::InvalidHistory);
        }
        let command = AppendAssessmentCommand {
            assessment_id: record.assessment_id,
            execution_id: record.execution_id,
            based_on,
            effect_refinements,
        };
        if record.command_hash != command_hash(&command)?
            || !valid_metadata(
                record.actor_id,
                &record.projector_id,
                &record.projector_version,
            )
        {
            return Err(AssessmentError::InvalidHistory);
        }
        let expected = apply_refinements(revision_zero, &current, &command.effect_refinements)
            .map_err(|_| AssessmentError::InvalidHistory)?;
        if record.resulting_projection != expected
            || record.projection_hash != projection_hash(&expected)?
        {
            return Err(AssessmentError::InvalidHistory);
        }
        current = expected;
    }
    Ok(current)
}

pub(crate) fn append_assessment(
    execution_id: Uuid,
    revision_zero: &ProcedureOperatorProjection,
    records: &[ProcedureAssessmentRecord],
    command: &AppendAssessmentCommand,
    provenance: &AssessmentProvenance,
) -> Result<AssessmentAppend, AssessmentError> {
    let current = fold_assessments(execution_id, revision_zero, records)?;
    if command.execution_id != execution_id {
        return Err(AssessmentError::ExecutionMismatch);
    }
    if !valid_uuid_v7(command.assessment_id) || !valid_uuid_v7(command.execution_id) {
        return Err(AssessmentError::InvalidMetadata);
    }
    let incoming_hash = command_hash(command)?;
    if let Some(stored) = records
        .iter()
        .find(|record| record.assessment_id == command.assessment_id)
    {
        return if stored.command_hash == incoming_hash {
            Ok(AssessmentAppend::Replayed(stored.clone()))
        } else {
            Err(AssessmentError::IdempotencyConflict(command.assessment_id))
        };
    }
    validate_refinements(revision_zero, &command.effect_refinements)?;
    let current_cursor = projection_cursor(&current)?;
    if command.based_on != current_cursor {
        return Err(AssessmentError::StaleCursor {
            current: current_cursor,
            supplied: command.based_on.clone(),
        });
    }
    if !valid_metadata(
        provenance.actor_id,
        &provenance.projector_id,
        &provenance.projector_version,
    ) {
        return Err(AssessmentError::InvalidMetadata);
    }
    let effect_refinements = canonical_refinements(revision_zero, &command.effect_refinements);
    let resulting_projection = apply_refinements(revision_zero, &current, &effect_refinements)?;
    let record = ProcedureAssessmentRecord {
        assessment_id: command.assessment_id,
        execution_id,
        revision: resulting_projection.revision,
        based_on: command.based_on.clone(),
        command_hash: incoming_hash,
        projection_hash: projection_hash(&resulting_projection)?,
        actor_id: provenance.actor_id,
        projector_id: provenance.projector_id.clone(),
        projector_version: provenance.projector_version.clone(),
        recorded_at: provenance.recorded_at,
        effect_refinements,
        resulting_projection,
    };
    Ok(AssessmentAppend::Appended(record))
}

fn canonical_hash<T: Serialize>(domain: &str, value: &T) -> Result<String, AssessmentError> {
    let bytes = serde_json::to_vec(value).map_err(|_| AssessmentError::Hashing)?;
    let byte_count = u64::try_from(bytes.len()).map_err(|_| AssessmentError::Hashing)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(&byte_count.to_be_bytes());
    hasher.update(&bytes);
    Ok(hasher.finalize().to_hex().to_string())
}

fn apply_refinements(
    revision_zero: &ProcedureOperatorProjection,
    current: &ProcedureOperatorProjection,
    refinements: &[EffectRefinement],
) -> Result<ProcedureOperatorProjection, AssessmentError> {
    validate_refinements(revision_zero, refinements)?;
    let refinements = canonical_refinements(revision_zero, refinements);
    let mut next = current.clone();
    next.revision = next
        .revision
        .checked_add(1)
        .ok_or(AssessmentError::RevisionOverflow)?;
    if next.revision > MAX_PROJECTION_REVISION {
        return Err(AssessmentError::RevisionOverflow);
    }
    for refinement in &refinements {
        let effect = next
            .effects
            .iter_mut()
            .find(|effect| effect.sequence == refinement.sequence)
            .ok_or(AssessmentError::UnknownSequence(refinement.sequence))?;
        verdict_text(refinement.verdict).clone_into(&mut effect.verdict);
        effect.reason_code.clone_from(&refinement.reason_code);
        effect.evidence_refs.clone_from(&refinement.evidence_refs);
    }
    next.compensation.reason_codes = compensation_reasons(&next);
    validate_projection(&next, next.revision).map_err(|()| AssessmentError::InvalidHistory)?;
    Ok(next)
}

fn canonical_refinements(
    revision_zero: &ProcedureOperatorProjection,
    refinements: &[EffectRefinement],
) -> Vec<EffectRefinement> {
    let evidence_order = revision_zero_evidence_order(revision_zero);
    let mut canonical = refinements.to_vec();
    canonical.sort_unstable_by_key(|refinement| refinement.sequence);
    for refinement in &mut canonical {
        refinement.evidence_refs.sort_unstable_by_key(|reference| {
            evidence_order
                .iter()
                .position(|candidate| candidate == reference)
                .unwrap_or(usize::MAX)
        });
    }
    canonical
}

fn validate_refinements(
    revision_zero: &ProcedureOperatorProjection,
    refinements: &[EffectRefinement],
) -> Result<(), AssessmentError> {
    if refinements.is_empty() {
        return Err(AssessmentError::EmptyRefinements);
    }
    let evidence = revision_zero_evidence(revision_zero);
    let mut seen = HashSet::new();
    for refinement in refinements {
        if !seen.insert(refinement.sequence) {
            return Err(AssessmentError::DuplicateSequence(refinement.sequence));
        }
        if !revision_zero
            .effects
            .iter()
            .any(|effect| effect.sequence == refinement.sequence)
        {
            return Err(AssessmentError::UnknownSequence(refinement.sequence));
        }
        if refinement.evidence_refs.is_empty() {
            return Err(AssessmentError::EmptyEvidence(refinement.sequence));
        }
        let mut seen_evidence = HashSet::new();
        for reference in &refinement.evidence_refs {
            if !seen_evidence.insert(reference.as_str()) {
                return Err(AssessmentError::DuplicateEvidence(refinement.sequence));
            }
            if !evidence.contains(reference.as_str()) {
                return Err(AssessmentError::UnknownRevisionZeroEvidence {
                    sequence: refinement.sequence,
                    evidence_ref: reference.clone(),
                });
            }
        }
        let valid = matches!(
            (refinement.verdict, refinement.reason_code.as_str()),
            (ProcedureEffectVerdict::Achieved, LATE_SUPPORTS)
                | (ProcedureEffectVerdict::NotAchieved, LATE_CONTRADICTS)
                | (ProcedureEffectVerdict::Unknown, LATE_INCONCLUSIVE)
        );
        if !valid {
            return Err(AssessmentError::InvalidReasonVerdict(refinement.sequence));
        }
    }
    Ok(())
}

fn validate_projection(projection: &ProcedureOperatorProjection, revision: u64) -> Result<(), ()> {
    let valid_termination = match &projection.termination {
        ProcedureOperatorTermination::Completed => true,
        ProcedureOperatorTermination::SafeStopped {
            cancellation_id,
            evidence_ref,
        } => valid_uuid_v7_text(cancellation_id) && valid_exact_text(evidence_ref),
    };
    let mut effect_names = HashSet::new();
    let mut unexpected_seen = false;
    let valid_effects = projection
        .effects
        .iter()
        .enumerate()
        .all(|(index, effect)| {
            let expected_order = !effect.expected || !unexpected_seen;
            if !effect.expected {
                unexpected_seen = true;
            }
            let mut evidence = HashSet::new();
            u32::try_from(index + 1).ok() == Some(effect.sequence)
                && valid_exact_text(&effect.effect)
                && effect_names.insert(effect.effect.as_str())
                && expected_order
                && valid_projection_reason(effect, revision)
                && effect
                    .evidence_refs
                    .iter()
                    .all(|reference| valid_exact_text(reference) && evidence.insert(reference))
        });
    let valid_terminal_aggregate = revision != 0
        || projection.effect_verdict_at_termination != ProcedureEffectVerdict::Achieved
        || projection
            .effects
            .iter()
            .filter(|effect| effect.expected)
            .all(|effect| effect.verdict == "ACHIEVED");
    if projection.schema_version != SCHEMA_VERSION
        || projection.revision != revision
        || projection.revision > MAX_PROJECTION_REVISION
        || projection.effects.is_empty()
        || !valid_termination
        || !valid_effects
        || !valid_terminal_aggregate
        || projection.compensation.needed != "UNKNOWN"
        || projection.compensation.action_authorized
        || projection.compensation.reason_codes != compensation_reasons(projection)
        || projection.late_evidence.apply_as != "APPEND_AND_REPROJECT"
        || !projection.late_evidence.fresh_authorization_required
        || !same_strings(&projection.late_evidence.may_change, &MAY_CHANGE)
        || !same_strings(&projection.late_evidence.cannot_change, &CANNOT_CHANGE)
    {
        return Err(());
    }
    Ok(())
}

fn valid_projection_reason(effect: &ProcedureOperatorEffect, revision: u64) -> bool {
    let terminal_reason = matches!(
        (
            effect.expected,
            effect.verdict.as_str(),
            effect.reason_code.as_str()
        ),
        (true, "ACHIEVED", "EXPECTED_EFFECT_OBSERVED")
            | (false, "ACHIEVED", "UNEXPECTED_EFFECT_OBSERVED")
            | (true, "NOT_ACHIEVED", "EXPECTED_EFFECT_NOT_ACHIEVED")
            | (
                true,
                "UNKNOWN",
                "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED" | "EFFECT_EVIDENCE_UNRESOLVED",
            )
    );
    terminal_reason
        || (revision > 0
            && matches!(
                (effect.verdict.as_str(), effect.reason_code.as_str()),
                ("ACHIEVED", LATE_SUPPORTS)
                    | ("NOT_ACHIEVED", LATE_CONTRADICTS)
                    | ("UNKNOWN", LATE_INCONCLUSIVE)
            ))
}

fn valid_exact_text(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.contains('\0')
}

fn valid_uuid_v7_text(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|uuid| valid_uuid_v7(uuid) && uuid.to_string() == value)
}

fn valid_uuid_v7(uuid: Uuid) -> bool {
    uuid.get_version_num() == 7 && uuid.get_variant() == uuid::Variant::RFC4122
}

fn revision_zero_evidence(projection: &ProcedureOperatorProjection) -> HashSet<&str> {
    revision_zero_evidence_order(projection)
        .into_iter()
        .collect()
}

fn revision_zero_evidence_order(projection: &ProcedureOperatorProjection) -> Vec<&str> {
    let mut seen = HashSet::new();
    let mut evidence = Vec::new();
    for reference in projection
        .effects
        .iter()
        .flat_map(|effect| effect.evidence_refs.iter().map(String::as_str))
    {
        if seen.insert(reference) {
            evidence.push(reference);
        }
    }
    if let ProcedureOperatorTermination::SafeStopped { evidence_ref, .. } = &projection.termination
    {
        if seen.insert(evidence_ref.as_str()) {
            evidence.push(evidence_ref);
        }
    }
    evidence
}

fn compensation_reasons(projection: &ProcedureOperatorProjection) -> Vec<String> {
    let mut reasons = Vec::new();
    if projection
        .effects
        .iter()
        .any(|effect| effect.verdict == "ACHIEVED")
    {
        reasons.push("ACHIEVED_EFFECTS_REMAIN".to_owned());
    }
    if projection.effect_verdict_at_termination == ProcedureEffectVerdict::Unknown
        || projection
            .effects
            .iter()
            .any(|effect| effect.verdict == "UNKNOWN")
    {
        reasons.push("EFFECTS_UNRESOLVED".to_owned());
    }
    reasons.push("NO_COMPENSATION_POLICY_DECISION".to_owned());
    reasons
}

fn verdict_text(verdict: ProcedureEffectVerdict) -> &'static str {
    match verdict {
        ProcedureEffectVerdict::Achieved => "ACHIEVED",
        ProcedureEffectVerdict::NotAchieved => "NOT_ACHIEVED",
        ProcedureEffectVerdict::Unknown => "UNKNOWN",
    }
}

fn same_strings<const N: usize>(actual: &[String], expected: &[&str; N]) -> bool {
    actual.len() == N
        && actual
            .iter()
            .zip(expected)
            .all(|(left, right)| left == right)
}

fn valid_metadata(actor_id: Uuid, projector_id: &str, projector_version: &str) -> bool {
    valid_uuid_v7(actor_id)
        && !projector_id.is_empty()
        && projector_id.trim() == projector_id
        && !projector_version.is_empty()
        && projector_version.trim() == projector_version
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(last: u8) -> Uuid {
        Uuid::from_bytes([1, 148, 0, 0, 0, 0, 112, 0, 128, 0, 0, 0, 0, 0, 0, last])
    }

    fn revision_zero() -> ProcedureOperatorProjection {
        let mut projection = ProcedureOperatorProjection {
            schema_version: 1,
            revision: 0,
            termination: ProcedureOperatorTermination::SafeStopped {
                cancellation_id: id(3).to_string(),
                evidence_ref: "fixture://safe-stop".to_owned(),
            },
            effect_verdict_at_termination: ProcedureEffectVerdict::Unknown,
            effects: vec![
                ProcedureOperatorEffect {
                    sequence: 1,
                    effect: "held($item)".to_owned(),
                    expected: true,
                    verdict: "UNKNOWN".to_owned(),
                    reason_code: "EFFECT_EVIDENCE_UNRESOLVED".to_owned(),
                    evidence_refs: vec!["fixture://grasp".to_owned()],
                },
                ProcedureOperatorEffect {
                    sequence: 2,
                    effect: "located_in($item,$destination)".to_owned(),
                    expected: true,
                    verdict: "UNKNOWN".to_owned(),
                    reason_code: "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED".to_owned(),
                    evidence_refs: Vec::new(),
                },
            ],
            compensation: ProcedureCompensationProjection {
                needed: "UNKNOWN".to_owned(),
                reason_codes: Vec::new(),
                action_authorized: false,
            },
            late_evidence: ProcedureLateEvidenceProjection {
                apply_as: "APPEND_AND_REPROJECT".to_owned(),
                fresh_authorization_required: true,
                may_change: MAY_CHANGE.iter().map(ToString::to_string).collect(),
                cannot_change: CANNOT_CHANGE.iter().map(ToString::to_string).collect(),
            },
        };
        projection.compensation.reason_codes = compensation_reasons(&projection);
        projection
    }

    fn provenance() -> AssessmentProvenance {
        AssessmentProvenance {
            actor_id: id(4),
            projector_id: "engram-http/procedure-assessment".to_owned(),
            projector_version: "draft-1".to_owned(),
            recorded_at: "2026-08-06T10:00:00Z".parse().expect("valid fixture time"),
        }
    }

    fn command(root: &ProcedureOperatorProjection) -> AppendAssessmentCommand {
        AppendAssessmentCommand {
            assessment_id: id(5),
            execution_id: id(1),
            based_on: projection_cursor(root).expect("revision zero hashes"),
            effect_refinements: vec![EffectRefinement {
                sequence: 1,
                verdict: ProcedureEffectVerdict::Achieved,
                reason_code: LATE_SUPPORTS.to_owned(),
                evidence_refs: vec!["fixture://grasp".to_owned()],
            }],
        }
    }

    #[test]
    fn append_preserves_terminal_facts_and_advances_one_revision() {
        let root = revision_zero();
        let appended = append_assessment(id(1), &root, &[], &command(&root), &provenance())
            .expect("valid refinement appends");
        let AssessmentAppend::Appended(record) = appended else {
            panic!("first append must not replay");
        };
        assert_eq!(record.revision, 1);
        assert_eq!(record.resulting_projection.termination, root.termination);
        assert_eq!(
            record.resulting_projection.effect_verdict_at_termination,
            root.effect_verdict_at_termination
        );
        assert_eq!(record.resulting_projection.effects[0].verdict, "ACHIEVED");
        assert_eq!(
            record.resulting_projection.compensation.reason_codes,
            [
                "ACHIEVED_EFFECTS_REMAIN",
                "EFFECTS_UNRESOLVED",
                "NO_COMPENSATION_POLICY_DECISION"
            ]
        );
    }

    #[test]
    fn exact_replay_returns_the_exact_stored_snapshot_and_drift_conflicts() {
        let root = revision_zero();
        let first_command = command(&root);
        let AssessmentAppend::Appended(first_record) =
            append_assessment(id(1), &root, &[], &first_command, &provenance()).unwrap()
        else {
            unreachable!()
        };
        let mut second_command = command(&first_record.resulting_projection);
        second_command.assessment_id = id(6);
        let AssessmentAppend::Appended(second_record) = append_assessment(
            id(1),
            &root,
            std::slice::from_ref(&first_record),
            &second_command,
            &provenance(),
        )
        .unwrap() else {
            unreachable!()
        };
        let history = [first_record.clone(), second_record];
        assert_eq!(
            append_assessment(id(1), &root, &history, &first_command, &provenance(),),
            Ok(AssessmentAppend::Replayed(first_record.clone()))
        );
        let mut changed = first_command;
        changed.effect_refinements[0].verdict = ProcedureEffectVerdict::Unknown;
        assert_eq!(
            append_assessment(id(1), &root, &history, &changed, &provenance()),
            Err(AssessmentError::IdempotencyConflict(id(5)))
        );
    }

    #[test]
    fn stale_cursor_and_invalid_refinements_fail_closed() {
        let root = revision_zero();
        let first_command = command(&root);
        let AssessmentAppend::Appended(record) =
            append_assessment(id(1), &root, &[], &first_command, &provenance()).unwrap()
        else {
            unreachable!()
        };
        let mut stale = command(&root);
        stale.assessment_id = id(6);
        assert!(matches!(
            append_assessment(id(1), &root, &[record], &stale, &provenance()),
            Err(AssessmentError::StaleCursor { .. })
        ));
        let mut invalid = command(&root);
        invalid.effect_refinements[0].evidence_refs = vec!["fixture://new".to_owned()];
        assert!(matches!(
            append_assessment(id(1), &root, &[], &invalid, &provenance()),
            Err(AssessmentError::UnknownRevisionZeroEvidence { .. })
        ));
        invalid.effect_refinements[0].evidence_refs =
            vec!["fixture://grasp".to_owned(), "fixture://grasp".to_owned()];
        assert_eq!(
            append_assessment(id(1), &root, &[], &invalid, &provenance()),
            Err(AssessmentError::DuplicateEvidence(1))
        );
        invalid.effect_refinements[0].evidence_refs = vec!["fixture://grasp".to_owned()];
        invalid.effect_refinements[0].reason_code = LATE_CONTRADICTS.to_owned();
        assert_eq!(
            append_assessment(id(1), &root, &[], &invalid, &provenance()),
            Err(AssessmentError::InvalidReasonVerdict(1))
        );
    }

    #[test]
    fn fold_rejects_a_broken_hash_chain_or_mutated_snapshot() {
        let root = revision_zero();
        let AssessmentAppend::Appended(mut record) =
            append_assessment(id(1), &root, &[], &command(&root), &provenance()).unwrap()
        else {
            unreachable!()
        };
        record.resulting_projection.effects[0].effect = "rewritten($item)".to_owned();
        assert_eq!(
            fold_assessments(id(1), &root, &[record]),
            Err(AssessmentError::InvalidHistory)
        );
    }

    #[test]
    fn fold_rejects_noncanonical_stored_refinements() {
        let root = revision_zero();
        let mut assessment = command(&root);
        assessment.effect_refinements[0].evidence_refs = vec![
            "fixture://safe-stop".to_owned(),
            "fixture://grasp".to_owned(),
        ];
        let AssessmentAppend::Appended(mut record) =
            append_assessment(id(1), &root, &[], &assessment, &provenance()).unwrap()
        else {
            unreachable!()
        };
        record.effect_refinements[0].evidence_refs.reverse();

        assert_eq!(
            fold_assessments(id(1), &root, &[record]),
            Err(AssessmentError::InvalidHistory)
        );
    }

    #[test]
    fn fold_maps_invalid_stored_refinements_to_corrupt_history() {
        let root = revision_zero();
        let AssessmentAppend::Appended(mut record) =
            append_assessment(id(1), &root, &[], &command(&root), &provenance()).unwrap()
        else {
            unreachable!()
        };
        record.effect_refinements.clear();
        record.command_hash = command_hash(&AppendAssessmentCommand {
            assessment_id: record.assessment_id,
            execution_id: record.execution_id,
            based_on: record.based_on.clone(),
            effect_refinements: Vec::new(),
        })
        .unwrap();

        assert_eq!(
            fold_assessments(id(1), &root, &[record]),
            Err(AssessmentError::InvalidHistory)
        );
    }

    #[test]
    fn canonical_hashes_are_stable_and_refinement_order_is_semantic_free() {
        let root = revision_zero();
        let mut ordered = command(&root);
        ordered.effect_refinements.push(EffectRefinement {
            sequence: 2,
            verdict: ProcedureEffectVerdict::Unknown,
            reason_code: LATE_INCONCLUSIVE.to_owned(),
            evidence_refs: vec!["fixture://grasp".to_owned()],
        });
        let mut reversed = ordered.clone();
        reversed.effect_refinements.reverse();

        assert_eq!(
            projection_hash(&root).unwrap(),
            "25fe76f480221fa0eeaa3e1a14d8b2c4923a7d048dc84083df5022040474ba45"
        );
        assert_eq!(command_hash(&ordered), command_hash(&reversed));
        assert_eq!(
            command_hash(&ordered).unwrap(),
            "17dc7c564a49374218d87a883e82c61b5b9f4d60aba2c80e772c559b99b14f7d"
        );

        let mut evidence_ordered = command(&root);
        evidence_ordered.effect_refinements[0].evidence_refs = vec![
            "fixture://safe-stop".to_owned(),
            "fixture://grasp".to_owned(),
        ];
        let mut evidence_reversed = evidence_ordered.clone();
        evidence_reversed.effect_refinements[0]
            .evidence_refs
            .reverse();
        assert_eq!(
            command_hash(&evidence_ordered),
            command_hash(&evidence_reversed)
        );
        let AssessmentAppend::Appended(record) =
            append_assessment(id(1), &root, &[], &evidence_ordered, &provenance()).unwrap()
        else {
            unreachable!()
        };
        assert_eq!(
            record.effect_refinements[0].evidence_refs,
            ["fixture://grasp", "fixture://safe-stop"]
        );
        assert_eq!(
            record.resulting_projection.effects[0].evidence_refs,
            ["fixture://grasp", "fixture://safe-stop"]
        );
    }

    #[test]
    fn revision_zero_is_strict_and_fully_validated() {
        let root = revision_zero();
        let mut json = serde_json::to_value(&root).unwrap();
        json.as_object_mut()
            .unwrap()
            .insert("unbound".to_owned(), serde_json::Value::Bool(true));
        assert!(serde_json::from_value::<ProcedureOperatorProjection>(json).is_err());

        let mut duplicate_evidence = root.clone();
        duplicate_evidence.effects[0]
            .evidence_refs
            .push("fixture://grasp".to_owned());
        assert_eq!(
            fold_assessments(id(1), &duplicate_evidence, &[]),
            Err(AssessmentError::InvalidRevisionZero)
        );

        let mut invalid_aggregate = root.clone();
        invalid_aggregate.effect_verdict_at_termination = ProcedureEffectVerdict::Achieved;
        assert_eq!(
            fold_assessments(id(1), &invalid_aggregate, &[]),
            Err(AssessmentError::InvalidRevisionZero)
        );

        let mut invalid_termination = root;
        let ProcedureOperatorTermination::SafeStopped {
            cancellation_id, ..
        } = &mut invalid_termination.termination
        else {
            unreachable!()
        };
        *cancellation_id = "not-a-uuid".to_owned();
        assert_eq!(
            fold_assessments(id(1), &invalid_termination, &[]),
            Err(AssessmentError::InvalidRevisionZero)
        );
    }
}
