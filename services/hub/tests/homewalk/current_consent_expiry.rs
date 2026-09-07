//! Real database-clock key-expiry checks, never a production consent TTL.

use chrono::{DateTime, Utc};
use engram_hub::homewalk::consent::ConsentError;
use serde_json::Value;

use super::{defaults, setup};

async fn expiring(admin: &tokio_postgres::Client) -> (Vec<u8>, Vec<u8>, DateTime<Utc>) {
    let deadline: DateTime<Utc> = admin
        .query_one("SELECT clock_timestamp()+interval '3 seconds'", &[])
        .await
        .unwrap()
        .get(0);
    let mut body: Value =
        serde_json::from_str(defaults::fixture()["enrollment_utf8"].as_str().unwrap()).unwrap();
    body["participant_authorities"][0]["key"]["not_after_utc"] = deadline.to_rfc3339().into();
    let (wire, signature) = defaults::sign_command(&body, "enrollment");
    (wire, signature, deadline)
}

pub async fn enrollment() {
    let mut journal = defaults::receiver().await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("CREATE FUNCTION public.synthetic_consent_expiry_gate() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF clock_timestamp() >= TG_ARGV[0]::timestamptz THEN RAISE EXCEPTION 'synthetic expiry setup reached gate too late'; END IF; RAISE LOG 'synthetic enrollment expiry gate entered before deadline'; PERFORM pg_sleep(GREATEST(0, EXTRACT(EPOCH FROM TG_ARGV[0]::timestamptz-clock_timestamp()))+0.05); RETURN NEW; END $$").await.unwrap();
    let (wire, signature, deadline) = expiring(&admin).await;
    admin.batch_execute(&format!("CREATE TRIGGER synthetic_expiry_gate BEFORE INSERT ON engram.homewalk_consent_manifest_bindings FOR EACH ROW EXECUTE FUNCTION public.synthetic_consent_expiry_gate('{}')", deadline.to_rfc3339())).await.unwrap();
    assert_eq!(
        journal.enroll(&wire, &signature).await,
        Err(ConsentError::AccessDenied)
    );
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.homewalk_consent_enrollments),(SELECT count(*) FROM engram.homewalk_consent_heads),(SELECT count(*) FROM engram.homewalk_consent_sources)", &[]).await.unwrap();
    assert_eq!(row.get::<_, i64>(0), 0);
    assert_eq!(row.get::<_, i64>(1), 0);
    assert_eq!(row.get::<_, i64>(2), 0);
}

pub async fn effects() {
    let mut journal = defaults::receiver().await;
    let vectors = defaults::fixture();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("CREATE TABLE public.synthetic_expiring_effects (id integer PRIMARY KEY); GRANT INSERT ON public.synthetic_expiring_effects TO engram_app").await.unwrap();
    let (wire, signature, deadline) = expiring(&admin).await;
    journal.enroll(&wire, &signature).await.unwrap();
    let request = defaults::request(&vectors, "fixture", 1);
    let manifest = engram_core::homewalk_native_manifest::decode_session_manifest(
        vectors["manifest_utf8"].as_str().unwrap().as_bytes(),
        engram_core::homewalk_native_manifest::ManifestParseLimits::new(1_048_576, 64).unwrap(),
    )
    .unwrap();
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let result = journal.with_current_use(&mut client, &request, &manifest, move |tx| Box::pin(async move {
        tx.execute("INSERT INTO public.synthetic_expiring_effects VALUES (1)", &[]).await.map_err(|_| ConsentError::Database)?;
        tx.query_one("SELECT pg_sleep(GREATEST(0, EXTRACT(EPOCH FROM $1::timestamptz-clock_timestamp()))+0.05)", &[&deadline]).await.map_err(|_| ConsentError::Database)?;
        Ok(())
    })).await;
    assert_eq!(result, Err(ConsentError::AccessDenied));
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM public.synthetic_expiring_effects",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}
