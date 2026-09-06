//! Caller-owned transaction composition, using synthetic admitted source data.

use std::fmt::Write as _;

use ed25519_dalek::SigningKey;
use engram_core::claim::{
    ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
    ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
    ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::entity::{
    ActorId, ClaimId, Entity, EntityId, EntityStatus, EntityType, EventId, EvidenceSegmentId,
    HypothesisId, IdentityCandidate, IdentityCandidateProbability, IdentityHypothesis,
    IdentityHypothesisStatus, MergePolicy, PrivacyScope, Probability, ProbabilityTolerance,
    ResolutionId, ScopeValue, SiteId, SplitId,
};
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::{EventEnvelope, EvidenceObject};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message as _;
use tokio_postgres::{Client, IsolationLevel, NoTls};
use uuid::Uuid;

use super::postgres::{
    create_entity_in_transaction, record_hypothesis_in_transaction, scope_transaction,
};
use super::{EntityRegistry, EntityRegistryContext};
use crate::claims::{ClaimStore, ClaimStoreContext};
use crate::events::{SiteEventContext, SiteEventLedger};
use crate::identity::{
    resolve_in_transaction, reverse_merge_in_transaction, HumanIdentityOutcome,
    IdentityAppendDisposition, IdentityCaseState, IdentityResolutionCommand,
    IdentityReverseMergeCommand, IdentityWorkflow, IdentityWorkflowError,
};

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
fn identity_owner_transaction_rolls_back_entity_and_hypothesis() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(check_entity_hypothesis_rollback());
}

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
fn identity_owner_transaction_rolls_back_resolution_and_reversal() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(check_resolution_reversal_rollback());
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_owner_correction_reverses_and_reresolves_in_one_transaction() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    let mut case = correction_case(&url, &admin_url).await;
    let original_claim = case
        .claims
        .get_canonical_claim(source_claim().claim_id())
        .await
        .unwrap();
    let mut client = connect(&url).await;
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    append_correction(&tx, &case.first, 32).await;
    assert_original_merge_current(&mut case).await;
    tx.rollback().await.unwrap();
    assert_original_merge_current(&mut case).await;
    assert!(matches!(
        case.workflow
            .get_case(corrected_hypothesis().hypothesis_id())
            .await,
        Err(IdentityWorkflowError::NotFound)
    ));
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    append_correction(&tx, &case.first, 32).await;
    tx.commit()
        .await
        .expect("canonical reversal and corrected SAME must commit atomically");
    let stored = case
        .entities
        .get_entity(entity(15, EntityStatus::Unresolved).entity_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stored.entity_id(),
        entity(15, EntityStatus::Unresolved).entity_id()
    );
    assert_eq!(stored.status(), EntityStatus::Merged);
    assert_eq!(
        stored.merge_target(),
        Some(entity(18, EntityStatus::Active).entity_id())
    );
    assert_eq!(
        case.claims
            .get_canonical_claim(source_claim().claim_id())
            .await
            .unwrap(),
        original_claim
    );
    drop(client);
    drop(case.workflow);
    let mut workflow = IdentityWorkflow::open_local_candidate(&url, human_context())
        .await
        .unwrap();
    assert_eq!(
        workflow
            .reverse_merge(correction_split(&case.first))
            .await
            .unwrap()
            .disposition(),
        IdentityAppendDisposition::Duplicate
    );
    assert_eq!(
        workflow
            .resolve(correction_resolution(32))
            .await
            .unwrap()
            .disposition(),
        IdentityAppendDisposition::Duplicate
    );
    case.entities
        .record_hypothesis(&hypothesis())
        .await
        .unwrap();
    case.entities
        .record_hypothesis(&corrected_hypothesis())
        .await
        .unwrap();
    let historical = workflow
        .get_case(hypothesis().hypothesis_id())
        .await
        .unwrap();
    assert_eq!(historical.merge(), case.first.case().merge());
    assert!(historical.split().is_some());
}

struct CorrectionCase {
    entities: EntityRegistry,
    workflow: IdentityWorkflow,
    claims: ClaimStore,
    first: crate::identity::IdentityReceipt,
}

