//! One owned backend process: canonical provisioning, HTTP sessions and delivery.
#[path = "launch_generation.rs"]
mod generation;
#[path = "launch_observations.rs"]
mod observations;
#[path = "launch_recovery.rs"]
mod recovery;
use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine as _;
use engram_core::event::EventSchemaRegistration;
use engram_core::signature::KeyValidity;
use engram_hub::mission::{
    execution_schema_registrations, mission_schema_registration, AuthenticatedActor,
};
use tokio::sync::Mutex;
use tokio_postgres::{config::Host, NoTls};

use super::{
    demo, hex, invalid, json, BootstrapError, Deserialize, Digest, G1BootstrapCandidate,
    GatewayBinding, Message, PreparedRun, PrivateGateway, PrivateIdentity, Sha256, SigningKey,
    Uuid,
};
use crate::swarm::driver::{
    DriverReportSource, NativeMissionDriver, NativeOdometryCollector, OdometrySource,
};
use crate::swarm::gateway::NativeGatewayClockSource;
use crate::swarm::mission::{self, MissionApiConfig, MissionApiState, MissionSessionConfig};
use crate::swarm::{launch_viewer, PresentationConfig, PresentationPublisher};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuntimeInput {
    identity: PrivateIdentity,
    driver: PrivateGateway,
    operator: PrivateGateway,
    database_url: String,
    setup_url: String,
    candidate_sha256: String,
    approved_policy_sha256: Option<String>,
    supervisor_token: String,
    worker_tokens: Vec<String>,
    run_directory: PathBuf,
    presentation: Option<RuntimePresentation>,
    #[serde(default)]
    live: bool,
    restart: Option<generation::RuntimeRestart>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuntimePresentation {
    gateway: PrivateGateway,
    scene_root: PathBuf,
    ui_root: PathBuf,
    token: String,
}

async fn presentation_frame(
    prepared: &PreparedRun,
    candidate: &G1BootstrapCandidate,
    credentials: &PrivateGateway,
) -> Result<demo::GatewayPresentationFrame, BootstrapError> {
    let binding = prepared.binding(candidate)?;
    let (mut client, hello) =
        crate::swarm::gateway::GatewayClient::connect(&credentials.credentials())
            .await
            .map_err(|_| invalid("presentation authentication"))?;
    if client.boot_id() != binding.boot_id.as_bytes()
        || !hello.initialized
        || hello.configuration_sha256 != binding.configuration_sha256
    {
        return Err(invalid("presentation native binding"));
    }
    let reply = client
        .request(demo::gateway_frame::Payload::Presentation(
            demo::GatewayPresentation {},
        ))
        .await
        .map_err(|_| invalid("native presentation"))?;
    let status = reply.status.ok_or(invalid("presentation status"))?;
    let time = status.time.ok_or(invalid("presentation time"))?;
    let Some(demo::gateway_reply::Result::Presentation(frame)) = reply.result else {
        return Err(invalid("presentation frame"));
    };
    if status.configuration_sha256 != binding.configuration_sha256
        || time.run_id != binding.scope.run_id
        || time.epoch != 1
        || time.dt_numerator != 1
        || time.dt_denominator != 500
        || frame.time.as_ref() != Some(&time)
        || frame.scene_sha256 != prepared.native.scene_sha256
    {
        return Err(invalid("presentation snapshot binding"));
    }
    Ok(frame)
}

fn publish(
    publisher: &PresentationPublisher,
    prepared: &PreparedRun,
    frame: demo::GatewayPresentationFrame,
    presentation: engram_hub::mission::MissionPresentation,
    live: bool,
    active_calls: u32,
    configuration_sha256: [u8; 32],
) -> Result<(), BootstrapError> {
    let state = &presentation.state;
    let phase = presentation_phase(
        &state
            .tasks
            .values()
            .map(|task| task.status)
            .collect::<Vec<_>>(),
        !prepared.native.execution_profile_version.is_empty(),
    )?;
    let active = u32::try_from(active_robot_ids(prepared).len())
        .map_err(|_| invalid("active worker count"))?;
    let total = u32::try_from(prepared.native.robots.len()).map_err(|_| invalid("robot count"))?;
    let workers = presentation_workers(prepared, frame.workers, state)?;
    publisher
        .publish(demo::PresentationSnapshot {
            schema_version: "engram.swarm-demo/presentation.v1".into(),
            scope: Some(prepared.identity.scope()),
            time: frame.time,
            mode: if live {
                demo::RunMode::Live
            } else {
                demo::RunMode::Deterministic
            } as i32,
            scene_sha256: frame.scene_sha256,
            cursor: state.mission_sequence,
            simulated_body_count: u32::try_from(frame.bodies.len())
                .map_err(|_| invalid("body count"))?,
            bodies: frame.bodies,
            mission_phase: phase as i32,
            active_robot_count: active,
            parked_robot_count: total
                .checked_sub(active)
                .ok_or(invalid("active worker roster"))?,
            logical_agent_count: if live { active + 1 } else { 0 },
            active_model_calls: active_calls,
            source_kind: demo::SourceKind::Authored as i32,
            energy_multiplier: 1.0,
            wear_multiplier: 1.0,
            events: presentation.events,
            configuration_sha256: configuration_sha256.to_vec(),
            presentation_sequence: 0,
            workers,
        })
        .map_err(|_| invalid("presentation publish"))
}

fn active_robot_ids(prepared: &PreparedRun) -> BTreeSet<&[u8]> {
    prepared
        .native
        .skills
        .iter()
        .filter_map(|rule| rule.binding.as_ref())
        .flat_map(|binding| {
            std::iter::once(binding.robot_id.as_slice())
                .chain(
                    binding
                        .cooperative
                        .as_ref()
                        .map(|q| q.partner_robot_id.as_slice()),
                )
                .chain(
                    binding
                        .service
                        .as_ref()
                        .map(|q| q.recipient_robot_id.as_slice()),
                )
                .chain(
                    binding
                        .carrier
                        .as_ref()
                        .map(|q| q.carrier_robot_id.as_slice()),
                )
        })
        .collect()
}

fn presentation_workers(
    prepared: &PreparedRun,
    workers: Vec<demo::PresentationWorkerTelemetry>,
    state: &engram_hub::mission::MissionSnapshot,
) -> Result<Vec<demo::PresentationWorker>, BootstrapError> {
    if workers.is_empty() {
        return Ok(vec![]);
    }
    if workers.len() != prepared.native.robots.len() {
        return Err(invalid("presentation worker roster"));
    }
    let mut seen = BTreeSet::new();
    workers.into_iter().map(|telemetry| {
        let id = Uuid::from_slice(&telemetry.robot_id)
            .map_err(|_| invalid("presentation worker identity"))?;
        let binding = prepared.identity.robots.iter()
            .find(|robot| robot.robot_id == id && robot.name == telemetry.robot_name)
            .ok_or(invalid("presentation worker binding"))?;
        if !seen.insert(id) || !state.robots.contains_key(&id) {
            return Err(invalid("presentation canonical robot"));
        }
        let mut worker = demo::PresentationWorker {
            telemetry: Some(telemetry),
            worker_actor_id: binding.worker_actor_id.as_bytes().to_vec(),
            ..Default::default()
        };
        if let Some(task_name) = state.resources.get(&format!("robot.{id}"))
            .and_then(|resource| resource.owner.as_ref()) {
            let task = state.tasks.get(task_name).ok_or(invalid("presentation task"))?;
            worker.task_name.clone_from(task_name);
            worker.task_status = task.status.as_str().into();
            worker.task_owner_robot_id = task.robot_id.ok_or(invalid("presentation task owner"))?
                .as_bytes().to_vec();
            worker.assignment_fence = task.assignment_fence;
        }
        Ok(worker)
    }).collect()
}

fn database_config(url: &str) -> Result<tokio_postgres::Config, BootstrapError> {
    let config: tokio_postgres::Config =
        url.parse().map_err(|_| invalid("database configuration"))?;
    if config.get_hosts().len() != 1
        || !config.get_hostaddrs().is_empty()
        || config.get_options().is_some()
        || config.get_dbname().is_none()
        || !matches!(&config.get_hosts()[0], Host::Tcp(host) if host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()))
    {
        return Err(invalid("literal loopback database required"));
    }
    Ok(config)
}

