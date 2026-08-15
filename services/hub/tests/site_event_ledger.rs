use chrono::{DateTime, Utc};
use engram_core::event::evidence_object_schema_registration;
use engram_core::proto::{EventEnvelope, EvidenceObject, PrivacyClass, RetentionClass};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::events::{
    EventAppendDisposition, EventAppendReason, SiteEventContext, SiteEventLedger,
    SiteEventLedgerError,
};
use engram_hub::replay::SiteReplayError;
use engram_replay::ReplayMode;
use prost::Message;
use tokio_postgres::{Client, NoTls, Row};
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const REJECTED_WIRE: &[u8] =
    include_bytes!("../../../tests/fixtures/golden_event_tampered_signature.pb");
const QUARANTINED_WIRE: &[u8] =
    include_bytes!("../../../tests/fixtures/golden_event_wrong_any_type.pb");
const POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const SOURCE_ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const UNREGISTERED_SOURCE_ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000099";
const PURPOSE: &str = "fixture";

#[derive(Debug, PartialEq, Eq)]
struct LedgerCounts {
    policies: i64,
    events: i64,
    admissions: i64,
    outbox: i64,
    quarantines: i64,
}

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

fn context() -> SiteEventContext {
    SiteEventContext::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(SOURCE_ACTOR_ID),
        PURPOSE,
    )
    .expect("fixed context is valid")
}

fn policy(bytes: &[u8]) -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(bytes.to_vec().into_boxed_slice())
        .expect("checked-in policy candidate compiles")
}

fn unknown_schema_wire_from_unregistered_actor() -> Vec<u8> {
    let mut event = EventEnvelope::decode(QUARANTINED_WIRE)
        .expect("checked-in unknown-schema envelope decodes structurally");
    event.source_actor_id = uuid(UNREGISTERED_SOURCE_ACTOR_ID).as_bytes().to_vec();
    event.privacy_class = PrivacyClass::Public as i32;
    event.retention_class = RetentionClass::DeleteOnCompletion as i32;
    event.encode_to_vec()
}

async fn connect(database_url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .expect("PostgreSQL acceptance probe connects");
    let connection_task = tokio::spawn(connection);
    drop(connection_task);
    client
}

fn counts_from_row(row: &Row) -> LedgerCounts {
    LedgerCounts {
        policies: row.get(0),
        events: row.get(1),
        admissions: row.get(2),
        outbox: row.get(3),
        quarantines: row.get(4),
    }
}

async fn durable_counts(admin_url: &str) -> LedgerCounts {
    let admin = connect(admin_url).await;
    let row = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.site_event_local_policy),
                (SELECT count(*) FROM engram.events),
                (SELECT count(*) FROM engram.event_admission_records),
                (SELECT count(*) FROM engram.event_projection_outbox),
                (SELECT count(*) FROM engram.event_quarantine)",
            &[],
        )
        .await
        .expect("durable ledger counts are readable by the acceptance probe");
    counts_from_row(&row)
}

async fn visible_counts(
    client: &mut Client,
    tenant_id: Uuid,
    site_id: Uuid,
    purpose: &str,
) -> LedgerCounts {
    let transaction = client
        .transaction()
        .await
        .expect("RLS probe transaction opens");
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .expect("real login assumes the bounded application capability role");
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[
                &tenant_id.to_string(),
                &site_id.to_string(),
                &SOURCE_ACTOR_ID,
                &purpose,
            ],
        )
        .await
        .expect("RLS probe installs transaction-local context");
    let row = transaction
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.site_event_local_policy),
                (SELECT count(*) FROM engram.events),
                (SELECT count(*) FROM engram.event_admission_records),
                (SELECT count(*) FROM engram.event_projection_outbox),
                (SELECT count(*) FROM engram.event_quarantine)",
            &[],
        )
        .await
        .expect("RLS-scoped ledger counts are readable");
    let counts = counts_from_row(&row);
    transaction
        .rollback()
        .await
        .expect("RLS probe transaction rolls back");
    counts
}

fn golden_evidence_object() -> EvidenceObject {
    let event = EventEnvelope::decode(GOLDEN_WIRE).expect("golden Event decodes");
    let payload = event.payload.expect("golden EvidenceObject payload exists");
    EvidenceObject::decode(payload.value.as_slice()).expect("golden EvidenceObject payload decodes")
}