async fn assert_original_merge_current(case: &mut CorrectionCase) {
    assert_eq!(
        case.workflow
            .get_case(hypothesis().hypothesis_id())
            .await
            .unwrap(),
        *case.first.case()
    );
}

async fn correction_case(url: &str, admin_url: &str) -> CorrectionCase {
    seed_sources(url, admin_url).await;
    seed_human_events(url, admin_url).await;
    let mut entities = registry(url).await;
    for input in [
        entity(15, EntityStatus::Unresolved),
        entity(16, EntityStatus::Active),
        entity(18, EntityStatus::Active),
    ] {
        entities.create_entity(&input).await.unwrap();
    }
    entities.record_hypothesis(&hypothesis()).await.unwrap();
    let mut claims = ClaimStore::open_local_candidate(
        url,
        ClaimStoreContext::new(id(2), id(3), id(17), "fixture").unwrap(),
    )
    .await
    .unwrap();
    claims.append_claim(&source_claim()).await.unwrap();
    let mut workflow = IdentityWorkflow::open_local_candidate(url, human_context())
        .await
        .unwrap();
    let first = workflow.resolve(resolution_command()).await.unwrap();
    CorrectionCase {
        entities,
        workflow,
        claims,
        first,
    }
}

fn correction_split(first: &crate::identity::IdentityReceipt) -> IdentityReverseMergeCommand {
    IdentityReverseMergeCommand::new(
        SplitId::from_bytes(id(60).into_bytes()).unwrap(),
        first.case().merge().unwrap().merge_id,
        EventId::from_bytes(id(32).into_bytes()).unwrap(),
    )
}

fn correction_resolution(event: u8) -> IdentityResolutionCommand {
    IdentityResolutionCommand::new(
        ResolutionId::from_bytes(id(41).into_bytes()).unwrap(),
        corrected_hypothesis().hypothesis_id(),
        EventId::from_bytes(id(event).into_bytes()).unwrap(),
        HumanIdentityOutcome::MergeExistingEntity(entity(18, EntityStatus::Active).entity_id()),
        "synthetic explicitly corrected HUMAN match",
    )
    .unwrap()
}

async fn append_correction(
    tx: &tokio_postgres::Transaction<'_>,
    first: &crate::identity::IdentityReceipt,
    event: u8,
) -> crate::identity::IdentityReceipt {
    scope_transaction(tx, &human_context()).await.unwrap();
    let reversed = reverse_merge_in_transaction(tx, &human_context(), correction_split(first))
        .await
        .unwrap();
    assert_eq!(
        reversed.case().split().unwrap().affected_claim_ids,
        vec![source_claim().claim_id()]
    );
    scope_transaction(tx, &context()).await.unwrap();
    record_hypothesis_in_transaction(tx, &context(), policy(), &corrected_hypothesis())
        .await
        .unwrap();
    scope_transaction(tx, &human_context()).await.unwrap();
    let replacement = resolve_in_transaction(tx, &human_context(), correction_resolution(event))
        .await
        .unwrap();
    assert_eq!(
        replacement.case().merge().unwrap().affected_claim_ids,
        vec![source_claim().claim_id()]
    );
    replacement
}

fn corrected_hypothesis() -> IdentityHypothesis {
    correction_hypothesis_for(62, 15, 18)
}

fn correction_hypothesis_for(hypothesis_id: u8, observed: u8, target: u8) -> IdentityHypothesis {
    IdentityHypothesis::new(
        HypothesisId::from_bytes(id(hypothesis_id).into_bytes()).unwrap(),
        EventId::from_bytes(id(1).into_bytes()).unwrap(),
        entity(observed, EntityStatus::Unresolved).entity_id(),
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        IdentityHypothesisStatus::Unresolved,
        vec![
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.8).unwrap(),
            IdentityCandidateProbability::new(
                IdentityCandidate::Known(entity(target, EntityStatus::Active).entity_id()),
                0.2,
            )
            .unwrap(),
        ],
        vec![EvidenceSegmentId::from_bytes(id(20).into_bytes()).unwrap()],
        ProbabilityTolerance::new(0.000_001).unwrap(),
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_owner_correction_rejects_unlinked_human_event_at_commit() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    let mut case = correction_case(&url, &admin_url).await;
    let mut client = connect(&url).await;
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    // Both Events are genuine admitted HUMAN inputs, but only Event32 performs
    // the split. An unrelated Event33 must not satisfy one atomic correction.
    append_correction(&tx, &case.first, 33).await;
    assert_identity_constraint_error(tx.commit().await);
    assert_original_merge_current(&mut case).await;
    assert!(matches!(
        case.workflow
            .get_case(corrected_hypothesis().hypothesis_id())
            .await,
        Err(IdentityWorkflowError::NotFound)
    ));
}

