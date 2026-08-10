use std::collections::BTreeSet;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use engram_compiler::{
    compile, BeliefStatus, CompileBudget, CompileRequest, CompilerError, ConsumerManifest,
    CurrentBelief, EvidenceCitation, MemoryActionability, MemoryBundle, MemoryConflict,
    MemoryEntity, MemoryUnknown, MemoryValue, TaskContext, ViewFormat,
};
use engram_query::{
    BoundValue, PrivacyClass, QueryCompiler, QueryPlan, QueryScope, StructuredMemoryQuery,
    TemporalQuery, TimestampMicros,
};
use serde::Deserialize;
use serde_json::Value;
use tokio_postgres::types::ToSql;
use tokio_postgres::{Row, Transaction};
use uuid::{Uuid, Variant};

use crate::ownership::{OwnershipStore, OwnershipStoreError};

const CONSUMER_ID: &str = "engram-http/owned-by-planner-v0";
const CONSUMER_VERSION: &str = "0";
const MAX_ITEMS: u32 = 100;
const MAX_TEXT_BYTES: usize = 65_536;
const PREDICATE: &str = "owned_by";

#[derive(Clone)]
pub(crate) struct MemoryStore {
    ownership: Arc<OwnershipStore>,
    principal_id: Uuid,
    on_behalf_of_id: Uuid,
    allowed_privacy_classes: Vec<PrivacyClass>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MemoryCompileError {
    InvalidRequest,
    Database,
    InvalidStoredState,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MemoryCompileBody {
    task_id: String,
    entity_hints: Vec<String>,
    predicates: Vec<String>,
    world_at: String,
    max_items: u32,
    max_text_bytes: usize,
    formats: Vec<RequestedFormat>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum RequestedFormat {
    Structured,
    PlannerText,
    BehaviorTreeBlackboard,
}

struct RetrievedBelief {
    belief: CurrentBelief,
    history_id: Uuid,
    history_recorded_at: DateTime<Utc>,
}

struct Lineage {
    history_id: Uuid,
    recorded_at: DateTime<Utc>,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    citations: Vec<EvidenceCitation>,
    snapshot: HistorySnapshot,
}

#[derive(Deserialize)]
struct HistorySnapshot {
    subject_entity_id: Uuid,
    status: String,
    selected_owner_entity_id: Option<Uuid>,
    alternative_owner_entity_ids: Vec<Uuid>,
    probability: f64,
    valid_from: String,
    valid_to: Option<String>,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    projection_version: String,
    adjudicator_version: String,
}

enum PgParameter {
    Uuid(Uuid),
    Text(String),
    UuidArray(Vec<Uuid>),
    TextArray(Vec<String>),
    Timestamp(DateTime<Utc>),
    Integer(i64),
}

impl MemoryStore {
    pub(crate) fn from_environment(
        ownership: Option<Arc<OwnershipStore>>,
    ) -> Result<Option<Self>, String> {
        let principal_id = std::env::var("ENGRAM_MEMORY_PRINCIPAL_ID").ok();
        let on_behalf_of_id = std::env::var("ENGRAM_MEMORY_ON_BEHALF_OF_ID").ok();
        let privacy = std::env::var("ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES").ok();
        let configured = [
            ("ENGRAM_MEMORY_PRINCIPAL_ID", principal_id.is_some()),
            ("ENGRAM_MEMORY_ON_BEHALF_OF_ID", on_behalf_of_id.is_some()),
            ("ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES", privacy.is_some()),
        ];
        if configured.iter().all(|(_, present)| !present) {
            return Ok(None);
        }
        let missing = configured
            .iter()
            .filter_map(|(name, present)| (!present).then_some(*name))
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            return Err(format!(
                "incomplete memory configuration; missing {}",
                missing.join(", ")
            ));
        }
        let ownership = ownership.ok_or_else(|| {
            "memory compilation requires the complete ownership database configuration".to_owned()
        })?;
        let (Some(principal_id), Some(on_behalf_of_id), Some(privacy)) =
            (principal_id, on_behalf_of_id, privacy)
        else {
            unreachable!("presence checked above");
        };
        Ok(Some(Self {
            ownership,
            principal_id: parse_trusted_uuid("ENGRAM_MEMORY_PRINCIPAL_ID", &principal_id)?,
            on_behalf_of_id: parse_trusted_uuid("ENGRAM_MEMORY_ON_BEHALF_OF_ID", &on_behalf_of_id)?,
            allowed_privacy_classes: parse_privacy_classes(&privacy)?,
        }))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "prototype query kept local until formal task"
    )]
    pub(crate) async fn compile(
        &self,
        body: MemoryCompileBody,
    ) -> Result<engram_compiler::CompiledMemory, MemoryCompileError> {
        let request = ValidatedRequest::new(body)?;
        let context = self.ownership.context();
        let scope = QueryScope {
            tenant_id: context.tenant_id,
            site_id: context.site_id,
            principal_id: self.principal_id,
            on_behalf_of_id: self.on_behalf_of_id,
            task_id: request.task_id,
            purpose: context.purpose.to_string(),
            consumer: CONSUMER_ID.to_owned(),
            allowed_privacy_classes: self.allowed_privacy_classes.clone(),
        };
        let query = StructuredMemoryQuery {
            scope: scope.clone(),
            entity_hints: request.entity_hints.clone(),
            predicates: request.predicates.clone(),
            temporal: TemporalQuery::Current {
                world_at: Some(timestamp_micros(request.world_at)),
            },
            include_disputed_claims: true,
            include_unresolved_identity: true,
            max_items: request.max_items,
        };
        let plan = QueryCompiler::new(MAX_ITEMS)
            .map_err(|_| MemoryCompileError::InvalidStoredState)?
            .compile(query)
            .map_err(|_| MemoryCompileError::InvalidRequest)?;
        if !plan.requires_preauthorized_scope() || plan.scope() != &scope {
            return Err(MemoryCompileError::InvalidStoredState);
        }

        let mut client = self.ownership.connect().await?;
        let transaction = client.transaction().await?;
        transaction
            .batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .await?;
        self.ownership.scope_transaction(&transaction).await?;
        let now: DateTime<Utc> = transaction
            .query_one("SELECT transaction_timestamp() AS now", &[])
            .await?
            .get("now");
        let rows = execute_plan(&transaction, &plan).await?;
        let mut retrieved = Vec::with_capacity(rows.len());
        for row in rows {
            retrieved.push(
                retrieve_belief(
                    &transaction,
                    &row,
                    request.task_id,
                    &scope.allowed_privacy_classes,
                )
                .await?,
            );
        }

        let entity_ids = referenced_entity_ids(&request.entity_hints, &retrieved);
        let entities = load_entities(&transaction, &entity_ids).await?;
        let visible_entity_ids = entities
            .iter()
            .map(|entity| entity.entity_id)
            .collect::<BTreeSet<_>>();
        if request
            .entity_hints
            .iter()
            .any(|entity_id| !visible_entity_ids.contains(entity_id))
        {
            return Err(MemoryCompileError::InvalidRequest);
        }
        for retrieved_belief in &retrieved {
            validate_belief_entities(&retrieved_belief.belief, &visible_entity_ids)?;
        }
        let keys = retrieved
            .iter()
            .map(|retrieved_belief| {
                (
                    retrieved_belief.belief.subject_entity_id,
                    retrieved_belief.belief.predicate.clone(),
                )
            })
            .collect::<BTreeSet<_>>();
        let unknowns = request
            .entity_hints
            .iter()
            .filter(|entity_id| visible_entity_ids.contains(entity_id))
            .flat_map(|entity_id| {
                request
                    .predicates
                    .iter()
                    .filter(|predicate| !keys.contains(&(*entity_id, (*predicate).clone())))
                    .map(|predicate| MemoryUnknown {
                        subject_entity_id: *entity_id,
                        predicate: predicate.clone(),
                        reason: "no current belief is available in the authorized scope".to_owned(),
                        recommended_verification: "INSPECT_OR_ASK_AUTHORIZED_PERSON".to_owned(),
                    })
            })
            .collect::<Vec<_>>();
        let conflicts = build_conflicts(&retrieved);
        let fingerprint = snapshot_fingerprint(&scope, &request, &entities, &retrieved, &unknowns);
        let query_id = deterministic_uuid(fingerprint.as_bytes());
        let latest_recorded_at = retrieved
            .iter()
            .map(|belief| belief.history_recorded_at)
            .max()
            .unwrap_or(now);
        let expires_at = latest_recorded_at
            .checked_add_signed(Duration::days(1))
            .ok_or(MemoryCompileError::InvalidStoredState)?;
        let beliefs = retrieved
            .into_iter()
            .map(|retrieved_belief| retrieved_belief.belief)
            .collect();
        let bundle = MemoryBundle {
            query_id,
            scope,
            snapshot_version: format!("pg-current/blake3:{fingerprint}"),
            expires_at: timestamp_micros(expires_at),
            entities,
            beliefs,
            conflicts,
            unknowns,
        };
        let compiler_request = CompileRequest {
            bundle,
            task: TaskContext {
                task_id: request.task_id,
                description: format!("Current owned_by memory for task {}", request.task_id),
                focus_entity_ids: request.entity_hints,
                required_predicates: request.predicates,
            },
            consumer: consumer_manifest(),
            budget: CompileBudget {
                max_items: usize::try_from(request.max_items)
                    .map_err(|_| MemoryCompileError::InvalidRequest)?,
                max_text_bytes: request.max_text_bytes,
            },
            now: timestamp_micros(now),
        };
        let compiled = compile(compiler_request).map_err(|error| map_compiler_error(&error))?;
        transaction.commit().await?;
        Ok(compiled)
    }
}

struct ValidatedRequest {
    task_id: Uuid,
    entity_hints: Vec<Uuid>,
    predicates: Vec<String>,
    world_at: DateTime<Utc>,
    max_items: u32,
    max_text_bytes: usize,
}

impl ValidatedRequest {
    fn new(body: MemoryCompileBody) -> Result<Self, MemoryCompileError> {
        if body.max_items == 0
            || body.max_items > MAX_ITEMS
            || body.max_text_bytes == 0
            || body.max_text_bytes > MAX_TEXT_BYTES
        {
            return Err(MemoryCompileError::InvalidRequest);
        }
        let formats = body.formats.into_iter().collect::<BTreeSet<_>>();
        if formats
            != BTreeSet::from([
                RequestedFormat::Structured,
                RequestedFormat::PlannerText,
                RequestedFormat::BehaviorTreeBlackboard,
            ])
        {
            return Err(MemoryCompileError::InvalidRequest);
        }
        let entity_hints = body
            .entity_hints
            .iter()
            .map(|value| parse_request_uuid(value))
            .collect::<Result<BTreeSet<_>, _>>()?
            .into_iter()
            .collect::<Vec<_>>();
        if entity_hints.is_empty() || entity_hints.len() > MAX_ITEMS as usize {
            return Err(MemoryCompileError::InvalidRequest);
        }
        let predicates = body
            .predicates
            .iter()
            .map(|predicate| predicate.trim().to_owned())
            .collect::<BTreeSet<_>>();
        if predicates != BTreeSet::from([PREDICATE.to_owned()]) {
            return Err(MemoryCompileError::InvalidRequest);
        }
        let world_at = DateTime::parse_from_rfc3339(&body.world_at)
            .map_err(|_| MemoryCompileError::InvalidRequest)?
            .with_timezone(&Utc);
        Ok(Self {
            task_id: parse_request_uuid(&body.task_id)?,
            entity_hints,
            predicates: predicates.into_iter().collect(),
            world_at,
            max_items: body.max_items,
            max_text_bytes: body.max_text_bytes,
        })
    }
}

async fn execute_plan(
    transaction: &Transaction<'_>,
    plan: &QueryPlan,
) -> Result<Vec<Row>, MemoryCompileError> {
    let parameters = plan
        .parameters()
        .iter()
        .map(|parameter| pg_parameter(parameter.value()))
        .collect::<Result<Vec<_>, _>>()?;
    if plan
        .parameters()
        .iter()
        .enumerate()
        .any(|(index, parameter)| parameter.position() != index + 1)
    {
        return Err(MemoryCompileError::InvalidStoredState);
    }
    let references = parameters.iter().map(pg_parameter_ref).collect::<Vec<_>>();
    transaction
        .query(plan.sql(), &references)
        .await
        .map_err(Into::into)
}

fn pg_parameter(value: &BoundValue) -> Result<PgParameter, MemoryCompileError> {
    Ok(match value {
        BoundValue::Uuid(value) => PgParameter::Uuid(*value),
        BoundValue::Text(value) => PgParameter::Text(value.clone()),
        BoundValue::UuidArray(value) => PgParameter::UuidArray(value.clone()),
        BoundValue::TextArray(value) => PgParameter::TextArray(value.clone()),
        BoundValue::TimestampMicros(value) => PgParameter::Timestamp(
            DateTime::from_timestamp_micros(*value).ok_or(MemoryCompileError::InvalidRequest)?,
        ),
        BoundValue::Integer(value) => PgParameter::Integer(*value),
    })
}

fn pg_parameter_ref(value: &PgParameter) -> &(dyn ToSql + Sync) {
    match value {
        PgParameter::Uuid(value) => value,
        PgParameter::Text(value) => value,
        PgParameter::UuidArray(value) => value,
        PgParameter::TextArray(value) => value,
        PgParameter::Timestamp(value) => value,
        PgParameter::Integer(value) => value,
    }
}

async fn retrieve_belief(
    transaction: &Transaction<'_>,
    row: &Row,
    task_id: Uuid,
    allowed_privacy_classes: &[PrivacyClass],
) -> Result<RetrievedBelief, MemoryCompileError> {
    let belief_id: Uuid = row.get("belief_id");
    let subject_entity_id: Uuid = row.get("subject_entity_id");
    let predicate: String = row.get("predicate");
    let status_text: String = row.get("status");
    let status = parse_status(&status_text)?;
    let valid_from: DateTime<Utc> = row.get("valid_from");
    let lineage = load_lineage(
        transaction,
        belief_id,
        &status_text,
        valid_from,
        task_id,
        allowed_privacy_classes,
    )
    .await?;
    let alternatives = parse_entity_values(&row.get("alternative_values"))?;
    let selected = parse_optional_entity_value(row.get("selected_value"))?;
    let probability: f64 = row.get("probability");
    let probability_ppm = probability_ppm(probability)?;
    let valid_to: Option<DateTime<Utc>> = row.get("valid_to");
    let projection_version: String = row.get("projection_version");
    let adjudicator_version: String = row.get("adjudicator_version");
    validate_snapshot(
        &lineage.snapshot,
        subject_entity_id,
        &status_text,
        selected.as_ref(),
        &alternatives,
        probability,
        valid_from,
        valid_to,
        &projection_version,
        &adjudicator_version,
    )?;
    let disputed_fallback = status == BeliefStatus::Disputed && selected.is_none();
    let selected_value = match (status, selected) {
        (BeliefStatus::Unknown, None) => None,
        (BeliefStatus::Unknown, Some(_)) => return Err(MemoryCompileError::InvalidStoredState),
        (BeliefStatus::Disputed, None) => alternatives.first().cloned(),
        (_, Some(value)) => Some(value),
        _ => return Err(MemoryCompileError::InvalidStoredState),
    };
    let mut output_alternatives = alternatives;
    if disputed_fallback && !output_alternatives.is_empty() {
        output_alternatives.remove(0);
    }
    let memory_actionable = matches!(
        status,
        BeliefStatus::Provisional | BeliefStatus::Corroborated
    );
    let actionability = if memory_actionable {
        MemoryActionability {
            memory_actionable: true,
            reason: "current ownership belief is eligible for bounded memory use".to_owned(),
            recommended_verification: String::new(),
        }
    } else {
        MemoryActionability {
            memory_actionable: false,
            reason: format!("{status_text} ownership is not memory-actionable"),
            recommended_verification: "INSPECT_OR_ASK_AUTHORIZED_PERSON".to_owned(),
        }
    };
    Ok(RetrievedBelief {
        belief: CurrentBelief {
            belief_id,
            subject_entity_id,
            predicate,
            selected_value,
            alternative_values: output_alternatives,
            probability_ppm,
            status,
            actionability,
            supporting_claim_ids: lineage.supporting_claim_ids,
            contradicting_claim_ids: lineage.contradicting_claim_ids,
            citations: lineage.citations,
            projection_version,
            adjudicator_version,
            decision_critical: true,
        },
        history_id: lineage.history_id,
        history_recorded_at: lineage.recorded_at,
    })
}

#[expect(
    clippy::too_many_lines,
    reason = "prototype query kept local until formal task"
)]
async fn load_lineage(
    transaction: &Transaction<'_>,
    belief_id: Uuid,
    status: &str,
    valid_from: DateTime<Utc>,
    task_id: Uuid,
    allowed_privacy_classes: &[PrivacyClass],
) -> Result<Lineage, MemoryCompileError> {
    let history = transaction
        .query_opt(
            "SELECT belief_history_id, recorded_at, snapshot
             FROM engram.belief_history
             WHERE tenant_id = current_setting('engram.tenant_id')::uuid
               AND site_id = current_setting('engram.site_id')::uuid
               AND belief_id = $1
               AND recorded_at = (
                   SELECT max(recorded_at)
                   FROM engram.belief_history
                   WHERE tenant_id = current_setting('engram.tenant_id')::uuid
                     AND site_id = current_setting('engram.site_id')::uuid
                     AND belief_id = $1
               )
               AND snapshot ->> 'status' = $2
               AND (snapshot ->> 'valid_from')::timestamptz = $3
             ORDER BY (snapshot ->> 'ordinal')::bigint DESC, belief_history_id DESC
             LIMIT 1",
            &[&belief_id, &status, &valid_from],
        )
        .await?
        .ok_or(MemoryCompileError::InvalidStoredState)?;
    let history_id: Uuid = history.get("belief_history_id");
    let recorded_at: DateTime<Utc> = history.get("recorded_at");
    let snapshot = serde_json::from_value::<HistorySnapshot>(history.get("snapshot"))
        .map_err(|_| MemoryCompileError::InvalidStoredState)?;
    let rows = transaction
        .query(
            "SELECT
                 lineage.claim_id,
                 lineage.relationship::text AS relationship,
                 claim.privacy_class::text AS claim_privacy_class,
                 evidence.evidence_id,
                 evidence.uri,
                 evidence.privacy_class::text AS evidence_privacy_class
             FROM engram.belief_history_claims AS lineage
             JOIN engram.claims AS claim
               ON claim.tenant_id = lineage.tenant_id
              AND claim.site_id = lineage.site_id
              AND claim.claim_id = lineage.claim_id
             LEFT JOIN engram.event_evidence_segments AS event_segment
               ON event_segment.tenant_id = claim.tenant_id
              AND event_segment.site_id = claim.site_id
              AND event_segment.event_id = claim.source_event_id
             LEFT JOIN engram.evidence_segments AS segment
               ON segment.tenant_id = event_segment.tenant_id
              AND segment.site_id = event_segment.site_id
              AND segment.evidence_segment_id = event_segment.evidence_segment_id
             LEFT JOIN engram.evidence_objects AS evidence
               ON evidence.tenant_id = segment.tenant_id
              AND evidence.site_id = segment.site_id
              AND evidence.evidence_id = segment.evidence_id
             WHERE lineage.tenant_id = current_setting('engram.tenant_id')::uuid
               AND lineage.site_id = current_setting('engram.site_id')::uuid
               AND lineage.belief_history_id = $1
               AND (claim.task_scope_id IS NULL OR claim.task_scope_id = $2)
             ORDER BY lineage.relationship, lineage.claim_id, evidence.evidence_id",
            &[&history_id, &task_id],
        )
        .await?;
    let mut supporting = BTreeSet::new();
    let mut contradicting = BTreeSet::new();
    let mut citations = BTreeSet::new();
    for row in rows {
        let claim_id: Uuid = row.get("claim_id");
        let claim_privacy = parse_privacy_name(row.get("claim_privacy_class"))?;
        if !allowed_privacy_classes.contains(&claim_privacy) {
            return Err(MemoryCompileError::InvalidStoredState);
        }
        match row.get::<_, &str>("relationship") {
            "SUPPORTS" => {
                supporting.insert(claim_id);
            }
            "CONTRADICTS" => {
                contradicting.insert(claim_id);
            }
            _ => return Err(MemoryCompileError::InvalidStoredState),
        }
        if let (Some(evidence_id), Some(source)) = (
            row.get::<_, Option<Uuid>>("evidence_id"),
            row.get::<_, Option<String>>("uri"),
        ) {
            let evidence_privacy = parse_privacy_name(
                row.get::<_, Option<&str>>("evidence_privacy_class")
                    .ok_or(MemoryCompileError::InvalidStoredState)?,
            )?;
            if !allowed_privacy_classes.contains(&evidence_privacy) {
                return Err(MemoryCompileError::InvalidStoredState);
            }
            citations.insert(EvidenceCitation {
                claim_id,
                evidence_id,
                source,
            });
        }
    }
    let supporting_claim_ids = supporting.into_iter().collect::<Vec<_>>();
    let contradicting_claim_ids = contradicting.into_iter().collect::<Vec<_>>();
    let mut snapshot_supporting = snapshot.supporting_claim_ids.clone();
    let mut snapshot_contradicting = snapshot.contradicting_claim_ids.clone();
    snapshot_supporting.sort_unstable();
    snapshot_supporting.dedup();
    snapshot_contradicting.sort_unstable();
    snapshot_contradicting.dedup();
    if snapshot_supporting != supporting_claim_ids
        || snapshot_contradicting != contradicting_claim_ids
    {
        return Err(MemoryCompileError::InvalidStoredState);
    }
    Ok(Lineage {
        history_id,
        recorded_at,
        supporting_claim_ids,
        contradicting_claim_ids,
        citations: citations.into_iter().collect(),
        snapshot,
    })
}

