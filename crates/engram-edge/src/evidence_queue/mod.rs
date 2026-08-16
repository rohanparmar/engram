#[cfg(test)]
mod tests {
    use super::*;
    use engram_ledger::EdgeLedger;
    use rusqlite::Connection;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMPORARY_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new() -> io::Result<Self> {
            for _ in 0..1_000 {
                let sequence = NEXT_TEMPORARY_DIRECTORY.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "engram-evidence-queue-test-{}-{sequence}",
                    std::process::id()
                ));
                match std::fs::create_dir(&path) {
                    Ok(()) => return Ok(Self { path }),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
            }
            Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "could not allocate a unique test directory",
            ))
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn uuid_v7(id: u8) -> [u8; 16] {
        let mut bytes = [id; 16];
        bytes[6] = 0x70 | (id & 0x0f);
        bytes[8] = 0x80 | (id & 0x3f);
        bytes
    }

    fn identity(id: u8, size: u64) -> EvidenceIdentity {
        EvidenceIdentity::new(uuid_v7(id), [id.wrapping_add(32); 32], size)
    }

    fn manifest(id: u8, size: u64) -> engram_core::proto::EvidenceManifestEntry {
        let mut entry = engram_core::proto::EvidenceManifestEntry {
            evidence_id: uuid_v7(id).to_vec(),
            site_id: uuid_v7(id.wrapping_add(64)).to_vec(),
            kind: 1,
            mime_type: "application/mcap".to_owned(),
            byte_size: size,
            sha256: vec![id.wrapping_add(32); 32],
            encrypted: false,
            key_reference: Vec::new(),
            retention_class: 2,
            privacy_class: 2,
            source_actor_id: uuid_v7(id.wrapping_add(96)).to_vec(),
            ..Default::default()
        };
        let created_at = entry.created_at.get_or_insert_default();
        created_at.seconds = 1_700_000_000 + i64::from(id);
        created_at.nanos = 123_456_789;
        entry
    }

    fn descriptor(id: u8, size: u64) -> EvidenceDescriptor {
        EvidenceDescriptor::try_from_local_manifest(
            manifest(id, size),
            format!("capture/{id:02x}.mcap"),
        )
        .expect("valid local evidence descriptor")
    }

    #[test]
    fn local_descriptor_round_trips_every_manifest_field() {
        let manifest = manifest(0x31, 4_096);
        let descriptor = EvidenceDescriptor::try_from_local_manifest(
            manifest.clone(),
            "capture/front.mcap".to_owned(),
        )
        .expect("complete unencrypted local descriptor is valid");

        assert_eq!(descriptor.manifest_entry(), manifest);
        assert_eq!(descriptor.local_locator(), "capture/front.mcap");
    }

    #[test]
    fn local_descriptor_rejects_non_v7_ids_and_noncanonical_mime_types() {
        for field in 0..3 {
            let mut entry = manifest(0x32, 4_096);
            match field {
                0 => entry.evidence_id = vec![0x32; 16],
                1 => entry.site_id = vec![0x33; 16],
                2 => entry.source_actor_id = vec![0x34; 16],
                _ => unreachable!(),
            }
            assert_eq!(
                EvidenceDescriptor::try_from_local_manifest(entry, "capture/front.mcap".to_owned()),
                Err(EvidenceQueueError::InvalidDescriptor)
            );
        }

        for mime_type in [
            "Application/MCAP".to_owned(),
            "application/mcap;profile=test".to_owned(),
            format!("application/{}", "x".repeat(244)),
        ] {
            let mut entry = manifest(0x33, 4_096);
            entry.mime_type = mime_type;
            assert_eq!(
                EvidenceDescriptor::try_from_local_manifest(entry, "capture/front.mcap".to_owned()),
                Err(EvidenceQueueError::InvalidDescriptor)
            );
        }

        let mut encrypted = manifest(0x34, 4_096);
        encrypted.encrypted = true;
        encrypted.key_reference = vec![0x44];
        assert_eq!(
            EvidenceDescriptor::try_from_local_manifest(encrypted, "capture/front.mcap".to_owned()),
            Err(EvidenceQueueError::InvalidDescriptor)
        );
        let mut unexpected_key = manifest(0x35, 4_096);
        unexpected_key.key_reference = vec![0x45];
        assert_eq!(
            EvidenceDescriptor::try_from_local_manifest(
                unexpected_key,
                "capture/front.mcap".to_owned()
            ),
            Err(EvidenceQueueError::InvalidDescriptor)
        );
    }

    #[test]
    fn complete_manifest_persists_while_production_admission_stays_closed() {
        let (_directory, path, mut queue) = open_shared_queue();
        let manifest = manifest(0x36, 2_048);
        let descriptor = EvidenceDescriptor::try_from_local_manifest(
            manifest.clone(),
            "capture/rear.mcap".to_owned(),
        )
        .unwrap();
        assert_eq!(
            queue.enqueue(descriptor.clone()),
            Err(EvidenceQueueError::EvidenceAdmissionContractUnavailable)
        );
        queue.enqueue_local_candidate(descriptor).unwrap();
        drop(queue);

        let reopened = EvidenceQueue::open(path).unwrap();
        let candidate = reopened.next_eligible(2_048).unwrap().unwrap();
        assert_eq!(candidate.descriptor().manifest_entry(), manifest);
        assert_eq!(candidate.descriptor().local_locator(), "capture/rear.mcap");
    }

    #[test]
    fn usage_fails_closed_at_runtime_observation_ceiling() {
        let (_directory, path, queue) = open_shared_queue();
        let mut connection = Connection::open(path).expect("queue fixture connection");
        let insert_row = |transaction: &rusqlite::Transaction<'_>, index: usize| {
            let mut evidence_id = [0_u8; 16];
            evidence_id[..8]
                .copy_from_slice(&u64::try_from(index).expect("test index fits").to_be_bytes());
            transaction
                .execute(
                    "INSERT INTO edge_evidence_queue_items_v1 (
                        evidence_id, site_id, kind, local_locator, mime_type, sha256,
                        byte_size, created_at_seconds, created_at_nanos, encrypted,
                        key_reference, privacy_class, retention_class, source_actor_id, scope
                     ) VALUES (?1, ?2, 1, ?3, 'application/mcap', ?4, ?5, 1700000000, 0,
                               0, X'', 2, 2, ?6, 'LOCAL_DEVELOPMENT_ONLY')",
                    rusqlite::params![
                        evidence_id,
                        [0x22_u8; 16],
                        format!("capture/{index}.mcap"),
                        [0x33_u8; 32],
                        "00000000000000000001",
                        [0x44_u8; 16],
                    ],
                )
                .expect("bounded queue fixture row");
        };
        let transaction = connection.transaction().expect("queue fixture transaction");
        for index in 0..MAX_RUNTIME_OBSERVATION_ITEMS {
            insert_row(&transaction, index);
        }
        transaction.commit().expect("queue fixture commit");

        let maximum = u64::try_from(MAX_RUNTIME_OBSERVATION_ITEMS).expect("test limit fits");
        assert_eq!(
            queue.usage(),
            Ok(EvidenceQueueUsage {
                unresolved_evidence: maximum,
                unresolved_bytes: maximum,
            })
        );

        let transaction = connection
            .transaction()
            .expect("queue sentinel transaction");
        insert_row(&transaction, MAX_RUNTIME_OBSERVATION_ITEMS);
        transaction.commit().expect("queue sentinel commit");

        assert_eq!(queue.usage(), Err(EvidenceQueueError::UsageLimitExceeded));
    }

    fn upload_attempt(id: u8, evidence: EvidenceIdentity) -> UploadAttempt {
        let descriptor_id = evidence.evidence_id()[0];
        let ticket_id = uuid_v7(id.wrapping_add(1));
        let upload_origin = "http://127.0.0.1:4000";
        UploadAttempt::new(
            evidence,
            uuid_v7(0xA1),
            uuid_v7(descriptor_id.wrapping_add(64)),
            uuid_v7(0xA2),
            uuid_v7(0xA3),
            uuid_v7(0xA4),
            [0xA5; 32],
            upload_origin.to_owned(),
            ticket_id,
            format!(
                "{upload_origin}/v1/sync/evidence-uploads/{}",
                Uuid::from_bytes(ticket_id)
            ),
            2_000_000_000,
            0,
            uuid_v7(id.wrapping_add(2)),
            uuid_v7(id.wrapping_add(3)),
        )
    }

    fn record_upload(
        queue: &mut EvidenceQueue,
        id: u8,
        evidence: EvidenceIdentity,
    ) -> Result<TransitionOutcome, EvidenceQueueError> {
        let attempt = upload_attempt(id, evidence);
        queue.record_local_development_upload_attempt(attempt.clone())?;
        queue.record_local_development_upload_completion(UploadReceipt::from_attempt(
            [id; 16], &attempt,
        ))
    }

    fn hub_receipt(id: u8, evidence: EvidenceIdentity) -> HubDurableEvidenceReceipt {
        HubDurableEvidenceReceipt::local_development_only([id; 16], evidence)
    }

    fn retention(
        id: u8,
        policy_byte: u8,
        policy_epoch: u64,
        disposition: RetentionDisposition,
    ) -> RetentionDecision {
        RetentionDecision::local_development_only(
            [id; 16],
            [policy_byte; 32],
            policy_epoch,
            disposition,
            &LocalDevelopmentProof::for_tests(),
        )
    }

    fn open_shared_queue() -> (TempDir, std::path::PathBuf, EvidenceQueue) {
        let directory = TempDir::new().expect("temporary directory");
        let path = directory.path().join("edge.sqlite3");
        drop(EdgeLedger::open(&path).expect("edge ledger initializes shared SQLite"));
        let queue = EvidenceQueue::open(&path).expect("evidence queue opens shared SQLite");
        (directory, path, queue)
    }

    #[test]
    fn lifecycle_is_durable_and_upload_does_not_imply_hub_acknowledgement() {
        let (_directory, path, mut queue) = open_shared_queue();
        let proof = LocalDevelopmentProof::for_tests();
        let evidence = identity(1, 4_096);
        let queued = queue
            .enqueue_local_candidate(descriptor(1, 4_096))
            .expect("evidence becomes durable");
        assert!(matches!(queued, EnqueueOutcome::Durable(_)));

        let upload_outcome =
            record_upload(&mut queue, 2, evidence).expect("upload receipt is recorded");
        let uploaded = upload_outcome.state();
        assert!(uploaded.durable());
        assert!(uploaded.uploaded());
        assert!(!uploaded.acknowledged());
        assert!(!uploaded.reclaimable());

        assert_eq!(
            queue.acknowledge_hub_durable(evidence),
            Err(EvidenceQueueError::HubAcknowledgementContractUnavailable)
        );
        let acknowledgement_outcome = queue
            .record_local_development_hub_durability(hub_receipt(3, evidence))
            .expect("local-only acknowledgement mechanics are recorded");
        let acknowledged = acknowledgement_outcome.state();
        assert!(acknowledged.uploaded());
        assert_eq!(
            acknowledged.acknowledgement_scope(),
            Some(MilestoneScope::LocalDevelopmentOnly)
        );
        assert!(!acknowledged.reclaimable());

        assert_eq!(
            queue.record_retention_decision(evidence),
            Err(EvidenceQueueError::RetentionContractUnavailable)
        );
        queue
            .record_local_development_retention_decision(
                evidence,
                retention(
                    4,
                    0x44,
                    7,
                    RetentionDisposition::AllowReclaimAfterHubDurability,
                ),
                &proof,
            )
            .expect("explicit retention decision is durable");
        let local_state = queue.state(evidence).unwrap();
        assert!(!local_state.reclaimable());
        assert!(local_state.local_development_reclaimable());
        drop(queue);

        let reopened = EvidenceQueue::open(path).expect("queue reopens");
        let state = reopened.state(evidence).expect("state is durable");
        assert!(state.durable());
        assert!(state.uploaded());
        assert_eq!(
            state.acknowledgement_scope(),
            Some(MilestoneScope::LocalDevelopmentOnly)
        );
        assert!(!state.reclaimable());
        assert!(state.local_development_reclaimable());
        assert_eq!(state.identity(), evidence);
    }

    #[test]
    fn exact_item_receipts_and_immutable_identity_are_enforced() {
        let (_directory, _path, mut queue) = open_shared_queue();
        let evidence = identity(5, 512);
        queue.enqueue_local_candidate(descriptor(5, 512)).unwrap();

        let acknowledgement_outcome = queue
            .record_local_development_hub_durability(hub_receipt(6, evidence))
            .unwrap();
        let acknowledged_first = acknowledgement_outcome.state();
        assert!(!acknowledged_first.uploaded());
        assert_eq!(
            acknowledged_first.acknowledgement_scope(),
            Some(MilestoneScope::LocalDevelopmentOnly)
        );
        assert!(matches!(
            queue
                .record_local_development_hub_durability(hub_receipt(6, evidence))
                .unwrap(),
            TransitionOutcome::AlreadyApplied(_)
        ));
        assert_eq!(
            queue.record_local_development_hub_durability(hub_receipt(9, evidence)),
            Err(EvidenceQueueError::ReceiptConflict)
        );
        assert_eq!(
            record_upload(&mut queue, 7, identity(5, 513)),
            Err(EvidenceQueueError::IdentityConflict)
        );
        record_upload(&mut queue, 7, evidence).unwrap();
        assert!(matches!(
            record_upload(&mut queue, 7, evidence).unwrap(),
            TransitionOutcome::AlreadyApplied(_)
        ));
        assert_eq!(
            record_upload(&mut queue, 8, evidence),
            Err(EvidenceQueueError::ReceiptConflict)
        );
        assert_eq!(
            queue.enqueue_local_candidate(descriptor(5, 513)),
            Err(EvidenceQueueError::IdentityConflict)
        );
    }

    #[test]
    fn latest_policy_bound_retention_decision_controls_reclaimability_without_loss() {
        let (_directory, _path, mut queue) = open_shared_queue();
        let proof = LocalDevelopmentProof::for_tests();
        let evidence = identity(9, 8_192);
        queue.enqueue_local_candidate(descriptor(9, 8_192)).unwrap();
        record_upload(&mut queue, 10, evidence).unwrap();
        queue
            .record_local_development_hub_durability(hub_receipt(11, evidence))
            .unwrap();

        let allow = retention(
            12,
            0x51,
            10,
            RetentionDisposition::AllowReclaimAfterHubDurability,
        );
        queue
            .record_local_development_retention_decision(evidence, allow, &proof)
            .unwrap();
        assert!(queue
            .state(evidence)
            .unwrap()
            .local_development_reclaimable());

        let retain = retention(13, 0x52, 11, RetentionDisposition::Retain);
        queue
            .record_local_development_retention_decision(evidence, retain, &proof)
            .unwrap();
        queue
            .connection
            .execute(
                "INSERT INTO edge_evidence_retention_decisions_v1 (
                    decision_id, evidence_id, policy_sha256, policy_epoch,
                    disposition, scope
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    [24_u8; 16],
                    evidence.evidence_id(),
                    [0x50_u8; 32],
                    encode_u64(9),
                    disposition_text(RetentionDisposition::AllowReclaimAfterHubDurability),
                    LOCAL_SCOPE,
                ],
            )
            .expect("late historical policy fact remains append-only");
        let revoked = queue.state(evidence).unwrap();
        assert!(!revoked.reclaimable());
        assert_eq!(revoked.retention_decision(), Some(retain));
        assert_eq!(queue.retention_decision_count(evidence).unwrap(), 3);
        assert_eq!(
            queue.record_local_development_retention_decision(evidence, allow, &proof),
            Err(EvidenceQueueError::StaleRetentionDecision)
        );
    }

    #[test]
    fn scheduler_candidate_is_fifo_bounded_until_hub_durability() {
        let (_directory, _path, mut queue) = open_shared_queue();
        let first_small = identity(15, 500);
        let second_small = identity(16, 400);
        queue
            .enqueue_local_candidate(descriptor(14, 50_000))
            .unwrap();
        queue.enqueue_local_candidate(descriptor(15, 500)).unwrap();
        queue.enqueue_local_candidate(descriptor(16, 400)).unwrap();

        assert_eq!(
            queue.next_eligible(499).unwrap().unwrap().identity(),
            second_small
        );
        assert_eq!(
            queue.next_eligible(500).unwrap().unwrap().identity(),
            first_small
        );
        record_upload(&mut queue, 17, first_small).unwrap();
        assert_eq!(
            queue.next_eligible(500).unwrap().unwrap().identity(),
            first_small
        );
        queue
            .record_local_development_hub_durability(hub_receipt(18, first_small))
            .unwrap();
        assert_eq!(
            queue.next_eligible(500).unwrap().unwrap().identity(),
            second_small
        );
        assert_eq!(queue.next_eligible(0).unwrap(), None);
    }

    #[test]
    fn expired_upload_attempt_is_superseded_by_one_append_only_ticket() {
        let (_directory, _path, mut queue) = open_shared_queue();
        let evidence = identity(25, 512);
        queue.enqueue_local_candidate(descriptor(25, 512)).unwrap();
        let expired = upload_attempt(26, evidence);
        queue
            .connection
            .execute(
                "INSERT INTO edge_evidence_upload_attempts_v1 (
                    evidence_id, tenant_id, site_id, robot_id, robot_boot_id,
                    peer_id, capability_sha256, upload_origin,
                    ticket_id, upload_uri, expires_at_seconds, expires_at_nanos,
                    completion_message_id, completion_trace_id, scope
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, 0, ?11, ?12,
                    'LOCAL_DEVELOPMENT_ONLY'
                 )",
                params![
                    evidence.evidence_id(),
                    expired.pending.tenant_id,
                    expired.pending.site_id,
                    expired.pending.robot_id,
                    expired.pending.robot_boot_id,
                    expired.pending.peer_id,
                    expired.pending.capability_sha256,
                    &expired.pending.upload_origin,
                    expired.pending.ticket_id,
                    &expired.pending.upload_uri,
                    expired.pending.message_id,
                    expired.pending.trace_id,
                ],
            )
            .unwrap();

        let replacement = upload_attempt(30, evidence);
        queue
            .record_local_development_upload_attempt(replacement.clone())
            .unwrap();
        let candidate = queue.next_eligible(512).unwrap().unwrap();
        assert_eq!(candidate.pending_attempt(), Some(replacement.pending()));
        assert_eq!(
            queue
                .connection
                .query_row(
                    "SELECT count(*) FROM edge_evidence_upload_attempts_v1
                     WHERE evidence_id = ?1",
                    [evidence.evidence_id()],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap(),
            2
        );
    }

    #[test]
    fn disk_pressure_reclaims_only_eligible_evidence_or_explicitly_degrades() {
        let (_directory, _path, mut queue) = open_shared_queue();
        let proof = LocalDevelopmentProof::for_tests();
        let evidence = identity(18, 1_024);
        queue
            .enqueue_local_candidate(descriptor(18, 1_024))
            .unwrap();
        let pressure = DiskPressurePolicy::new(
            DiskPressureLevel::Critical,
            2_048,
            CaptureDegradation::MetadataOnly,
        );

        assert_eq!(
            queue.disk_pressure_decision(pressure),
            DiskPressureDecision::Degrade {
                level: DiskPressureLevel::Critical,
                action: CaptureDegradation::MetadataOnly,
            }
        );
        record_upload(&mut queue, 19, evidence).unwrap();
        queue
            .record_local_development_hub_durability(hub_receipt(20, evidence))
            .unwrap();
        let allow = retention(
            21,
            0x61,
            1,
            RetentionDisposition::AllowReclaimAfterHubDurability,
        );
        queue
            .record_local_development_retention_decision(evidence, allow, &proof)
            .unwrap();
        assert_eq!(
            queue.disk_pressure_decision(pressure),
            DiskPressureDecision::Degrade {
                level: DiskPressureLevel::Critical,
                action: CaptureDegradation::MetadataOnly,
            }
        );
        assert_eq!(
            queue
                .local_development_disk_pressure_decision(pressure, &proof)
                .unwrap(),
            LocalDevelopmentDiskPressureDecision::Reclaim(ReclaimCandidate::new(evidence, allow))
        );

        let retain = retention(22, 0x62, 2, RetentionDisposition::Retain);
        queue
            .record_local_development_retention_decision(evidence, retain, &proof)
            .unwrap();
        assert!(matches!(
            queue
                .local_development_disk_pressure_decision(pressure, &proof)
                .unwrap(),
            LocalDevelopmentDiskPressureDecision::Degrade { .. }
        ));
        assert_eq!(
            queue.state(evidence).unwrap().acknowledgement_scope(),
            Some(MilestoneScope::LocalDevelopmentOnly)
        );
    }

    #[test]
    fn queue_schema_is_idempotent_and_does_not_change_edge_ledger_marker() {
        let (_directory, path, queue) = open_shared_queue();
        drop(queue);
        let connection = Connection::open(&path).unwrap();
        let before: Vec<(i64, String)> = connection
            .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        drop(connection);

        drop(EvidenceQueue::open(&path).expect("idempotent queue schema open"));
        let connection = Connection::open(path).unwrap();
        let after: Vec<(i64, String)> = connection
            .prepare("SELECT version, migration_id FROM edge_schema_migrations ORDER BY version")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(after, before);
    }

    #[test]
    fn open_rejects_same_name_no_op_triggers() {
        let (_directory, path, queue) = open_shared_queue();
        drop(queue);
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "DROP TRIGGER edge_evidence_queue_no_delete_v1;
                 CREATE TRIGGER edge_evidence_queue_no_delete_v1
                 BEFORE DELETE ON edge_evidence_queue_items_v1
                 BEGIN
                     SELECT 1;
                 END;",
            )
            .unwrap();
        drop(connection);

        assert!(matches!(
            EvidenceQueue::open(path),
            Err(EvidenceQueueError::SchemaIncompatible)
        ));
    }

    #[test]
    fn descriptor_rejects_out_of_contract_classifications_sizes_and_locators() {
        for (kind, privacy, retention_class) in [
            (0, 2, 2),
            (12, 2, 2),
            (1, 0, 2),
            (1, 7, 2),
            (1, 2, 0),
            (1, 2, 8),
        ] {
            let mut manifest = manifest(23, 1);
            manifest.kind = kind;
            manifest.privacy_class = privacy;
            manifest.retention_class = retention_class;
            assert_eq!(
                EvidenceDescriptor::try_from_local_manifest(manifest, "capture/17.mcap".to_owned()),
                Err(EvidenceQueueError::InvalidDescriptor)
            );
        }
        for (size, locator) in [
            (0, "capture/17.mcap"),
            (1, "/capture/17.mcap"),
            (1, "capture/../17.mcap"),
            (1, "capture\\17.mcap"),
        ] {
            let manifest = manifest(23, size);
            assert_eq!(
                EvidenceDescriptor::try_from_local_manifest(manifest, locator.to_owned()),
                Err(EvidenceQueueError::InvalidDescriptor)
            );
        }
    }

    #[test]
    fn evidence_state_debug_redacts_milestone_receipt_identifiers() {
        let (_directory, _path, mut queue) = open_shared_queue();
        let evidence = identity(24, 256);
        queue.enqueue_local_candidate(descriptor(24, 256)).unwrap();
        record_upload(&mut queue, 0xDE, evidence).unwrap();
        queue
            .record_local_development_hub_durability(hub_receipt(0xAD, evidence))
            .unwrap();

        let diagnostic = format!("{:?}", queue.state(evidence).unwrap());
        assert!(diagnostic.contains("uploaded: true"));
        assert!(diagnostic.contains("acknowledged: true"));
        assert!(!diagnostic.contains("222, 222"));
        assert!(!diagnostic.contains("173, 173"));
    }
}
// Durable local-development evidence queue mechanics.
//
// The accepted Evidence writer, Hub durability acknowledgement, and retention
// authority contracts do not exist yet. Production entry points therefore
// fail closed. Module-local tests exercise the persisted milestone mechanics
// with an unconstructible-outside-tests `LOCAL_DEVELOPMENT_ONLY` proof.

