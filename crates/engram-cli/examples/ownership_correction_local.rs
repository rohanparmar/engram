//! Synthetic localhost-only ownership-correction adapter for the M2-012 demo.

use std::env;
use std::error::Error;
use std::process::ExitCode;

use ed25519_dalek::SigningKey;
use engram_core::claim::{
    AuthorityEpoch, AuthorityId, AuthorityReceipt, ClaimProposition, ClaimProvenance, ClaimScope,
    ClaimStatus, EmbodimentConstraints, ExactTimestamp, Predicate, PrivacyClass, Proposer,
    ProposerVersion, ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    ClaimRelationKind, EdgeId, EdgeProvenance, EdgeScope, NewClaimRelation,
};
use engram_core::entity::{
    ActorId, Entity, EntityId, EntityType, EventId, MergePolicy, PrivacyScope, Probability,
    ProbabilityTolerance, SiteId,
};
use engram_core::event::{
    correction_schema_registration, decode_and_validate, EventSchemaRegistration,
    PayloadResourceLimits, PayloadValidationError, CORRECTION_EVENT_TYPE,
    CORRECTION_SCHEMA_VERSION, CORRECTION_TYPE_URL,
};
use engram_core::proto::{
    scalar_value, CorrectMemoryRequest, CorrectionAssertion, EventEnvelope, RequestContext,
    ScalarValue, Scope, TimeInterval,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::claims::{
    scope_claim_transaction, ClaimAppendStatus, ClaimStore, ClaimStoreContext, LineageAppendStatus,
};
use engram_hub::corrections::{
    CorrectionAuthorizationFuture, CorrectionAuthorizationInput, CorrectionAuthorizationPolicy,
    CorrectionError, CorrectionProjectionStatus, CorrectionStore,
};
use engram_hub::entities::{EntityRegistry, EntityRegistryContext};
use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
use engram_projection_engine::{
    PostgresCorrectionProjector, PostgresProjectionRepository, ProjectKeyRequest,
    ProjectionRepository,
};
use engram_state::starter::{
    BoundValidatorResult, StarterProfile, StarterProjectionTarget, ValidationTarget,
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use prost::Message as _;
use prost_types::{Any, Timestamp};
use serde_json::json;
use tokio_postgres::NoTls;
use uuid::Uuid;

type DemoResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

const DATABASE_ENV: &str = "ENGRAM_DEMO_DATABASE_URL";
const TENANT_ID: &str = "01920000-0000-7000-8000-000000000001";
const SITE_ID: &str = "01920000-0000-7000-8000-000000000101";
const ACTOR_ID: &str = "01920000-0000-7000-8000-000000000201";
const CORRECTION_EVENT_ID: &str = "01920000-0000-7000-8000-000000000402";
const SOURCE_EVENT_ID: &str = "01920000-0000-7000-8000-000000000401";
const SUBJECT_ID: &str = "01920000-0000-7000-8000-000000000601";
const BOB_ID: &str = "01920000-0000-7000-8000-000000000603";
const ALICE_CLAIM_ID: &str = "01920000-0000-7000-8000-000000000701";
const BOB_CLAIM_ID: &str = "01920000-0000-7000-8000-000000000702";
const TARGET_CLAIM_ID: &str = "01920000-0000-7000-8000-000000000703";
const NEW_CLAIM_ID: &str = "01920000-0000-7000-8000-000000000704";
const CORRECTS_EDGE_ID: &str = "01920000-0000-7000-8000-000000000801";
const SUPERSEDES_EDGE_ID: &str = "01920000-0000-7000-8000-000000000800";
const AUTHORITY_ID: &str = "01920000-0000-7000-8000-000000000901";
const PURPOSE: &str = "household";
const WORLD_AT_SECONDS: i64 = 1_785_801_600;
const WORLD_AT_NANOS: u32 = 789;
const OWNERSHIP_EVENT_TYPE: &str = "engram.prototype.ownership_transfer";
const OWNERSHIP_TYPE_URL: &str = "type.googleapis.com/engram.demo.OwnershipTransfer";
const OWNERSHIP_SCHEMA_VERSION: &str = "1";
const OWNERSHIP_PAYLOAD: &[u8] = b"\x0a\x01x";
// RFC 8032 section 7.1 test vector 1. This public fixture is never a production key.
const RFC_8032_TEST_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

#[derive(Clone, Copy)]
struct DemoAuthority(AuthorityReceipt);

impl CorrectionAuthorizationPolicy for DemoAuthority {
    fn authorize<'a>(
        &'a self,
        input: CorrectionAuthorizationInput<'a>,
    ) -> CorrectionAuthorizationFuture<'a> {
        let receipt = self.0;
        let context = input.context();
        let fixed_scope = context.tenant_id() == uuid(TENANT_ID)
            && context.site_id() == uuid(SITE_ID)
            && context.actor_id() == uuid(ACTOR_ID)
            && context.purpose() == PURPOSE
            && input.corrected_owner().into_bytes() == uuid(BOB_ID).into_bytes()
            && input.valid_time().start().seconds() == 1_785_715_200
            && input.valid_time().start().nanos() == 0
            && input.valid_time().end().is_none();
        let fixed_target = match (input.stage(), input.target()) {
            (engram_hub::corrections::CorrectionAuthorizationStage::TargetDiscovery, None) => true,
            (
                engram_hub::corrections::CorrectionAuthorizationStage::CorrectTarget,
                Some(target),
            ) => {
                let proposition = target.proposition();
                target.claim_id().into_bytes() == uuid(TARGET_CLAIM_ID).into_bytes()
                    && proposition.subject().into_bytes() == uuid(SUBJECT_ID).into_bytes()
                    && proposition.predicate().as_str() == "owned_by"
                    && matches!(
                        proposition.value(),
                        engram_core::claim::ScalarValue::Entity(owner)
                            if owner.into_bytes()
                                == uuid("01920000-0000-7000-8000-000000000602").into_bytes()
                    )
                    && target.scope().tenant_id().into_bytes() == uuid(TENANT_ID).into_bytes()
                    && target.scope().site_id().into_bytes() == uuid(SITE_ID).into_bytes()
                    && target.scope().purpose().as_str() == PURPOSE
            }
            _ => false,
        };
        Box::pin(async move {
            if fixed_scope && fixed_target {
                Ok(receipt)
            } else {
                Err(CorrectionError::Unauthorized)
            }
        })
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match run(&arguments).await {
        Ok(receipt) => {
            println!("{receipt}");
            ExitCode::SUCCESS
        }
        Err(code) => {
            eprintln!("{}", json!({"error": {"code": code}}));
            ExitCode::FAILURE
        }
    }
}

async fn run(arguments: &[String]) -> Result<serde_json::Value, &'static str> {
    let seed_claims_only = match arguments {
        [database_flag, database_env, json_flag]
            if database_flag == "--database-url-env"
                && database_env == DATABASE_ENV
                && json_flag == "--json" =>
        {
            false
        }
        [database_flag, database_env, seed_flag, json_flag]
            if database_flag == "--database-url-env"
                && database_env == DATABASE_ENV
                && seed_flag == "--seed-claims-only"
                && json_flag == "--json" =>
        {
            true
        }
        _ => return Err("INVALID_ARGUMENT"),
    };
    let database_url = env::var(DATABASE_ENV).map_err(|_| "DATABASE_URL_UNAVAILABLE")?;
    if seed_claims_only {
        let context =
            ClaimStoreContext::new(uuid(TENANT_ID), uuid(SITE_ID), uuid(ACTOR_ID), PURPOSE)
                .map_err(|_| "FIXTURE_INVALID")?;
        append_source_event(&database_url, &context)
            .await
            .map_err(correction_error_code)?;
        seed_claim_history(&database_url, &context, 1_785_542_400, Some(1_785_715_200))
            .await
            .map_err(correction_error_code)?;
        return Ok(json!({
            "alice_claim_id": ALICE_CLAIM_ID,
            "bob_claim_id": BOB_CLAIM_ID,
            "event_id": SOURCE_EVENT_ID,
            "late_claim_id": TARGET_CLAIM_ID,
            "status": "CANONICAL",
            "supersedes_edge_id": SUPERSEDES_EDGE_ID,
        }));
    }
    let ids = engram_hub::corrections::CorrectionIds::new(
        claim_id(NEW_CLAIM_ID).map_err(|_| "FIXTURE_INVALID")?,
        edge_id(CORRECTS_EDGE_ID).map_err(|_| "FIXTURE_INVALID")?,
        None,
    )
    .map_err(|_| "FIXTURE_INVALID")?;
    let actor = actor_id(ACTOR_ID).map_err(|_| "FIXTURE_INVALID")?;
    let candidate = engram_hub::corrections::CorrectionCandidate::decode(
        signed_correction_event().map_err(|_| "FIXTURE_INVALID")?,
        actor,
        ids,
    )
    .map_err(|_| "FIXTURE_INVALID")?;
    let result = correct(&database_url, candidate)
        .await
        .map_err(correction_error_code)?;
    Ok(json!({
        "belief_id": result.belief_id,
        "correction_event_id": CORRECTION_EVENT_ID,
        "correction_status": "PROJECTED",
        "corrects_edge_id": CORRECTS_EDGE_ID,
        "historical_recorded_as_of": result.historical_recorded_as_of,
        "new_claim_id": NEW_CLAIM_ID,
        "seed": {
            "alice_claim_id": ALICE_CLAIM_ID,
            "bob_claim_id": BOB_CLAIM_ID,
            "late_wrong_claim_id": TARGET_CLAIM_ID,
            "source_event_id": SOURCE_EVENT_ID,
            "supersedes_edge_id": SUPERSEDES_EDGE_ID,
            "status": "CANONICAL"
        },
        "target_claim_id": TARGET_CLAIM_ID
    }))
}

