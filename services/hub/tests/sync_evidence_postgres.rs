use chrono::{DateTime, Duration, Utc};
use engram_core::event::{
    evidence_object_schema_registration, EVIDENCE_OBJECT_EVENT_TYPE,
    EVIDENCE_OBJECT_SCHEMA_VERSION, EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, HybridLogicalClock, PrivacyClass, RetentionClass,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_evidence::LocalLocator;
use engram_hub::sync::evidence::{
    local_upload_capability_sha256, EvidenceObjectVersion, EvidenceTicketIssue,
    EvidenceUploadCompletion, EvidenceUploadStoreError, ExactEvidenceDescriptor,
    PostgresEvidenceUploadStore, VerifiedEvidenceUpload,
};
use engram_hub::sync::postgres::{LocalSyncScope, OperationApplication, PostgresSyncStore};
use engram_hub::sync::state::TrustedSyncScope;
use prost::Message;
use prost_types::{Any, Timestamp};
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const SOURCE_ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const OTHER_ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000008";
const OTHER_ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000009";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000007";
const EVIDENCE_EVENT_ID: &str = "01989abc-0000-7000-8000-000000000010";
const PURPOSE: &str = "fixture";
const VERSION: &str = "1.0.0-draft.1";
const MIME_TYPE: &str = "application/mcap";
const EVIDENCE_BYTES: u64 = 857;
const EVIDENCE_SHA256: [u8; 32] = [0x5a; 32];

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("fixed UUID")
}

fn ticket_expiry() -> DateTime<Utc> {
    DateTime::from_timestamp(
        (Utc::now() + Duration::minutes(10)).timestamp(),
        123_456_000,
    )
    .expect("fixture expiry has exact microseconds beyond millisecond precision")
}

fn database_urls() -> (String, String) {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    (database_url, admin_url)
}

fn scope() -> LocalSyncScope {
    scope_for(uuid(ROBOT_ID), uuid(ROBOT_BOOT_ID))
}

fn scope_for(robot_id: Uuid, robot_boot_id: Uuid) -> LocalSyncScope {
    LocalSyncScope::try_new(
        TrustedSyncScope::try_new(uuid(TENANT_ID), uuid(SITE_ID), robot_id, robot_boot_id)
            .expect("trusted sync Scope fixture is valid"),
        uuid(SOURCE_ACTOR_ID),
        PURPOSE,
    )
    .expect("local sync Scope fixture is valid")
}

