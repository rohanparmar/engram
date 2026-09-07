//! Real SQL transaction mechanics, not imported native effects acceptance.

use engram_core::homewalk_native_manifest::{decode_session_manifest, ManifestParseLimits};
use engram_hub::homewalk::consent::ConsentError;
use tokio_postgres::{Client, Transaction};

use super::{defaults, setup};

pub async fn controls() {
    let vectors = defaults::fixture();
    let mut journal = defaults::receiver().await;
    journal
        .enroll(
            vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let manifest = decode_session_manifest(
        vectors["manifest_utf8"].as_str().unwrap().as_bytes(),
        ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let request = defaults::request(&vectors, "fixture", 1);
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("CREATE TABLE public.synthetic_consent_effects (id integer PRIMARY KEY); GRANT SELECT,INSERT ON public.synthetic_consent_effects TO engram_app").await.unwrap();
    let mut effects = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    journal
        .with_current_use(&mut effects, &request, &manifest, |tx| {
            Box::pin(insert_effect(tx, 1))
        })
        .await
        .unwrap();
    assert_effects(&admin, &[1]).await;
    let rolled_back = journal
        .with_current_use(&mut effects, &request, &manifest, |tx| {
            Box::pin(async move {
                insert_effect(tx, 2).await?;
                Err::<(), _>(ConsentError::AccessDenied)
            })
        })
        .await;
    assert_eq!(rolled_back, Err(ConsentError::AccessDenied));
    assert_effects(&admin, &[1]).await;
    // This succeeds only if the mandatory post-effect scope check was skipped.
    let changed_scope = journal
        .with_current_use(&mut effects, &request, &manifest, |tx| {
            Box::pin(async move {
                insert_effect(tx, 3).await?;
                tx.query_one(
                    "SELECT set_config('engram.purpose','second-purpose',true)",
                    &[],
                )
                .await
                .map_err(|_| ConsentError::Database)?;
                Ok(())
            })
        })
        .await;
    assert_eq!(changed_scope, Err(ConsentError::AccessDenied));
    assert_effects(&admin, &[1]).await;
    privilege_controls(&mut effects).await;
}

async fn insert_effect(tx: &Transaction<'_>, id: i32) -> Result<(), ConsentError> {
    tx.execute(
        "INSERT INTO public.synthetic_consent_effects VALUES ($1)",
        &[&id],
    )
    .await
    .map_err(|_| ConsentError::Database)?;
    Ok(())
}

async fn assert_effects(admin: &Client, expected: &[i32]) {
    let actual = admin
        .query(
            "SELECT id FROM public.synthetic_consent_effects ORDER BY id",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get::<_, i32>(0))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
}

async fn privilege_controls(client: &mut Client) {
    client.batch_execute("SET ROLE engram_app").await.unwrap();
    for statement in [
        "SELECT * FROM engram.homewalk_consent_enrollments",
        "SELECT * FROM engram.homewalk_consent_heads",
        "SELECT * FROM engram.homewalk_consent_deletion_outbox",
        "SELECT * FROM engram.homewalk_consent_read_requests",
        "INSERT INTO engram.homewalk_consent_read_requests DEFAULT VALUES",
        "SET ROLE engram_consent_receiver",
    ] {
        let error = client.batch_execute(statement).await.unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::INSUFFICIENT_PRIVILEGE)
        );
    }
    let p = defaults::profile();
    let tenant = p["tenant_id"].as_str().unwrap();
    let site = p["site_id"].as_str().unwrap();
    let actor = p["receiver_actor_id"].as_str().unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose','fixture',true)",&[&tenant,&site,&actor]).await.unwrap();
    tx.batch_execute("SAVEPOINT forged_ticket").await.unwrap();
    let error = tx
        .query_one(
            "SELECT * FROM engram.read_current_consent($1,$2)",
            &[&&[0x55_u8; 32][..], &uuid::Uuid::parse_str(actor).unwrap()],
        )
        .await
        .unwrap_err();
    assert_eq!(
        error.code(),
        Some(&tokio_postgres::error::SqlState::INSUFFICIENT_PRIVILEGE)
    );
    assert_eq!(
        error.as_db_error().unwrap().message(),
        "consent read denied"
    );
    tx.batch_execute("ROLLBACK TO SAVEPOINT forged_ticket")
        .await
        .unwrap();
    let row = tx
        .query_one(
            "SELECT current_user,engram.current_actor_id()::text,engram.current_purpose()",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "engram_app");
    assert_eq!(row.get::<_, String>(1), actor);
    assert_eq!(row.get::<_, String>(2), "fixture");
    tx.commit().await.unwrap();
}