#[allow(clippy::too_many_arguments)]
fn validate_snapshot(
    snapshot: &HistorySnapshot,
    subject_entity_id: Uuid,
    status: &str,
    selected: Option<&MemoryValue>,
    alternatives: &[MemoryValue],
    probability: f64,
    valid_from: DateTime<Utc>,
    valid_to: Option<DateTime<Utc>>,
    projection_version: &str,
    adjudicator_version: &str,
) -> Result<(), MemoryCompileError> {
    let snapshot_valid_from = DateTime::parse_from_rfc3339(&snapshot.valid_from)
        .map_err(|_| MemoryCompileError::InvalidStoredState)?
        .with_timezone(&Utc);
    let snapshot_valid_to = snapshot
        .valid_to
        .as_deref()
        .map(DateTime::parse_from_rfc3339)
        .transpose()
        .map_err(|_| MemoryCompileError::InvalidStoredState)?
        .map(|value| value.with_timezone(&Utc));
    let selected_entity_id = selected.and_then(memory_entity_id);
    if selected.is_some() && selected_entity_id.is_none() {
        return Err(MemoryCompileError::InvalidStoredState);
    }
    let alternative_entity_ids = alternatives
        .iter()
        .map(memory_entity_id)
        .collect::<Option<Vec<_>>>()
        .ok_or(MemoryCompileError::InvalidStoredState)?;
    if snapshot.subject_entity_id != subject_entity_id
        || snapshot.status != status
        || snapshot.selected_owner_entity_id != selected_entity_id
        || snapshot.alternative_owner_entity_ids != alternative_entity_ids
        || snapshot.probability.to_bits() != probability.to_bits()
        || snapshot_valid_from != valid_from
        || snapshot_valid_to != valid_to
        || snapshot.projection_version != projection_version
        || snapshot.adjudicator_version != adjudicator_version
    {
        return Err(MemoryCompileError::InvalidStoredState);
    }
    Ok(())
}

