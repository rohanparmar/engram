//! Bounded read-only cockpit history projected from admitted canonical Events.
use super::{
    database, demo, execution_wire, plan_wire, wire, Change, Message, MissionError,
    MissionSnapshot, OwnerConfiguration, SchemaAdmission, SourceAdmissionPolicySnapshot,
    Transaction, Uuid,
};

/// One read-only cockpit projection from a consistent authorized transaction.
#[derive(Debug, PartialEq)]
pub struct MissionPresentation {
    /// Current canonical mission state; this grants no execution authority.
    pub state: MissionSnapshot,
    /// At most 32 recent signed history entries in original durable order.
    pub events: Vec<demo::PresentationEvent>,
}

pub(super) async fn recent_events(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    configuration: &OwnerConfiguration,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
) -> Result<Vec<demo::PresentationEvent>, MissionError> {
    let scope = &state.definition.scope;
    let after = state.mission_sequence.saturating_sub(32);
    let rows = tx.query("SELECT h.mission_sequence::text,h.event_id,a.protobuf FROM engram.swarm_mission_history h JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE h.tenant_id=$1 AND h.site_id=$2 AND h.purpose=$3 AND h.mission_id=$4 AND h.mission_sequence > $5::text::numeric AND h.mission_sequence <= $6::text::numeric ORDER BY h.mission_sequence LIMIT 32", &[&scope.tenant_id,&scope.site_id,&scope.purpose,&scope.mission_id,&after.to_string(),&state.mission_sequence.to_string()]).await.map_err(database)?;
    let mut sequence = after;
    let mut events = Vec::with_capacity(rows.len());
    for row in rows {
        sequence = sequence
            .checked_add(1)
            .ok_or(MissionError::InvalidStoredState)?;
        let recorded: String = row.get(0);
        if recorded != sequence.to_string() {
            return Err(MissionError::InvalidStoredState);
        }
        let bytes: Vec<u8> = row.get(2);
        let admitted = admission
            .decode(&bytes)
            .map_err(|_| MissionError::InvalidStoredState)?;
        let envelope = admitted.event();
        if envelope.event_id != row.get::<_, Uuid>(1).as_bytes()
            || envelope.tenant_id != scope.tenant_id.as_bytes()
            || envelope.site_id != scope.site_id.as_bytes()
            || envelope.source_actor_id != configuration.source_actor_id.as_bytes()
        {
            return Err(MissionError::InvalidStoredState);
        }
        let payload = envelope
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let event = project(
            &envelope.event_type,
            &payload.value,
            &wire::scope_proto(scope),
            sequence,
        )?;
        candidate
            .evaluate(admitted)
            .map_err(|_| MissionError::AdmissionDenied)?;
        events.push(event);
    }
    if sequence != state.mission_sequence {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(events)
}

fn project(
    event_type: &str,
    payload: &[u8],
    scope: &demo::Scope,
    sequence: u64,
) -> Result<demo::PresentationEvent, MissionError> {
    let (record_scope, record_sequence, kind, summary, subject_name) = match event_type {
        wire::EVENT_TYPE => {
            let event = demo::MissionHistoryEvent::decode(payload)
                .map_err(|_| MissionError::InvalidStoredState)?;
            let (kind, summary, subject) =
                match event.operation.ok_or(MissionError::InvalidStoredState)? {
                    Change::Created(_) => ("mission", "Mission created".into(), String::new()),
                    Change::Assigned(assignment) => (
                        "assignment",
                        format!("Assigned {}", assignment.task_name),
                        assignment.task_name,
                    ),
                    Change::SupervisorReplaced(_) => (
                        "supervisor",
                        format!("Supervisor generation {}", event.coordinator_generation),
                        String::new(),
                    ),
                };
            (event.scope, event.mission_sequence, kind, summary, subject)
        }
        plan_wire::EVENT_TYPE => {
            let event = demo::MissionPlanHistoryEvent::decode(payload)
                .map_err(|_| MissionError::InvalidStoredState)?;
            let summary = match event.operation.ok_or(MissionError::InvalidStoredState)? {
                demo::mission_plan_history_event::Operation::CatalogueFrozen(_) => {
                    "Construction catalogue frozen".into()
                }
                demo::mission_plan_history_event::Operation::PlanAccepted(plan) => {
                    format!("Plan revision {} accepted", plan.revision)
                }
            };
            (
                event.scope,
                event.mission_sequence,
                "plan",
                summary,
                String::new(),
            )
        }
        execution_wire::EVENT_TYPE => {
            let event = demo::MissionExecutionEvent::decode(payload)
                .map_err(|_| MissionError::InvalidStoredState)?;
            let (kind, summary, subject) =
                execution_entry(event.operation.ok_or(MissionError::InvalidStoredState)?)?;
            (event.scope, event.mission_sequence, kind, summary, subject)
        }
        super::restore_wire::EVENT_TYPE => {
            let event = demo::MissionRestoreEvent::decode(payload)
                .map_err(|_| MissionError::InvalidStoredState)?;
            let summary = match event.operation.ok_or(MissionError::InvalidStoredState)? {
                demo::mission_restore_event::Operation::Begun(_) => {
                    "Resting restore begun; dispatch blocked"
                }
                demo::mission_restore_event::Operation::Committed(_) => {
                    "Resting restore committed; activation pending"
                }
                demo::mission_restore_event::Operation::Activated(_) => {
                    "Resting restore activation acknowledged"
                }
            };
            (
                event.scope,
                event.mission_sequence,
                "restore",
                summary.into(),
                String::new(),
            )
        }
        _ => return Err(MissionError::InvalidStoredState),
    };
    if record_scope.as_ref() != Some(scope) || record_sequence != sequence || sequence == 0 {
        return Err(MissionError::InvalidStoredState);
    }
    Ok(demo::PresentationEvent {
        cursor: sequence,
        kind: kind.into(),
        summary,
        subject_name,
    })
}

fn execution_entry(
    operation: demo::mission_execution_event::Operation,
) -> Result<(&'static str, String, String), MissionError> {
    use demo::mission_execution_event::Operation;
    match operation {
        Operation::Configured(_) => Ok((
            "configuration",
            "Execution profile configured".into(),
            String::new(),
        )),
        Operation::PolicyConfigured(_) => Ok((
            "policy",
            "Simulation policy configured".into(),
            String::new(),
        )),
        Operation::CooperativeConsent(_) => Ok((
            "consent",
            "Cooperative consent recorded".into(),
            String::new(),
        )),
        Operation::Requested(request) => {
            let input = request.input.ok_or(MissionError::InvalidStoredState)?;
            let decision = request.decision.ok_or(MissionError::InvalidStoredState)?;
            let verdict = engram_core::proto::Decision::try_from(decision.final_decision)
                .map_err(|_| MissionError::InvalidStoredState)?;
            Ok((
                "decision",
                format!(
                    "Decision {} for {}",
                    verdict.as_str_name().trim_start_matches("DECISION_"),
                    input.task_name
                ),
                input.task_name,
            ))
        }
        Operation::Reported(reported) => {
            let report = reported.report.ok_or(MissionError::InvalidStoredState)?;
            let phase = demo::AdapterPhase::try_from(report.phase)
                .map_err(|_| MissionError::InvalidStoredState)?;
            Ok((
                "report",
                format!(
                    "Adapter {}",
                    phase.as_str_name().trim_start_matches("ADAPTER_PHASE_")
                ),
                wire::id(&report.execution_id)?.to_string(),
            ))
        }
        Operation::Verified(verified) => {
            let verification = verified
                .verification
                .ok_or(MissionError::InvalidStoredState)?;
            let outcome = verified.outcome.ok_or(MissionError::InvalidStoredState)?;
            let verdict = demo::EffectVerdict::try_from(verification.verdict)
                .map_err(|_| MissionError::InvalidStoredState)?;
            let status = engram_core::proto::ActionOutcomeStatus::try_from(outcome.status)
                .map_err(|_| MissionError::InvalidStoredState)?;
            Ok((
                "outcome",
                format!(
                    "Effect {} · outcome {}{}",
                    verdict.as_str_name().trim_start_matches("EFFECT_VERDICT_"),
                    status
                        .as_str_name()
                        .trim_start_matches("ACTION_OUTCOME_STATUS_"),
                    if verified.stage_name.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", verified.stage_name)
                    }
                ),
                wire::id(&verification.execution_id)?.to_string(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_journal_keeps_original_sequence_and_assignment_is_not_success() {
        let payload = include_bytes!("../../../../tests/swarm/contracts/goldens/task-assigned.pb");
        let record = demo::MissionHistoryEvent::decode(payload.as_slice()).unwrap();
        let event = project(
            wire::EVENT_TYPE,
            payload,
            record.scope.as_ref().unwrap(),
            record.mission_sequence,
        )
        .unwrap();
        let Some(Change::Assigned(assignment)) = record.operation else {
            panic!("fixture")
        };
        assert_eq!(event.cursor, record.mission_sequence);
        assert_eq!(event.subject_name, assignment.task_name);
        assert_eq!(event.kind, "assignment");
        assert!(event.summary.contains("Assigned"));
        assert!(!event.summary.contains("VERIFIED"));
        let mut other = record.scope.unwrap();
        other.mission_id = Uuid::now_v7().as_bytes().to_vec();
        assert_eq!(
            project(wire::EVENT_TYPE, payload, &other, record.mission_sequence),
            Err(MissionError::InvalidStoredState)
        );
        assert_eq!(
            project(
                wire::EVENT_TYPE,
                payload,
                &other,
                record.mission_sequence + 1
            ),
            Err(MissionError::InvalidStoredState)
        );
    }

    #[test]
    fn public_journal_keeps_unknown_outcome_unknown() {
        let scope = demo::Scope::default();
        let record = demo::MissionExecutionEvent {
            scope: Some(scope.clone()),
            mission_sequence: 23,
            operation: Some(demo::mission_execution_event::Operation::Verified(
                demo::SimulationExecutionVerified {
                    verification: Some(demo::VerificationResult {
                        execution_id: Uuid::now_v7().as_bytes().to_vec(),
                        verdict: demo::EffectVerdict::Unknown as i32,
                        ..Default::default()
                    }),
                    outcome: Some(engram_core::proto::ActionOutcome {
                        status: engram_core::proto::ActionOutcomeStatus::OutcomeUnknown as i32,
                        ..Default::default()
                    }),
                    stage_name: "pickup".into(),
                    ..Default::default()
                },
            )),
            ..Default::default()
        };
        let event = project(
            execution_wire::EVENT_TYPE,
            &record.encode_to_vec(),
            &scope,
            23,
        )
        .unwrap();
        assert_eq!(event.cursor, 23);
        assert!(event.summary.contains("UNKNOWN"));
        assert!(!event.summary.contains("VERIFIED"));
        assert!(event.summary.contains("pickup"));
    }
}
