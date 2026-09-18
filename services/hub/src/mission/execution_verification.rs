//! Public-sensor effect verification. Native checkpoints remain opaque.
use super::{
    append, database,
    execution::{self, GatewaySession},
    execution_artifacts, execution_postgres, execution_reports, execution_wire, postgres, wire,
    AuthenticatedActor, EventPayload, MissionStore,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_core::{
    demo::{self, mission_execution_event::Operation, ProcessRole},
    proto,
};
use engram_mission::{MissionError, MissionSnapshot, TaskConclusion};
use prost::Message;
use serde_json::json;
use std::{collections::BTreeSet, path::Path};
use tokio_postgres::Transaction;
use uuid::Uuid;

struct AdmittedObservation {
    sample: demo::RobotObservation,
    event_id: Uuid,
    evidence_id: Uuid,
    segment_id: Uuid,
}

impl MissionStore<'_> {
    /// Evaluate admitted public odometry against the frozen target and stopped
    /// interval. A terminal original command and an authenticated, available
    /// native cut are also necessary; local controller completion is insufficient.
    /// UNKNOWN retains every reservation. No hidden native state is inspected.
    ///
    /// # Errors
    /// Wrong current verifier authority, unavailable STARTED lineage, changed
    /// request bytes, source/scope mismatch or tampered public evidence refuse
    /// the transaction. Exact retries retain the first result.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "trusted authority, public evidence and opaque artifact context stay explicit at this atomic owner seam"
    )]
    pub async fn verify_execution(
        &mut self,
        actor: &AuthenticatedActor,
        mission: Uuid,
        execution_id: Uuid,
        observation_ids: &[Uuid],
        gateway: &GatewaySession,
        artifact_root: &Path,
        key: &str,
    ) -> Result<demo::VerificationResult, MissionError> {
        self.scope(actor)?;
        if actor.role != ProcessRole::Verifier {
            return Err(MissionError::ScopeDenied);
        }
        if !engram_mission::valid_name(key)
            || !engram_mission::valid_id(execution_id)
            || observation_ids.len() > 512
            || observation_ids
                .iter()
                .any(|id| !engram_mission::valid_id(*id))
            || observation_ids.iter().collect::<BTreeSet<_>>().len() != observation_ids.len()
        {
            return Err(MissionError::InvalidArgument);
        }
        let request_bytes = observation_ids
            .iter()
            .flat_map(|id| id.as_bytes().iter().copied())
            .collect::<Vec<_>>();
        let hash = wire::request_hash(
            "verify-execution",
            &[execution_id.as_bytes(), &request_bytes],
        );
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| MissionError::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, &self.candidate)
            .await
            .map_err(|_| MissionError::AdmissionDenied)?;
        let mut state = postgres::load(&tx, &self.configuration, mission, true)
            .await?
            .ok_or(MissionError::ScopeDenied)?;
        if actor.generation != state.coordinator_generation {
            return Err(MissionError::StaleGeneration);
        }
        let (_, _, executions) = postgres::history_with_execution(
            &tx,
            &state,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let profile = executions
            .profile
            .as_ref()
            .ok_or(MissionError::ScopeDenied)?;
        if observation_ids.len()
            > super::execution_wire::verification_observation_limit(&profile.schema_version)
        {
            return Err(MissionError::InvalidArgument);
        }
        execution::check_sources(&self.candidate, &self.configuration, profile)?;
        if profile.verifier_actor_id != actor.actor_id.as_bytes()
            || executions.restore.boot(profile) != gateway.boot_id.as_bytes()
            || profile.run_epoch != gateway.run_epoch
        {
            return Err(MissionError::ScopeDenied);
        }
        let (request, _) = execution_postgres::execution_request(
            &tx,
            &state,
            execution_id,
            &self.ledger.schema_admission,
            &self.candidate,
            self.configuration.source_actor_id,
        )
        .await?;
        let command = request
            .command
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let input = request
            .input
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        if command
            .lease
            .as_ref()
            .is_none_or(|lease| lease.gateway_boot_id != gateway.boot_id.as_bytes())
            || gateway.tick < input.run_tick
            || gateway.monotonic_ns < input.gateway_monotonic_ns
        {
            return Err(MissionError::ScopeDenied);
        }
        let binding = super::execution_construction::command_binding(profile, command)?;
        let active = execution::check_manifest(&tx, &self.configuration, binding).await?;
        let partner_manifest = if super::execution_cooperative::partner(binding)?.is_some() {
            Some(
                execution::check_manifest(
                    &tx,
                    &self.configuration,
                    &super::execution_cooperative::partner_binding(binding)?,
                )
                .await?,
            )
        } else {
            None
        };
        let observations = load_observations(
            &tx,
            &state,
            profile,
            &request,
            observation_ids,
            &self.ledger.schema_admission,
            &self.candidate,
            artifact_root,
        )
        .await?;
        for entry in &observations {
            let manifest = if entry.sample.robot_id == binding.robot_id {
                &active
            } else {
                partner_manifest.as_ref().ok_or(MissionError::ScopeDenied)?
            };
            super::execution_observations::check_sensor(
                manifest.manifest.as_proto(),
                &entry.sample,
            )?;
        }
        let reports = execution_postgres::reports(
            &tx,
            &state,
            execution_id,
            &request,
            profile,
            &self.ledger.schema_admission,
            &self.candidate,
        )
        .await?;
        let started = reports
            .iter()
            .find(|entry| entry.report.phase == demo::AdapterPhase::Started as i32)
            .ok_or(MissionError::AdmissionDenied)?;
        let latest = reports.last().ok_or(MissionError::AdmissionDenied)?;
        for entry in &reports {
            execution_reports::check_lineage(&entry.report, &request, profile)?;
        }
        if execution_wire::production_time(&latest.report)?
            < execution_wire::production_time(&started.report)?
            || latest.report.produced_monotonic_ns > gateway.monotonic_ns
        {
            return Err(MissionError::AdmissionDenied);
        }
        let checkpoint =
            execution_artifacts::checkpoint(artifact_root, &latest.report.effect_checkpoint_sha256)
                .ok();
        if let Some(retained) =
            postgres::retained(&tx, &self.configuration, actor, mission, key, &hash).await?
        {
            let result = retained_verification(
                &tx,
                &state,
                retained.event_cursor,
                &self.ledger.schema_admission,
                &self.candidate,
                self.configuration.source_actor_id,
                actor,
                key,
                hash,
            )
            .await?;
            if result.observation_ids.len() > 255 {
                execution_artifacts::verify_index(artifact_root, &result)?;
            }
            if result.verdict == demo::EffectVerdict::Verified as i32 && checkpoint.is_none() {
                return Err(MissionError::AdmissionDenied);
            }
            return Ok(result);
        }
        let rule = profile
            .verification
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let public_pass = effect_interval(
            &observations,
            binding,
            rule,
            gateway.tick,
            started
                .report
                .time
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?
                .tick,
            latest
                .report
                .time
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?
                .tick,
        );
        let verified = public_pass
            && !gateway.safety_fault
            && latest.report.phase == demo::AdapterPhase::Completed as i32
            && checkpoint.is_some();
        let task = state
            .tasks
            .get(&input.task_name)
            .ok_or(MissionError::InvalidStoredState)?;
        let robot = wire::id(&command.robot_id)?;
        let resources = state.assignment_resources(&engram_mission::AssignmentRequest {
            task_name: input.task_name.clone(),
            robot_id: robot,
            expected_task_revision: task.revision,
            expected_robot_revision: state.robots[&robot],
        })?;
        postgres::lock_resources(&tx, &state, &resources).await?;
        if let Some(stage) = &binding.stage {
            let (_, _, mut history) = postgres::history_with_execution(
                &tx,
                &state,
                &self.ledger.schema_admission,
                &self.candidate,
                self.configuration.source_actor_id,
            )
            .await?;
            let complete = history
                .stages
                .as_mut()
                .ok_or(MissionError::InvalidStoredState)?
                .conclude(
                    &input.task_name,
                    &stage.stage_name,
                    execution_id,
                    verified,
                    &stage.expected_predicate,
                )?;
            state.conclude_stage_execution(
                &input.task_name,
                robot,
                task.revision,
                verified,
                complete,
            )?;
        } else {
            state.conclude_execution(
                &input.task_name,
                robot,
                task.revision,
                if verified {
                    TaskConclusion::VerifiedStopped
                } else {
                    TaskConclusion::Unknown
                },
            )?;
        }
        let mut hashes = observations
            .iter()
            .map(|entry| entry.sample.evidence_sha256.clone())
            .collect::<Vec<_>>();
        if verified {
            hashes.push(latest.report.effect_checkpoint_sha256.clone());
        }
        let effect = super::execution_lift::effect(
            command
                .request
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?,
        );
        let result = demo::VerificationResult {
            verification_id: Uuid::now_v7().as_bytes().to_vec(),
            execution_id: execution_id.as_bytes().to_vec(),
            verdict: if verified {
                demo::EffectVerdict::Verified
            } else {
                demo::EffectVerdict::Unknown
            } as i32,
            predicate: if verified {
                effect
            } else {
                "simulation.effect-evidence-incomplete"
            }
            .into(),
            verifier_profile_sha256: rule.verifier_profile_sha256.clone(),
            observation_ids: observation_ids
                .iter()
                .map(|id| id.as_bytes().to_vec())
                .collect(),
            evidence_sha256: hashes,
            task_revision: state.tasks[&input.task_name].revision,
        };
        let (_, zone) = execution_wire::skill(
            command
                .request
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?,
        )?;
        let mut references = observations.iter().map(reference).collect::<Vec<_>>();
        let mut segments = observations
            .iter()
            .map(|entry| entry.segment_id)
            .collect::<Vec<_>>();
        if observations.len() > 255 {
            let (index, segment) =
                insert_verification_index(&tx, &state, profile, &result, latest, artifact_root)
                    .await?;
            references = vec![index];
            segments.push(segment);
        }
        if verified {
            let (reference, segment) = insert_checkpoint_evidence(
                &tx,
                &state,
                profile,
                latest,
                checkpoint.ok_or(MissionError::InvalidStoredState)?,
            )
            .await?;
            references.push(reference);
            segments.push(segment);
        }
        let outcome = proto::ActionOutcome {
            action_outcome_id: Uuid::now_v7().as_bytes().to_vec(),
            action_proposal_id: request
                .proposal
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?
                .action_proposal_id
                .clone(),
            authorization_decision_id: command.decision_id.clone(),
            // Audit observations made once by the native producer. They do not
            // map simulation ticks to UTC or claim calibrated actuation times.
            started_at: started.report.produced_at,
            ended_at: latest.report.produced_at,
            status: if verified {
                proto::ActionOutcomeStatus::Succeeded
            } else {
                proto::ActionOutcomeStatus::OutcomeUnknown
            } as i32,
            observed_effects: if verified {
                vec![proto::ObservedPhysicalEffect {
                    effect_type: effect.into(),
                    resource_id: command.robot_id.clone(),
                    observed_value: Some(proto::ScalarValue {
                        value: Some(proto::scalar_value::Value::StringValue(zone.into())),
                    }),
                    risk_group: proto::RiskGroup::Low as i32,
                    context: None,
                }]
            } else {
                vec![]
            },
            postcondition_evidence: references.clone(),
            failure_codes: if verified {
                vec![]
            } else {
                vec!["SIMULATED_EFFECT_EVIDENCE_INCOMPLETE".into()]
            },
            robot_telemetry_ref: observations.first().map(reference),
            ..Default::default()
        };
        let previous = postgres::last_event(&tx, &state).await?;
        let payload = EventPayload {
            event_type: engram_core::event::ACTION_OUTCOME_EVENT_TYPE,
            type_url: engram_core::event::ACTION_OUTCOME_TYPE_URL,
            schema_version: engram_core::event::ACTION_OUTCOME_SCHEMA_VERSION,
            bytes: outcome.encode_to_vec(),
        };
        let outcome_event = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            payload,
            Some(previous),
        )
        .await?;
        insert_outcome(&tx, &state, &outcome, &segments, outcome_event, zone, robot).await?;
        let change = execution::history(
            &state,
            actor,
            key,
            hash,
            Operation::Verified(demo::SimulationExecutionVerified {
                execution_profile_version: if super::execution_carrier::full_profile(
                    &profile.schema_version,
                ) {
                    profile.schema_version.clone()
                } else {
                    String::new()
                },
                stage_name: command.stage_name.clone(),
                verification: Some(result.clone()),
                outcome: Some(outcome.clone()),
                outcome_event_id: outcome_event.as_bytes().to_vec(),
                observation_event_ids: observations
                    .iter()
                    .map(|entry| entry.event_id.as_bytes().to_vec())
                    .collect(),
            }),
        );
        let event = append(
            &tx,
            &self.ledger.schema_admission,
            &self.candidate,
            &self.ledger.context,
            &self.configuration,
            &self.signing_key,
            self.key_validity,
            execution_wire::payload(&change),
            Some(outcome_event),
        )
        .await?;
        let s = &state.definition.scope;
        tx.execute("INSERT INTO engram.swarm_execution_verifications(tenant_id,site_id,purpose,purpose_scope,mission_id,execution_id,verification_id,outcome_id,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5,$6,$7,$8)",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&execution_id,&wire::id(&result.verification_id)?,&wire::id(&outcome.action_outcome_id)?,&event]).await.map_err(database)?;
        postgres::replace_projections(&tx, &state, event).await?;
        postgres::update_head(&tx, &state, event).await?;
        postgres::record(
            &tx,
            &state,
            actor,
            &super::receipt(&state, key, hash, vec![]),
            event,
        )
        .await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "reopening evidence explicitly binds scope, immutable request, current source policy and private root"
)]
async fn load_observations(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    request: &demo::SimulationExecutionRequested,
    ids: &[Uuid],
    admission: &engram_core::event::SchemaAdmission<'_>,
    candidate: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
    root: &Path,
) -> Result<Vec<AdmittedObservation>, MissionError> {
    let s = &state.definition.scope;
    let command = request
        .command
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let input = request
        .input
        .as_ref()
        .ok_or(MissionError::InvalidStoredState)?;
    let mut result = Vec::with_capacity(ids.len());
    for id in ids {
        let row=tx.query_opt("SELECT o.event_id,o.evidence_segment_id,e.evidence_id,a.protobuf,o.tick::text FROM engram.swarm_observations o JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) JOIN engram.evidence_segments e USING(tenant_id,site_id,evidence_segment_id) WHERE o.tenant_id=$1 AND o.site_id=$2 AND o.purpose=$3 AND o.mission_id=$4 AND o.observation_id=$5",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,id]).await.map_err(database)?.ok_or(MissionError::AdmissionDenied)?;
        let bytes: Vec<u8> = row.get(3);
        let validated = admission
            .decode(&bytes)
            .map_err(|_| MissionError::InvalidStoredState)?;
        let event = validated.event();
        let sensor = profile
            .workers
            .iter()
            .find(|worker| worker.robot_id == event.robot_id)
            .ok_or(MissionError::ScopeDenied)?;
        let participant = event.robot_id == command.robot_id
            || command
                .participants
                .iter()
                .any(|p| p.robot_id == event.robot_id);
        if event.tenant_id != s.tenant_id.as_bytes()
            || event.site_id != s.site_id.as_bytes()
            || event.source_actor_id != sensor.sensor_actor_id
            || !participant
            || event.robot_boot_id
                != command
                    .lease
                    .as_ref()
                    .ok_or(MissionError::InvalidStoredState)?
                    .gateway_boot_id
            || event.event_type != execution_wire::OBSERVATION_EVENT_TYPE
            || event.event_id != row.get::<_, Uuid>(0).as_bytes()
        {
            return Err(MissionError::ScopeDenied);
        }
        let sample = demo::RobotObservation::decode(
            event
                .payload
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?
                .value
                .as_slice(),
        )
        .map_err(|_| MissionError::InvalidStoredState)?;
        let time = sample
            .sample_time
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        if sample.scope != command.scope
            || sample.observation_id != id.as_bytes()
            || sample.execution_id != command.execution_id
            || sample.robot_id != event.robot_id
            || !super::execution_lift::source_matches(profile, &sample)
            || time.run_id != s.run_id.as_bytes()
            || time.epoch != profile.run_epoch
            || time.tick < input.run_tick
            || time.tick.to_string() != row.get::<_, String>(4)
        {
            return Err(MissionError::ScopeDenied);
        }
        candidate
            .evaluate(validated)
            .map_err(|_| MissionError::AdmissionDenied)?;
        execution_artifacts::observation(root, &sample)?;
        result.push(AdmittedObservation {
            sample,
            event_id: row.get(0),
            segment_id: row.get(1),
            evidence_id: row.get(2),
        });
    }
    Ok(result)
}
fn reference(entry: &AdmittedObservation) -> proto::EvidenceReference {
    let tick = entry
        .sample
        .sample_time
        .as_ref()
        .expect("admitted observation time")
        .tick;
    proto::EvidenceReference {
        evidence_id: entry.evidence_id.as_bytes().to_vec(),
        frame_start: Some(tick),
        frame_end: Some(tick),
        coordinate_frame: "world".into(),
        channel_or_topic: entry.sample.sensor_name.clone(),
        ..Default::default()
    }
}
fn effect_interval(
    observations: &[AdmittedObservation],
    binding: &demo::SimulationSkillBinding,
    rule: &demo::SimulationVerificationProfile,
    now: u64,
    started: u64,
    terminal: u64,
) -> bool {
    let Some(request) = &binding.request else {
        return false;
    };
    if binding.carrier.is_some() {
        return super::execution_carrier::interval(
            &observations.iter().map(|o| &o.sample).collect::<Vec<_>>(),
            binding,
            rule,
            now,
            started,
            terminal,
        );
    }
    if binding.cooperative.is_none() && !super::execution_manipulation::is_transport(request) {
        return stopped_interval(observations, binding, rule, now, started, terminal);
    }
    construction_interval(observations, binding, rule, now, started, terminal)
}