const fn memory_entity_id(value: &MemoryValue) -> Option<Uuid> {
    match value {
        MemoryValue::Entity(entity_id) => Some(*entity_id),
        MemoryValue::Text(_) | MemoryValue::Integer(_) | MemoryValue::Boolean(_) => None,
    }
}

fn referenced_entity_ids(hints: &[Uuid], retrieved: &[RetrievedBelief]) -> Vec<Uuid> {
    hints
        .iter()
        .copied()
        .chain(retrieved.iter().flat_map(|retrieved_belief| {
            let belief = &retrieved_belief.belief;
            std::iter::once(belief.subject_entity_id).chain(
                belief
                    .selected_value
                    .iter()
                    .chain(&belief.alternative_values)
                    .filter_map(|value| match value {
                        MemoryValue::Entity(entity_id) => Some(*entity_id),
                        _ => None,
                    }),
            )
        }))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

async fn load_entities(
    transaction: &Transaction<'_>,
    entity_ids: &[Uuid],
) -> Result<Vec<MemoryEntity>, MemoryCompileError> {
    Ok(transaction
        .query(
            "SELECT
                 entity_id,
                 entity_type,
                 COALESCE(NULLIF(btrim(display_name), ''), NULLIF(btrim(canonical_name), ''), entity_id::text) AS display_name
             FROM engram.entities
             WHERE tenant_id = current_setting('engram.tenant_id')::uuid
               AND site_id = current_setting('engram.site_id')::uuid
               AND entity_id = ANY ($1::uuid[])
             ORDER BY entity_id",
            &[&entity_ids],
        )
        .await?
        .into_iter()
        .map(|row| MemoryEntity {
            entity_id: row.get("entity_id"),
            entity_type: row.get("entity_type"),
            display_name: row.get("display_name"),
        })
        .collect())
}

fn validate_belief_entities(
    belief: &CurrentBelief,
    visible_entity_ids: &BTreeSet<Uuid>,
) -> Result<(), MemoryCompileError> {
    if !visible_entity_ids.contains(&belief.subject_entity_id)
        || belief
            .selected_value
            .iter()
            .chain(&belief.alternative_values)
            .any(|value| match value {
                MemoryValue::Entity(entity_id) => !visible_entity_ids.contains(entity_id),
                _ => false,
            })
    {
        return Err(MemoryCompileError::InvalidStoredState);
    }
    Ok(())
}

fn build_conflicts(retrieved: &[RetrievedBelief]) -> Vec<MemoryConflict> {
    retrieved
        .iter()
        .filter(|retrieved_belief| retrieved_belief.belief.status == BeliefStatus::Disputed)
        .map(|retrieved_belief| {
            let belief = &retrieved_belief.belief;
            let mut claim_ids = belief
                .supporting_claim_ids
                .iter()
                .chain(&belief.contradicting_claim_ids)
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            claim_ids.sort_unstable();
            MemoryConflict {
                conflict_id: deterministic_uuid(
                    format!(
                        "conflict:{}:{}",
                        belief.belief_id, retrieved_belief.history_id
                    )
                    .as_bytes(),
                ),
                belief_ids: vec![belief.belief_id],
                claim_ids,
                summary: format!(
                    "conflicting current {} claims for {}",
                    belief.predicate, belief.subject_entity_id
                ),
                recommended_verification: "INSPECT_OR_ASK_AUTHORIZED_PERSON".to_owned(),
            }
        })
        .collect()
}

fn snapshot_fingerprint(
    scope: &QueryScope,
    request: &ValidatedRequest,
    entities: &[MemoryEntity],
    beliefs: &[RetrievedBelief],
    unknowns: &[MemoryUnknown],
) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    for id in [
        scope.tenant_id,
        scope.site_id,
        scope.principal_id,
        scope.on_behalf_of_id,
        scope.task_id,
    ] {
        hasher.update(id.as_bytes());
    }
    hasher.update(scope.purpose.as_bytes());
    hasher.update(scope.consumer.as_bytes());
    for privacy_class in &scope.allowed_privacy_classes {
        hasher.update(&[privacy_code(*privacy_class)]);
    }
    hasher.update(&request.max_items.to_be_bytes());
    hasher.update(&request.max_text_bytes.to_be_bytes());
    hasher.update(&request.world_at.timestamp_micros().to_be_bytes());
    for entity_id in &request.entity_hints {
        hasher.update(entity_id.as_bytes());
    }
    for predicate in &request.predicates {
        hasher.update(predicate.as_bytes());
    }
    for entity in entities {
        hasher.update(entity.entity_id.as_bytes());
        hasher.update(entity.entity_type.as_bytes());
        hasher.update(entity.display_name.as_bytes());
    }
    for retrieved_belief in beliefs {
        let belief = &retrieved_belief.belief;
        hasher.update(belief.belief_id.as_bytes());
        hasher.update(belief.subject_entity_id.as_bytes());
        hasher.update(belief.predicate.as_bytes());
        hasher.update(&[status_code(belief.status)]);
        hasher.update(&belief.probability_ppm.to_be_bytes());
        hasher.update(belief.projection_version.as_bytes());
        hasher.update(belief.adjudicator_version.as_bytes());
        hasher.update(&[u8::from(belief.decision_critical)]);
        if let Some(value) = &belief.selected_value {
            hash_memory_value(&mut hasher, value);
        }
        for value in &belief.alternative_values {
            hash_memory_value(&mut hasher, value);
        }
        hasher.update(retrieved_belief.history_id.as_bytes());
        hasher.update(
            &retrieved_belief
                .history_recorded_at
                .timestamp_micros()
                .to_be_bytes(),
        );
        for claim_id in retrieved_belief
            .belief
            .supporting_claim_ids
            .iter()
            .chain(&retrieved_belief.belief.contradicting_claim_ids)
        {
            hasher.update(claim_id.as_bytes());
        }
        for citation in &retrieved_belief.belief.citations {
            hasher.update(citation.claim_id.as_bytes());
            hasher.update(citation.evidence_id.as_bytes());
            hasher.update(citation.source.as_bytes());
        }
    }
    for unknown in unknowns {
        hasher.update(unknown.subject_entity_id.as_bytes());
        hasher.update(unknown.predicate.as_bytes());
    }
    hasher.finalize()
}

