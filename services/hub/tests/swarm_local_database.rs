//! Actual canonical login audit through the Engram-only public setup seam.

use engram_hub::mission::local_database::{provision_json, LocalDatabaseError as Error};
use serde_json::{json, Value};
use tokio::task::JoinSet;
use tokio_postgres::{Client, Config, NoTls};
use uuid::Uuid;

async fn connect(url: &str, tasks: &mut JoinSet<()>) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tasks.spawn(async move { connection.await.unwrap() });
    client
}

#[tokio::test]
#[ignore = "actual isolated PostgreSQL through tests/swarm/local_database/run.py"]
#[allow(
    clippy::too_many_lines,
    reason = "ordered failures and exact concurrent retry against one immutable singleton audit"
)]
async fn provisioned_pair_authenticates_and_exact_retry_retains_audit() {
    let admin_url = std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap();
    let config: Config = admin_url.parse().unwrap();
    let app_password = format!("synthetic-app-{}", Uuid::now_v7().simple());
    let reserved_password = format!("synthetic-reserved-{}", Uuid::now_v7().simple());
    let app_url = format!(
        "host=127.0.0.1 port={} dbname=engram user=swarm_fixture_app password={app_password}",
        config.get_ports()[0]
    );
    let reserved_url = format!(
        "host=127.0.0.1 port={} dbname=engram user=swarm_fixture_reserved password={reserved_password}",
        config.get_ports()[0]
    );
    let input = serde_json::to_vec(&json!({
        "schema_version":"engram.swarm-demo/local-database.v1",
        "setup_url":admin_url,"database_url":app_url,"reserved_consent_url":reserved_url
    }))
    .unwrap();
    let mut tasks = JoinSet::new();
    let admin = connect(&admin_url, &mut tasks).await;
    assert!(admin
        .query_one(
            "SELECT engram_meta.homewalk_runtime_logins_valid(true)",
            &[]
        )
        .await
        .unwrap()
        .get::<_, bool>(0));

    admin.batch_execute("CREATE ROLE swarm_fixture_admin LOGIN PASSWORD 'synthetic-unprivileged-admin' NOSUPERUSER NOINHERIT").await.unwrap();
    let mut unprivileged: Value = serde_json::from_slice(&input).unwrap();
    unprivileged["setup_url"] = format!("host=127.0.0.1 port={} dbname=engram user=swarm_fixture_admin password=synthetic-unprivileged-admin", config.get_ports()[0]).into();
    assert_eq!(
        provision_json(&serde_json::to_vec(&unprivileged).unwrap()).await,
        Err(Error::AccessDenied)
    );
    admin
        .batch_execute("DROP ROLE swarm_fixture_admin")
        .await
        .unwrap();

    cancelled_setup_closes_its_connection(&admin, &input).await;

    // A borrowed existing role must never be adopted, granted or rotated.
    admin
        .batch_execute("CREATE ROLE swarm_fixture_app NOLOGIN")
        .await
        .unwrap();
    assert_eq!(provision_json(&input).await, Err(Error::Conflict));
    assert!(!admin.query_one("SELECT rolcanlogin OR pg_has_role(oid,'engram_app','MEMBER') FROM pg_roles WHERE rolname='swarm_fixture_app'", &[]).await.unwrap().get::<_, bool>(0));
    admin
        .batch_execute("DROP ROLE swarm_fixture_app")
        .await
        .unwrap();

    // The new test-only failure trigger rejects audit INSERT after both CREATE
    // ROLE statements. Canonical immutable triggers remain installed throughout.
    admin.batch_execute("CREATE FUNCTION public.swarm_fixture_abort_login() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'synthetic login-audit abort'; END $$; CREATE TRIGGER swarm_fixture_abort BEFORE INSERT ON engram_meta.homewalk_runtime_logins FOR EACH ROW EXECUTE FUNCTION public.swarm_fixture_abort_login()").await.unwrap();
    assert_eq!(
        provision_json(&input).await,
        Err(Error::DatabaseUnavailable)
    );
    assert_eq!(admin.query_one("SELECT count(*) FROM pg_roles WHERE rolname IN ('swarm_fixture_app','swarm_fixture_reserved')", &[]).await.unwrap().get::<_, i64>(0), 0);
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram_meta.homewalk_runtime_logins",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    admin.batch_execute("DROP TRIGGER swarm_fixture_abort ON engram_meta.homewalk_runtime_logins; DROP FUNCTION public.swarm_fixture_abort_login()").await.unwrap();

    let (first, concurrent) = tokio::join!(provision_json(&input), provision_json(&input));
    let receipt = first.unwrap();
    assert_eq!(receipt, concurrent.unwrap());
    let parsed: Value = serde_json::from_slice(&receipt).unwrap();
    assert_eq!(parsed["status"], "PROVISIONED");
    assert_eq!(parsed.as_object().unwrap().len(), 3);
    assert_eq!(receipt, provision_json(&input).await.unwrap());
    let public = String::from_utf8(receipt).unwrap();
    assert!(!public.contains(&app_password) && !public.contains(&reserved_password));

    let mut changed = input.clone();
    changed.push(b' ');
    assert_eq!(provision_json(&changed).await, Err(Error::Conflict));
    assert_eq!(
        admin
            .query_one(
                "SELECT count(*) FROM engram_meta.homewalk_runtime_logins",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert!(admin
        .query_one(
            "SELECT engram_meta.homewalk_runtime_logins_valid(true)",
            &[]
        )
        .await
        .unwrap()
        .get::<_, bool>(0));
    let app = connect(&app_url, &mut tasks).await;
    let identity = app.query_one("SELECT current_user=session_user,pg_has_role(session_user,'engram_app','MEMBER'),pg_has_role(session_user,'engram_consent_receiver','MEMBER'),rolsuper,rolinherit FROM pg_roles WHERE rolname=session_user", &[]).await.unwrap();
    assert!(identity.get::<_, bool>(0) && identity.get::<_, bool>(1));
    assert!(
        !identity.get::<_, bool>(2) && !identity.get::<_, bool>(3) && !identity.get::<_, bool>(4)
    );
    app.batch_execute("SET ROLE engram_app").await.unwrap();
    assert!(app
        .query("SELECT * FROM engram_meta.homewalk_runtime_logins", &[])
        .await
        .is_err());

    let mut wrong: Config = app_url.parse().unwrap();
    wrong.password(&reserved_password);
    let error = wrong
        .connect(NoTls)
        .await
        .err()
        .expect("password separation");
    assert_eq!(
        error.code(),
        Some(&tokio_postgres::error::SqlState::INVALID_PASSWORD)
    );
    let reserved = connect(&reserved_url, &mut tasks).await;
    let row = reserved.query_one("SELECT pg_has_role(session_user,'engram_app','MEMBER'),pg_has_role(session_user,'engram_consent_receiver','MEMBER')", &[]).await.unwrap();
    assert!(!row.get::<_, bool>(0) && row.get::<_, bool>(1));
    reserved
        .batch_execute("SET ROLE engram_consent_receiver")
        .await
        .unwrap();
    assert!(reserved
        .query("SELECT * FROM engram_meta.homewalk_runtime_logins", &[])
        .await
        .is_err());

    // Current catalog validity is rechecked before a retained receipt is used.
    admin
        .batch_execute("ALTER ROLE swarm_fixture_reserved INHERIT")
        .await
        .unwrap();
    assert_eq!(provision_json(&input).await, Err(Error::Conflict));
    admin
        .batch_execute("ALTER ROLE swarm_fixture_reserved NOINHERIT")
        .await
        .unwrap();
    assert!(provision_json(&input).await.is_ok());
    tasks.shutdown().await;
}

async fn cancelled_setup_closes_its_connection(admin: &Client, input: &[u8]) {
    admin.batch_execute("BEGIN; SELECT pg_advisory_xact_lock(hashtextextended('engram.local-homewalk-runtime-logins/v1',0))").await.unwrap();
    let mut request: Value = serde_json::from_slice(input).unwrap();
    request["setup_url"] = format!(
        "{}?application_name=swarm_fixture_cancel",
        request["setup_url"].as_str().unwrap()
    )
    .into();
    let bytes = serde_json::to_vec(&request).unwrap();
    let mut pending = JoinSet::new();
    pending.spawn(async move { provision_json(&bytes).await });
    for expected in [true, false] {
        // The owner drops its socket immediately; PostgreSQL may observe that
        // only after its configured 3-second lock timeout wakes the backend.
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                admin.batch_execute("SELECT pg_stat_clear_snapshot()").await.unwrap();
                let present = admin.query_one("SELECT EXISTS(SELECT FROM pg_stat_activity WHERE application_name='swarm_fixture_cancel' AND (NOT $1::boolean OR wait_event='advisory'))", &[&expected]).await.unwrap().get::<_, bool>(0);
                if present == expected { break; }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }).await.unwrap_or_else(|_| panic!("setup connection expected present={expected}"));
        tokio::time::timeout(std::time::Duration::from_secs(1), pending.shutdown())
            .await
            .unwrap();
    }
    admin.batch_execute("ROLLBACK").await.unwrap();
}