#[tokio::test]
#[ignore = "run against disposable PostgreSQL with the site-ledger harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one cross-robot/boot rejection scenario covers every Evidence transfer fact"
)]
async fn evidence_transfer_facts_are_bound_to_one_robot_boot_scope() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
    seed_parent(&admin).await;
    seed_other_robot(&admin).await;
    let other_scope = scope_for(uuid(OTHER_ROBOT_ID), uuid(OTHER_ROBOT_BOOT_ID));

    let registry = [evidence_object_schema_registration()];
    let mut first_sync =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("first local sync store opens");
    let first_session = first_sync
        .begin_session(uuid("01989abc-0000-7000-8000-000000000041"), VERSION, None)
        .await
        .expect("first sync session commits");
    drop(first_sync);
    let mut other_sync = PostgresSyncStore::open_local_candidate(
        &database_url,
        other_scope.clone(),
        &registry,
        policy(),
    )
    .await
    .expect("other local sync store opens");
    let other_session = other_sync
        .begin_session(uuid("01989abc-0000-7000-8000-000000000042"), VERSION, None)
        .await
        .expect("other sync session commits");
    drop(other_sync);
    seed_admitted_evidence_event(&admin, uuid(ROBOT_ID), uuid(ROBOT_BOOT_ID)).await;

    let issue = EvidenceTicketIssue {
        message_id: b"scope-bound-manifest".to_vec(),
        operation_digest: [0x41; 32],
        descriptor: descriptor(),
        token_sha256: [0x42; 32],
        placement: LocalLocator::new("hub-evidence", "scope-bound.mcap").unwrap(),
        expires_at: ticket_expiry(),
    };
    let mut first_store = PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
        .await
        .expect("first Evidence store opens");
    let ticket = first_store
        .issue_ticket(first_session.lease, &issue)
        .await
        .expect("first Scope receives its ticket");
    let mut other_store =
        PostgresEvidenceUploadStore::open_local_candidate(&database_url, other_scope)
            .await
            .expect("other Evidence store opens");

    assert_eq!(
        other_store
            .authorize_upload(ticket.ticket_id, issue.token_sha256)
            .await
            .expect_err("another robot/boot cannot authorize this ticket"),
        EvidenceUploadStoreError::TicketUnavailable
    );

    let object_version = EvidenceObjectVersion::try_new(&"5a".repeat(32)).unwrap();
    let upload = VerifiedEvidenceUpload {
        ticket_id: ticket.ticket_id,
        token_sha256: issue.token_sha256,
        evidence_id: uuid(EVIDENCE_ID),
        evidence_sha256: EVIDENCE_SHA256,
        uploaded_bytes: EVIDENCE_BYTES,
        object_version: object_version.clone(),
    };
    first_store
        .record_verified_upload(&upload)
        .await
        .expect("ticket-owning Scope records the upload");
    assert_eq!(
        other_store
            .record_verified_upload(&upload)
            .await
            .expect_err("another robot/boot cannot replay this upload"),
        EvidenceUploadStoreError::TicketUnavailable
    );

    let wrong_observation = admin
        .execute(
            "INSERT INTO engram.hub_evidence_upload_observations (
                tenant_id, site_id, robot_id, robot_boot_id, ticket_id,
                evidence_id, evidence_sha256, uploaded_bytes, object_version,
                purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::numeric,
                       $9, ARRAY[$10::text]::text[])",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(OTHER_ROBOT_ID),
                &uuid(OTHER_ROBOT_BOOT_ID),
                &ticket.ticket_id,
                &uuid(EVIDENCE_ID),
                &EVIDENCE_SHA256.as_slice(),
                &EVIDENCE_BYTES.to_string(),
                &object_version.as_str(),
                &PURPOSE,
            ],
        )
        .await
        .expect_err("database rejects an observation under another robot/boot");
    assert_eq!(
        wrong_observation
            .code()
            .expect("SQLSTATE is present")
            .code(),
        "23503"
    );

    let wrong_receipt = admin
        .execute(
            "INSERT INTO engram.hub_evidence_durability_receipts (
                tenant_id, site_id, robot_id, robot_boot_id,
                completion_message_id, completion_operation_digest, ticket_id,
                evidence_id, object_digest, durable_bytes,
                verified_object_version, applied_session_id,
                applied_session_epoch, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9,
                       $10::text::numeric, $11, $12, $13::text::numeric,
                       ARRAY[$14::text]::text[])",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(OTHER_ROBOT_ID),
                &uuid(OTHER_ROBOT_BOOT_ID),
                &b"wrong-scope-completion".as_slice(),
                &[0x43_u8; 32].as_slice(),
                &ticket.ticket_id,
                &uuid(EVIDENCE_ID),
                &EVIDENCE_SHA256.as_slice(),
                &EVIDENCE_BYTES.to_string(),
                &object_version.as_str(),
                &other_session.lease.session_id,
                &other_session.lease.session_epoch.to_string(),
                &PURPOSE,
            ],
        )
        .await
        .expect_err("database rejects a receipt under another robot/boot");
    assert_eq!(
        wrong_receipt.code().expect("SQLSTATE is present").code(),
        "23503"
    );

    let completion = EvidenceUploadCompletion {
        message_id: b"scope-bound-completion".to_vec(),
        operation_digest: [0x44; 32],
        ticket_id: ticket.ticket_id,
        evidence_id: uuid(EVIDENCE_ID),
        evidence_sha256: EVIDENCE_SHA256,
        uploaded_bytes: EVIDENCE_BYTES,
        object_version,
    };
    first_store
        .acknowledge_durable(first_session.lease, &completion)
        .await
        .expect("ticket-owning Scope records durability");
    assert_eq!(
        other_store
            .already_durable(&issue.descriptor)
            .await
            .unwrap(),
        None
    );
}

fn policy() -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(POLICY.to_vec().into_boxed_slice())
        .expect("checked-in policy candidate compiles")
}

async fn connect(database_url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    drop(connection_task);
    client
}

fn created_at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_700_000_000, 123_456_789).expect("fixture timestamp")
}

fn descriptor() -> ExactEvidenceDescriptor {
    ExactEvidenceDescriptor::try_new(
        uuid(EVIDENCE_ID),
        uuid(SITE_ID),
        EvidenceKind::Mcap,
        MIME_TYPE,
        EVIDENCE_BYTES,
        EVIDENCE_SHA256,
        created_at(),
        false,
        None,
        RetentionClass::AuditRequired,
        PrivacyClass::SiteInternal,
        uuid(SOURCE_ACTOR_ID),
    )
    .expect("fixture descriptor is valid")
}