use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::net::IpAddr;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::http::Uri;
use rusqlite::{params, Connection, ErrorCode, OpenFlags, OptionalExtension};
use uuid::{Uuid, Variant};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const LOCAL_SCOPE: &str = "LOCAL_DEVELOPMENT_ONLY";
const MIGRATION_V4_ID: &str = "engram.edge-evidence-sync-descriptor/0004-local-candidate";
const MIGRATION_V5_ID: &str = "engram.edge-evidence-upload-attempts/0005-local-candidate";
const MAX_LOCAL_LOCATOR_BYTES: usize = 1_024;
const MAX_MIME_TYPE_BYTES: usize = 255;
const MAX_RUNTIME_OBSERVATION_ITEMS: usize = 16_384;
const TIMESTAMP_MIN_SECONDS: i64 = -62_135_596_800;
const TIMESTAMP_MAX_SECONDS: i64 = 253_402_300_799;

/// Immutable content identity shared by queue milestones and receipts.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct EvidenceIdentity {
    evidence_id: [u8; 16],
    sha256: [u8; 32],
    byte_size: u64,
}

impl EvidenceIdentity {
    /// Creates a typed Evidence identity from already-validated fixed-width facts.
    #[must_use]
    pub const fn new(evidence_id: [u8; 16], sha256: [u8; 32], byte_size: u64) -> Self {
        Self {
            evidence_id,
            sha256,
            byte_size,
        }
    }

