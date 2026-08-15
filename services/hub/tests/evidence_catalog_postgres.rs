use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use chrono::{DateTime, Utc};
use engram_core::event::{
    EVIDENCE_OBJECT_EVENT_TYPE, EVIDENCE_OBJECT_SCHEMA_VERSION, EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference, HybridLogicalClock,
    PrivacyClass as EventPrivacyClass, RetentionClass,
};
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalogError, EvidenceOperation,
    IndexMcap, LocalSiteMcapCatalog,
};
use engram_mcap_adapter::IndexLimits;
use prost::Message;
use prost_types::{Any, Timestamp};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, NoTls, Transaction};
use uuid::Uuid;

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const EVENT_ID: &str = "01989abc-0000-7000-8000-000000000021";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000022";
const PURPOSE: &str = "fixture";
const ROOT_ID: &str = "fixture-root";
const FIXTURE_NAME: &str = "synthetic-two-channel.mcap";
const MATCH_TIME: u64 = 1_700_000_000_000_000_101;
const EVIDENCE_CAPABILITY: &str = "local-hub-evidence-capability-0123456789";
const LOCAL_POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

#[derive(Clone)]
struct FixturePolicy;

impl EvidenceAccessPolicy for FixturePolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _operation: EvidenceOperation,
        evidence_id: EvidenceId,
    ) -> bool {
        context == &access_context() && evidence_id == evidence_id_value()
    }

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && privacy == PrivacyClass::SensitivePersonal
    }

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && matches!(
                locator,
                StableLocator::Local(local)
                    if local.root_id() == ROOT_ID && local.relative_path() == FIXTURE_NAME
            )
    }
}

struct FixtureDirectory(PathBuf);

