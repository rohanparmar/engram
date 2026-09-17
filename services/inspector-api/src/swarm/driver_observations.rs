//! Original public native odometry delivery; canonical evidence stays with Hub.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use engram_core::demo;
use engram_core::event::SchemaAdmission;
use engram_core::proto::{EventEnvelope, HybridLogicalClock, PrivacyClass, RetentionClass};
use engram_core::signature::{self, VerificationKeyRecord};
use engram_hub::mission::{
    execution_schema_registrations, AuthenticatedActor, GatewaySession, MissionStore,
};
use engram_mission::{valid_id, MissionError};
use prost::Message;
use prost_types::{Any, Timestamp};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::journal::{self, EventJournal};
use super::{DriverReportSource, GatewayBinding, GatewayClient, GatewayCredentials};

/// One operator-provisioned source for the registered robot's named odometry.
/// Keys and authenticated role sessions are retained launcher material.
pub struct OdometrySource {
    pub robot_id: Uuid,
    pub sensor_name: String,
    pub actor: AuthenticatedActor,
    pub source: DriverReportSource,
}

/// At most 128 original, admitted observations for the requested execution.
/// The fresh session and IDs grant no verification or Outcome authority.
pub struct OdometryWindow {
    pub session: GatewaySession,
    pub observation_ids: Vec<Uuid>,
}

struct Original {
    sample: demo::RobotObservation,
    wire: Vec<u8>,
    admitted: bool,
}

/// One private journal for up to seven declared robot sources. Source ticks
/// deduplicate native observations even though each Observe returns new IDs.
#[derive(Clone, Copy)]
enum SensorKind {
    Odometry,
    Joints,
    Manipulation,
}

pub struct NativeOdometryCollector {
    binding: GatewayBinding,
    driver: GatewayCredentials,
    sources: BTreeMap<Uuid, OdometrySource>,
    files: EventJournal,
    originals: BTreeMap<(Uuid, u64), Original>,
    kind: SensorKind,
}

impl NativeOdometryCollector {
    /// Open a dedicated owned mode-0700 directory with the existing bounded
    /// delivery journal lock, no-follow I/O and 64 MiB / 4096-file quotas.
    /// Reopen verifies original signatures; Hub rechecks current admission.
    ///
    /// # Errors
    /// Invalid/duplicate roster selections, changed bindings, unsafe files,
    /// corrupt originals, another writer or exhausted capacity fail closed.
    pub fn open(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
    ) -> Result<Self, MissionError> {
        Self::open_kind(binding, driver, sources, directory, SensorKind::Odometry)
    }

    /// Opt in to exact named linear lift joint sensors with a separate journal identity.
    /// The v1 odometry constructor and existing journal identities stay unchanged.
    /// # Errors
    /// Refuses non-lift sensor names and the same unsafe journal/source states as `open`.
    pub fn open_joints(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
    ) -> Result<Self, MissionError> {
        Self::open_kind(binding, driver, sources, directory, SensorKind::Joints)
    }

    /// Opt in to declared single-arm contact/connector sensors and a v3 journal.
    /// # Errors
    /// Invalid sources or an incompatible existing private journal fail closed.
    pub fn open_manipulation(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
    ) -> Result<Self, MissionError> {
        Self::open_kind(
            binding,
            driver,
            sources,
            directory,
            SensorKind::Manipulation,
        )
    }