    /// Exact Evidence identifier bytes.
    #[must_use]
    pub const fn evidence_id(self) -> [u8; 16] {
        self.evidence_id
    }

    /// Exact content digest.
    #[must_use]
    pub const fn sha256(self) -> [u8; 32] {
        self.sha256
    }

    /// Exact payload size in bytes.
    #[must_use]
    pub const fn byte_size(self) -> u64 {
        self.byte_size
    }
}

impl Debug for EvidenceIdentity {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceIdentity")
            .field("evidence_id", &"<redacted>")
            .field("sha256", &"<redacted>")
            .field("byte_size", &self.byte_size)
            .finish()
    }
}

/// Candidate descriptor facts persisted without claiming accepted admission.
#[derive(Clone, Eq, PartialEq)]
pub struct EvidenceDescriptor {
    identity: EvidenceIdentity,
    site_id: [u8; 16],
    kind: i32,
    local_locator: String,
    mime_type: String,
    created_at_seconds: i64,
    created_at_nanos: i32,
    encrypted: bool,
    key_reference: Vec<u8>,
    privacy_class: i32,
    retention_class: i32,
    source_actor_id: [u8; 16],
}

impl EvidenceDescriptor {
    /// Validates a complete, portable, traversal-safe local descriptor.
    ///
    /// This validates shape only. It does not admit Evidence or authorize its
    /// retention, upload, acknowledgement, or deletion.
    ///
    /// # Errors
    ///
    /// Returns [`EvidenceQueueError::InvalidDescriptor`] for incomplete or
    /// encrypted descriptors, unspecified classifications, invalid timestamps,
    /// or a non-canonical local locator.
    pub fn try_from_local_manifest(
        entry: engram_core::proto::EvidenceManifestEntry,
        local_locator: String,
    ) -> Result<Self, EvidenceQueueError> {
        let evidence_id = entry
            .evidence_id
            .as_slice()
            .try_into()
            .map_err(|_| EvidenceQueueError::InvalidDescriptor)?;
        let site_id = entry
            .site_id
            .as_slice()
            .try_into()
            .map_err(|_| EvidenceQueueError::InvalidDescriptor)?;
        let sha256 = entry
            .sha256
            .as_slice()
            .try_into()
            .map_err(|_| EvidenceQueueError::InvalidDescriptor)?;
        let source_actor_id = entry
            .source_actor_id
            .as_slice()
            .try_into()
            .map_err(|_| EvidenceQueueError::InvalidDescriptor)?;
        let created_at = entry
            .created_at
            .as_ref()
            .ok_or(EvidenceQueueError::InvalidDescriptor)?;
        let created_at_seconds = created_at.seconds;
        let created_at_nanos = created_at.nanos;
        if !(1..=11).contains(&entry.kind)
            || !(1..=6).contains(&entry.privacy_class)
            || !(1..=7).contains(&entry.retention_class)
            || entry.byte_size == 0
            || !valid_local_locator(&local_locator)
            || !valid_uuid_v7(evidence_id)
            || !valid_uuid_v7(site_id)
            || !valid_uuid_v7(source_actor_id)
            || !valid_canonical_mime_type(&entry.mime_type)
            || !(TIMESTAMP_MIN_SECONDS..=TIMESTAMP_MAX_SECONDS).contains(&created_at_seconds)
            || !(0..=999_999_999).contains(&created_at_nanos)
            || entry.encrypted
            || !entry.key_reference.is_empty()
        {
            return Err(EvidenceQueueError::InvalidDescriptor);
        }
        Ok(Self {
            identity: EvidenceIdentity::new(evidence_id, sha256, entry.byte_size),
            site_id,
            kind: entry.kind,
            local_locator,
            mime_type: entry.mime_type,
            created_at_seconds,
            created_at_nanos,
            encrypted: entry.encrypted,
            key_reference: entry.key_reference,
            privacy_class: entry.privacy_class,
            retention_class: entry.retention_class,
            source_actor_id,
        })
    }

    /// Projects the exact immutable descriptor advertised on the sync stream.
    #[must_use]
    pub fn manifest_entry(&self) -> engram_core::proto::EvidenceManifestEntry {
        let mut entry = engram_core::proto::EvidenceManifestEntry {
            evidence_id: self.identity.evidence_id.to_vec(),
            site_id: self.site_id.to_vec(),
            kind: self.kind,
            mime_type: self.mime_type.clone(),
            byte_size: self.identity.byte_size,
            sha256: self.identity.sha256.to_vec(),
            encrypted: self.encrypted,
            key_reference: self.key_reference.clone(),
            retention_class: self.retention_class,
            privacy_class: self.privacy_class,
            source_actor_id: self.source_actor_id.to_vec(),
            ..Default::default()
        };
        let created_at = entry.created_at.get_or_insert_default();
        created_at.seconds = self.created_at_seconds;
        created_at.nanos = self.created_at_nanos;
        entry
    }

    /// Immutable identity bound by this descriptor.
    #[must_use]
    pub const fn identity(&self) -> EvidenceIdentity {
        self.identity
    }

    /// Site identifier associated with this local candidate.
    #[must_use]
    pub const fn site_id(&self) -> [u8; 16] {
        self.site_id
    }

    /// Evidence kind enum value from the canonical protobuf contract.
    #[must_use]
    pub const fn kind(&self) -> i32 {
        self.kind
    }

    /// Traversal-safe locator relative to the configured Evidence root.
    #[must_use]
    pub fn local_locator(&self) -> &str {
        &self.local_locator
    }

    /// Privacy class enum value from the canonical protobuf contract.
    #[must_use]
    pub const fn privacy_class(&self) -> i32 {
        self.privacy_class
    }

    /// Retention class enum value from the canonical protobuf contract.
    #[must_use]
    pub const fn retention_class(&self) -> i32 {
        self.retention_class
    }
}

impl Debug for EvidenceDescriptor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceDescriptor")
            .field("identity", &self.identity)
            .field("site_id", &"<redacted>")
            .field("kind", &self.kind)
            .field("local_locator", &"<redacted>")
            .field("mime_type", &self.mime_type)
            .field("created_at_seconds", &self.created_at_seconds)
            .field("created_at_nanos", &self.created_at_nanos)
            .field("encrypted", &self.encrypted)
            .field("key_reference", &"<redacted>")
            .field("privacy_class", &self.privacy_class)
            .field("retention_class", &self.retention_class)
            .field("source_actor_id", &"<redacted>")
            .finish()
    }
}

/// Durable intent to use one exact Hub ticket and completion identity.
#[derive(Clone, Eq, PartialEq)]
pub(crate) struct UploadAttempt {
    identity: EvidenceIdentity,
    pending: PendingUploadAttempt,
}

impl UploadAttempt {
    /// Binds a private loopback upload capability to one immutable Evidence item.
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "the attempt snapshot keeps every already-validated Scope and ticket field explicit"
    )]
    pub(crate) fn new(
        identity: EvidenceIdentity,
        tenant_id: [u8; 16],
        site_id: [u8; 16],
        robot_id: [u8; 16],
        robot_boot_id: [u8; 16],
        peer_id: [u8; 16],
        capability_sha256: [u8; 32],
        upload_origin: String,
        ticket_id: [u8; 16],
        upload_uri: String,
        expires_at_seconds: i64,
        expires_at_nanos: u32,
        message_id: [u8; 16],
        trace_id: [u8; 16],
    ) -> Self {
        Self {
            identity,
            pending: PendingUploadAttempt {
                tenant_id,
                site_id,
                robot_id,
                robot_boot_id,
                peer_id,
                capability_sha256,
                upload_origin,
                ticket_id,
                upload_uri,
                expires_at_seconds,
                expires_at_nanos,
                message_id,
                trace_id,
            },
        }
    }

    pub(crate) const fn pending(&self) -> &PendingUploadAttempt {
        &self.pending
    }
}

impl Debug for UploadAttempt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("UploadAttempt")
            .field("identity", &self.identity)
            .field("pending", &self.pending)
            .finish()
    }
}

/// Exact completion receipt for payload upload only.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct UploadReceipt {
    receipt_id: [u8; 16],
    identity: EvidenceIdentity,
    pending_completion: PendingUploadCompletion,
}

impl UploadReceipt {
    /// Binds an uploader-owned completion receipt to exact immutable Evidence.
    #[must_use]
    pub(crate) fn from_attempt(receipt_id: [u8; 16], attempt: &UploadAttempt) -> Self {
        Self {
            receipt_id,
            identity: attempt.identity,
            pending_completion: attempt.pending.completion(),
        }
    }
}

impl Debug for UploadReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("UploadReceipt")
            .field("receipt_id", &"<redacted>")
            .field("identity", &self.identity)
            .field("pending_completion", &self.pending_completion)
            .finish()
    }
}

/// Minimal identity needed to replay the exact post-upload completion.
#[allow(
    clippy::struct_field_names,
    reason = "the persisted protocol identities use their canonical names"
)]
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct PendingUploadCompletion {
    ticket_id: [u8; 16],
    message_id: [u8; 16],
    trace_id: [u8; 16],
}

impl PendingUploadCompletion {
    pub(crate) const fn ticket_id(self) -> [u8; 16] {
        self.ticket_id
    }

    pub(crate) const fn message_id(self) -> [u8; 16] {
        self.message_id
    }

    pub(crate) const fn trace_id(self) -> [u8; 16] {
        self.trace_id
    }
}

impl Debug for PendingUploadCompletion {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PendingUploadCompletion")
            .field("ticket_id", &"<redacted>")
            .field("message_id", &"<redacted>")
            .field("trace_id", &"<redacted>")
            .finish_non_exhaustive()
    }
}