impl FixtureDirectory {
    fn copy_mcap() -> Self {
        let root = std::env::temp_dir().join(format!(
            "engram-m1-005-postgres-evidence-{}",
            Uuid::now_v7()
        ));
        fs::create_dir(&root).expect("fixture directory is created");
        fs::copy(source_fixture(), root.join(FIXTURE_NAME))
            .expect("MCAP fixture is copied into the bounded source root");
        Self(root)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    fn mcap(&self) -> PathBuf {
        self.0.join(FIXTURE_NAME)
    }

    fn manifest(&self) -> PathBuf {
        self.0.join("catalog.json")
    }

    fn write_manifest(&self) {
        fs::write(
            self.manifest(),
            serde_json::to_vec_pretty(&serde_json::json!({
                "profile": "engram.local-evidence-catalog/v0",
                "rootId": ROOT_ID,
                "tenantId": TENANT_ID,
                "siteId": SITE_ID,
                "principalId": ACTOR_ID,
                "purpose": PURPOSE,
                "entries": [{
                    "evidenceId": EVIDENCE_ID,
                    "relativePath": FIXTURE_NAME,
                    "contentSha256": hex(fixture_digest().as_bytes()),
                    "privacyClass": "SENSITIVE_PERSONAL"
                }]
            }))
            .expect("manifest serializes"),
        )
        .expect("manifest fixture is written");
    }
}

impl Drop for FixtureDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.manifest());
        let _ = fs::remove_file(self.mcap());
        let _ = fs::remove_dir(&self.0);
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn durable_local_evidence_reopens_after_service_reconnect_and_rejects_changed_bytes() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let fixture = FixtureDirectory::copy_mcap();
    seed_authoritative_parent_and_admitted_event(&admin_url, &fixture.mcap()).await;

    let first = service(&database_url, fixture.root());
    let receipt = first
        .index_mcap(&IndexMcap {
            evidence_id: evidence_id_value(),
            locator: StableLocator::Local(
                LocalLocator::new(ROOT_ID, FIXTURE_NAME).expect("fixed local locator is valid"),
            ),
            expected_content: Some(fixture_digest()),
            privacy: PrivacyClass::SensitivePersonal,
        })
        .await
        .expect("catalog publication commits");
    assert!(!receipt.replayed());
    assert_eq!(receipt.message_count(), 4);
    let initially_opened = first
        .open_event_reference(uuid(EVENT_ID), 0)
        .await
        .expect("the publishing service persists the exact reference binding");
    assert_eq!(initially_opened.messages().len(), 2);
    drop(first);

    let restarted = service(&database_url, fixture.root());
    let opened = restarted
        .open_event_reference(uuid(EVENT_ID), 0)
        .await
        .expect("a reconstructed service reopens the durable exact reference");
    assert_eq!(opened.evidence_id(), evidence_id_value());
    assert_eq!(opened.topic(), "/camera/front/raw");
    assert_eq!(opened.messages().len(), 2);
    assert_eq!(opened.messages()[0].message_order(), 0);
    assert_eq!(opened.messages()[1].message_order(), 2);
    drop(restarted);

    let mut changed = fs::read(fixture.mcap()).expect("copied fixture is readable");
    let original_len = changed.len();
    changed[32] ^= 0x01;
    fs::write(fixture.mcap(), &changed).expect("copied fixture bytes are changed in place");
    assert_eq!(
        fs::metadata(fixture.mcap())
            .expect("changed fixture metadata is readable")
            .len(),
        u64::try_from(original_len).expect("fixture length fits u64")
    );
    assert_eq!(
        service(&database_url, fixture.root())
            .open_event_reference(uuid(EVENT_ID), 0)
            .await,
        Err(EvidenceCatalogError::ContentChanged)
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn running_local_hub_reopens_exact_evidence_after_restart_and_rejects_changed_bytes() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL")
        .expect("site-ledger test URL supplied by harness");
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL")
        .expect("site-ledger admin URL supplied by harness");
    let fixture = FixtureDirectory::copy_mcap();
    fixture.write_manifest();
    seed_authoritative_parent_and_admitted_event(&admin_url, &fixture.mcap()).await;

    let first = HubServer::start(&database_url, &fixture);
    assert_opened(&first.get_evidence(), "first running Hub");
    drop(first);

    let restarted = HubServer::start(&database_url, &fixture);
    assert_opened(&restarted.get_evidence(), "restarted Hub");

    let mut changed = fs::read(fixture.mcap()).expect("copied fixture is readable");
    let original_len = changed.len();
    changed[32] ^= 0x01;
    fs::write(fixture.mcap(), &changed).expect("copied fixture bytes are changed in place");
    assert_eq!(
        fs::metadata(fixture.mcap())
            .expect("changed fixture metadata is readable")
            .len(),
        u64::try_from(original_len).expect("fixture length fits u64")
    );

    let response = restarted.get_evidence();
    assert_eq!(response.status, 409);
    assert!(response.headers.contains("cache-control: no-store"));
    assert_eq!(response.json["error"]["code"], "ENGRAM_EVIDENCE_CHANGED");
    assert!(response.json.get("messages").is_none());
}

fn assert_opened(response: &HttpResponse, phase: &str) {
    assert_eq!(response.status, 200, "{phase}: {}", response.json);
    assert!(response.headers.contains("cache-control: no-store"));
    assert_eq!(response.json["event_id"], EVENT_ID);
    assert_eq!(response.json["reference_ordinal"], "0");
    assert_eq!(response.json["evidence_id"], EVIDENCE_ID);
    assert_eq!(response.json["topic"], "/camera/front/raw");
    assert_eq!(response.json["messages"].as_array().unwrap().len(), 2);
    assert_eq!(response.json["messages"][0]["message_ordinal"], "0");
    assert_eq!(response.json["messages"][1]["message_ordinal"], "2");
    assert!(response.json.get("locator").is_none());
}

struct HttpResponse {
    status: u16,
    headers: String,
    json: Value,
}

