//! All provisioned sensor modalities share each authenticated robot observation cut.
#[path = "launch_capture.rs"]
mod capture;
use super::{
    demo, invalid, BootstrapError, DriverReportSource, G1BootstrapCandidate, GatewayBinding,
    KeyValidity, NativeOdometryCollector, OdometrySource, PreparedRun, PrivateGateway, SigningKey,
    Uuid,
};
use crate::swarm::driver::{ObservationModality, OdometryWindow};
pub(super) use capture::capture_legacy;
use engram_hub::mission::{DriverWork, MissionStore};
use engram_mission::MissionError;
use std::collections::BTreeMap;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Odometry,
    Joints,
    Manipulation,
    Service,
    Inspection,
    Carrier,
}

impl Mode {
    fn source(self, construction: bool) -> (&'static str, Open) {
        match self {
            Mode::Odometry if !construction => ("odometry", NativeOdometryCollector::open as Open),
            Mode::Odometry => (
                "odometry",
                NativeOdometryCollector::open_construction_odometry as Open,
            ),
            Mode::Joints => (
                "lift.joints",
                NativeOdometryCollector::open_construction_joints as Open,
            ),
            Mode::Manipulation => (
                "arm.manipulation",
                NativeOdometryCollector::open_construction_manipulation as Open,
            ),
            Mode::Service => (
                "battery-service",
                NativeOdometryCollector::open_service as Open,
            ),
            Mode::Carrier => ("carrier", NativeOdometryCollector::open as Open),
            Mode::Inspection => (
                "construction.inspection",
                NativeOdometryCollector::open_inspection as Open,
            ),
        }
    }
    const fn observation_modality(self) -> ObservationModality {
        match self {
            Self::Odometry => ObservationModality::Odometry,
            Self::Joints => ObservationModality::Joints,
            Self::Manipulation => ObservationModality::Manipulation,
            Self::Service => ObservationModality::Service,
            Self::Inspection => ObservationModality::Inspection,
            Self::Carrier => ObservationModality::Carrier,
        }
    }
}

pub(super) struct Collectors {
    robots: BTreeMap<Uuid, Vec<(Mode, NativeOdometryCollector)>>,
    construction: bool,
    evidence_limit: usize,
}

impl Collectors {
    pub(super) fn open(
        prepared: &PreparedRun,
        candidate: &G1BootstrapCandidate,
        driver: &PrivateGateway,
        directory: &Path,
    ) -> Result<Self, BootstrapError> {
        let construction = matches!(
            prepared.native.execution_profile_version.as_str(),
            "engram.swarm-demo/execution-profile.v5"
                | "engram.swarm-demo/execution-profile.v6"
                | "engram.swarm-demo/execution-profile.v7"
        );
        let mut robots = BTreeMap::new();
        for robot in &prepared.identity.robots {
            let modes = modes(prepared, &robot.name, construction);
            let root = directory.join("observations").join(&robot.name);
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&root)
                .map_err(|_| invalid("observation directory"))?;
            let mut collectors = Vec::new();
            for mode in modes {
                let (suffix, open) = mode.source(construction);
                let source = OdometrySource {
                    robot_id: robot.robot_id,
                    sensor_name: format!("{}.{suffix}", robot.name),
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
                };
                let journal = root.join(suffix);
                match std::fs::DirBuilder::new().mode(0o700).create(&journal) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(_) => return Err(invalid("observation stream directory")),
                }
                let collector = if prepared.native.execution_profile_version
                    == "engram.swarm-demo/execution-profile.v7"
                {
                    NativeOdometryCollector::open_full_v7(
                        prepared.binding(candidate)?,
                        driver.credentials(),
                        vec![source],
                        &journal,
                        mode.observation_modality(),
                    )?
                } else if prepared.native.execution_profile_version
                    == "engram.swarm-demo/execution-profile.v6"
                {
                    NativeOdometryCollector::open_full_v6(
                        prepared.binding(candidate)?,
                        driver.credentials(),
                        vec![source],
                        &journal,
                        mode.observation_modality(),
                    )?
                } else {
                    open(
                        prepared.binding(candidate)?,
                        driver.credentials(),
                        vec![source],
                        &journal,
                    )?
                };
                collectors.push((mode, collector));
            }
            robots.insert(robot.robot_id, collectors);
        }
        let evidence_limit = if matches!(
            prepared.native.execution_profile_version.as_str(),
            "engram.swarm-demo/execution-profile.v6" | "engram.swarm-demo/execution-profile.v7"
        ) {
            512
        } else {
            128
        };
        Ok(Self {
            robots,
            construction,
            evidence_limit,
        })
    }

    pub(super) async fn poll(
        &mut self,
        store: &mut MissionStore<'_>,
        work: &DriverWork,
        binding: &demo::SimulationSkillBinding,
        root: &Path,
    ) -> Result<OdometryWindow, BootstrapError> {
        let operation = binding
            .request
            .as_ref()
            .and_then(|r| r.operation.as_ref())
            .ok_or(invalid("observation operation"))?;
        let mut session = None;
        let mut observation_ids = Vec::new();
        for robot in &work.participant_robot_ids {
            let collectors = self
                .robots
                .get_mut(robot)
                .ok_or(invalid("observation participant"))?;
            let modes = collectors.iter().map(|(mode, _)| *mode).collect::<Vec<_>>();
            let windows = if self.construction {
                let mut selected = collectors
                    .iter_mut()
                    .map(|(_, collector)| collector)
                    .collect::<Vec<_>>();
                NativeOdometryCollector::poll_batch(
                    &mut selected,
                    store,
                    *robot,
                    work.execution_id,
                    root,
                )
                .await?
            } else {
                vec![
                    collectors[0]
                        .1
                        .poll(store, *robot, work.execution_id, root)
                        .await?,
                ]
            };
            for (mode, window) in modes.into_iter().zip(windows) {
                session = Some(window.session);
                if required(mode, operation, binding, *robot) {
                    observation_ids.extend(window.observation_ids);
                }
            }
        }
        if observation_ids.len() > self.evidence_limit {
            return Err(invalid("observation window bound"));
        }
        Ok(OdometryWindow {
            session: session.ok_or(invalid("observation cut"))?,
            observation_ids,
        })
    }
}

