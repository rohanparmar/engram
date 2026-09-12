//! Canonical catalog/transaction seam, using real synthetic MCAP and signed Events.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use ed25519_dalek::SigningKey;
use engram_core::event::{evidence_object_schema_registration, SchemaAdmission};
use engram_core::proto::{
    EventEnvelope, EvidenceObject, EvidenceReference, HomewalkSourceSelection,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_mcap_adapter::IndexLimits;
use prost::Message as _;
use tokio_postgres::{Client, IsolationLevel, NoTls, Transaction};
use uuid::Uuid;

use crate::events::{scope_transaction, EventAppendDisposition, SiteEventContext, SiteEventLedger};
use crate::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation, IndexMcap, LocalSiteMcapCatalog,
};

#[path = "evidence_tests/message_boundary.rs"]
mod message_boundary;

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_catalog_reopens_numeric_message_order() {
    message_boundary::check_numeric_order().await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_bounds_aggregate_message_count() {
    message_boundary::check().await;
}

#[derive(Clone)]
struct ReadPolicy(Arc<AtomicBool>);
impl EvidenceAccessPolicy for ReadPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.0.load(Ordering::SeqCst)
            && context == &access()
            && evidence.as_bytes() == id(22).as_bytes()
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence)
            && privacy == PrivacyClass::SensitivePersonal
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence)
            && matches!(locator, StableLocator::Local(value) if value.root_id() == "identity-test" && value.relative_path() == "source.mcap")
    }
}

struct Fixture {
    root: PathBuf,
    source: BTreeMap<Vec<u8>, Vec<u8>>,
    catalog: LocalSiteMcapCatalog<ReadPolicy>,
    permitted: Arc<AtomicBool>,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.root.join("source.mcap"));
        let _ = std::fs::remove_dir(&self.root);
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_is_exact_atomic_and_current() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = fixture(&url).await;
    let mut client = connect(&url).await;
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let first: super::NormalizedIdentityEvidence =
        super::normalize_identity_evidence_in_transaction(
            &tx,
            &access(),
            &fixture.source,
            &fixture.catalog,
            &[selection(0)],
        )
        .await
        .unwrap();
    let item = first.get(&selection(0)).unwrap();
    assert_eq!(item.resolved().messages().len(), 2);
    assert_eq!(
        item.resolved().messages()[0].log_time_ns(),
        1_700_000_000_000_000_101
    );
    assert_eq!(item.selector().start_time.as_ref().unwrap().nanos, 101);
    assert_eq!(item.resolved().content(), digest());
    assert_eq!(item.source(), &selection(0));
    tx.rollback().await.unwrap();
    assert_eq!(normalized_count(&mut client).await, 0);

    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let normalized = super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0)],
    )
    .await
    .unwrap();
    let committed_id = normalized.get(&selection(0)).unwrap().segment_id();
    tx.commit().await.unwrap();
    assert_eq!(normalized_count(&mut client).await, 1);
    drop(client);

    let mut client = connect(&url).await;
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let retry = super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0)],
    )
    .await
    .unwrap();
    assert_eq!(retry.get(&selection(0)).unwrap().segment_id(), committed_id);
    tx.commit().await.unwrap();
    fixture.permitted.store(false, Ordering::SeqCst);
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    assert!(super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0)]
    )
    .await
    .is_err());
    tx.rollback().await.unwrap();
    assert_eq!(normalized_count(&mut client).await, 1);
}