struct DemoOutcome {
    belief_id: Uuid,
    historical_recorded_as_of: String,
}

struct PreCorrectionProjection {
    belief_id: Uuid,
    belief_history_id: Uuid,
    projection_revision: u64,
}

async fn correct(
    database_url: &str,
    candidate: engram_hub::corrections::CorrectionCandidate,
) -> Result<DemoOutcome, CorrectionError> {
    let context = candidate.context().clone();
    seed_canonical_history(database_url, &context).await?;
    let evaluated_at = ExactTimestamp::new(WORLD_AT_SECONDS, WORLD_AT_NANOS)
        .map_err(|_| CorrectionError::InvalidRequest)?;
    let pre_correction = project_pre_correction(database_url, &context, evaluated_at).await?;
    let (historical_recorded_as_of, recorded_seconds, recorded_nanos) =
        pre_correction_recorded_cut(database_url, &context, &pre_correction).await?;
    wait_for_clock_after(database_url, recorded_seconds, recorded_nanos).await?;
    let registrations = [correction_schema_registration()];
    let mut store = CorrectionStore::open_local_candidate(
        database_url,
        context.clone(),
        &registrations,
        demo_source_policy().map_err(|_| CorrectionError::InvalidRequest)?,
    )
    .await?;
    let (projection_client, projection_connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .map_err(|_| CorrectionError::Database)?;
    tokio::spawn(async move {
        let _ = projection_connection.await;
    });
    let mut projector = PostgresCorrectionProjector::new(
        PostgresProjectionRepository::new(projection_client),
        evaluated_at,
        demo_validator_results(
            evaluated_at,
            &[ALICE_CLAIM_ID, BOB_CLAIM_ID, TARGET_CLAIM_ID, NEW_CLAIM_ID],
        )?,
    )
    .map_err(|_| CorrectionError::InvalidRequest)?;
    let authority = DemoAuthority(AuthorityReceipt::new(
        authority_id(AUTHORITY_ID)?,
        AuthorityEpoch::new(1),
    ));
    let receipt = store.correct(candidate, &authority, &mut projector).await?;
    if receipt.projection_status() != CorrectionProjectionStatus::Projected {
        return Err(CorrectionError::InvalidStoredState);
    }
    if current_belief_id(database_url, &context).await? != pre_correction.belief_id {
        return Err(CorrectionError::InvalidStoredState);
    }
    require_correction_after_cut(database_url, &context, recorded_seconds, recorded_nanos).await?;
    Ok(DemoOutcome {
        belief_id: pre_correction.belief_id,
        historical_recorded_as_of,
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "the complete synthetic canonical seed stays auditable in one bounded demo function"
)]
async fn seed_canonical_history(
    database_url: &str,
    context: &ClaimStoreContext,
) -> Result<(), CorrectionError> {
    seed_entities(database_url, context).await?;
    append_source_event(database_url, context).await?;
    seed_claim_history(database_url, context, 1_785_715_200, None).await
}

async fn seed_claim_history(
    database_url: &str,
    context: &ClaimStoreContext,
    late_valid_from: i64,
    late_valid_until: Option<i64>,
) -> Result<(), CorrectionError> {
    let mut claims = ClaimStore::open_local_candidate(database_url, context.clone())
        .await
        .map_err(|_| CorrectionError::Database)?;
    let alice = ownership_claim(
        ALICE_CLAIM_ID,
        "01920000-0000-7000-8000-000000000602",
        1_785_542_400,
        None,
        0.7,
    )?;
    let bob = ownership_claim(BOB_CLAIM_ID, BOB_ID, 1_785_715_200, None, 0.9)?;
    let late_wrong = ownership_claim(
        TARGET_CLAIM_ID,
        "01920000-0000-7000-8000-000000000602",
        late_valid_from,
        late_valid_until,
        0.6,
    )?;
    let alice_receipt = claims
        .append_claim(&alice)
        .await
        .map_err(|_| CorrectionError::Database)?;
    let bob_receipt = claims
        .append_claim(&bob)
        .await
        .map_err(|_| CorrectionError::Database)?;
    let supersedes = NewClaimRelation::new(
        edge_id(SUPERSEDES_EDGE_ID)?,
        claim_id(BOB_CLAIM_ID)?,
        claim_id(ALICE_CLAIM_ID)?,
        ClaimRelationKind::Supersedes,
        EdgeProvenance::new(demo_provenance()?, None),
        EdgeScope::new(
            scope_id(TENANT_ID)?,
            site_id(SITE_ID)?,
            scope_value(PURPOSE)?,
        ),
        StructuredValue::empty(),
    )
    .map_err(|_| CorrectionError::InvalidRequest)?;
    let supersedes_receipt = claims
        .append_claim_relation(&supersedes)
        .await
        .map_err(|_| CorrectionError::Database)?;
    let late_receipt = claims
        .append_claim(&late_wrong)
        .await
        .map_err(|_| CorrectionError::Database)?;
    if ![
        alice_receipt.status(),
        bob_receipt.status(),
        late_receipt.status(),
    ]
    .into_iter()
    .all(|status| {
        matches!(
            status,
            ClaimAppendStatus::Accepted | ClaimAppendStatus::Duplicate
        )
    }) || !matches!(
        supersedes_receipt.status(),
        LineageAppendStatus::Accepted | LineageAppendStatus::Duplicate
    ) {
        return Err(CorrectionError::InvalidStoredState);
    }
    Ok(())
}

async fn append_source_event(
    database_url: &str,
    context: &ClaimStoreContext,
) -> Result<&'static str, CorrectionError> {
    let registrations = [
        correction_schema_registration(),
        ownership_schema_registration(),
    ];
    let event_context = SiteEventContext::new(
        context.tenant_id(),
        context.site_id(),
        context.actor_id(),
        context.purpose(),
    )
    .map_err(|_| CorrectionError::InvalidRequest)?;
    let mut ledger = SiteEventLedger::open_local_candidate(
        database_url,
        event_context,
        &registrations,
        demo_source_policy().map_err(|_| CorrectionError::InvalidRequest)?,
    )
    .await
    .map_err(|_| CorrectionError::Database)?;
    let source_wire = signed_source_event().map_err(|_| CorrectionError::InvalidEvent)?;
    let append = ledger
        .append_local_candidate_batch(&[source_wire.as_slice()])
        .await
        .map_err(|_| CorrectionError::Database)?;
    match append.results.as_slice() {
        [result] if result.event_id == Some(uuid(SOURCE_EVENT_ID)) => match result.disposition {
            EventAppendDisposition::Accepted(event) if event.event_id == uuid(SOURCE_EVENT_ID) => {
                Ok("ACCEPTED")
            }
            EventAppendDisposition::Duplicate(event) if event.event_id == uuid(SOURCE_EVENT_ID) => {
                Ok("DUPLICATE")
            }
            _ => Err(CorrectionError::InvalidEvent),
        },
        _ => Err(CorrectionError::InvalidEvent),
    }
}

async fn seed_entities(
    database_url: &str,
    context: &ClaimStoreContext,
) -> Result<(), CorrectionError> {
    let registry_context = EntityRegistryContext::new(
        context.tenant_id(),
        context.site_id(),
        context.actor_id(),
        context.purpose(),
    )
    .map_err(|_| CorrectionError::InvalidRequest)?;
    let merge_policy = MergePolicy::new(
        0.9,
        ProbabilityTolerance::new(0.000_001).map_err(|_| CorrectionError::InvalidRequest)?,
    )
    .map_err(|_| CorrectionError::InvalidRequest)?;
    let mut registry =
        EntityRegistry::open_local_candidate(database_url, registry_context, merge_policy)
            .await
            .map_err(|_| CorrectionError::Database)?;
    for (id, kind) in [
        (SUBJECT_ID, EntityType::ObjectInstance),
        ("01920000-0000-7000-8000-000000000602", EntityType::Person),
        (BOB_ID, EntityType::Person),
    ] {
        let entity = Entity::new(
            entity_id(id)?,
            site_id(SITE_ID)?,
            kind,
            engram_core::entity::EntityStatus::Active,
            None,
            PrivacyScope::new(vec![scope_value("HOUSEHOLD")?])
                .map_err(|_| CorrectionError::InvalidRequest)?,
        )
        .map_err(|_| CorrectionError::InvalidRequest)?;
        registry
            .create_entity(&entity)
            .await
            .map_err(|_| CorrectionError::Database)?;
    }
    Ok(())
}

fn ownership_claim(
    claim: &str,
    owner: &str,
    valid_from: i64,
    valid_until: Option<i64>,
    confidence: f64,
) -> Result<engram_core::claim::NewClaim, CorrectionError> {
    engram_core::claim::NewClaim::new(
        claim_id(claim)?,
        ClaimProposition::new(
            entity_id(SUBJECT_ID)?,
            Predicate::new("owned_by").map_err(|_| CorrectionError::InvalidRequest)?,
            engram_core::claim::ScalarValue::Entity(entity_id(owner)?),
            None,
        ),
        WorldValidInterval::new(
            exact_time(valid_from, 0)?,
            valid_until.map(|value| exact_time(value, 0)).transpose()?,
        )
        .map_err(|_| CorrectionError::InvalidRequest)?,
        demo_provenance()?,
        demo_claim_scope()?,
        EmbodimentConstraints::new(vec![]).map_err(|_| CorrectionError::InvalidRequest)?,
        None,
        Probability::new(confidence).map_err(|_| CorrectionError::InvalidRequest)?,
        ClaimStatus::Proposed,
        StructuredValue::empty(),
    )
    .map_err(|_| CorrectionError::InvalidRequest)
}

fn demo_provenance() -> Result<ClaimProvenance, CorrectionError> {
    Ok(ClaimProvenance::new(
        event_id(SOURCE_EVENT_ID)?,
        actor_id(ACTOR_ID)?,
        Proposer::Robot(
            ProposerVersion::new("ownership-demo/v1")
                .map_err(|_| CorrectionError::InvalidRequest)?,
        ),
    ))
}

fn demo_claim_scope() -> Result<ClaimScope, CorrectionError> {
    ClaimScope::new(
        site_id(SITE_ID)?,
        ScopeDimensions::new(scope_id(TENANT_ID)?, None, None, None, None, None),
        scope_value(PURPOSE)?,
        None,
        vec![],
        PrivacyClass::Personal,
    )
    .map_err(|_| CorrectionError::InvalidRequest)
}

async fn project_pre_correction(
    database_url: &str,
    context: &engram_hub::claims::ClaimStoreContext,
    evaluated_at: ExactTimestamp,
) -> Result<PreCorrectionProjection, CorrectionError> {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .map_err(|_| CorrectionError::Database)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let target = StarterProjectionTarget::new(
        entity_id(SUBJECT_ID)?,
        Predicate::new("owned_by").map_err(|_| CorrectionError::InvalidRequest)?,
        demo_claim_scope()?,
        StarterProfile::OwnedByV1,
        evaluated_at,
    );
    let request = ProjectKeyRequest::new(
        context.clone(),
        target,
        demo_validator_results(
            evaluated_at,
            &[ALICE_CLAIM_ID, BOB_CLAIM_ID, TARGET_CLAIM_ID],
        )?,
    )
    .map_err(|_| CorrectionError::InvalidRequest)?;
    let mut repository = PostgresProjectionRepository::new(client);
    let outcome = repository
        .project_key(request)
        .await
        .map_err(|_| CorrectionError::InvalidStoredState)?;
    Ok(PreCorrectionProjection {
        belief_id: outcome.belief_id(),
        belief_history_id: outcome.belief_history_id(),
        projection_revision: outcome.projection_revision(),
    })
}

async fn pre_correction_recorded_cut(
    database_url: &str,
    context: &engram_hub::claims::ClaimStoreContext,
    projection: &PreCorrectionProjection,
) -> Result<(String, i64, i32), CorrectionError> {
    let (mut client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .map_err(|_| CorrectionError::Database)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let transaction = client
        .transaction()
        .await
        .map_err(|_| CorrectionError::Database)?;
    scope_claim_transaction(&transaction, context)
        .await
        .map_err(|_| CorrectionError::Database)?;
    let revision = i64::try_from(projection.projection_revision)
        .map_err(|_| CorrectionError::InvalidStoredState)?;
    let row = transaction
        .query_one(
            "SELECT h.recorded_at_seconds, h.recorded_at_nanos
             FROM engram.belief_history AS h
             JOIN engram.beliefs_current AS c
               ON c.tenant_id = h.tenant_id
              AND c.site_id = h.site_id
              AND c.belief_id = h.belief_id
              AND c.latest_belief_history_id = h.belief_history_id
              AND c.projection_revision = h.projection_revision
             WHERE h.tenant_id = engram.current_tenant_id()
               AND h.site_id = engram.current_site_id()
               AND h.belief_contract_version = 1
               AND h.belief_id = $1
               AND h.belief_history_id = $2
               AND h.projection_revision = $3
               AND h.subject_entity_id = $4
               AND h.predicate = 'owned_by'
               AND h.purpose_scope = ARRAY[$5::text]
               AND h.status = 'DISPUTED'",
            &[
                &projection.belief_id,
                &projection.belief_history_id,
                &revision,
                &uuid(SUBJECT_ID),
                &PURPOSE,
            ],
        )
        .await
        .map_err(|_| CorrectionError::InvalidStoredState)?;
    transaction
        .commit()
        .await
        .map_err(|_| CorrectionError::Database)?;
    let seconds: i64 = row.get(0);
    let nanos: i32 = row.get(1);
    let nanos = u32::try_from(nanos).map_err(|_| CorrectionError::InvalidStoredState)?;
    let timestamp =
        ExactTimestamp::new(seconds, nanos).map_err(|_| CorrectionError::InvalidStoredState)?;
    let rfc3339 = chrono::DateTime::from_timestamp(timestamp.seconds(), timestamp.nanos())
        .ok_or(CorrectionError::InvalidStoredState)?
        .format("%Y-%m-%dT%H:%M:%S.%9fZ")
        .to_string();
    Ok((
        rfc3339,
        seconds,
        i32::try_from(nanos).map_err(|_| CorrectionError::InvalidStoredState)?,
    ))
}

async fn wait_for_clock_after(
    database_url: &str,
    seconds: i64,
    nanos: i32,
) -> Result<(), CorrectionError> {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .map_err(|_| CorrectionError::Database)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    for _ in 0..1_000 {
        let row = client
            .query_one(
                "SELECT ROW(
                    floor(extract(epoch FROM exact_clock))::bigint,
                    ((extract(epoch FROM exact_clock) - floor(extract(epoch FROM exact_clock)))
                        * 1000000000)::integer
                 ) > ROW($1::bigint, $2::integer)
                 FROM (SELECT clock_timestamp() AS exact_clock) AS clock",
                &[&seconds, &nanos],
            )
            .await
            .map_err(|_| CorrectionError::Database)?;
        if row.get::<_, bool>(0) {
            return Ok(());
        }
        tokio::task::yield_now().await;
    }
    Err(CorrectionError::InvalidStoredState)
}

async fn require_correction_after_cut(
    database_url: &str,
    context: &engram_hub::claims::ClaimStoreContext,
    seconds: i64,
    nanos: i32,
) -> Result<(), CorrectionError> {
    let (mut client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .map_err(|_| CorrectionError::Database)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let transaction = client
        .transaction()
        .await
        .map_err(|_| CorrectionError::Database)?;
    scope_claim_transaction(&transaction, context)
        .await
        .map_err(|_| CorrectionError::Database)?;
    let row = transaction
        .query_one(
            "SELECT
                (claim.recorded_at_seconds, claim.recorded_at_nanos) > ($1, $2),
                (edge.recorded_at_seconds, edge.recorded_at_nanos) > ($1, $2),
                audit.accepted_at > engram.protobuf_timestamp_projection($1, $2)
             FROM engram.claims AS claim
             JOIN engram.claim_edges AS edge
               ON edge.tenant_id = claim.tenant_id AND edge.site_id = claim.site_id
             JOIN engram.memory_correction_audit AS audit
               ON audit.tenant_id = claim.tenant_id AND audit.site_id = claim.site_id
             WHERE claim.claim_id = $3 AND edge.edge_id = $4
               AND audit.correction_event_id = $5",
            &[
                &seconds,
                &nanos,
                &uuid(NEW_CLAIM_ID),
                &uuid(CORRECTS_EDGE_ID),
                &uuid(CORRECTION_EVENT_ID),
            ],
        )
        .await
        .map_err(|_| CorrectionError::InvalidStoredState)?;
    transaction
        .commit()
        .await
        .map_err(|_| CorrectionError::Database)?;
    if row.get::<_, bool>(0) && row.get::<_, bool>(1) && row.get::<_, bool>(2) {
        Ok(())
    } else {
        Err(CorrectionError::InvalidStoredState)
    }
}

async fn current_belief_id(
    database_url: &str,
    context: &engram_hub::claims::ClaimStoreContext,
) -> Result<Uuid, CorrectionError> {
    let (mut client, connection) = tokio_postgres::connect(database_url, NoTls)
        .await
        .map_err(|_| CorrectionError::Database)?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let transaction = client
        .transaction()
        .await
        .map_err(|_| CorrectionError::Database)?;
    scope_claim_transaction(&transaction, context)
        .await
        .map_err(|_| CorrectionError::Database)?;
    let row = transaction
        .query_one(
            "SELECT belief_id FROM engram.beliefs_current
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND subject_entity_id = $1
               AND predicate = 'owned_by'
               AND purpose_scope = ARRAY[$2::text]",
            &[&uuid(SUBJECT_ID), &PURPOSE],
        )
        .await
        .map_err(|_| CorrectionError::InvalidStoredState)?;
    transaction
        .commit()
        .await
        .map_err(|_| CorrectionError::Database)?;
    Ok(row.get(0))
}

fn demo_validator_results(
    evaluated_at: ExactTimestamp,
    claim_ids: &[&str],
) -> Result<Vec<BoundValidatorResult>, CorrectionError> {
    let mut results = Vec::with_capacity(claim_ids.len() * 4);
    for value in claim_ids {
        let claim_id = claim_id(value)?;
        for (kind, reason) in [
            (ValidatorKind::Schema, ReasonCode::ClaimSchemaValid),
            (ValidatorKind::Signature, ReasonCode::SourceSignatureValid),
            (
                ValidatorKind::SourceRegistration,
                ReasonCode::SourcePolicyMatchedLocalCandidate,
            ),
            (ValidatorKind::Expiry, ReasonCode::ClaimCurrent),
        ] {
            let result = ValidatorResult::new(kind, ValidatorVerdict::Support, [reason])
                .map_err(|_| CorrectionError::InvalidRequest)?;
            results.push(BoundValidatorResult::new(
                ValidationTarget::claim(claim_id),
                evaluated_at,
                result,
            ));
        }
    }
    Ok(results)
}

fn signed_correction_event() -> DemoResult<Vec<u8>> {
    let mut envelope = EventEnvelope::decode(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/golden_event.pb"
        ))
        .as_slice(),
    )?;
    let payload = CorrectMemoryRequest {
        context: Some(RequestContext {
            request_id: uuid("01920000-0000-7000-8000-000000000403")
                .into_bytes()
                .to_vec(),
            principal_id: uuid(ACTOR_ID).into_bytes().to_vec(),
            tenant_id: uuid(TENANT_ID).into_bytes().to_vec(),
            site_id: uuid(SITE_ID).into_bytes().to_vec(),
            purpose: PURPOSE.to_owned(),
            trace_id: envelope.trace_id.clone(),
            span_id: vec![0x22; 8],
            ..RequestContext::default()
        }),
        target_claim_ids: vec![uuid(TARGET_CLAIM_ID).into_bytes().to_vec()],
        target_belief_ids: vec![],
        correction: Some(CorrectionAssertion {
            subject_entity_id: uuid(SUBJECT_ID).into_bytes().to_vec(),
            predicate: "owned_by".to_owned(),
            corrected_value: Some(ScalarValue {
                value: Some(scalar_value::Value::EntityId(
                    uuid(BOB_ID).into_bytes().to_vec(),
                )),
            }),
        }),
        scope: Some(Scope {
            tenant_id: uuid(TENANT_ID).into_bytes().to_vec(),
            site_id: uuid(SITE_ID).into_bytes().to_vec(),
            purpose: PURPOSE.to_owned(),
            privacy_class: engram_core::proto::PrivacyClass::Personal as i32,
            ..Scope::default()
        }),
        valid_time: Some(TimeInterval {
            start: Some(Timestamp {
                seconds: 1_785_715_200,
                nanos: 0,
            }),
            end: None,
        }),
        evidence_refs: vec![],
        reason: "correct late ownership observation after direct inspection".to_owned(),
    };
    envelope.event_id = uuid(CORRECTION_EVENT_ID).into_bytes().to_vec();
    envelope.tenant_id = uuid(TENANT_ID).into_bytes().to_vec();
    envelope.site_id = uuid(SITE_ID).into_bytes().to_vec();
    envelope.source_actor_id = uuid(ACTOR_ID).into_bytes().to_vec();
    envelope.robot_id.clear();
    envelope.robot_boot_id.clear();
    envelope.source_sequence = None;
    CORRECTION_EVENT_TYPE.clone_into(&mut envelope.event_type);
    CORRECTION_SCHEMA_VERSION.clone_into(&mut envelope.schema_version);
    envelope.payload = Some(Any {
        type_url: CORRECTION_TYPE_URL.to_owned(),
        value: payload.encode_to_vec(),
    });
    envelope.causal_parent_ids.clear();
    envelope.evidence_refs.clear();
    envelope.privacy_class = engram_core::proto::PrivacyClass::Personal as i32;
    envelope.retention_class = engram_core::proto::RetentionClass::AuditRequired as i32;
    envelope.content_hash.clear();
    envelope.signature = None;
    let registrations = [correction_schema_registration()];
    let unsigned = decode_and_validate(&envelope.encode_to_vec(), &registrations)?;
    let signing_key = SigningKey::from_bytes(&RFC_8032_TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)?;
    Ok(
        sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity))?
            .wire()
            .to_vec(),
    )
}