pub(super) async fn poll(
    collectors: &mut Option<Collectors>,
    legacy: &mut Option<NativeOdometryCollector>,
    store: &mut MissionStore<'_>,
    work: &DriverWork,
    binding: &demo::SimulationSkillBinding,
    root: &Path,
) -> Result<OdometryWindow, BootstrapError> {
    if let Some(collectors) = collectors {
        collectors.poll(store, work, binding, root).await
    } else {
        Ok(legacy
            .as_mut()
            .ok_or(invalid("legacy collector"))?
            .poll(store, work.robot_id, work.execution_id, root)
            .await?)
    }
}

type Open = fn(
    GatewayBinding,
    crate::swarm::gateway::GatewayCredentials,
    Vec<OdometrySource>,
    &Path,
) -> Result<NativeOdometryCollector, MissionError>;

fn required(
    mode: Mode,
    operation: &demo::skill_request::Operation,
    binding: &demo::SimulationSkillBinding,
    robot: Uuid,
) -> bool {
    use demo::skill_request::Operation;
    if let Some(q) = &binding.carrier {
        return (robot.as_bytes() == binding.robot_id.as_slice() && mode == Mode::Manipulation)
            || (robot.as_bytes() == q.carrier_robot_id.as_slice()
                && (mode == Mode::Carrier
                    || (matches!(
                        operation,
                        demo::skill_request::Operation::LoadedTransport(_)
                    ) && mode == Mode::Odometry)));
    }
    match operation {
        Operation::Navigate(_) | Operation::Park(_) => mode == Mode::Odometry,
        Operation::Lift(_) => mode == Mode::Joints,
        Operation::Pickup(_)
        | Operation::Place(_)
        | Operation::CooperativePickup(_)
        | Operation::CooperativePlace(_) => mode == Mode::Manipulation,
        Operation::LoadedTransport(_) => matches!(mode, Mode::Odometry | Mode::Manipulation),
        Operation::BatteryExchange(_) => mode == Mode::Service,
        Operation::Inspect(_) => mode == Mode::Inspection,
    }
}

fn modes(prepared: &PreparedRun, robot_name: &str, construction: bool) -> Vec<Mode> {
    let mut modes = vec![Mode::Odometry];
    if construction {
        if matches!(robot_name, "C1" | "C2" | "C3") {
            modes.push(Mode::Joints);
        }
        let qualifies = |q: &demo::SimulationManipulationQualification| q.robot_name == robot_name;
        if prepared
            .native
            .skills
            .iter()
            .filter_map(|r| r.binding.as_ref())
            .any(|b| {
                b.manipulation.as_ref().is_some_and(qualifies)
                    || b.cooperative.as_ref().is_some_and(|q| {
                        q.primary.as_ref().is_some_and(qualifies)
                            || q.partner.as_ref().is_some_and(qualifies)
                    })
            })
        {
            modes.push(Mode::Manipulation);
        }
        if robot_name == "C2"
            && prepared.native.execution_profile_version == "engram.swarm-demo/execution-profile.v7"
            && prepared.skills.iter().any(|b| b.carrier.is_some())
        {
            modes.push(Mode::Carrier);
        }
        if robot_name == "S1" && prepared.skills.iter().any(|b| b.service.is_some()) {
            modes.push(Mode::Service);
        }
        if robot_name == "I1" && prepared.skills.iter().any(|b| b.inspection.is_some()) {
            modes.push(Mode::Inspection);
        }
    }
    modes
}