fn registry() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRY: OnceLock<Vec<EventSchemaRegistration<'static>>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registrations = vec![
            mission_schema_registration(),
            engram_core::event::action_outcome_schema_registration(),
        ];
        registrations.extend(execution_schema_registrations());
        registrations.extend(engram_hub::mission::lift_execution_schema_registrations());
        registrations.extend(engram_hub::mission::manipulation_execution_schema_registrations());
        registrations.extend(engram_hub::mission::mixed_execution_schema_registrations());
        registrations.extend(engram_hub::mission::construction_execution_schema_registrations());
        registrations.extend(engram_hub::mission::service_execution_schema_registrations());
        registrations.extend(engram_hub::mission::carrier_execution_schema_registrations());
        registrations.extend(engram_hub::mission::inspection_execution_schema_registrations());
        registrations.push(engram_hub::mission::plan_schema_registration());
        registrations.push(engram_hub::mission::ancillary_plan_schema_registration());
        registrations
    })
}

impl PreparedRun {
    fn binding(&self, candidate: &G1BootstrapCandidate) -> Result<GatewayBinding, BootstrapError> {
        Ok(GatewayBinding {
            boot_id: Uuid::from_slice(&candidate.execution_profile().gateway_boot_id)
                .map_err(|_| invalid("native boot"))?,
            scope: self.identity.scope(),
            run_epoch: 1,
            configuration_sha256: Sha256::digest(self.native.encode_to_vec()).into(),
            dt_numerator: 1,
            dt_denominator: 500,
        })
    }