fn assert_identity_constraint_error(result: Result<(), tokio_postgres::Error>) {
    let error = result.expect_err("malformed canonical history must fail closed");
    let error = error
        .as_db_error()
        .expect("actual PostgreSQL constraint error");
    assert_eq!(error.code().code(), "23514");
    assert_eq!(error.message(), "entity registry invariant violation");
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_owner_correction_rechecks_exact_deferred_lineage() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    let mut case = correction_case(&url, &admin_url).await;
    let mut admin = connect(&admin_url).await;
    for fault in 0..6 {
        let tx = admin
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .unwrap();
        tx.batch_execute("SET LOCAL ROLE engram_app").await.unwrap();
        let replacement = append_correction(&tx, &case.first, 32).await;
        // Test-owned rollback-only fault setup. Canonical owner insertion ran
        // with origin triggers and real app RLS. Never disable validation.
        tx.batch_execute("SET LOCAL ROLE NONE; SET LOCAL session_replication_role = replica")
            .await
            .unwrap();
        let merge = Uuid::from_bytes(replacement.case().merge().unwrap().merge_id.into_bytes());
        let mutation = match fault {
            0 => None, // pristine control forces the same actual constraint
            1 => Some(format!("UPDATE engram.entity_merges SET actor_id='{}' WHERE merge_id='{merge}'", id(4))),
            2 => Some(format!("UPDATE engram.entity_merges SET purpose_scope=ARRAY['other'] WHERE merge_id='{merge}'")),
            3 => Some(format!("UPDATE engram.identity_hypotheses SET observed_entity_id='{}' WHERE hypothesis_id='{}'", id(18), id(62))),
            4 => Some(format!("UPDATE engram.identity_hypotheses SET status='CONFIRMED' WHERE hypothesis_id='{}'", id(62))),
            5 => Some(format!("CREATE POLICY e04_hidden_replacement ON engram.entity_merges AS RESTRICTIVE FOR SELECT TO engram_app USING (merge_id <> '{merge}')")),
            _ => unreachable!(),
        };
        if let Some(sql) = mutation {
            tx.batch_execute(&sql).await.unwrap();
        }
        tx.batch_execute("SET LOCAL session_replication_role = origin; SET LOCAL ROLE engram_app")
            .await
            .unwrap();
        let result = tx
            .batch_execute("SET CONSTRAINTS engram.require_entity_split_members IMMEDIATE")
            .await;
        tx.rollback().await.unwrap(); // restore every fault before asserting
        if fault == 0 {
            result.expect("pristine canonical final history must pass");
        } else {
            assert_identity_constraint_error(result);
        }
        assert_original_merge_current(&mut case).await;
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn identity_owner_correction_keeps_unresolved_target_and_confirmed_new_guards() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    let mut case = correction_case(&url, &admin_url).await;
    case.entities
        .create_entity(&entity(19, EntityStatus::Unresolved))
        .await
        .unwrap();
    let unresolved_target = correction_hypothesis_for(63, 15, 19);
    let mut client = connect(&url).await;
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&tx, &human_context()).await.unwrap();
    reverse_merge_in_transaction(&tx, &human_context(), correction_split(&case.first))
        .await
        .unwrap();
    scope_transaction(&tx, &context()).await.unwrap();
    record_hypothesis_in_transaction(&tx, &context(), policy(), &unresolved_target)
        .await
        .unwrap();
    scope_transaction(&tx, &human_context()).await.unwrap();
    let command = IdentityResolutionCommand::new(
        ResolutionId::from_bytes(id(42).into_bytes()).unwrap(),
        unresolved_target.hypothesis_id(),
        EventId::from_bytes(id(32).into_bytes()).unwrap(),
        HumanIdentityOutcome::MergeExistingEntity(entity(19, EntityStatus::Unresolved).entity_id()),
        "unresolved target stays unresolved",
    )
    .unwrap();
    assert!(matches!(
        resolve_in_transaction(&tx, &human_context(), command).await,
        Err(IdentityWorkflowError::Conflict)
    ));
    tx.rollback().await.unwrap();
    assert_original_merge_current(&mut case).await;
    let confirmed = correction_hypothesis_for(64, 19, 18);
    case.entities.record_hypothesis(&confirmed).await.unwrap();
    case.workflow
        .resolve(
            IdentityResolutionCommand::new(
                ResolutionId::from_bytes(id(43).into_bytes()).unwrap(),
                confirmed.hypothesis_id(),
                EventId::from_bytes(id(33).into_bytes()).unwrap(),
                HumanIdentityOutcome::ConfirmNewEntity,
                "explicit new identity",
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        case.entities
            .record_hypothesis(&correction_hypothesis_for(65, 19, 18))
            .await,
        Err(super::EntityRegistryError::InvalidRequest)
    );
    assert_eq!(
        case.entities
            .get_entity(entity(19, EntityStatus::Active).entity_id())
            .await
            .unwrap(),
        Some(entity(19, EntityStatus::Active))
    );
}

async fn check_resolution_reversal_rollback() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    seed_sources(&url, &admin_url).await;
    seed_human_events(&url, &admin_url).await;
    let mut entities = registry(&url).await;
    entities
        .create_entity(&entity(15, EntityStatus::Unresolved))
        .await
        .unwrap();
    entities
        .create_entity(&entity(16, EntityStatus::Active))
        .await
        .unwrap();
    let input = hypothesis();
    entities.record_hypothesis(&input).await.unwrap();
    let mut claims = ClaimStore::open_local_candidate(
        &url,
        ClaimStoreContext::new(id(2), id(3), id(17), "fixture").unwrap(),
    )
    .await
    .unwrap();
    let claim = source_claim();
    claims.append_claim(&claim).await.unwrap();
    let original_claim = claims.get_canonical_claim(claim.claim_id()).await.unwrap();
    let mut workflow = IdentityWorkflow::open_local_candidate(&url, human_context())
        .await
        .unwrap();
    let command = resolution_command();
    let mut client = connect(&url).await;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&transaction, &human_context())
        .await
        .unwrap();
    let pending = resolve_in_transaction(&transaction, &human_context(), command.clone())
        .await
        .unwrap();
    assert_eq!(pending.disposition(), IdentityAppendDisposition::Applied);
    assert_eq!(
        pending.case().merge().unwrap().affected_claim_ids,
        vec![claim.claim_id()]
    );
    assert_eq!(
        workflow
            .get_case(input.hypothesis_id())
            .await
            .unwrap()
            .state(),
        IdentityCaseState::Open
    );
    transaction.rollback().await.unwrap();
    assert_eq!(
        workflow
            .get_case(input.hypothesis_id())
            .await
            .unwrap()
            .state(),
        IdentityCaseState::Open
    );
    assert_unresolved_entity(&mut entities).await;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&transaction, &human_context())
        .await
        .unwrap();
    let merged = resolve_in_transaction(&transaction, &human_context(), command.clone())
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let repeated = workflow.resolve(command).await.unwrap();
    assert_eq!(repeated.disposition(), IdentityAppendDisposition::Duplicate);
    assert_eq!(repeated.case(), merged.case());
    entities.record_hypothesis(&input).await.unwrap();
    check_reversal_rollback(&url, &mut workflow, merged.case()).await;
    assert_eq!(
        claims.get_canonical_claim(claim.claim_id()).await.unwrap(),
        original_claim
    );
    assert_unresolved_entity(&mut entities).await;
}

