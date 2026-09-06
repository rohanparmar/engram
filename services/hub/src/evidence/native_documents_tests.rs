use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use engram_evidence::{EvidenceId, PrivacyClass, StableLocator};
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::events::{scope_transaction, SiteEventContext, SiteEventLedger};
use engram_core::event::{
    SchemaAdmission, EVIDENCE_OBJECT_EVENT_TYPE, EVIDENCE_OBJECT_SCHEMA_VERSION,
    EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::homewalk_admission::source_schema_registrations;
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference, HomewalkNativeDocument,
    HomewalkNativeDocumentRole, HomewalkSourceSelection, PrivacyClass as WirePrivacy,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;

use super::native_documents::{LocalNativeDocumentReader, NativeDocumentReadError};
use super::{EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation};

const DOCUMENT: &[u8] = b"{\"native\":\"exact retained bytes, not qualification\"}\n";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000088";

fn id(last: &str) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{last}")).unwrap()
}

fn context() -> EvidenceAccessContext {
    EvidenceAccessContext::new(
        *id("000000000002").as_bytes(),
        *id("000000000003").as_bytes(),
        *id("000000000004").as_bytes(),
        "fixture",
    )
    .unwrap()
}

#[derive(Clone)]
struct Allowed;

impl EvidenceAccessPolicy for Allowed {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        context == &self::context()
            && evidence.as_bytes() == Uuid::parse_str(EVIDENCE_ID).unwrap().as_bytes()
    }

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence)
            && privacy == PrivacyClass::SiteInternal
    }

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence)
            && matches!(locator, StableLocator::Local(local)
                if local.root_id() == "native-fixture" && ["document.json", "sub/document.json"].contains(&local.relative_path()))
    }
}

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("engram-native-document-{}", Uuid::now_v7()));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("document.json"), DOCUMENT).unwrap();
        Self(path)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn manifest() -> serde_json::Value {
    serde_json::json!({
        "profile":"engram.local-native-documents/v1",
        "root_id":"native-fixture",
        "tenant_id":id("000000000002").to_string(), "site_id":id("000000000003").to_string(),
        "actor_id":id("000000000004").to_string(), "purpose":"fixture",
        "maximum_document_bytes":1024,
        "entries":[{"evidence_id":EVIDENCE_ID,"relative_path":"document.json"}]
    })
}

#[test]
fn native_document_manifest_is_closed_scoped_and_path_bounded() {
    let directory = Directory::new();
    let open = |body: &serde_json::Value| {
        LocalNativeDocumentReader::from_manifest(
            &serde_json::to_vec(body).unwrap(),
            context(),
            &directory.0,
            Allowed,
        )
    };
    assert!(open(&manifest()).is_ok());
    for (field, value) in [
        (
            "profile",
            serde_json::json!("engram.local-native-documents/v2"),
        ),
        ("actor_id", serde_json::json!(Uuid::now_v7().to_string())),
        ("maximum_document_bytes", serde_json::json!(0)),
        ("maximum_document_bytes", serde_json::json!(268_435_457_u64)),
        ("entries", serde_json::json!([])),
        ("allow_symlinks", serde_json::json!(true)),
    ] {
        let mut changed = manifest();
        changed[field] = value;
        assert!(open(&changed).is_err(), "closed manifest field {field}");
    }
    for path in [
        "../document.json",
        "/document.json",
        "x/../document.json",
        "https://x/a",
    ] {
        let mut changed = manifest();
        changed["entries"][0]["relative_path"] = serde_json::json!(path);
        assert!(open(&changed).is_err(), "unsafe manifest path");
    }
    let mut duplicate = manifest();
    let entry = duplicate["entries"][0].clone();
    duplicate["entries"].as_array_mut().unwrap().push(entry);
    assert!(open(&duplicate).is_err());
    assert!(matches!(
        LocalNativeDocumentReader::from_manifest(
            &vec![b' '; 1_048_577],
            context(),
            &directory.0,
            Allowed
        ),
        Err(NativeDocumentReadError::InvalidConfiguration)
    ));
    let linked = directory.0.join("linked-root");
    std::os::unix::fs::symlink(&directory.0, &linked).unwrap();
    assert!(LocalNativeDocumentReader::from_manifest(
        &serde_json::to_vec(&manifest()).unwrap(),
        context(),
        &linked,
        Allowed
    )
    .is_err());
}