fn assert_exact_parent_row(parent: &Row, evidence: &EvidenceObject) {
    let created_at = evidence
        .created_at
        .as_ref()
        .expect("golden Evidence creation time exists");
    let projected_created_at = DateTime::<Utc>::from_timestamp(
        created_at.seconds,
        u32::try_from(created_at.nanos).expect("golden nanoseconds are nonnegative") / 1_000
            * 1_000,
    )
    .expect("golden Evidence creation time is representable");
    assert_eq!(
        parent.get::<_, Uuid>(0),
        Uuid::from_slice(&evidence.evidence_id).expect("golden Evidence ID remains UUID")
    );
    assert_eq!(parent.get::<_, Uuid>(1), uuid(TENANT_ID));
    assert_eq!(parent.get::<_, Uuid>(2), uuid(SITE_ID));
    assert_eq!(parent.get::<_, String>(3), "IMAGE");
    assert_eq!(parent.get::<_, String>(4), evidence.uri);
    assert_eq!(parent.get::<_, String>(5), evidence.mime_type);
    assert_eq!(parent.get::<_, String>(6), evidence.byte_size.to_string());
    assert_eq!(parent.get::<_, Vec<u8>>(7), evidence.sha256);
    assert_eq!(parent.get::<_, DateTime<Utc>>(8), projected_created_at);
    assert!(parent.get::<_, bool>(9));
    assert_eq!(
        parent.get::<_, Option<Vec<u8>>>(10).as_deref(),
        Some(evidence.key_reference.as_slice())
    );
    assert_eq!(parent.get::<_, String>(11), "TASK_WINDOW");
    assert_eq!(parent.get::<_, String>(12), "SENSITIVE_PERSONAL");
    assert_eq!(parent.get::<_, Uuid>(13), uuid(SOURCE_ACTOR_ID));
    assert_eq!(parent.get::<_, Vec<String>>(14), vec![PURPOSE.to_owned()]);
}

async fn assert_exact_evidence_parent(admin: &Client, evidence: &EvidenceObject) {
    let parent = admin
        .query_one(
            "SELECT evidence_id, tenant_id, site_id, kind::text, uri, mime_type,
                    byte_size::text, sha256, created_at, encrypted, key_reference,
                    retention_class::text, privacy_class::text, source_actor_id,
                    purpose_scope
             FROM engram.evidence_objects
             WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &Uuid::from_slice(&evidence.evidence_id).expect("golden Evidence ID is UUID"),
            ],
        )
        .await
        .expect("accepted EvidenceObject Event projects its authoritative parent");
    assert_exact_parent_row(&parent, evidence);
    let parent_count = admin
        .query_one("SELECT count(*) FROM engram.evidence_objects", &[])
        .await
        .expect("Evidence parent count is readable")
        .get::<_, i64>(0);
    assert_eq!(
        parent_count, 1,
        "exact Event replay creates no second parent"
    );
}

