//! Real `PostgreSQL` structural projection/rebuild evidence, not captured observations.

use ed25519_dalek::SigningKey;
use engram_core::{
    claim::{
        ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
        ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
        ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
    },
    claim_edge::{
        EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey, EvidenceRelationKind,
        NewClaimEvidenceRelation,
    },
    entity::{
        ActorId, ClaimId, EntityId, EntityMerge, EntityStatus, EventId, EvidenceSegmentId,
        HypothesisId, IdentityCandidate, IdentityCandidateProbability, IdentityHypothesis,
        IdentityHypothesisStatus, MergeId, MergePolicy, MergeSource, Probability,
        ProbabilityTolerance, ScopeValue, SiteId,
    },
    event::{decode_and_validate, evidence_object_schema_registration},
    proto::{EventEnvelope, EvidenceObject},
    signature::{sign, KeyValidity, SigningKeyRecord},
    source_admission::SourceAdmissionPolicySnapshot,
};
use engram_hub::{
    claims::{scope_claim_transaction, ClaimStore, ClaimStoreContext},
    entities::{EntityRegistry, EntityRegistryContext},
    events::{SiteEventContext, SiteEventLedger},
};
use engram_projection_engine::{
    read_world_memory, rebuild_beliefs, PostgresProjectionRepository, ProjectKeyRequest,
    ProjectKeyStatus, ProjectionRepository, RebuildDisposition, RebuildError, RebuildPoint,
    RebuildRequest, WorldReadRequest,
};
use engram_state::starter::{
    BoundValidatorResult, StarterProfile, StarterProjectionTarget, ValidationTarget,
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use prost::Message as _;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const GOLDEN_POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
fn world_profiles_persist_reopen_and_rebuild_without_duplicate_revisions() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(check_world_profiles());
}

async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}

async fn check_world_profiles() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    seed(&url, &admin_url).await;
    let mut claims = ClaimStore::open_local_candidate(&url, context())
        .await
        .unwrap();
    let mut repository = PostgresProjectionRepository::new(connect(&url).await);
    let profiles = [
        StarterProfile::OwnedByV1,
        StarterProfile::NormalLocationV1,
        StarterProfile::ObservedAtV1,
        StarterProfile::InsideV1,
        StarterProfile::OnV1,
        StarterProfile::InRoomV1,
        StarterProfile::TraversableV1,
    ];
    for (index, profile) in profiles.into_iter().enumerate() {
        let number = u8::try_from(index).unwrap();
        let claim_id = append_world_claim(&mut claims, number, profile).await;
        let request = ProjectKeyRequest::new(
            context(),
            StarterProjectionTarget::new(
                entity(15),
                Predicate::new(profile.predicate()).unwrap(),
                scope(),
                profile,
                time(5),
            ),
            validations(claim_id),
        )
        .unwrap();
        let first = repository.project_key(request.clone()).await.unwrap();
        assert_eq!(first.status(), ProjectKeyStatus::Changed);
        let claim = claims.get_canonical_claim(claim_id).await.unwrap().unwrap();
        let scan = repository
            .reconcile_claim(&context(), &claim)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(scan.status(), ProjectKeyStatus::Unchanged);
        assert_eq!(scan.belief_history_id(), first.belief_history_id());
        let retry = repository.project_key(request).await.unwrap();
        assert_eq!(retry.status(), ProjectKeyStatus::Unchanged);
        assert_eq!(first.belief_history_id(), retry.belief_history_id());
        assert_eq!(
            first.projection_output_sha256(),
            retry.projection_output_sha256()
        );
    }
    drop(repository);
    drop(claims);
    let mut reopened = connect(&url).await;
    let result = rebuild_beliefs(
        &mut reopened,
        &RebuildRequest::new(context(), RebuildPoint::Current),
        &SigningKey::from_bytes(&[19; 32]),
    )
    .await
    .unwrap();
    assert_eq!(result.disposition(), RebuildDisposition::VerifiedCurrent);
    check_all_profile_reads(&mut reopened, profiles).await;
    let mut admin = connect(&admin_url).await;
    check_database_profile_constraints(&mut admin).await;
    check_deferred_world_integrity(&mut admin).await;
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.beliefs_current),
        (SELECT count(*) FROM engram.belief_history), (SELECT count(*) FROM engram.belief_projection_outbox)", &[]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (7, 7, 7)
    );
    let row = admin
        .query_one(
            "SELECT selected_value FROM engram.beliefs_current WHERE predicate = 'traversable'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        row.get::<_, serde_json::Value>(0),
        serde_json::json!({"boolean": false})
    );
    check_world_history_and_hidden_source(&url, &mut admin).await;
}