async fn seed_parent(admin: &Client) {
    admin
        .execute(
            "INSERT INTO engram.evidence_objects (
                evidence_id, tenant_id, site_id, kind, uri, mime_type,
                byte_size, sha256, created_at, encrypted, key_reference,
                retention_class, privacy_class, source_actor_id, purpose_scope
             ) VALUES (
                $1, $2, $3, 'MCAP', 'engram-fixture://camera/evidence', $4,
                $5::text::numeric, $6, $7, false, NULL,
                'AUDIT_REQUIRED', 'SITE_INTERNAL', $8, ARRAY[$9::text]::text[]
             )",
            &[
                &uuid(EVIDENCE_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &MIME_TYPE,
                &EVIDENCE_BYTES.to_string(),
                &EVIDENCE_SHA256.as_slice(),
                &created_at(),
                &uuid(SOURCE_ACTOR_ID),
                &PURPOSE,
            ],
        )
        .await
        .expect("authoritative Evidence parent is seeded");
}

async fn seed_other_robot(admin: &Client) {
    admin
        .execute(
            "INSERT INTO engram.actors (
                actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
             ) VALUES ($1, $2, $3, 'ROBOT', 'Other fixture robot', ARRAY[$4::text]::text[])",
            &[
                &uuid(OTHER_ROBOT_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &PURPOSE,
            ],
        )
        .await
        .expect("other robot actor is seeded");
}