async fn assert_conflicting_parent_fails_closed(
    admin: &mut Client,
    ledger: &mut SiteEventLedger<'_>,
    evidence: &EvidenceObject,
) {
    let conflicting_sha256 = vec![0x5a; 32];
    let corruption = admin
        .transaction()
        .await
        .expect("acceptance probe opens a corruption-injection transaction");
    corruption
        .batch_execute("SET LOCAL session_replication_role = replica")
        .await
        .expect("disposable superuser probe bypasses append-only triggers");
    corruption
        .execute(
            "UPDATE engram.evidence_objects
             SET sha256 = $1
             WHERE tenant_id = $2 AND site_id = $3 AND evidence_id = $4",
            &[
                &conflicting_sha256,
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &Uuid::from_slice(&evidence.evidence_id).expect("golden Evidence ID remains UUID"),
            ],
        )
        .await
        .expect("acceptance probe can inject a conflicting legacy parent");
    corruption
        .commit()
        .await
        .expect("conflicting legacy parent injection commits");
    let conflict = ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .expect_err("exact Event replay fails closed on a conflicting parent");
    assert!(matches!(conflict, SiteEventLedgerError::InvalidStoredState));
    let stored_sha256 = admin
        .query_one(
            "SELECT sha256
             FROM engram.evidence_objects
             WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &Uuid::from_slice(&evidence.evidence_id).expect("golden Evidence ID remains UUID"),
            ],
        )
        .await
        .expect("conflicting parent remains readable")
        .get::<_, Vec<u8>>(0);
    assert_eq!(
        stored_sha256, conflicting_sha256,
        "duplicate admission never overwrites an existing parent"
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn local_candidate_batch_commits_event_and_outbox_once_and_replays_as_duplicate() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut ledger =
        SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
            .await
            .expect("candidate ledger opens");

    let first = ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .expect("first append commits");
    assert!(matches!(
        first.results.as_slice(),
        [result] if result.event_id == Some(uuid(EVENT_ID))
            && matches!(result.disposition, EventAppendDisposition::Accepted(_))
    ));

    let replay = ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .expect("exact replay commits no new effect");
    assert!(matches!(
        replay.results.as_slice(),
        [result] if result.event_id == Some(uuid(EVENT_ID))
            && matches!(result.disposition, EventAppendDisposition::Duplicate(_))
    ));

    assert_eq!(
        durable_counts(&admin_url).await,
        LedgerCounts {
            policies: 1,
            events: 1,
            admissions: 1,
            outbox: 1,
            quarantines: 0,
        }
    );

    let mut admin = connect(&admin_url).await;
    let admission = admin
        .query_one(
            "SELECT
                protobuf,
                observed_at_seconds,
                observed_at_nanos,
                recorded_at_seconds,
                recorded_at_nanos,
                octet_length(schema_receipt),
                octet_length(integrity_receipt),
                octet_length(source_policy_receipt),
                admission_scope,
                policy_epoch::text
             FROM engram.event_admission_records
             WHERE event_id = $1",
            &[&uuid(EVENT_ID)],
        )
        .await
        .expect("the lossless admission sidecar is readable");
    assert_eq!(admission.get::<_, Vec<u8>>(0).as_slice(), GOLDEN_WIRE);
    assert_eq!(admission.get::<_, i64>(1), 1_785_853_800);
    assert_eq!(admission.get::<_, i32>(2), 123_456_789);
    assert_eq!(admission.get::<_, i64>(3), 1_785_853_802);
    assert_eq!(admission.get::<_, i32>(4), 223_456_789);
    assert_eq!(admission.get::<_, i32>(5), 161);
    assert_eq!(admission.get::<_, i32>(6), 125);
    assert_eq!(admission.get::<_, i32>(7), 42);
    assert_eq!(admission.get::<_, String>(8), "local-development-only");
    assert_eq!(admission.get::<_, String>(9), "1");

    let evidence = golden_evidence_object();
    assert_exact_evidence_parent(&admin, &evidence).await;
    assert_conflicting_parent_fails_closed(&mut admin, &mut ledger, &evidence).await;
}