/// Exact private ticket metadata required to retry one ambiguous HTTP PUT.
#[derive(Clone, Eq, PartialEq)]
pub(crate) struct PendingUploadAttempt {
    tenant_id: [u8; 16],
    site_id: [u8; 16],
    robot_id: [u8; 16],
    robot_boot_id: [u8; 16],
    peer_id: [u8; 16],
    capability_sha256: [u8; 32],
    upload_origin: String,
    ticket_id: [u8; 16],
    upload_uri: String,
    expires_at_seconds: i64,
    expires_at_nanos: u32,
    message_id: [u8; 16],
    trace_id: [u8; 16],
}

impl PendingUploadAttempt {
    #[allow(
        clippy::too_many_arguments,
        reason = "the fail-closed replay check keeps every security binding explicit"
    )]
    pub(crate) fn matches_binding(
        &self,
        tenant_id: [u8; 16],
        site_id: [u8; 16],
        robot_id: [u8; 16],
        robot_boot_id: [u8; 16],
        peer_id: [u8; 16],
        capability_sha256: [u8; 32],
        upload_origin: &str,
    ) -> bool {
        self.tenant_id == tenant_id
            && self.site_id == site_id
            && self.robot_id == robot_id
            && self.robot_boot_id == robot_boot_id
            && self.peer_id == peer_id
            && self.capability_sha256 == capability_sha256
            && self.upload_origin == upload_origin
    }

    pub(crate) const fn ticket_id(&self) -> [u8; 16] {
        self.ticket_id
    }

    pub(crate) fn upload_uri(&self) -> &str {
        &self.upload_uri
    }

    pub(crate) const fn expires_at_seconds(&self) -> i64 {
        self.expires_at_seconds
    }

    pub(crate) const fn expires_at_nanos(&self) -> u32 {
        self.expires_at_nanos
    }

    pub(crate) const fn message_id(&self) -> [u8; 16] {
        self.message_id
    }

    pub(crate) const fn trace_id(&self) -> [u8; 16] {
        self.trace_id
    }

    pub(crate) const fn completion(&self) -> PendingUploadCompletion {
        PendingUploadCompletion {
            ticket_id: self.ticket_id,
            message_id: self.message_id,
            trace_id: self.trace_id,
        }
    }

    pub(crate) fn expired_at(&self, now: SystemTime) -> bool {
        let Ok(now) = now.duration_since(UNIX_EPOCH) else {
            return true;
        };
        let Ok(seconds) = u64::try_from(self.expires_at_seconds) else {
            return true;
        };
        (now.as_secs(), now.subsec_nanos()) >= (seconds, self.expires_at_nanos)
    }
}

impl Debug for PendingUploadAttempt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PendingUploadAttempt")
            .field("scope", &"<redacted>")
            .field("peer_id", &"<redacted>")
            .field("capability_sha256", &"<redacted>")
            .field("upload_origin", &"<redacted>")
            .field("ticket_id", &"<redacted>")
            .field("upload_uri", &"<redacted>")
            .field("expires_at_seconds", &self.expires_at_seconds)
            .field("expires_at_nanos", &self.expires_at_nanos)
            .field("message_id", &"<redacted>")
            .field("trace_id", &"<redacted>")
            .finish_non_exhaustive()
    }
}

/// Opaque exact-item receipt reserved for an accepted Hub-durability adapter.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct HubDurableEvidenceReceipt {
    receipt_id: [u8; 16],
    identity: EvidenceIdentity,
    scope: MilestoneScope,
}

impl HubDurableEvidenceReceipt {
    pub(crate) const fn local_development_only(
        receipt_id: [u8; 16],
        identity: EvidenceIdentity,
    ) -> Self {
        Self {
            receipt_id,
            identity,
            scope: MilestoneScope::LocalDevelopmentOnly,
        }
    }
}

impl Debug for HubDurableEvidenceReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HubDurableEvidenceReceipt")
            .field("receipt_id", &"<redacted>")
            .field("identity", &self.identity)
            .field("scope", &self.scope)
            .finish()
    }
}

/// Scope attached to unresolved milestone mechanics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MilestoneScope {
    /// Candidate mechanics that must never be promoted by configuration.
    LocalDevelopmentOnly,
}

/// Explicit retention result; it is not an Authority decision by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetentionDisposition {
    /// Preserve the local payload.
    Retain,
    /// Permit reclaim only after an exact Hub-durability milestone.
    AllowReclaimAfterHubDurability,
}

/// Opaque, policy-bound retention fact reserved for an accepted adapter.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct RetentionDecision {
    decision_id: [u8; 16],
    policy_sha256: [u8; 32],
    policy_epoch: u64,
    disposition: RetentionDisposition,
    scope: MilestoneScope,
}

impl RetentionDecision {
    #[cfg(test)]
    fn local_development_only(
        decision_id: [u8; 16],
        policy_sha256: [u8; 32],
        policy_epoch: u64,
        disposition: RetentionDisposition,
        _proof: &LocalDevelopmentProof,
    ) -> Self {
        Self {
            decision_id,
            policy_sha256,
            policy_epoch,
            disposition,
            scope: MilestoneScope::LocalDevelopmentOnly,
        }
    }
}

impl Debug for RetentionDecision {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RetentionDecision")
            .field("decision_id", &"<redacted>")
            .field("policy_sha256", &"<redacted>")
            .field("policy_epoch", &self.policy_epoch)
            .field("disposition", &self.disposition)
            .field("scope", &self.scope)
            .finish()
    }
}

/// Durable queue state returned after a committed operation.
#[derive(Clone, Eq, PartialEq)]
pub struct EvidenceState {
    descriptor: EvidenceDescriptor,
    upload_receipt_id: Option<[u8; 16]>,
    pending_completion: Option<PendingUploadCompletion>,
    pending_attempt: Option<PendingUploadAttempt>,
    acknowledgement_receipt_id: Option<[u8; 16]>,
    acknowledgement_scope: Option<MilestoneScope>,
    retention_decision: Option<RetentionDecision>,
}

impl Debug for EvidenceState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceState")
            .field("descriptor", &self.descriptor)
            .field("uploaded", &self.uploaded())
            .field("upload_attempted", &self.pending_attempt.is_some())
            .field("acknowledged", &self.acknowledged())
            .field("acknowledgement_scope", &self.acknowledgement_scope)
            .field("retention_decision", &self.retention_decision)
            .finish_non_exhaustive()
    }
}

impl EvidenceState {
    /// Immutable identity.
    #[must_use]
    pub const fn identity(&self) -> EvidenceIdentity {
        self.descriptor.identity
    }

    /// Queue methods return state only after its row is durable.
    #[must_use]
    pub const fn durable(&self) -> bool {
        true
    }

    /// Whether an exact upload-completion receipt is durable.
    #[must_use]
    pub const fn uploaded(&self) -> bool {
        self.upload_receipt_id.is_some()
    }

    /// Scope of the recorded acknowledgement milestone, if any.
    #[must_use]
    pub const fn acknowledgement_scope(&self) -> Option<MilestoneScope> {
        self.acknowledgement_scope
    }

    /// Whether an exact acknowledgement receipt is durable.
    #[must_use]
    pub const fn acknowledged(&self) -> bool {
        self.acknowledgement_receipt_id.is_some()
    }

    /// Latest explicit retention fact, if any.
    #[must_use]
    pub const fn retention_decision(&self) -> Option<RetentionDecision> {
        self.retention_decision
    }

    /// Production reclaim remains unavailable until accepted contracts exist.
    #[must_use]
    pub const fn reclaimable(&self) -> bool {
        false
    }

    #[cfg(test)]
    fn local_development_reclaimable(&self) -> bool {
        self.acknowledgement_receipt_id.is_some()
            && self.acknowledgement_scope == Some(MilestoneScope::LocalDevelopmentOnly)
            && self.retention_decision.is_some_and(|decision| {
                decision.scope == MilestoneScope::LocalDevelopmentOnly
                    && decision.disposition == RetentionDisposition::AllowReclaimAfterHubDurability
            })
    }
}

/// Result of a durable enqueue attempt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EnqueueOutcome {
    /// A new descriptor committed.
    Durable(EvidenceState),
    /// The exact descriptor was already durable.
    AlreadyDurable(EvidenceState),
}

/// Result of an idempotent milestone transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransitionOutcome {
    /// A new milestone committed.
    Applied(EvidenceState),
    /// The exact milestone was already durable.
    AlreadyApplied(EvidenceState),
}

impl TransitionOutcome {
    /// State after the committed operation.
    #[must_use]
    pub const fn state(&self) -> &EvidenceState {
        match self {
            Self::Applied(state) | Self::AlreadyApplied(state) => state,
        }
    }
}

/// One bounded evidence-upload candidate. Parent scheduling must select events first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UploadCandidate {
    descriptor: EvidenceDescriptor,
    scope: MilestoneScope,
    pending_completion: Option<Box<PendingUploadCompletion>>,
    pending_attempt: Option<Box<PendingUploadAttempt>>,
    uploaded: bool,
}

impl UploadCandidate {
    /// Candidate identity.
    #[must_use]
    pub const fn identity(&self) -> EvidenceIdentity {
        self.descriptor.identity
    }

    /// Candidate scope.
    #[must_use]
    pub const fn scope(&self) -> MilestoneScope {
        self.scope
    }

    /// Complete immutable descriptor required by the lower-priority uploader.
    #[must_use]
    pub const fn descriptor(&self) -> &EvidenceDescriptor {
        &self.descriptor
    }

    /// Exact completion to replay before requesting another upload ticket.
    #[must_use]
    pub(crate) fn pending_completion(&self) -> Option<&PendingUploadCompletion> {
        self.pending_completion.as_deref()
    }

    /// Latest immutable ticket attempt, including private retry routing.
    #[must_use]
    pub(crate) fn pending_attempt(&self) -> Option<&PendingUploadAttempt> {
        self.pending_attempt.as_deref()
    }

    /// Whether the exact payload-upload response was durably journaled locally.
    #[must_use]
    pub const fn uploaded(&self) -> bool {
        self.uploaded
    }
}

/// Caller-observed disk-pressure level.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiskPressureLevel {
    /// No storage pressure.
    Normal,
    /// Storage is constrained.
    Constrained,
    /// Storage is critically constrained.
    Critical,
}

/// Explicit configured capture degradation; never an implicit deletion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaptureDegradation {
    /// Pause bulk Evidence capture/upload work.
    PauseBulkEvidence,
    /// Continue with event metadata only.
    MetadataOnly,
    /// Stop new Evidence capture while preserving durable facts.
    StopEvidenceCapture,
}

/// Inputs supplied by the parent disk-pressure policy owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DiskPressurePolicy {
    level: DiskPressureLevel,
    maximum_reclaim_bytes: u64,
    degradation: CaptureDegradation,
}

impl DiskPressurePolicy {
    /// Creates an explicit disk-pressure decision input.
    #[must_use]
    pub const fn new(
        level: DiskPressureLevel,
        maximum_reclaim_bytes: u64,
        degradation: CaptureDegradation,
    ) -> Self {
        Self {
            level,
            maximum_reclaim_bytes,
            degradation,
        }
    }

    /// Maximum payload size eligible for one reclaim decision.
    #[must_use]
    pub const fn maximum_reclaim_bytes(self) -> u64 {
        self.maximum_reclaim_bytes
    }
}

/// Fail-closed production disk-pressure result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiskPressureDecision {
    /// No action under normal pressure.
    NoAction,
    /// Explicit degradation because production reclaim is unavailable.
    Degrade {
        /// Observed pressure.
        level: DiskPressureLevel,
        /// Configured non-destructive response.
        action: CaptureDegradation,
    },
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ReclaimCandidate {
    identity: EvidenceIdentity,
    retention_decision: RetentionDecision,
}

