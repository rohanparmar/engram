//! Actual advisory-lock serialization, synchronized by observed `PostgreSQL` waits.

use engram_core::homewalk_native_manifest::{decode_session_manifest, ManifestParseLimits};
use engram_hub::homewalk::consent::{
    ConsentError, CurrentConsentJournal, InstalledConsentAuthority,
};
use tokio::sync::oneshot;
use tokio_postgres::Client;
use uuid::Uuid;

use super::{defaults, setup};

async fn prepare() -> (CurrentConsentJournal, Client) {
    let vectors = defaults::fixture();
    let mut journal = defaults::receiver().await;
    journal
        .enroll(
            vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let update: serde_json::Value =
        serde_json::from_str(vectors["append_utf8"].as_str().unwrap()).unwrap();
    defaults::admit_source(
        defaults::PROFILE_WIRE,
        &vectors,
        &update["corpus"],
        "participant",
        update["signer_actor_id"].as_str().unwrap(),
    )
    .await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("CREATE TABLE public.synthetic_race_effects (id integer PRIMARY KEY); GRANT INSERT ON public.synthetic_race_effects TO engram_app").await.unwrap();
    (journal, admin)
}

async fn reopen() -> CurrentConsentJournal {
    CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode(defaults::PROFILE_WIRE).unwrap(),
    )
    .await
    .unwrap()
}

async fn withdraw() {
    let vectors = defaults::fixture();
    let mut writer = reopen().await;
    let head = writer
        .append(
            vectors["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(vectors["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(
        head.sha256().as_slice(),
        setup::unhex(vectors["append_head_sha256"].as_str().unwrap())
    );
}

async fn effects(
    mut journal: CurrentConsentJournal,
    entered: Option<oneshot::Sender<()>>,
    release: Option<oneshot::Receiver<()>>,
) -> Result<(), ConsentError> {
    let vectors = defaults::fixture();
    let manifest = decode_session_manifest(
        vectors["manifest_utf8"].as_str().unwrap().as_bytes(),
        ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let request = defaults::request(&vectors, "fixture", 1);
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    journal
        .with_current_use(&mut client, &request, &manifest, move |tx| {
            Box::pin(async move {
                tx.execute("INSERT INTO public.synthetic_race_effects VALUES (1)", &[])
                    .await
                    .map_err(|_| ConsentError::Database)?;
                if let Some(entered) = entered {
                    entered.send(()).map_err(|()| ConsentError::Database)?;
                }
                if let Some(release) = release {
                    release.await.map_err(|_| ConsentError::Database)?;
                }
                Ok(())
            })
        })
        .await
}

async fn wait_for_blocked(admin: &Client, count: i64) {
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        loop {
            let actual: i64 = admin.query_one("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND wait_event='advisory'", &[]).await.unwrap().get(0);
            if actual >= count { break; }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }).await.expect("actual advisory wait must be observed before proceeding");
}

async fn assert_final(admin: &Client, effects: i64) {
    assert_eq!(
        admin
            .query_one("SELECT count(*) FROM public.synthetic_race_effects", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        effects
    );
    let mut journal = reopen().await;
    assert_eq!(
        journal
            .check_before_io(&defaults::request(&defaults::fixture(), "fixture", 1))
            .await,
        Err(ConsentError::AccessDenied)
    );
    let row = admin.query_one("SELECT (SELECT max(revision) FROM engram.homewalk_consent_heads),(SELECT count(*) FROM engram.homewalk_consent_deletion_outbox)", &[]).await.unwrap();
    assert_eq!(row.get::<_, i64>(0), 2);
    assert_eq!(row.get::<_, i64>(1), 1);
}

pub async fn effect_first() {
    let (journal, admin) = prepare().await;
    let (entered, entry) = oneshot::channel();
    let (release, released) = oneshot::channel();
    let effect = tokio::spawn(effects(journal, Some(entered), Some(released)));
    tokio::time::timeout(std::time::Duration::from_secs(15), entry)
        .await
        .unwrap()
        .unwrap();
    let writer = tokio::spawn(withdraw());
    wait_for_blocked(&admin, 1).await;
    assert!(!writer.is_finished());
    release.send(()).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(15), effect)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(15), writer)
        .await
        .unwrap()
        .unwrap();
    assert_final(&admin, 1).await;
}

pub async fn withdrawal_first() {
    let (journal, admin) = prepare().await;
    let vectors = defaults::fixture();
    let p = defaults::profile();
    let body: serde_json::Value =
        serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let mut blocker = setup::connect("ENGRAM_CURRENT_CONSENT_OWNER_URL").await;
    let tx = blocker
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    tx.batch_execute("SET LOCAL ROLE engram_consent_receiver")
        .await
        .unwrap();
    tx.query_one(
        "SELECT engram.lock_current_consent($1,$2,$3,$4)",
        &[
            &Uuid::parse_str(p["tenant_id"].as_str().unwrap()).unwrap(),
            &Uuid::parse_str(p["site_id"].as_str().unwrap()).unwrap(),
            &body["native_session_id"].as_str().unwrap(),
            &Uuid::parse_str(body["enrollment_id"].as_str().unwrap()).unwrap(),
        ],
    )
    .await
    .unwrap();
    let writer = tokio::spawn(withdraw());
    wait_for_blocked(&admin, 1).await;
    let effect = tokio::spawn(effects(journal, None, None));
    wait_for_blocked(&admin, 2).await;
    assert!(!writer.is_finished());
    assert!(!effect.is_finished());
    tx.commit().await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(15), writer)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(15), effect)
            .await
            .unwrap()
            .unwrap(),
        Err(ConsentError::AccessDenied)
    );
    assert_final(&admin, 0).await;
}