#[allow(
    clippy::too_many_lines,
    reason = "correlated arm and odometry streams share one bounded physical interval"
)]
fn construction_interval(
    observations: &[AdmittedObservation],
    binding: &demo::SimulationSkillBinding,
    rule: &demo::SimulationVerificationProfile,
    now: u64,
    started: u64,
    terminal: u64,
) -> bool {
    let Some(request) = &binding.request else {
        return false;
    };
    let mut roles = Vec::new();
    if let Some(pair) = &binding.cooperative {
        let (Some(primary), Some(peer)) = (&pair.primary, &pair.partner) else {
            return false;
        };
        roles.push((binding.robot_id.as_slice(), primary));
        roles.push((pair.partner_robot_id.as_slice(), peer));
    } else {
        let Some(q) = &binding.manipulation else {
            return false;
        };
        roles.push((binding.robot_id.as_slice(), q));
    }
    let carrying = super::execution_manipulation::is_transport(request);
    let streams = roles
        .iter()
        .flat_map(|(robot, q)| {
            let mut values = vec![(robot.to_vec(), q.sensor_name.clone())];
            if carrying {
                values.push((robot.to_vec(), format!("{}.odometry", q.robot_name)));
            }
            values
        })
        .collect::<Vec<_>>();
    let mut timeline = std::collections::BTreeMap::<u64, Vec<&demo::RobotObservation>>::new();
    let mut latest = std::collections::BTreeMap::new();
    for entry in observations {
        let sample = &entry.sample;
        let key = (sample.robot_id.clone(), sample.sensor_name.clone());
        let Some(time) = &sample.sample_time else {
            return false;
        };
        if !streams.contains(&key) || time.tick > now {
            return false;
        }
        latest
            .entry(key)
            .and_modify(|tick: &mut u64| *tick = (*tick).max(time.tick))
            .or_insert(time.tick);
        timeline.entry(time.tick).or_default().push(sample);
    }
    if latest.len() != streams.len() {
        return false;
    }
    let Some(end) = latest.values().min().copied() else {
        return false;
    };
    if now - end > rule.max_observation_age_ticks || end < terminal {
        return false;
    }
    let mut current =
        std::collections::BTreeMap::<(Vec<u8>, String), &demo::RobotObservation>::new();
    let mut beginning = None;
    for (tick, batch) in timeline.range(..=end) {
        if current.values().any(|sample| {
            sample
                .sample_time
                .as_ref()
                .and_then(|time| time.tick.checked_add(sample.valid_for_ticks))
                .is_none_or(|until| until < *tick)
        }) {
            beginning = None;
        }
        let mut changed = BTreeSet::new();
        for sample in batch {
            let key = (sample.robot_id.clone(), sample.sensor_name.clone());
            if !changed.insert(key.clone()) {
                return false;
            }
            current.insert(key, sample);
        }
        let fresh = current.len() == streams.len()
            && current.values().all(|sample| {
                sample.available
                    && sample
                        .sample_time
                        .as_ref()
                        .and_then(|time| time.tick.checked_add(sample.valid_for_ticks))
                        .is_some_and(|until| until >= *tick)
            });
        let arms_pass = roles.iter().all(|(robot, q)| {
            current
                .get(&(robot.to_vec(), q.sensor_name.clone()))
                .is_some_and(|sample| super::execution_manipulation::passes(binding, sample))
        });
        let mut forces = 0.0;
        let mut part_poses = Vec::new();
        for (robot, q) in &roles {
            if let Some(sample) = current.get(&(robot.to_vec(), q.sensor_name.clone())) {
                if let Some(demo::robot_observation::Reading::Manipulation(m)) = &sample.reading {
                    forces += m.grasp_connector_force_n;
                    if let Some(pose) = &m.part_pose {
                        part_poses.push(pose);
                    }
                }
            }
        }
        let same_part = part_poses.len() == roles.len()
            && part_poses.windows(2).all(|p| {
                (p[0].x_m - p[1].x_m)
                    .hypot(p[0].y_m - p[1].y_m)
                    .hypot(p[0].z_m - p[1].z_m)
                    <= roles[0].1.position_tolerance_m
                    && 2.0
                        * (p[0].qx * p[1].qx
                            + p[0].qy * p[1].qy
                            + p[0].qz * p[1].qz
                            + p[0].qw * p[1].qw)
                            .abs()
                            .clamp(0.0, 1.0)
                            .acos()
                        <= roles[0].1.orientation_tolerance_rad
            });
        let load = !roles[0].1.destination_name.is_empty()
            || forces >= roles[0].1.part_mass_kg * 9.81 * 0.5;
        let arrived = !carrying || formation_at_target(&roles, &current, binding, rule);
        if !fresh || !arms_pass || !same_part || !load || !arrived || *tick < started {
            beginning = None;
        } else if beginning.is_none() {
            beginning = Some(*tick);
        }
    }
    let required = roles
        .iter()
        .map(|(_, q)| q.stable_duration_ticks)
        .max()
        .unwrap_or(0)
        .max(rule.stopped_duration_ticks);
    beginning.is_some_and(|start| end - start >= required)
}