#[cfg(test)]
impl ReclaimCandidate {
    const fn new(identity: EvidenceIdentity, retention_decision: RetentionDecision) -> Self {
        Self {
            identity,
            retention_decision,
        }
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LocalDevelopmentDiskPressureDecision {
    NoAction,
    Reclaim(ReclaimCandidate),
    Degrade {
        level: DiskPressureLevel,
        action: CaptureDegradation,
    },
}

#[cfg(test)]
struct LocalDevelopmentProof(());

#[cfg(test)]
impl LocalDevelopmentProof {
    fn for_tests() -> Self {
        Self(())
    }
}

/// Stable, redacted evidence-queue failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceQueueError {
    InvalidDescriptor,
    MigrationUnavailable,
    SchemaIncompatible,
    UsageLimitExceeded,
    StorageBusy,
    StorageCorrupt,
    StorageUnavailable,
    EvidenceAdmissionContractUnavailable,
    HubAcknowledgementContractUnavailable,
    RetentionContractUnavailable,
    NotFound,
    IdentityConflict,
    ReceiptConflict,
    DecisionConflict,
    RetentionEpochConflict,
    StaleRetentionDecision,
}

impl Display for EvidenceQueueError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidDescriptor => "invalid evidence descriptor",
            Self::MigrationUnavailable => "edge offline queue migration unavailable",
            Self::SchemaIncompatible => "edge evidence queue schema incompatible",
            Self::UsageLimitExceeded => {
                "evidence queue usage exceeds its bounded observation limit"
            }
            Self::StorageBusy => "edge evidence queue storage busy",
            Self::StorageCorrupt => "edge evidence queue storage corrupt",
            Self::StorageUnavailable => "edge evidence queue storage unavailable",
            Self::EvidenceAdmissionContractUnavailable => "evidence admission contract unavailable",
            Self::HubAcknowledgementContractUnavailable => {
                "Hub evidence acknowledgement contract unavailable"
            }
            Self::RetentionContractUnavailable => "evidence retention contract unavailable",
            Self::NotFound => "evidence queue item not found",
            Self::IdentityConflict => "evidence immutable identity conflict",
            Self::ReceiptConflict => "evidence milestone receipt conflict",
            Self::DecisionConflict => "evidence retention decision conflict",
            Self::RetentionEpochConflict => "evidence retention policy epoch conflict",
            Self::StaleRetentionDecision => "stale evidence retention decision",
        })
    }
}

impl Error for EvidenceQueueError {}

/// Exact current unresolved Evidence usage from the append-only queue.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvidenceQueueUsage {
    /// Number of unresolved local Evidence descriptors.
    pub unresolved_evidence: u64,
    /// Aggregate exact byte size of unresolved Evidence descriptors.
    pub unresolved_bytes: u64,
}

/// SQLite-backed Evidence milestone store sharing the `EdgeLedger` file.
pub struct EvidenceQueue {
    connection: Connection,
}

