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
/// Explicit full-v6 source modality; these select storage, never execution authority.
#[derive(Clone, Copy)]
pub enum ObservationModality {
    Odometry,
    Joints,
    Manipulation,
    Service,
    Inspection,
    Carrier,
}

#[derive(Clone, Copy)]
enum SensorKind {
    Odometry,
    Joints,
    Manipulation,
    ConstructionOdometry,
    ConstructionJoints,
    ConstructionManipulation,
    Service,
    Inspection,
    Carrier,
}

impl SensorKind {
    fn sequence(self, tick: u64) -> Result<u64, MissionError> {
        let ordinal = match self {
            Self::ConstructionOdometry => 0,
            Self::ConstructionJoints => 1,
            Self::ConstructionManipulation => 2,
            Self::Service | Self::Inspection | Self::Carrier => 3,
            _ => return Ok(tick),
        };
        tick.checked_mul(4)
            .and_then(|v| v.checked_add(ordinal))
            .ok_or(MissionError::InvalidStoredState)
    }
    fn domain(self) -> &'static [u8] {
        match self {
            Self::Service => b"engram.swarm-demo/service-delivery.v6\0",
            Self::Inspection => b"engram.swarm-demo/inspection-delivery.v7\0",
            Self::Carrier => b"engram.swarm-demo/carrier-delivery.v8\0",
            Self::Odometry => b"engram.swarm-demo/odometry-delivery.v1\0",
            Self::Joints => b"engram.swarm-demo/joint-delivery.v2\0",
            Self::Manipulation => b"engram.swarm-demo/manipulation-delivery.v3\0",
            Self::ConstructionJoints => b"engram.swarm-demo/construction-joint-delivery.v5\0",
            Self::ConstructionOdometry => b"engram.swarm-demo/construction-odometry-delivery.v5\0",
            Self::ConstructionManipulation => {
                b"engram.swarm-demo/construction-manipulation-delivery.v5\0"
            }
        }
    }
}

pub struct NativeOdometryCollector {
    binding: GatewayBinding,
    driver: GatewayCredentials,
    sources: BTreeMap<Uuid, OdometrySource>,
    files: EventJournal,
    originals: BTreeMap<(Uuid, u64), Original>,
    kind: SensorKind,
    full_v6: bool,
}

