//! Private original Event delivery bytes, with no canonical mission state.

use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use engram_core::demo;
use engram_core::event::SchemaAdmission;
use engram_core::proto::{EventEnvelope, HybridLogicalClock, PrivacyClass, RetentionClass};
use engram_core::signature::{self, SigningKeyRecord};
use engram_hub::mission::execution_schema_registrations;
use engram_mission::{valid_id, MissionError};
use prost::Message;
use prost_types::{Any, Timestamp};
use rustix::fs::{open, openat, Mode, OFlags};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{DriverReportSource, GatewayBinding};

const MAX_EVENT_BYTES: u64 = 1_048_576;
const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_FILES: u32 = 4096;
const FULL_V6_MAX_FILES: u32 = 131_072;
const FULL_V6_MAX_BYTES: u64 = 512 * 1024 * 1024;

pub(super) struct ReportJournal {
    files: EventJournal,
    binding: demo::Scope,
    boot_id: Uuid,
    time: demo::SimulationTime,
    source: DriverReportSource,
}

/// Shared private-file ownership, durability and quota checks for delivery only.
pub(super) struct EventJournal {
    root: File,
    uid: u32,
    count: u32,
    bytes: u64,
    names: Vec<String>,
    max_files: u32,
    max_bytes: u64,
}

impl EventJournal {
    pub(super) fn open(directory: &Path, uid: u32, expected: &[u8]) -> Result<Self, MissionError> {
        Self::open_bounded(directory, uid, expected, MAX_FILES, MAX_TOTAL_BYTES, true)
    }