async fn check_all_profile_reads(reader: &mut Client, profiles: [StarterProfile; 7]) {
    let world = read_world_memory(
        reader,
        &WorldReadRequest::new(
            context(),
            profiles
                .into_iter()
                .map(|profile| {
                    StarterProjectionTarget::new(
                        entity(15),
                        Predicate::new(profile.predicate()).unwrap(),
                        scope(),
                        profile,
                        time(5),
                    )
                })
                .collect(),
            RebuildPoint::Current,
        )
        .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(world.entries().len(), 7);
    for entry in world.entries() {
        assert_eq!(
            entry.target().profile().predicate(),
            entry
                .revision()
                .unwrap()
                .projection()
                .target()
                .predicate()
                .as_str()
        );
        assert!(entry.snapshot().unwrap().selected().is_some());
    }
}

fn read_request(point: RebuildPoint, world_at: ExactTimestamp) -> WorldReadRequest {
    WorldReadRequest::new(
        context(),
        vec![StarterProjectionTarget::new(
            entity(15),
            Predicate::new("traversable").unwrap(),
            scope(),
            StarterProfile::TraversableV1,
            world_at,
        )],
        point,
    )
    .unwrap()
}

async fn check_exact_world_read(reader: &mut Client, cutoff: ExactTimestamp) {
    let historical = read_world_memory(
        reader,
        &read_request(RebuildPoint::RecordedThrough(cutoff), time(5)),
    )
    .await
    .unwrap();
    let old = historical.entries()[0].revision().unwrap();
    assert_eq!(old.projection_revision(), 1);
    assert_eq!(old.recorded_at(), cutoff);
    assert_eq!(
        old.snapshot_at(time(5))
            .unwrap()
            .selected()
            .unwrap()
            .value(),
        &ScalarValue::Boolean(false)
    );
    assert_eq!(old.inputs().claims().len(), 1);
    assert_eq!(old.inputs().evidence_relations().len(), 1);
    let current = read_world_memory(reader, &read_request(RebuildPoint::Current, time(15)))
        .await
        .unwrap();
    let latest = current.entries()[0].revision().unwrap();
    assert_eq!(latest.projection_revision(), 2);
    assert!(latest.snapshot_at(time(15)).unwrap().selected().is_none());
    assert_eq!(
        latest
            .snapshot_at(time(5))
            .unwrap()
            .selected()
            .unwrap()
            .value(),
        &ScalarValue::Boolean(false)
    );
    assert!(latest.snapshot_at(time(10)).unwrap().selected().is_none());
    let before = if cutoff.nanos() == 0 {
        ExactTimestamp::new(cutoff.seconds() - 1, 999_999_999).unwrap()
    } else {
        ExactTimestamp::new(cutoff.seconds(), cutoff.nanos() - 1).unwrap()
    };
    assert!(read_world_memory(
        reader,
        &read_request(RebuildPoint::RecordedThrough(before), time(5))
    )
    .await
    .unwrap()
    .entries()[0]
        .revision()
        .is_none());
}

async fn check_world_history_and_hidden_source(url: &str, admin: &mut Client) {
    let row = admin
        .query_one(
            "SELECT recorded_at_seconds, recorded_at_nanos
        FROM engram.belief_history WHERE predicate = 'traversable'",
            &[],
        )
        .await
        .unwrap();
    let cutoff =
        ExactTimestamp::new(row.get(0), u32::try_from(row.get::<_, i32>(1)).unwrap()).unwrap();
    let mut repository = PostgresProjectionRepository::new(connect(url).await);
    let claim_id = ClaimId::from_bytes(id(56).into_bytes()).unwrap();
    let request = ProjectKeyRequest::new(
        context(),
        StarterProjectionTarget::new(
            entity(15),
            Predicate::new("traversable").unwrap(),
            scope(),
            StarterProfile::TraversableV1,
            time(15),
        ),
        validations_at(claim_id, time(15)),
    )
    .unwrap();
    let expired = repository.project_key(request.clone()).await.unwrap();
    assert_eq!(expired.status(), ProjectKeyStatus::Changed);
    assert_eq!(
        repository.project_key(request).await.unwrap().status(),
        ProjectKeyStatus::Unchanged
    );
    drop(repository);
    let row = admin
        .query_one(
            "SELECT status::text, selected_value,
        (SELECT count(*) FROM engram.claims WHERE predicate = 'traversable'
         AND scalar_boolean = false AND valid_until_seconds = $1),
        (SELECT count(*) FROM engram.belief_history),
        (SELECT count(*) FROM engram.belief_projection_outbox)
        FROM engram.beliefs_current WHERE predicate = 'traversable'",
            &[&time(10).seconds()],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, String>(0), "UNKNOWN");
    assert!(row.get::<_, Option<serde_json::Value>>(1).is_none());
    assert_eq!(
        (
            row.get::<_, i64>(2),
            row.get::<_, i64>(3),
            row.get::<_, i64>(4)
        ),
        (1, 8, 8)
    );
    let mut reopened = connect(url).await;
    check_exact_world_read(&mut reopened, cutoff).await;
    for (point, expected) in [
        (
            RebuildPoint::RecordedThrough(cutoff),
            RebuildDisposition::VerifiedHistorical,
        ),
        (RebuildPoint::Current, RebuildDisposition::VerifiedCurrent),
    ] {
        let result = rebuild_beliefs(
            &mut reopened,
            &RebuildRequest::new(context(), point),
            &SigningKey::from_bytes(&[19; 32]),
        )
        .await
        .unwrap();
        assert_eq!(result.disposition(), expected);
    }
    check_hidden_world_source(admin, &mut reopened).await;
    check_hidden_current_read(admin, &mut reopened, cutoff).await;
    check_corrupt_world_reads(admin, &mut reopened).await;
    check_merge_history(url, &mut reopened, cutoff).await;
    admin
        .batch_execute(
            "CREATE POLICY world_test_hidden_merged ON engram.entities
        AS RESTRICTIVE FOR SELECT TO engram_app USING (status <> 'MERGED')",
        )
        .await
        .unwrap();
    let hidden = read_world_memory(
        &mut reopened,
        &read_request(RebuildPoint::RecordedThrough(cutoff), time(5)),
    )
    .await;
    admin
        .batch_execute("DROP POLICY world_test_hidden_merged ON engram.entities")
        .await
        .unwrap();
    assert!(matches!(
        hidden,
        Err(RebuildError::ImmutableInputUnavailable)
    ));
}

async fn check_corrupt_world_reads(admin: &mut Client, reader: &mut Client) {
    let pristine = read_world_memory(reader, &read_request(RebuildPoint::Current, time(15)))
        .await
        .unwrap();
    let cutoff = pristine.entries()[0].revision().unwrap().recorded_at();
    for column in ["canonical_v1_bytes", "adjudicator_artifact_sha256"] {
        let original: Vec<u8> = admin.query_one(&format!(
            "SELECT {column} FROM engram.belief_history WHERE predicate = 'traversable' AND projection_revision = 2"), &[]).await.unwrap().get(0);
        let mut corrupted = original.clone();
        corrupted[0] ^= 1;
        let hashes = if column == "canonical_v1_bytes" {
            ", canonical_v1_sha256 = public.digest($1::bytea, 'sha256'), projection_output_sha256 = public.digest($1::bytea, 'sha256')"
        } else {
            ""
        };
        let statement = format!("UPDATE engram.belief_history SET {column} = $1::bytea{hashes} WHERE predicate = 'traversable' AND projection_revision = 2");
        corrupt_test_row(admin, &statement, &corrupted).await;
        let result = read_world_memory(
            reader,
            &read_request(RebuildPoint::RecordedThrough(cutoff), time(15)),
        )
        .await;
        corrupt_test_row(admin, &statement, &original).await;
        assert!(
            matches!(result, Err(RebuildError::InvalidStoredState)),
            "{column}"
        );
    }
    let original = pristine.entries()[0]
        .revision()
        .unwrap()
        .belief_history_id();
    let statement = "UPDATE engram.beliefs_current SET latest_belief_history_id = $1 WHERE predicate = 'traversable'";
    corrupt_test_row(admin, statement, &id(99)).await;
    let result = read_world_memory(reader, &read_request(RebuildPoint::Current, time(15))).await;
    corrupt_test_row(admin, statement, &original).await;
    assert!(matches!(result, Err(RebuildError::InvalidStoredState)));
    read_world_memory(reader, &read_request(RebuildPoint::Current, time(15)))
        .await
        .unwrap();
}

async fn corrupt_test_row(
    admin: &mut Client,
    statement: &str,
    value: &(dyn tokio_postgres::types::ToSql + Sync),
) {
    // Disposable DB fault injection only. Each corruption is restored before
    // asserting the read result. No production write path uses this bypass.
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("SET LOCAL session_replication_role = replica")
        .await
        .unwrap();
    assert_eq!(tx.execute(statement, &[value]).await.unwrap(), 1);
    tx.commit().await.unwrap();
}

async fn check_merge_history(url: &str, reader: &mut Client, cutoff: ExactTimestamp) {
    let tolerance = ProbabilityTolerance::new(0.000_001).unwrap();
    let policy = MergePolicy::new(0.99, tolerance).unwrap();
    let segment = EvidenceSegmentId::from_bytes(id(20).into_bytes()).unwrap();
    let hypothesis = IdentityHypothesis::new(
        HypothesisId::from_bytes(id(30).into_bytes()).unwrap(),
        EventId::from_bytes(id(1).into_bytes()).unwrap(),
        entity(15),
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        IdentityHypothesisStatus::Unresolved,
        vec![
            IdentityCandidateProbability::new(IdentityCandidate::Known(entity(16)), 1.0).unwrap(),
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.0).unwrap(),
        ],
        vec![segment],
        tolerance,
    )
    .unwrap();
    let mut registry = EntityRegistry::open_local_candidate(
        url,
        EntityRegistryContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        policy,
    )
    .await
    .unwrap();
    registry.record_hypothesis(&hypothesis).await.unwrap();
    let merge = EntityMerge::new(
        MergeId::from_bytes(id(32).into_bytes()).unwrap(),
        EventId::from_bytes(id(31).into_bytes()).unwrap(),
        &hypothesis,
        policy,
        SiteId::from_bytes(id(3).into_bytes()).unwrap(),
        vec![MergeSource::new(entity(15), EntityStatus::Unresolved).unwrap()],
        entity(16),
        vec![segment],
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        1.0,
        (50..57)
            .map(|number| ClaimId::from_bytes(id(number).into_bytes()).unwrap())
            .collect(),
    )
    .unwrap();
    registry.apply_automatic_merge(&merge).await.unwrap();
    let historical = read_world_memory(
        reader,
        &read_request(RebuildPoint::RecordedThrough(cutoff), time(5)),
    )
    .await
    .unwrap();
    assert_eq!(
        historical.entries()[0]
            .snapshot()
            .unwrap()
            .selected()
            .unwrap()
            .value(),
        &ScalarValue::Boolean(false)
    );
    assert!(matches!(
        read_world_memory(reader, &read_request(RebuildPoint::Current, time(15))).await,
        Err(RebuildError::ImmutableInputUnavailable)
    ));
}