fn formation_at_target(
    roles: &[(&[u8], &demo::SimulationManipulationQualification)],
    current: &std::collections::BTreeMap<(Vec<u8>, String), &demo::RobotObservation>,
    binding: &demo::SimulationSkillBinding,
    rule: &demo::SimulationVerificationProfile,
) -> bool {
    let Some(target) = &binding.target_pose else {
        return false;
    };
    let mut x = 0.0;
    let mut y = 0.0;
    let mut uncertainty: f64 = 0.0;
    for (robot, q) in roles {
        let Some(sample) = current.get(&(robot.to_vec(), format!("{}.odometry", q.robot_name)))
        else {
            return false;
        };
        let Some(demo::robot_observation::Reading::Odometry(odometry)) = &sample.reading else {
            return false;
        };
        let Some(pose) = &odometry.pose else {
            return false;
        };
        if odometry.speed_m_s > rule.stopped_speed_m_s
            || odometry.yaw_rate_rad_s.abs() > rule.stopped_yaw_rate_rad_s
            || odometry.position_uncertainty_m > rule.max_position_uncertainty_m
            || angular_distance(pose, target) > rule.heading_tolerance_rad
        {
            return false;
        }
        x += pose.x_m;
        y += pose.y_m;
        uncertainty = uncertainty.max(odometry.position_uncertainty_m);
    }
    let count = if roles.len() == 2 { 2.0 } else { 1.0 };
    (x / count - target.x_m).hypot(y / count - target.y_m) + uncertainty
        <= rule.position_tolerance_m
}