    fn actor(
        &self,
        id: Uuid,
        role: demo::ProcessRole,
    ) -> Result<AuthenticatedActor, BootstrapError> {
        self.actor_at(id, role, self.runtime_generation)
    }

    fn actor_at(
        &self,
        id: Uuid,
        role: demo::ProcessRole,
        generation: u64,
    ) -> Result<AuthenticatedActor, BootstrapError> {
        Ok(AuthenticatedActor::from_authenticated_session(
            self.identity.tenant_id,
            self.identity.site_id,
            self.identity.purpose.clone(),
            id,
            role,
            generation,
        )?)
    }
}

/// Serve one retained candidate on a newly bound numeric-loopback listener.
/// Private credentials arrive only on stdin. The optional exact policy hash
/// represents an external human approval; this function never creates approval.
/// The caller must retain that approval before supplying it here.
///
/// # Errors
/// Refuses changed identity, unapproved policy hashes, nonlocal databases,
/// unavailable native/owner state or failed delivery. No fabricated completion.
#[allow(
    clippy::too_many_lines,
    reason = "one owned process composes existing owners without another runtime framework"
)]
pub async fn serve_json(
    bytes: &[u8],
    ready: impl FnOnce(&[u8]) -> std::io::Result<()>,
) -> Result<(), BootstrapError> {
    if bytes.is_empty() || bytes.len() > 2_097_152 {
        return Err(invalid("private runtime input size"));
    }
    let input: RuntimeInput =
        serde_json::from_slice(bytes).map_err(|_| invalid("private runtime input"))?;
    if input.identity.installed_material.is_none() && bytes.len() > 65_536 {
        return Err(invalid("legacy private runtime input size"));
    }
    let setup_config = database_config(&input.setup_url)?;
    database_config(&input.database_url)?;
    let mut prepared = PreparedRun::prepare(input.identity)?;
    if input.worker_tokens.len() != prepared.identity.robots.len() {
        return Err(invalid("worker sessions"));
    }
    let candidate = prepared.bind(&input.driver.credentials()).await?;
    if input.candidate_sha256 != hex(&candidate.candidate_sha256()) {
        return Err(invalid("retained candidate mismatch"));
    }
    let policy_digest = hex(&Sha256::digest(
        candidate.policy_candidate().encode_to_vec(),
    ));
    if input
        .approved_policy_sha256
        .as_ref()
        .is_some_and(|hash| hash != &policy_digest)
    {
        return Err(invalid("approved policy mismatch"));
    }
    let lifetime = prepared.identity.not_after - chrono::Utc::now().timestamp();
    if lifetime <= 0 {
        return Err(invalid("expired runtime identity"));
    }
    let expires = Instant::now()
        + Duration::from_secs(
            u64::try_from(lifetime.min(1800)).map_err(|_| invalid("runtime lifetime"))?,
        );
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .map_err(|_| invalid("runtime listener"))?;
    let origin = format!(
        "http://{}",
        listener
            .local_addr()
            .map_err(|_| invalid("runtime listener"))?
    );
    let (mut setup, connection) = setup_config.connect(NoTls).await?;
    // JoinSet aborts the owned connection on every return path.
    let mut connections = tokio::task::JoinSet::new();
    connections.spawn(connection);
    let (mut store, previous_generation) = if let Some(restart) = &input.restart {
        prepared.runtime_generation = restart.next_generation()?;
        restart
            .open(
                &candidate,
                &input.database_url,
                registry(),
                input.approved_policy_sha256.is_some(),
            )
            .await?
    } else {
        (
            candidate
                .provision(&mut setup, &input.database_url, registry())
                .await?
                .store,
            1,
        )
    };
    if input.approved_policy_sha256.is_some() && input.restart.is_none() {
        store
            .configure_execution_policy(
                &prepared.actor(
                    prepared.identity.operator_actor_id,
                    demo::ProcessRole::Operator,
                )?,
                prepared.identity.mission_id,
                candidate.policy_candidate(),
                0,
                &format!("g1-policy.{policy_digest}"),
            )
            .await?;
    }
    let source = DriverReportSource {
        actor_id: prepared.identity.driver.actor_id,
        signing_key: SigningKey::from_bytes(&prepared.identity.driver.seed),
        key_validity: KeyValidity::new(
            prepared.identity.not_before,
            0,
            prepared.identity.not_after,
            0,
        )
        .map_err(|_| invalid("driver validity"))?,
    };
    let mut driver = NativeMissionDriver::open(
        prepared.binding(&candidate)?,
        input.operator.credentials(),
        input.driver.credentials(),
        prepared.actor(prepared.identity.driver.actor_id, demo::ProcessRole::Driver)?,
        source,
        &input.run_directory.join("reports"),
    )?;
    if let Some(restart) = &input.restart {
        restart
            .apply(
                &prepared,
                &candidate,
                &mut driver,
                &mut store,
                previous_generation,
            )
            .await?;
    }
    let sources = prepared
        .identity
        .robots
        .iter()
        .map(|robot| {
            Ok(OdometrySource {
                robot_id: robot.robot_id,
                sensor_name: format!("{}.odometry", robot.name),
                actor: prepared.actor(robot.sensor.actor_id, demo::ProcessRole::Driver)?,
                source: DriverReportSource {
                    actor_id: robot.sensor.actor_id,
                    signing_key: SigningKey::from_bytes(&robot.sensor.seed),
                    key_validity: KeyValidity::new(
                        prepared.identity.not_before,
                        0,
                        prepared.identity.not_after,
                        0,
                    )
                    .map_err(|_| invalid("sensor validity"))?,
                },
            })
        })
        .collect::<Result<Vec<_>, BootstrapError>>()?;
    let construction = matches!(
        prepared.native.execution_profile_version.as_str(),
        "engram.swarm-demo/execution-profile.v5"
            | "engram.swarm-demo/execution-profile.v6"
            | "engram.swarm-demo/execution-profile.v7"
    );
    let mut collectors = if construction {
        Some(observations::Collectors::open(
            &prepared,
            &candidate,
            &input.driver,
            &input.run_directory,
        )?)
    } else {
        None
    };
    let mut collector = if construction {
        None
    } else {
        Some(NativeOdometryCollector::open(
            prepared.binding(&candidate)?,
            input.driver.credentials(),
            sources,
            &input.run_directory.join("observations"),
        )?)
    };
    let supervisor = prepared.actor(
        prepared.identity.supervisor_actor_id,
        demo::ProcessRole::Supervisor,
    )?;
    let verifier = prepared.actor(
        prepared.identity.verifier.actor_id,
        demo::ProcessRole::Verifier,
    )?;
    let driver_actor =
        prepared.actor(prepared.identity.driver.actor_id, demo::ProcessRole::Driver)?;
    let owner = Arc::new(Mutex::new(store));
    let mut sessions = vec![MissionSessionConfig {
        actor_id: prepared.identity.supervisor_actor_id,
        role: demo::ProcessRole::Supervisor,
        generation: prepared.runtime_generation,
        bearer_token: input.supervisor_token,
        expires_at: expires,
    }];
    sessions.extend(
        prepared
            .identity
            .robots
            .iter()
            .zip(input.worker_tokens)
            .map(|(robot, token)| MissionSessionConfig {
                actor_id: robot.worker_actor_id,
                role: demo::ProcessRole::Worker,
                generation: prepared.runtime_generation,
                bearer_token: token,
                expires_at: expires,
            }),
    );
    let api_config = MissionApiConfig {
        origin: origin.clone(),
        scope: prepared.identity.scope(),
        sessions,
    };
    let clock = Arc::new(NativeGatewayClockSource::new(
        input.driver.credentials(),
        prepared.binding(&candidate)?,
        prepared.identity.robots[0].robot_id,
    ));
    let (api, revokers) = if let Some((_, nominal)) = &prepared.planning {
        MissionApiState::open_with_planning(api_config, owner.clone(), clock, nominal.clone())
    } else {
        MissionApiState::open(api_config, owner.clone(), clock)
    }
    .map_err(|_| invalid("runtime API"))?;
    let mut router = mission::router(api);
    let mut runtime_preimage = None;
    let presentation = if let Some(config) = &input.presentation {
        let frame = presentation_frame(&prepared, &candidate, &config.gateway).await?;
        let body_names = frame
            .bodies
            .iter()
            .map(|body| body.body_name.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let active_ids = active_robot_ids(&prepared);
        let (active, parked): (Vec<_>, Vec<_>) = prepared
            .identity
            .robots
            .iter()
            .partition(|robot| active_ids.contains(robot.robot_id.as_bytes().as_slice()));
        let active = active
            .iter()
            .map(|robot| robot.name.as_str())
            .collect::<Vec<_>>();
        let parked = parked
            .iter()
            .map(|robot| robot.name.as_str())
            .collect::<Vec<_>>();
        let roles = if input.live {
            std::iter::once("supervisor".to_owned())
                .chain(active.iter().map(|name| format!("{name}-worker")))
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let complete = serde_json::to_vec(&json!({
            "schema_version":"engram.swarm-demo/runtime-configuration.v1",
            "native_configuration_sha256":hex(&Sha256::digest(prepared.native.encode_to_vec())),
            "candidate_sha256":hex(&candidate.candidate_sha256()),
            "mode":if input.live {"LIVE"}else{"DETERMINISTIC"},
            "configured_model":if input.live {Some("gpt-6-astra")}else{None},
            "logical_roles":roles,
            "body_names":body_names,
            "active_robots":active, "parked_robots":parked,
            "source_kind":"AUTHORED", "energy_multiplier":1.0, "wear_multiplier":1.0,
            "energy_model":if matches!(prepared.native.execution_profile_version.as_str(), "engram.swarm-demo/execution-profile.v6" | "engram.swarm-demo/execution-profile.v7") {"construction-service-energy-v1"}else{"NOT_IMPLEMENTED"},
            "wear_model":"NOT_IMPLEMENTED"
        }))
        .map_err(|_| invalid("runtime configuration"))?;
        let configuration_sha256: [u8; 32] = Sha256::digest(&complete).into();
        runtime_preimage = Some(complete);
        let (viewer, publisher, revoker) = launch_viewer::open(
            PresentationConfig {
                origin: origin.clone(),
                scope: prepared.identity.scope(),
                scene_sha256: prepared
                    .native
                    .scene_sha256
                    .as_slice()
                    .try_into()
                    .map_err(|_| invalid("scene hash"))?,
                configuration_sha256,
                body_names: frame
                    .bodies
                    .iter()
                    .map(|body| body.body_name.clone())
                    .collect(),
                robots: prepared.native.robots.iter()
                    .map(|robot| (robot.robot_id.clone(), robot.robot_name.clone())).collect(),
                session_token: config.token.clone(),
                session_expires_at: expires,
            },
            &config.scene_root,
            &config.ui_root,
        )
        .map_err(|_| invalid("viewer startup"))?;
        router = router.reset_fallback().merge(viewer);
        let presentation_state = owner
            .lock()
            .await
            .read_presentation(&supervisor, prepared.identity.mission_id)
            .await?;
        publish(
            &publisher,
            &prepared,
            frame,
            presentation_state,
            input.live,
            0,
            configuration_sha256,
        )?;
        Some((publisher, revoker, configuration_sha256))
    } else {
        None
    };
    let public = serde_json::to_vec(&json!({
        "schema_version":"engram.swarm-demo/backend-ready.v1",
        "origin":origin, "mission_id":prepared.identity.mission_id,
        "run_id":prepared.identity.run_id, "candidate_sha256":input.candidate_sha256,
        "coordinator_generation":prepared.runtime_generation,
        "policy_activated":input.approved_policy_sha256.is_some(),
        "runtime_configuration":runtime_preimage.as_ref().map(|bytes|super::STANDARD.encode(bytes)),
        "viewer_url":input.presentation.as_ref().map(|_|format!("{origin}/?mission={}", prepared.identity.mission_id)),
    }))
    .map_err(|_| invalid("runtime readiness"))?;
    ready(&public).map_err(|_| invalid("runtime readiness pipe"))?;
    let delivery = async {
        let mut interval = tokio::time::interval(Duration::from_millis(20));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut dwell_started = std::collections::BTreeMap::new();
        loop {
            interval.tick().await;
            // Each complete owner operation rechecks its own canonical authority.
            // Release the shared store between operations so authenticated HTTP
            // requests do not wait behind the entire growing delivery sweep.
            let mut after = 0;
            let mut first_refusal = None;
            loop {
                let page = {
                    let mut store = owner.lock().await;
                    driver.poll_page(&mut store, after).await?
                };
                if first_refusal.is_none() {
                    first_refusal = page.progress.dispatch_refusals.into_iter().next();
                }
                let Some(next) = page.next_after_request_sequence else {
                    break;
                };
                after = next;
            }
            if let Some((_, refusal)) = first_refusal {
                return Err(BootstrapError::Mission(refusal));
            }
            let mut after = 0;
            loop {
                let work = owner
                    .lock()
                    .await
                    .read_driver_work(&driver_actor, prepared.identity.mission_id, after, 16)
                    .await?;
                for execution in work.items {
                    // Historical verified stages need no new effect evidence.
                    // The driver still reconciles every row above, including
                    // its retained native cut and any subsequent UNKNOWN report.
                    if execution.stage_verified || execution.last_report_cursor == 0 {
                        continue;
                    }
                    let result = owner
                        .lock()
                        .await
                        .read_result(
                            &supervisor,
                            &demo::MissionResultRequest {
                                mission_id: prepared.identity.mission_id.as_bytes().to_vec(),
                                selector: Some(
                                    demo::mission_result_request::Selector::ExecutionId(
                                        execution.execution_id.as_bytes().to_vec(),
                                    ),
                                ),
                                after_mission_sequence: 0,
                                max_items: 1,
                                max_response_bytes: 65536,
                            },
                        )
                        .await?;
                    let summary = result.summary.ok_or(invalid("execution summary"))?;
                    if !recovery::needs_evidence(&summary) {
                        continue;
                    }
                    let binding = prepared
                        .native
                        .skills
                        .iter()
                        .filter_map(|r| r.binding.as_ref())
                        .find(|b| b.binding_sha256.as_slice() == execution.binding_sha256)
                        .ok_or(invalid("retained execution binding"))?;
                    let terminal = summary.latest_report.as_ref().filter(|r| {
                        matches!(
                            demo::AdapterPhase::try_from(r.phase),
                            Ok(demo::AdapterPhase::Completed
                                | demo::AdapterPhase::Stopped
                                | demo::AdapterPhase::Failed
                                | demo::AdapterPhase::Unknown)
                        )
                    });
                    let dwell = binding
                        .manipulation
                        .as_ref()
                        .map(|q| q.stable_duration_ticks)
                        .or_else(|| {
                            binding
                                .cooperative
                                .as_ref()
                                .and_then(|q| q.primary.as_ref())
                                .map(|q| q.stable_duration_ticks)
                        })
                        .or_else(|| binding.service.as_ref().map(|q| q.stable_duration_ticks))
                        .or_else(|| binding.inspection.as_ref().map(|q| q.stable_duration_ticks))
                        .unwrap_or(prepared.verification.stopped_duration_ticks);
                    let dwell = binding
                        .carrier
                        .as_ref()
                        .map_or(dwell, |q| dwell.max(q.stable_duration_ticks));
                    let captured_terminal = (matches!(
                        prepared.native.execution_profile_version.as_str(),
                        "engram.swarm-demo/execution-profile.v6"
                            | "engram.swarm-demo/execution-profile.v7"
                    ) || collector.is_some())
                        && terminal
                            .is_some_and(|r| r.phase == demo::AdapterPhase::Completed as i32);
                    let root = input.run_directory.join("native");
                    let window = if captured_terminal {
                        if let Some(legacy) = collector.as_mut() {
                            let started = *dwell_started
                                .entry(execution.execution_id)
                                .or_insert_with(Instant::now);
                            observations::capture_legacy(
                                legacy,
                                &owner,
                                &execution,
                                dwell,
                                &root,
                                started + Duration::from_mins(1),
                            )
                            .await?
                        } else {
                            let capture =
                                collectors.as_mut().ok_or(invalid("terminal collectors"))?;
                            let session = capture.capture_terminal(&execution, dwell).await?;
                            capture
                                .admit_terminal(&owner, &execution, binding, session, &root)
                                .await?
                        }
                    } else {
                        let mut store = owner.lock().await;
                        observations::poll(
                            &mut collectors,
                            &mut collector,
                            &mut store,
                            &execution,
                            binding,
                            &root,
                        )
                        .await?
                    };
                    if let Some(report) = terminal {
                        let target = report
                            .sample_time
                            .as_ref()
                            .ok_or(invalid("terminal observation time"))?
                            .tick
                            .checked_add(dwell)
                            .ok_or(invalid("terminal observation bound"))?;
                        if report.phase == demo::AdapterPhase::Completed as i32 {
                            let start = dwell_started
                                .entry(execution.execution_id)
                                .or_insert_with(Instant::now);
                            if (!captured_terminal || collector.is_some())
                                && start.elapsed() >= Duration::from_mins(1)
                            {
                                return Err(invalid("terminal evidence timeout"));
                            }
                        }
                        if report.phase == demo::AdapterPhase::Completed as i32
                            && !captured_terminal
                            && window.session.observed_tick() < target
                        {
                            // A later normal poll retains the next original sample.
                            // Do not hold the owner mutex while native time advances.
                            continue;
                        }
                        // An earlier UNKNOWN consumes one bounded attempt. Do
                        // not spend another merely because wall time passed:
                        // legacy live samples must first cover an actual
                        // gap-free dwell. The Hub alone evaluates their effect.
                        if report.phase == demo::AdapterPhase::Completed as i32
                            && summary.latest_outcome.is_some()
                            && collector.as_ref().is_some_and(|capture| {
                                capture.continuous_ticks_after(
                                    execution.robot_id,
                                    execution.execution_id,
                                    report
                                        .sample_time
                                        .as_ref()
                                        .map_or(u64::MAX, |time| time.tick),
                                ) < dwell
                            })
                        {
                            continue;
                        }
                        let prior = recovery::attempts(
                            &mut *owner.lock().await,
                            &supervisor,
                            prepared.identity.mission_id,
                            execution.execution_id,
                        )
                        .await?;
                        let Some(key) = recovery::next_key(
                            &summary,
                            &prior,
                            execution.execution_id,
                            &window.observation_ids,
                            window.session.observed_tick(),
                            dwell,
                        ) else {
                            continue;
                        };
                        // Scheduling only: the canonical verifier judges actual
                        // ticks, pose, stopped interval and original evidence.
                        owner
                            .lock()
                            .await
                            .verify_execution(
                                &verifier,
                                prepared.identity.mission_id,
                                execution.execution_id,
                                &window.observation_ids,
                                &window.session,
                                &input.run_directory.join("native"),
                                &key,
                            )
                            .await?;
                    }
                }
                if !work.has_more {
                    break;
                }
                if work.next_after_request_sequence <= after {
                    return Err(invalid("verification work cursor"));
                }
                after = work.next_after_request_sequence;
            }
            if let (Some(config), Some((publisher, _, configuration_sha256))) =
                (&input.presentation, &presentation)
            {
                let frame = presentation_frame(&prepared, &candidate, &config.gateway).await?;
                let presentation_state = owner
                    .lock()
                    .await
                    .read_presentation(&supervisor, prepared.identity.mission_id)
                    .await?;
                let active_calls = if input.live {
                    let root = crate::swarm::assets::root_directory(&input.run_directory)
                        .map_err(|_| invalid("activity directory"))?;
                    let bytes = crate::swarm::assets::read_file(&root, "model-activity.json", 1024)
                        .map_err(|_| invalid("model activity"))?;
                    let active: u32 =
                        serde_json::from_slice(&bytes).map_err(|_| invalid("model activity"))?;
                    if active > 4 {
                        return Err(invalid("model activity count"));
                    }
                    active
                } else {
                    0
                };
                publish(
                    publisher,
                    &prepared,
                    frame,
                    presentation_state,
                    input.live,
                    active_calls,
                    *configuration_sha256,
                )?;
            }
        }
        #[allow(unreachable_code)]
        Ok::<(), BootstrapError>(())
    };
    let result = tokio::select! {
        result = axum::serve(listener, router) => result.map_err(|_| invalid("runtime HTTP server")),
        result = delivery => result,
        () = tokio::time::sleep_until(expires.into()) => Ok(()),
    };
    for revoker in revokers {
        revoker.revoke();
    }
    result
}

fn presentation_phase(
    statuses: &[engram_mission::TaskStatus],
    installed: bool,
) -> Result<demo::MissionPhase, BootstrapError> {
    use engram_mission::TaskStatus;
    if statuses.is_empty() {
        return Err(invalid("missing authored task"));
    }
    Ok(if statuses.contains(&TaskStatus::OutcomeUnknown) {
        demo::MissionPhase::Blocked
    } else if statuses
        .iter()
        .all(|status| *status == TaskStatus::Verified)
    {
        if installed {
            demo::MissionPhase::Verifying
        } else {
            demo::MissionPhase::Complete
        }
    } else if statuses.contains(&TaskStatus::Running) {
        demo::MissionPhase::Running
    } else if statuses.contains(&TaskStatus::Reserved) {
        demo::MissionPhase::Planning
    } else {
        demo::MissionPhase::Ready
    })
}

#[cfg(test)]
mod tests {
    use super::{demo, presentation_phase};
    use engram_mission::TaskStatus;

    #[test]
    fn fleet_presentation_never_completes_from_first_task_or_operational_progress_alone() {
        assert_eq!(
            presentation_phase(&[TaskStatus::Verified, TaskStatus::Running], true).unwrap(),
            demo::MissionPhase::Running
        );
        assert_eq!(
            presentation_phase(&[TaskStatus::Verified, TaskStatus::OutcomeUnknown], true).unwrap(),
            demo::MissionPhase::Blocked
        );
        assert_eq!(
            presentation_phase(&[TaskStatus::Verified; 6], true).unwrap(),
            demo::MissionPhase::Verifying
        );
        assert_eq!(
            presentation_phase(&[TaskStatus::Verified], false).unwrap(),
            demo::MissionPhase::Complete
        );
        assert!(presentation_phase(&[], true).is_err());
    }
}
