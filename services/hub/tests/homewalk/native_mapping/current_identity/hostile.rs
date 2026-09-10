//! Administrative corruption is a negative fixture only; every positive uses owners.
use super::*;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_exact_mapping_and_canonical_lineage_cannot_be_substituted() {
    let (all, mut run, receipt) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let original = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        original.identities()[0].state(),
        IdentityCheckState::Current
    );
    let mapping = Uuid::from_slice(&receipt.entity_mappings[0].mapping_receipt_event_id).unwrap();
    let human = fixture::id(&all["source_actors"]["human"]);
    let model = fixture::id(&all["source_actors"]["model"]);
    let batch = Uuid::from_slice(&run.request.candidate_batch_event_id).unwrap();
    let review = Uuid::from_slice(
        &run.request
            .import_request
            .as_ref()
            .unwrap()
            .review_receipt_event_ids[0],
    )
    .unwrap();
    // Closed fixture strings only; all USER immutability guards restored before reads.
    // Each substitution starts from the same genuine source/mapping, then is restored.
    for (table, column, expression) in [
        (
            "homewalk_identity_reviews",
            "candidate_sha256",
            "decode(repeat('00',32),'hex')".to_owned(),
        ),
        (
            "homewalk_identity_reviews",
            "external_candidate_id",
            "'wrong-candidate'".to_owned(),
        ),
        (
            "homewalk_identity_reviews",
            "candidate_batch_event_id",
            format!("'{mapping}'::uuid"),
        ),
        (
            "homewalk_identity_reviews",
            "assessment_event_id",
            format!("'{review}'::uuid"),
        ),
        (
            "homewalk_external_identities",
            "declaration_event_id",
            format!("'{batch}'::uuid"),
        ),
        (
            "identity_hypotheses",
            "proposed_by_actor_id",
            format!("'{human}'::uuid"),
        ),
        (
            "identity_hypotheses",
            "observation_event_id",
            format!("'{batch}'::uuid"),
        ),
        (
            "identity_resolution_outcomes",
            "actor_id",
            format!("'{model}'::uuid"),
        ),
        (
            "identity_resolution_outcomes",
            "resolution_event_id",
            format!("'{batch}'::uuid"),
        ),
        (
            "identity_resolution_outcomes",
            "selected_probability",
            "0.5".to_owned(),
        ),
        (
            "identity_resolution_outcomes",
            "reason",
            "'different-human-intent'".to_owned(),
        ),
    ] {
        admin.batch_execute(&format!("CREATE TEMP TABLE saved_identity_field AS SELECT {column} FROM engram.{table};
            BEGIN; ALTER TABLE engram.{table} DISABLE TRIGGER USER;
            UPDATE engram.{table} SET {column}={expression}; ALTER TABLE engram.{table} ENABLE TRIGGER USER; COMMIT;")).await.unwrap();
        let before = inventory().await;
        assert!(
            report(&mut run, &receipt).await.is_err(),
            "substituted {table}.{column} must not be accepted or silently unknown"
        );
        assert_eq!(inventory().await, before);
        admin.batch_execute(&format!("BEGIN; ALTER TABLE engram.{table} DISABLE TRIGGER USER;
            UPDATE engram.{table} SET {column}=(SELECT {column} FROM saved_identity_field);
            ALTER TABLE engram.{table} ENABLE TRIGGER USER; COMMIT; DROP TABLE saved_identity_field;")).await.unwrap();
    }
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities(),
        original.identities()
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_missing_mapping_is_unavailable_without_creating_one() {
    let (_, mut run, receipt) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("BEGIN; ALTER TABLE engram.homewalk_identity_reviews DISABLE TRIGGER USER; DELETE FROM engram.homewalk_identity_reviews;
        ALTER TABLE engram.homewalk_identity_reviews ENABLE TRIGGER USER; COMMIT;").await.unwrap();
    let before = inventory().await;
    let result = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        result.identities()[0].state(),
        IdentityCheckState::Unavailable
    );
    assert!(result.identities()[0].current().is_none());
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_missing_normalization_is_not_repaired() {
    let (_, mut run, receipt) = ready().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    admin.batch_execute("BEGIN; ALTER TABLE engram.homewalk_identity_evidence DISABLE TRIGGER USER; DELETE FROM engram.homewalk_identity_evidence;
        ALTER TABLE engram.homewalk_identity_evidence ENABLE TRIGGER USER; COMMIT;").await.unwrap();
    let before = inventory().await;
    let result = report(&mut run, &receipt).await.unwrap();
    assert_eq!(
        result.identities()[0].state(),
        IdentityCheckState::Unavailable
    );
    assert!(result.qualification().candidates()[0]
        .reasons()
        .contains(&Reason::SourceEvidenceUnavailable));
    assert_eq!(inventory().await, before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_request_import_and_controller_are_not_caller_attestations() {
    let (_, mut run, receipt) = ready().await;
    let before = inventory().await;
    for (secret, id) in [
        (
            run.grants[3].secret(),
            Uuid::from_slice(&receipt.import_id).unwrap(),
        ),
        (run.grants[2].secret(), super::super::id(0xfdd)),
    ] {
        assert!(run
            .store
            .qualify_native_reviews(
                secret,
                id,
                &fixture::profile(),
                ExactTimestamp::new(1_700_000_000, 101).unwrap(),
                &mut run.owner
            )
            .await
            .is_err());
        assert_eq!(inventory().await, before);
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_order_independence_never_ignores_probability_or_duplicate_keys() {
    let (_, mut run, receipt) = ready_same().await;
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let original = report(&mut run, &receipt).await.unwrap();
    let hypothesis = original.identities()[0].current().unwrap().hypothesis_id();
    // The genuine SAME assessment is [NEW,known], SQL reload is [known,NEW].
    // Preserve both keys while changing the exact probability mass distribution.
    admin.batch_execute(&format!("CREATE TEMP TABLE saved_distribution AS SELECT * FROM engram.identity_hypothesis_candidates WHERE hypothesis_id='{hypothesis}';
        BEGIN; ALTER TABLE engram.identity_hypothesis_candidates DISABLE TRIGGER USER;
        UPDATE engram.identity_hypothesis_candidates SET probability=CASE WHEN new_entity THEN 0.3 ELSE 0.7 END WHERE hypothesis_id='{hypothesis}';
        ALTER TABLE engram.identity_hypothesis_candidates ENABLE TRIGGER USER; COMMIT;")).await.unwrap();
    let changed = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, changed);
    // Deliberate invalid-storage fixture: temporarily remove the uniqueness index
    // to prove the canonical reader also rejects duplicate keys, not just SQL.
    // No new rows or positive qualifications are inserted; restore guards/data below.
    admin.batch_execute(&format!("BEGIN; DROP INDEX engram.identity_hypothesis_candidates_one_new_entity;
        ALTER TABLE engram.identity_hypothesis_candidates DISABLE TRIGGER USER;
        UPDATE engram.identity_hypothesis_candidates SET new_entity=true,candidate_entity_id=NULL,probability=0.5 WHERE hypothesis_id='{hypothesis}';
        ALTER TABLE engram.identity_hypothesis_candidates ENABLE TRIGGER USER; COMMIT;")).await.unwrap();
    let duplicate = inventory().await;
    assert!(report(&mut run, &receipt).await.is_err());
    assert_eq!(inventory().await, duplicate);
    admin.batch_execute("BEGIN; ALTER TABLE engram.identity_hypothesis_candidates DISABLE TRIGGER USER;
        UPDATE engram.identity_hypothesis_candidates c SET new_entity=s.new_entity,candidate_entity_id=s.candidate_entity_id,probability=s.probability
        FROM saved_distribution s WHERE s.candidate_id=c.candidate_id;
        ALTER TABLE engram.identity_hypothesis_candidates ENABLE TRIGGER USER;
        CREATE UNIQUE INDEX identity_hypothesis_candidates_one_new_entity ON engram.identity_hypothesis_candidates(tenant_id,site_id,hypothesis_id) WHERE new_entity;
        COMMIT;").await.unwrap();
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities(),
        original.identities()
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_same_target_uses_visible_canonical_purpose_scope() {
    let (_, mut run, receipt) = ready_same().await;
    let before = report(&mut run, &receipt).await.unwrap();
    let target = before.identities()[0]
        .current()
        .unwrap()
        .resolved_entity_id();
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Administrative compatibility setup of an existing owner-created target.
    // This is not proof of a public scope-expansion workflow or a new grant API.
    admin.execute("UPDATE engram.entities SET purpose_scope=ARRAY['fixture','another-purpose'] WHERE entity_id=$1", &[&target]).await.unwrap();
    let inventory_before = inventory().await;
    let after = report(&mut run, &receipt).await.unwrap();
    assert_eq!(after.identities(), before.identities());
    assert_eq!(inventory().await, inventory_before);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_observed_source_keeps_exact_receiving_scope() {
    let (_, mut run, receipt) = ready().await;
    let original = report(&mut run, &receipt).await.unwrap();
    let observed = original.identities()[0]
        .current()
        .unwrap()
        .observed_entity_id();
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    for column in ["purpose_scope", "privacy_scope"] {
        let saved: Vec<String> = admin
            .query_one(
                &format!("SELECT {column} FROM engram.entities WHERE entity_id=$1"),
                &[&observed],
            )
            .await
            .unwrap()
            .get(0);
        let mut expanded = saved.clone();
        expanded.push("additional-scope".to_owned());
        expanded.sort();
        admin
            .execute(
                &format!("UPDATE engram.entities SET {column}=$1 WHERE entity_id=$2"),
                &[&expanded, &observed],
            )
            .await
            .unwrap();
        let before = inventory().await;
        assert!(
            report(&mut run, &receipt).await.is_err(),
            "source {column} must retain its exact receiving scope"
        );
        assert_eq!(inventory().await, before);
        admin
            .execute(
                &format!("UPDATE engram.entities SET {column}=$1 WHERE entity_id=$2"),
                &[&saved, &observed],
            )
            .await
            .unwrap();
    }
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities(),
        original.identities()
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn current_identity_external_key_cannot_borrow_other_session_producer_or_kind() {
    let (_, mut run, receipt) = ready().await;
    let original = report(&mut run, &receipt).await.unwrap();
    let admin = super::super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    for (column, value) in [
        ("producer_namespace", "other-producer"),
        ("source_session_id", "other-session"),
        ("external_identity_id", "other-anchor"),
        ("identity_kind", "OBSERVED_ANCHOR"),
    ] {
        let saved: String = admin
            .query_one(
                &format!("SELECT {column} FROM engram.homewalk_external_identities"),
                &[],
            )
            .await
            .unwrap()
            .get(0);
        admin
            .batch_execute("ALTER TABLE engram.homewalk_external_identities DISABLE TRIGGER USER")
            .await
            .unwrap();
        admin
            .execute(
                &format!("UPDATE engram.homewalk_external_identities SET {column}=$1"),
                &[&value],
            )
            .await
            .unwrap();
        admin
            .batch_execute("ALTER TABLE engram.homewalk_external_identities ENABLE TRIGGER USER")
            .await
            .unwrap();
        let before = inventory().await;
        let result = report(&mut run, &receipt).await.unwrap();
        assert_eq!(
            result.identities()[0].state(),
            IdentityCheckState::Unavailable
        );
        assert!(result.identities()[0].current().is_none());
        assert_eq!(inventory().await, before);
        admin
            .batch_execute("ALTER TABLE engram.homewalk_external_identities DISABLE TRIGGER USER")
            .await
            .unwrap();
        admin
            .execute(
                &format!("UPDATE engram.homewalk_external_identities SET {column}=$1"),
                &[&saved],
            )
            .await
            .unwrap();
        admin
            .batch_execute("ALTER TABLE engram.homewalk_external_identities ENABLE TRIGGER USER")
            .await
            .unwrap();
    }
    assert_eq!(
        report(&mut run, &receipt).await.unwrap().identities(),
        original.identities()
    );
}