struct HubServer {
    child: Child,
    http_address: SocketAddr,
    stdout_thread: Option<thread::JoinHandle<()>>,
}

impl HubServer {
    fn start(database_url: &str, fixture: &FixtureDirectory) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_engram-hub-local"))
            .env("ENGRAM_HUB_LOCAL_DATABASE_URL", database_url)
            .env("ENGRAM_HUB_LOCAL_GRPC_BIND", "127.0.0.1:0")
            .env("ENGRAM_HUB_LOCAL_HTTP_BIND", "127.0.0.1:0")
            .env("ENGRAM_HUB_LOCAL_TENANT_ID", TENANT_ID)
            .env("ENGRAM_HUB_LOCAL_SITE_ID", SITE_ID)
            .env("ENGRAM_HUB_LOCAL_PRINCIPAL_ID", ACTOR_ID)
            .env(
                "ENGRAM_HUB_LOCAL_ROBOT_ID",
                "01989abc-0000-7000-8000-000000000005",
            )
            .env(
                "ENGRAM_HUB_LOCAL_ROBOT_BOOT_ID",
                "01989abc-0000-7000-8000-000000000006",
            )
            .env("ENGRAM_HUB_LOCAL_PURPOSE", PURPOSE)
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST", fixture.manifest())
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", fixture.root())
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY", EVIDENCE_CAPABILITY)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("local Hub process starts");
        let stdout = child.stdout.take().expect("Hub stdout is piped");
        let (line_tx, line_rx) = mpsc::channel();
        let stdout_thread = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if line_tx.send(line).is_err() {
                    break;
                }
            }
        });
        for _ in 0..250 {
            match line_rx.recv_timeout(Duration::from_millis(20)) {
                Ok(Ok(line)) => {
                    if let Some(address) = line.strip_prefix("http=http://") {
                        let http_address = address
                            .parse::<SocketAddr>()
                            .expect("Hub prints a literal HTTP address");
                        return Self {
                            child,
                            http_address,
                            stdout_thread: Some(stdout_thread),
                        };
                    }
                }
                Ok(Err(error)) => panic!("local Hub stdout failed: {error}"),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }
            if let Some(status) = child.try_wait().expect("Hub process state is readable") {
                let diagnostics = child_stderr(&mut child);
                let _ = stdout_thread.join();
                panic!("local Hub exited before readiness: {status}: {diagnostics}");
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        let diagnostics = child_stderr(&mut child);
        let _ = stdout_thread.join();
        panic!("local Hub did not announce HTTP readiness: {diagnostics}");
    }

    fn get_evidence(&self) -> HttpResponse {
        let mut stream = TcpStream::connect(self.http_address).expect("Hub HTTP socket opens");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("HTTP read timeout is configured");
        write!(
            stream,
            "GET /v1/events/{EVENT_ID}/evidence/0 HTTP/1.1\r\nHost: {}\r\nX-Engram-Evidence-Capability: {EVIDENCE_CAPABILITY}\r\nConnection: close\r\n\r\n",
            self.http_address
        )
        .expect("HTTP request headers are written");
        stream.flush().expect("HTTP request is flushed");
        let mut wire = Vec::new();
        stream
            .read_to_end(&mut wire)
            .expect("HTTP response is read");
        let split = wire
            .windows(4)
            .position(|part| part == b"\r\n\r\n")
            .expect("HTTP response contains a header boundary");
        let headers = String::from_utf8(wire[..split].to_vec())
            .expect("HTTP headers are UTF-8")
            .to_ascii_lowercase();
        let status = headers
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|value| value.parse::<u16>().ok())
            .expect("HTTP response has a numeric status");
        let json = serde_json::from_slice(&wire[split + 4..]).expect("HTTP body is JSON");
        HttpResponse {
            status,
            headers,
            json,
        }
    }
}

impl Drop for HubServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(stdout_thread) = self.stdout_thread.take() {
            let _ = stdout_thread.join();
        }
    }
}

