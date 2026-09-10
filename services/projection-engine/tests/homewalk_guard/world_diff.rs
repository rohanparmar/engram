//! Genuine signed admission remains unqualified for the generic world reader.
use super::*;
use engram_projection_engine::{
    read_world_memory, read_world_memory_diff, WorldDiffRequest, WorldReadRequest,
};

async fn inventory(admin: &Client) -> Vec<(String, Vec<String>)> {
    let tables = admin
        .query(
            "SELECT tablename FROM pg_tables WHERE schemaname='engram' ORDER BY tablename",
            &[],
        )
        .await
        .unwrap();
    let mut state = Vec::new();
    for row in tables {
        let table: String = row.get(0);
        assert!(table
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        let records = admin.query(&format!("SELECT encode(public.digest(row_to_json(t)::text,'sha256'),'hex') FROM engram.{table} t ORDER BY 1"), &[]).await.unwrap();
        state.push((table, records.into_iter().map(|row| row.get(0)).collect()));
    }
    state
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn atomic_world_diff_retains_generic_homewalk_qualification_refusal() {
    let mut fixture = Fixture::new().await;
    let legacy = fixture.append(false, 40, 15).await;
    let projection = request(&legacy, &fixture.legacy);
    let target = projection.target().clone();
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    assert_eq!(
        projector.project_key(projection).await.unwrap().status(),
        ProjectKeyStatus::Changed
    );
    let row = fixture
        .admin
        .query_one(
            "SELECT recorded_at_seconds,recorded_at_nanos FROM engram.belief_history",
            &[],
        )
        .await
        .unwrap();
    let first =
        ExactTimestamp::new(row.get(0), u32::try_from(row.get::<_, i32>(1)).unwrap()).unwrap();
    let later = ExactTimestamp::new(first.seconds() + 1, first.nanos()).unwrap();
    let diff = WorldDiffRequest::new(context(), vec![target.clone()], first, later).unwrap();
    let current = WorldReadRequest::new(context(), vec![target], RebuildPoint::Current).unwrap();
    let mut reader = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    read_world_memory_diff(&mut reader, &diff).await.unwrap();
    read_world_memory(&mut reader, &current).await.unwrap();
    let homewalk = fixture.append(true, 41, 17).await;
    let edge = NewClaimRelation::new(
        EdgeId::from_bytes(id(50).into_bytes()).unwrap(),
        homewalk.claim_id(),
        legacy.claim_id(),
        ClaimRelationKind::Supports,
        EdgeProvenance::new(legacy.provenance().clone(), None),
        EdgeScope::new(
            scope().tenant_id(),
            scope().site_id(),
            ScopeValue::new("fixture").unwrap(),
        ),
        StructuredValue::empty(),
    )
    .unwrap();
    fixture.claims.append_claim_relation(&edge).await.unwrap();
    let baseline = inventory(&fixture.admin).await;
    assert!(matches!(
        read_world_memory_diff(&mut reader, &diff).await,
        Err(RebuildError::ImmutableInputUnavailable)
    ));
    assert!(matches!(
        read_world_memory(&mut reader, &current).await,
        Err(RebuildError::ImmutableInputUnavailable)
    ));
    assert_eq!(inventory(&fixture.admin).await, baseline);
}
