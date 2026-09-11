//! Real during-call owner serialization and explicitly hostile storage defenses.
//! No supported policy activation or MODEL promotion/revocation is inferred.
use super::*;
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;

const WAIT: Duration = Duration::from_secs(10);
struct Pause {
    armed: AtomicBool,
    reached: tokio::sync::Notify,
    release: Mutex<mpsc::Receiver<()>>,
}
struct PausedPolicy {
    inner: Policy,
    pause: Arc<Pause>,
}
impl EvidenceAccessPolicy for PausedPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.inner
            .authorize_catalog_lookup(context, operation, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: engram_evidence::PrivacyClass,
    ) -> bool {
        self.inner.authorize(context, operation, evidence, privacy)
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        if !self
            .inner
            .authorize_source(context, operation, evidence, locator)
        {
            return false;
        }
        // This is a genuine admitted ancillary original, not a fabricated read result.
        if evidence.as_bytes() == id(0x90).as_bytes()
            && self.pause.armed.swap(false, Ordering::SeqCst)
        {
            self.pause.reached.notify_one();
            return self
                .pause
                .release
                .lock()
                .unwrap()
                .recv_timeout(WAIT)
                .is_ok();
        }
        true
    }
}
fn assert_current(result: &NativeReviewQualification) {
    assert_eq!(result.identities().len(), 1);
    assert_eq!(result.identities()[0].state(), IdentityCheckState::Current);
    for candidate in result.qualification().candidates() {
        assert_eq!(candidate.verdict(), Verdict::Unknown);
        assert!(candidate
            .reasons()
            .contains(&Reason::NativeQualificationUnavailable));
        assert!(candidate
            .reasons()
            .contains(&Reason::ModelQualificationUnavailable));
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "keep actual source/model/consent setup and the paused policy installation in admission order"
)]
async fn prepared() -> (
    Value,
    Run,
    HomewalkImportReceipt,
    Arc<Pause>,
    mpsc::Sender<()>,
    LocalModelBindingContext,
) {
    let all = fixture_data();
    let (release, receive) = mpsc::channel();
    let pause = Arc::new(Pause {
        armed: AtomicBool::new(false),
        reached: tokio::sync::Notify::new(),
        release: Mutex::new(receive),
    });
    let inputs = inputs(&all);
    let payloads = inputs.1.clone();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        mut request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_explicit_inputs(
        &all,
        Some(EvidenceReference {
            channel_or_topic: "/camera/front/raw".into(),
            frame_start: all.get("selected_frame").map(|v| v.as_u64().unwrap()),
            frame_end: all.get("selected_frame").map(|v| v.as_u64().unwrap() + 1),
            ..Default::default()
        }),
        inputs,
    )
    .await;
    let model_context = model_binding(&all, &request, &payloads).await;
    ancillary(
        &all,
        &mut store,
        &grants,
        &mut request,
        &payloads,
        &directory,
    )
    .await;
    let (manifest, evidence_context) = mapping_manifest(&document_manifest);
    let evidence = request
        .import_request
        .as_ref()
        .unwrap()
        .source_evidence
        .iter()
        .map(|source| EvidenceId::new(Uuid::from_slice(&source.event_id).unwrap().into_bytes()))
        .collect::<Vec<_>>();
    let control = Arc::new(Control::default());
    let policy = Policy {
        base: document_policy,
        context: evidence_context.clone(),
        parents: evidence.clone(),
        control: control.clone(),
    };
    let catalog = indexed_catalog(
        &all,
        &directory,
        evidence_context,
        policy.clone(),
        &evidence,
    )
    .await;
    store = store.with_mcap_catalog(catalog).unwrap();
    store
        .resolve_reviews(
            grants[2].secret(),
            &request.encode_to_vec(),
            &fixture::profile(),
        )
        .await
        .unwrap();
    let mapping = mapping_owner(
        &all,
        KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        model_context.clone(),
        receiving_policy(),
    );
    let owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &serde_json::to_vec(&manifest).unwrap(),
        &directory.0,
        PausedPolicy {
            inner: policy,
            pause: pause.clone(),
        },
        fixture::installation(&all),
        journal,
        mapping_limits(&all),
    )
    .unwrap()
    .with_reviewed_mappings(mapping);
    let mut run = Run {
        store,
        owner,
        grants,
        request,
        control,
        directory,
        document_manifest: serde_json::to_vec(&manifest).unwrap(),
    };
    let receipt =
        HomewalkImportReceipt::decode(reconcile(&mut run).await.unwrap().as_slice()).unwrap();
    assert_current(&report(&mut run, &receipt).await.unwrap());
    (all, run, receipt, pause, release, model_context)
}