fn merge_event_wire() -> Vec<u8> {
    // Public RFC 8032 test seed, matching the synthetic source fixture only.
    let key = SigningKey::from_bytes(&[
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c,
        0xc4, 0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae,
        0x7f, 0x60,
    ]);
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    event.event_id = id(31).into_bytes().to_vec();
    event.source_sequence = event.source_sequence.map(|sequence| sequence + 1);
    let payload = event.payload.as_mut().unwrap();
    let mut evidence = EvidenceObject::decode(payload.value.as_slice()).unwrap();
    evidence.evidence_id = id(11).into_bytes().to_vec();
    payload.value = evidence.encode_to_vec();
    event.content_hash.clear();
    event.signature = None;
    let schemas = [evidence_object_schema_registration()];
    let unsigned = decode_and_validate(&event.encode_to_vec(), &schemas).unwrap();
    sign(
        &unsigned,
        &SigningKeyRecord::new(
            &key,
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec()
}

async fn check_hidden_current_read(admin: &Client, reader: &mut Client, cutoff: ExactTimestamp) {
    admin
        .batch_execute(
            "CREATE POLICY world_test_hidden_current ON engram.beliefs_current
        AS RESTRICTIVE FOR SELECT TO engram_app USING (predicate <> 'traversable')",
        )
        .await
        .unwrap();
    let current = read_world_memory(reader, &read_request(RebuildPoint::Current, time(15))).await;
    let historical = read_world_memory(
        reader,
        &read_request(RebuildPoint::RecordedThrough(cutoff), time(5)),
    )
    .await;
    admin
        .batch_execute("DROP POLICY world_test_hidden_current ON engram.beliefs_current")
        .await
        .unwrap();
    assert!(matches!(current, Err(RebuildError::InvalidStoredState)));
    assert!(historical.unwrap().entries()[0]
        .snapshot()
        .unwrap()
        .selected()
        .is_some());
}

#[test]
fn world_read_requests_reject_duplicate_mismatched_and_cross_scope_keys() {
    let target = read_request(RebuildPoint::Current, time(5)).targets()[0].clone();
    assert!(matches!(
        WorldReadRequest::new(context(), vec![], RebuildPoint::Current),
        Err(RebuildError::InputLimitExceeded)
    ));
    assert!(matches!(
        WorldReadRequest::new(context(), vec![target.clone(); 33], RebuildPoint::Current),
        Err(RebuildError::InputLimitExceeded)
    ));
    assert!(matches!(
        WorldReadRequest::new(context(), vec![target.clone(); 2], RebuildPoint::Current),
        Err(RebuildError::InvalidRequest)
    ));
    let foreign = ClaimStoreContext::new(id(9), id(3), id(4), "fixture").unwrap();
    assert!(matches!(
        WorldReadRequest::new(foreign, vec![target], RebuildPoint::Current),
        Err(RebuildError::InvalidRequest)
    ));
    let mismatch = StarterProjectionTarget::new(
        entity(15),
        Predicate::new("owned_by").unwrap(),
        scope(),
        StarterProfile::TraversableV1,
        time(5),
    );
    assert!(matches!(
        WorldReadRequest::new(context(), vec![mismatch], RebuildPoint::Current),
        Err(RebuildError::InvalidRequest)
    ));
    assert_eq!(
        format!("{:?}", read_request(RebuildPoint::Current, time(5))),
        "WorldReadRequest([REDACTED])"
    );
}

async fn check_hidden_world_source(admin: &Client, reopened: &mut Client) {
    // Disposable-database RLS fault: hide one exact source edge from the app,
    // leaving replay membership visible. Rebuild must not shrink its inputs.
    admin
        .batch_execute(&format!(
            "CREATE POLICY world_test_hidden_edge ON engram.claim_edges
        AS RESTRICTIVE FOR SELECT TO engram_app USING (edge_id <> '{}')",
            id(76)
        ))
        .await
        .unwrap();
    let result = rebuild_beliefs(
        reopened,
        &RebuildRequest::new(context(), RebuildPoint::Current),
        &SigningKey::from_bytes(&[19; 32]),
    )
    .await;
    let traversable = read_request(RebuildPoint::Current, time(15)).targets()[0].clone();
    let owned = StarterProjectionTarget::new(
        entity(15),
        Predicate::new("owned_by").unwrap(),
        scope(),
        StarterProfile::OwnedByV1,
        time(5),
    );
    let request =
        WorldReadRequest::new(context(), vec![traversable, owned], RebuildPoint::Current).unwrap();
    assert_eq!(request.targets()[0].profile(), StarterProfile::OwnedByV1);
    let read_result = read_world_memory(reopened, &request).await;
    admin
        .batch_execute("DROP POLICY world_test_hidden_edge ON engram.claim_edges")
        .await
        .unwrap();
    assert!(matches!(
        result,
        Err(RebuildError::ImmutableInputUnavailable)
    ));
    assert!(matches!(
        read_result,
        Err(RebuildError::ImmutableInputUnavailable)
    ));
    let row = admin
        .query_one(
            "SELECT (SELECT count(*) FROM engram.belief_history),
        (SELECT count(*) FROM engram.belief_projection_outbox)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!((row.get::<_, i64>(0), row.get::<_, i64>(1)), (8, 8));
}

async fn check_database_profile_constraints(admin: &mut Client) {
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute(
        "CREATE TEMP TABLE world_profile_constraint_probe
        (LIKE engram.beliefs_current INCLUDING CONSTRAINTS);
        INSERT INTO world_profile_constraint_probe SELECT * FROM engram.beliefs_current;",
    )
    .await
    .unwrap();
    for invalid in [
        "projection_profile = NULL",
        "projection_profile = 'UNSUPPORTED_V1'",
        "predicate = 'normal_location', projection_profile = 'OBSERVED_AT_V1'",
    ] {
        tx.batch_execute("SAVEPOINT invalid_profile").await.unwrap();
        let error = tx
            .batch_execute(&format!(
                "UPDATE world_profile_constraint_probe SET {invalid}"
            ))
            .await
            .unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
        );
        tx.batch_execute("ROLLBACK TO SAVEPOINT invalid_profile")
            .await
            .unwrap();
    }
    tx.rollback().await.unwrap();
}

async fn check_deferred_world_integrity(admin: &mut Client) {
    // Rollback-only privileged corruption probes. Replica mode is used solely
    // to prepare otherwise immutable source corruption, never to run the guard.
    // The pristine control proves that forcing the real deferred trigger works.
    for corruption in [
        None,
        Some(
            "UPDATE engram.claims SET value_kind = 'BOOLEAN',
            object_entity_id = NULL, scalar_boolean = false,
            value_protobuf = decode('2000', 'hex'),
            value_sha256 = public.digest(decode('2000', 'hex'), 'sha256')
            WHERE predicate = 'normal_location'",
        ),
        Some(
            "UPDATE engram.claims SET valid_until_seconds = NULL,
            valid_until_nanos = NULL,
            valid_time = tstzrange(lower(valid_time), NULL, '[)')
            WHERE predicate = 'traversable'",
        ),
        Some(
            "DELETE FROM engram.belief_history_replay_claim_edges
            WHERE belief_history_id IN
                (SELECT belief_history_id FROM engram.belief_history
                 WHERE predicate = 'observed_at');
            UPDATE engram.belief_history SET replay_input_edge_count = 0
            WHERE predicate = 'observed_at'",
        ),
    ] {
        let tx = admin.transaction().await.unwrap();
        if let Some(sql) = corruption {
            tx.batch_execute("SET LOCAL session_replication_role = replica")
                .await
                .unwrap();
            tx.batch_execute(sql).await.unwrap();
            tx.batch_execute("SET LOCAL session_replication_role = origin")
                .await
                .unwrap();
        }
        // This canonical table's real deferred integrity trigger is enabled.
        tx.batch_execute("UPDATE engram.belief_current_claims SET claim_id = claim_id")
            .await
            .unwrap();
        // The administrative no-op UPDATE is not granted to the app. Run the
        // scheduled deferred guards with the real application role and scope.
        scope_claim_transaction(&tx, &context()).await.unwrap();
        let validation = tx.batch_execute("SET CONSTRAINTS ALL IMMEDIATE").await;
        if corruption.is_some() {
            let error = validation.unwrap_err();
            assert_eq!(
                error.code(),
                Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
            );
            assert_eq!(
                error.as_db_error().unwrap().message(),
                "Belief history replay Claim does not match Belief target"
            );
        } else {
            validation.unwrap();
        }
        tx.rollback().await.unwrap();
    }
}

async fn append_world_claim(
    claims: &mut ClaimStore,
    number: u8,
    profile: StarterProfile,
) -> ClaimId {
    let claim_id = ClaimId::from_bytes(id(50 + number).into_bytes()).unwrap();
    let value = if profile == StarterProfile::TraversableV1 {
        ScalarValue::Boolean(false)
    } else {
        ScalarValue::Entity(entity(16))
    };
    let provenance = ClaimProvenance::new(
        EventId::from_bytes(id(1).into_bytes()).unwrap(),
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        Proposer::Service(ProposerVersion::new("world-fixture/v1").unwrap()),
    );
    let candidate = NewClaim::new(
        claim_id,
        ClaimProposition::new(
            entity(15),
            Predicate::new(profile.predicate()).unwrap(),
            value,
            None,
        ),
        WorldValidInterval::new(time(0), Some(time(10))).unwrap(),
        provenance.clone(),
        scope(),
        EmbodimentConstraints::new(vec![]).unwrap(),
        None,
        Probability::new(0.8).unwrap(),
        ClaimStatus::Proposed,
        StructuredValue::empty(),
    )
    .unwrap();
    claims.append_claim(&candidate).await.unwrap();
    let edge = NewClaimEvidenceRelation::new(
        EdgeId::from_bytes(id(70 + number).into_bytes()).unwrap(),
        claim_id,
        EventEvidenceReferenceKey::new(EventId::from_bytes(id(1).into_bytes()).unwrap(), 1)
            .unwrap(),
        EvidenceRelationKind::DerivedFrom,
        EdgeProvenance::new(provenance, None),
        EdgeScope::new(
            ScopeId::from_bytes(id(2).into_bytes()).unwrap(),
            SiteId::from_bytes(id(3).into_bytes()).unwrap(),
            token(),
        ),
        StructuredValue::empty(),
    );
    claims.append_claim_evidence_relation(&edge).await.unwrap();
    claim_id
}

fn validations(claim_id: ClaimId) -> Vec<BoundValidatorResult> {
    validations_at(claim_id, time(5))
}

fn validations_at(claim_id: ClaimId, evaluated_at: ExactTimestamp) -> Vec<BoundValidatorResult> {
    [
        (ValidatorKind::Schema, ReasonCode::ClaimSchemaValid),
        (ValidatorKind::Signature, ReasonCode::SourceSignatureValid),
        (
            ValidatorKind::SourceRegistration,
            ReasonCode::SourcePolicyMatchedLocalCandidate,
        ),
        (ValidatorKind::Expiry, ReasonCode::ClaimCurrent),
    ]
    .into_iter()
    .map(|(kind, reason)| {
        let (verdict, reason) = if kind == ValidatorKind::Expiry && evaluated_at >= time(10) {
            (ValidatorVerdict::Unknown, ReasonCode::ClaimExpired)
        } else {
            (ValidatorVerdict::Support, reason)
        };
        BoundValidatorResult::new(
            ValidationTarget::claim(claim_id),
            evaluated_at,
            ValidatorResult::new(kind, verdict, [reason]).unwrap(),
        )
    })
    .collect()
}

async fn seed(url: &str, admin_url: &str) {
    let registry = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        url,
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        &registry,
        SourceAdmissionPolicySnapshot::compile(GOLDEN_POLICY.into()).unwrap(),
    )
    .await
    .unwrap();
    let appended = ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .unwrap();
    assert_eq!(appended.results.len(), 1);
    let merge_source = merge_event_wire();
    let appended = ledger
        .append_local_candidate_batch(&[&merge_source])
        .await
        .unwrap();
    assert!(matches!(
        appended.results[0].disposition,
        engram_hub::events::EventAppendDisposition::Accepted(_)
    ));
    let mut admin = connect(admin_url).await;
    let tx = admin.transaction().await.unwrap();
    tx.query_one(
        "SELECT set_config('engram.tenant_id', $1, true), set_config('engram.site_id', $2, true),
        set_config('engram.actor_id', $3, true), set_config('engram.purpose', 'fixture', true)",
        &[&id(2).to_string(), &id(3).to_string(), &id(4).to_string()],
    )
    .await
    .unwrap();
    for (entity_id, status) in [(id(15), "UNRESOLVED"), (id(16), "ACTIVE")] {
        tx.execute("INSERT INTO engram.entities (entity_id,tenant_id,site_id,entity_type,canonical_name,status,privacy_scope,purpose_scope)
            VALUES ($1,$2,$3,'OBJECT','World fixture',$4::text::engram.entity_status,ARRAY['SENSITIVE_PERSONAL'],ARRAY['fixture'])",
            &[&entity_id, &id(2), &id(3), &status]).await.unwrap();
    }
    // Synthetic catalog membership only: no sensor bytes or geometry qualification is claimed.
    tx.execute("INSERT INTO engram.evidence_objects (evidence_id,tenant_id,site_id,kind,uri,mime_type,byte_size,sha256,
        created_at,retention_class,privacy_class,source_actor_id,purpose_scope)
        VALUES ($1,$2,$3,'MCAP','mcap://fixture/audio','application/mcap',0,decode(repeat('11',32),'hex'),
        to_timestamp(1785853800),'TASK_WINDOW','SENSITIVE_PERSONAL',$4,ARRAY['fixture'])", &[&id(10), &id(2), &id(3), &id(4)]).await.unwrap();
    tx.execute("INSERT INTO engram.evidence_segments (evidence_segment_id,tenant_id,site_id,evidence_id,purpose_scope)
        VALUES ($1,$2,$3,$4,ARRAY['fixture'])", &[&id(20), &id(2), &id(3), &id(10)]).await.unwrap();
    tx.execute("INSERT INTO engram.mcap_catalogs (tenant_id,site_id,evidence_id,evidence_kind,file_bytes,content_sha256,catalog_sha256,
        locator_kind,local_root_id,relative_path,selector_profile,schema_count,channel_count,message_count,metadata_count,purpose_scope)
        VALUES ($1,$2,$3,'MCAP',0,decode(repeat('11',32),'hex'),decode(repeat('22',32),'hex'),'LOCAL','fixture','audio.mcap',
        'mcap-log-time-channel-order-half-open-v0',0,0,0,0,ARRAY['fixture'])", &[&id(2), &id(3), &id(10)]).await.unwrap();
    tx.execute("INSERT INTO engram.event_mcap_evidence_references (tenant_id,site_id,event_id,reference_ordinal,evidence_id,
        selector_profile,channel_or_topic,time_mode,purpose_scope) VALUES ($1,$2,$3,1,$4,
        'mcap-log-time-channel-order-half-open-v0','/microphone/front/audio','ALL',ARRAY['fixture'])",
        &[&id(2), &id(3), &id(1), &id(10)]).await.unwrap();
    tx.commit().await.unwrap();
}

fn id(suffix: u8) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{suffix:012x}")).unwrap()
}
fn entity(suffix: u8) -> EntityId {
    EntityId::from_bytes(id(suffix).into_bytes()).unwrap()
}
fn token() -> ScopeValue {
    ScopeValue::new("fixture").unwrap()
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
        token(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap()
}

#[path = "world_postgres/atomic_diff.rs"]
mod atomic_diff;