async fn check_reversal_rollback(
    url: &str,
    workflow: &mut IdentityWorkflow,
    merged: &crate::identity::IdentityCase,
) {
    let command = IdentityReverseMergeCommand::new(
        SplitId::from_bytes(id(60).into_bytes()).unwrap(),
        merged.merge().unwrap().merge_id,
        EventId::from_bytes(id(32).into_bytes()).unwrap(),
    );
    let mut client = connect(url).await;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&transaction, &human_context())
        .await
        .unwrap();
    let pending = reverse_merge_in_transaction(&transaction, &human_context(), command)
        .await
        .unwrap();
    assert_eq!(pending.disposition(), IdentityAppendDisposition::Applied);
    assert_eq!(
        pending.case().split().unwrap().affected_claim_ids,
        merged.merge().unwrap().affected_claim_ids
    );
    assert_eq!(
        workflow
            .get_case(merged.hypothesis().hypothesis_id())
            .await
            .unwrap(),
        *merged
    );
    transaction.rollback().await.unwrap();
    assert_eq!(
        workflow
            .get_case(merged.hypothesis().hypothesis_id())
            .await
            .unwrap(),
        *merged
    );
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&transaction, &human_context())
        .await
        .unwrap();
    let reversed = reverse_merge_in_transaction(&transaction, &human_context(), command)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let repeated = workflow.reverse_merge(command).await.unwrap();
    assert_eq!(repeated.disposition(), IdentityAppendDisposition::Duplicate);
    assert_eq!(repeated.case(), reversed.case());
    assert_eq!(repeated.case().merge(), merged.merge());
}