impl EvidenceQueue {
    /// Opens the shared `EdgeLedger` database and validates the queue migration.
    ///
    /// This method creates no schema. `engram-ledger` migration v5 must already
    /// have committed atomically.
    ///
    /// # Errors
    ///
    /// Returns a stable storage or migration error without disclosing the path.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, EvidenceQueueError> {
        let path = path.as_ref();
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags(path, flags).map_err(map_storage_error)?;
        connection
            .busy_timeout(BUSY_TIMEOUT)
            .map_err(map_storage_error)?;
        connection
            .pragma_update(None, "foreign_keys", true)
            .map_err(map_storage_error)?;
        connection
            .pragma_update(None, "recursive_triggers", true)
            .map_err(map_storage_error)?;
        validate_migration(&connection)?;
        validate_schema(&connection)?;
        engram_ledger::validate_existing_offline_queue_schema(path)
            .map_err(|error| map_ledger_validation_error(&error))?;
        Ok(Self { connection })
    }

    /// Counts unresolved Evidence descriptors without applying a pressure
    /// policy or treating an absent queue as an empty queue.
    ///
    /// # Errors
    ///
    /// Returns [`EvidenceQueueError::UsageLimitExceeded`] when the unresolved
    /// queue exceeds the bounded runtime-observation work limit. It returns
    /// the underlying storage error, or `StorageCorrupt` when a persisted
    /// count or byte total cannot be represented safely.
    pub fn usage(&self) -> Result<EvidenceQueueUsage, EvidenceQueueError> {
        let maximum_items = u64::try_from(MAX_RUNTIME_OBSERVATION_ITEMS)
            .map_err(|_| EvidenceQueueError::StorageCorrupt)?;
        let fetch_limit = i64::try_from(MAX_RUNTIME_OBSERVATION_ITEMS + 1)
            .map_err(|_| EvidenceQueueError::StorageCorrupt)?;
        let mut statement = self
            .connection
            .prepare(
                "SELECT byte_size
                 FROM edge_evidence_queue_items_v1
                 WHERE ack_receipt_id IS NULL AND scope = ?1
                 ORDER BY queue_order
                 LIMIT ?2",
            )
            .map_err(map_storage_error)?;
        let mut rows = statement
            .query(rusqlite::params![LOCAL_SCOPE, fetch_limit])
            .map_err(map_storage_error)?;
        let mut unresolved_evidence = 0_u64;
        let mut unresolved_bytes = 0_u64;
        while let Some(row) = rows.next().map_err(map_storage_error)? {
            if unresolved_evidence >= maximum_items {
                return Err(EvidenceQueueError::UsageLimitExceeded);
            }
            let stored_byte_size = row.get::<_, String>(0).map_err(map_storage_error)?;
            let byte_size = parse_u64_column(&stored_byte_size, 0).map_err(map_storage_error)?;
            unresolved_evidence = unresolved_evidence
                .checked_add(1)
                .ok_or(EvidenceQueueError::StorageCorrupt)?;
            unresolved_bytes = unresolved_bytes
                .checked_add(byte_size)
                .ok_or(EvidenceQueueError::StorageCorrupt)?;
        }
        Ok(EvidenceQueueUsage {
            unresolved_evidence,
            unresolved_bytes,
        })
    }

    /// Production Evidence admission is unavailable until M1-005 defines its
    /// authenticated edge writer.
    ///
    /// # Errors
    ///
    /// Always returns [`EvidenceQueueError::EvidenceAdmissionContractUnavailable`]
    /// until that accepted writer contract exists.
    pub fn enqueue(
        &mut self,
        _descriptor: EvidenceDescriptor,
    ) -> Result<EnqueueOutcome, EvidenceQueueError> {
        Err(EvidenceQueueError::EvidenceAdmissionContractUnavailable)
    }

    #[allow(
        dead_code,
        reason = "the next capture-projection slice owns runtime Evidence admission"
    )]
    pub(crate) fn enqueue_local_candidate(
        &mut self,
        descriptor: EvidenceDescriptor,
    ) -> Result<EnqueueOutcome, EvidenceQueueError> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(map_storage_error)?;
        if let Some(existing) = load_state_by_id(&transaction, descriptor.identity.evidence_id)? {
            ensure_descriptor_matches(&existing.descriptor, &descriptor)?;
            transaction.commit().map_err(map_storage_error)?;
            return Ok(EnqueueOutcome::AlreadyDurable(existing));
        }
        transaction
            .execute(
                "INSERT INTO edge_evidence_queue_items_v1 (
                    evidence_id, site_id, kind, local_locator, mime_type, sha256,
                    byte_size, created_at_seconds, created_at_nanos, encrypted,
                    key_reference, privacy_class, retention_class,
                    source_actor_id, scope
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                    ?13, ?14, ?15
                 )",
                params![
                    descriptor.identity.evidence_id,
                    descriptor.site_id,
                    descriptor.kind,
                    &descriptor.local_locator,
                    &descriptor.mime_type,
                    descriptor.identity.sha256,
                    encode_u64(descriptor.identity.byte_size),
                    descriptor.created_at_seconds,
                    descriptor.created_at_nanos,
                    descriptor.encrypted,
                    &descriptor.key_reference,
                    descriptor.privacy_class,
                    descriptor.retention_class,
                    descriptor.source_actor_id,
                    LOCAL_SCOPE,
                ],
            )
            .map_err(map_storage_error)?;
        transaction.commit().map_err(map_storage_error)?;
        Ok(EnqueueOutcome::Durable(EvidenceState {
            descriptor,
            upload_receipt_id: None,
            pending_completion: None,
            pending_attempt: None,
            acknowledgement_receipt_id: None,
            acknowledgement_scope: None,
            retention_decision: None,
        }))
    }

    /// Loads one exact queue item.
    ///
    /// # Errors
    ///
    /// Returns `NotFound`, `IdentityConflict`, or a stable storage error.
    pub fn state(&self, identity: EvidenceIdentity) -> Result<EvidenceState, EvidenceQueueError> {
        let state = load_state_by_id(&self.connection, identity.evidence_id)?
            .ok_or(EvidenceQueueError::NotFound)?;
        ensure_identity_matches(state.identity(), identity)?;
        Ok(state)
    }

    /// Durably records the exact ticket and completion identity before the
    /// first HTTP PUT attempt. This closes the remote-commit/local-journal
    /// crash window while keeping retries bound to one Hub ticket.
    pub(crate) fn record_local_development_upload_attempt(
        &mut self,
        attempt: UploadAttempt,
    ) -> Result<TransitionOutcome, EvidenceQueueError> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(map_storage_error)?;
        let mut state = exact_state(&transaction, attempt.identity)?;
        validate_upload_attempt(&state.descriptor, &attempt.pending, SystemTime::now())?;
        if let Some(existing) = state.pending_attempt.as_ref() {
            if existing == &attempt.pending {
                transaction.commit().map_err(map_storage_error)?;
                return Ok(TransitionOutcome::AlreadyApplied(state));
            }
            if !existing.expired_at(SystemTime::now()) {
                return Err(EvidenceQueueError::ReceiptConflict);
            }
        }
        if state.upload_receipt_id.is_some() {
            return Err(EvidenceQueueError::ReceiptConflict);
        }
        transaction
            .execute(
                "INSERT INTO edge_evidence_upload_attempts_v1 (
                    evidence_id, tenant_id, site_id, robot_id, robot_boot_id,
                    peer_id, capability_sha256, upload_origin,
                    ticket_id, upload_uri, expires_at_seconds, expires_at_nanos,
                    completion_message_id, completion_trace_id, scope
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                    ?13, ?14, ?15
                 )",
                params![
                    attempt.identity.evidence_id,
                    attempt.pending.tenant_id,
                    attempt.pending.site_id,
                    attempt.pending.robot_id,
                    attempt.pending.robot_boot_id,
                    attempt.pending.peer_id,
                    attempt.pending.capability_sha256,
                    &attempt.pending.upload_origin,
                    attempt.pending.ticket_id,
                    &attempt.pending.upload_uri,
                    attempt.pending.expires_at_seconds,
                    i64::from(attempt.pending.expires_at_nanos),
                    attempt.pending.message_id,
                    attempt.pending.trace_id,
                    LOCAL_SCOPE,
                ],
            )
            .map_err(map_storage_error)?;
        transaction.commit().map_err(map_storage_error)?;
        state.pending_attempt = Some(attempt.pending);
        Ok(TransitionOutcome::Applied(state))
    }

    /// Durably records exact payload-upload completion without claiming Hub
    /// durability.
    ///
    /// # Errors
    ///
    /// Returns a conflict when the identity, staged attempt, or receipt differs.
    pub(crate) fn record_local_development_upload_completion(
        &mut self,
        receipt: UploadReceipt,
    ) -> Result<TransitionOutcome, EvidenceQueueError> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(map_storage_error)?;
        let mut state = exact_state(&transaction, receipt.identity)?;
        if let Some(existing) = state.upload_receipt_id {
            transaction.commit().map_err(map_storage_error)?;
            return if existing == receipt.receipt_id
                && state.pending_completion == Some(receipt.pending_completion)
            {
                Ok(TransitionOutcome::AlreadyApplied(state))
            } else {
                Err(EvidenceQueueError::ReceiptConflict)
            };
        }
        if state
            .pending_attempt
            .as_ref()
            .map(PendingUploadAttempt::completion)
            != Some(receipt.pending_completion)
        {
            return Err(EvidenceQueueError::ReceiptConflict);
        }
        let changed = transaction
            .execute(
                "UPDATE edge_evidence_queue_items_v1
                 SET upload_receipt_id = ?1, upload_ticket_id = ?2,
                     completion_message_id = ?3, completion_trace_id = ?4
                 WHERE evidence_id = ?5 AND upload_receipt_id IS NULL",
                params![
                    receipt.receipt_id,
                    receipt.pending_completion.ticket_id,
                    receipt.pending_completion.message_id,
                    receipt.pending_completion.trace_id,
                    receipt.identity.evidence_id
                ],
            )
            .map_err(map_storage_error)?;
        if changed != 1 {
            return Err(EvidenceQueueError::ReceiptConflict);
        }
        transaction.commit().map_err(map_storage_error)?;
        state.upload_receipt_id = Some(receipt.receipt_id);
        state.pending_completion = Some(receipt.pending_completion);
        Ok(TransitionOutcome::Applied(state))
    }

    /// Production Hub-durability acknowledgement remains fail-closed.
    ///
    /// # Errors
    ///
    /// Always returns
    /// [`EvidenceQueueError::HubAcknowledgementContractUnavailable`] until an
    /// accepted exact-item Hub receipt adapter exists.
    pub fn acknowledge_hub_durable(
        &mut self,
        _identity: EvidenceIdentity,
    ) -> Result<TransitionOutcome, EvidenceQueueError> {
        Err(EvidenceQueueError::HubAcknowledgementContractUnavailable)
    }

    pub(crate) fn record_local_development_hub_durability(
        &mut self,
        receipt: HubDurableEvidenceReceipt,
    ) -> Result<TransitionOutcome, EvidenceQueueError> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(map_storage_error)?;
        let mut state = exact_state(&transaction, receipt.identity)?;
        if let Some(existing) = state.acknowledgement_receipt_id {
            transaction.commit().map_err(map_storage_error)?;
            return if existing == receipt.receipt_id
                && state.acknowledgement_scope == Some(receipt.scope)
            {
                Ok(TransitionOutcome::AlreadyApplied(state))
            } else {
                Err(EvidenceQueueError::ReceiptConflict)
            };
        }
        transaction
            .execute(
                "UPDATE edge_evidence_queue_items_v1
                 SET ack_receipt_id = ?1, ack_scope = ?2
                 WHERE evidence_id = ?3 AND ack_receipt_id IS NULL",
                params![
                    receipt.receipt_id,
                    scope_text(receipt.scope),
                    receipt.identity.evidence_id
                ],
            )
            .map_err(map_storage_error)?;
        transaction.commit().map_err(map_storage_error)?;
        state.acknowledgement_receipt_id = Some(receipt.receipt_id);
        state.acknowledgement_scope = Some(receipt.scope);
        Ok(TransitionOutcome::Applied(state))
    }

    /// Production retention authority remains fail-closed.
    ///
    /// # Errors
    ///
    /// Always returns [`EvidenceQueueError::RetentionContractUnavailable`]
    /// until the accepted retention authority adapter exists.
    pub fn record_retention_decision(
        &mut self,
        _identity: EvidenceIdentity,
    ) -> Result<TransitionOutcome, EvidenceQueueError> {
        Err(EvidenceQueueError::RetentionContractUnavailable)
    }

    #[cfg(test)]
    fn record_local_development_retention_decision(
        &mut self,
        identity: EvidenceIdentity,
        decision: RetentionDecision,
        _proof: &LocalDevelopmentProof,
    ) -> Result<TransitionOutcome, EvidenceQueueError> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(map_storage_error)?;
        let mut state = exact_state(&transaction, identity)?;
        let existing = load_retention_decision_by_id(&transaction, decision.decision_id)?;
        if let Some((existing_identity, existing_decision)) = existing {
            if existing_identity != identity || existing_decision != decision {
                return Err(EvidenceQueueError::DecisionConflict);
            }
            if state.retention_decision == Some(decision) {
                transaction.commit().map_err(map_storage_error)?;
                return Ok(TransitionOutcome::AlreadyApplied(state));
            }
            return Err(EvidenceQueueError::StaleRetentionDecision);
        }
        if let Some(latest) = state.retention_decision {
            if decision.policy_epoch < latest.policy_epoch {
                return Err(EvidenceQueueError::StaleRetentionDecision);
            }
            if decision.policy_epoch == latest.policy_epoch {
                return Err(EvidenceQueueError::RetentionEpochConflict);
            }
        }
        transaction
            .execute(
                "INSERT INTO edge_evidence_retention_decisions_v1 (
                    decision_id, evidence_id, policy_sha256, policy_epoch,
                    disposition, scope
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    decision.decision_id,
                    identity.evidence_id,
                    decision.policy_sha256,
                    encode_u64(decision.policy_epoch),
                    disposition_text(decision.disposition),
                    scope_text(decision.scope),
                ],
            )
            .map_err(map_storage_error)?;
        transaction.commit().map_err(map_storage_error)?;
        state.retention_decision = Some(decision);
        Ok(TransitionOutcome::Applied(state))
    }

    /// Returns one bounded FIFO upload candidate. The parent scheduler must
    /// select all eligible event envelopes before invoking this lower-priority
    /// Evidence seam.
    ///
    /// `maximum_bytes == 0` returns no candidate.
    ///
    /// # Errors
    ///
    /// Returns a stable storage error when candidate state cannot be read.
    pub(crate) fn next_eligible(
        &self,
        maximum_bytes: u64,
    ) -> Result<Option<UploadCandidate>, EvidenceQueueError> {
        if maximum_bytes == 0 {
            return Ok(None);
        }
        let mut statement = self
            .connection
            .prepare(
                "SELECT q.evidence_id, q.site_id, q.kind, q.local_locator,
                        q.mime_type, q.sha256, q.byte_size,
                        q.created_at_seconds, q.created_at_nanos, q.encrypted,
                        q.key_reference, q.privacy_class, q.retention_class,
                        q.source_actor_id, q.scope, q.upload_receipt_id,
                        q.upload_ticket_id, q.completion_message_id,
                        q.completion_trace_id, a.tenant_id, a.site_id,
                        a.robot_id, a.robot_boot_id, a.peer_id,
                        a.capability_sha256, a.upload_origin, a.ticket_id, a.upload_uri,
                        a.expires_at_seconds, a.expires_at_nanos,
                        a.completion_message_id, a.completion_trace_id, a.scope
                 FROM edge_evidence_queue_items_v1 AS q
                 LEFT JOIN edge_evidence_upload_attempts_v1 AS a
                   ON a.attempt_order = (
                       SELECT aa.attempt_order
                       FROM edge_evidence_upload_attempts_v1 AS aa
                       WHERE aa.evidence_id = q.evidence_id
                       ORDER BY aa.attempt_order DESC
                       LIMIT 1
                   )
                 WHERE q.ack_receipt_id IS NULL
                   AND q.byte_size <= ?1
                   AND q.scope = ?2
                 ORDER BY q.queue_order
                 LIMIT 1",
            )
            .map_err(map_storage_error)?;
        statement
            .query_row(params![encode_u64(maximum_bytes), LOCAL_SCOPE], |row| {
                let (descriptor, scope) = descriptor_from_row(row, 0)?;
                let upload_receipt_id: Option<[u8; 16]> = optional_fixed_blob(row.get(15)?, 15)?;
                let pending_completion = pending_completion_from_columns(row, 16)?.map(Box::new);
                let pending_attempt = pending_attempt_from_columns(row, 19)?.map(Box::new);
                if let Some(attempt) = pending_attempt.as_deref() {
                    validate_stored_upload_attempt(&descriptor, attempt, 19)?;
                }
                if upload_receipt_id.is_some()
                    && pending_attempt
                        .as_deref()
                        .map(PendingUploadAttempt::completion)
                        .as_ref()
                        != pending_completion.as_deref()
                {
                    return Err(stored_state_error(19));
                }
                Ok(UploadCandidate {
                    descriptor,
                    scope,
                    pending_completion,
                    pending_attempt,
                    uploaded: upload_receipt_id.is_some(),
                })
            })
            .optional()
            .map_err(map_storage_error)
    }

    /// Returns a non-destructive production disk-pressure decision.
    ///
    /// Reclaim stays disabled until accepted Hub acknowledgement and retention
    /// adapters exist, so pressure always degrades explicitly rather than
    /// deleting local payloads.
    pub fn disk_pressure_decision(&self, policy: DiskPressurePolicy) -> DiskPressureDecision {
        if policy.level == DiskPressureLevel::Normal {
            DiskPressureDecision::NoAction
        } else {
            DiskPressureDecision::Degrade {
                level: policy.level,
                action: policy.degradation,
            }
        }
    }

    #[cfg(test)]
    fn local_development_disk_pressure_decision(
        &self,
        policy: DiskPressurePolicy,
        _proof: &LocalDevelopmentProof,
    ) -> Result<LocalDevelopmentDiskPressureDecision, EvidenceQueueError> {
        if policy.level == DiskPressureLevel::Normal {
            return Ok(LocalDevelopmentDiskPressureDecision::NoAction);
        }
        if policy.maximum_reclaim_bytes > 0 {
            let mut statement = self
                .connection
                .prepare(
                    "SELECT q.evidence_id, q.sha256, q.byte_size,
                            r.decision_id, r.policy_sha256, r.policy_epoch,
                            r.disposition, r.scope
                     FROM edge_evidence_queue_items_v1 q
                     JOIN edge_evidence_retention_decisions_v1 r
                       ON r.decision_order = (
                           SELECT rr.decision_order
                           FROM edge_evidence_retention_decisions_v1 rr
                           WHERE rr.evidence_id = q.evidence_id
                           ORDER BY rr.policy_epoch DESC, rr.decision_order DESC
                           LIMIT 1
                       )
                     WHERE q.ack_receipt_id IS NOT NULL
                       AND q.ack_scope = ?1
                       AND q.scope = ?1
                       AND q.byte_size <= ?2
                       AND r.scope = ?1
                       AND r.disposition = 'ALLOW_RECLAIM_AFTER_HUB_DURABILITY'
                     ORDER BY q.queue_order
                     LIMIT 1",
                )
                .map_err(map_storage_error)?;
            let candidate = statement
                .query_row(
                    params![LOCAL_SCOPE, encode_u64(policy.maximum_reclaim_bytes)],
                    |row| {
                        let identity = EvidenceIdentity::new(
                            fixed_blob(row.get(0)?, 0)?,
                            fixed_blob(row.get(1)?, 1)?,
                            parse_u64_column(&row.get::<_, String>(2)?, 2)?,
                        );
                        let decision = retention_from_columns(row, 3)?;
                        Ok(ReclaimCandidate::new(identity, decision))
                    },
                )
                .optional()
                .map_err(map_storage_error)?;
            if let Some(candidate) = candidate {
                return Ok(LocalDevelopmentDiskPressureDecision::Reclaim(candidate));
            }
        }
        Ok(LocalDevelopmentDiskPressureDecision::Degrade {
            level: policy.level,
            action: policy.degradation,
        })
    }

    #[cfg(test)]
    fn retention_decision_count(
        &self,
        identity: EvidenceIdentity,
    ) -> Result<u64, EvidenceQueueError> {
        self.state(identity)?;
        let count: i64 = self
            .connection
            .query_row(
                "SELECT count(*) FROM edge_evidence_retention_decisions_v1
                 WHERE evidence_id = ?1",
                [identity.evidence_id],
                |row| row.get(0),
            )
            .map_err(map_storage_error)?;
        u64::try_from(count).map_err(|_| EvidenceQueueError::StorageCorrupt)
    }
}