fn signed_source_event() -> DemoResult<Vec<u8>> {
    let mut envelope = EventEnvelope::decode(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/golden_event.pb"
        ))
        .as_slice(),
    )?;
    envelope.event_id = uuid(SOURCE_EVENT_ID).into_bytes().to_vec();
    envelope.tenant_id = uuid(TENANT_ID).into_bytes().to_vec();
    envelope.site_id = uuid(SITE_ID).into_bytes().to_vec();
    envelope.source_actor_id = uuid(ACTOR_ID).into_bytes().to_vec();
    envelope.robot_id.clear();
    envelope.robot_boot_id.clear();
    envelope.source_sequence = None;
    OWNERSHIP_EVENT_TYPE.clone_into(&mut envelope.event_type);
    OWNERSHIP_SCHEMA_VERSION.clone_into(&mut envelope.schema_version);
    envelope.payload = Some(Any {
        type_url: OWNERSHIP_TYPE_URL.to_owned(),
        value: OWNERSHIP_PAYLOAD.to_vec(),
    });
    envelope.causal_parent_ids.clear();
    envelope.evidence_refs.clear();
    envelope.privacy_class = engram_core::proto::PrivacyClass::Personal as i32;
    envelope.retention_class = engram_core::proto::RetentionClass::AuditRequired as i32;
    envelope.content_hash.clear();
    envelope.signature = None;
    let registrations = [ownership_schema_registration()];
    let unsigned = decode_and_validate(&envelope.encode_to_vec(), &registrations)?;
    let signing_key = SigningKey::from_bytes(&RFC_8032_TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)?;
    Ok(
        sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity))?
            .wire()
            .to_vec(),
    )
}