async fn check_entity_hypothesis_rollback() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    seed_sources(&url, &admin_url).await;
    let mut reader = registry(&url).await;
    let known = entity(16, EntityStatus::Active);
    reader.create_entity(&known).await.unwrap();
    check_invalid_hypothesis_rollback(&url, &mut reader).await;
    let observed = entity(15, EntityStatus::Unresolved);
    let input = hypothesis();
    let mut workflow = IdentityWorkflow::open_local_candidate(&url, context())
        .await
        .unwrap();
    let mut client = connect(&url).await;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&transaction, &context()).await.unwrap();
    assert_eq!(
        create_entity_in_transaction(&transaction, &context(), &observed).await,
        Ok(observed.clone())
    );
    record_hypothesis_in_transaction(&transaction, &context(), policy(), &input)
        .await
        .unwrap();
    // Neither owner commits another caller's work, even after returning success.
    assert_eq!(reader.get_entity(observed.entity_id()).await.unwrap(), None);
    assert!(matches!(
        workflow.get_case(input.hypothesis_id()).await,
        Err(IdentityWorkflowError::NotFound)
    ));
    transaction.rollback().await.unwrap();
    assert_eq!(reader.get_entity(observed.entity_id()).await.unwrap(), None);
    assert!(matches!(
        workflow.get_case(input.hypothesis_id()).await,
        Err(IdentityWorkflowError::NotFound)
    ));
    // The same once-chosen IDs remain usable after the entire attempt rolled back.
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&transaction, &context()).await.unwrap();
    create_entity_in_transaction(&transaction, &context(), &observed)
        .await
        .unwrap();
    record_hypothesis_in_transaction(&transaction, &context(), policy(), &input)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    assert_eq!(
        reader.get_entity(observed.entity_id()).await.unwrap(),
        Some(observed.clone())
    );
    let case = workflow.get_case(input.hypothesis_id()).await.unwrap();
    assert_eq!(case.hypothesis(), &input);
    assert_eq!(case.state(), IdentityCaseState::Open);
    // Public wrappers still perform the same exact retries against committed data.
    assert_eq!(reader.create_entity(&observed).await, Ok(observed));
    reader.record_hypothesis(&input).await.unwrap();
}

async fn assert_unresolved_entity(registry: &mut EntityRegistry) {
    let expected = entity(15, EntityStatus::Unresolved);
    assert_eq!(
        registry.get_entity(expected.entity_id()).await.unwrap(),
        Some(expected)
    );
}

async fn check_invalid_hypothesis_rollback(url: &str, reader: &mut EntityRegistry) {
    let mut client = connect(url).await;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await
        .unwrap();
    scope_transaction(&transaction, &context()).await.unwrap();
    let active = entity(15, EntityStatus::Active);
    create_entity_in_transaction(&transaction, &context(), &active)
        .await
        .unwrap();
    // A newly proposed hypothesis requires an UNRESOLVED observation. The
    // caller aborts the earlier Entity write when that later owner rejects it.
    assert_eq!(
        record_hypothesis_in_transaction(&transaction, &context(), policy(), &hypothesis()).await,
        Err(super::EntityRegistryError::InvalidRequest)
    );
    transaction.rollback().await.unwrap();
    assert_eq!(reader.get_entity(active.entity_id()).await.unwrap(), None);
}