const fn privacy_code(value: PrivacyClass) -> u8 {
    match value {
        PrivacyClass::Public => 0,
        PrivacyClass::SiteInternal => 1,
        PrivacyClass::Personal => 2,
        PrivacyClass::SensitivePersonal => 3,
        PrivacyClass::RestrictedOperational => 4,
        PrivacyClass::SafetyCritical => 5,
    }
}

const fn status_code(value: BeliefStatus) -> u8 {
    match value {
        BeliefStatus::Unknown => 0,
        BeliefStatus::Provisional => 1,
        BeliefStatus::Corroborated => 2,
        BeliefStatus::Disputed => 3,
        BeliefStatus::Stale => 4,
        BeliefStatus::Superseded => 5,
        BeliefStatus::Redacted => 6,
    }
}

fn hash_memory_value(hasher: &mut blake3::Hasher, value: &MemoryValue) {
    match value {
        MemoryValue::Entity(entity_id) => {
            hasher.update(&[0]);
            hasher.update(entity_id.as_bytes());
        }
        MemoryValue::Text(value) => {
            hasher.update(&[1]);
            hasher.update(value.as_bytes());
        }
        MemoryValue::Integer(value) => {
            hasher.update(&[2]);
            hasher.update(&value.to_be_bytes());
        }
        MemoryValue::Boolean(value) => {
            hasher.update(&[3, u8::from(*value)]);
        }
    }
}