fn ownership_schema_registration() -> EventSchemaRegistration<'static> {
    EventSchemaRegistration {
        event_type: OWNERSHIP_EVENT_TYPE,
        payload_type_url: OWNERSHIP_TYPE_URL,
        schema_version: OWNERSHIP_SCHEMA_VERSION,
        descriptor_sha256: [0x41; 32],
        validator_manifest_sha256: [0x42; 32],
        validator: validate_ownership_payload,
    }
}

fn validate_ownership_payload(
    payload: &[u8],
    _limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    if payload == OWNERSHIP_PAYLOAD {
        Ok(())
    } else {
        Err(PayloadValidationError::SchemaViolation(
            "ownership_demo_payload_invalid",
        ))
    }
}

fn demo_source_policy() -> DemoResult<SourceAdmissionPolicySnapshot> {
    let policy = format!(
        r#"{{"profile":"engram.event-source-admission/draft-m1-002-v1","status":"draft-candidate-not-approved","policy_epoch":1,"integrity_profile":"engram.event-integrity/draft-m1-002-v1","integrity_profile_sha256":"b69f10334dea3e9535108e45cce48ba57d35a1e9a0588039f05eb6ec374e066d","effective_at":{{"seconds":1800000000,"nanos":0}},"sources":[{{"tenant_id":"{}","site_id":"{}","source_actor_id":"{}","allowed_event_types":["{}","{}"],"keys":[{{"public_key":"d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a","not_before":{{"seconds":1700000000,"nanos":0}},"not_after":{{"seconds":1900000000,"nanos":0}},"lifecycle":"ACTIVE"}}]}}]}}"#,
        uuid(TENANT_ID).simple(),
        uuid(SITE_ID).simple(),
        uuid(ACTOR_ID).simple(),
        CORRECTION_EVENT_TYPE,
        OWNERSHIP_EVENT_TYPE,
    );
    Ok(SourceAdmissionPolicySnapshot::compile(
        policy.into_bytes().into_boxed_slice(),
    )?)
}