#[tokio::test]
#[ignore = "requires the disposable site-ledger PostgreSQL fixture environment"]
async fn replay_fixed_set_collapses_missing_parents_and_hidden_sidecars() {
    let (database_url, _) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut ledger =
        SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
            .await
            .expect("candidate ledger opens");
    ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .expect("golden event commits with its exact admission sidecar");

    let error = ledger
        .replay_event_set(&[uuid(EVENT_ID)], ReplayMode::ObservedTime)
        .await
        .expect_err("the fixed set omits both causal parents");

    assert!(matches!(error, SiteReplayError::IncompleteEventSet));
    assert_eq!(error.to_string(), "site replay event set is incomplete");
    assert!(!format!("{error:?}").contains(EVENT_ID));

    let hidden_context = SiteEventContext::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(SOURCE_ACTOR_ID),
        "different-purpose",
    )
    .expect("bounded hidden context is valid");
    let mut hidden_ledger = SiteEventLedger::open(&database_url, hidden_context, &registry)
        .await
        .expect("site ledger opens without policy activation");
    let hidden_error = hidden_ledger
        .replay_event_set(&[uuid(EVENT_ID)], ReplayMode::ObservedTime)
        .await
        .expect_err("RLS-hidden sidecars fail closed");

    assert!(matches!(hidden_error, SiteReplayError::IncompleteEventSet));
    assert_eq!(hidden_error.to_string(), error.to_string());
    assert!(!format!("{hidden_error:?}").contains(EVENT_ID));
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn batch_preserves_accepted_duplicate_rejected_and_quarantined_order() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut ledger =
        SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
            .await
            .expect("candidate ledger opens");

    let quarantine_wire = unknown_schema_wire_from_unregistered_actor();
    let receipt = ledger
        .append_local_candidate_batch(&[
            GOLDEN_WIRE,
            GOLDEN_WIRE,
            REJECTED_WIRE,
            quarantine_wire.as_slice(),
        ])
        .await
        .expect("mixed batch commits");
    assert_eq!(receipt.results.len(), 4);
    assert!(matches!(
        receipt.results[0].disposition,
        EventAppendDisposition::Accepted(_)
    ));
    assert!(matches!(
        receipt.results[1].disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    assert_eq!(
        receipt.results[2].disposition,
        EventAppendDisposition::Rejected(EventAppendReason::IntegrityOrSourceRejected)
    );
    assert_eq!(
        receipt.results[3].disposition,
        EventAppendDisposition::Quarantined(EventAppendReason::UnknownSchema)
    );
    assert_eq!(
        durable_counts(&admin_url).await,
        LedgerCounts {
            policies: 1,
            events: 1,
            admissions: 1,
            outbox: 1,
            quarantines: 1,
        }
    );
    let admin = connect(&admin_url).await;
    let claimed_source_actor_id: Uuid = admin
        .query_one(
            "SELECT claimed_source_actor_id FROM engram.event_quarantine",
            &[],
        )
        .await
        .expect("untrusted quarantine metadata remains inspectable by administrators")
        .get(0);
    assert_eq!(claimed_source_actor_id, uuid(UNREGISTERED_SOURCE_ACTOR_ID));
    let labels = admin
        .query_one(
            "SELECT
                claimed_privacy_class::text,
                claimed_retention_class::text,
                privacy_class::text,
                retention_class::text
             FROM engram.event_quarantine",
            &[],
        )
        .await
        .expect("quarantine claim and enforced labels remain distinct");
    assert_eq!(labels.get::<_, String>(0), "PUBLIC");
    assert_eq!(labels.get::<_, String>(1), "DELETE_ON_COMPLETION");
    assert_eq!(labels.get::<_, String>(2), "SAFETY_CRITICAL");
    assert_eq!(labels.get::<_, String>(3), "AUDIT_REQUIRED");
}

#[tokio::test]
async fn no_tls_candidate_rejects_nonlocal_database_endpoints() {
    let registry = [evidence_object_schema_registration()];
    let result = SiteEventLedger::open_local_candidate(
        "postgresql://engram:secret@db.example.com/engram",
        context(),
        &registry,
        policy(POLICY),
    )
    .await;
    assert!(matches!(
        result,
        Err(SiteEventLedgerError::LocalDatabaseRequired)
    ));
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_conflict_is_rejected_without_admission_or_outbox() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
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
                $1, $2, $3, $4,
                NULL, NULL, NULL,
                '2025-01-01T00:00:00Z', '2025-01-01T00:00:00Z', 0,
                1735689600000, 0, decode('00', 'hex'),
                0, 'engram.legacy.conflict', 'legacy-0001',
                decode('00', 'hex'), NULL, decode(repeat('00', 32), 'hex'), NULL,
                'SITE_INTERNAL', 'TASK_WINDOW', ARRAY[$5]::text[]
             )",
            &[
                &uuid(EVENT_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(SOURCE_ACTOR_ID),
                &PURPOSE,
            ],
        )
        .await
        .expect("acceptance probe seeds a conflicting legacy event");

    let registry = [evidence_object_schema_registration()];
    let mut ledger =
        SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
            .await
            .expect("candidate ledger opens");
    let receipt = ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .expect("identity conflict is an ordered event result");
    assert!(matches!(
        receipt.results.as_slice(),
        [result] if result.event_id == Some(uuid(EVENT_ID))
            && result.disposition
                == EventAppendDisposition::Rejected(EventAppendReason::IdentityConflict)
    ));
    assert_eq!(
        durable_counts(&admin_url).await,
        LedgerCounts {
            policies: 1,
            events: 1,
            admissions: 0,
            outbox: 0,
            quarantines: 0,
        }
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn rls_blocks_tenant_site_and_purpose_escape() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut ledger =
        SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
            .await
            .expect("candidate ledger opens");
    ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .expect("fixture append commits");

    let mut app = connect(&database_url).await;
    let expected = LedgerCounts {
        policies: 1,
        events: 1,
        admissions: 1,
        outbox: 1,
        quarantines: 0,
    };
    assert_eq!(
        visible_counts(&mut app, uuid(TENANT_ID), uuid(SITE_ID), PURPOSE).await,
        expected
    );
    for (tenant_id, site_id, purpose) in [
        (
            uuid("01989abc-0000-7000-8000-000000000012"),
            uuid(SITE_ID),
            PURPOSE,
        ),
        (
            uuid(TENANT_ID),
            uuid("01989abc-0000-7000-8000-000000000013"),
            PURPOSE,
        ),
        (uuid(TENANT_ID), uuid(SITE_ID), "wrong-purpose"),
    ] {
        assert_eq!(
            visible_counts(&mut app, tenant_id, site_id, purpose).await,
            LedgerCounts {
                policies: 0,
                events: 0,
                admissions: 0,
                outbox: 0,
                quarantines: 0,
            }
        );
    }

    assert_eq!(durable_counts(&admin_url).await, expected);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn outbox_failure_rolls_back_event_and_admission() {
    let (database_url, admin_url) = database_urls();
    let admin = connect(&admin_url).await;
    admin
        .batch_execute(
            "CREATE FUNCTION public.fail_site_event_outbox()
             RETURNS trigger
             LANGUAGE plpgsql
             AS $function$
             BEGIN
                 RAISE EXCEPTION 'injected outbox failure';
             END
             $function$;
             CREATE TRIGGER fail_site_event_outbox
             BEFORE INSERT ON engram.event_projection_outbox
             FOR EACH ROW EXECUTE FUNCTION public.fail_site_event_outbox();",
        )
        .await
        .expect("acceptance probe installs an outbox failure trigger");

    let registry = [evidence_object_schema_registration()];
    let mut ledger =
        SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
            .await
            .expect("candidate ledger opens");
    assert!(matches!(
        ledger.append_local_candidate_batch(&[GOLDEN_WIRE]).await,
        Err(SiteEventLedgerError::Database)
    ));
    assert_eq!(
        durable_counts(&admin_url).await,
        LedgerCounts {
            policies: 1,
            events: 0,
            admissions: 0,
            outbox: 0,
            quarantines: 0,
        }
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn production_append_fails_closed_without_policy_authority() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open(&database_url, context(), &registry)
        .await
        .expect("production-shaped ledger opens");
    assert!(matches!(
        ledger.append_batch(&[GOLDEN_WIRE]).await,
        Err(SiteEventLedgerError::PolicyAuthorityUnavailable)
    ));
    assert_eq!(
        durable_counts(&admin_url).await,
        LedgerCounts {
            policies: 0,
            events: 0,
            admissions: 0,
            outbox: 0,
            quarantines: 0,
        }
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn local_candidate_is_append_once_and_rejects_rotation() {
    let (database_url, admin_url) = database_urls();
    let registry = [evidence_object_schema_registration()];
    SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
        .await
        .expect("first candidate ledger opens");
    SiteEventLedger::open_local_candidate(&database_url, context(), &registry, policy(POLICY))
        .await
        .expect("the byte-identical candidate reopens idempotently");

    let exact_policy = std::str::from_utf8(POLICY).expect("policy fixture is UTF-8");
    let rotated_bytes = exact_policy
        .replacen("\"policy_epoch\": 1", "\"policy_epoch\": 2", 1)
        .into_bytes();
    assert_ne!(rotated_bytes, POLICY);
    assert!(matches!(
        SiteEventLedger::open_local_candidate(
            &database_url,
            context(),
            &registry,
            policy(&rotated_bytes),
        )
        .await,
        Err(SiteEventLedgerError::InvalidStoredState)
    ));
    assert_eq!(
        durable_counts(&admin_url).await,
        LedgerCounts {
            policies: 1,
            events: 0,
            admissions: 0,
            outbox: 0,
            quarantines: 0,
        }
    );
}