fn consumer_manifest() -> ConsumerManifest {
    let manifest_hash = blake3::hash(
        b"engram-http/owned-by-planner-v0|structured|planner-text|behavior-tree-blackboard|100|65536",
    )
    .to_hex()
    .to_string();
    ConsumerManifest {
        consumer_id: CONSUMER_ID.to_owned(),
        version: CONSUMER_VERSION.to_owned(),
        manifest_hash,
        accepted_formats: vec![
            ViewFormat::Structured,
            ViewFormat::PlannerText,
            ViewFormat::BehaviorTreeBlackboard,
        ],
        allowed_predicates: vec![PREDICATE.to_owned()],
        max_items: MAX_ITEMS as usize,
        max_text_bytes: MAX_TEXT_BYTES,
        supports_uncertainty: true,
        supports_citations: true,
        requires_current_authority: true,
    }
}

fn map_compiler_error(error: &CompilerError) -> MemoryCompileError {
    match error {
        CompilerError::InvalidBudget
        | CompilerError::BudgetCannotPreserveRequired { .. }
        | CompilerError::TextBudgetCannotPreserveRequired { .. } => {
            MemoryCompileError::InvalidRequest
        }
        _ => MemoryCompileError::InvalidStoredState,
    }
}

fn parse_status(value: &str) -> Result<BeliefStatus, MemoryCompileError> {
    match value {
        "UNKNOWN" => Ok(BeliefStatus::Unknown),
        "PROVISIONAL" => Ok(BeliefStatus::Provisional),
        "CORROBORATED" => Ok(BeliefStatus::Corroborated),
        "DISPUTED" => Ok(BeliefStatus::Disputed),
        "STALE" => Ok(BeliefStatus::Stale),
        "SUPERSEDED" => Ok(BeliefStatus::Superseded),
        "REDACTED" => Ok(BeliefStatus::Redacted),
        _ => Err(MemoryCompileError::InvalidStoredState),
    }
}