const fn correction_error_code(error: CorrectionError) -> &'static str {
    match error {
        CorrectionError::AuthorityUnavailable => "CORRECTION_AUTHORITY_UNAVAILABLE",
        CorrectionError::Unauthorized => "CORRECTION_UNAUTHORIZED",
        CorrectionError::InvalidEvent => "CORRECTION_EVENT_INVALID",
        CorrectionError::InvalidRequest => "CORRECTION_INVALID_REQUEST",
        CorrectionError::NotFound => "CORRECTION_TARGET_NOT_FOUND",
        CorrectionError::Conflict => "CORRECTION_CONFLICT",
        CorrectionError::Database => "CORRECTION_DATABASE_FAILED",
        _ => "CORRECTION_RESULT_INVALID",
    }
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("hard-coded demo UUID")
}

fn claim_id(value: &str) -> Result<engram_core::entity::ClaimId, CorrectionError> {
    engram_core::entity::ClaimId::from_bytes(uuid(value).into_bytes())
        .map_err(|_| CorrectionError::InvalidRequest)
}

fn edge_id(value: &str) -> Result<EdgeId, CorrectionError> {
    EdgeId::from_bytes(uuid(value).into_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn actor_id(value: &str) -> Result<ActorId, CorrectionError> {
    ActorId::from_bytes(uuid(value).into_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn entity_id(value: &str) -> Result<EntityId, CorrectionError> {
    EntityId::from_bytes(uuid(value).into_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn event_id(value: &str) -> Result<EventId, CorrectionError> {
    EventId::from_bytes(uuid(value).into_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn scope_id(value: &str) -> Result<ScopeId, CorrectionError> {
    ScopeId::from_bytes(uuid(value).into_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn site_id(value: &str) -> Result<SiteId, CorrectionError> {
    SiteId::from_bytes(uuid(value).into_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

fn scope_value(value: &str) -> Result<engram_core::entity::ScopeValue, CorrectionError> {
    engram_core::entity::ScopeValue::new(value).map_err(|_| CorrectionError::InvalidRequest)
}

fn exact_time(seconds: i64, nanos: u32) -> Result<ExactTimestamp, CorrectionError> {
    ExactTimestamp::new(seconds, nanos).map_err(|_| CorrectionError::InvalidRequest)
}

fn authority_id(value: &str) -> Result<AuthorityId, CorrectionError> {
    AuthorityId::from_bytes(uuid(value).into_bytes()).map_err(|_| CorrectionError::InvalidRequest)
}

#[cfg(test)]
mod tests {
    use engram_core::entity::ActorId;
    use engram_core::event::{correction_schema_registration, SchemaAdmission};
    use engram_hub::corrections::{CorrectionCandidate, CorrectionIds};
    use uuid::Uuid;

    use super::*;

    #[test]
    fn signed_event_matches_exact_demo_policy_and_correction() {
        let wire = signed_correction_event().expect("signed demo correction Event");
        let registrations = [correction_schema_registration()];
        let admission = SchemaAdmission::new(&registrations).expect("correction registry");
        let validated = admission.decode(&wire).expect("schema-valid correction");
        demo_source_policy()
            .expect("demo source policy")
            .evaluate(validated)
            .expect("signed correction matches the exact local policy");

        let actor = ActorId::from_bytes(uuid(ACTOR_ID).into_bytes()).expect("actor UUIDv7");
        let ids = CorrectionIds::new(
            claim_id(NEW_CLAIM_ID).expect("fixed Claim UUIDv7"),
            edge_id(CORRECTS_EDGE_ID),
            None,
        )
        .expect("fixed correction IDs");
        let candidate =
            CorrectionCandidate::decode(wire, actor, ids).expect("bound correction candidate");

        assert_eq!(
            Uuid::from_bytes(candidate.correction_event_id().into_bytes()),
            uuid(CORRECTION_EVENT_ID)
        );
        assert_eq!(
            Uuid::from_bytes(candidate.target_claim_id().into_bytes()),
            uuid(TARGET_CLAIM_ID)
        );
        assert_eq!(
            Uuid::from_bytes(candidate.corrected_owner().into_bytes()),
            uuid(BOB_ID)
        );
        assert_eq!(candidate.context().purpose(), "household");
    }

    #[test]
    fn signed_seed_event_matches_exact_demo_policy() {
        let wire = signed_source_event().expect("signed ownership source Event");
        let registrations = [ownership_schema_registration()];
        let admission = SchemaAdmission::new(&registrations).expect("ownership registry");
        let validated = admission
            .decode(&wire)
            .expect("schema-valid ownership Event");
        let matched = demo_source_policy()
            .expect("demo source policy")
            .evaluate(validated)
            .expect("signed ownership Event matches the exact local policy");

        assert_eq!(
            matched.event().event_id,
            uuid(SOURCE_EVENT_ID).into_bytes().to_vec()
        );
        assert_eq!(matched.event().event_type, OWNERSHIP_EVENT_TYPE);
    }

    #[tokio::test]
    async fn command_rejects_every_surface_except_the_fixed_demo_invocation() {
        assert_eq!(run(&[]).await, Err("INVALID_ARGUMENT"));
        assert_eq!(
            run(&[
                "--database-url-env".to_owned(),
                "OTHER_DATABASE_URL".to_owned(),
                "--json".to_owned(),
            ])
            .await,
            Err("INVALID_ARGUMENT")
        );
    }

    fn uuid(value: &str) -> Uuid {
        Uuid::parse_str(value).expect("fixed UUID")
    }

    fn edge_id(value: &str) -> engram_core::claim_edge::EdgeId {
        engram_core::claim_edge::EdgeId::from_bytes(uuid(value).into_bytes())
            .expect("fixed Edge UUIDv7")
    }
}