#[tokio::test]
async fn malformed_or_unbound_private_inputs_refuse_without_connecting() {
    let mut request = json!({
        "schema_version":"engram.swarm-demo/local-database.v1",
        "setup_url":"host=127.0.0.1 port=1 dbname=engram user=postgres password=admin",
        "database_url":"host=127.0.0.1 port=1 dbname=engram user=fixture_app password=app",
        "reserved_consent_url":"host=127.0.0.1 port=1 dbname=engram user=fixture_reserved password=reserved"
    });
    for (key, bad) in [
        ("schema_version", "unknown"),
        ("database_url", "host=192.0.2.1 port=1 dbname=engram user=fixture_app password=app"),
        ("database_url", "host=localhost port=1 dbname=engram user=fixture_app password=app"),
        ("database_url", "host=127.0.0.1 port=2 dbname=engram user=fixture_app password=app"),
        ("database_url", "host=127.0.0.1 port=1 dbname=other user=fixture_app password=app"),
        ("database_url", "host=127.0.0.1 port=1 dbname=engram user=engram_app password=app"),
        ("database_url", "host=127.0.0.1 port=1 dbname=engram user=postgres password=app"),
        ("database_url", "host=127.0.0.1 port=1 dbname=engram user=fixture_app password=app options='-c role=engram_app'"),
        ("database_url", "host=127.0.0.1 port=1 dbname=engram user=fixture_app password=reserved"),
    ] {
        let previous = request[key].take();
        request[key] = bad.into();
        assert_eq!(provision_json(&serde_json::to_vec(&request).unwrap()).await, Err(Error::InvalidArgument), "case {key}");
        request[key] = previous;
    }
    request["database_url"] =
        "host=127.0.0.1 port=1 dbname=engram user=fixture_app password='pass word'".into();
    request["reserved_consent_url"] =
        "host=127.0.0.1 port=1 dbname=engram user=fixture_reserved password='pass\u{a0}word'"
            .into();
    assert_eq!(
        provision_json(&serde_json::to_vec(&request).unwrap()).await,
        Err(Error::InvalidArgument)
    );
    for bytes in [
        b"".to_vec(),
        b"{}".to_vec(),
        vec![b' '; 65_537],
        b"{\"schema_version\":\"x\",\"schema_version\":\"y\"}".to_vec(),
    ] {
        assert_eq!(provision_json(&bytes).await, Err(Error::InvalidArgument));
    }
}