fn signed_document() -> (
    Vec<u8>,
    HomewalkNativeDocument,
    SourceAdmissionPolicySnapshot,
) {
    use std::fmt::Write;
    let signing = ed25519_dalek::SigningKey::from_bytes(&[77; 32]);
    let mut public_key = String::new();
    for byte in signing.verifying_key().as_bytes() {
        write!(&mut public_key, "{byte:02x}").unwrap();
    }
    let mut policy: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    policy["sources"] = serde_json::json!([{
        "tenant_id":id("000000000002").simple().to_string(),
        "site_id":id("000000000003").simple().to_string(),
        "source_actor_id":id("000000000004").simple().to_string(),
        "allowed_event_types":[EVIDENCE_OBJECT_EVENT_TYPE],
        "keys":[{"public_key":public_key,"not_before":{"seconds":1_700_000_000,"nanos":0},
            "not_after":{"seconds":1_900_000_000,"nanos":0},"lifecycle":"ACTIVE"}]
    }]);
    let policy = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&policy).unwrap().into_boxed_slice(),
    )
    .unwrap();
    let mut event = EventEnvelope::decode(
        include_bytes!("../../../../tests/fixtures/golden_event.pb").as_slice(),
    )
    .unwrap();
    event.event_id = Uuid::now_v7().as_bytes().to_vec();
    event.robot_id.clear();
    event.robot_boot_id.clear();
    event.source_sequence = None;
    event.causal_parent_ids.clear();
    event.content_hash.clear();
    event.signature = None;
    event.event_type = EVIDENCE_OBJECT_EVENT_TYPE.into();
    event.schema_version = EVIDENCE_OBJECT_SCHEMA_VERSION.into();
    event.privacy_class = WirePrivacy::SiteInternal as i32;
    let evidence_id = Uuid::parse_str(EVIDENCE_ID).unwrap().as_bytes().to_vec();
    let digest = Sha256::digest(DOCUMENT).to_vec();
    event.evidence_refs = vec![EvidenceReference {
        evidence_id: evidence_id.clone(),
        ..Default::default()
    }];
    let object = EvidenceObject {
        evidence_id,
        site_id: event.site_id.clone(),
        kind: EvidenceKind::Document as i32,
        uri: "engram://native-fixture/document".into(),
        mime_type: "application/json".into(),
        byte_size: DOCUMENT.len() as u64,
        sha256: digest.clone(),
        created_at: event.observed_at,
        retention_class: event.retention_class,
        privacy_class: event.privacy_class,
        source_actor_id: event.source_actor_id.clone(),
        ..Default::default()
    };
    event.payload = Some(prost_types::Any {
        type_url: EVIDENCE_OBJECT_TYPE_URL.into(),
        value: object.encode_to_vec(),
    });
    let wire = event.encode_to_vec();
    let validated = SchemaAdmission::new(source_schema_registrations())
        .unwrap()
        .decode(&wire)
        .unwrap();
    let wire = sign(
        &validated,
        &SigningKeyRecord::new(
            &signing,
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec();
    let document = HomewalkNativeDocument {
        role: HomewalkNativeDocumentRole::SessionManifest as i32,
        source: Some(HomewalkSourceSelection {
            event_id: event.event_id,
            evidence_ref_ordinal: Some(0),
        }),
        exact_sha256: digest,
        byte_count: DOCUMENT.len() as u64,
    };
    (wire, document, policy)
}

fn event_context() -> SiteEventContext {
    SiteEventContext::new(
        id("000000000002"),
        id("000000000003"),
        id("000000000004"),
        "fixture",
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn native_document_reads_exact_signed_whole_objects_without_effects() {
    let directory = Directory::new();
    let (wire, document, policy) = signed_document();
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let mut ledger = SiteEventLedger::open_local_candidate(
        &database,
        event_context(),
        source_schema_registrations(),
        policy,
    )
    .await
    .unwrap();
    let result = ledger.append_local_candidate_batch(&[&wire]).await.unwrap();
    assert!(matches!(
        result.results[0].disposition,
        crate::events::EventAppendDisposition::Accepted(_)
    ));
    let reader = LocalNativeDocumentReader::from_manifest(
        &serde_json::to_vec(&manifest()).unwrap(),
        context(),
        &directory.0,
        Allowed,
    )
    .unwrap();
    let tx = ledger.client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let observed = reader
        .read_in_transaction(&tx, &context(), &document, &wire)
        .await
        .unwrap();
    assert_eq!(observed.bytes(), DOCUMENT);
    assert_eq!(observed.sha256(), Sha256::digest(DOCUMENT).as_slice());
    assert_eq!(observed.byte_count(), DOCUMENT.len() as u64);
    assert_eq!(observed.role(), HomewalkNativeDocumentRole::SessionManifest);
    assert_eq!(observed.source(), document.source.as_ref().unwrap());
    assert_eq!(
        format!("{observed:?}"),
        "VerifiedNativeDocumentBytes([REDACTED])"
    );
    let member = engram_core::proto::HomewalkNativeMemberBinding {
        source: document.source.clone(),
        manifest_artifact_id: "observed-anchor-fixture".into(),
        exact_sha256: document.exact_sha256.clone(),
        byte_count: document.byte_count,
    };
    let member_bytes = reader
        .read_member_in_transaction(&tx, &context(), &member, &wire)
        .await
        .unwrap();
    assert_eq!(member_bytes.bytes(), DOCUMENT);
    assert_eq!(member_bytes.sha256(), observed.sha256());
    assert_eq!(member_bytes.byte_count(), document.byte_count);
    assert_eq!(member_bytes.source(), member.source.as_ref().unwrap());
    assert_eq!(
        member_bytes.manifest_artifact_id(),
        "observed-anchor-fixture"
    );
    assert_eq!(
        format!("{member_bytes:?}"),
        "VerifiedNativeMemberBytes([REDACTED])"
    );
    let mut opaque_member = member;
    opaque_member.manifest_artifact_id = " observed anchor fixture ".into();
    let opaque_bytes = reader
        .read_member_in_transaction(&tx, &context(), &opaque_member, &wire)
        .await
        .unwrap();
    assert_eq!(
        opaque_bytes.manifest_artifact_id(),
        " observed anchor fixture "
    );
    let counts = tx.query_one("SELECT (SELECT count(*) FROM engram.events),(SELECT count(*) FROM engram.evidence_objects),(SELECT count(*) FROM engram.claims)", &[]).await.unwrap();
    assert_eq!(
        (
            counts.get::<_, i64>(0),
            counts.get::<_, i64>(1),
            counts.get::<_, i64>(2)
        ),
        (1, 1, 0)
    );
    tx.rollback().await.unwrap();
    assert_restrictive_isolation_is_denied(&mut ledger, &reader, &document, &wire).await;
}

async fn assert_restrictive_isolation_is_denied(
    ledger: &mut SiteEventLedger<'_>,
    reader: &LocalNativeDocumentReader<Allowed>,
    document: &HomewalkNativeDocument,
    wire: &[u8],
) {
    for isolation in [
        tokio_postgres::IsolationLevel::RepeatableRead,
        tokio_postgres::IsolationLevel::Serializable,
    ] {
        let tx = ledger
            .client
            .build_transaction()
            .isolation_level(isolation)
            .start()
            .await
            .unwrap();
        scope_transaction(&tx, &event_context()).await.unwrap();
        assert_eq!(
            reader
                .read_in_transaction(&tx, &context(), document, wire)
                .await
                .unwrap_err(),
            NativeDocumentReadError::ScopeMismatch
        );
        tx.rollback().await.unwrap();
    }
}

struct RevokedAfterRead(AtomicUsize);

impl EvidenceAccessPolicy for RevokedAfterRead {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst) == 0
            && Allowed.authorize_catalog_lookup(context, operation, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        Allowed.authorize(context, operation, evidence, privacy)
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        Allowed.authorize_source(context, operation, evidence, locator)
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn native_document_rejects_changed_sources_scope_and_revoked_policy() {
    let directory = Directory::new();
    let (wire, document, policy) = signed_document();
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let mut ledger = SiteEventLedger::open_local_candidate(
        &database,
        event_context(),
        source_schema_registrations(),
        policy,
    )
    .await
    .unwrap();
    assert!(matches!(
        ledger
            .append_local_candidate_batch(&[&wire])
            .await
            .unwrap()
            .results[0]
            .disposition,
        crate::events::EventAppendDisposition::Accepted(_)
    ));
    let config = serde_json::to_vec(&manifest()).unwrap();
    let reader =
        LocalNativeDocumentReader::from_manifest(&config, context(), &directory.0, Allowed)
            .unwrap();
    let tx = ledger.client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    assert!(reader
        .read_in_transaction(&tx, &context(), &document, &wire)
        .await
        .is_ok());
    assert_source_bindings_and_context(&reader, &tx, &document, &wire).await;
    assert_current_policy_and_changed_files(&reader, &tx, &document, &wire, &directory).await;
    assert_confined_file_reads(&reader, &tx, &document, &wire, &directory).await;
    assert_document_limits(&reader, &tx, &document, &wire, &directory).await;
    assert!(reader
        .read_in_transaction(&tx, &context(), &document, &wire)
        .await
        .is_ok());
    tx.rollback().await.unwrap();
}

async fn assert_source_bindings_and_context(
    reader: &LocalNativeDocumentReader<Allowed>,
    tx: &tokio_postgres::Transaction<'_>,
    document: &HomewalkNativeDocument,
    wire: &[u8],
) {
    for mutation in 0..4 {
        let mut changed = document.clone();
        match mutation {
            0 => changed.exact_sha256[0] ^= 1,
            1 => changed.byte_count += 1,
            2 => changed.source.as_mut().unwrap().evidence_ref_ordinal = Some(1),
            3 => changed.role = 999,
            _ => unreachable!(),
        }
        assert_eq!(
            reader
                .read_in_transaction(tx, &context(), &changed, wire)
                .await
                .unwrap_err(),
            NativeDocumentReadError::InvalidReference
        );
    }
    let mut selected = EventEnvelope::decode(wire).unwrap();
    selected.evidence_refs[0].channel_or_topic = "not-a-whole-document".into();
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), document, &selected.encode_to_vec())
            .await
            .unwrap_err(),
        NativeDocumentReadError::InvalidReference
    );
    let mut altered_wire = EventEnvelope::decode(wire).unwrap();
    altered_wire.clock_uncertainty_ms += 1;
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), document, &altered_wire.encode_to_vec())
            .await
            .unwrap_err(),
        NativeDocumentReadError::InvalidReference
    );
    let mut wrong_context = context();
    wrong_context = EvidenceAccessContext::new(
        *wrong_context.tenant_id(),
        *wrong_context.site_id(),
        *id("000000000005").as_bytes(),
        wrong_context.purpose(),
    )
    .unwrap();
    assert_eq!(
        reader
            .read_in_transaction(tx, &wrong_context, document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::ScopeMismatch
    );
    tx.query_one(
        "SELECT set_config('engram.actor_id',$1,true)",
        &[&id("000000000005").to_string()],
    )
    .await
    .unwrap();
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::ScopeMismatch
    );
    scope_transaction(tx, &event_context()).await.unwrap();
}