fn continuous_ticks<'a>(
    samples: impl Iterator<Item = &'a demo::RobotObservation>,
    after: u64,
) -> u64 {
    let mut end = None;
    let mut beginning = None;
    let mut newer = None;
    for sample in samples {
        let Some(time) = &sample.sample_time else {
            break;
        };
        if !sample.available
            || newer.is_some_and(|tick| {
                time.tick >= tick
                    || time
                        .tick
                        .checked_add(sample.valid_for_ticks)
                        .is_none_or(|until| until < tick)
            })
        {
            break;
        }
        end.get_or_insert(time.tick);
        beginning = Some(time.tick);
        newer = Some(time.tick);
    }
    end.zip(beginning)
        .map_or(0, |(end, start)| end.saturating_sub(start.max(after)))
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

    /// Explicit staged-construction odometry, with a separate journal identity.
    /// # Errors
    /// Refuses unsafe or incompatible journals and invalid declared sources.
    pub fn open_construction_odometry(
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
            SensorKind::ConstructionOdometry,
        )
    }

    /// Staged single/paired manipulation, including explicitly versioned multi-mate readings.
    /// # Errors
    /// Refuses unsafe or incompatible journals and invalid declared sources.
    pub fn open_construction_manipulation(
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
            SensorKind::ConstructionManipulation,
        )
    }

    /// Staged lift readings with their own journal and modality sequence.
    /// # Errors
    /// Refuses unsafe or incompatible journals and invalid declared sources.
    pub fn open_construction_joints(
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
            SensorKind::ConstructionJoints,
        )
    }

    /// Explicit v6 battery-service evidence; older constructors cannot sign it.
    /// # Errors
    /// Refuses unsafe/incompatible journals and non-service sensor sources.
    pub fn open_service(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
    ) -> Result<Self, MissionError> {
        Self::open_kind(binding, driver, sources, directory, SensorKind::Service)
    }

    /// Open the installed I1 inspection source with its explicit v7 identity.
    /// # Errors
    /// Wrong sensors, incompatible journals and unsafe source bindings fail closed.
    pub fn open_inspection(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
    ) -> Result<Self, MissionError> {
        Self::open_kind(binding, driver, sources, directory, SensorKind::Inspection)
    }

    /// Opt into the v6 journal domain with 131072 files / 512 MiB per stream.
    /// Retains every original; legacy constructors keep their exact quotas.
    /// The operator must use this only for an explicitly installed v6 profile.
    /// # Errors
    /// Incompatible existing domains, unsafe files, invalid sources or capacity
    /// exhaustion fail closed. This grants no physical or canonical authority.
    pub fn open_full_v6(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
        modality: ObservationModality,
    ) -> Result<Self, MissionError> {
        let kind = match modality {
            ObservationModality::Odometry => SensorKind::ConstructionOdometry,
            ObservationModality::Joints => SensorKind::ConstructionJoints,
            ObservationModality::Manipulation => SensorKind::ConstructionManipulation,
            ObservationModality::Service => SensorKind::Service,
            ObservationModality::Inspection => SensorKind::Inspection,
            ObservationModality::Carrier => return Err(MissionError::InvalidArgument),
        };
        Self::open_kind_bounded(binding, driver, sources, directory, kind, true)
    }

    /// Open the explicit v7 carrier sensor, preserving old constructors and journals.
    /// # Errors
    /// Refuses undeclared sources, incompatible journals and invalid native bindings.
    pub fn open_full_v7(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
        modality: ObservationModality,
    ) -> Result<Self, MissionError> {
        if matches!(modality, ObservationModality::Carrier) {
            Self::open_kind_bounded(
                binding,
                driver,
                sources,
                directory,
                SensorKind::Carrier,
                true,
            )
        } else {
            Self::open_full_v6(binding, driver, sources, directory, modality)
        }
    }

    fn open_kind(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
        kind: SensorKind,
    ) -> Result<Self, MissionError> {
        Self::open_kind_bounded(binding, driver, sources, directory, kind, false)
    }

    fn open_kind_bounded(
        binding: GatewayBinding,
        driver: GatewayCredentials,
        sources: Vec<OdometrySource>,
        directory: &Path,
        kind: SensorKind,
        full_v6: bool,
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
                || !(if matches!(kind, SensorKind::Carrier) {
                    &["C2.carrier"][..]
                } else if matches!(kind, SensorKind::Inspection) {
                    &["I1.construction.inspection"][..]
                } else if matches!(kind, SensorKind::Service) {
                    &["S1.battery-service"][..]
                } else if matches!(
                    kind,
                    SensorKind::Manipulation | SensorKind::ConstructionManipulation
                ) {
                    &[
                        "A1.arm.manipulation",
                        "L1.arm.manipulation",
                        "S1.arm.manipulation",
                    ][..]
                } else if matches!(kind, SensorKind::Joints | SensorKind::ConstructionJoints) {
                    if full_v6 {
                        &["C1.lift.joints", "C2.lift.joints", "C3.lift.joints"][..]
                    } else {
                        &["C1.lift.joints", "C2.lift.joints"][..]
                    }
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
        digest.update(kind.domain());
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
        let digest = digest.finalize();
        let files = if full_v6 {
            EventJournal::open_full_v6(directory, driver.peer_uid, &digest)?
        } else {
            EventJournal::open(directory, driver.peer_uid, &digest)?
        };
        let mut result = Self {
            binding,
            driver,
            sources: robots,
            files,
            originals: BTreeMap::new(),
            kind,
            full_v6,
        };
        result.load_originals()?;
        Ok(result)
    }

    fn load_originals(&mut self) -> Result<(), MissionError> {
        for name in self.files.names() {
            if name == "binding.bin" {
                continue;
            }
            let wire = self
                .files
                .read(name)?
                .ok_or(MissionError::InvalidStoredState)?;
            let (key, sample) = self.decode_original(&wire)?;
            if *name != file_name(key)
                || self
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
        Ok(())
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
        self.retain_samples(robot_id, samples)?;
        self.drain(owner, artifact_root).await?;
        Ok(OdometryWindow {
            session,
            observation_ids: self.window(robot_id, execution_id)?,
        })
    }

    fn retain_samples(
        &mut self,
        robot_id: Uuid,
        samples: Vec<demo::RobotObservation>,
    ) -> Result<(), MissionError> {
        let now = chrono::Utc::now();
        let source = self
            .sources
            .get(&robot_id)
            .ok_or(MissionError::InvalidArgument)?;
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
            let wire = self.sign_observation(
                EventEnvelope {
                    event_id: Uuid::now_v7().as_bytes().to_vec(),
                    tenant_id: self.binding.scope.tenant_id.clone(),
                    site_id: self.binding.scope.site_id.clone(),
                    source_actor_id: source.source.actor_id.as_bytes().to_vec(),
                    robot_id: robot_id.as_bytes().to_vec(),
                    robot_boot_id: self.binding.boot_id.as_bytes().to_vec(),
                    source_sequence: Some(self.kind.sequence(tick)?),
                    observed_at: Some(receipt),
                    recorded_at: Some(receipt),
                    hlc: Some(HybridLogicalClock {
                        physical_time_ms: now.timestamp_millis(),
                        node_id: source.source.actor_id.as_bytes().to_vec(),
                        ..Default::default()
                    }),
                    event_type: "engram.swarm.robot.observed".into(),
                    schema_version: self.schema_version(&sample).into(),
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
                &sample,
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
        Ok(())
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

    /// Scheduling evidence only: duration of the latest available, gap-free
    /// original stream after the terminal tick. The Hub still judges effects.
    pub(crate) fn continuous_ticks_after(&self, robot: Uuid, execution: Uuid, after: u64) -> u64 {
        continuous_ticks(
            self.originals
                .range((robot, 0)..=(robot, u64::MAX))
                .rev()
                .filter(|(_, original)| {
                    original.admitted && original.sample.execution_id == execution.as_bytes()
                })
                .take(128)
                .map(|(_, original)| &original.sample),
            after,
        )
    }

    async fn drain(
        &mut self,
        owner: &mut MissionStore<'_>,
        root: &Path,
    ) -> Result<(), MissionError> {
        let keys = self
            .originals
            .iter()
            .filter_map(|(key, value)| (!value.admitted).then_some(*key))
            .collect::<Vec<_>>();
        for key in keys {
            self.drain_one(owner, root, key).await?;
        }
        Ok(())
    }

    async fn drain_one(
        &mut self,
        owner: &mut MissionStore<'_>,
        root: &Path,
        key: (Uuid, u64),
    ) -> Result<(), MissionError> {
        let mission = Uuid::from_slice(&self.binding.scope.mission_id).map_err(invalid)?;
        let original = self
            .originals
            .get_mut(&key)
            .ok_or(MissionError::InvalidStoredState)?;
        if original.admitted {
            return Ok(());
        }
        persist_original(&mut self.files, key, &original.wire)?;
        owner
            .admit_observation(&self.sources[&key.0].actor, mission, &original.wire, root)
            .await?;
        original.admitted = true;
        Ok(())
    }

    pub(crate) async fn capture_batch(
        collectors: &mut [&mut Self],
        robot: Uuid,
        execution: Uuid,
    ) -> Result<GatewaySession, MissionError> {
        Self::validate_batch(collectors, robot, execution)?;
        let first = &collectors[0];
        let (mut native, _) = GatewayClient::connect(&first.driver)
            .await
            .map_err(invalid)?;
        let (session, samples) = native
            .sample_observations(&first.binding, robot)
            .await
            .map_err(invalid)?;
        for collector in collectors {
            collector.retain_batch_samples(robot, samples.clone())?;
            let key = (robot, session.observed_tick());
            if let Some(original) = collector.originals.get(&key) {
                persist_original(&mut collector.files, key, &original.wire)?;
            }
        }
        Ok(session)
    }

    pub(crate) async fn capture_one(
        &mut self,
        robot: Uuid,
        execution: Uuid,
    ) -> Result<GatewaySession, MissionError> {
        if !valid_id(execution) || !self.sources.contains_key(&robot) {
            return Err(MissionError::InvalidArgument);
        }
        let (mut native, _) = GatewayClient::connect(&self.driver)
            .await
            .map_err(invalid)?;
        let (session, samples) = native
            .sample_observations(&self.binding, robot)
            .await
            .map_err(invalid)?;
        self.retain_samples(robot, samples)?;
        let key = (robot, session.observed_tick());
        let original = self
            .originals
            .get(&key)
            .ok_or(MissionError::InvalidStoredState)?;
        persist_original(&mut self.files, key, &original.wire)?;
        Ok(session)
    }

    pub(crate) async fn wait_for_tick(
        &self,
        execution: Uuid,
        target: u64,
        deadline: std::time::Instant,
    ) -> Result<bool, MissionError> {
        let (mut native, _) = GatewayClient::connect(&self.driver)
            .await
            .map_err(invalid)?;
        while std::time::Instant::now() < deadline {
            if native
                .report_tick(&self.binding, execution)
                .await
                .map_err(invalid)?
                >= target
            {
                return Ok(true);
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        Ok(false)
    }

    pub(crate) async fn drain_batch_one(
        collectors: &mut [&mut Self],
        owner: &mut MissionStore<'_>,
        root: &Path,
    ) -> Result<bool, MissionError> {
        let mut pending = Vec::new();
        for (index, collector) in collectors.iter().enumerate() {
            for (key, original) in &collector.originals {
                if !original.admitted {
                    pending.push((collector.kind.sequence(key.1)?, index, *key));
                }
            }
        }
        if let Some((_, index, key)) = pending.into_iter().min() {
            collectors[index].drain_one(owner, root, key).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn admitted_window(
        &self,
        robot: Uuid,
        execution: Uuid,
    ) -> Result<Vec<Uuid>, MissionError> {
        self.window(robot, execution)
    }

    /// Observe one authenticated native cut and fan it out in modality order.
    /// The returned windows retain the caller's collector order. Pending journals
    /// are merged by source sequence before and after this cut, including retries.
    /// # Errors
    /// Only distinct explicit construction/service modes with identical gateway
    /// bindings and credentials can share a cut. No caller supplies sensor bytes.
    pub async fn poll_batch(
        collectors: &mut [&mut Self],
        owner: &mut MissionStore<'_>,
        robot_id: Uuid,
        execution_id: Uuid,
        artifact_root: &Path,
    ) -> Result<Vec<OdometryWindow>, MissionError> {
        Self::validate_batch(collectors, robot_id, execution_id)?;
        Self::drain_batch(collectors, owner, artifact_root).await?;
        let first = &collectors[0];
        let (mut native, _) = GatewayClient::connect(&first.driver)
            .await
            .map_err(invalid)?;
        let (session, samples) = native
            .sample_observations(&first.binding, robot_id)
            .await
            .map_err(invalid)?;
        let mut order = collectors
            .iter()
            .enumerate()
            .map(|(index, collector)| Ok((collector.kind.sequence(0)?, index)))
            .collect::<Result<Vec<_>, MissionError>>()?;
        order.sort_unstable();
        for (_, index) in order {
            collectors[index].retain_batch_samples(robot_id, samples.clone())?;
        }
        Self::drain_batch(collectors, owner, artifact_root).await?;
        collectors
            .iter()
            .map(|collector| {
                Ok(OdometryWindow {
                    session: session.clone(),
                    observation_ids: collector.window(robot_id, execution_id)?,
                })
            })
            .collect()
    }

    fn retain_batch_samples(
        &mut self,
        robot: Uuid,
        samples: Vec<demo::RobotObservation>,
    ) -> Result<(), MissionError> {
        let source = self
            .sources
            .get(&robot)
            .ok_or(MissionError::InvalidArgument)?;
        // No service/inspection sample exists before its first named command. Keep the
        // window empty; never fabricate an unavailable/correlated observation.
        if matches!(
            self.kind,
            SensorKind::Service | SensorKind::Inspection | SensorKind::Carrier
        ) && !samples.iter().any(|s| s.sensor_name == source.sensor_name)
        {
            return Ok(());
        }
        self.retain_samples(robot, samples)
    }

    fn validate_batch(
        collectors: &[&mut Self],
        robot: Uuid,
        execution: Uuid,
    ) -> Result<(), MissionError> {
        if collectors.is_empty() || collectors.len() > 4 || !valid_id(execution) {
            return Err(MissionError::InvalidArgument);
        }
        let first = &collectors[0];
        let mut ordinals = BTreeSet::new();
        for collector in collectors {
            if !matches!(
                collector.kind,
                SensorKind::ConstructionOdometry
                    | SensorKind::ConstructionJoints
                    | SensorKind::ConstructionManipulation
                    | SensorKind::Service
                    | SensorKind::Inspection
                    | SensorKind::Carrier
            ) || collector.full_v6 != first.full_v6
                || !ordinals.insert(collector.kind.sequence(0)?)
                || !collector.sources.contains_key(&robot)
                || collector.binding.boot_id != first.binding.boot_id
                || collector.binding.scope != first.binding.scope
                || collector.binding.run_epoch != first.binding.run_epoch
                || collector.binding.configuration_sha256 != first.binding.configuration_sha256
                || collector.binding.dt_numerator != first.binding.dt_numerator
                || collector.binding.dt_denominator != first.binding.dt_denominator
                || collector.driver.socket_path != first.driver.socket_path
                || collector.driver.peer_uid != first.driver.peer_uid
                || collector.driver.credential_name != first.driver.credential_name
                || collector.driver.secret != first.driver.secret
            {
                return Err(MissionError::InvalidArgument);
            }
        }
        Ok(())
    }

    async fn drain_batch(
        collectors: &mut [&mut Self],
        owner: &mut MissionStore<'_>,
        root: &Path,
    ) -> Result<(), MissionError> {
        let mut pending = Vec::new();
        for (index, collector) in collectors.iter().enumerate() {
            for (key, original) in &collector.originals {
                if !original.admitted {
                    pending.push((collector.kind.sequence(key.1)?, index, *key));
                }
            }
        }
        pending.sort_unstable();
        for (_, index, key) in pending {
            collectors[index].drain_one(owner, root, key).await?;
        }
        Ok(())
    }

    fn sign_observation(
        &self,
        envelope: EventEnvelope,
        source: &DriverReportSource,
        sample: &demo::RobotObservation,
    ) -> Result<Vec<u8>, MissionError> {
        match self.schema_version(sample) {
            "swarm-robot-observation-v8" => journal::sign_carrier(envelope, source),
            "swarm-robot-observation-v7" => journal::sign_inspection(envelope, source),
            "swarm-robot-observation-v6" => journal::sign_service(envelope, source),
            "swarm-robot-observation-v5" => journal::sign_floor_manipulation(envelope, source),
            "swarm-robot-observation-v4" => {
                journal::sign_construction_manipulation(envelope, source)
            }
            "swarm-robot-observation-v3" => journal::sign_manipulation(envelope, source),
            "swarm-robot-observation-v2" => journal::sign_joint(envelope, source),
            _ => journal::sign(envelope, source),
        }
    }

    fn schema_version(&self, sample: &demo::RobotObservation) -> &'static str {
        if matches!(self.kind, SensorKind::Carrier) {
            "swarm-robot-observation-v8"
        } else if matches!(self.kind, SensorKind::Inspection) {
            "swarm-robot-observation-v7"
        } else if matches!(self.kind, SensorKind::Service) {
            "swarm-robot-observation-v6"
        } else if matches!(self.kind, SensorKind::ConstructionManipulation)
            && sample.schema_version == "engram.swarm-demo/observation.v5"
        {
            "swarm-robot-observation-v5"
        } else if matches!(self.kind, SensorKind::ConstructionManipulation)
            && sample.schema_version == "engram.swarm-demo/observation.v4"
        {
            "swarm-robot-observation-v4"
        } else if matches!(
            self.kind,
            SensorKind::Manipulation | SensorKind::ConstructionManipulation
        ) {
            "swarm-robot-observation-v3"
        } else if matches!(
            self.kind,
            SensorKind::Joints | SensorKind::ConstructionJoints
        ) {
            "swarm-robot-observation-v2"
        } else {
            "swarm-robot-observation-v1"
        }
    }
    fn accepts(&self, sample: &demo::RobotObservation) -> bool {
        if matches!(self.kind, SensorKind::Carrier) {
            sample.schema_version == "engram.swarm-demo/observation.v8"
                && (matches!(
                    sample.reading,
                    Some(demo::robot_observation::Reading::Carrier(_))
                ) || (!sample.available && sample.reading.is_none()))
        } else if matches!(self.kind, SensorKind::Inspection) {
            sample.schema_version == "engram.swarm-demo/observation.v7"
                && (matches!(
                    sample.reading,
                    Some(demo::robot_observation::Reading::ConstructionInspection(_))
                ) || (!sample.available && sample.reading.is_none()))
        } else if matches!(self.kind, SensorKind::Service) {
            sample.schema_version == "engram.swarm-demo/observation.v6"
                && (matches!(
                    sample.reading,
                    Some(demo::robot_observation::Reading::BatteryService(_))
                ) || (!sample.available && sample.reading.is_none()))
        } else if matches!(
            self.kind,
            SensorKind::Manipulation | SensorKind::ConstructionManipulation
        ) {
            (sample.schema_version == "engram.swarm-demo/observation.v3"
                || matches!(self.kind, SensorKind::ConstructionManipulation)
                    && matches!(
                        sample.schema_version.as_str(),
                        "engram.swarm-demo/observation.v4" | "engram.swarm-demo/observation.v5"
                    ))
                && (matches!(
                    sample.reading,
                    Some(demo::robot_observation::Reading::Manipulation(_))
                ) || (!sample.available && sample.reading.is_none()))
        } else if matches!(
            self.kind,
            SensorKind::Joints | SensorKind::ConstructionJoints
        ) {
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
        if matches!(self.kind, SensorKind::Carrier) {
            registry.extend(engram_hub::mission::carrier_execution_schema_registrations());
        } else if matches!(self.kind, SensorKind::Inspection) {
            registry.extend(engram_hub::mission::inspection_execution_schema_registrations());
        } else if matches!(self.kind, SensorKind::Service) {
            registry.extend(engram_hub::mission::service_execution_schema_registrations());
        } else if matches!(
            self.kind,
            SensorKind::Manipulation | SensorKind::ConstructionManipulation
        ) {
            registry.extend(engram_hub::mission::manipulation_execution_schema_registrations());
            if matches!(self.kind, SensorKind::ConstructionManipulation) {
                registry.extend(engram_hub::mission::construction_execution_schema_registrations());
                registry.extend(engram_hub::mission::service_execution_schema_registrations());
            }
        } else if matches!(
            self.kind,
            SensorKind::Joints | SensorKind::ConstructionJoints
        ) {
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
            || event.schema_version != self.schema_version(&sample)
            || payload.type_url != "type.googleapis.com/engram.demo.v1.RobotObservation"
            || event.tenant_id != self.binding.scope.tenant_id
            || event.site_id != self.binding.scope.site_id
            || event.source_actor_id != source.source.actor_id.as_bytes()
            || event.robot_boot_id != self.binding.boot_id.as_bytes()
            || event.source_sequence != Some(self.kind.sequence(time.tick)?)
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

fn persist_original(
    files: &mut EventJournal,
    key: (Uuid, u64),
    wire: &[u8],
) -> Result<(), MissionError> {
    let name = file_name(key);
    match files.read(&name)? {
        Some(bytes) if bytes == wire => Ok(()),
        None => files.write(&name, wire),
        _ => Err(MissionError::InvalidStoredState),
    }
}

fn file_name((robot, tick): (Uuid, u64)) -> String {
    format!("{robot}-{tick}.pb")
}
fn invalid<T>(_: T) -> MissionError {
    MissionError::InvalidStoredState
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construction_sequences_are_distinct_and_legacy_ticks_are_unchanged() {
        assert_eq!(SensorKind::Odometry.sequence(23).unwrap(), 23);
        assert_eq!(SensorKind::Joints.sequence(23).unwrap(), 23);
        assert_eq!(SensorKind::ConstructionJoints.sequence(23).unwrap(), 93);
        assert_eq!(SensorKind::Manipulation.sequence(23).unwrap(), 23);
        assert_eq!(SensorKind::ConstructionOdometry.sequence(23).unwrap(), 92);
        assert_eq!(
            SensorKind::ConstructionManipulation.sequence(23).unwrap(),
            94
        );
        assert!(SensorKind::ConstructionManipulation
            .sequence(u64::MAX)
            .is_err());
        assert_ne!(
            SensorKind::Odometry.domain(),
            SensorKind::ConstructionOdometry.domain()
        );
        assert_ne!(
            SensorKind::Manipulation.domain(),
            SensorKind::ConstructionManipulation.domain()
        );
    }
    #[test]
    fn construction_journals_cannot_reopen_as_legacy_sensor_domains() {
        signed_journal_roundtrip(SensorKind::ConstructionManipulation, false);
    }
    #[test]
    fn service_signed_journal_roundtrip_preserves_explicit_version_and_sequence() {
        signed_journal_roundtrip(SensorKind::Service, false);
    }
    #[test]
    fn carrier_signed_original_journal_requires_explicit_schema_and_source() {
        signed_journal_roundtrip_bounded(SensorKind::Carrier, false, true);
        assert_eq!(SensorKind::Carrier.sequence(23).unwrap(), 95);
        assert_ne!(SensorKind::Carrier.domain(), SensorKind::Service.domain());
    }
    #[test]
    fn inspection_signed_journal_roundtrip_preserves_explicit_version_and_sequence() {
        signed_journal_roundtrip(SensorKind::Inspection, false);
        assert_eq!(SensorKind::Inspection.sequence(23).unwrap(), 95);
        assert_ne!(
            SensorKind::Inspection.domain(),
            SensorKind::Service.domain()
        );
    }
    #[test]
    fn floor_support_signed_journal_preserves_explicit_v5() {
        signed_journal_roundtrip(SensorKind::ConstructionManipulation, true);
    }
    #[test]
    fn full_v6_signed_originals_reopen_without_cross_domain_reuse() {
        signed_journal_roundtrip_bounded(SensorKind::ConstructionManipulation, true, true);
    }
    fn signed_journal_roundtrip(kind: SensorKind, floor: bool) {
        signed_journal_roundtrip_bounded(kind, floor, false);
    }
    #[allow(
        clippy::too_many_lines,
        reason = "One signed-journal fixture verifies exact bytes through admission and cold reopen"
    )]
    fn signed_journal_roundtrip_bounded(kind: SensorKind, floor: bool, full_v6: bool) {
        use engram_core::signature::KeyValidity;
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

        let (sensor, payload_version, schema) = if floor {
            (
                "A1.arm.manipulation",
                "engram.swarm-demo/observation.v5",
                "swarm-robot-observation-v5",
            )
        } else if matches!(kind, SensorKind::Carrier) {
            (
                "C2.carrier",
                "engram.swarm-demo/observation.v8",
                "swarm-robot-observation-v8",
            )
        } else if matches!(kind, SensorKind::Inspection) {
            (
                "I1.construction.inspection",
                "engram.swarm-demo/observation.v7",
                "swarm-robot-observation-v7",
            )
        } else if matches!(kind, SensorKind::Service) {
            (
                "S1.battery-service",
                "engram.swarm-demo/observation.v6",
                "swarm-robot-observation-v6",
            )
        } else {
            (
                "A1.arm.manipulation",
                "engram.swarm-demo/observation.v4",
                "swarm-robot-observation-v4",
            )
        };
        let directory = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "engram-construction-observation-{}",
            Uuid::now_v7()
        ));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let tenant = Uuid::now_v7();
        let site = Uuid::now_v7();
        let actor = Uuid::now_v7();
        let robot = Uuid::now_v7();
        let binding = GatewayBinding {
            boot_id: Uuid::now_v7(),
            scope: demo::Scope {
                tenant_id: tenant.as_bytes().to_vec(),
                site_id: site.as_bytes().to_vec(),
                mission_id: Uuid::now_v7().as_bytes().to_vec(),
                run_id: Uuid::now_v7().as_bytes().to_vec(),
                purpose: "swarm-demo".into(),
            },
            run_epoch: 1,
            configuration_sha256: [5; 32],
            dt_numerator: 1,
            dt_denominator: 500,
        };
        let open = |kind, journal_directory: &Path| {
            NativeOdometryCollector::open_kind_bounded(
                GatewayBinding {
                    boot_id: binding.boot_id,
                    scope: binding.scope.clone(),
                    run_epoch: binding.run_epoch,
                    configuration_sha256: binding.configuration_sha256,
                    dt_numerator: binding.dt_numerator,
                    dt_denominator: binding.dt_denominator,
                },
                GatewayCredentials {
                    socket_path: directory.join("unused.sock"),
                    credential_name: "driver".into(),
                    secret: [3; 32],
                    peer_uid: std::fs::metadata(&directory).unwrap().uid(),
                },
                vec![OdometrySource {
                    robot_id: robot,
                    sensor_name: sensor.into(),
                    actor: AuthenticatedActor::from_authenticated_session(
                        tenant,
                        site,
                        "swarm-demo".into(),
                        actor,
                        demo::ProcessRole::Driver,
                        1,
                    )
                    .unwrap(),
                    source: DriverReportSource {
                        actor_id: actor,
                        signing_key: ed25519_dalek::SigningKey::from_bytes(&[4; 32]),
                        key_validity: KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap(),
                    },
                }],
                journal_directory,
                kind,
                full_v6,
            )
        };
        let mut collector = open(kind, &directory).unwrap();
        let execution = Uuid::now_v7();
        assert_eq!(
            collector.retain_batch_samples(robot, Vec::new()).is_ok(),
            matches!(
                kind,
                SensorKind::Service | SensorKind::Inspection | SensorKind::Carrier
            )
        );
        assert!(collector.originals.is_empty());

        assert!(
            NativeOdometryCollector::validate_batch(&[&mut collector], robot, execution).is_ok()
        );
        assert!(NativeOdometryCollector::validate_batch(&[], robot, execution).is_err());
        assert!(
            NativeOdometryCollector::validate_batch(&[&mut collector], Uuid::nil(), execution)
                .is_err()
        );
        collector.kind = SensorKind::Manipulation;
        assert!(
            NativeOdometryCollector::validate_batch(&[&mut collector], robot, execution).is_err()
        );
        collector.kind = kind;
        let duplicate_directory = directory.join("duplicate");
        std::fs::create_dir(&duplicate_directory).unwrap();
        std::fs::set_permissions(&duplicate_directory, std::fs::Permissions::from_mode(0o700))
            .unwrap();
        let mut duplicate = open(kind, &duplicate_directory).unwrap();
        assert!(NativeOdometryCollector::validate_batch(
            &[&mut collector, &mut duplicate],
            robot,
            execution
        )
        .is_err());
        if matches!(kind, SensorKind::Inspection) {
            duplicate.kind = SensorKind::Service;
            assert!(NativeOdometryCollector::validate_batch(
                &[&mut collector, &mut duplicate],
                robot,
                execution
            )
            .is_err());
        }
        drop(duplicate);
        std::fs::remove_dir_all(duplicate_directory).unwrap();

        let mut sample = demo::RobotObservation {
            schema_version: payload_version.into(),
            available: false,
            ..Default::default()
        };
        assert!(collector.accepts(&sample));
        assert_eq!(collector.schema_version(&sample), schema);
        if matches!(kind, SensorKind::ConstructionManipulation) {
            sample.schema_version = "engram.swarm-demo/observation.v3".into();
            assert!(collector.accepts(&sample));
            assert_eq!(
                collector.schema_version(&sample),
                "swarm-robot-observation-v3"
            );
        }
        sample.schema_version = payload_version.into();
        sample.scope = Some(binding.scope.clone());
        sample.robot_id = robot.as_bytes().to_vec();
        sample.observation_id = Uuid::now_v7().as_bytes().to_vec();
        sample.sensor_name = sensor.into();
        sample.sample_time = Some(demo::SimulationTime {
            run_id: binding.scope.run_id.clone(),
            epoch: 1,
            tick: 23,
            dt_numerator: 1,
            dt_denominator: 500,
        });
        sample.source_profile_sha256 = vec![7; 32];
        sample.evidence_sha256 = vec![8; 32];
        sample.evidence_class = "SIMULATED".into();
        sample.valid_for_ticks = 10;
        let receipt = Timestamp {
            seconds: 1_800_000_000,
            nanos: 0,
        };
        let mut envelope = EventEnvelope {
            event_id: Uuid::now_v7().as_bytes().to_vec(),
            tenant_id: binding.scope.tenant_id.clone(),
            site_id: binding.scope.site_id.clone(),
            source_actor_id: actor.as_bytes().to_vec(),
            robot_id: robot.as_bytes().to_vec(),
            robot_boot_id: binding.boot_id.as_bytes().to_vec(),
            source_sequence: Some(kind.sequence(23).unwrap()),
            observed_at: Some(receipt),
            recorded_at: Some(receipt),
            hlc: Some(HybridLogicalClock {
                physical_time_ms: 1_800_000_000_000,
                node_id: actor.as_bytes().to_vec(),
                ..Default::default()
            }),
            event_type: "engram.swarm.robot.observed".into(),
            schema_version: schema.into(),
            payload: Some(Any {
                type_url: "type.googleapis.com/engram.demo.v1.RobotObservation".into(),
                value: sample.encode_to_vec(),
            }),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            privacy_class: PrivacyClass::SiteInternal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..Default::default()
        };
        let wire = collector
            .sign_observation(envelope.clone(), &collector.sources[&robot].source, &sample)
            .unwrap();
        assert_eq!(collector.decode_original(&wire).unwrap().0, (robot, 23));
        persist_original(&mut collector.files, (robot, 23), &wire).unwrap();
        persist_original(&mut collector.files, (robot, 23), &wire).unwrap();
        envelope.source_sequence = Some(23);
        let wrong = collector
            .sign_observation(envelope, &collector.sources[&robot].source, &sample)
            .unwrap();
        assert!(collector.decode_original(&wrong).is_err());
        assert!(persist_original(&mut collector.files, (robot, 23), &wrong).is_err());
        sample.schema_version = "engram.swarm-demo/observation.v1".into();
        assert!(!collector.accepts(&sample));
        drop(collector);
        assert!(open(SensorKind::Manipulation, &directory).is_err());
        let reopened = open(kind, &directory).unwrap();
        assert_eq!(reopened.originals[&(robot, 23)].wire, wire);
        assert!(!reopened.originals[&(robot, 23)].admitted);
        assert!(!reopened.originals[&(robot, 23)].sample.available);
        drop(reopened);
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn service_sequence_has_its_own_explicit_modality() {
        assert_eq!(SensorKind::Service.sequence(23).unwrap(), 95);
        assert_ne!(
            SensorKind::Service.domain(),
            SensorKind::ConstructionManipulation.domain()
        );
    }
}

#[cfg(test)]
mod continuity_tests {
    use super::*;
    #[test]
    fn gap_and_unavailable_samples_cannot_spend_the_next_verification_attempt() {
        let sample = |tick, available| demo::RobotObservation {
            sample_time: Some(demo::SimulationTime {
                tick,
                ..Default::default()
            }),
            available,
            valid_for_ticks: 50,
            ..Default::default()
        };
        let contiguous = [
            sample(300, true),
            sample(250, true),
            sample(200, true),
            sample(150, true),
        ];
        assert_eq!(continuous_ticks(contiguous.iter(), 200), 100);
        assert_eq!(continuous_ticks(contiguous.iter(), 350), 0);
        let gap = [
            sample(300, true),
            sample(240, true),
            sample(200, true),
            sample(150, true),
        ];
        assert_eq!(continuous_ticks(gap.iter(), 100), 0);
        let unavailable = [sample(300, true), sample(250, false), sample(200, true)];
        assert_eq!(continuous_ticks(unavailable.iter(), 100), 0);
        let duplicate = [sample(300, true), sample(300, true), sample(250, true)];
        assert_eq!(continuous_ticks(duplicate.iter(), 100), 0);
        assert_eq!(continuous_ticks(std::iter::empty(), 100), 0);
    }
}