fn stopped_interval(
    observations: &[AdmittedObservation],
    binding: &demo::SimulationSkillBinding,
    rule: &demo::SimulationVerificationProfile,
    now: u64,
    started: u64,
    terminal: u64,
) -> bool {
    let target = binding.target_pose.as_ref();
    let mut samples = observations
        .iter()
        .map(|entry| &entry.sample)
        .collect::<Vec<_>>();
    samples.sort_by_key(|sample| sample.sample_time.as_ref().map(|time| time.tick));
    let Some(last) = samples.last().copied() else {
        return false;
    };
    let Some(last_time) = &last.sample_time else {
        return false;
    };
    if last_time.tick > now
        || now - last_time.tick > rule.max_observation_age_ticks
        || terminal > last_time.tick
    {
        return false;
    }
    let mut beginning = None;
    let mut previous: Option<&demo::RobotObservation> = None;
    for sample in samples {
        let Some(time) = &sample.sample_time else {
            return false;
        };
        if previous.is_some_and(|before| {
            before
                .sample_time
                .as_ref()
                .is_none_or(|before_time| before_time.tick == time.tick)
        }) {
            return false;
        }
        let gap = previous.is_some_and(|before| {
            before.sensor_name != sample.sensor_name
                || before
                    .sample_time
                    .as_ref()
                    .and_then(|time| time.tick.checked_add(before.valid_for_ticks))
                    .is_none_or(|end| time.tick > end)
        });
        let passes = match sample.reading.as_ref() {
            Some(demo::robot_observation::Reading::Odometry(odometry)) => {
                target.is_some_and(|target| {
                    odometry.pose.as_ref().is_some_and(|pose| {
                        sample.available
                            && (pose.x_m - target.x_m).hypot(pose.y_m - target.y_m)
                                + odometry.position_uncertainty_m
                                <= rule.position_tolerance_m
                            && angular_distance(pose, target) <= rule.heading_tolerance_rad
                            && odometry.speed_m_s <= rule.stopped_speed_m_s
                            && odometry.yaw_rate_rad_s.abs() <= rule.stopped_yaw_rate_rad_s
                            && odometry.position_uncertainty_m <= rule.max_position_uncertainty_m
                    })
                })
            }
            Some(demo::robot_observation::Reading::Manipulation(_)) => {
                super::execution_manipulation::passes(binding, sample)
            }
            Some(demo::robot_observation::Reading::BatteryService(service)) => {
                service.postcheck_start_tick >= started
                    && super::execution_service::passes(binding, sample)
            }
            Some(demo::robot_observation::Reading::ConstructionInspection(_)) => {
                super::execution_inspection::passes(binding, sample)
            }
            Some(demo::robot_observation::Reading::Joints(_)) => {
                super::execution_lift::passes(binding, sample)
            }
            _ => false,
        };
        if !passes || time.tick < started {
            beginning = None;
        } else if gap || beginning.is_none() {
            beginning = Some(time.tick);
        }
        previous = Some(sample);
    }
    beginning.is_some_and(|start| last_time.tick - start >= required_stopped_ticks(binding, rule))
}
fn required_stopped_ticks(
    binding: &demo::SimulationSkillBinding,
    rule: &demo::SimulationVerificationProfile,
) -> u64 {
    rule.stopped_duration_ticks
        .max(
            binding
                .service
                .as_ref()
                .map_or(0, |q| q.stable_duration_ticks),
        )
        .max(
            binding
                .inspection
                .as_ref()
                .map_or(0, |q| q.stable_duration_ticks),
        )
        .max(
            binding
                .manipulation
                .as_ref()
                .or_else(|| {
                    binding
                        .cooperative
                        .as_ref()
                        .and_then(|p| p.primary.as_ref())
                })
                .map_or(0, |q| q.stable_duration_ticks),
        )
}

