//! Existing privacy, immutable history and isolation checks stay authoritative.

use super::*;

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_rejects_wrong_scope_before_wait() {
    let mut fixture = Fixture::new().await;
    let value = row(&mut fixture, ClaimRelationKind::Contradicts).await;
    let mut reader = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = reader.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    hold_scope_latch(&tx).await;
    let mut writer = named_client().await;
    for (field, invalid) in [
        ("tenant_id", serde_json::json!(id(99))),
        ("site_id", serde_json::json!(id(99))),
        ("proposed_by_actor_id", serde_json::json!(id(21))),
        ("purpose_scope", serde_json::json!(["other"])),
        ("purpose_scope", serde_json::json!(["fixture", "other"])),
        ("claim_edge_contract_version", serde_json::json!(0)),
    ] {
        let mut wrong = value.clone();
        wrong[field] = invalid;
        let attempt = writer.transaction().await.unwrap();
        scope_claim_transaction(&attempt, &context()).await.unwrap();
        let error =
            tokio::time::timeout(Duration::from_secs(10), attempt.execute(INSERT, &[&wrong]))
                .await
                .expect("invalid receiving scope must fail without awaiting the live scope latch")
                .unwrap_err();
        assert_eq!(error.code(), Some(&SqlState::CHECK_VIOLATION));
        assert_eq!(
            error.as_db_error().unwrap().message(),
            "claim edge parent invariant violation"
        );
        attempt.rollback().await.unwrap();
    }
    assert_eq!(edge_count(&tx).await, 1);
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_keeps_cycle_isolation_and_hidden_parent_denial() {
    let mut fixture = Fixture::new().await;
    let value = row(&mut fixture, ClaimRelationKind::Supports).await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    for isolation in [IsolationLevel::RepeatableRead, IsolationLevel::Serializable] {
        let tx = client
            .build_transaction()
            .isolation_level(isolation)
            .start()
            .await
            .unwrap();
        scope_claim_transaction(&tx, &context()).await.unwrap();
        let error = tx.execute(INSERT, &[&value]).await.unwrap_err();
        assert_eq!(error.code(), Some(&SqlState::ACTIVE_SQL_TRANSACTION));
        assert_eq!(
            error.as_db_error().unwrap().message(),
            "claim edge cycle guard requires read committed isolation"
        );
        tx.rollback().await.unwrap();
    }
    fixture.admin.batch_execute("CREATE POLICY hide_edge_parent ON engram.claims AS RESTRICTIVE FOR SELECT TO engram_app USING (claim_id <> '01989abc-0000-7000-8000-000000000029'::uuid)").await.unwrap();
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    assert_eq!(
        tx.execute(INSERT, &[&value]).await.unwrap_err().code(),
        Some(&SqlState::CHECK_VIOLATION)
    );
    tx.rollback().await.unwrap();
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn scope_latch_preserves_evidence_snapshot_isolation_and_readonly_denial() {
    let mut fixture = Fixture::new().await;
    let claim = fixture.append(false, 40, 15).await;
    evidence::admit_and_open().await;
    let candidate = |number| {
        NewClaimEvidenceRelation::new(
            EdgeId::from_bytes(id(number).into_bytes()).unwrap(),
            claim.claim_id(),
            EventEvidenceReferenceKey::new(EventId::from_bytes(id(32).into_bytes()).unwrap(), 0)
                .unwrap(),
            EvidenceRelationKind::DerivedFrom,
            EdgeProvenance::new(claim.provenance().clone(), None),
            EdgeScope::new(
                scope().tenant_id(),
                scope().site_id(),
                ScopeValue::new("fixture").unwrap(),
            ),
            StructuredValue::empty(),
        )
    };
    fixture
        .claims
        .append_claim_evidence_relation(&candidate(50))
        .await
        .unwrap();
    let mut value: serde_json::Value = fixture
        .admin
        .query_one(
            "SELECT to_jsonb(edge) FROM engram.claim_edges edge WHERE edge_id=$1",
            &[&id(50)],
        )
        .await
        .unwrap()
        .get(0);
    value["edge_id"] = id(51).to_string().into();
    value["canonical_v1_bytes"] = bytea(&candidate(51).canonical_v1_bytes()).into();
    value["canonical_v1_sha256"] = bytea(candidate(51).append_fingerprint().as_bytes()).into();
    value["append_request_sha256"] = value["canonical_v1_sha256"].clone();
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    for isolation in [IsolationLevel::RepeatableRead, IsolationLevel::Serializable] {
        let tx = client
            .build_transaction()
            .isolation_level(isolation)
            .start()
            .await
            .unwrap();
        scope_claim_transaction(&tx, &context()).await.unwrap();
        assert_eq!(tx.execute(INSERT, &[&value]).await.unwrap(), 1);
        tx.rollback().await.unwrap();
    }
    let tx = fixture.admin.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    tx.batch_execute("SET LOCAL ROLE engram_readonly")
        .await
        .unwrap();
    assert_eq!(
        tx.execute(INSERT, &[&value]).await.unwrap_err().code(),
        Some(&SqlState::INSUFFICIENT_PRIVILEGE)
    );
    tx.rollback().await.unwrap();
}