#[allow(
    clippy::too_many_lines,
    reason = "one exact admitted Event fixture keeps its wire and database projections together"
)]
async fn seed_admitted_evidence_event(admin: &Client, robot_id: Uuid, robot_boot_id: Uuid) {
    seed_admitted_evidence_event_with_digest(admin, robot_id, robot_boot_id, EVIDENCE_SHA256).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "one exact admitted Event fixture keeps its wire and database projections together"
)]
async fn seed_admitted_evidence_event_with_digest(
    admin: &Client,
    robot_id: Uuid,
    robot_boot_id: Uuid,
    evidence_sha256: [u8; 32],
) {
    let evidence = EvidenceObject {
        evidence_id: uuid(EVIDENCE_ID).as_bytes().to_vec(),
        site_id: uuid(SITE_ID).as_bytes().to_vec(),
        kind: EvidenceKind::Mcap as i32,
        uri: "engram-fixture://camera/evidence".to_owned(),
        mime_type: MIME_TYPE.to_owned(),
        byte_size: EVIDENCE_BYTES,
        sha256: evidence_sha256.to_vec(),
        created_at: Some(timestamp(created_at())),
        encrypted: false,
        key_reference: Vec::new(),
        retention_class: RetentionClass::AuditRequired as i32,
        privacy_class: PrivacyClass::SiteInternal as i32,
        source_actor_id: uuid(SOURCE_ACTOR_ID).as_bytes().to_vec(),
        metadata: None,
    };
    let payload = Any {
        type_url: EVIDENCE_OBJECT_TYPE_URL.to_owned(),
        value: evidence.encode_to_vec(),
    };
    let event = EventEnvelope {
        event_id: uuid(EVIDENCE_EVENT_ID).as_bytes().to_vec(),
        tenant_id: uuid(TENANT_ID).as_bytes().to_vec(),
        site_id: uuid(SITE_ID).as_bytes().to_vec(),
        source_actor_id: uuid(SOURCE_ACTOR_ID).as_bytes().to_vec(),
        robot_id: robot_id.as_bytes().to_vec(),
        robot_boot_id: robot_boot_id.as_bytes().to_vec(),
        source_sequence: Some(0),
        observed_at: Some(timestamp(created_at())),
        recorded_at: Some(timestamp(created_at() + Duration::seconds(1))),
        clock_uncertainty_ms: 0,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: 1_700_000_000_000,
            logical_counter: 0,
            node_id: b"fixture-node".to_vec(),
            source_clock_uncertainty_ms: 0,
        }),
        event_type: EVIDENCE_OBJECT_EVENT_TYPE.to_owned(),
        schema_version: EVIDENCE_OBJECT_SCHEMA_VERSION.to_owned(),
        payload: Some(payload),
        content_hash: vec![0x61; 32],
        privacy_class: PrivacyClass::SiteInternal as i32,
        retention_class: RetentionClass::AuditRequired as i32,
        ..EventEnvelope::default()
    };
    let payload = event
        .payload
        .as_ref()
        .expect("fixture Evidence payload is present")
        .encode_to_vec();
    let exact_wire = event.encode_to_vec();
    let observed = event
        .observed_at
        .as_ref()
        .expect("fixture observed time is present");
    let recorded = event
        .recorded_at
        .as_ref()
        .expect("fixture recorded time is present");
    let observed_at = created_at();
    let recorded_at = created_at() + Duration::seconds(1);
    admin
        .execute(
            "INSERT INTO engram.events (
                event_id, tenant_id, site_id, source_actor_id,
                robot_id, robot_boot_id, source_sequence,
                observed_at, recorded_at, clock_uncertainty_ms,
                hlc_physical_ms, hlc_logical, hlc_node_id,
                hlc_source_clock_uncertainty_ms, event_type, schema_version,
                payload, trace_id, content_hash, signature,
                privacy_class, retention_class, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6, 0,
                $7, $8, 0, 1700000000000, 0, $9, 0, $10, $11,
                $12, NULL, $13, NULL,
                'SITE_INTERNAL', 'AUDIT_REQUIRED', ARRAY[$14::text]::text[]
             )",
            &[
                &uuid(EVIDENCE_EVENT_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(SOURCE_ACTOR_ID),
                &robot_id,
                &robot_boot_id,
                &observed_at,
                &recorded_at,
                &b"fixture-node".as_slice(),
                &EVIDENCE_OBJECT_EVENT_TYPE,
                &EVIDENCE_OBJECT_SCHEMA_VERSION,
                &payload,
                &event.content_hash,
                &PURPOSE,
            ],
        )
        .await
        .expect("accepted Evidence Event row is seeded");

    let wire_sha256: [u8; 32] = Sha256::digest(&exact_wire).into();
    let policy_sha256: [u8; 32] = Sha256::digest(POLICY).into();
    let mut integrity_receipt = vec![0_u8; 125];
    integrity_receipt[0] = 1;
    integrity_receipt[33..65].copy_from_slice(&wire_sha256);
    let mut source_policy_receipt = vec![0_u8; 42];
    source_policy_receipt[0] = 1;
    source_policy_receipt[1..33].copy_from_slice(&policy_sha256);
    source_policy_receipt[41] = 1;
    admin
        .execute(
            "INSERT INTO engram.event_admission_records (
                event_id, tenant_id, site_id, observed_at_seconds,
                observed_at_nanos, recorded_at_seconds, recorded_at_nanos,
                payload_type_url, protobuf, schema_receipt, integrity_profile,
                integrity_receipt, source_policy_profile, source_policy_receipt,
                policy_snapshot_sha256, policy_epoch, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6, $7,
                $8, $9, $10, 'fixture-integrity',
                $11, 'fixture-policy', $12, $13, 1,
                ARRAY[$14::text]::text[]
             )",
            &[
                &uuid(EVIDENCE_EVENT_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &observed.seconds,
                &observed.nanos,
                &recorded.seconds,
                &recorded.nanos,
                &EVIDENCE_OBJECT_TYPE_URL,
                &exact_wire,
                &vec![1_u8; 161],
                &integrity_receipt,
                &source_policy_receipt,
                &policy_sha256.as_slice(),
                &PURPOSE,
            ],
        )
        .await
        .expect("exact admitted Evidence Event sidecar is seeded");
}

fn timestamp(value: DateTime<Utc>) -> Timestamp {
    Timestamp {
        seconds: value.timestamp(),
        nanos: i32::try_from(value.timestamp_subsec_nanos()).expect("fixture nanos fit i32"),
    }
}

#[test]
fn local_upload_capability_hash_has_one_bounded_domain() {
    assert_eq!(
        local_upload_capability_sha256(&"a".repeat(32)).unwrap(),
        [
            0x7c, 0x75, 0xfc, 0x04, 0xd8, 0x77, 0x64, 0x55, 0xc6, 0x2b, 0x4c, 0xf3, 0x60, 0x2c,
            0x09, 0xc8, 0x16, 0xa6, 0x43, 0x27, 0x5d, 0x29, 0x97, 0x2a, 0x7e, 0xed, 0x18, 0x99,
            0x88, 0xc5, 0xb7, 0xa6,
        ]
    );
    for invalid in ["a".repeat(31), "a".repeat(257), "a b".repeat(11)] {
        assert_eq!(
            local_upload_capability_sha256(&invalid),
            Err(EvidenceUploadStoreError::InvalidRequest)
        );
    }
}