fn angular_distance(actual: &demo::Pose, target: &demo::Pose) -> f64 {
    let yaw = |pose: &demo::Pose| {
        (2.0 * (pose.qw * pose.qz + pose.qx * pose.qy))
            .atan2(1.0 - 2.0 * (pose.qy * pose.qy + pose.qz * pose.qz))
    };
    let delta = yaw(actual) - yaw(target);
    delta.sin().atan2(delta.cos()).abs()
}

#[allow(
    clippy::too_many_arguments,
    reason = "a retained result must match authenticated requester and exact request lineage"
)]
async fn retained_verification(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    cursor: u64,
    admission: &engram_core::event::SchemaAdmission<'_>,
    candidate: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
    source: Uuid,
    actor: &AuthenticatedActor,
    key: &str,
    hash: [u8; 32],
) -> Result<demo::VerificationResult, MissionError> {
    let s = &state.definition.scope;
    let row=tx.query_one("SELECT a.protobuf FROM engram.swarm_mission_history h JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE h.tenant_id=$1 AND h.site_id=$2 AND h.purpose=$3 AND h.mission_id=$4 AND h.mission_sequence=$5::text::numeric",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&cursor.to_string()]).await.map_err(database)?;
    let bytes: Vec<u8> = row.get(0);
    let validated = admission
        .decode(&bytes)
        .map_err(|_| MissionError::InvalidStoredState)?;
    let event = validated.event();
    if event.source_actor_id != source.as_bytes()
        || event.event_type != execution_wire::EVENT_TYPE
        || event.tenant_id != s.tenant_id.as_bytes()
        || event.site_id != s.site_id.as_bytes()
    {
        return Err(MissionError::InvalidStoredState);
    }
    let history = demo::MissionExecutionEvent::decode(
        event
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .value
            .as_slice(),
    )
    .map_err(|_| MissionError::InvalidStoredState)?;
    if history.scope.as_ref() != Some(&wire::scope_proto(s))
        || history.actor_id != actor.actor_id.as_bytes()
        || history.idempotency_key != key
        || history.request_sha256 != hash
        || history.mission_sequence != cursor
    {
        return Err(MissionError::InvalidStoredState);
    }
    candidate
        .evaluate(validated)
        .map_err(|_| MissionError::AdmissionDenied)?;
    let Some(Operation::Verified(verified)) = history.operation else {
        return Err(MissionError::InvalidStoredState);
    };
    verified
        .verification
        .ok_or(MissionError::InvalidStoredState)
}