fn child_stderr(child: &mut Child) -> String {
    let mut diagnostics = String::new();
    if let Some(mut stderr) = child.stderr.take() {
        let _ = stderr.read_to_string(&mut diagnostics);
    }
    diagnostics
}

fn service(database_url: &str, root: &Path) -> LocalSiteMcapCatalog<FixturePolicy> {
    LocalSiteMcapCatalog::new(
        database_url,
        access_context(),
        ROOT_ID,
        root,
        fixture_limits(),
        FixturePolicy,
    )
    .expect("local site MCAP catalog configuration is valid")
}

async fn seed_authoritative_parent_and_admitted_event(admin_url: &str, mcap_path: &Path) {
    let file_bytes = fs::metadata(mcap_path)
        .expect("copied fixture metadata is readable")
        .len();
    let event = fixture_event(file_bytes);
    let wire = event.encode_to_vec();
    let wire_sha256: [u8; 32] = Sha256::digest(&wire).into();
    let mut integrity_receipt = vec![0_u8; 125];
    integrity_receipt[0] = 1;
    integrity_receipt[33..65].copy_from_slice(&wire_sha256);
    let exact_policy = LOCAL_POLICY;
    let policy_sha256: [u8; 32] = Sha256::digest(exact_policy).into();
    let mut policy_receipt = vec![0_u8; 42];
    policy_receipt[0] = 1;
    policy_receipt[1..33].copy_from_slice(&policy_sha256);
    policy_receipt[41] = 1;
    let mut client = connect(admin_url).await;
    let transaction = client
        .transaction()
        .await
        .expect("fixture transaction opens");
    seed_policy(&transaction, &policy_sha256, exact_policy).await;
    seed_event(&transaction, &event).await;
    seed_admission(
        &transaction,
        &event,
        &wire,
        &integrity_receipt,
        &policy_receipt,
        &policy_sha256,
    )
    .await;
    seed_evidence_parent(&transaction, file_bytes).await;
    transaction
        .commit()
        .await
        .expect("fixture prerequisites commit");
}

async fn seed_policy(transaction: &Transaction<'_>, policy_sha256: &[u8; 32], policy: &[u8]) {
    transaction
        .execute(
            "INSERT INTO engram.site_event_local_policy (
                tenant_id, site_id, policy_snapshot_sha256, policy_epoch,
                exact_policy, purpose_scope
             ) VALUES ($1, $2, $3, 1, $4, ARRAY[$5]::text[])",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &policy_sha256.as_slice(),
                &policy,
                &PURPOSE,
            ],
        )
        .await
        .expect("local policy prerequisite is seeded");
}

async fn seed_event(transaction: &Transaction<'_>, event: &EventEnvelope) {
    let payload = event.payload.as_ref().expect("fixture payload is present");
    let observed = datetime(
        event
            .observed_at
            .as_ref()
            .expect("fixture observed time exists"),
    );
    let recorded = datetime(
        event
            .recorded_at
            .as_ref()
            .expect("fixture recorded time exists"),
    );
    let hlc = event.hlc.as_ref().expect("fixture HLC exists");
    transaction
        .execute(
            "INSERT INTO engram.events (
                event_id, tenant_id, site_id, source_actor_id, observed_at,
                recorded_at, clock_uncertainty_ms, hlc_physical_ms, hlc_logical,
                hlc_node_id, hlc_source_clock_uncertainty_ms, event_type,
                schema_version, payload, content_hash, privacy_class,
                retention_class, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9,
                $10, $11, $12, $13, $14, $15, 'SENSITIVE_PERSONAL',
                'AUDIT_REQUIRED', ARRAY[$16]::text[]
             )",
            &[
                &uuid(EVENT_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(ACTOR_ID),
                &observed,
                &recorded,
                &i64::from(event.clock_uncertainty_ms),
                &hlc.physical_time_ms,
                &i64::from(hlc.logical_counter),
                &hlc.node_id,
                &i64::from(hlc.source_clock_uncertainty_ms),
                &event.event_type,
                &event.schema_version,
                &payload.value,
                &event.content_hash,
                &PURPOSE,
            ],
        )
        .await
        .expect("event prerequisite is seeded");
}

