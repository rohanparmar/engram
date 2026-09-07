//! SQL bridge protocol mechanics with public synthetic ticket inputs only.
//! Real production tickets remain random, private, and unavailable to callers.

use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

use super::{defaults, setup};

pub async fn binding() {
    let vectors = defaults::fixture();
    let mut journal = defaults::receiver().await;
    let exact = vectors["enrollment_utf8"].as_str().unwrap().as_bytes();
    journal
        .enroll(
            exact,
            &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let receiver = receiver_id();
    let mut client = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let tx = scoped(&mut client).await;
    let ticket = mint(&tx, 1, "valid").await;
    for _ in 0..2 {
        let row = tx
            .query_one(
                "SELECT * FROM engram.read_current_consent($1,$2)",
                &[&ticket, &receiver],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, Vec<u8>>(0), exact);
        assert_eq!(row.get::<_, Vec<u8>>(2), row.get::<_, Vec<u8>>(3));
        assert_eq!(row.get::<_, i64>(4), 1);
        assert_scope(&tx).await;
    }
    assert_eq!(tx.query_one("SELECT count(*) FROM pg_locks WHERE pid=pg_backend_pid() AND locktype='advisory' AND granted", &[]).await.unwrap().get::<_, i64>(0), 2);
    for (n, change) in [
        "transaction",
        "backend",
        "actor",
        "purpose",
        "profile",
        "revision",
        "manifest",
    ]
    .into_iter()
    .enumerate()
    {
        let invalid = mint(&tx, u8::try_from(n + 2).unwrap(), change).await;
        denied(&tx, &invalid, receiver).await;
    }
    denied(
        &tx,
        &ticket,
        Uuid::parse_str(
            defaults::profile()["enrollment_key"]["actor_id"]
                .as_str()
                .unwrap(),
        )
        .unwrap(),
    )
    .await;
    for (setting, changed) in [
        ("engram.tenant_id", "01989abc-0000-7000-8000-000000000102"),
        ("engram.site_id", "01989abc-0000-7000-8000-000000000103"),
    ] {
        tx.batch_execute("SAVEPOINT altered_scope").await.unwrap();
        tx.query_one("SELECT set_config($1,$2,true)", &[&setting, &changed])
            .await
            .unwrap();
        denied_without_scope(&tx, &ticket, receiver).await;
        tx.batch_execute("ROLLBACK TO SAVEPOINT altered_scope")
            .await
            .unwrap();
        assert_scope(&tx).await;
    }
    tx.commit().await.unwrap();
    let next = scoped(&mut client).await;
    denied(&next, &ticket, receiver).await;
    next.commit().await.unwrap();
    let mut other = setup::connect("ENGRAM_CURRENT_CONSENT_IMPORT_URL").await;
    let other = scoped(&mut other).await;
    denied(&other, &ticket, receiver).await;
    other.commit().await.unwrap();
}

fn receiver_id() -> Uuid {
    Uuid::parse_str(defaults::profile()["receiver_actor_id"].as_str().unwrap()).unwrap()
}

async fn scoped(client: &mut Client) -> Transaction<'_> {
    let p = defaults::profile();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    tx.batch_execute("SET LOCAL ROLE engram_app").await.unwrap();
    tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose','fixture',true)", &[&p["tenant_id"].as_str().unwrap(), &p["site_id"].as_str().unwrap(), &p["receiver_actor_id"].as_str().unwrap()]).await.unwrap();
    tx
}

async fn mint(caller: &Transaction<'_>, serial: u8, change: &str) -> Vec<u8> {
    let p = defaults::profile();
    let row = caller
        .query_one("SELECT pg_current_xact_id()::text,pg_backend_pid()", &[])
        .await
        .unwrap();
    let mut xid: String = row.get(0);
    let mut backend: i32 = row.get(1);
    let mut actor = receiver_id();
    let mut purpose = "fixture";
    let mut revision = "1";
    if change == "transaction" {
        xid = (xid.parse::<u64>().unwrap() + 1).to_string();
    }
    if change == "backend" {
        backend += 1;
    }
    if change == "actor" {
        actor = Uuid::parse_str(p["enrollment_key"]["actor_id"].as_str().unwrap()).unwrap();
    }
    if change == "purpose" {
        purpose = "second-purpose";
    }
    if change == "revision" {
        revision = "2";
    }
    let mut owner = setup::connect("ENGRAM_CURRENT_CONSENT_OWNER_URL").await;
    let tx = owner
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    tx.batch_execute("SET LOCAL ROLE engram_consent_receiver")
        .await
        .unwrap();
    tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose','engram-current-consent',true)", &[&p["tenant_id"].as_str().unwrap(), &p["site_id"].as_str().unwrap(), &p["receiver_actor_id"].as_str().unwrap()]).await.unwrap();
    let ticket = vec![serial; 32];
    assert_eq!(tx.execute("INSERT INTO engram.homewalk_consent_read_requests (ticket_sha256,tenant_id,site_id,receiver_actor_id,enrollment_id,native_session_id,transaction_id,backend_pid,caller_actor_id,caller_purpose,profile_sha256,imported_revision,manifest_sha256,import_request_sha256) SELECT public.digest($1::bytea,'sha256'),e.tenant_id,e.site_id,e.receiver_actor_id,e.enrollment_id,e.native_session_id,$2::text::xid8,$3,$4,$5,CASE WHEN $7='profile' THEN decode(repeat('55',32),'hex') ELSE e.profile_sha256 END,$6::text::numeric,CASE WHEN $7='manifest' THEN decode(repeat('55',32),'hex') ELSE b.manifest_sha256 END,decode(repeat('01',32),'hex') FROM engram.homewalk_consent_enrollments e JOIN engram.homewalk_consent_manifest_bindings b USING (enrollment_id) WHERE b.imported_revision=1", &[&ticket,&xid,&backend,&actor,&purpose,&revision,&change]).await.unwrap(),1);
    tx.commit().await.unwrap();
    ticket
}

async fn denied(tx: &Transaction<'_>, ticket: &[u8], receiver: Uuid) {
    denied_without_scope(tx, ticket, receiver).await;
    assert_scope(tx).await;
}

async fn denied_without_scope(tx: &Transaction<'_>, ticket: &[u8], receiver: Uuid) {
    tx.batch_execute("SAVEPOINT rejected_ticket").await.unwrap();
    let error = tx
        .query_one(
            "SELECT * FROM engram.read_current_consent($1,$2)",
            &[&ticket, &receiver],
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
    tx.batch_execute("ROLLBACK TO SAVEPOINT rejected_ticket")
        .await
        .unwrap();
}

async fn assert_scope(tx: &Transaction<'_>) {
    let p = defaults::profile();
    let row = tx.query_one("SELECT current_user,engram.current_tenant_id()::text,engram.current_site_id()::text,engram.current_actor_id()::text,engram.current_purpose()", &[]).await.unwrap();
    assert_eq!(row.get::<_, String>(0), "engram_app");
    for (index, key) in [(1, "tenant_id"), (2, "site_id"), (3, "receiver_actor_id")] {
        assert_eq!(row.get::<_, String>(index), p[key].as_str().unwrap());
    }
    assert_eq!(row.get::<_, String>(4), "fixture");
}