async fn insert_verification_index(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    result: &demo::VerificationResult,
    report: &execution_postgres::AdmittedReport,
    root: &Path,
) -> Result<(proto::EvidenceReference, Uuid), MissionError> {
    if !super::execution_carrier::full_profile(&profile.schema_version) {
        return Err(MissionError::InvalidStoredState);
    }
    let (digest, size) = execution_artifacts::verification_index(root, result)?;
    let s = &state.definition.scope;
    let evidence = Uuid::now_v7();
    let segment = Uuid::now_v7();
    tx.execute("INSERT INTO engram.evidence_objects(evidence_id,tenant_id,site_id,kind,uri,mime_type,byte_size,sha256,created_at,encrypted,retention_class,privacy_class,source_actor_id,purpose_scope) VALUES($1,$2,$3,'TELEMETRY',$4,'application/vnd.engram.swarm-verification+protobuf',$5::text::numeric,$6,$7,false,'AUDIT_REQUIRED','SITE_INTERNAL',$8,ARRAY[$9])",&[&evidence,&s.tenant_id,&s.site_id,&format!("engram-cas:sha256:{}",execution_wire::hex(&digest)),&size.to_string(),&&digest[..],&execution_postgres::utc(Some(&report.observed_at))?,&wire::id(&profile.verifier_actor_id)?,&s.purpose]).await.map_err(database)?;
    let metadata = json!({"evidence_class":"SIMULATED","index_type":"type.googleapis.com/engram.demo.v1.VerificationResult","execution_id":wire::id(&result.execution_id)?.to_string(),"verification_id":wire::id(&result.verification_id)?.to_string(),"observation_count":result.observation_ids.len(),"individual_segments_retained":true});
    tx.execute("INSERT INTO engram.evidence_segments(evidence_segment_id,tenant_id,site_id,evidence_id,channel_or_topic,purpose_scope,metadata) VALUES($1,$2,$3,$4,'public-verification-index',ARRAY[$5],$6)",&[&segment,&s.tenant_id,&s.site_id,&evidence,&s.purpose,&metadata]).await.map_err(database)?;
    Ok((
        proto::EvidenceReference {
            evidence_id: evidence.as_bytes().to_vec(),
            channel_or_topic: "public-verification-index".into(),
            ..Default::default()
        },
        segment,
    ))
}