fn validate_migration(connection: &Connection) -> Result<(), EvidenceQueueError> {
    for (version, expected) in [(4, MIGRATION_V4_ID), (5, MIGRATION_V5_ID)] {
        let migration: Option<String> = connection
            .query_row(
                "SELECT migration_id FROM edge_schema_migrations WHERE version = ?1",
                [version],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| match error {
                rusqlite::Error::SqliteFailure(ref failure, _)
                    if failure.code == ErrorCode::Unknown =>
                {
                    EvidenceQueueError::MigrationUnavailable
                }
                other => map_storage_error(other),
            })?;
        match migration.as_deref() {
            Some(actual) if actual == expected => {}
            Some(_) => return Err(EvidenceQueueError::SchemaIncompatible),
            None => return Err(EvidenceQueueError::MigrationUnavailable),
        }
    }
    Ok(())
}

fn map_ledger_validation_error(error: &engram_ledger::LedgerError) -> EvidenceQueueError {
    match error {
        engram_ledger::LedgerError::Busy => EvidenceQueueError::StorageBusy,
        engram_ledger::LedgerError::StorageCorrupt => EvidenceQueueError::StorageCorrupt,
        engram_ledger::LedgerError::LegacySchemaDetected
        | engram_ledger::LedgerError::LegacyMigrationLimitExceeded
        | engram_ledger::LedgerError::SchemaVersionMismatch => {
            EvidenceQueueError::SchemaIncompatible
        }
        engram_ledger::LedgerError::PolicyAuthorityUnavailable
        | engram_ledger::LedgerError::StalePolicyMatch
        | engram_ledger::LedgerError::LocalCandidatePolicyRegression
        | engram_ledger::LedgerError::LocalCandidatePolicyEpochCollision
        | engram_ledger::LedgerError::InvalidIndexedEvent
        | engram_ledger::LedgerError::DuplicateIdentityConflict
        | engram_ledger::LedgerError::ReplayLimitExceeded
        | engram_ledger::LedgerError::DiskFull
        | engram_ledger::LedgerError::StorageFailure => EvidenceQueueError::StorageUnavailable,
    }
}

fn validate_schema(connection: &Connection) -> Result<(), EvidenceQueueError> {
    for (name, kind) in [
        ("edge_evidence_queue_items_v1", "table"),
        ("edge_evidence_retention_decisions_v1", "table"),
        ("edge_evidence_upload_attempts_v1", "table"),
        ("edge_evidence_upload_attempt_latest_v1", "index"),
        ("edge_evidence_queue_no_delete_v1", "trigger"),
        ("edge_evidence_queue_descriptor_immutable_v1", "trigger"),
        ("edge_evidence_queue_milestones_monotonic_v1", "trigger"),
        ("edge_evidence_retention_no_update_v1", "trigger"),
        ("edge_evidence_retention_no_delete_v1", "trigger"),
        ("edge_evidence_upload_attempts_no_update_v1", "trigger"),
        ("edge_evidence_upload_attempts_no_delete_v1", "trigger"),
        (
            "edge_evidence_upload_completion_requires_attempt_v1",
            "trigger",
        ),
    ] {
        let present: bool = connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM sqlite_schema WHERE name = ?1 AND type = ?2
                 )",
                params![name, kind],
                |row| row.get(0),
            )
            .map_err(map_storage_error)?;
        if !present {
            return Err(EvidenceQueueError::SchemaIncompatible);
        }
    }

    connection
        .prepare(
            "SELECT queue_order, evidence_id, site_id, kind, local_locator,
                    mime_type, sha256, byte_size, created_at_seconds,
                    created_at_nanos, encrypted, key_reference, privacy_class,
                    retention_class, source_actor_id, scope, upload_receipt_id,
                    upload_ticket_id, completion_message_id,
                    completion_trace_id, ack_receipt_id, ack_scope
             FROM edge_evidence_queue_items_v1 WHERE 0",
        )
        .map_err(|_| EvidenceQueueError::SchemaIncompatible)?;
    connection
        .prepare(
            "SELECT attempt_order, evidence_id, tenant_id, site_id, robot_id,
                    robot_boot_id, peer_id, capability_sha256, upload_origin,
                    ticket_id, upload_uri, expires_at_seconds,
                    expires_at_nanos, completion_message_id,
                    completion_trace_id, scope
             FROM edge_evidence_upload_attempts_v1 WHERE 0",
        )
        .map_err(|_| EvidenceQueueError::SchemaIncompatible)?;
    connection
        .prepare(
            "SELECT decision_order, decision_id, evidence_id, policy_sha256,
                    policy_epoch, disposition, scope
             FROM edge_evidence_retention_decisions_v1 WHERE 0",
        )
        .map_err(|_| EvidenceQueueError::SchemaIncompatible)?;
    Ok(())
}

fn load_state_by_id(
    connection: &Connection,
    evidence_id: [u8; 16],
) -> Result<Option<EvidenceState>, EvidenceQueueError> {
    connection
        .query_row(
            "SELECT q.evidence_id, q.site_id, q.kind, q.local_locator,
                    q.mime_type, q.sha256, q.byte_size, q.created_at_seconds,
                    q.created_at_nanos, q.encrypted, q.key_reference,
                    q.privacy_class, q.retention_class, q.source_actor_id,
                    q.scope, q.upload_receipt_id, q.upload_ticket_id,
                    q.completion_message_id, q.completion_trace_id,
                    q.ack_receipt_id, q.ack_scope,
                    r.decision_id, r.policy_sha256, r.policy_epoch,
                    r.disposition, r.scope,
                    a.tenant_id, a.site_id, a.robot_id, a.robot_boot_id,
                    a.peer_id, a.capability_sha256, a.upload_origin,
                    a.ticket_id, a.upload_uri, a.expires_at_seconds,
                    a.expires_at_nanos, a.completion_message_id,
                    a.completion_trace_id, a.scope
             FROM edge_evidence_queue_items_v1 q
             LEFT JOIN edge_evidence_retention_decisions_v1 r
               ON r.decision_order = (
                   SELECT rr.decision_order
                   FROM edge_evidence_retention_decisions_v1 rr
                   WHERE rr.evidence_id = q.evidence_id
                   ORDER BY rr.policy_epoch DESC, rr.decision_order DESC
                   LIMIT 1
               )
             LEFT JOIN edge_evidence_upload_attempts_v1 a
               ON a.attempt_order = (
                   SELECT aa.attempt_order
                   FROM edge_evidence_upload_attempts_v1 aa
                   WHERE aa.evidence_id = q.evidence_id
                   ORDER BY aa.attempt_order DESC
                   LIMIT 1
               )
             WHERE q.evidence_id = ?1",
            [evidence_id],
            |row| {
                let (descriptor, scope) = descriptor_from_row(row, 0)?;
                if scope != MilestoneScope::LocalDevelopmentOnly {
                    return Err(stored_state_error(14));
                }
                let upload_receipt_id = optional_fixed_blob(row.get(15)?, 15)?;
                let pending_completion = pending_completion_from_columns(row, 16)?;
                if upload_receipt_id.is_some() && pending_completion.is_none() {
                    return Err(stored_state_error(16));
                }
                let acknowledgement_receipt_id = optional_fixed_blob(row.get(19)?, 19)?;
                let acknowledgement_scope_text: Option<String> = row.get(20)?;
                let acknowledgement_scope = acknowledgement_scope_text
                    .as_deref()
                    .map(|value| parse_scope(value, 20))
                    .transpose()?;
                if acknowledgement_receipt_id.is_some() != acknowledgement_scope.is_some() {
                    return Err(stored_state_error(20));
                }
                let decision_id: Option<Vec<u8>> = row.get(21)?;
                let retention_decision = decision_id
                    .map(|decision_id| {
                        let policy_sha256 = row.get(22)?;
                        let policy_epoch: String = row.get(23)?;
                        let disposition: String = row.get(24)?;
                        let scope: String = row.get(25)?;
                        retention_from_values(
                            decision_id,
                            policy_sha256,
                            &policy_epoch,
                            &disposition,
                            &scope,
                            21,
                        )
                    })
                    .transpose()?;
                let pending_attempt = pending_attempt_from_columns(row, 26)?;
                if let Some(attempt) = pending_attempt.as_ref() {
                    validate_stored_upload_attempt(&descriptor, attempt, 26)?;
                }
                if upload_receipt_id.is_some()
                    && pending_attempt
                        .as_ref()
                        .map(PendingUploadAttempt::completion)
                        != pending_completion
                {
                    return Err(stored_state_error(26));
                }
                Ok(EvidenceState {
                    descriptor,
                    upload_receipt_id,
                    pending_completion,
                    pending_attempt,
                    acknowledgement_receipt_id,
                    acknowledgement_scope,
                    retention_decision,
                })
            },
        )
        .optional()
        .map_err(map_storage_error)
}

fn pending_completion_from_columns(
    row: &rusqlite::Row<'_>,
    start: usize,
) -> rusqlite::Result<Option<PendingUploadCompletion>> {
    let ticket_id = optional_fixed_blob(row.get(start)?, start)?;
    let message_id = optional_fixed_blob(row.get(start + 1)?, start + 1)?;
    let trace_id = optional_fixed_blob(row.get(start + 2)?, start + 2)?;
    match (ticket_id, message_id, trace_id) {
        (None, None, None) => Ok(None),
        (Some(ticket_id), Some(message_id), Some(trace_id)) => Ok(Some(PendingUploadCompletion {
            ticket_id,
            message_id,
            trace_id,
        })),
        _ => Err(stored_state_error(start)),
    }
}

fn pending_attempt_from_columns(
    row: &rusqlite::Row<'_>,
    start: usize,
) -> rusqlite::Result<Option<PendingUploadAttempt>> {
    let tenant_id = optional_fixed_blob(row.get(start)?, start)?;
    let site_id = optional_fixed_blob(row.get(start + 1)?, start + 1)?;
    let robot_id = optional_fixed_blob(row.get(start + 2)?, start + 2)?;
    let robot_boot_id = optional_fixed_blob(row.get(start + 3)?, start + 3)?;
    let peer_id = optional_fixed_blob(row.get(start + 4)?, start + 4)?;
    let capability_sha256 = optional_fixed_blob(row.get(start + 5)?, start + 5)?;
    let upload_origin: Option<String> = row.get(start + 6)?;
    let ticket_id = optional_fixed_blob(row.get(start + 7)?, start + 7)?;
    let upload_uri: Option<String> = row.get(start + 8)?;
    let expires_at_seconds: Option<i64> = row.get(start + 9)?;
    let expires_at_nanos: Option<i64> = row.get(start + 10)?;
    let message_id = optional_fixed_blob(row.get(start + 11)?, start + 11)?;
    let trace_id = optional_fixed_blob(row.get(start + 12)?, start + 12)?;
    let scope: Option<String> = row.get(start + 13)?;
    match (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        peer_id,
        capability_sha256,
        upload_origin,
        ticket_id,
        upload_uri,
        expires_at_seconds,
        expires_at_nanos,
        message_id,
        trace_id,
        scope,
    ) {
        (None, None, None, None, None, None, None, None, None, None, None, None, None, None) => {
            Ok(None)
        }
        (
            Some(tenant_id),
            Some(site_id),
            Some(robot_id),
            Some(robot_boot_id),
            Some(peer_id),
            Some(capability_sha256),
            Some(upload_origin),
            Some(ticket_id),
            Some(upload_uri),
            Some(expires_at_seconds),
            Some(expires_at_nanos),
            Some(message_id),
            Some(trace_id),
            Some(scope),
        ) => {
            if parse_scope(&scope, start + 13)? != MilestoneScope::LocalDevelopmentOnly {
                return Err(stored_state_error(start + 13));
            }
            Ok(Some(PendingUploadAttempt {
                tenant_id,
                site_id,
                robot_id,
                robot_boot_id,
                peer_id,
                capability_sha256,
                upload_origin,
                ticket_id,
                upload_uri,
                expires_at_seconds,
                expires_at_nanos: u32::try_from(expires_at_nanos)
                    .map_err(|_| stored_state_error(start + 10))?,
                message_id,
                trace_id,
            }))
        }
        _ => Err(stored_state_error(start)),
    }
}