async fn normalized_count(client: &mut Client) -> i64 {
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let row = tx.query_one("SELECT (SELECT count(*) FROM engram.homewalk_identity_evidence),(SELECT count(*) FROM engram.evidence_segments),(SELECT count(*) FROM engram.event_evidence_segments)", &[]).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(row.get::<_, i64>(0), row.get::<_, i64>(1));
    assert_eq!(row.get::<_, i64>(0), row.get::<_, i64>(2));
    row.get(0)
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_rejects_partial_corrupt_and_hidden_sources() {
    use crate::evidence::EvidenceCatalogError as Error;
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = fixture(&url).await;
    let mut client = connect(&url).await;
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let result = super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0), selection(1)],
    )
    .await;
    assert!(matches!(result, Err(Error::InvalidReference)));
    tx.rollback().await.unwrap();
    assert_eq!(normalized_count(&mut client).await, 0);
    let mut changed_sources = fixture.source.clone();
    changed_sources
        .get_mut(id(21).as_bytes().as_slice())
        .unwrap()
        .push(0);
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    assert!(matches!(
        super::normalize_identity_evidence_in_transaction(
            &tx,
            &access(),
            &changed_sources,
            &fixture.catalog,
            &[selection(0)]
        )
        .await,
        Err(Error::Corrupt)
    ));
    tx.rollback().await.unwrap();
    assert_eq!(normalized_count(&mut client).await, 0);
    check_corrupt_source(&mut client, &fixture).await;
    let admin = connect(&std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap()).await;
    admin.batch_execute("CREATE POLICY e04_hide_source ON engram.event_admission_records AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let hidden = super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0)],
    )
    .await;
    tx.rollback().await.unwrap();
    admin
        .batch_execute("DROP POLICY e04_hide_source ON engram.event_admission_records")
        .await
        .unwrap();
    assert!(matches!(hidden, Err(Error::NotFound)));
    assert_eq!(normalized_count(&mut client).await, 0);
}

async fn check_corrupt_source(client: &mut Client, fixture: &Fixture) {
    use crate::evidence::EvidenceCatalogError as Error;
    let path = fixture.root.join("source.mcap");
    let original = std::fs::read(&path).unwrap();
    let mut changed = original.clone();
    let sample = changed
        .windows(14)
        .position(|value| value == b"{\"sample\":101,")
        .unwrap();
    changed[sample + 12] = b'9';
    std::fs::write(&path, changed).unwrap();
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let result = super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0)],
    )
    .await;
    tx.rollback().await.unwrap();
    std::fs::write(&path, original).unwrap();
    assert!(matches!(result, Err(Error::ContentChanged)));
    assert_eq!(normalized_count(client).await, 0);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_rechecks_retained_lineage() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = fixture(&url).await;
    let mut client = connect(&url).await;
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0)],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let admin = connect(&std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap()).await;
    admin.batch_execute("CREATE POLICY e04_hide_normalized_link ON engram.event_evidence_segments AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let hidden = super::normalize_identity_evidence_in_transaction(
        &tx,
        &access(),
        &fixture.source,
        &fixture.catalog,
        &[selection(0)],
    )
    .await;
    tx.rollback().await.unwrap();
    admin
        .batch_execute("DROP POLICY e04_hide_normalized_link ON engram.event_evidence_segments")
        .await
        .unwrap();
    assert!(
        hidden.is_err(),
        "an existing normalized ID must not bypass hidden canonical lineage"
    );
    assert_eq!(normalized_count(&mut client).await, 1);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_rejects_stale_transaction_snapshots() {
    use crate::evidence::EvidenceCatalogError as Error;
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = fixture(&url).await;
    let mut client = connect(&url).await;
    for isolation in [IsolationLevel::RepeatableRead, IsolationLevel::Serializable] {
        let tx = client
            .build_transaction()
            .isolation_level(isolation)
            .start()
            .await
            .unwrap();
        scope_transaction(&tx, &event_context()).await.unwrap();
        let result = super::normalize_identity_evidence_in_transaction(
            &tx,
            &access(),
            &fixture.source,
            &fixture.catalog,
            &[selection(0)],
        )
        .await;
        tx.rollback().await.unwrap();
        assert!(
            matches!(result, Err(Error::ScopeMismatch)),
            "normalization must reject stale-snapshot transaction modes"
        );
        assert_eq!(normalized_count(&mut client).await, 0);
    }
}