    fn open_bounded(
        directory: &Path,
        uid: u32,
        expected: &[u8],
        max_files: u32,
        max_bytes: u64,
        initialize: bool,
    ) -> Result<Self, MissionError> {
        if !directory.is_absolute()
            || std::fs::canonicalize(directory).map_err(io_error)? != directory
        {
            return Err(MissionError::InvalidArgument);
        }
        let root = File::from(
            open(
                directory,
                OFlags::RDONLY
                    | OFlags::DIRECTORY
                    | OFlags::NOFOLLOW
                    | OFlags::NONBLOCK
                    | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(io_error)?,
        );
        let metadata = root.metadata().map_err(io_error)?;
        if metadata.uid() != uid || metadata.mode() & 0o777 != 0o700 {
            return Err(MissionError::AdmissionDenied);
        }
        root.try_lock().map_err(io_error)?;
        let mut result = Self {
            root,
            uid,
            count: 0,
            bytes: 0,
            names: Vec::new(),
            max_files,
            max_bytes,
        };
        // One bounded scan, under the same exclusive lock as every write.
        for entry in std::fs::read_dir(directory).map_err(io_error)? {
            let entry = entry.map_err(io_error)?;
            let name = entry.file_name();
            let name = name.to_str().ok_or(MissionError::InvalidStoredState)?;
            let bytes = result.read(name)?.ok_or(MissionError::InvalidStoredState)?;
            result.count += 1;
            result.bytes += bytes.len() as u64;
            if result.count > result.max_files || result.bytes > result.max_bytes {
                return Err(MissionError::ResponseBudgetExceeded);
            }
            result.names.push(name.to_owned());
        }
        match result.read("binding.bin")? {
            Some(retained) if retained == expected => {}
            None if initialize && result.count == 0 => result.write("binding.bin", expected)?,
            _ => return Err(MissionError::ScopeDenied),
        }
        Ok(result)
    }

    pub(super) fn open_full_v6(
        directory: &Path,
        uid: u32,
        expected: &[u8],
    ) -> Result<Self, MissionError> {
        let mut binding = Sha256::new();
        binding.update(b"engram.swarm-demo/full-profile-journal-quota.v6\0");
        binding.update(FULL_V6_MAX_FILES.to_le_bytes());
        binding.update(FULL_V6_MAX_BYTES.to_le_bytes());
        binding.update(expected);
        Self::open_bounded(
            directory,
            uid,
            &binding.finalize(),
            FULL_V6_MAX_FILES,
            FULL_V6_MAX_BYTES,
            true,
        )
    }

    pub(super) fn open_existing(
        directory: &Path,
        uid: u32,
        expected: &[u8],
    ) -> Result<Self, MissionError> {
        Self::open_bounded(directory, uid, expected, MAX_FILES, MAX_TOTAL_BYTES, false)
    }

    /// Publish one complete private seal atomically without replacing a prior cut.
    /// A partial staging file survives and refuses a changed or incomplete retry.
    pub(super) fn write_atomic(&mut self, name: &str, bytes: &[u8]) -> Result<(), MissionError> {
        if let Some(retained) = self.read(name)? {
            return if retained == bytes {
                Ok(())
            } else {
                Err(MissionError::IdempotencyConflict)
            };
        }
        let pending = format!("{name}.pending");
        match self.read(&pending)? {
            Some(retained) if retained == bytes => {}
            Some(_) => return Err(MissionError::InvalidStoredState),
            None => self.write(&pending, bytes)?,
        }
        rustix::fs::renameat_with(
            &self.root,
            &pending,
            &self.root,
            name,
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(io_error)?;
        self.root.sync_all().map_err(io_error)?;
        if let Some(entry) = self.names.iter_mut().find(|entry| **entry == pending) {
            name.clone_into(entry);
        }
        Ok(())
    }

    pub(super) fn names(&self) -> &[String] {
        &self.names
    }

    pub(super) fn read(&self, name: &str) -> Result<Option<Vec<u8>>, MissionError> {
        if !super::super::assets::safe_relative_path(name) || name.contains('/') {
            return Err(MissionError::InvalidStoredState);
        }
        let descriptor = match openat(
            &self.root,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(fd) => fd,
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            Err(_) => return Err(MissionError::InvalidStoredState),
        };
        let mut file = File::from(descriptor);
        let metadata = file.metadata().map_err(io_error)?;
        if !metadata.is_file()
            || metadata.uid() != self.uid
            || metadata.mode() & 0o777 != 0o600
            || metadata.nlink() != 1
            || metadata.len() > MAX_EVENT_BYTES
        {
            return Err(MissionError::InvalidStoredState);
        }
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take(MAX_EVENT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        if bytes.len() as u64 > MAX_EVENT_BYTES {
            return Err(MissionError::InvalidStoredState);
        }
        // Sync this same validated descriptor, including after a previous
        // failed directory sync; no pathname reopen can substitute a FIFO.
        file.sync_all().map_err(io_error)?;
        self.root.sync_all().map_err(io_error)?;
        Ok(Some(bytes))
    }

    pub(super) fn write(&mut self, name: &str, bytes: &[u8]) -> Result<(), MissionError> {
        if bytes.len() as u64 > MAX_EVENT_BYTES
            || self.count >= self.max_files
            || self.bytes + bytes.len() as u64 > self.max_bytes
        {
            return Err(MissionError::ResponseBudgetExceeded);
        }
        let mut file = File::from(
            openat(
                &self.root,
                name,
                OFlags::WRONLY
                    | OFlags::CREATE
                    | OFlags::EXCL
                    | OFlags::NOFOLLOW
                    | OFlags::NONBLOCK
                    | OFlags::CLOEXEC,
                Mode::RUSR | Mode::WUSR,
            )
            .map_err(io_error)?,
        );
        // Creation may survive a later write/sync error. Reserve its full
        // budget now; reopening recounts any partial file conservatively.
        self.count += 1;
        self.bytes += bytes.len() as u64;
        self.names.push(name.to_owned());
        file.write_all(bytes).map_err(io_error)?;
        file.sync_all().map_err(io_error)?;
        self.root.sync_all().map_err(io_error)?;
        Ok(())
    }
}

impl ReportJournal {
    pub(super) fn open(
        directory: &Path,
        binding: &GatewayBinding,
        source: DriverReportSource,
        uid: u32,
    ) -> Result<Self, MissionError> {
        if !valid_id(source.actor_id)
            || !valid_id(binding.boot_id)
            || !super::super::valid_scope(&binding.scope)
        {
            return Err(MissionError::InvalidArgument);
        }
        let mut digest = Sha256::new();
        digest.update(b"engram.swarm-demo/report-delivery.v1\0");
        digest.update(binding.scope.encode_to_vec());
        digest.update(binding.boot_id.as_bytes());
        digest.update(binding.configuration_sha256);
        digest.update(binding.run_epoch.to_le_bytes());
        digest.update(binding.dt_numerator.to_le_bytes());
        digest.update(binding.dt_denominator.to_le_bytes());
        digest.update(source.actor_id.as_bytes());
        digest.update(source.signing_key.verifying_key().as_bytes());
        let files = EventJournal::open(directory, uid, &digest.finalize())?;
        Ok(Self {
            files,
            binding: binding.scope.clone(),
            boot_id: binding.boot_id,
            time: demo::SimulationTime {
                run_id: binding.scope.run_id.clone(),
                epoch: binding.run_epoch,
                dt_numerator: binding.dt_numerator,
                dt_denominator: binding.dt_denominator,
                tick: 0,
            },
            source,
        })
    }

    pub(super) fn retain(&mut self, report: &demo::AdapterReport) -> Result<Vec<u8>, MissionError> {
        let time = report.time.as_ref().ok_or(MissionError::ScopeDenied)?;
        if report.gateway_boot_id != self.boot_id.as_bytes()
            || report.report_cursor == 0
            || time.run_id != self.time.run_id
            || time.epoch != self.time.epoch
            || time.dt_numerator != self.time.dt_numerator
            || time.dt_denominator != self.time.dt_denominator
        {
            return Err(MissionError::ScopeDenied);
        }
        let execution =
            Uuid::from_slice(&report.execution_id).map_err(|_| MissionError::InvalidArgument)?;
        if !valid_id(execution) {
            return Err(MissionError::InvalidArgument);
        }
        let name = format!("{execution}-{}.pb", report.report_cursor);
        let payload = report.encode_to_vec();
        if let Some(bytes) = self.files.read(&name)? {
            let event = EventEnvelope::decode(bytes.as_slice())
                .map_err(|_| MissionError::InvalidStoredState)?;
            if event.source_actor_id != self.source.actor_id.as_bytes()
                || event.tenant_id != self.binding.tenant_id
                || event.site_id != self.binding.site_id
                || event.event_type != "engram.swarm.adapter.reported"
                || event.payload.as_ref().is_none_or(|p| p.value != payload)
            {
                return Err(MissionError::IdempotencyConflict);
            }
            return Ok(bytes);
        }
        let now = chrono::Utc::now();
        let recorded = Timestamp {
            seconds: now.timestamp(),
            nanos: i32::try_from(now.timestamp_subsec_nanos()).map_err(io_error)?,
        };
        let observed = report.produced_at.ok_or(MissionError::InvalidArgument)?;
        let envelope = EventEnvelope {
            event_id: Uuid::now_v7().as_bytes().to_vec(),
            tenant_id: self.binding.tenant_id.clone(),
            site_id: self.binding.site_id.clone(),
            source_actor_id: self.source.actor_id.as_bytes().to_vec(),
            observed_at: Some(observed),
            recorded_at: Some(recorded),
            hlc: Some(HybridLogicalClock {
                physical_time_ms: now.timestamp_millis(),
                node_id: self.source.actor_id.as_bytes().to_vec(),
                ..Default::default()
            }),
            event_type: "engram.swarm.adapter.reported".into(),
            schema_version: "swarm-adapter-report-v1".into(),
            payload: Some(Any {
                type_url: "type.googleapis.com/engram.demo.v1.AdapterReport".into(),
                value: payload,
            }),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            privacy_class: PrivacyClass::SiteInternal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..Default::default()
        };
        let signed = sign(envelope, &self.source)?;
        self.files.write(&name, &signed)?;
        Ok(signed)
    }
}

pub(super) fn sign(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    sign_registered(envelope, source, 1)
}
pub(super) fn sign_joint(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    if envelope.schema_version != "swarm-robot-observation-v2" {
        return Err(MissionError::InvalidArgument);
    }
    sign_registered(envelope, source, 2)
}
pub(super) fn sign_manipulation(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    if envelope.schema_version != "swarm-robot-observation-v3" {
        return Err(MissionError::InvalidArgument);
    }
    sign_registered(envelope, source, 3)
}
pub(super) fn sign_construction_manipulation(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    if envelope.schema_version != "swarm-robot-observation-v4" {
        return Err(MissionError::InvalidArgument);
    }
    sign_registered(envelope, source, 4)
}
pub(super) fn sign_service(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    if envelope.schema_version != "swarm-robot-observation-v6" {
        return Err(MissionError::InvalidArgument);
    }
    sign_registered(envelope, source, 6)
}
pub(super) fn sign_carrier(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    if envelope.schema_version != "swarm-robot-observation-v8" {
        return Err(MissionError::InvalidArgument);
    }
    sign_registered(envelope, source, 8)
}
pub(super) fn sign_inspection(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    if envelope.schema_version != "swarm-robot-observation-v7" {
        return Err(MissionError::InvalidArgument);
    }
    sign_registered(envelope, source, 7)
}
pub(super) fn sign_floor_manipulation(
    envelope: EventEnvelope,
    source: &DriverReportSource,
) -> Result<Vec<u8>, MissionError> {
    if envelope.schema_version != "swarm-robot-observation-v5" {
        return Err(MissionError::InvalidArgument);
    }
    sign_registered(envelope, source, 5)
}
fn sign_registered(
    envelope: EventEnvelope,
    source: &DriverReportSource,
    version: u8,
) -> Result<Vec<u8>, MissionError> {
    let mut registry = execution_schema_registrations().to_vec();
    if version == 8 {
        registry.extend(engram_hub::mission::carrier_execution_schema_registrations());
    } else if version == 7 {
        registry.extend(engram_hub::mission::inspection_execution_schema_registrations());
    } else if version == 6 || version == 5 {
        registry.extend(engram_hub::mission::service_execution_schema_registrations());
    } else if version == 4 {
        registry.extend(engram_hub::mission::construction_execution_schema_registrations());
    } else if version == 3 {
        registry.extend(engram_hub::mission::manipulation_execution_schema_registrations());
    } else if version == 2 {
        registry.extend(engram_hub::mission::lift_execution_schema_registrations());
    }
    let admission = SchemaAdmission::new(&registry).map_err(io_error)?;
    let validated = admission.validate(envelope).map_err(io_error)?;
    let signed = signature::sign(
        &validated,
        &SigningKeyRecord::new(&source.signing_key, source.key_validity),
    )
    .map_err(io_error)?
    .wire()
    .to_vec();
    Ok(signed)
}

fn io_error<T>(_: T) -> MissionError {
    MissionError::InvalidStoredState
}

#[cfg(test)]
mod quota_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn native_service_fault_machine_reason_signs_without_changing_unknown() {
        // Original public report from the failed full-v7 owned fixture. The old
        // human-readable exception must remain rejected, never rewritten in place.
        let original = demo::AdapterReport::decode(
            &include_bytes!("../../../../services/hub/fixtures/swarm/full_material/evidence/canonical-service/v7-stand-lost-native-report.pb")[..],
        )
        .unwrap();
        let directory = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("engram-service-fault-report-{}", Uuid::now_v7()));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let binding = GatewayBinding {
            boot_id: Uuid::from_slice(&original.gateway_boot_id).unwrap(),
            scope: demo::Scope {
                tenant_id: Uuid::now_v7().as_bytes().to_vec(),
                site_id: Uuid::now_v7().as_bytes().to_vec(),
                mission_id: Uuid::now_v7().as_bytes().to_vec(),
                run_id: original.time.as_ref().unwrap().run_id.clone(),
                purpose: "swarm-demo".into(),
            },
            run_epoch: 1,
            configuration_sha256: [5; 32],
            dt_numerator: 1,
            dt_denominator: 500,
        };
        let source = DriverReportSource {
            actor_id: Uuid::now_v7(),
            signing_key: ed25519_dalek::SigningKey::from_bytes(&[4; 32]),
            key_validity: engram_core::signature::KeyValidity::new(
                1_700_000_000,
                0,
                2_100_000_000,
                0,
            )
            .unwrap(),
        };
        let mut journal = ReportJournal::open(
            &directory,
            &binding,
            source,
            std::fs::metadata(&directory).unwrap().uid(),
        )
        .unwrap();
        assert!(matches!(
            journal.retain(&original),
            Err(MissionError::InvalidStoredState)
        ));
        assert_eq!(journal.files.names(), &["binding.bin"]);
        // A distinct synthetic report exercises the corrected producer form.
        let mut corrected = original.clone();
        corrected.execution_id = Uuid::now_v7().as_bytes().to_vec();
        corrected.error.as_mut().unwrap().reason =
            "INVALID_BATTERY_SERVICE.SERVICE_STAND_LOST".into();
        let wire = journal.retain(&corrected).unwrap();
        let event = EventEnvelope::decode(wire.as_slice()).unwrap();
        let payload = demo::AdapterReport::decode(event.payload.unwrap().value.as_slice()).unwrap();
        assert_eq!(payload, corrected);
        assert_eq!(payload.phase, demo::AdapterPhase::Unknown as i32);
        assert_eq!(journal.retain(&corrected).unwrap(), wire);
        assert_eq!(
            original.error.unwrap().reason,
            "INVALID_BATTERY_SERVICE: SERVICE_STAND_LOST"
        );
        drop(journal);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn full_v6_retains_more_than_legacy_quota_and_reopens_originals() {
        let directory = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("engram-full-quota-{}", Uuid::now_v7()));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let uid = std::fs::metadata(&directory).unwrap().uid();
        let mut journal =
            EventJournal::open_full_v6(&directory, uid, b"exact-full-binding").unwrap();
        for n in 0_u32..4096 {
            journal
                .write(&format!("original-{n}.pb"), &n.to_le_bytes())
                .unwrap();
        }
        drop(journal);
        let journal = EventJournal::open_full_v6(&directory, uid, b"exact-full-binding").unwrap();
        assert_eq!(
            journal.read("original-4095.pb").unwrap(),
            Some(4095_u32.to_le_bytes().to_vec())
        );
        drop(journal);
        assert!(EventJournal::open(&directory, uid, b"exact-full-binding").is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn small_full_v6_and_legacy_journals_cannot_change_quota_domain() {
        let directory = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("engram-quota-domain-{}", Uuid::now_v7()));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        let uid = std::fs::metadata(&directory).unwrap().uid();
        drop(EventJournal::open_full_v6(&directory, uid, b"scope").unwrap());
        assert!(matches!(
            EventJournal::open(&directory, uid, b"scope"),
            Err(MissionError::ScopeDenied)
        ));
        std::fs::remove_dir_all(&directory).unwrap();
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        drop(EventJournal::open(&directory, uid, b"scope").unwrap());
        assert!(matches!(
            EventJournal::open_full_v6(&directory, uid, b"scope"),
            Err(MissionError::ScopeDenied)
        ));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