type Finished = (
    Run,
    HomewalkImportReceipt,
    Result<NativeReviewQualification, HomewalkAdmissionError>,
);
async fn start(
    mut run: Run,
    receipt: HomewalkImportReceipt,
    pause: &Arc<Pause>,
) -> JoinHandle<Finished> {
    pause.armed.store(true, Ordering::SeqCst);
    let task = tokio::spawn(async move {
        let result = report(&mut run, &receipt).await;
        (run, receipt, result)
    });
    tokio::time::timeout(WAIT, pause.reached.notified())
        .await
        .expect("new public report must reach actual original-byte source authorization");
    task
}
async fn finish(task: JoinHandle<Finished>, release: mpsc::Sender<()>) -> Finished {
    release.send(()).unwrap();
    tokio::time::timeout(WAIT, task).await.unwrap().unwrap()
}
const GRANT_LOCKS: &str =
    "SELECT l.pid FROM pg_catalog.pg_locks l JOIN engram.homewalk_capability_grants g
 ON l.classid=('x'||substr(encode(g.token_sha256,'hex'),1,8))::bit(32)::bigint::oid
 AND l.objid=('x'||substr(encode(g.token_sha256,'hex'),9,8))::bit(32)::bigint::oid
 WHERE g.grant_id=$1 AND l.locktype='advisory' AND l.objsubid=1
 AND l.database=(SELECT oid FROM pg_catalog.pg_database WHERE datname=current_database())
 AND l.granted=$2 AND l.mode='ExclusiveLock'";
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_controller_revoke_waits_during_original_read() {
    let (all, run, receipt, pause, release, _) = Box::pin(prepared()).await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut revoker = fixture::reopen(&all).await;
    let grant = run.grants[2].grant_id();
    let before = inventory().await;
    let reading = start(run, receipt, &pause).await;
    let holders = admin.query(GRANT_LOCKS, &[&grant, &true]).await.unwrap();
    assert_eq!(holders.len(), 1);
    let holder: i32 = holders[0].get(0);
    let mut revocation_task = tokio::spawn(async move { revoker.revoke(grant).await });
    tokio::select! {
        () = async {
            tokio::time::timeout(WAIT, async {
                loop {
                    let waiting = admin.query(GRANT_LOCKS, &[&grant, &false]).await.unwrap();
                    if let Some(row) = waiting.first() {
                        assert_eq!(waiting.len(), 1);
                        let waiter: i32 = row.get(0);
                        assert_ne!(holder, waiter);
                        assert!(admin.query_one("SELECT $1::integer=ANY(pg_catalog.pg_blocking_pids($2))", &[&holder, &waiter]).await.unwrap().get::<_,bool>(0));
                        break;
                    }
                    tokio::task::yield_now().await;
                }
            }).await.expect("public revoke must actually wait behind controller fingerprint lock");
        } => {},
        result = &mut revocation_task => panic!("revocation completed before original read resumed: {result:?}"),
    }
    assert!(!revocation_task.is_finished());
    let (mut run, receipt, result) = finish(reading, release).await;
    assert_current(&result.unwrap());
    tokio::time::timeout(WAIT, revocation_task)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let after = inventory().await;
    let without_revocations = |rows: Vec<(String, String)>| {
        rows.into_iter()
            .filter(|(table, _)| table != "homewalk_capability_revocations")
            .collect::<Vec<_>>()
    };
    assert_eq!(
        without_revocations(before),
        without_revocations(after.clone())
    );
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram.homewalk_capability_revocations WHERE grant_id=$1",
                &[&grant]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, after);
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_source_policy_hidden_during_original_read_denies() {
    let (_, run, receipt, pause, release, _) = Box::pin(prepared()).await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Disposable policy-owner visibility injection, NOT supported policy activation.
    // Install DDL before reader locks; change only the visibility row during I/O.
    admin.batch_execute("CREATE TABLE engram.e05_source_policy_visibility (allowed boolean NOT NULL);
        INSERT INTO engram.e05_source_policy_visibility VALUES (true);
        GRANT SELECT ON engram.e05_source_policy_visibility TO engram_app;
        CREATE POLICY e05_source_policy_visibility ON engram.site_event_local_policy AS RESTRICTIVE FOR SELECT TO engram_app
        USING ((SELECT allowed FROM engram.e05_source_policy_visibility))").await.unwrap();
    let reading = start(run, receipt, &pause).await;
    assert_eq!(
        admin
            .execute(
                "UPDATE engram.e05_source_policy_visibility SET allowed=false",
                &[]
            )
            .await
            .unwrap(),
        1
    );
    let before = inventory().await;
    let (_, _, result) = finish(reading, release).await;
    assert!(
        result.is_err(),
        "source policy hidden after initial checks must not return a current report"
    );
    assert_eq!(inventory().await, before);
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_model_binding_corrupted_during_original_read_denies() {
    let (_, run, receipt, pause, release, _) = Box::pin(prepared()).await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // No public replacement/promotion API exists for this immutable index.
    // Deliberate disposable admin storage fault; not a model revocation workflow.
    // Disable before pause so DDL cannot masquerade as writer serialization.
    admin
        .batch_execute("ALTER TABLE engram.homewalk_model_bindings DISABLE TRIGGER USER")
        .await
        .unwrap();
    let reading = start(run, receipt, &pause).await;
    assert_eq!(admin.execute("UPDATE engram.homewalk_model_bindings SET manifest_wire_sha256=decode(repeat('00',32),'hex') WHERE event_id=$1", &[&id(0x92)]).await.unwrap(), 1);
    let before = inventory().await;
    let (_, _, result) = finish(reading, release).await;
    admin
        .batch_execute("ALTER TABLE engram.homewalk_model_bindings ENABLE TRIGGER USER")
        .await
        .unwrap();
    assert!(
        result.is_err(),
        "MODEL index changed during original read must not borrow a prior successful report"
    );
    assert_eq!(inventory().await, before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_current_identity_mapping_owner_expires_during_original_read_denies() {
    let (all, mut run, receipt, pause, release, model_context) = Box::pin(prepared()).await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let now: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    let expires = now + chrono::Duration::seconds(5);
    // Actual installed mapping-owner lifetime. Historical source keys/bytes remain
    // unchanged and are still authenticated at their original signed_at time.
    run.owner = run.owner.with_reviewed_mappings(mapping_owner(
        &all,
        KeyValidity::new(
            1_700_000_000,
            0,
            expires.timestamp(),
            expires.timestamp_subsec_nanos(),
        )
        .unwrap(),
        model_context,
        receiving_policy(),
    ));
    assert_current(&report(&mut run, &receipt).await.unwrap());
    let before = inventory().await;
    let reading = start(run, receipt, &pause).await;
    let paused_at: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    assert!(paused_at < expires, "fixture must reach actual source-read pause while the installed mapping owner is still current");
    tokio::time::timeout(WAIT, async {
        loop {
            let observed: chrono::DateTime<chrono::Utc> = admin
                .query_one("SELECT clock_timestamp()", &[])
                .await
                .unwrap()
                .get(0);
            if observed >= expires {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect(
        "actual database clock must cross installed owner expiry while original read is paused",
    );
    let (mut run, receipt, result) = finish(reading, release).await;
    assert!(
        result.is_err(),
        "installed mapping-owner expiry during I/O must not return a stale current report"
    );
    assert_eq!(inventory().await, before);
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, before);
}
