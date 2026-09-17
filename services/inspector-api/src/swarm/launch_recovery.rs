//! Bounded scheduling from canonical verification history; never effect authority.
use engram_core::{demo, proto};
use engram_hub::mission::{AuthenticatedActor, MissionStore};
use engram_mission::MissionError;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const MAX_ATTEMPTS: usize = 8;
const MAX_HISTORY_PAGES: usize = 16;
const MAX_EVIDENCE_TICKS: u64 = 30_000;

pub(super) fn needs_evidence(summary: &demo::MissionExecutionSummary) -> bool {
    summary.latest_outcome.as_ref().is_none_or(|outcome| {
        outcome.status == proto::ActionOutcomeStatus::OutcomeUnknown as i32
            && outcome.verdict == demo::EffectVerdict::Unknown as i32
            && summary
                .latest_report
                .as_ref()
                .is_some_and(|report| report.phase == demo::AdapterPhase::Completed as i32)
    })
}

#[derive(Default)]
pub(super) struct Attempts {
    keys: Vec<String>,
    first_terminal_tick: Option<u64>,
    unsuccessful_terminal: bool,
}

/// Reconstruct the finite retry count from admitted original-execution Outcomes.
/// A bounded incomplete scan refuses; process restart cannot reset the allowance.
pub(super) async fn attempts(
    store: &mut MissionStore<'_>,
    actor: &AuthenticatedActor,
    mission: Uuid,
    execution: Uuid,
) -> Result<Attempts, MissionError> {
    let mut result = Attempts::default();
    let mut after = 0;
    let mut sequence = None;
    for _ in 0..MAX_HISTORY_PAGES {
        let page = store
            .read_result(
                actor,
                &demo::MissionResultRequest {
                    mission_id: mission.as_bytes().to_vec(),
                    selector: Some(demo::mission_result_request::Selector::ExecutionId(
                        execution.as_bytes().to_vec(),
                    )),
                    after_mission_sequence: after,
                    max_items: 64,
                    max_response_bytes: 65_536,
                },
            )
            .await?;
        if sequence.is_some_and(|expected| expected != page.mission_sequence) {
            return Err(MissionError::StaleRevision);
        }
        sequence = Some(page.mission_sequence);
        for entry in page.history {
            if let Some(demo::mission_execution_entry::Operation::Report(report)) = &entry.operation
            {
                if matches!(
                    demo::AdapterPhase::try_from(report.phase),
                    Ok(demo::AdapterPhase::Completed
                        | demo::AdapterPhase::Stopped
                        | demo::AdapterPhase::Failed
                        | demo::AdapterPhase::Unknown)
                ) {
                    result.first_terminal_tick.get_or_insert(
                        report
                            .sample_time
                            .as_ref()
                            .ok_or(MissionError::InvalidStoredState)?
                            .tick,
                    );
                    result.unsuccessful_terminal |=
                        report.phase != demo::AdapterPhase::Completed as i32;
                }
            }
            if let Some(demo::mission_execution_entry::Operation::Outcome(outcome)) =
                entry.operation
            {
                let ids = outcome
                    .observation_ids
                    .iter()
                    .map(|id| Uuid::from_slice(id).map_err(|_| MissionError::InvalidStoredState))
                    .collect::<Result<Vec<_>, _>>()?;
                result.keys.push(evidence_key(execution, &ids));
                if result.keys.len() >= MAX_ATTEMPTS {
                    return Ok(result);
                }
            }
        }
        if !page.has_more {
            return Ok(result);
        }
        if page.next_after_mission_sequence <= after {
            return Err(MissionError::InvalidStoredState);
        }
        after = page.next_after_mission_sequence;
    }
    Err(MissionError::ResponseBudgetExceeded)
}

pub(super) fn evidence_key(execution: Uuid, observations: &[Uuid]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"engram.swarm-demo/verification-window.v1\0");
    digest.update(execution.as_bytes());
    for id in observations {
        digest.update(id.as_bytes());
    }
    format!("verify-window.{:x}", digest.finalize())
}

