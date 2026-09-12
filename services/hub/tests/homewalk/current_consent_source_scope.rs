//! Receiver source SELECT uses canonical context guards without app membership.
use super::{defaults, setup};

const SOURCES: [&str; 5] = [
    "events",
    "event_admission_records",
    "actors",
    "evidence_objects",
    "site_event_local_policy",
];

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/current_consent_postgres.sh"]
async fn current_consent_source_reader_has_only_scoped_select() {
    drop(defaults::receiver().await);
    let profile = defaults::profile();
    let mut receiver = setup::connect("ENGRAM_CURRENT_CONSENT_OWNER_URL").await;
    receiver
        .batch_execute("SET ROLE engram_consent_receiver")
        .await
        .unwrap();
    for table in SOURCES {
        let row = receiver.query_one("SELECT has_table_privilege(current_user,$1,'SELECT'),has_table_privilege(current_user,$1,'INSERT'),has_table_privilege(current_user,$1,'UPDATE'),has_table_privilege(current_user,$1,'DELETE'),has_table_privilege(current_user,$1,'TRUNCATE')", &[&format!("engram.{table}")]).await.unwrap();
        assert!(row.get::<_, bool>(0));
        assert!((1..5).all(|index| !row.get::<_, bool>(index)));
        assert_eq!(
            receiver
                .query_one(&format!("SELECT count(*) FROM engram.{table}"), &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0
        );
    }
    for table in [
        "claims",
        "entities",
        "event_projection_outbox",
        "homewalk_imports",
        "homewalk_capability_grants",
    ] {
        assert!(!receiver
            .query_one(
                "SELECT has_table_privilege(current_user,$1,'SELECT')",
                &[&format!("engram.{table}")]
            )
            .await
            .unwrap()
            .get::<_, bool>(0));
    }
    let exact = [
        profile["tenant_id"].as_str().unwrap(),
        profile["site_id"].as_str().unwrap(),
        profile["receiver_actor_id"].as_str().unwrap(),
        profile["source_purpose"].as_str().unwrap(),
    ];
    for changed in [
        None,
        Some((0, "01989abc-0000-7000-8000-000000000099")),
        Some((1, "01989abc-0000-7000-8000-000000000099")),
        Some((2, "")),
        Some((3, "")),
        Some((3, "unrelated-purpose")),
        Some((3, "engram-current-consent")),
    ] {
        let mut context = exact;
        if let Some((index, value)) = changed {
            context[index] = value;
        }
        let tx = receiver.transaction().await.unwrap();
        tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose',$4,true)", &[&context[0],&context[1],&context[2],&context[3]]).await.unwrap();
        for table in SOURCES {
            let count = tx
                .query_one(&format!("SELECT count(*) FROM engram.{table}"), &[])
                .await
                .unwrap()
                .get::<_, i64>(0);
            if changed.is_none() {
                assert!(count > 0, "{table}");
            } else {
                assert_eq!(count, 0, "{table}");
            }
        }
        tx.commit().await.unwrap();
    }
}