fn exact_state(
    connection: &Connection,
    identity: EvidenceIdentity,
) -> Result<EvidenceState, EvidenceQueueError> {
    let state =
        load_state_by_id(connection, identity.evidence_id)?.ok_or(EvidenceQueueError::NotFound)?;
    ensure_identity_matches(state.identity(), identity)?;
    Ok(state)
}

#[cfg(test)]
fn load_retention_decision_by_id(
    connection: &Connection,
    decision_id: [u8; 16],
) -> Result<Option<(EvidenceIdentity, RetentionDecision)>, EvidenceQueueError> {
    connection
        .query_row(
            "SELECT r.evidence_id, q.sha256, q.byte_size, r.decision_id,
                    r.policy_sha256, r.policy_epoch, r.disposition, r.scope
             FROM edge_evidence_retention_decisions_v1 r
             JOIN edge_evidence_queue_items_v1 q ON q.evidence_id = r.evidence_id
             WHERE r.decision_id = ?1",
            [decision_id],
            |row| {
                let identity = EvidenceIdentity::new(
                    fixed_blob(row.get(0)?, 0)?,
                    fixed_blob(row.get(1)?, 1)?,
                    parse_u64_column(&row.get::<_, String>(2)?, 2)?,
                );
                Ok((identity, retention_from_columns(row, 3)?))
            },
        )
        .optional()
        .map_err(map_storage_error)
}

fn descriptor_from_row(
    row: &rusqlite::Row<'_>,
    start: usize,
) -> rusqlite::Result<(EvidenceDescriptor, MilestoneScope)> {
    let evidence_id: [u8; 16] = fixed_blob(row.get(start)?, start)?;
    let site_id: [u8; 16] = fixed_blob(row.get(start + 1)?, start + 1)?;
    let kind: i32 = row.get(start + 2)?;
    let local_locator: String = row.get(start + 3)?;
    let mime_type: String = row.get(start + 4)?;
    let sha256: [u8; 32] = fixed_blob(row.get(start + 5)?, start + 5)?;
    let byte_size = parse_u64_column(&row.get::<_, String>(start + 6)?, start + 6)?;
    let created_at_seconds: i64 = row.get(start + 7)?;
    let created_at_nanos: i32 = row.get(start + 8)?;
    let encrypted: bool = row.get(start + 9)?;
    let key_reference: Vec<u8> = row.get(start + 10)?;
    let privacy_class: i32 = row.get(start + 11)?;
    let retention_class: i32 = row.get(start + 12)?;
    let source_actor_id: [u8; 16] = fixed_blob(row.get(start + 13)?, start + 13)?;
    let scope: String = row.get(start + 14)?;
    let mut manifest = engram_core::proto::EvidenceManifestEntry {
        evidence_id: evidence_id.to_vec(),
        site_id: site_id.to_vec(),
        kind,
        mime_type,
        byte_size,
        sha256: sha256.to_vec(),
        encrypted,
        key_reference,
        retention_class,
        privacy_class,
        source_actor_id: source_actor_id.to_vec(),
        ..Default::default()
    };
    let created_at = manifest.created_at.get_or_insert_default();
    created_at.seconds = created_at_seconds;
    created_at.nanos = created_at_nanos;
    let descriptor = EvidenceDescriptor::try_from_local_manifest(manifest, local_locator)
        .map_err(|_| stored_state_error(start))?;
    Ok((descriptor, parse_scope(&scope, start + 14)?))
}

#[cfg(test)]
fn retention_from_columns(
    row: &rusqlite::Row<'_>,
    start: usize,
) -> rusqlite::Result<RetentionDecision> {
    let policy_epoch: String = row.get(start + 2)?;
    let disposition: String = row.get(start + 3)?;
    let scope: String = row.get(start + 4)?;
    retention_from_values(
        row.get(start)?,
        row.get(start + 1)?,
        &policy_epoch,
        &disposition,
        &scope,
        start,
    )
}

fn retention_from_values(
    decision_id: Vec<u8>,
    policy_sha256: Vec<u8>,
    policy_epoch: &str,
    disposition: &str,
    scope: &str,
    start: usize,
) -> rusqlite::Result<RetentionDecision> {
    Ok(RetentionDecision {
        decision_id: fixed_blob(decision_id, start)?,
        policy_sha256: fixed_blob(policy_sha256, start + 1)?,
        policy_epoch: parse_u64_column(policy_epoch, start + 2)?,
        disposition: parse_disposition(disposition, start + 3)?,
        scope: parse_scope(scope, start + 4)?,
    })
}

#[allow(
    dead_code,
    reason = "used only by the intentionally deferred capture-projection enqueue seam"
)]
fn ensure_descriptor_matches(
    existing: &EvidenceDescriptor,
    incoming: &EvidenceDescriptor,
) -> Result<(), EvidenceQueueError> {
    if existing == incoming {
        Ok(())
    } else {
        Err(EvidenceQueueError::IdentityConflict)
    }
}

fn ensure_identity_matches(
    existing: EvidenceIdentity,
    incoming: EvidenceIdentity,
) -> Result<(), EvidenceQueueError> {
    if existing == incoming {
        Ok(())
    } else {
        Err(EvidenceQueueError::IdentityConflict)
    }
}

fn valid_local_locator(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_LOCAL_LOCATOR_BYTES
        && !value.starts_with('/')
        && !value.ends_with('/')
        && !value.contains("//")
        && !value.contains('\\')
        && !value.chars().any(char::is_control)
        && value
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn validate_upload_attempt(
    descriptor: &EvidenceDescriptor,
    attempt: &PendingUploadAttempt,
    now: SystemTime,
) -> Result<(), EvidenceQueueError> {
    validate_stored_upload_attempt(descriptor, attempt, 0)
        .map_err(|_| EvidenceQueueError::ReceiptConflict)?;
    if attempt.expired_at(now) {
        return Err(EvidenceQueueError::ReceiptConflict);
    }
    Ok(())
}

fn validate_stored_upload_attempt(
    descriptor: &EvidenceDescriptor,
    attempt: &PendingUploadAttempt,
    column: usize,
) -> rusqlite::Result<()> {
    if attempt.site_id != descriptor.site_id
        || !valid_uuid_v7(attempt.tenant_id)
        || !valid_uuid_v7(attempt.site_id)
        || !valid_uuid_v7(attempt.robot_id)
        || !valid_uuid_v7(attempt.robot_boot_id)
        || !valid_uuid_v7(attempt.peer_id)
        || !valid_uuid_v7(attempt.ticket_id)
        || !valid_uuid_v7(attempt.message_id)
        || !valid_uuid_v7(attempt.trace_id)
        || attempt.expires_at_seconds < 0
        || attempt.expires_at_seconds > TIMESTAMP_MAX_SECONDS
        || attempt.expires_at_nanos > 999_999_999
        || !valid_upload_binding(
            &attempt.upload_origin,
            &attempt.upload_uri,
            attempt.ticket_id,
        )
    {
        return Err(stored_state_error(column));
    }
    Ok(())
}

fn valid_upload_binding(upload_origin: &str, upload_uri: &str, ticket_id: [u8; 16]) -> bool {
    if upload_origin.len() > 256
        || upload_uri.len() > 2_048
        || upload_origin
            .bytes()
            .chain(upload_uri.bytes())
            .any(|byte| byte.is_ascii_control())
    {
        return false;
    }
    let Ok(origin) = upload_origin.parse::<Uri>() else {
        return false;
    };
    let Ok(uri) = upload_uri.parse::<Uri>() else {
        return false;
    };
    let (Some(origin_authority), Some(authority)) = (origin.authority(), uri.authority()) else {
        return false;
    };
    let Ok(host) = origin_authority.host().parse::<IpAddr>() else {
        return false;
    };
    let origin_is_root = origin
        .path_and_query()
        .is_none_or(|path| matches!(path.as_str(), "" | "/"));
    let expected_path = format!("/v1/sync/evidence-uploads/{}", Uuid::from_bytes(ticket_id));
    origin.scheme_str() == Some("http")
        && origin_authority.port_u16().is_some()
        && host.is_loopback()
        && origin_is_root
        && uri.scheme_str() == origin.scheme_str()
        && authority == origin_authority
        && uri
            .path_and_query()
            .is_some_and(|path| path.query().is_none() && path.path() == expected_path)
}

fn valid_uuid_v7(value: [u8; 16]) -> bool {
    let value = Uuid::from_bytes(value);
    value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122
}

fn valid_canonical_mime_type(value: &str) -> bool {
    if value.len() > MAX_MIME_TYPE_BYTES {
        return false;
    }
    let Some((top_level, subtype)) = value.split_once('/') else {
        return false;
    };
    !top_level.is_empty()
        && !subtype.is_empty()
        && !subtype.contains('/')
        && top_level.bytes().all(valid_mime_token_byte)
        && subtype.bytes().all(valid_mime_token_byte)
}

const fn valid_mime_token_byte(value: u8) -> bool {
    matches!(
        value,
        b'a'..=b'z'
            | b'0'..=b'9'
            | b'!'
            | b'#'
            | b'$'
            | b'%'
            | b'&'
            | b'\''
            | b'*'
            | b'+'
            | b'-'
            | b'.'
            | b'^'
            | b'_'
            | b'`'
            | b'|'
            | b'~'
    )
}

const fn scope_text(scope: MilestoneScope) -> &'static str {
    match scope {
        MilestoneScope::LocalDevelopmentOnly => LOCAL_SCOPE,
    }
}

fn parse_scope(value: &str, column: usize) -> rusqlite::Result<MilestoneScope> {
    match value {
        LOCAL_SCOPE => Ok(MilestoneScope::LocalDevelopmentOnly),
        _ => Err(stored_state_error(column)),
    }
}

#[cfg(test)]
const fn disposition_text(disposition: RetentionDisposition) -> &'static str {
    match disposition {
        RetentionDisposition::Retain => "RETAIN",
        RetentionDisposition::AllowReclaimAfterHubDurability => {
            "ALLOW_RECLAIM_AFTER_HUB_DURABILITY"
        }
    }
}

fn parse_disposition(value: &str, column: usize) -> rusqlite::Result<RetentionDisposition> {
    match value {
        "RETAIN" => Ok(RetentionDisposition::Retain),
        "ALLOW_RECLAIM_AFTER_HUB_DURABILITY" => {
            Ok(RetentionDisposition::AllowReclaimAfterHubDurability)
        }
        _ => Err(stored_state_error(column)),
    }
}

fn encode_u64(value: u64) -> String {
    format!("{value:020}")
}

fn parse_u64_column(value: &str, column: usize) -> rusqlite::Result<u64> {
    value.parse().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

fn fixed_blob<const N: usize>(value: Vec<u8>, column: usize) -> rusqlite::Result<[u8; N]> {
    value.try_into().map_err(|_| stored_state_error(column))
}

fn optional_fixed_blob<const N: usize>(
    value: Option<Vec<u8>>,
    column: usize,
) -> rusqlite::Result<Option<[u8; N]>> {
    value.map(|bytes| fixed_blob(bytes, column)).transpose()
}

fn stored_state_error(column: usize) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        rusqlite::types::Type::Blob,
        "stored evidence queue state is invalid".into(),
    )
}

fn map_storage_error(error: rusqlite::Error) -> EvidenceQueueError {
    let error_code = error.sqlite_error_code();
    drop(error);
    match error_code {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
            EvidenceQueueError::StorageBusy
        }
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
            EvidenceQueueError::StorageCorrupt
        }
        _ => EvidenceQueueError::StorageUnavailable,
    }
}