#[tokio::test]
#[ignore = "run against disposable PostgreSQL with the site-ledger harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one exact ticket issuance and replay acceptance scenario"
)]
async fn evidence_ticket_requires_exact_parent_and_replays_exact_issue() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
    seed_parent(&admin).await;

    let registry = [evidence_object_schema_registration()];
    let mut sync =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = sync
        .begin_session(uuid("01989abc-0000-7000-8000-000000000021"), VERSION, None)
        .await
        .expect("sync session commits");
    drop(sync);
    seed_admitted_evidence_event(&admin, uuid(ROBOT_ID), uuid(ROBOT_BOOT_ID)).await;

    let mut store = PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
        .await
        .expect("Evidence upload store opens");
    let issue = EvidenceTicketIssue {
        message_id: b"manifest-message-1".to_vec(),
        operation_digest: [1; 32],
        descriptor: descriptor(),
        token_sha256: [2; 32],
        placement: LocalLocator::new("hub-evidence", "5a/fixture.mcap")
            .expect("fixture placement is safe"),
        expires_at: ticket_expiry(),
    };
    assert_eq!(
        issue.descriptor.created_at(),
        DateTime::from_timestamp(1_700_000_000, 123_456_000).unwrap()
    );

    let leap_expiry =
        DateTime::from_timestamp(issue.expires_at.timestamp() / 60 * 60 + 59, 1_123_456_000)
            .expect("chrono permits a leap-second representation");
    for expires_at in [
        issue.expires_at + Duration::nanoseconds(1),
        issue.expires_at + Duration::nanoseconds(999),
        leap_expiry,
    ] {
        let unrepresentable = EvidenceTicketIssue {
            expires_at,
            ..issue.clone()
        };
        assert_eq!(
            store
                .issue_ticket(session.lease, &unrepresentable)
                .await
                .expect_err("inexact expiry is rejected before a ticket is committed"),
            EvidenceUploadStoreError::InvalidRequest
        );
    }
    let rejected_count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.hub_evidence_upload_tickets",
            &[],
        )
        .await
        .expect("rejected expiry leaves no ticket")
        .get(0);
    assert_eq!(rejected_count, 0);

    let first = store
        .issue_ticket(session.lease, &issue)
        .await
        .expect("exact parent receives a ticket");
    assert_eq!(first.application, OperationApplication::Applied);
    assert_eq!(first.evidence_id, uuid(EVIDENCE_ID));
    assert_eq!(first.evidence_sha256, EVIDENCE_SHA256);
    assert_eq!(first.maximum_bytes, EVIDENCE_BYTES);
    assert_eq!(first.placement, issue.placement);
    assert!(first.issued_at < first.expires_at);
    assert_eq!(first.expires_at, issue.expires_at);

    let replay = store
        .issue_ticket(session.lease, &issue)
        .await
        .expect("exact issue replay returns its durable ticket");
    assert_eq!(replay.application, OperationApplication::Replayed);
    assert_eq!(replay.ticket_id, first.ticket_id);
    assert_eq!(replay.issued_at, first.issued_at);
    assert_eq!(replay.expires_at, first.expires_at);

    let changed_expiry = EvidenceTicketIssue {
        expires_at: issue.expires_at + Duration::microseconds(1),
        ..issue.clone()
    };
    assert_eq!(
        store
            .issue_ticket(session.lease, &changed_expiry)
            .await
            .expect_err("a different representable expiry conflicts with the exact ticket"),
        EvidenceUploadStoreError::IdempotencyConflict
    );

    let boot_b_scope = scope_for(uuid(ROBOT_ID), uuid(OTHER_ROBOT_BOOT_ID));
    let mut boot_b_sync = PostgresSyncStore::open_local_candidate(
        &database_url,
        boot_b_scope.clone(),
        &registry,
        policy(),
    )
    .await
    .expect("boot B sync store opens");
    let boot_b_session = boot_b_sync
        .begin_session(uuid("01989abc-0000-7000-8000-000000000022"), VERSION, None)
        .await
        .expect("boot B sync session commits");
    drop(boot_b_sync);
    let mut boot_b_store =
        PostgresEvidenceUploadStore::open_local_candidate(&database_url, boot_b_scope)
            .await
            .expect("boot B Evidence store opens");
    assert_eq!(
        boot_b_store
            .issue_ticket(boot_b_session.lease, &issue)
            .await
            .expect_err("boot A Event cannot authorize a boot B ticket"),
        EvidenceUploadStoreError::ParentUnavailable
    );

    let authorized = store
        .authorize_upload(first.ticket_id, issue.token_sha256)
        .await
        .expect("exact unexpired ticket hash authorizes upload");
    assert_eq!(authorized.ticket_id, first.ticket_id);
    assert_eq!(authorized.evidence_id, uuid(EVIDENCE_ID));
    assert_eq!(authorized.placement, issue.placement);
    assert_eq!(authorized.expires_at, first.expires_at);

    assert_eq!(
        store
            .authorize_upload(first.ticket_id, [3; 32])
            .await
            .expect_err("another token hash is denied"),
        EvidenceUploadStoreError::TicketUnavailable
    );

    let mut changed = issue.clone();
    changed.operation_digest = [9; 32];
    assert_eq!(
        store
            .issue_ticket(session.lease, &changed)
            .await
            .expect_err("message identity cannot bind another operation"),
        EvidenceUploadStoreError::IdempotencyConflict
    );

    let mut missing_parent = issue.clone();
    missing_parent.message_id = b"manifest-message-2".to_vec();
    missing_parent.operation_digest = [4; 32];
    missing_parent.descriptor = ExactEvidenceDescriptor::try_new(
        uuid(EVIDENCE_ID),
        uuid(SITE_ID),
        EvidenceKind::Mcap,
        MIME_TYPE,
        EVIDENCE_BYTES,
        [0x99; 32],
        created_at(),
        false,
        None,
        RetentionClass::AuditRequired,
        PrivacyClass::SiteInternal,
        uuid(SOURCE_ACTOR_ID),
    )
    .unwrap();
    assert_eq!(
        store
            .issue_ticket(session.lease, &missing_parent)
            .await
            .expect_err("descriptor cannot create or alter its parent"),
        EvidenceUploadStoreError::ParentUnavailable
    );

    let stored = admin
        .query_one(
            "SELECT count(*), min(octet_length(ticket_token_sha256)),
                    min(source_created_at),
                    bool_and(manifest_operation_digest = $1)
             FROM engram.hub_evidence_upload_tickets",
            &[&issue.operation_digest.as_slice()],
        )
        .await
        .expect("ticket persistence is inspectable in the acceptance test");
    assert_eq!(stored.get::<_, i64>(0), 1);
    assert_eq!(stored.get::<_, Option<i32>>(1), Some(32));
    assert_eq!(
        stored.get::<_, Option<DateTime<Utc>>>(2),
        Some(issue.descriptor.created_at())
    );
    assert_eq!(stored.get::<_, Option<bool>>(3), Some(true));
}