async fn assert_current_policy_and_changed_files(
    reader: &LocalNativeDocumentReader<Allowed>,
    tx: &tokio_postgres::Transaction<'_>,
    document: &HomewalkNativeDocument,
    wire: &[u8],
    directory: &Directory,
) {
    let config = serde_json::to_vec(&manifest()).unwrap();
    let revoked = LocalNativeDocumentReader::from_manifest(
        &config,
        context(),
        &directory.0,
        RevokedAfterRead(AtomicUsize::new(0)),
    )
    .unwrap();
    assert_eq!(
        revoked
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::PolicyDenied
    );
    fs::write(
        directory.0.join("document.json"),
        vec![b'x'; DOCUMENT.len()],
    )
    .unwrap();
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::ContentChanged
    );
    fs::remove_file(directory.0.join("document.json")).unwrap();
    let denied = LocalNativeDocumentReader::from_manifest(
        &config,
        context(),
        &directory.0,
        super::DenyAllEvidencePolicy,
    )
    .unwrap();
    assert_eq!(
        denied
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::PolicyDenied
    );
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::SourceUnavailable
    );
}

async fn assert_confined_file_reads(
    reader: &LocalNativeDocumentReader<Allowed>,
    tx: &tokio_postgres::Transaction<'_>,
    document: &HomewalkNativeDocument,
    wire: &[u8],
    directory: &Directory,
) {
    let outside = Directory::new();
    std::os::unix::fs::symlink(
        outside.0.join("document.json"),
        directory.0.join("document.json"),
    )
    .unwrap();
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::SourceUnavailable
    );
    let mut nested_manifest = manifest();
    nested_manifest["entries"][0]["relative_path"] = serde_json::json!("sub/document.json");
    std::os::unix::fs::symlink(&outside.0, directory.0.join("sub")).unwrap();
    let nested = LocalNativeDocumentReader::from_manifest(
        &serde_json::to_vec(&nested_manifest).unwrap(),
        context(),
        &directory.0,
        Allowed,
    )
    .unwrap();
    assert_eq!(
        nested
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::SourceUnavailable
    );
    fs::remove_file(directory.0.join("document.json")).unwrap();
    fs::create_dir(directory.0.join("document.json")).unwrap();
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::ContentChanged
    );
    fs::remove_dir(directory.0.join("document.json")).unwrap();
    fs::write(directory.0.join("document.json"), DOCUMENT).unwrap();
}