    fn open_kind(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
        kind: SensorKind,
    ) -> Result<Self, MissionError> {
        if sources.is_empty()
            || sources.len() > 7
            || !valid_id(binding.boot_id)
            || !super::super::valid_scope(&binding.scope)
            || binding.run_epoch == 0
            || binding.dt_numerator == 0
            || binding.dt_denominator == 0
        {
            return Err(MissionError::InvalidArgument);
        }
        let mut robots = BTreeMap::new();
        let mut actors = BTreeSet::new();
        let mut sensors = BTreeSet::new();
        for source in sources {
            if !valid_id(source.robot_id)
                || !valid_id(source.source.actor_id)
                || !(if matches!(kind, SensorKind::Manipulation) {
                    &[
                        "A1.arm.manipulation",
                        "L1.arm.manipulation",
                        "S1.arm.manipulation",
                    ][..]
                } else if matches!(kind, SensorKind::Joints) {
                    &["C1.lift.joints", "C2.lift.joints"][..]
                } else {
                    &[
                        "C1.odometry",
                        "C2.odometry",
                        "C3.odometry",
                        "A1.odometry",
                        "L1.odometry",
                        "I1.odometry",
                        "S1.odometry",
                    ][..]
                })
                .contains(&source.sensor_name.as_str())
                || !actors.insert(source.source.actor_id)
                || !sensors.insert(source.sensor_name.clone())
                || robots.insert(source.robot_id, source).is_some()
            {
                return Err(MissionError::InvalidArgument);
            }
        }
        let mut digest = Sha256::new();
        digest.update(if matches!(kind, SensorKind::Manipulation) {
            &b"engram.swarm-demo/manipulation-delivery.v3\0"[..]
        } else if matches!(kind, SensorKind::Joints) {
            &b"engram.swarm-demo/joint-delivery.v2\0"[..]
        } else {
            &b"engram.swarm-demo/odometry-delivery.v1\0"[..]
        });
        digest.update(binding.scope.encode_to_vec());
        digest.update(binding.boot_id.as_bytes());
        digest.update(binding.configuration_sha256);
        digest.update(binding.run_epoch.to_le_bytes());
        digest.update(binding.dt_numerator.to_le_bytes());
        digest.update(binding.dt_denominator.to_le_bytes());
        for source in robots.values() {
            digest.update(source.robot_id.as_bytes());
            digest.update(source.source.actor_id.as_bytes());
            digest.update(source.source.signing_key.verifying_key().as_bytes());
            digest.update(source.sensor_name.as_bytes());
            digest.update([0]);
        }
        let files = EventJournal::open(directory, driver.peer_uid, &digest.finalize())?;
        let mut result = Self {
            binding,
            driver,
            sources: robots,
            files,
            originals: BTreeMap::new(),
            kind,
        };
        for name in result.files.names() {
            if name == "binding.bin" {
                continue;
            }
            let wire = result
                .files
                .read(name)?
                .ok_or(MissionError::InvalidStoredState)?;
            let (key, sample) = result.decode_original(&wire)?;
            if *name != file_name(key)
                || result
                    .originals
                    .insert(
                        key,
                        Original {
                            sample,
                            wire,
                            admitted: false,
                        },
                    )
                    .is_some()
            {
                return Err(MissionError::InvalidStoredState);
            }
        }
        Ok(result)
    }