struct NeverVerify(EvidenceAccessContext);
impl crate::homewalk::admission::imports::ImportEvidenceVerifier for NeverVerify {
    fn verify_existing<'a>(
        &'a self,
        event: Uuid,
        ordinal: usize,
        wire: &'a [u8],
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<
                        engram_evidence::ResolvedEvidence,
                        crate::evidence::EvidenceCatalogError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        self.verify(event, ordinal, wire)
    }

    fn access_context(&self) -> &EvidenceAccessContext {
        &self.0
    }

    fn recheck<'a>(
        &'a self,
        _: &'a Transaction<'_>,
        _: Uuid,
        _: usize,
        _: &'a [u8],
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<(), crate::evidence::EvidenceCatalogError>>
                + Send
                + 'a,
        >,
    > {
        panic!("mismatched scope must fail before any catalog call")
    }

    fn verify<'a>(
        &'a self,
        _: Uuid,
        _: usize,
        _: &'a [u8],
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<
                    Output = Result<
                        engram_evidence::ResolvedEvidence,
                        crate::evidence::EvidenceCatalogError,
                    >,
                > + Send
                + 'a,
        >,
    > {
        panic!("mismatched scope must fail before any catalog call")
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_denies_each_context_mismatch_before_io() {
    use crate::evidence::EvidenceCatalogError as Error;
    let mut client = connect(&std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap()).await;
    for context in [
        SiteEventContext::new(id(99), id(3), id(4), "fixture").unwrap(),
        SiteEventContext::new(id(2), id(99), id(4), "fixture").unwrap(),
        SiteEventContext::new(id(2), id(3), id(99), "fixture").unwrap(),
        SiteEventContext::new(id(2), id(3), id(4), "other").unwrap(),
    ] {
        let tx = client.transaction().await.unwrap();
        scope_transaction(&tx, &context).await.unwrap();
        let result = super::normalize_identity_evidence_in_transaction(
            &tx,
            &access(),
            &BTreeMap::new(),
            &NeverVerify(access()),
            &[selection(0)],
        )
        .await;
        tx.rollback().await.unwrap();
        assert!(matches!(result, Err(Error::ScopeMismatch)));
        assert_eq!(normalized_count(&mut client).await, 0);
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_allocates_once_after_two_observed_waiters() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = Arc::new(fixture(&url).await);
    let mut barrier = connect(&url).await;
    let guard = barrier.transaction().await.unwrap();
    let key = format!(
        "engram-homewalk-identity-evidence-v1:{}:{}:fixture:{}:0",
        id(2),
        id(3),
        id(21)
    );
    guard
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            &[&key],
        )
        .await
        .unwrap();
    let (ready, mut started) = tokio::sync::mpsc::channel(2);
    let mut tasks = Vec::new();
    for _ in 0..2 {
        let fixture = fixture.clone();
        let url = url.clone();
        let ready = ready.clone();
        tasks.push(tokio::spawn(async move {
            let mut client = connect(&url).await;
            let pid: i32 = client
                .query_one("SELECT pg_backend_pid()", &[])
                .await
                .unwrap()
                .get(0);
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::ReadCommitted)
                .start()
                .await
                .unwrap();
            scope_transaction(&tx, &event_context()).await.unwrap();
            ready.send(pid).await.unwrap();
            let result = super::normalize_identity_evidence_in_transaction(
                &tx,
                &access(),
                &fixture.source,
                &fixture.catalog,
                &[selection(0)],
            )
            .await
            .unwrap();
            let id = result.get(&selection(0)).unwrap().segment_id();
            tx.commit().await.unwrap();
            id
        }));
    }
    let pids = vec![started.recv().await.unwrap(), started.recv().await.unwrap()];
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let count: i64 = guard.query_one("SELECT count(*) FROM pg_locks WHERE locktype='advisory' AND pid=ANY($1) AND NOT granted", &[&pids]).await.unwrap().get(0);
            if count == 2 { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.expect("both actual normalization transactions must wait on the selector lock");
    guard.commit().await.unwrap();
    let first = tasks.remove(0).await.unwrap();
    let second = tasks.remove(0).await.unwrap();
    assert_eq!(first, second);
    assert_eq!(normalized_count(&mut barrier).await, 1);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_binds_actual_catalog_actor_before_io() {
    use crate::evidence::EvidenceCatalogError as Error;
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = fixture(&url).await;
    let admin = connect(&std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap()).await;
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'SERVICE',ARRAY['fixture'])", &[&id(2), &id(3), &id(99)]).await.unwrap();
    let actor_b = EvidenceAccessContext::new(
        *id(2).as_bytes(),
        *id(3).as_bytes(),
        *id(99).as_bytes(),
        "fixture",
    )
    .unwrap();
    let denied_catalog = LocalSiteMcapCatalog::new(
        &url,
        actor_b.clone(),
        "identity-test",
        &fixture.root,
        limits(),
        ReadPolicy(fixture.permitted.clone()),
    )
    .unwrap();
    let wire = &fixture.source[&id(21).as_bytes().to_vec()];
    assert!(
        fixture
            .catalog
            .open_exact_event_reference(id(21), 0, wire)
            .await
            .is_ok(),
        "actor A is allowed on the actual catalog"
    );
    assert!(
        matches!(
            denied_catalog
                .open_exact_event_reference(id(21), 0, wire)
                .await,
            Err(Error::PolicyDenied)
        ),
        "actor B is denied by the same actual catalog policy"
    );
    let mut client = connect(&url).await;
    let tx = client.transaction().await.unwrap();
    scope_transaction(
        &tx,
        &SiteEventContext::new(id(2), id(3), id(99), "fixture").unwrap(),
    )
    .await
    .unwrap();
    let result = super::normalize_identity_evidence_in_transaction(
        &tx,
        &actor_b,
        &fixture.source,
        &fixture.catalog,
        &[selection(0)],
    )
    .await;
    tx.rollback().await.unwrap();
    assert!(
        matches!(result, Err(Error::ScopeMismatch)),
        "B cannot borrow A's catalog authorization despite shared relational visibility"
    );
    assert_eq!(normalized_count(&mut client).await, 0);
}

// Delay only actual source I/O. The release path still authenticates the file
// with the existing LocalMcapSource and never constructs a verified result.
#[derive(Clone)]
struct DelayedMcapSource {
    inner: crate::evidence::LocalMcapSource,
    reads: Arc<AtomicUsize>,
    second_read: Arc<tokio::sync::Notify>,
}

impl crate::evidence::McapIndexSource for DelayedMcapSource {
    async fn index(
        &self,
        locator: &StableLocator,
        capability: &crate::evidence::ReadCapability,
        expected: crate::evidence::ExpectedMcapObject,
    ) -> Result<engram_mcap_adapter::RawMcapIndex, crate::evidence::EvidenceCatalogError> {
        if self.reads.fetch_add(1, Ordering::SeqCst) == 1 {
            self.second_read.notify_one();
        }
        tokio::time::sleep(std::time::Duration::from_secs(6)).await;
        self.inner.index(locator, capability, expected).await
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_evidence_normalization_bounds_aggregate_source_deadline() {
    use crate::evidence::{EvidenceCatalogError as Error, ReadCapability, SiteMcapCatalog};
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let fixture = fixture_with_joint_selector(&url, true).await;
    let source = DelayedMcapSource {
        inner: crate::evidence::LocalMcapSource::new("identity-test", &fixture.root, limits())
            .unwrap(),
        reads: Arc::new(AtomicUsize::new(0)),
        second_read: Arc::new(tokio::sync::Notify::new()),
    };
    let catalog = SiteMcapCatalog::with_source(
        &url,
        access(),
        source.clone(),
        ReadCapability::CatalogLocator,
        ReadPolicy(fixture.permitted.clone()),
    )
    .unwrap();
    let mut client = connect(&url).await;
    let tx = client.transaction().await.unwrap();
    scope_transaction(&tx, &event_context()).await.unwrap();
    let context = access();
    let selected = [selection(0), selection(1)];
    let normalize = super::normalize_identity_evidence_in_transaction(
        &tx,
        &context,
        &fixture.source,
        &catalog,
        &selected,
    );
    let observe_partial = async {
        tokio::time::timeout(
            std::time::Duration::from_secs(9),
            source.second_read.notified(),
        )
        .await
        .expect("first actual source read must complete before the aggregate deadline");
        let row = tx.query_one("SELECT (SELECT count(*) FROM engram.homewalk_identity_evidence), (SELECT count(*) FROM engram.evidence_segments), (SELECT count(*) FROM engram.event_evidence_segments)", &[]).await.unwrap();
        for index in 0..3 {
            assert_eq!(
                row.get::<_, i64>(index),
                1,
                "genuine first selector is pending"
            );
        }
    };
    let (result, ()) = tokio::join!(normalize, observe_partial);
    tx.rollback().await.unwrap();
    assert!(
        matches!(result, Err(Error::StorageUnavailable)),
        "two individually bounded six-second reads must hit the one ten-second deadline"
    );
    assert_eq!(source.reads.load(Ordering::SeqCst), 2);
    assert_eq!(normalized_count(&mut client).await, 0);
}

async fn fixture(url: &str) -> Fixture {
    fixture_with_joint_selector(url, false).await
}

async fn fixture_with_joint_selector(url: &str, include_joint_selector: bool) -> Fixture {
    let root = std::env::temp_dir().join(format!("engram-e04-selector-{}", Uuid::now_v7()));
    std::fs::create_dir(&root).unwrap();
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../adapters/mcap/fixtures/synthetic-two-channel.mcap"),
        root.join("source.mcap"),
    )
    .unwrap();
    let bytes = std::fs::metadata(root.join("source.mcap")).unwrap().len();
    let wire = source_wire(bytes, include_joint_selector);
    fixture_from_source(url, root, wire, digest(), limits()).await
}

async fn fixture_from_source(
    url: &str,
    root: PathBuf,
    wire: Vec<u8>,
    content: ContentSha256,
    index_limits: IndexLimits,
) -> Fixture {
    let schemas = [evidence_object_schema_registration()];
    let mut ledger =
        SiteEventLedger::open_local_candidate(url, event_context(), &schemas, source_policy())
            .await
            .unwrap();
    let result = ledger.append_local_candidate_batch(&[&wire]).await.unwrap();
    assert!(matches!(
        result.results[0].disposition,
        EventAppendDisposition::Accepted(_)
    ));
    let permitted = Arc::new(AtomicBool::new(true));
    let catalog = LocalSiteMcapCatalog::new(
        url,
        access(),
        "identity-test",
        &root,
        index_limits,
        ReadPolicy(permitted.clone()),
    )
    .unwrap();
    catalog
        .index_mcap(&IndexMcap {
            evidence_id: EvidenceId::new(*id(22).as_bytes()),
            locator: StableLocator::Local(
                LocalLocator::new("identity-test", "source.mcap").unwrap(),
            ),
            expected_content: Some(content),
            privacy: PrivacyClass::SensitivePersonal,
        })
        .await
        .unwrap();
    Fixture {
        root,
        source: BTreeMap::from([(id(21).as_bytes().to_vec(), wire)]),
        catalog,
        permitted,
    }
}

fn source_wire(bytes: u64, include_joint_selector: bool) -> Vec<u8> {
    let mut event = EventEnvelope::decode(
        include_bytes!("../../../../../tests/fixtures/golden_event.pb").as_slice(),
    )
    .unwrap();
    event.event_id = id(21).as_bytes().to_vec();
    event.causal_parent_ids.clear();
    let payload = event.payload.as_mut().unwrap();
    let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
    object.evidence_id = id(22).as_bytes().to_vec();
    object.byte_size = bytes;
    object.kind = engram_core::proto::EvidenceKind::Mcap as i32;
    object.mime_type = "application/mcap".into();
    object.encrypted = false;
    object.key_reference.clear();
    object.sha256 = digest().as_bytes().to_vec();
    object.uri = "engram://synthetic/identity-source".into();
    payload.value = object.encode_to_vec();
    event.evidence_refs = vec![EvidenceReference {
        evidence_id: id(22).as_bytes().to_vec(),
        start_time: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 101,
        }),
        channel_or_topic: "/camera/front/raw".into(),
        ..Default::default()
    }];
    if include_joint_selector {
        event.evidence_refs.push(EvidenceReference {
            evidence_id: id(22).as_bytes().to_vec(),
            start_time: Some(prost_types::Timestamp {
                seconds: 1_700_000_000,
                nanos: 300,
            }),
            channel_or_topic: "/joint_states/raw".into(),
            ..Default::default()
        });
    }
    sign_source(event)
}