async fn seed_admission(
    transaction: &Transaction<'_>,
    event: &EventEnvelope,
    wire: &[u8],
    integrity_receipt: &[u8],
    policy_receipt: &[u8],
    policy_sha256: &[u8; 32],
) {
    let payload = event.payload.as_ref().expect("fixture payload is present");
    let observed = event
        .observed_at
        .as_ref()
        .expect("fixture observed time exists");
    let recorded = event
        .recorded_at
        .as_ref()
        .expect("fixture recorded time exists");
    transaction
        .execute(
            "INSERT INTO engram.event_admission_records (
                event_id, tenant_id, site_id, observed_at_seconds,
                observed_at_nanos, recorded_at_seconds, recorded_at_nanos,
                payload_type_url, protobuf, schema_receipt, integrity_profile,
                integrity_receipt, source_policy_profile, source_policy_receipt,
                policy_snapshot_sha256, policy_epoch, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6, $7,
                $8, $9, $10,
                'fixture-integrity', $11, 'fixture-policy', $12, $13, 1,
                ARRAY[$14]::text[]
             )",
            &[
                &uuid(EVENT_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &observed.seconds,
                &observed.nanos,
                &recorded.seconds,
                &recorded.nanos,
                &payload.type_url,
                &wire,
                &vec![1_u8; 161],
                &integrity_receipt,
                &policy_receipt,
                &policy_sha256.as_slice(),
                &PURPOSE,
            ],
        )
        .await
        .expect("exact admitted event prerequisite is seeded");
}

async fn seed_evidence_parent(transaction: &Transaction<'_>, file_bytes: u64) {
    let file_bytes = file_bytes.to_string();
    transaction
        .execute(
            "INSERT INTO engram.evidence_objects (
                evidence_id, tenant_id, site_id, kind, uri, mime_type,
                byte_size, sha256, created_at, retention_class, privacy_class,
                source_actor_id, purpose_scope
             ) VALUES (
                $1, $2, $3, 'MCAP', 'engram://fixture/evidence',
                'application/mcap', $4::text::numeric, $5, to_timestamp(1700000000),
                'AUDIT_REQUIRED', 'SENSITIVE_PERSONAL', $6, ARRAY[$7]::text[]
             )",
            &[
                &uuid(EVIDENCE_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &file_bytes,
                &fixture_digest().as_bytes().as_slice(),
                &uuid(ACTOR_ID),
                &PURPOSE,
            ],
        )
        .await
        .expect("authoritative evidence parent is seeded");
}

fn datetime(timestamp: &Timestamp) -> DateTime<Utc> {
    DateTime::from_timestamp(
        timestamp.seconds,
        u32::try_from(timestamp.nanos).expect("fixture nanos are nonnegative"),
    )
    .expect("fixture timestamp is in the supported range")
}

async fn connect(database_url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .expect("PostgreSQL fixture connection opens");
    tokio::spawn(async move {
        let _ = connection.await;
    });
    client
}

