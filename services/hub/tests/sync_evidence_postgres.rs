use chrono::{DateTime, Duration, Utc};
use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::{EvidenceKind, PrivacyClass, RetentionClass};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_evidence::LocalLocator;
use engram_hub::sync::evidence::{
    local_upload_capability_sha256, EvidenceObjectVersion, EvidenceTicketIssue,
    EvidenceUploadCompletion, EvidenceUploadStoreError, ExactEvidenceDescriptor,
    PostgresEvidenceUploadStore, VerifiedEvidenceUpload,
};
use engram_hub::sync::postgres::{LocalSyncScope, OperationApplication, PostgresSyncStore};
use engram_hub::sync::state::TrustedSyncScope;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const SOURCE_ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: &str = "01989abc-0000-7000-8000-000000000006";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000007";
const PURPOSE: &str = "fixture";
const VERSION: &str = "1.0.0-draft.1";
const MIME_TYPE: &str = "application/mcap";
const EVIDENCE_BYTES: u64 = 857;
const EVIDENCE_SHA256: [u8; 32] = [0x5a; 32];

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("fixed UUID")
}

fn database_urls() -> (String, String) {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    (database_url, admin_url)
}

fn scope() -> LocalSyncScope {
    LocalSyncScope::try_new(
        TrustedSyncScope::try_new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(ROBOT_ID),
            uuid(ROBOT_BOOT_ID),
        )
        .expect("trusted sync Scope fixture is valid"),
        uuid(SOURCE_ACTOR_ID),
        PURPOSE,
    )
    .expect("local sync Scope fixture is valid")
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
    DateTime::from_timestamp(1_700_000_000, 123_000_000).expect("fixture timestamp")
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
        expires_at: Utc::now() + Duration::minutes(10),
    };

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

    let replay = store
        .issue_ticket(session.lease, &issue)
        .await
        .expect("exact issue replay returns its durable ticket");
    assert_eq!(replay.application, OperationApplication::Replayed);
    assert_eq!(replay.ticket_id, first.ticket_id);
    assert_eq!(replay.issued_at, first.issued_at);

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
            "SELECT count(*), min(octet_length(ticket_token_sha256))
             FROM engram.hub_evidence_upload_tickets",
            &[],
        )
        .await
        .expect("ticket persistence is inspectable in the acceptance test");
    assert_eq!(stored.get::<_, i64>(0), 1);
    assert_eq!(stored.get::<_, Option<i32>>(1), Some(32));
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

    let mut store = PostgresEvidenceUploadStore::open_local_candidate(&database_url, scope())
        .await
        .expect("Evidence upload store opens");
    let issue = EvidenceTicketIssue {
        message_id: b"manifest-message-1".to_vec(),
        operation_digest: [1; 32],
        descriptor: descriptor(),
        token_sha256: [2; 32],
        placement: LocalLocator::new("hub-evidence", "5a/fixture.mcap").unwrap(),
        expires_at: Utc::now() + Duration::minutes(10),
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