fn sign_source(mut event: EventEnvelope) -> Vec<u8> {
    event.signature = None;
    event.content_hash.clear();
    let registrations = [evidence_object_schema_registration()];
    let unsigned_wire = event.encode_to_vec();
    let unsigned = SchemaAdmission::new(&registrations)
        .unwrap()
        .decode(&unsigned_wire)
        .unwrap();
    sign(
        &unsigned,
        &SigningKeyRecord::new(
            &SigningKey::from_bytes(&[0x42; 32]),
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec()
}

fn source_policy() -> SourceAdmissionPolicySnapshot {
    let mut body: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    body["sources"][0]["keys"][0]["public_key"] =
        serde_json::json!(hex(SigningKey::from_bytes(&[0x42; 32])
            .verifying_key()
            .as_bytes()));
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

fn digest() -> ContentSha256 {
    // Existing independently pinned synthetic MCAP fixture digest.
    ContentSha256::from_bytes([
        0x24, 0xca, 0x1e, 0x65, 0xa0, 0x61, 0x64, 0xe3, 0xaf, 0x1b, 0x49, 0xf8, 0x6b, 0xf2, 0xad,
        0x85, 0x18, 0x88, 0x91, 0x58, 0x82, 0xa1, 0x34, 0xb3, 0xfa, 0x3c, 0x14, 0x0d, 0x39, 0x7e,
        0x91, 0x87,
    ])
}
fn hex(bytes: &[u8]) -> String {
    let mut text = String::new();
    for byte in bytes {
        write!(&mut text, "{byte:02x}").unwrap();
    }
    text
}
fn id(value: u8) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{value:012x}")).unwrap()
}
fn event_context() -> SiteEventContext {
    SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap()
}
fn access() -> EvidenceAccessContext {
    EvidenceAccessContext::new(
        *id(2).as_bytes(),
        *id(3).as_bytes(),
        *id(4).as_bytes(),
        "fixture",
    )
    .unwrap()
}
fn selection(ordinal: u32) -> HomewalkSourceSelection {
    HomewalkSourceSelection {
        event_id: id(21).as_bytes().to_vec(),
        evidence_ref_ordinal: Some(ordinal),
    }
}
async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}
fn limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 65_536,
        max_record_bytes: 65_536,
        max_chunks: 16,
        max_decoded_chunk_bytes: 65_536,
        max_total_decoded_chunk_bytes: 65_536,
        max_schema_records: 16,
        max_schema_bytes: 65_536,
        max_channel_records: 16,
        max_message_records: 256,
        max_message_bytes: 65_536,
        max_metadata_records: 16,
        max_metadata_bytes: 65_536,
        max_string_bytes: 4096,
        max_attachment_records: 16,
    }
}