async fn assert_document_limits(
    reader: &LocalNativeDocumentReader<Allowed>,
    tx: &tokio_postgres::Transaction<'_>,
    document: &HomewalkNativeDocument,
    wire: &[u8],
    directory: &Directory,
) {
    let mut limited = manifest();
    limited["maximum_document_bytes"] = serde_json::json!(DOCUMENT.len() - 1);
    let limited = LocalNativeDocumentReader::from_manifest(
        &serde_json::to_vec(&limited).unwrap(),
        context(),
        &directory.0,
        Allowed,
    )
    .unwrap();
    assert_eq!(
        limited
            .read_in_transaction(tx, &context(), document, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::ResourceLimit
    );
    let mut archive = document.clone();
    archive.role = HomewalkNativeDocumentRole::Archive as i32;
    archive.byte_count = 67_108_865;
    assert_eq!(
        reader
            .read_in_transaction(tx, &context(), &archive, wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::ResourceLimit
    );
}

struct HideAfterRead {
    calls: AtomicUsize,
    admin_url: String,
}

impl EvidenceAccessPolicy for HideAfterRead {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 1 {
            // The second policy evaluation is after the actual file read. A
            // separate committed database change must be visible to the reader's
            // subsequent relational check; returning true is not proof of access.
            let database = self.admin_url.clone();
            let (send, receive) = std::sync::mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                runtime.block_on(async {
                    let (client, connection) =
                        tokio_postgres::connect(&database, tokio_postgres::NoTls)
                            .await
                            .unwrap();
                    tokio::spawn(connection);
                    tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        client.execute(
                            "UPDATE engram.native_document_visibility SET visible=false",
                            &[],
                        ),
                    )
                    .await
                    .unwrap()
                    .unwrap();
                    send.send(()).unwrap();
                });
            });
            receive
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
        }
        Allowed.authorize_catalog_lookup(context, operation, evidence)
    }

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        Allowed.authorize(context, operation, evidence, privacy)
    }

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        Allowed.authorize_source(context, operation, evidence, locator)
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn native_document_rechecks_relational_visibility_after_read() {
    let directory = Directory::new();
    let (wire, document, policy) = signed_document();
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(&admin_url, tokio_postgres::NoTls)
        .await
        .unwrap();
    tokio::spawn(connection);
    let mut ledger = SiteEventLedger::open_local_candidate(
        &database,
        event_context(),
        source_schema_registrations(),
        policy,
    )
    .await
    .unwrap();
    ledger.append_local_candidate_batch(&[&wire]).await.unwrap();
    admin
        .batch_execute(
            "CREATE TABLE engram.native_document_visibility(visible boolean NOT NULL);
        INSERT INTO engram.native_document_visibility VALUES(true);
        GRANT SELECT ON engram.native_document_visibility TO engram_app;
        CREATE POLICY native_document_test_visibility ON engram.evidence_objects
        AS RESTRICTIVE FOR SELECT TO engram_app
        USING ((SELECT visible FROM engram.native_document_visibility))",
        )
        .await
        .unwrap();
    let reader = LocalNativeDocumentReader::from_manifest(
        &serde_json::to_vec(&manifest()).unwrap(),
        context(),
        &directory.0,
        HideAfterRead {
            calls: AtomicUsize::new(0),
            admin_url,
        },
    )
    .unwrap();
    let tx = ledger.client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    assert_eq!(
        reader
            .read_in_transaction(&tx, &context(), &document, &wire)
            .await
            .unwrap_err(),
        NativeDocumentReadError::NotFound
    );
    let visible: bool = admin
        .query_one("SELECT visible FROM engram.native_document_visibility", &[])
        .await
        .unwrap()
        .get(0);
    assert!(
        !visible,
        "the database observed revocation, not merely a policy boolean"
    );
    admin
        .execute(
            "UPDATE engram.native_document_visibility SET visible=true",
            &[],
        )
        .await
        .unwrap();
    let restored = reader
        .read_in_transaction(&tx, &context(), &document, &wire)
        .await
        .unwrap();
    assert_eq!(restored.bytes(), DOCUMENT);
    tx.rollback().await.unwrap();
}
