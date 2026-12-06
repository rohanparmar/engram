//! Actual admitted sources and canonical Claims; no Homewalk qualification.

use std::fmt::Write as _;
use std::time::Duration;

use ed25519_dalek::SigningKey;
use engram_core::claim::{
    Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
    ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
    ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    ClaimRelationKind, EdgeId, EdgeProvenance, EdgeScope, NewClaimRelation,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_core::event::{
    evidence_object_schema_registration, EventSchemaRegistration, SchemaAdmission,
};
use engram_core::homewalk_admission::{review_schema_registration, source_schema_registrations};
use engram_core::proto::{EventEnvelope, EvidenceObject};
use engram_core::signature::{sign, verify, KeyValidity, SigningKeyRecord, VerificationKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::claims::{scope_claim_transaction, ClaimStore, ClaimStoreContext};
use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
use engram_hub::homewalk::admission::{
    CapabilityKind, HomewalkAdmissionStore, LocalHomewalkContext, SourceRole,
};
use engram_projection_engine::{
    rebuild_beliefs, PostgresProjectionRepository, ProjectKeyRequest, ProjectKeyStatus,
    ProjectionError, ProjectionRepository, RebuildError, RebuildPoint, RebuildRequest,
};
use engram_state::starter::{
    BoundValidatorResult, StarterProfile, StarterProjectionTarget, ValidationTarget,
};
use engram_validators::{
    contract::ValidatorVerdict,
    integrity::{validate_source_registration, validate_source_signature},
    schema::{validate_schema, SchemaInput},
    simple_temporal::validate_expiry,
};
use prost::Message as _;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

const GOLDEN: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");

#[path = "homewalk_guard/correction.rs"]
mod correction;

#[path = "homewalk_guard/rc_edge_exclusion.rs"]
mod rc_edge_exclusion;

#[tokio::test]
#[ignore = "fresh PostgreSQL and real Inspector binary: projection_guard_postgres.sh"]
async fn inspector_legacy_history_writer_and_exact_retry_remain_valid() {
    let mut fixture = Fixture::new().await;
    fixture.append(false, 40, 15).await;
    let status = std::process::Command::new("python3")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/homewalk_demo/projection_guard_inspector.py"
        ))
        .status()
        .unwrap();
    assert!(status.success());
    let counts = projection_counts(&fixture.admin).await;
    assert_eq!(counts[0], 1);
    assert!(counts[1] > 0);
    assert_eq!(
        fixture
            .admin
            .query_one("SELECT count(*) FROM engram.belief_history_claims", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn homewalk_generic_supports_cannot_project_without_source_qualification() {
    let mut fixture = Fixture::new().await;
    let legacy = fixture.append(false, 40, 15).await;
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    let result = projector
        .project_key(request(&legacy, &fixture.legacy))
        .await
        .unwrap();
    assert_eq!(result.status(), ProjectKeyStatus::Changed);
    let baseline = projection_counts(&fixture.admin).await;
    assert_eq!(baseline, [1, 1, 1]);
    let unqualified = fixture.append(true, 41, 17).await;
    let result = projector
        .project_key(request(&unqualified, &fixture.homewalk))
        .await;
    assert_eq!(
        result.unwrap_err(),
        ProjectionError::SourceQualificationRequired
    );
    assert_eq!(projection_counts(&fixture.admin).await, baseline);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn generic_correction_cannot_launder_homewalk_origin_across_keys() {
    let mut fixture = Fixture::new().await;
    let original = fixture.append(true, 40, 17).await;
    let correction = fixture.append(false, 41, 15).await;
    let relation = NewClaimRelation::new(
        EdgeId::from_bytes(id(50).into_bytes()).unwrap(),
        correction.claim_id(),
        original.claim_id(),
        ClaimRelationKind::Corrects,
        EdgeProvenance::new(correction.provenance().clone(), None),
        EdgeScope::new(
            scope().tenant_id(),
            scope().site_id(),
            ScopeValue::new("fixture").unwrap(),
        ),
        StructuredValue::empty(),
    )
    .unwrap();
    fixture
        .claims
        .append_claim_relation(&relation)
        .await
        .unwrap();
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    assert_eq!(
        projector
            .project_key(request(&correction, &fixture.legacy))
            .await
            .unwrap_err(),
        ProjectionError::SourceQualificationRequired
    );
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn revoked_capture_grant_cannot_launder_ambiguous_generic_source() {
    check_capture_provenance(true).await;
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn expired_capture_grant_cannot_launder_ambiguous_generic_source() {
    check_capture_provenance(false).await;
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn canonical_lineage_cycles_terminate_without_qualifying_sources() {
    let mut fixture = Fixture::new().await;
    let first = fixture.append(false, 40, 15).await;
    let second = fixture.append(false, 41, 17).await;
    // Same-family directed cycles remain rejected by the accepted Edge owner.
    // This real mixed-family cycle is permitted and the origin walk is bounded.
    for (number, from, to, kind) in [
        (50, &first, &second, ClaimRelationKind::Supports),
        (51, &second, &first, ClaimRelationKind::DependsOn),
    ] {
        let edge = NewClaimRelation::new(
            EdgeId::from_bytes(id(number).into_bytes()).unwrap(),
            from.claim_id(),
            to.claim_id(),
            kind,
            EdgeProvenance::new(first.provenance().clone(), None),
            EdgeScope::new(
                scope().tenant_id(),
                scope().site_id(),
                ScopeValue::new("fixture").unwrap(),
            ),
            StructuredValue::empty(),
        )
        .unwrap();
        fixture.claims.append_claim_relation(&edge).await.unwrap();
    }
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    tx.batch_execute("SET LOCAL statement_timeout='2s'")
        .await
        .unwrap();
    tx.execute(
        "SELECT engram.require_generic_projection_sources($1)",
        &[&id(41)],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn transitive_origin_budget_counts_claims_across_exact_keys() {
    let mut fixture = Fixture::new().await;
    let anchor = fixture.append(false, 40, 15).await;
    for number in 1..=257_u16 {
        let mut bytes = id(0).into_bytes();
        bytes[8] = 0x90;
        bytes[14..].copy_from_slice(&number.to_be_bytes());
        let claim = fixture
            .append_identified(
                false,
                Uuid::from_bytes(bytes),
                if number <= 128 { 15 } else { 17 },
            )
            .await;
        if number > 128 {
            bytes[8] = 0xa0;
            let edge = NewClaimRelation::new(
                EdgeId::from_bytes(bytes).unwrap(),
                claim.claim_id(),
                anchor.claim_id(),
                ClaimRelationKind::Supports,
                EdgeProvenance::new(anchor.provenance().clone(), None),
                EdgeScope::new(
                    scope().tenant_id(),
                    scope().site_id(),
                    ScopeValue::new("fixture").unwrap(),
                ),
                StructuredValue::empty(),
            )
            .unwrap();
            fixture.claims.append_claim_relation(&edge).await.unwrap();
        }
    }
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    assert_eq!(
        projector
            .project_key(request(&anchor, &fixture.legacy))
            .await
            .unwrap_err(),
        ProjectionError::InputLimitExceeded
    );
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

async fn check_capture_provenance(revoke: bool) {
    let mut fixture = Fixture::new().await;
    let grant = fixture
        .receiver
        .issue(
            id(22),
            SourceRole::Capture,
            CapabilityKind::Import,
            if revoke {
                Duration::from_mins(5)
            } else {
                Duration::from_millis(1)
            },
        )
        .await
        .unwrap();
    let mut event = EventEnvelope::decode(fixture.legacy.as_slice()).unwrap();
    event.event_id = id(32).as_bytes().to_vec();
    event.source_actor_id = id(22).as_bytes().to_vec();
    event.signature = None;
    event.content_hash.clear();
    let payload = event.payload.as_mut().unwrap();
    let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
    object.source_actor_id.clone_from(&event.source_actor_id);
    object.evidence_id = id(33).as_bytes().to_vec();
    payload.value = object.encode_to_vec();
    let key = signing_key(22);
    let wire = sign(
        &SchemaAdmission::new(source_schema_registrations())
            .unwrap()
            .decode(&event.encode_to_vec())
            .unwrap(),
        &SigningKeyRecord::new(&key, validity()),
    )
    .unwrap()
    .wire()
    .to_vec();
    // Genuine generic admission intentionally has no Homewalk source sidecar.
    let mut ledger = SiteEventLedger::open_local_candidate(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap(),
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    assert!(matches!(
        ledger
            .append_local_candidate_batch(&[&wire])
            .await
            .unwrap()
            .results[0]
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    if revoke {
        fixture.receiver.revoke(grant.grant_id()).await.unwrap();
    } else {
        assert!(fixture.admin.query_one("SELECT expires_at <= clock_timestamp() FROM engram.homewalk_capability_grants WHERE grant_id=$1",&[&grant.grant_id()]).await.unwrap().get::<_,bool>(0));
    }
    fixture.legacy = wire;
    let claim = fixture.append(false, 40, 15).await;
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    assert_eq!(
        projector
            .project_key(request(&claim, &fixture.legacy))
            .await
            .unwrap_err(),
        ProjectionError::AmbiguousHomewalkSource
    );
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn hidden_anchor_cannot_be_probed_through_projection_source_check() {
    let mut fixture = Fixture::new().await;
    fixture.append(true, 40, 17).await;
    fixture.admin.batch_execute("CREATE POLICY test_hide_anchor ON engram.claims AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    assert_eq!(
        tx.query_one("SELECT count(*) FROM engram.claims", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    let error = tx
        .execute(
            "SELECT engram.require_generic_projection_sources($1)",
            &[&id(40)],
        )
        .await
        .unwrap_err();
    assert_eq!(error.code().unwrap().code(), "P7503");
    assert_eq!(
        error.as_db_error().unwrap().message(),
        "generic projection source unavailable"
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn hidden_incoming_lineage_denies_unchanged_and_readonly_rebuild() {
    let mut fixture = Fixture::new().await;
    let legacy = fixture.append(false, 40, 15).await;
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    assert_eq!(
        projector
            .project_key(request(&legacy, &fixture.legacy))
            .await
            .unwrap()
            .status(),
        ProjectKeyStatus::Changed
    );
    assert_eq!(
        projector
            .project_key(request(&legacy, &fixture.legacy))
            .await
            .unwrap()
            .status(),
        ProjectKeyStatus::Unchanged
    );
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
    fixture.admin.batch_execute("CREATE POLICY test_hide_lineage ON engram.claim_edges AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    assert_eq!(
        tx.query_one("SELECT count(*) FROM engram.claim_edges", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    tx.commit().await.unwrap();
    assert_eq!(
        projector
            .project_key(request(&legacy, &fixture.legacy))
            .await
            .unwrap_err(),
        ProjectionError::NotFound
    );
    let result = rebuild_beliefs(
        &mut client,
        &RebuildRequest::new(context(), RebuildPoint::Current),
        &signing_key(4),
    )
    .await;
    assert_eq!(result.unwrap_err(), RebuildError::ImmutableInputUnavailable);
    assert_eq!(projection_counts(&fixture.admin).await, [1, 1, 1]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn application_sql_cannot_downgrade_homewalk_to_legacy_belief() {
    let mut fixture = Fixture::new().await;
    fixture.append(false, 40, 15).await;
    fixture.append(true, 41, 17).await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    insert_legacy_belief(&mut client, 60, 15, 40).await.unwrap();
    assert_eq!(projection_counts(&fixture.admin).await, [1, 0, 0]);
    let error = insert_legacy_belief(&mut client, 61, 17, 41)
        .await
        .unwrap_err();
    assert_eq!(error.code().unwrap().code(), "P7503");
    assert_eq!(projection_counts(&fixture.admin).await, [1, 0, 0]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn wildcard_v0_output_cannot_skip_modern_homewalk_key() {
    check_unlinked_v0_scope(&["*"]).await;
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn multipurpose_v0_output_cannot_skip_modern_homewalk_key() {
    check_unlinked_v0_scope(&["fixture", "other"]).await;
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn legacy_history_cannot_supply_unbound_json_provenance() {
    let mut fixture = Fixture::new().await;
    fixture.append(false, 40, 15).await;
    fixture.append(true, 41, 17).await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    insert_legacy_belief(&mut client, 60, 15, 40).await.unwrap();
    let snapshot = serde_json::json!({"subject_entity_id":id(15),
        "supporting_claim_ids":[id(41)],"contradicting_claim_ids":[]});
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    tx.execute(
        "INSERT INTO engram.belief_history
        (belief_history_id,belief_id,tenant_id,site_id,snapshot,projection_version,purpose_scope)
        VALUES ($1,$2,$3,$4,$5,'legacy',ARRAY['fixture'])",
        &[&id(70), &id(60), &id(2), &id(3), &snapshot],
    )
    .await
    .unwrap();
    assert_eq!(
        tx.commit().await.unwrap_err().code().unwrap().code(),
        "P7503"
    );
    assert_eq!(projection_counts(&fixture.admin).await, [1, 0, 0]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn legacy_history_rejects_missing_parent_and_malformed_known_lineage() {
    let mut fixture = Fixture::new().await;
    fixture.append(false, 40, 15).await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    insert_legacy_belief(&mut client, 60, 15, 40).await.unwrap();
    for (parent, purposes, supports, contradicts) in [
        (
            61,
            vec!["fixture"],
            serde_json::json!([]),
            serde_json::json!([]),
        ),
        (60, vec!["*"], serde_json::json!([]), serde_json::json!([])),
        (
            60,
            vec!["fixture", "other"],
            serde_json::json!([]),
            serde_json::json!([]),
        ),
        (
            60,
            vec!["fixture"],
            serde_json::json!([id(40), id(40)]),
            serde_json::json!([]),
        ),
        (
            60,
            vec!["fixture"],
            serde_json::json!(["malformed-private-id"]),
            serde_json::json!([]),
        ),
        (
            60,
            vec!["fixture"],
            serde_json::json!([]),
            serde_json::json!([id(40)]),
        ),
        (
            60,
            vec!["fixture"],
            serde_json::Value::Null,
            serde_json::json!([]),
        ),
        (
            60,
            vec!["fixture"],
            serde_json::json!([]),
            serde_json::json!({"not":"array"}),
        ),
        (
            60,
            vec!["fixture"],
            serde_json::json!(vec![id(40); 257]),
            serde_json::json!([]),
        ),
    ] {
        let tx = client.transaction().await.unwrap();
        scope_claim_transaction(&tx, &context()).await.unwrap();
        let snapshot = serde_json::json!({"subject_entity_id":id(15),"supporting_claim_ids":supports,"contradicting_claim_ids":contradicts});
        tx.execute("INSERT INTO engram.belief_history (belief_history_id,belief_id,tenant_id,site_id,snapshot,projection_version,purpose_scope)
            VALUES ($1,$2,$3,$4,$5,'legacy',$6)",&[&id(70),&id(parent),&id(2),&id(3),&snapshot,&purposes]).await.unwrap();
        let error = tx.commit().await.unwrap_err();
        assert_eq!(error.code().unwrap().code(), "P7503");
        assert_eq!(
            error.as_db_error().unwrap().message(),
            "generic projection source unavailable"
        );
    }
    fixture.admin.batch_execute("CREATE POLICY test_hide_legacy_parent ON engram.beliefs_current AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    let snapshot = serde_json::json!({"subject_entity_id":id(15),"supporting_claim_ids":[],"contradicting_claim_ids":[]});
    tx.execute("INSERT INTO engram.belief_history (belief_history_id,belief_id,tenant_id,site_id,snapshot,projection_version,purpose_scope)
        VALUES ($1,$2,$3,$4,$5,'legacy',ARRAY['fixture'])", &[&id(70),&id(60),&id(2),&id(3),&snapshot]).await.unwrap();
    let error = tx.commit().await.unwrap_err();
    assert_eq!(error.code().unwrap().code(), "P7503");
    assert_eq!(
        error.as_db_error().unwrap().message(),
        "generic projection source unavailable"
    );
    fixture
        .admin
        .batch_execute("DROP POLICY test_hide_legacy_parent ON engram.beliefs_current")
        .await
        .unwrap();
    assert_eq!(projection_counts(&fixture.admin).await, [1, 0, 0]);
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn application_cannot_disable_or_invoke_privileged_projection_guards() {
    let _fixture = Fixture::new().await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    for sql in [
        "ALTER TABLE engram.belief_history DISABLE TRIGGER guard_generic_projection_legacy_history",
        "ALTER TABLE engram.beliefs_current DISABLE TRIGGER guard_generic_projection_sources",
        "SET LOCAL session_replication_role = replica",
        "SELECT engram.guard_generic_projection_sources()",
        "SELECT engram.guard_generic_projection_legacy_history()",
        "SET LOCAL ROLE engram_owner",
        "SET LOCAL ROLE engram_consent_receiver",
    ] {
        let tx = client.transaction().await.unwrap();
        scope_claim_transaction(&tx, &context()).await.unwrap();
        assert_eq!(
            tx.batch_execute(sql)
                .await
                .unwrap_err()
                .code()
                .unwrap()
                .code(),
            "42501"
        );
        tx.rollback().await.unwrap();
    }
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn unknown_permissive_policy_denies_replay_without_changing_legacy_hashes() {
    let mut fixture = Fixture::new().await;
    let legacy = fixture.append(false, 40, 15).await;
    let input = request(&legacy, &fixture.legacy);
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    let projected = projector.project_key(input.clone()).await.unwrap();
    let retried = projector.project_key(input.clone()).await.unwrap();
    assert_eq!(
        projected.projection_output_sha256(),
        retried.projection_output_sha256()
    );
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    assert_eq!(
        rebuild_beliefs(
            &mut client,
            &RebuildRequest::new(context(), RebuildPoint::Current),
            &signing_key(4)
        )
        .await
        .unwrap()
        .disposition(),
        engram_projection_engine::RebuildDisposition::VerifiedCurrent
    );
    let world = engram_projection_engine::WorldReadRequest::new(
        context(),
        vec![input.target().clone()],
        RebuildPoint::Current,
    )
    .unwrap();
    assert!(
        engram_projection_engine::read_world_memory(&mut client, &world)
            .await
            .unwrap()
            .entries()[0]
            .revision()
            .is_some()
    );
    fixture.admin.batch_execute("CREATE POLICY test_unknown_permissive ON engram.claim_edges FOR SELECT TO engram_app USING (true)").await.unwrap();
    assert_eq!(
        projector.project_key(input).await.unwrap_err(),
        ProjectionError::NotFound
    );
    assert_eq!(
        rebuild_beliefs(
            &mut client,
            &RebuildRequest::new(context(), RebuildPoint::Current),
            &signing_key(4)
        )
        .await
        .unwrap_err(),
        RebuildError::ImmutableInputUnavailable
    );
    assert!(matches!(
        engram_projection_engine::read_world_memory(&mut client, &world).await,
        Err(RebuildError::ImmutableInputUnavailable)
    ));
    assert_eq!(projection_counts(&fixture.admin).await, [1, 1, 1]);
}

async fn check_unlinked_v0_scope(purposes: &[&str]) {
    let mut fixture = Fixture::new().await;
    fixture.append(true, 41, 15).await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    tx.execute("INSERT INTO engram.beliefs_current
        (belief_id,tenant_id,site_id,subject_entity_id,predicate,selected_value,probability,status,
         valid_time,computed_at,projection_version,adjudicator_version,purpose_scope,privacy_class)
        VALUES ($1,$2,$3,$4,'owned_by','{}',0.8,'PROVISIONAL',
            tstzrange('2026-01-01','2026-01-02','[)'),clock_timestamp(),'legacy','legacy',$5,'SENSITIVE_PERSONAL')",
        &[&id(60),&id(2),&id(3),&id(15),&purposes]).await.unwrap();
    assert_eq!(
        tx.commit().await.unwrap_err().code().unwrap().code(),
        "P7503"
    );
    assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
}

#[tokio::test]
#[ignore = "harness setup only: runs on real schema 0010 before applying 0011"]
async fn seed_genuine_pre_0011_claim() {
    let admin = provision_fixture().await;
    // Real pre-0011 entity scope must cover the historical wildcard Claim.
    admin
        .execute(
            "UPDATE engram.entities SET purpose_scope=ARRAY['*'] WHERE tenant_id=$1 AND site_id=$2",
            &[&id(2), &id(3)],
        )
        .await
        .unwrap();
    let mut ledger = SiteEventLedger::open_local_candidate(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap(),
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    assert!(matches!(
        ledger
            .append_local_candidate_batch(&[&signed_source(false)])
            .await
            .unwrap()
            .results[0]
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    tx.execute("INSERT INTO engram.claims (claim_id,tenant_id,site_id,subject_entity_id,predicate,
        object_entity_id,valid_time,source_event_id,proposed_by_actor_id,proposer_type,proposer_version,
        initial_confidence,purpose_scope,privacy_class)
        VALUES ($1,$2,$3,$4,'owned_by',$5,tstzrange('2026-01-01','2026-01-02','[)'),$6,$7,'SERVICE','legacy',0.8,ARRAY['fixture'],'SENSITIVE_PERSONAL')",
        &[&id(39),&id(2),&id(3),&id(15),&id(16),&id(30),&id(4)]).await.unwrap();
    tx.execute("INSERT INTO engram.claims (claim_id,tenant_id,site_id,subject_entity_id,predicate,
        object_entity_id,valid_time,source_event_id,proposed_by_actor_id,proposer_type,proposer_version,
        initial_confidence,purpose_scope,privacy_class)
        VALUES ($1,$2,$3,$4,'owned_by',$5,tstzrange('2026-01-01','2026-01-02','[)'),$6,$7,'SERVICE','legacy',0.8,ARRAY['*'],'SENSITIVE_PERSONAL')",
        &[&id(38),&id(2),&id(3),&id(17),&id(16),&id(30),&id(4)]).await.unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
#[ignore = "fresh PostgreSQL with genuine pre-0011 seed: projection_guard_postgres.sh"]
async fn historical_wildcard_anchor_cannot_assert_invoker_complete_provenance() {
    let _fixture = Fixture::new().await;
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    let tx = client.transaction().await.unwrap();
    scope_claim_transaction(&tx, &context()).await.unwrap();
    let row = tx
        .query_one(
            "SELECT claim_contract_version,purpose_scope FROM engram.claims WHERE claim_id=$1",
            &[&id(38)],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, i16>(0), 0);
    assert_eq!(row.get::<_, Vec<String>>(1), vec!["*"]);
    let error = tx
        .execute(
            "SELECT engram.require_generic_projection_sources($1)",
            &[&id(38)],
        )
        .await
        .unwrap_err();
    assert_eq!(error.code().unwrap().code(), "P7503");
    assert_eq!(
        error.as_db_error().unwrap().message(),
        "generic projection source unavailable"
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
#[ignore = "fresh PostgreSQL with genuine pre-0011 seed: projection_guard_postgres.sh"]
async fn historical_v0_claim_cannot_hide_modern_homewalk_key() {
    let mut fixture = Fixture::new().await;
    assert_eq!(
        fixture
            .admin
            .query_one(
                "SELECT claim_contract_version FROM engram.claims WHERE claim_id=$1",
                &[&id(39)]
            )
            .await
            .unwrap()
            .get::<_, i16>(0),
        0
    );
    let mut client = connect("ENGRAM_SITE_LEDGER_TEST_URL").await;
    insert_legacy_belief(&mut client, 60, 15, 39).await.unwrap();
    fixture.append(true, 41, 15).await;
    let error = insert_legacy_belief(&mut client, 61, 15, 39)
        .await
        .unwrap_err();
    assert_eq!(error.code().unwrap().code(), "P7503");
    assert_eq!(projection_counts(&fixture.admin).await, [1, 0, 0]);
}

async fn insert_legacy_belief(
    client: &mut Client,
    belief: u8,
    subject: u8,
    claim: u8,
) -> Result<(), tokio_postgres::Error> {
    let tx = client.transaction().await?;
    scope_claim_transaction(&tx, &context()).await.unwrap();
    tx.execute("INSERT INTO engram.beliefs_current
        (belief_id,tenant_id,site_id,subject_entity_id,predicate,selected_value,probability,status,
         valid_time,computed_at,projection_version,adjudicator_version,purpose_scope,privacy_class)
        VALUES ($1,$2,$3,$4,'owned_by','{}',0.8,'PROVISIONAL',
            tstzrange('2026-01-01','2026-01-02','[)'),clock_timestamp(),'legacy','legacy',ARRAY['fixture'],'SENSITIVE_PERSONAL')",
        &[&id(belief),&id(2),&id(3),&id(subject)]).await?;
    tx.execute("INSERT INTO engram.belief_current_claims (tenant_id,site_id,belief_id,claim_id,relationship,purpose_scope)
        VALUES ($1,$2,$3,$4,'SUPPORTS',ARRAY['fixture'])",&[&id(2),&id(3),&id(belief),&id(claim)]).await?;
    tx.commit().await
}

struct Fixture {
    admin: Client,
    claims: ClaimStore,
    legacy: Vec<u8>,
    homewalk: Vec<u8>,
    receiver: HomewalkAdmissionStore<'static>,
}
impl Fixture {
    async fn new() -> Self {
        let admin = provision_fixture().await;
        let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
        let legacy = signed_source(false);
        let homewalk = signed_source(true);
        let mut ledger = SiteEventLedger::open_local_candidate(
            &url,
            SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
            source_schema_registrations(),
            policy(),
        )
        .await
        .unwrap();
        assert!(matches!(
            ledger
                .append_local_candidate_batch(&[&legacy])
                .await
                .unwrap()
                .results[0]
                .disposition,
            EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
        ));
        let local = LocalHomewalkContext::new(
            id(2),
            id(3),
            id(4),
            "fixture",
            "homewalk-projection-fixture",
            engram_core::proto::PrivacyClass::SensitivePersonal,
            &[],
        )
        .unwrap();
        let mut receiver = HomewalkAdmissionStore::open_local_candidate(
            &url,
            local,
            source_schema_registrations(),
            policy(),
        )
        .await
        .unwrap();
        let grant = receiver
            .issue(
                id(21),
                SourceRole::Human,
                CapabilityKind::Review,
                Duration::from_mins(5),
            )
            .await
            .unwrap();
        assert!(matches!(
            receiver
                .append_source(grant.secret(), CapabilityKind::Review, &homewalk)
                .await
                .unwrap()
                .disposition,
            EventAppendDisposition::Accepted(_)
        ));
        let claims = ClaimStore::open_local_candidate(&url, context())
            .await
            .unwrap();
        Self {
            admin,
            claims,
            legacy,
            homewalk,
            receiver,
        }
    }

    async fn append(&mut self, homewalk: bool, claim: u8, subject: u8) -> Claim {
        self.append_identified(homewalk, id(claim), subject).await
    }

    async fn append_identified(&mut self, homewalk: bool, claim: Uuid, subject: u8) -> Claim {
        let source = EventEnvelope::decode(if homewalk {
            self.homewalk.as_slice()
        } else {
            self.legacy.as_slice()
        })
        .unwrap();
        let version = ProposerVersion::new("homewalk-projection-guard-fixture/v1").unwrap();
        let proposer = if homewalk {
            Proposer::Human(version)
        } else {
            Proposer::Service(version)
        };
        let candidate = NewClaim::new(
            ClaimId::from_bytes(claim.into_bytes()).unwrap(),
            ClaimProposition::new(
                entity(subject),
                Predicate::new("owned_by").unwrap(),
                ScalarValue::Entity(entity(16)),
                None,
            ),
            WorldValidInterval::new(time(0), Some(time(10))).unwrap(),
            ClaimProvenance::new(
                EventId::from_bytes(source.event_id.try_into().unwrap()).unwrap(),
                ActorId::from_bytes(id(if homewalk { 21 } else { 4 }).into_bytes()).unwrap(),
                proposer,
            ),
            scope(),
            EmbodimentConstraints::new(vec![]).unwrap(),
            None,
            Probability::new(0.8).unwrap(),
            ClaimStatus::Proposed,
            StructuredValue::empty(),
        )
        .unwrap();
        if homewalk {
            let mut human_store = ClaimStore::open_local_candidate(
                &std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap(),
                ClaimStoreContext::new(id(2), id(3), id(21), "fixture").unwrap(),
            )
            .await
            .unwrap();
            human_store.append_claim(&candidate).await.unwrap();
        } else {
            self.claims.append_claim(&candidate).await.unwrap();
        }
        self.claims
            .get_canonical_claim(candidate.claim_id())
            .await
            .unwrap()
            .unwrap()
    }
}

async fn provision_fixture() -> Client {
    let admin = connect("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").await;
    if admin
        .query_one(
            "SELECT EXISTS(SELECT 1 FROM engram.tenants WHERE tenant_id=$1)",
            &[&id(2)],
        )
        .await
        .unwrap()
        .get::<_, bool>(0)
    {
        return admin;
    }
    admin.batch_execute(&format!(
        "INSERT INTO engram.tenants (tenant_id,display_name) VALUES ('{}','Projection guard fixture');
         INSERT INTO engram.sites (tenant_id,site_id,display_name,purpose_scope) VALUES ('{}','{}','Projection guard fixture',ARRAY['fixture']);
         INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES
         ('{}','{}','{}','SERVICE',ARRAY['fixture']),('{}','{}','{}','HUMAN',ARRAY['fixture'])",
         id(2),id(2),id(3),id(2),id(3),id(4),id(2),id(3),id(21)
    )).await.unwrap();
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'ADAPTER',ARRAY['fixture'])",&[&id(2),&id(3),&id(22)]).await.unwrap();
    admin.batch_execute(&format!("SET engram.tenant_id = '{}'; SET engram.site_id = '{}'; SET engram.actor_id = '{}'; SET engram.purpose = 'fixture'",id(2),id(3),id(4))).await.unwrap();
    for entity in [15, 16, 17] {
        admin.execute("INSERT INTO engram.entities (tenant_id,site_id,entity_id,entity_type,canonical_name,status,privacy_scope,purpose_scope) VALUES ($1,$2,$3,'OBJECT','Projection guard fixture','ACTIVE',ARRAY['SENSITIVE_PERSONAL'],ARRAY['fixture'])",&[&id(2),&id(3),&id(entity)]).await.unwrap();
    }
    admin
}

fn signed_source(homewalk: bool) -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN).unwrap();
    event.event_id = id(if homewalk { 31 } else { 30 }).as_bytes().to_vec();
    event.source_actor_id = id(if homewalk { 21 } else { 4 }).as_bytes().to_vec();
    event.robot_id.clear();
    event.robot_boot_id.clear();
    event.source_sequence = None;
    event.causal_parent_ids.clear();
    event.evidence_refs.clear();
    event.content_hash.clear();
    event.signature = None;
    let registration: EventSchemaRegistration<'_> = if homewalk {
        review_schema_registration()
    } else {
        evidence_object_schema_registration()
    };
    let payload = event.payload.as_mut().unwrap();
    if homewalk {
        let corpus: serde_json::Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/commands.json"
        ))
        .unwrap();
        payload.value = unhex(
            corpus["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["kind"] == "review" && c["name"] == "new")
                .unwrap()["wire_hex"]
                .as_str()
                .unwrap(),
        );
    } else {
        let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
        object.source_actor_id.clone_from(&event.source_actor_id);
        payload.value = object.encode_to_vec();
    }
    payload.type_url = registration.payload_type_url.into();
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    let wire = event.encode_to_vec();
    let key = signing_key(if homewalk { 21 } else { 4 });
    sign(
        &SchemaAdmission::new(&[registration])
            .unwrap()
            .decode(&wire)
            .unwrap(),
        &SigningKeyRecord::new(&key, validity()),
    )
    .unwrap()
    .wire()
    .to_vec()
}

fn policy() -> SourceAdmissionPolicySnapshot {
    let mut value: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    let mut types: Vec<_> = source_schema_registrations()
        .iter()
        .map(|r| r.event_type)
        .collect();
    types.push(engram_core::event::correction_schema_registration().event_type);
    types.sort_unstable();
    value["sources"]=serde_json::Value::Array([4,21,22].into_iter().map(|actor| {
        let mut key=String::new(); for byte in signing_key(actor).verifying_key().as_bytes() {write!(key,"{byte:02x}").unwrap();}
        let types = if actor == 21 {types.clone()} else {vec![evidence_object_schema_registration().event_type]};
        serde_json::json!({"tenant_id":id(2).simple().to_string(),"site_id":id(3).simple().to_string(),"source_actor_id":id(actor).simple().to_string(),"allowed_event_types":types,"keys":[{"public_key":key,"not_before":{"seconds":1_700_000_000_i64,"nanos":0},"not_after":{"seconds":1_900_000_000_i64,"nanos":0},"lifecycle":"ACTIVE"}]})
    }).collect());
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&value).unwrap().into_boxed_slice())
        .unwrap()
}

fn request(claim: &Claim, wire: &[u8]) -> ProjectKeyRequest {
    let mut registrations = source_schema_registrations().to_vec();
    registrations.push(engram_core::event::correction_schema_registration());
    let admission = SchemaAdmission::new(&registrations).unwrap();
    let matched = policy().evaluate(admission.decode(wire).unwrap()).unwrap();
    let source = EventEnvelope::decode(wire).unwrap();
    let signer = source.source_actor_id[15];
    let key = signing_key(signer).verifying_key();
    let verified = verify(
        admission.decode(wire).unwrap(),
        &VerificationKeyRecord::new(&key, validity()),
    )
    .unwrap();
    let results = [
        validate_schema(SchemaInput::Validated(claim)),
        validate_source_signature(claim, Some(Ok(&verified))),
        validate_source_registration(claim, Some(Ok(&matched))),
        validate_expiry(claim, time(5)),
    ];
    assert!(results
        .iter()
        .all(|r| r.verdict() == ValidatorVerdict::Support));
    ProjectKeyRequest::new(
        context(),
        StarterProjectionTarget::new(
            claim.proposition().subject(),
            Predicate::new("owned_by").unwrap(),
            scope(),
            StarterProfile::OwnedByV1,
            time(5),
        ),
        results
            .into_iter()
            .map(|result| {
                BoundValidatorResult::new(
                    ValidationTarget::claim(claim.claim_id()),
                    time(5),
                    result,
                )
            })
            .collect(),
    )
    .unwrap()
}

async fn projection_counts(admin: &Client) -> [i64; 3] {
    let row=admin.query_one("SELECT (SELECT count(*) FROM engram.beliefs_current),(SELECT count(*) FROM engram.belief_history),(SELECT count(*) FROM engram.belief_projection_outbox)",&[]).await.unwrap();
    [row.get(0), row.get(1), row.get(2)]
}
async fn connect(variable: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(&std::env::var(variable).unwrap(), NoTls)
        .await
        .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}
fn id(suffix: u8) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{suffix:012x}")).unwrap()
}
fn entity(suffix: u8) -> EntityId {
    EntityId::from_bytes(id(suffix).into_bytes()).unwrap()
}
fn time(offset: i64) -> ExactTimestamp {
    ExactTimestamp::new(1_785_853_800 + offset, 0).unwrap()
}
fn context() -> ClaimStoreContext {
    ClaimStoreContext::new(id(2), id(3), id(4), "fixture").unwrap()
}
fn scope() -> ClaimScope {
    ClaimScope::new(
        SiteId::from_bytes(id(3).into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(id(2).into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new("fixture").unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap()
}
fn signing_key(actor: u8) -> SigningKey {
    SigningKey::from_bytes(&[actor; 32])
}
fn validity() -> KeyValidity {
    KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap()
}
fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}

#[path = "homewalk_guard/world_diff.rs"]
mod world_diff;