    /// Drain pending original Events before taking one fresh authenticated
    /// Observe. Only the declared odometry is signed; native IDs, evidence and
    /// `SimulationTime` remain unchanged. Event UTC is the collector's receipt
    /// observation, not actuation time or calibrated sensor UTC.
    ///
    /// Returns the latest at most 128 admitted IDs, in increasing source tick,
    /// whose original native correlation matches this robot and execution.
    /// Ambient samples are never relabeled. A new poll/reopen retries identical
    /// Event bytes after a failed write, sync or database admission.
    ///
    /// # Errors
    /// Unknown identities, native/authentication, journal or canonical admission
    /// failures stop the poll. Profile, manifest, current source and actual CAS
    /// evidence checks are delegated to `MissionStore::admit_observation`.
    pub async fn poll(
        &mut self,
        owner: &mut MissionStore<'_>,
        robot_id: Uuid,
        execution_id: Uuid,
        artifact_root: &Path,
    ) -> Result<OdometryWindow, MissionError> {
        if !valid_id(execution_id) || !self.sources.contains_key(&robot_id) {
            return Err(MissionError::InvalidArgument);
        }
        self.drain(owner, artifact_root).await?;
        let (mut native, _) = GatewayClient::connect(&self.driver)
            .await
            .map_err(invalid)?;
        let (session, samples) = native
            .sample_observations(&self.binding, robot_id)
            .await
            .map_err(invalid)?;
        let now = chrono::Utc::now();
        let source = &self.sources[&robot_id];
        let mut selected = samples
            .into_iter()
            .filter(|s| s.sensor_name == source.sensor_name);
        let sample = selected.next().ok_or(MissionError::AdmissionDenied)?;
        if selected.next().is_some() || !self.accepts(&sample) {
            return Err(MissionError::AdmissionDenied);
        }
        let tick = sample
            .sample_time
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?
            .tick;
        let key = (robot_id, tick);
        if let Some(original) = self.originals.get_mut(&key) {
            // A fresh native ID at the same source tick cannot replace the
            // first Event. Recheck that original's current authority and CAS.
            original.admitted = false;
        } else {
            if self
                .originals
                .range((robot_id, 0)..=(robot_id, u64::MAX))
                .next_back()
                .is_some_and(|(last, _)| last.1 > tick)
            {
                return Err(MissionError::InvalidStoredState);
            }
            let receipt = Timestamp {
                seconds: now.timestamp(),
                nanos: i32::try_from(now.timestamp_subsec_nanos()).map_err(invalid)?,
            };
            let sign = if matches!(self.kind, SensorKind::Manipulation) {
                journal::sign_manipulation
            } else if matches!(self.kind, SensorKind::Joints) {
                journal::sign_joint
            } else {
                journal::sign
            };
            let wire = sign(
                EventEnvelope {
                    event_id: Uuid::now_v7().as_bytes().to_vec(),
                    tenant_id: self.binding.scope.tenant_id.clone(),
                    site_id: self.binding.scope.site_id.clone(),
                    source_actor_id: source.source.actor_id.as_bytes().to_vec(),
                    robot_id: robot_id.as_bytes().to_vec(),
                    robot_boot_id: self.binding.boot_id.as_bytes().to_vec(),
                    source_sequence: Some(tick),
                    observed_at: Some(receipt),
                    recorded_at: Some(receipt),
                    hlc: Some(HybridLogicalClock {
                        physical_time_ms: now.timestamp_millis(),
                        node_id: source.source.actor_id.as_bytes().to_vec(),
                        ..Default::default()
                    }),
                    event_type: "engram.swarm.robot.observed".into(),
                    schema_version: self.schema_version().into(),
                    payload: Some(Any {
                        type_url: "type.googleapis.com/engram.demo.v1.RobotObservation".into(),
                        value: sample.encode_to_vec(),
                    }),
                    trace_id: Uuid::now_v7().as_bytes().to_vec(),
                    privacy_class: PrivacyClass::SiteInternal as i32,
                    retention_class: RetentionClass::AuditRequired as i32,
                    ..Default::default()
                },
                &source.source,
            )?;
            // Keep the original even if file creation/write/sync fails. The
            // next drain must establish durability before attempting admission.
            self.originals.insert(
                key,
                Original {
                    sample,
                    wire,
                    admitted: false,
                },
            );
        }
        self.drain(owner, artifact_root).await?;
        Ok(OdometryWindow {
            session,
            observation_ids: self.window(robot_id, execution_id)?,
        })
    }

    fn window(&self, robot_id: Uuid, execution_id: Uuid) -> Result<Vec<Uuid>, MissionError> {
        let mut observation_ids = self
            .originals
            .range((robot_id, 0)..=(robot_id, u64::MAX))
            .rev()
            .filter(|(_, original)| {
                original.admitted && original.sample.execution_id == execution_id.as_bytes()
            })
            .take(128)
            .map(|(_, original)| Uuid::from_slice(&original.sample.observation_id).map_err(invalid))
            .collect::<Result<Vec<_>, _>>()?;
        observation_ids.reverse();
        Ok(observation_ids)
    }

    async fn drain(
        &mut self,
        owner: &mut MissionStore<'_>,
        root: &Path,
    ) -> Result<(), MissionError> {
        let mission = Uuid::from_slice(&self.binding.scope.mission_id).map_err(invalid)?;
        for (&key, original) in &mut self.originals {
            if original.admitted {
                continue;
            }
            let name = file_name(key);
            match self.files.read(&name)? {
                Some(bytes) if bytes == original.wire => {}
                None => self.files.write(&name, &original.wire)?,
                _ => return Err(MissionError::InvalidStoredState),
            }
            owner
                .admit_observation(&self.sources[&key.0].actor, mission, &original.wire, root)
                .await?;
            original.admitted = true;
        }
        Ok(())
    }