#[tokio::test]
#[ignore = "run against disposable PostgreSQL with the site-ledger harness"]
async fn evidence_ticket_rejects_current_scope_event_with_mismatched_descriptor() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
    seed_parent(&admin).await;

    let registry = [evidence_object_schema_registration()];
    let mut sync =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = sync
        .begin_session(uuid("01989abc-0000-7000-8000-000000000023"), VERSION, None)
        .await
        .expect("sync session commits");
    drop(sync);
    seed_admitted_evidence_event_with_digest(
        &admin,
        uuid(ROBOT_ID),
        uuid(ROBOT_BOOT_ID),
        [0x99; 32],
    )
    .await;

    let mut store = PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
        .await
        .expect("Evidence upload store opens");
    let issue = EvidenceTicketIssue {
        message_id: b"mismatched-provenance-manifest".to_vec(),
        operation_digest: [0x23; 32],
        descriptor: descriptor(),
        token_sha256: [0x24; 32],
        placement: LocalLocator::new("hub-evidence", "mismatched-provenance.mcap")
            .expect("fixture placement is safe"),
        expires_at: ticket_expiry(),
    };

    assert_eq!(
        store
            .issue_ticket(session.lease, &issue)
            .await
            .expect_err("same Evidence ID cannot substitute conflicting Event facts"),
        EvidenceUploadStoreError::InvalidStoredState
    );
}