async fn insert_checkpoint_evidence(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    profile: &demo::SimulationExecutionProfile,
    report: &execution_postgres::AdmittedReport,
    size: usize,
) -> Result<(proto::EvidenceReference, Uuid), MissionError> {
    let s = &state.definition.scope;
    let evidence = Uuid::now_v7();
    let segment = Uuid::now_v7();
    let hash = &report.report.effect_checkpoint_sha256;
    tx.execute("INSERT INTO engram.evidence_objects(evidence_id,tenant_id,site_id,kind,uri,mime_type,byte_size,sha256,created_at,encrypted,retention_class,privacy_class,source_actor_id,purpose_scope) VALUES($1,$2,$3,'TELEMETRY',$4,'application/vnd.engram.swarm-private-native-checkpoint',$5::text::numeric,$6,$7,false,'AUDIT_REQUIRED','SITE_INTERNAL',$8,ARRAY[$9])",&[&evidence,&s.tenant_id,&s.site_id,&format!("engram-private-cas:sha256:{}",execution_wire::hex(hash)),&size.to_string(),hash,&execution_postgres::utc(Some(&report.observed_at))?,&wire::id(&profile.driver_actor_id)?,&s.purpose]).await.map_err(database)?;
    let metadata = json!({"evidence_class":"SIMULATED","opaque_native_cut":true,"execution_id":wire::id(&report.report.execution_id)?.to_string(),"report_event_id":report.event_id.to_string()});
    tx.execute("INSERT INTO engram.evidence_segments(evidence_segment_id,tenant_id,site_id,evidence_id,channel_or_topic,purpose_scope,metadata) VALUES($1,$2,$3,$4,'private-native-effect-cut',ARRAY[$5],$6)",&[&segment,&s.tenant_id,&s.site_id,&evidence,&s.purpose,&metadata]).await.map_err(database)?;
    Ok((
        proto::EvidenceReference {
            evidence_id: evidence.as_bytes().to_vec(),
            channel_or_topic: "private-native-effect-cut".into(),
            ..Default::default()
        },
        segment,
    ))
}
async fn insert_outcome(
    tx: &Transaction<'_>,
    state: &MissionSnapshot,
    outcome: &proto::ActionOutcome,
    segments: &[Uuid],
    event: Uuid,
    zone: &str,
    robot: Uuid,
) -> Result<(), MissionError> {
    let s = &state.definition.scope;
    let id = wire::id(&outcome.action_outcome_id)?;
    let success = outcome.status == proto::ActionOutcomeStatus::Succeeded as i32;
    let effects = if success {
        json!([{"effect_type":outcome.observed_effects.first().ok_or(MissionError::InvalidStoredState)?.effect_type,"resource_id":robot.to_string(),"observed_value":{"string_value":zone},"risk_group":"LOW"}])
    } else {
        json!([])
    };
    tx.execute("INSERT INTO engram.action_outcomes(action_outcome_id,tenant_id,site_id,action_proposal_id,decision_id,started_at,ended_at,status,observed_effects,failure_codes,robot_telemetry_evidence_segment_id,purpose_scope) VALUES($1,$2,$3,$4,$5,$6,$7,$8::text::engram.action_outcome_status,$9,$10,$11,ARRAY[$12])",&[&id,&s.tenant_id,&s.site_id,&wire::id(&outcome.action_proposal_id)?,&wire::id(&outcome.authorization_decision_id)?,&execution_postgres::utc(outcome.started_at.as_ref())?,&execution_postgres::utc(outcome.ended_at.as_ref())?,&if success {"SUCCEEDED"}else{"OUTCOME_UNKNOWN"},&effects,&outcome.failure_codes,&segments.first().copied(),&s.purpose]).await.map_err(database)?;
    for segment in segments {
        tx.execute("INSERT INTO engram.action_outcome_evidence(tenant_id,site_id,action_outcome_id,evidence_segment_id,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5])",&[&s.tenant_id,&s.site_id,&id,segment,&s.purpose]).await.map_err(database)?;
        tx.execute("INSERT INTO engram.event_evidence_segments(tenant_id,site_id,event_id,evidence_segment_id,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5])",&[&s.tenant_id,&s.site_id,&event,segment,&s.purpose]).await.map_err(database)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "execution_verification_tests.rs"]
mod tests;