    fn schema_version(&self) -> &'static str {
        if matches!(self.kind, SensorKind::Manipulation) {
            "swarm-robot-observation-v3"
        } else if matches!(self.kind, SensorKind::Joints) {
            "swarm-robot-observation-v2"
        } else {
            "swarm-robot-observation-v1"
        }
    }
    fn accepts(&self, sample: &demo::RobotObservation) -> bool {
        if matches!(self.kind, SensorKind::Manipulation) {
            sample.schema_version == "engram.swarm-demo/observation.v3"
                && (matches!(
                    sample.reading,
                    Some(demo::robot_observation::Reading::Manipulation(_))
                ) || (!sample.available && sample.reading.is_none()))
        } else if matches!(self.kind, SensorKind::Joints) {
            sample.schema_version == "engram.swarm-demo/observation.v2"
                && (matches!(
                    sample.reading,
                    Some(demo::robot_observation::Reading::Joints(_))
                ) || (!sample.available && sample.reading.is_none()))
        } else {
            sample.schema_version == "engram.swarm-demo/observation.v1"
                && matches!(
                    sample.reading,
                    Some(demo::robot_observation::Reading::Odometry(_))
                )
        }
    }

    fn decode_original(
        &self,
        wire: &[u8],
    ) -> Result<((Uuid, u64), demo::RobotObservation), MissionError> {
        let mut registry = execution_schema_registrations().to_vec();
        if matches!(self.kind, SensorKind::Manipulation) {
            registry.extend(engram_hub::mission::manipulation_execution_schema_registrations());
        } else if matches!(self.kind, SensorKind::Joints) {
            registry.extend(engram_hub::mission::lift_execution_schema_registrations());
        }
        let validated = SchemaAdmission::new(&registry)
            .map_err(invalid)?
            .decode(wire)
            .map_err(invalid)?;
        let event = validated.event();
        let robot = Uuid::from_slice(&event.robot_id).map_err(invalid)?;
        let source = self.sources.get(&robot).ok_or(MissionError::ScopeDenied)?;
        let payload = event
            .payload
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        let sample = demo::RobotObservation::decode(payload.value.as_slice()).map_err(invalid)?;
        let time = sample
            .sample_time
            .as_ref()
            .ok_or(MissionError::InvalidStoredState)?;
        if event.event_type != "engram.swarm.robot.observed"
            || event.schema_version != self.schema_version()
            || payload.type_url != "type.googleapis.com/engram.demo.v1.RobotObservation"
            || event.tenant_id != self.binding.scope.tenant_id
            || event.site_id != self.binding.scope.site_id
            || event.source_actor_id != source.source.actor_id.as_bytes()
            || event.robot_boot_id != self.binding.boot_id.as_bytes()
            || event.source_sequence != Some(time.tick)
            || event.observed_at != event.recorded_at
            || sample.scope.as_ref() != Some(&self.binding.scope)
            || sample.robot_id != robot.as_bytes()
            || sample.sensor_name != source.sensor_name
            || time.run_id != self.binding.scope.run_id
            || time.epoch != self.binding.run_epoch
            || time.dt_numerator != self.binding.dt_numerator
            || time.dt_denominator != self.binding.dt_denominator
            || !self.accepts(&sample)
        {
            return Err(MissionError::InvalidStoredState);
        }
        let tick = time.tick;
        signature::verify(
            validated,
            &VerificationKeyRecord::new(
                &source.source.signing_key.verifying_key(),
                source.source.key_validity,
            ),
        )
        .map_err(invalid)?;
        Ok(((robot, tick), sample))
    }
}

fn file_name((robot, tick): (Uuid, u64)) -> String {
    format!("{robot}-{tick}.pb")
}
fn invalid<T>(_: T) -> MissionError {
    MissionError::InvalidStoredState
}