#[tokio::test]
#[ignore = "run against disposable PostgreSQL with the site-ledger harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered upload observation and durability acceptance scenario"
)]
async fn evidence_upload_observation_and_durability_are_distinct_and_idempotent() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
    seed_parent(&admin).await;

    let registry = [evidence_object_schema_registration()];
    let mut sync =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = sync
        .begin_session(uuid("01989abc-0000-7000-8000-000000000031"), VERSION, None)
        .await
        .expect("sync session commits");
    drop(sync);
    seed_admitted_evidence_event(&admin, uuid(ROBOT_ID), uuid(ROBOT_BOOT_ID)).await;

    let mut store = PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
        .await
        .expect("Evidence upload store opens");
    let issue = EvidenceTicketIssue {
        message_id: b"manifest-message-1".to_vec(),
        operation_digest: [1; 32],
        descriptor: descriptor(),
        token_sha256: [2; 32],
        placement: LocalLocator::new("hub-evidence", "5a/fixture.mcap").unwrap(),
        expires_at: ticket_expiry(),
    };
    let ticket = store.issue_ticket(session.lease, &issue).await.unwrap();
    assert_eq!(
        store.already_durable(&issue.descriptor).await.unwrap(),
        None
    );

    let object_version = EvidenceObjectVersion::try_new(&"5a".repeat(32))
        .expect("lowercase content digest is an object version");
    let completion = EvidenceUploadCompletion {
        message_id: b"completion-message-1".to_vec(),
        operation_digest: [3; 32],
        ticket_id: ticket.ticket_id,
        evidence_id: uuid(EVIDENCE_ID),
        evidence_sha256: EVIDENCE_SHA256,
        uploaded_bytes: EVIDENCE_BYTES,
        object_version: object_version.clone(),
    };
    assert_eq!(
        store
            .acknowledge_durable(session.lease, &completion)
            .await
            .expect_err("transfer completion alone is not Hub durability"),
        EvidenceUploadStoreError::UploadNotVerified
    );

    let upload = VerifiedEvidenceUpload {
        ticket_id: ticket.ticket_id,
        token_sha256: issue.token_sha256,
        evidence_id: uuid(EVIDENCE_ID),
        evidence_sha256: EVIDENCE_SHA256,
        uploaded_bytes: EVIDENCE_BYTES,
        object_version: object_version.clone(),
    };
    let first_upload = store
        .record_verified_upload(&upload)
        .await
        .expect("verified upload observation commits");
    assert_eq!(first_upload.application, OperationApplication::Applied);
    assert_eq!(first_upload.ticket_id, ticket.ticket_id);
    assert_eq!(first_upload.object_version, object_version);

    let replay_upload = store
        .record_verified_upload(&upload)
        .await
        .expect("exact verified observation replays");
    assert_eq!(replay_upload.application, OperationApplication::Replayed);
    assert_eq!(replay_upload.verified_at, first_upload.verified_at);

    let mut changed_upload = upload.clone();
    changed_upload.evidence_sha256 = [0x99; 32];
    changed_upload.object_version = EvidenceObjectVersion::try_new(&"99".repeat(32)).unwrap();
    assert_eq!(
        store
            .record_verified_upload(&changed_upload)
            .await
            .expect_err("ticket cannot bind another object version"),
        EvidenceUploadStoreError::IdempotencyConflict
    );

    let receipt = store
        .acknowledge_durable(session.lease, &completion)
        .await
        .expect("verified exact upload receives a durability receipt");
    assert_eq!(receipt.application, OperationApplication::Applied);
    assert_eq!(receipt.ticket_id, ticket.ticket_id);
    assert_eq!(receipt.operation_id, ticket.ticket_id);
    assert_eq!(receipt.evidence_id, uuid(EVIDENCE_ID));
    assert_eq!(receipt.object_digest, EVIDENCE_SHA256);
    assert_eq!(receipt.durable_bytes, EVIDENCE_BYTES);
    assert_eq!(receipt.session_id, session.lease.session_id);
    assert_eq!(receipt.authority, "local-development-only");
    assert!(receipt.signature.is_empty());

    let replay = store
        .acknowledge_durable(session.lease, &completion)
        .await
        .expect("exact completion returns its receipt");
    assert_eq!(replay.application, OperationApplication::Replayed);
    assert_eq!(replay.receipt_id, receipt.receipt_id);
    assert_eq!(replay.persisted_at, receipt.persisted_at);

    let recovered = store
        .already_durable(&issue.descriptor)
        .await
        .expect("manifest-side durable lookup succeeds")
        .expect("exact Evidence is already durable");
    assert_eq!(recovered.application, OperationApplication::Replayed);
    assert_eq!(recovered.receipt_id, receipt.receipt_id);

    let mut changed_completion = completion.clone();
    changed_completion.operation_digest = [8; 32];
    assert_eq!(
        store
            .acknowledge_durable(session.lease, &changed_completion)
            .await
            .expect_err("completion message identity cannot change"),
        EvidenceUploadStoreError::IdempotencyConflict
    );

    let counts = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.hub_evidence_upload_observations),
                (SELECT count(*) FROM engram.hub_evidence_durability_receipts),
                (SELECT min(receipt_authority)
                 FROM engram.hub_evidence_durability_receipts)",
            &[],
        )
        .await
        .expect("durable lifecycle counts are readable");
    assert_eq!(counts.get::<_, i64>(0), 1);
    assert_eq!(counts.get::<_, i64>(1), 1);
    assert_eq!(
        counts.get::<_, Option<String>>(2).as_deref(),
        Some("local-development-only")
    );

    let rls = admin
        .query_one(
            "SELECT bool_and(class.relrowsecurity AND class.relforcerowsecurity)
             FROM pg_class AS class
             JOIN pg_namespace AS namespace ON namespace.oid = class.relnamespace
             WHERE namespace.nspname = 'engram'
               AND class.relname IN (
                   'hub_evidence_upload_tickets',
                   'hub_evidence_upload_observations',
                   'hub_evidence_durability_receipts'
               )",
            &[],
        )
        .await
        .expect("Evidence lifecycle RLS metadata is readable");
    assert_eq!(rls.get::<_, Option<bool>>(0), Some(true));

    let mutation = admin
        .execute(
            "UPDATE engram.hub_evidence_upload_observations
             SET verified_at = verified_at + interval '1 second'",
            &[],
        )
        .await
        .expect_err("upload observations are immutable");
    assert_eq!(
        mutation
            .code()
            .expect("mutation failure has SQLSTATE")
            .code(),
        "55000"
    );
}