async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    client
}

fn context() -> EntityRegistryContext {
    EntityRegistryContext::new(id(2), id(3), id(4), "fixture").unwrap()
}

fn human_context() -> EntityRegistryContext {
    EntityRegistryContext::new(id(2), id(3), id(17), "fixture").unwrap()
}

fn resolution_command() -> IdentityResolutionCommand {
    IdentityResolutionCommand::new(
        ResolutionId::from_bytes(id(40).into_bytes()).unwrap(),
        hypothesis().hypothesis_id(),
        EventId::from_bytes(id(31).into_bytes()).unwrap(),
        HumanIdentityOutcome::MergeExistingEntity(entity(16, EntityStatus::Active).entity_id()),
        "synthetic transaction rollback fixture",
    )
    .unwrap()
}

fn source_claim() -> NewClaim {
    NewClaim::new(
        ClaimId::from_bytes(id(50).into_bytes()).unwrap(),
        ClaimProposition::new(
            entity(15, EntityStatus::Unresolved).entity_id(),
            Predicate::new("fixture_observation").unwrap(),
            ScalarValue::Boolean(true),
            None,
        ),
        WorldValidInterval::new(ExactTimestamp::new(1_700_000_000, 0).unwrap(), None).unwrap(),
        ClaimProvenance::new(
            EventId::from_bytes(id(31).into_bytes()).unwrap(),
            ActorId::from_bytes(id(17).into_bytes()).unwrap(),
            Proposer::Human(ProposerVersion::new("synthetic/v1").unwrap()),
        ),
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
        .unwrap(),
        EmbodimentConstraints::new(vec![]).unwrap(),
        None,
        Probability::new(0.8).unwrap(),
        ClaimStatus::Proposed,
        StructuredValue::empty(),
    )
    .unwrap()
}

fn policy() -> MergePolicy {
    MergePolicy::new(0.99, ProbabilityTolerance::new(0.000_001).unwrap()).unwrap()
}

async fn registry(url: &str) -> EntityRegistry {
    EntityRegistry::open_local_candidate(url, context(), policy())
        .await
        .unwrap()
}

fn entity(suffix: u8, status: EntityStatus) -> Entity {
    Entity::new(
        EntityId::from_bytes(id(suffix).into_bytes()).unwrap(),
        SiteId::from_bytes(id(3).into_bytes()).unwrap(),
        EntityType::ObjectInstance,
        status,
        None,
        PrivacyScope::new(vec![ScopeValue::new("SENSITIVE_PERSONAL").unwrap()]).unwrap(),
    )
    .unwrap()
}

fn hypothesis() -> IdentityHypothesis {
    IdentityHypothesis::new(
        HypothesisId::from_bytes(id(30).into_bytes()).unwrap(),
        EventId::from_bytes(id(1).into_bytes()).unwrap(),
        EntityId::from_bytes(id(15).into_bytes()).unwrap(),
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        IdentityHypothesisStatus::Unresolved,
        vec![
            IdentityCandidateProbability::new(
                IdentityCandidate::Known(EntityId::from_bytes(id(16).into_bytes()).unwrap()),
                0.6,
            )
            .unwrap(),
            IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.4).unwrap(),
        ],
        vec![EvidenceSegmentId::from_bytes(id(20).into_bytes()).unwrap()],
        ProbabilityTolerance::new(0.000_001).unwrap(),
    )
    .unwrap()
}