fn parse_optional_entity_value(
    value: Option<Value>,
) -> Result<Option<MemoryValue>, MemoryCompileError> {
    value.map(|value| parse_entity_value(&value)).transpose()
}

fn parse_entity_values(value: &Value) -> Result<Vec<MemoryValue>, MemoryCompileError> {
    value
        .as_array()
        .ok_or(MemoryCompileError::InvalidStoredState)?
        .iter()
        .map(parse_entity_value)
        .collect()
}

fn parse_entity_value(value: &Value) -> Result<MemoryValue, MemoryCompileError> {
    value
        .get("entity_id")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(MemoryValue::Entity)
        .ok_or(MemoryCompileError::InvalidStoredState)
}

fn parse_trusted_uuid(name: &str, value: &str) -> Result<Uuid, String> {
    let parsed =
        Uuid::parse_str(value).map_err(|_| format!("{name} must be an RFC 9562 UUIDv7"))?;
    if parsed.get_version_num() != 7 || parsed.get_variant() != Variant::RFC4122 {
        return Err(format!("{name} must be an RFC 9562 UUIDv7"));
    }
    Ok(parsed)
}

fn parse_request_uuid(value: &str) -> Result<Uuid, MemoryCompileError> {
    let parsed = Uuid::parse_str(value).map_err(|_| MemoryCompileError::InvalidRequest)?;
    if value.len() != 36
        || ![8, 13, 18, 23]
            .iter()
            .all(|index| value.as_bytes().get(*index) == Some(&b'-'))
        || parsed.get_version_num() != 7
        || parsed.get_variant() != Variant::RFC4122
    {
        return Err(MemoryCompileError::InvalidRequest);
    }
    Ok(parsed)
}