pub(super) fn next_key(
    summary: &demo::MissionExecutionSummary,
    attempts: &Attempts,
    execution: Uuid,
    observations: &[Uuid],
    tick: u64,
    dwell: u64,
) -> Option<String> {
    if !needs_evidence(summary) || attempts.keys.len() >= MAX_ATTEMPTS {
        return None;
    }
    let report = summary.latest_report.as_ref()?;
    if !matches!(
        demo::AdapterPhase::try_from(report.phase),
        Ok(demo::AdapterPhase::Completed
            | demo::AdapterPhase::Failed
            | demo::AdapterPhase::Stopped
            | demo::AdapterPhase::Unknown)
    ) {
        return None;
    }
    let original_tick = attempts
        .first_terminal_tick
        .or_else(|| report.sample_time.as_ref().map(|s| s.tick))?;
    if attempts.unsuccessful_terminal
        && (summary.latest_outcome.is_some()
            || report.phase == demo::AdapterPhase::Completed as i32)
    {
        return None;
    }
    if tick < original_tick
        || (report.phase == demo::AdapterPhase::Completed as i32
            && tick > original_tick.checked_add(MAX_EVIDENCE_TICKS)?)
    {
        return None;
    }
    // A retry waits another complete observed dwell from the original terminal cut.
    // This is scheduling only; the owner still checks every actual sample/gap.
    if report.phase == demo::AdapterPhase::Completed as i32
        && tick < original_tick.checked_add(dwell.checked_mul(attempts.keys.len() as u64 + 1)?)?
    {
        return None;
    }
    let key = evidence_key(execution, observations);
    (!attempts.keys.contains(&key)).then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn summary(phase: demo::AdapterPhase, unknown: bool) -> demo::MissionExecutionSummary {
        demo::MissionExecutionSummary {
            latest_report: Some(demo::MissionReportContext {
                phase: phase as i32,
                sample_time: Some(demo::SimulationTime {
                    tick: 100,
                    ..Default::default()
                }),
                ..Default::default()
            }),
            latest_outcome: unknown.then_some(demo::MissionOutcomeContext {
                status: proto::ActionOutcomeStatus::OutcomeUnknown as i32,
                verdict: demo::EffectVerdict::Unknown as i32,
                ..Default::default()
            }),
            ..Default::default()
        }
    }
    #[test]
    fn completed_unknown_can_collect_fresh_evidence_for_original_execution() {
        assert!(needs_evidence(&summary(
            demo::AdapterPhase::Completed,
            true
        )));
    }
    #[test]
    fn terminal_failure_gets_one_unknown_attempt_but_cannot_retry_to_success() {
        for phase in [
            demo::AdapterPhase::Failed,
            demo::AdapterPhase::Stopped,
            demo::AdapterPhase::Unknown,
        ] {
            assert!(next_key(
                &summary(phase, false),
                &Attempts::default(),
                Uuid::now_v7(),
                &[],
                100,
                1000
            )
            .is_some());
            assert!(!needs_evidence(&summary(phase, true)));
        }
        let mut verified = summary(demo::AdapterPhase::Completed, true);
        verified.latest_outcome.as_mut().unwrap().verdict = demo::EffectVerdict::Verified as i32;
        assert!(!needs_evidence(&verified));
    }
    #[test]
    fn retry_identity_order_dwell_horizon_and_durable_count_are_bounded() {
        let execution = Uuid::now_v7();
        let ids = [Uuid::now_v7(), Uuid::now_v7()];
        let original = evidence_key(execution, &ids);
        assert_eq!(original, evidence_key(execution, &ids));
        assert_ne!(original, evidence_key(execution, &[ids[1], ids[0]]));
        let s = summary(demo::AdapterPhase::Completed, true);
        let prior = Attempts {
            keys: vec![original],
            ..Default::default()
        };
        assert!(next_key(&s, &prior, execution, &ids, 2100, 1000).is_none());
        let fresh = [Uuid::now_v7()];
        let old_cut = Attempts {
            first_terminal_tick: Some(1),
            ..Default::default()
        };
        let mut later = s.clone();
        later
            .latest_report
            .as_mut()
            .unwrap()
            .sample_time
            .as_mut()
            .unwrap()
            .tick = 30000;
        assert!(next_key(&later, &old_cut, execution, &fresh, 30002, 1000).is_none());
        let failed = Attempts {
            unsuccessful_terminal: true,
            ..Default::default()
        };
        assert!(next_key(&s, &failed, execution, &fresh, 2100, 1000).is_none());
        assert!(next_key(
            &summary(demo::AdapterPhase::Completed, false),
            &failed,
            execution,
            &fresh,
            2100,
            1000
        )
        .is_none());
        assert!(next_key(&s, &prior, execution, &fresh, 2099, 1000).is_none());
        assert!(next_key(&s, &prior, execution, &fresh, 2100, 1000).is_some());
        assert!(next_key(&s, &prior, execution, &fresh, 30101, 1000).is_none());
        assert!(next_key(
            &s,
            &Attempts {
                keys: vec![String::new(); MAX_ATTEMPTS],
                ..Default::default()
            },
            execution,
            &fresh,
            8100,
            1000
        )
        .is_none());
    }
}