#[tokio::test]
#[ignore = "run against disposable PostgreSQL with the site-ledger harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one concurrent exact upload-observation replay scenario"
)]
async fn concurrent_exact_upload_observations_converge_on_one_row() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
    seed_parent(&admin).await;

    let registry = [evidence_object_schema_registration()];
    let mut sync =
        PostgresSyncStore::open_local_candidate(&database_url, scope(), &registry, policy())
            .await
            .expect("local sync store opens");
    let session = sync
        .begin_session(uuid("01989abc-0000-7000-8000-000000000051"), VERSION, None)
        .await
        .expect("sync session commits");
    drop(sync);
    seed_admitted_evidence_event(&admin, uuid(ROBOT_ID), uuid(ROBOT_BOOT_ID)).await;

    let issue = EvidenceTicketIssue {
        message_id: b"concurrent-manifest".to_vec(),
        operation_digest: [0x51; 32],
        descriptor: descriptor(),
        token_sha256: [0x52; 32],
        placement: LocalLocator::new("hub-evidence", "concurrent.mcap").unwrap(),
        expires_at: ticket_expiry(),
    };
    let mut issuing_store =
        PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
            .await
            .expect("issuing Evidence store opens");
    let ticket = issuing_store
        .issue_ticket(session.lease, &issue)
        .await
        .expect("ticket is issued");
    drop(issuing_store);

    admin
        .batch_execute(
            "CREATE FUNCTION engram.delay_test_evidence_observation_insert()
             RETURNS trigger LANGUAGE plpgsql SET search_path = pg_catalog
             AS 'BEGIN PERFORM pg_sleep(0.2); RETURN NEW; END';
             CREATE TRIGGER delay_test_evidence_observation_insert
             BEFORE INSERT ON engram.hub_evidence_upload_observations
             FOR EACH ROW EXECUTE FUNCTION engram.delay_test_evidence_observation_insert();",
        )
        .await
        .expect("test-only trigger makes both requests race after their pre-read");

    let object_version = EvidenceObjectVersion::try_new(&"5a".repeat(32)).unwrap();
    let upload = VerifiedEvidenceUpload {
        ticket_id: ticket.ticket_id,
        token_sha256: issue.token_sha256,
        evidence_id: uuid(EVIDENCE_ID),
        evidence_sha256: EVIDENCE_SHA256,
        uploaded_bytes: EVIDENCE_BYTES,
        object_version,
    };
    let mut first_store = PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
        .await
        .expect("first concurrent store opens");
    let mut second_store =
        PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
            .await
            .expect("second concurrent store opens");

    let (first, second) = tokio::join!(
        first_store.record_verified_upload(&upload),
        second_store.record_verified_upload(&upload)
    );
    let first = first.expect("first exact request succeeds");
    let second = second.expect("second exact request succeeds");
    assert_ne!(first.application, second.application);
    assert!([first.application, second.application].contains(&OperationApplication::Applied));
    assert!([first.application, second.application].contains(&OperationApplication::Replayed));
    assert_eq!(first.verified_at, second.verified_at);

    let count = admin
        .query_one(
            "SELECT count(*) FROM engram.hub_evidence_upload_observations",
            &[],
        )
        .await
        .expect("observation count is readable")
        .get::<_, i64>(0);
    assert_eq!(count, 1);
}