fn parse_privacy_classes(value: &str) -> Result<Vec<PrivacyClass>, String> {
    let classes = value
        .split(',')
        .map(str::trim)
        .map(|value| match value {
            "PUBLIC" => Ok(PrivacyClass::Public),
            "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
            "PERSONAL" => Ok(PrivacyClass::Personal),
            "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
            "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
            "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
            _ => Err(format!(
                "ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES contains invalid class {value:?}"
            )),
        })
        .collect::<Result<BTreeSet<_>, _>>()?
        .into_iter()
        .collect::<Vec<_>>();
    if classes.is_empty() {
        return Err("ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES must not be empty".to_owned());
    }
    Ok(classes)
}

fn parse_privacy_name(value: &str) -> Result<PrivacyClass, MemoryCompileError> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err(MemoryCompileError::InvalidStoredState),
    }
}

fn timestamp_micros(value: DateTime<Utc>) -> TimestampMicros {
    TimestampMicros::new(value.timestamp_micros())
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the finite 0..=1 check proves the rounded result is within 0..=1_000_000"
)]
fn probability_ppm(probability: f64) -> Result<u32, MemoryCompileError> {
    if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
        return Err(MemoryCompileError::InvalidStoredState);
    }
    Ok((probability * 1_000_000.0).round() as u32)
}

fn deterministic_uuid(seed: &[u8]) -> Uuid {
    let digest = blake3::hash(seed);
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest.as_bytes()[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x70;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

impl From<tokio_postgres::Error> for MemoryCompileError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

impl From<OwnershipStoreError> for MemoryCompileError {
    fn from(error: OwnershipStoreError) -> Self {
        if error.retryable() {
            Self::Database
        } else {
            Self::InvalidStoredState
        }
    }
}