fn fixture_event(file_bytes: u64) -> EventEnvelope {
    let evidence = EvidenceObject {
        evidence_id: uuid(EVIDENCE_ID).as_bytes().to_vec(),
        site_id: uuid(SITE_ID).as_bytes().to_vec(),
        kind: EvidenceKind::Mcap as i32,
        uri: "engram://fixture/evidence".to_owned(),
        mime_type: "application/mcap".to_owned(),
        byte_size: file_bytes,
        sha256: fixture_digest().as_bytes().to_vec(),
        created_at: Some(timestamp(1_700_000_000_000_000_000)),
        encrypted: false,
        key_reference: Vec::new(),
        retention_class: RetentionClass::AuditRequired as i32,
        privacy_class: EventPrivacyClass::SensitivePersonal as i32,
        source_actor_id: uuid(ACTOR_ID).as_bytes().to_vec(),
        metadata: None,
    };
    EventEnvelope {
        event_id: uuid(EVENT_ID).as_bytes().to_vec(),
        tenant_id: uuid(TENANT_ID).as_bytes().to_vec(),
        site_id: uuid(SITE_ID).as_bytes().to_vec(),
        source_actor_id: uuid(ACTOR_ID).as_bytes().to_vec(),
        observed_at: Some(timestamp(1_700_000_000_000_000_000)),
        recorded_at: Some(timestamp(1_700_000_001_000_000_000)),
        clock_uncertainty_ms: 0,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: 1_700_000_000_000,
            logical_counter: 0,
            node_id: b"fixture-node".to_vec(),
            source_clock_uncertainty_ms: 0,
        }),
        event_type: EVIDENCE_OBJECT_EVENT_TYPE.to_owned(),
        schema_version: EVIDENCE_OBJECT_SCHEMA_VERSION.to_owned(),
        payload: Some(Any {
            type_url: EVIDENCE_OBJECT_TYPE_URL.to_owned(),
            value: evidence.encode_to_vec(),
        }),
        evidence_refs: vec![EvidenceReference {
            evidence_id: uuid(EVIDENCE_ID).as_bytes().to_vec(),
            start_time: Some(timestamp(MATCH_TIME)),
            channel_or_topic: "/camera/front/raw".to_owned(),
            ..EvidenceReference::default()
        }],
        content_hash: vec![0x61; 32],
        privacy_class: EventPrivacyClass::SensitivePersonal as i32,
        retention_class: RetentionClass::AuditRequired as i32,
        ..EventEnvelope::default()
    }
}

fn access_context() -> EvidenceAccessContext {
    EvidenceAccessContext::new(
        *uuid(TENANT_ID).as_bytes(),
        *uuid(SITE_ID).as_bytes(),
        *uuid(ACTOR_ID).as_bytes(),
        PURPOSE,
    )
    .expect("fixed access context is valid")
}

fn evidence_id_value() -> EvidenceId {
    EvidenceId::new(*uuid(EVIDENCE_ID).as_bytes())
}

fn timestamp(value: u64) -> Timestamp {
    Timestamp {
        seconds: i64::try_from(value / 1_000_000_000).expect("fixture seconds fit"),
        nanos: i32::try_from(value % 1_000_000_000).expect("fixture nanos fit"),
    }
}

fn source_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../adapters/mcap/fixtures")
        .join(FIXTURE_NAME)
}

fn fixture_digest() -> ContentSha256 {
    ContentSha256::from_bytes([
        0x24, 0xca, 0x1e, 0x65, 0xa0, 0x61, 0x64, 0xe3, 0xaf, 0x1b, 0x49, 0xf8, 0x6b, 0xf2, 0xad,
        0x85, 0x18, 0x88, 0x91, 0x58, 0x82, 0xa1, 0x34, 0xb3, 0xfa, 0x3c, 0x14, 0x0d, 0x39, 0x7e,
        0x91, 0x87,
    ])
}

fn hex(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(encoded, "{byte:02x}").expect("writing to String cannot fail");
    }
    encoded
}

fn fixture_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 64 * 1_024 * 1_024,
        max_record_bytes: 16 * 1_024 * 1_024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1_024 * 1_024,
        max_total_decoded_chunk_bytes: 256 * 1_024 * 1_024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1_024 * 1_024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1_024 * 1_024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1_024 * 1_024,
        max_string_bytes: 64 * 1_024,
        max_attachment_records: 1_024,
    }
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("fixed UUID is valid")
}