async fn seed_sources(url: &str, admin_url: &str) {
    let admin = connect(admin_url).await;
    admin
        .query_one(
            "SELECT set_config('engram.tenant_id', $1, false),
             set_config('engram.site_id', $2, false),
             set_config('engram.actor_id', $3, false),
             set_config('engram.purpose', 'fixture', false)",
            &[&id(2).to_string(), &id(3).to_string(), &id(4).to_string()],
        )
        .await
        .unwrap();
    let schemas = [evidence_object_schema_registration()];
    let snapshot = source_policy();
    let mut events = SiteEventLedger::open_local_candidate(
        url,
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        &schemas,
        snapshot,
    )
    .await
    .unwrap();
    events
        .append_local_candidate_batch(&[include_bytes!(
            "../../../../tests/fixtures/golden_event.pb"
        )])
        .await
        .unwrap();
    admin.execute("INSERT INTO engram.evidence_objects (evidence_id, tenant_id, site_id, kind, uri, mime_type, byte_size, sha256,
        created_at, retention_class, privacy_class, source_actor_id, purpose_scope)
        VALUES ($1,$2,$3,'MCAP','mcap://fixture/audio','application/mcap',0,decode(repeat('11',32),'hex'),
        now(),'TASK_WINDOW','SENSITIVE_PERSONAL',$4,ARRAY['fixture'])", &[&id(10), &id(2), &id(3), &id(4)]).await.unwrap();
    admin.execute("INSERT INTO engram.evidence_segments (evidence_segment_id, tenant_id, site_id, evidence_id, purpose_scope)
        VALUES ($1,$2,$3,$4,ARRAY['fixture'])", &[&id(20), &id(2), &id(3), &id(10)]).await.unwrap();
}

fn id(suffix: u8) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{suffix:012x}")).unwrap()
}

fn source_policy() -> SourceAdmissionPolicySnapshot {
    let mut profile: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    let mut source = profile["sources"][0].clone();
    source["source_actor_id"] = serde_json::json!(id(17).simple().to_string());
    let key = SigningKey::from_bytes(&[0x42; 32]);
    let mut public_key = String::new();
    for byte in key.verifying_key().as_bytes() {
        write!(public_key, "{byte:02x}").unwrap();
    }
    source["keys"][0]["public_key"] = serde_json::json!(public_key);
    profile["sources"].as_array_mut().unwrap().push(source);
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&profile).unwrap().into_boxed_slice())
        .unwrap()
}

async fn seed_human_events(url: &str, admin_url: &str) {
    let admin = connect(admin_url).await;
    admin.execute("INSERT INTO engram.actors (actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope)
        VALUES ($1,$2,$3,'HUMAN','Synthetic transaction reviewer',ARRAY['fixture'])", &[&id(17), &id(2), &id(3)]).await.unwrap();
    let key = SigningKey::from_bytes(&[0x42; 32]);
    let schemas = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        url,
        SiteEventContext::new(id(2), id(3), id(17), "fixture").unwrap(),
        &schemas,
        source_policy(),
    )
    .await
    .unwrap();
    for suffix in [31, 32, 33] {
        let mut event = EventEnvelope::decode(
            include_bytes!("../../../../tests/fixtures/golden_event.pb").as_slice(),
        )
        .unwrap();
        event.event_id = id(suffix).into_bytes().to_vec();
        event.source_actor_id = id(17).into_bytes().to_vec();
        event.source_sequence = event
            .source_sequence
            .map(|sequence| sequence + u64::from(suffix));
        let payload = event.payload.as_mut().unwrap();
        let mut evidence = EvidenceObject::decode(payload.value.as_slice()).unwrap();
        evidence.evidence_id = id(suffix + 1).into_bytes().to_vec();
        evidence.source_actor_id = id(17).into_bytes().to_vec();
        payload.value = evidence.encode_to_vec();
        event.content_hash.clear();
        event.signature = None;
        let unsigned = decode_and_validate(&event.encode_to_vec(), &schemas).unwrap();
        let signed = sign(
            &unsigned,
            &SigningKeyRecord::new(
                &key,
                KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
            ),
        )
        .unwrap();
        let result = ledger
            .append_local_candidate_batch(&[signed.wire()])
            .await
            .unwrap();
        assert!(matches!(
            result.results[0].disposition,
            crate::events::EventAppendDisposition::Accepted(_)
        ));
        admin.execute("INSERT INTO engram.event_evidence_segments (tenant_id,site_id,event_id,evidence_segment_id,purpose_scope)
            VALUES ($1,$2,$3,$4,ARRAY['fixture'])", &[&id(2), &id(3), &id(suffix), &id(20)]).await.unwrap();
    }
}
