use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use chrono::{DateTime, SecondsFormat, Utc};
use engram_state::{
    project_ownership, ClaimId, EntityId, OwnershipBeliefSnapshot, OwnershipBeliefStatus,
    OwnershipClaim, OwnershipProjectionRequest, OwnershipTransfer, OwnershipValidationReason,
    RecordedTime, ValidTime, ValidatorVerdict, WorldTime,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_postgres::{Client, NoTls, Row, Transaction};
use uuid::Uuid;

const PREDICATE: &str = "owned_by";
const PROBABILITY_RULE: &str =
    "max initial_confidence among current supporting claims; 0.0 for UNKNOWN or DISPUTED";

#[derive(Clone)]
pub(crate) struct OwnershipStore {
    database_url: Arc<str>,
    context: DatabaseContext,
}

#[derive(Clone)]
pub(crate) struct DatabaseContext {
    pub(crate) tenant_id: Uuid,
    pub(crate) site_id: Uuid,
    pub(crate) actor_id: Uuid,
    pub(crate) purpose: Arc<str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OwnershipStoreError {
    Database,
    InvalidStoredState,
    Projection,
}

impl OwnershipStoreError {
    pub(crate) const fn retryable(self) -> bool {
        matches!(self, Self::Database)
    }
}

impl fmt::Display for OwnershipStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database => formatter.write_str("ownership database operation failed"),
            Self::InvalidStoredState => formatter.write_str("stored ownership state is invalid"),
            Self::Projection => formatter.write_str("ownership projection failed"),
        }
    }
}

impl Error for OwnershipStoreError {}

impl From<tokio_postgres::Error> for OwnershipStoreError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

impl OwnershipStore {
    pub(crate) fn matches_database(&self, database: &str) -> bool {
        self.database_url.as_ref() == database
    }

    #[cfg(test)]
    pub(crate) fn test_candidate(
        database_url: &str,
        tenant_id: Uuid,
        site_id: Uuid,
        actor_id: Uuid,
        purpose: &str,
    ) -> Self {
        Self {
            database_url: Arc::from(database_url),
            context: DatabaseContext {
                tenant_id,
                site_id,
                actor_id,
                purpose: Arc::from(purpose),
            },
        }
    }

    pub(crate) fn from_environment() -> Result<Option<Self>, String> {
        let database_url = std::env::var("ENGRAM_DATABASE_URL").ok();
        let tenant_id = std::env::var("ENGRAM_TENANT_ID").ok();
        let site_id = std::env::var("ENGRAM_SITE_ID").ok();
        let actor_id = std::env::var("ENGRAM_ACTOR_ID").ok();
        let purpose = std::env::var("ENGRAM_PURPOSE").ok();
        let configured = [
            ("ENGRAM_DATABASE_URL", database_url.is_some()),
            ("ENGRAM_TENANT_ID", tenant_id.is_some()),
            ("ENGRAM_SITE_ID", site_id.is_some()),
            ("ENGRAM_ACTOR_ID", actor_id.is_some()),
            ("ENGRAM_PURPOSE", purpose.is_some()),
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
                "incomplete ownership configuration; missing {}",
                missing.join(", ")
            ));
        }
        let (Some(database_url), Some(tenant_id), Some(site_id), Some(actor_id), Some(purpose)) =
            (database_url, tenant_id, site_id, actor_id, purpose)
        else {
            unreachable!("presence checked above");
        };
        if database_url.is_empty() {
            return Err("ENGRAM_DATABASE_URL must not be empty".to_owned());
        }
        if purpose.trim().is_empty() {
            return Err("ENGRAM_PURPOSE must not be empty".to_owned());
        }
        Ok(Some(Self {
            database_url: Arc::from(database_url),
            context: DatabaseContext {
                tenant_id: parse_context_uuid("ENGRAM_TENANT_ID", &tenant_id)?,
                site_id: parse_context_uuid("ENGRAM_SITE_ID", &site_id)?,
                actor_id: parse_context_uuid("ENGRAM_ACTOR_ID", &actor_id)?,
                purpose: Arc::from(purpose),
            },
        }))
    }

    pub(crate) async fn project(
        &self,
        subject_entity_id: Uuid,
        world_at: DateTime<Utc>,
    ) -> Result<Option<OwnershipTrace>, OwnershipStoreError> {
        let mut client = self.connect().await?;
        let transaction = client.transaction().await?;
        self.scope_transaction(&transaction).await?;

        let Some(subject) = self.load_subject(&transaction, subject_entity_id).await? else {
            return Ok(None);
        };
        let claims = self.load_claims(&transaction, subject_entity_id).await?;
        let transfers = self.load_transfers(&transaction, subject_entity_id).await?;
        let world_nanos = world_at
            .timestamp_nanos_opt()
            .ok_or(OwnershipStoreError::InvalidStoredState)?;
        let projection = project_ownership(OwnershipProjectionRequest::new(
            EntityId::from_bytes(*subject_entity_id.as_bytes()),
            WorldTime::from_unix_nanos(world_nanos),
            claims
                .iter()
                .map(ClaimRecord::projector_claim)
                .collect::<Result<Vec<_>, _>>()?,
            transfers,
        ))
        .map_err(|_| OwnershipStoreError::Projection)?;

        let receipts = claim_receipts(&projection.history, &projection.validations);
        let history = stored_history(&projection.current, &projection.history, &claims, &receipts)?;
        let material = material_belief(&projection.current, &claims)?;
        let existing = self.load_current(&transaction, subject_entity_id).await?;

        if existing
            .as_ref()
            .is_some_and(|stored| stored.material == material && stored.history == history)
        {
            let existing = existing.expect("checked as present");
            let trace = build_trace(
                "UNCHANGED",
                &subject,
                existing.belief_id,
                &existing.computed_at,
                &existing.material,
                &existing.history,
                &claims,
            )?;
            transaction.commit().await?;
            return Ok(Some(trace));
        }

        let computed_at: DateTime<Utc> = transaction
            .query_one("SELECT clock_timestamp() AS computed_at", &[])
            .await?
            .get("computed_at");
        let belief_id = match &existing {
            Some(stored) => stored.belief_id,
            None => transaction
                .query_one("SELECT uuidv7() AS belief_id", &[])
                .await?
                .get("belief_id"),
        };
        self.persist(
            &transaction,
            belief_id,
            subject_entity_id,
            existing.is_some(),
            computed_at,
            &material,
            &history,
        )
        .await?;
        let computed_at_text = format_time(computed_at);
        let trace = build_trace(
            "PROJECTED",
            &subject,
            belief_id,
            &computed_at_text,
            &material,
            &history,
            &claims,
        )?;
        transaction.commit().await?;
        Ok(Some(trace))
    }

    pub(crate) async fn get(
        &self,
        subject_entity_id: Uuid,
    ) -> Result<Option<OwnershipTrace>, OwnershipStoreError> {
        let mut client = self.connect().await?;
        let transaction = client.transaction().await?;
        self.scope_transaction(&transaction).await?;
        let Some(subject) = self.load_subject(&transaction, subject_entity_id).await? else {
            return Ok(None);
        };
        let Some(current) = self.load_current(&transaction, subject_entity_id).await? else {
            return Ok(None);
        };
        let claims = self.load_claims(&transaction, subject_entity_id).await?;
        let trace = build_trace(
            "CURRENT",
            &subject,
            current.belief_id,
            &current.computed_at,
            &current.material,
            &current.history,
            &claims,
        )?;
        transaction.commit().await?;
        Ok(Some(trace))
    }

    pub(crate) async fn connect(&self) -> Result<Client, OwnershipStoreError> {
        let (client, connection) = tokio_postgres::connect(&self.database_url, NoTls).await?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(client)
    }

    pub(crate) fn database_url(&self) -> &str {
        &self.database_url
    }

    pub(crate) const fn context(&self) -> &DatabaseContext {
        &self.context
    }

    pub(crate) async fn scope_transaction(
        &self,
        transaction: &Transaction<'_>,
    ) -> Result<(), OwnershipStoreError> {
        transaction
            .batch_execute("SET LOCAL ROLE engram_app")
            .await?;
        transaction
            .query_one(
                "SELECT
                    set_config('engram.tenant_id', $1, true),
                    set_config('engram.site_id', $2, true),
                    set_config('engram.actor_id', $3, true),
                    set_config('engram.purpose', $4, true)",
                &[
                    &self.context.tenant_id.to_string(),
                    &self.context.site_id.to_string(),
                    &self.context.actor_id.to_string(),
                    &self.context.purpose.as_ref(),
                ],
            )
            .await?;
        Ok(())
    }

    async fn load_subject(
        &self,
        transaction: &Transaction<'_>,
        subject_entity_id: Uuid,
    ) -> Result<Option<EntityRecord>, OwnershipStoreError> {
        Ok(transaction
            .query_opt(
                "SELECT entity_id, display_name, status::text AS status
             FROM engram.entities
             WHERE tenant_id = $1 AND site_id = $2 AND entity_id = $3
             FOR UPDATE",
                &[
                    &self.context.tenant_id,
                    &self.context.site_id,
                    &subject_entity_id,
                ],
            )
            .await?
            .as_ref()
            .map(EntityRecord::from_row))
    }

    async fn load_claims(
        &self,
        transaction: &Transaction<'_>,
        subject_entity_id: Uuid,
    ) -> Result<Vec<ClaimRecord>, OwnershipStoreError> {
        transaction
            .query(
                "SELECT
                    claim.claim_id,
                    claim.subject_entity_id,
                    claim.object_entity_id AS owner_entity_id,
                    lower(claim.valid_time) AS valid_from,
                    upper(claim.valid_time) AS valid_to,
                    claim.recorded_at,
                    claim.source_event_id,
                    claim.initial_confidence,
                    claim.privacy_class::text AS privacy_class,
                    owner.entity_id IS NOT NULL AS owner_visible,
                    owner.display_name AS owner_display_name
                 FROM engram.claims AS claim
                 LEFT JOIN engram.entities AS owner
                   ON owner.tenant_id = claim.tenant_id
                  AND owner.site_id = claim.site_id
                  AND owner.entity_id = claim.object_entity_id
                 WHERE claim.tenant_id = $1
                   AND claim.site_id = $2
                   AND claim.subject_entity_id = $3
                   AND claim.predicate = 'owned_by'
                   AND claim.object_entity_id IS NOT NULL
                 ORDER BY claim.claim_id",
                &[
                    &self.context.tenant_id,
                    &self.context.site_id,
                    &subject_entity_id,
                ],
            )
            .await?
            .iter()
            .map(ClaimRecord::from_row)
            .collect()
    }

    async fn load_transfers(
        &self,
        transaction: &Transaction<'_>,
        subject_entity_id: Uuid,
    ) -> Result<Vec<OwnershipTransfer>, OwnershipStoreError> {
        Ok(transaction
            .query(
                "SELECT edge.from_claim_id, edge.to_claim_id
                 FROM engram.claim_edges AS edge
                 JOIN engram.claims AS superseding
                   ON superseding.tenant_id = edge.tenant_id
                  AND superseding.site_id = edge.site_id
                  AND superseding.claim_id = edge.from_claim_id
                 JOIN engram.claims AS superseded
                   ON superseded.tenant_id = edge.tenant_id
                  AND superseded.site_id = edge.site_id
                  AND superseded.claim_id = edge.to_claim_id
                 WHERE edge.tenant_id = $1
                   AND edge.site_id = $2
                   AND edge.edge_kind = 'SUPERSEDES'
                   AND (
                       superseding.subject_entity_id = $3
                       OR superseded.subject_entity_id = $3
                   )
                   AND (
                       superseding.predicate = 'owned_by'
                       OR superseded.predicate = 'owned_by'
                   )
                 ORDER BY edge.from_claim_id, edge.to_claim_id",
                &[
                    &self.context.tenant_id,
                    &self.context.site_id,
                    &subject_entity_id,
                ],
            )
            .await?
            .iter()
            .map(|row| {
                let superseding: Uuid = row.get("from_claim_id");
                let superseded: Uuid = row.get("to_claim_id");
                OwnershipTransfer::new(
                    ClaimId::from_bytes(*superseding.as_bytes()),
                    ClaimId::from_bytes(*superseded.as_bytes()),
                )
            })
            .collect())
    }

    async fn load_current(
        &self,
        transaction: &Transaction<'_>,
        subject_entity_id: Uuid,
    ) -> Result<Option<StoredCurrent>, OwnershipStoreError> {
        let rows = transaction
            .query(
                "SELECT
                    belief_id, selected_value, alternative_values, probability,
                    status::text AS status,
                    lower(valid_time) AS valid_from,
                    upper(valid_time) AS valid_to,
                    computed_at, projection_version, adjudicator_version,
                    privacy_class::text AS privacy_class
                 FROM engram.beliefs_current
                 WHERE tenant_id = $1
                   AND site_id = $2
                   AND subject_entity_id = $3
                   AND predicate = 'owned_by'
                 ORDER BY belief_id",
                &[
                    &self.context.tenant_id,
                    &self.context.site_id,
                    &subject_entity_id,
                ],
            )
            .await?;
        if rows.len() > 1 {
            return Err(OwnershipStoreError::InvalidStoredState);
        }
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let belief_id: Uuid = row.get("belief_id");
        let (supporting_claim_ids, contradicting_claim_ids) =
            self.load_current_lineage(transaction, belief_id).await?;
        let history = self.load_latest_history(transaction, belief_id).await?;
        if history.is_empty() {
            return Err(OwnershipStoreError::InvalidStoredState);
        }
        let computed_at: DateTime<Utc> = row.get("computed_at");
        let valid_from: DateTime<Utc> = row.get("valid_from");
        let valid_to: Option<DateTime<Utc>> = row.get("valid_to");
        Ok(Some(StoredCurrent {
            belief_id,
            computed_at: format_time(computed_at),
            material: MaterialBelief {
                selected_owner_entity_id: selected_owner(row.get("selected_value"))?,
                alternative_owner_entity_ids: alternative_owners(&row.get("alternative_values"))?,
                probability: row.get("probability"),
                status: row.get("status"),
                valid_from: format_time(valid_from),
                valid_to: valid_to.map(format_time),
                projection_version: row.get("projection_version"),
                adjudicator_version: row.get("adjudicator_version"),
                supporting_claim_ids,
                contradicting_claim_ids,
                privacy_class: row.get("privacy_class"),
            },
            history,
        }))
    }

    async fn load_current_lineage(
        &self,
        transaction: &Transaction<'_>,
        belief_id: Uuid,
    ) -> Result<(Vec<Uuid>, Vec<Uuid>), OwnershipStoreError> {
        let rows = transaction
            .query(
                "SELECT claim_id, relationship::text AS relationship
                 FROM engram.belief_current_claims
                 WHERE tenant_id = $1 AND site_id = $2 AND belief_id = $3
                 ORDER BY relationship, claim_id",
                &[&self.context.tenant_id, &self.context.site_id, &belief_id],
            )
            .await?;
        split_lineage(&rows)
    }

    async fn load_latest_history(
        &self,
        transaction: &Transaction<'_>,
        belief_id: Uuid,
    ) -> Result<Vec<StoredHistorySnapshot>, OwnershipStoreError> {
        transaction
            .query(
                "SELECT snapshot
                 FROM engram.belief_history
                 WHERE tenant_id = $1
                   AND site_id = $2
                   AND belief_id = $3
                   AND recorded_at = (
                       SELECT max(recorded_at)
                       FROM engram.belief_history
                       WHERE tenant_id = $1 AND site_id = $2 AND belief_id = $3
                   )
                 ORDER BY (snapshot ->> 'ordinal')::bigint, belief_history_id",
                &[&self.context.tenant_id, &self.context.site_id, &belief_id],
            )
            .await?
            .iter()
            .map(|row| {
                serde_json::from_value(row.get("snapshot"))
                    .map_err(|_| OwnershipStoreError::InvalidStoredState)
            })
            .collect()
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "prototype transaction kept local until formal task"
    )]
    async fn persist(
        &self,
        transaction: &Transaction<'_>,
        belief_id: Uuid,
        subject_entity_id: Uuid,
        update: bool,
        computed_at: DateTime<Utc>,
        material: &MaterialBelief,
        history: &[StoredHistorySnapshot],
    ) -> Result<(), OwnershipStoreError> {
        let selected_value = material
            .selected_owner_entity_id
            .map(|entity_id| json!({"entity_id": entity_id}));
        let alternative_values = Value::Array(
            material
                .alternative_owner_entity_ids
                .iter()
                .map(|entity_id| json!({"entity_id": entity_id}))
                .collect(),
        );
        let valid_from = parse_stored_time(&material.valid_from)?;
        let valid_to = material
            .valid_to
            .as_deref()
            .map(parse_stored_time)
            .transpose()?;
        let actionability = json!({
            "prototype": true,
            "probability_rule": PROBABILITY_RULE,
        });
        if update {
            transaction
                .execute(
                    "UPDATE engram.beliefs_current
                     SET selected_value = $2,
                         alternative_values = $3,
                         probability = $4,
                         status = $5::text::engram.belief_status,
                         valid_time = tstzrange($6, $7, '[)'),
                         computed_at = $8,
                         projection_version = $9,
                         adjudicator_version = $10,
                         independent_evidence_count = 0,
                         purpose_scope = ARRAY[$11::text],
                         privacy_class = $12::text::engram.privacy_class,
                         actionability_summary = $13
                     WHERE belief_id = $1",
                    &[
                        &belief_id,
                        &selected_value,
                        &alternative_values,
                        &material.probability,
                        &material.status,
                        &valid_from,
                        &valid_to,
                        &computed_at,
                        &material.projection_version,
                        &material.adjudicator_version,
                        &self.context.purpose.as_ref(),
                        &material.privacy_class,
                        &actionability,
                    ],
                )
                .await?;
        } else {
            transaction
                .execute(
                    "INSERT INTO engram.beliefs_current (
                         belief_id, tenant_id, site_id, subject_entity_id, predicate,
                         selected_value, alternative_values, probability, status,
                         valid_time, computed_at, projection_version, adjudicator_version,
                         independent_evidence_count, purpose_scope, privacy_class,
                         actionability_summary
                     ) VALUES (
                         $1, $2, $3, $4, 'owned_by', $5, $6, $7,
                         $8::text::engram.belief_status, tstzrange($9, $10, '[)'),
                         $11, $12, $13, 0, ARRAY[$14::text],
                         $15::text::engram.privacy_class, $16
                     )",
                    &[
                        &belief_id,
                        &self.context.tenant_id,
                        &self.context.site_id,
                        &subject_entity_id,
                        &selected_value,
                        &alternative_values,
                        &material.probability,
                        &material.status,
                        &valid_from,
                        &valid_to,
                        &computed_at,
                        &material.projection_version,
                        &material.adjudicator_version,
                        &self.context.purpose.as_ref(),
                        &material.privacy_class,
                        &actionability,
                    ],
                )
                .await?;
        }

        transaction
            .execute(
                "DELETE FROM engram.belief_current_claims
                 WHERE tenant_id = $1 AND site_id = $2 AND belief_id = $3",
                &[&self.context.tenant_id, &self.context.site_id, &belief_id],
            )
            .await?;
        self.insert_lineage(
            transaction,
            "belief_current_claims",
            "belief_id",
            belief_id,
            &material.supporting_claim_ids,
            &material.contradicting_claim_ids,
        )
        .await?;

        for snapshot in history {
            let snapshot_json = serde_json::to_value(snapshot)
                .map_err(|_| OwnershipStoreError::InvalidStoredState)?;
            let history_id: Uuid = transaction
                .query_one(
                    "INSERT INTO engram.belief_history (
                         belief_id, tenant_id, site_id, snapshot, projection_version,
                         recorded_at, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, ARRAY[$7::text])
                     RETURNING belief_history_id",
                    &[
                        &belief_id,
                        &self.context.tenant_id,
                        &self.context.site_id,
                        &snapshot_json,
                        &snapshot.projection_version,
                        &computed_at,
                        &self.context.purpose.as_ref(),
                    ],
                )
                .await?
                .get("belief_history_id");
            self.insert_lineage(
                transaction,
                "belief_history_claims",
                "belief_history_id",
                history_id,
                &snapshot.supporting_claim_ids,
                &snapshot.contradicting_claim_ids,
            )
            .await?;
        }
        Ok(())
    }

    async fn insert_lineage(
        &self,
        transaction: &Transaction<'_>,
        table: &str,
        identity_column: &str,
        identity: Uuid,
        supporting_claim_ids: &[Uuid],
        contradicting_claim_ids: &[Uuid],
    ) -> Result<(), OwnershipStoreError> {
        let statement = format!(
            "INSERT INTO engram.{table} (
                 tenant_id, site_id, {identity_column}, claim_id,
                 relationship, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5::text::engram.claim_edge_kind, ARRAY[$6::text])"
        );
        for (relationship, claim_ids) in [
            ("SUPPORTS", supporting_claim_ids),
            ("CONTRADICTS", contradicting_claim_ids),
        ] {
            for claim_id in claim_ids {
                transaction
                    .execute(
                        &statement,
                        &[
                            &self.context.tenant_id,
                            &self.context.site_id,
                            &identity,
                            claim_id,
                            &relationship,
                            &self.context.purpose.as_ref(),
                        ],
                    )
                    .await?;
            }
        }
        Ok(())
    }
}

pub(crate) fn parse_world_at(value: &str) -> Option<DateTime<Utc>> {
    let parsed = DateTime::parse_from_rfc3339(value)
        .ok()?
        .with_timezone(&Utc);
    parsed.timestamp_nanos_opt().map(|_| parsed)
}

fn parse_context_uuid(name: &str, value: &str) -> Result<Uuid, String> {
    let parsed = Uuid::parse_str(value).map_err(|_| format!("{name} must be a UUIDv7"))?;
    if parsed.get_version_num() != 7
        || parsed.hyphenated().to_string() != value.to_ascii_lowercase()
    {
        return Err(format!("{name} must be a canonical UUIDv7"));
    }
    Ok(parsed)
}

#[derive(Clone)]
struct EntityRecord {
    entity_id: Uuid,
    display_name: Option<String>,
    status: String,
}

impl EntityRecord {
    fn from_row(row: &Row) -> Self {
        Self {
            entity_id: row.get("entity_id"),
            display_name: row.get("display_name"),
            status: row.get("status"),
        }
    }
}

#[derive(Clone)]
struct ClaimRecord {
    claim_id: Uuid,
    subject_entity_id: Uuid,
    owner: EntityRecord,
    valid_from: DateTime<Utc>,
    valid_to: Option<DateTime<Utc>>,
    recorded_at: DateTime<Utc>,
    source_event_id: Uuid,
    initial_confidence: f64,
    privacy_class: String,
}

impl ClaimRecord {
    fn from_row(row: &Row) -> Result<Self, OwnershipStoreError> {
        if !row.get::<_, bool>("owner_visible") {
            return Err(OwnershipStoreError::InvalidStoredState);
        }
        Ok(Self {
            claim_id: row.get("claim_id"),
            subject_entity_id: row.get("subject_entity_id"),
            owner: EntityRecord {
                entity_id: row.get("owner_entity_id"),
                display_name: row.get("owner_display_name"),
                status: String::new(),
            },
            valid_from: row.get("valid_from"),
            valid_to: row.get("valid_to"),
            recorded_at: row.get("recorded_at"),
            source_event_id: row.get("source_event_id"),
            initial_confidence: row.get("initial_confidence"),
            privacy_class: row.get("privacy_class"),
        })
    }

    fn projector_claim(&self) -> Result<OwnershipClaim, OwnershipStoreError> {
        Ok(OwnershipClaim::new(
            ClaimId::from_bytes(*self.claim_id.as_bytes()),
            EntityId::from_bytes(*self.subject_entity_id.as_bytes()),
            EntityId::from_bytes(*self.owner.entity_id.as_bytes()),
            ValidTime::new(
                WorldTime::from_unix_nanos(datetime_nanos(self.valid_from)?),
                self.valid_to
                    .map(datetime_nanos)
                    .transpose()?
                    .map(WorldTime::from_unix_nanos),
            ),
            RecordedTime::from_unix_nanos(datetime_nanos(self.recorded_at)?),
        ))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
struct StoredClaimReceipt {
    claim_id: Uuid,
    relationship: String,
    verdict: String,
    reason_codes: Vec<String>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct StoredHistorySnapshot {
    ordinal: usize,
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
    #[serde(default)]
    claims: Vec<StoredClaimReceipt>,
}

#[derive(Debug, PartialEq)]
struct MaterialBelief {
    selected_owner_entity_id: Option<Uuid>,
    alternative_owner_entity_ids: Vec<Uuid>,
    probability: f64,
    status: String,
    valid_from: String,
    valid_to: Option<String>,
    projection_version: String,
    adjudicator_version: String,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    privacy_class: String,
}

struct StoredCurrent {
    belief_id: Uuid,
    computed_at: String,
    material: MaterialBelief,
    history: Vec<StoredHistorySnapshot>,
}

fn datetime_nanos(value: DateTime<Utc>) -> Result<i64, OwnershipStoreError> {
    value
        .timestamp_nanos_opt()
        .ok_or(OwnershipStoreError::InvalidStoredState)
}

fn parse_stored_time(value: &str) -> Result<DateTime<Utc>, OwnershipStoreError> {
    parse_world_at(value).ok_or(OwnershipStoreError::InvalidStoredState)
}

fn format_time(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Nanos, true)
}

fn time_from_nanos(value: i64) -> Result<DateTime<Utc>, OwnershipStoreError> {
    let nanos = u32::try_from(value.rem_euclid(1_000_000_000))
        .map_err(|_| OwnershipStoreError::InvalidStoredState)?;
    DateTime::from_timestamp(value.div_euclid(1_000_000_000), nanos)
        .ok_or(OwnershipStoreError::InvalidStoredState)
}

fn uuid_from_entity(value: EntityId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

fn uuid_from_claim(value: ClaimId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

fn snapshot_probability(snapshot: &OwnershipBeliefSnapshot, claims: &[ClaimRecord]) -> f64 {
    if snapshot.status != OwnershipBeliefStatus::Provisional {
        return 0.0;
    }
    let supporting = snapshot
        .supporting_claim_ids
        .iter()
        .copied()
        .map(uuid_from_claim)
        .collect::<BTreeSet<_>>();
    claims
        .iter()
        .filter(|claim| supporting.contains(&claim.claim_id))
        .map(|claim| claim.initial_confidence)
        .max_by(f64::total_cmp)
        .unwrap_or(0.0)
}

fn claim_receipts(
    history: &[OwnershipBeliefSnapshot],
    validations: &[engram_state::ClaimValidation],
) -> Vec<StoredClaimReceipt> {
    let supporting = history
        .iter()
        .flat_map(|snapshot| snapshot.supporting_claim_ids.iter().copied())
        .collect::<BTreeSet<_>>();
    let contradicting = history
        .iter()
        .flat_map(|snapshot| snapshot.contradicting_claim_ids.iter().copied())
        .collect::<BTreeSet<_>>();
    validations
        .iter()
        .map(|validation| StoredClaimReceipt {
            claim_id: uuid_from_claim(validation.claim_id),
            relationship: if contradicting.contains(&validation.claim_id) {
                "CONTRADICTS"
            } else if supporting.contains(&validation.claim_id)
                || validation.verdict == ValidatorVerdict::Support
            {
                "SUPPORTS"
            } else {
                "CONTRADICTS"
            }
            .to_owned(),
            verdict: verdict_name(validation.verdict).to_owned(),
            reason_codes: validation
                .reason_codes
                .iter()
                .copied()
                .map(reason_name)
                .map(str::to_owned)
                .collect(),
        })
        .collect()
}

fn stored_history(
    current: &OwnershipBeliefSnapshot,
    projected: &[OwnershipBeliefSnapshot],
    claims: &[ClaimRecord],
    receipts: &[StoredClaimReceipt],
) -> Result<Vec<StoredHistorySnapshot>, OwnershipStoreError> {
    let mut snapshots = projected.to_vec();
    if !snapshots.contains(current) {
        snapshots.push(current.clone());
        snapshots.sort_by_key(|snapshot| snapshot.valid_time.start());
    }
    snapshots
        .iter()
        .enumerate()
        .map(|(ordinal, snapshot)| {
            let start = time_from_nanos(snapshot.valid_time.start().unix_nanos())?;
            let end = snapshot
                .valid_time
                .end()
                .map(|value| time_from_nanos(value.unix_nanos()))
                .transpose()?;
            Ok(StoredHistorySnapshot {
                ordinal,
                subject_entity_id: uuid_from_entity(snapshot.subject_entity_id),
                status: status_name(snapshot.status).to_owned(),
                selected_owner_entity_id: snapshot.selected_owner_entity_id.map(uuid_from_entity),
                alternative_owner_entity_ids: snapshot
                    .alternative_owner_entity_ids
                    .iter()
                    .copied()
                    .map(uuid_from_entity)
                    .collect(),
                probability: snapshot_probability(snapshot, claims),
                valid_from: format_time(start),
                valid_to: end.map(format_time),
                supporting_claim_ids: snapshot
                    .supporting_claim_ids
                    .iter()
                    .copied()
                    .map(uuid_from_claim)
                    .collect(),
                contradicting_claim_ids: snapshot
                    .contradicting_claim_ids
                    .iter()
                    .copied()
                    .map(uuid_from_claim)
                    .collect(),
                projection_version: snapshot.projection_version.to_owned(),
                adjudicator_version: snapshot.adjudicator_version.to_owned(),
                claims: if ordinal == 0 {
                    receipts.to_vec()
                } else {
                    Vec::new()
                },
            })
        })
        .collect()
}

fn material_belief(
    snapshot: &OwnershipBeliefSnapshot,
    claims: &[ClaimRecord],
) -> Result<MaterialBelief, OwnershipStoreError> {
    Ok(MaterialBelief {
        selected_owner_entity_id: snapshot.selected_owner_entity_id.map(uuid_from_entity),
        alternative_owner_entity_ids: snapshot
            .alternative_owner_entity_ids
            .iter()
            .copied()
            .map(uuid_from_entity)
            .collect(),
        probability: snapshot_probability(snapshot, claims),
        status: status_name(snapshot.status).to_owned(),
        valid_from: format_time(time_from_nanos(snapshot.valid_time.start().unix_nanos())?),
        valid_to: snapshot
            .valid_time
            .end()
            .map(|value| time_from_nanos(value.unix_nanos()))
            .transpose()?
            .map(format_time),
        projection_version: snapshot.projection_version.to_owned(),
        adjudicator_version: snapshot.adjudicator_version.to_owned(),
        supporting_claim_ids: snapshot
            .supporting_claim_ids
            .iter()
            .copied()
            .map(uuid_from_claim)
            .collect(),
        contradicting_claim_ids: snapshot
            .contradicting_claim_ids
            .iter()
            .copied()
            .map(uuid_from_claim)
            .collect(),
        privacy_class: claims
            .iter()
            .map(|claim| claim.privacy_class.as_str())
            .max_by_key(|value| privacy_rank(value))
            .unwrap_or("PERSONAL")
            .to_owned(),
    })
}

fn selected_owner(value: Option<Value>) -> Result<Option<Uuid>, OwnershipStoreError> {
    value.map(|value| owner_id_from_value(&value)).transpose()
}

fn alternative_owners(value: &Value) -> Result<Vec<Uuid>, OwnershipStoreError> {
    value
        .as_array()
        .ok_or(OwnershipStoreError::InvalidStoredState)?
        .iter()
        .map(owner_id_from_value)
        .collect()
}

fn owner_id_from_value(value: &Value) -> Result<Uuid, OwnershipStoreError> {
    value
        .get("entity_id")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or(OwnershipStoreError::InvalidStoredState)
}

fn split_lineage(rows: &[Row]) -> Result<(Vec<Uuid>, Vec<Uuid>), OwnershipStoreError> {
    let mut supporting = Vec::new();
    let mut contradicting = Vec::new();
    for row in rows {
        let claim_id = row.get("claim_id");
        match row.get::<_, &str>("relationship") {
            "SUPPORTS" => supporting.push(claim_id),
            "CONTRADICTS" => contradicting.push(claim_id),
            _ => return Err(OwnershipStoreError::InvalidStoredState),
        }
    }
    supporting.sort_unstable();
    contradicting.sort_unstable();
    Ok((supporting, contradicting))
}

const fn privacy_rank(value: &str) -> u8 {
    match value.as_bytes() {
        b"PUBLIC" => 0,
        b"SITE_INTERNAL" => 1,
        b"PERSONAL" => 2,
        b"SENSITIVE_PERSONAL" => 3,
        b"RESTRICTED_OPERATIONAL" => 4,
        b"SAFETY_CRITICAL" => 5,
        _ => 6,
    }
}

const fn status_name(value: OwnershipBeliefStatus) -> &'static str {
    match value {
        OwnershipBeliefStatus::Unknown => "UNKNOWN",
        OwnershipBeliefStatus::Provisional => "PROVISIONAL",
        OwnershipBeliefStatus::Disputed => "DISPUTED",
    }
}

const fn verdict_name(value: ValidatorVerdict) -> &'static str {
    match value {
        ValidatorVerdict::Support => "SUPPORT",
        ValidatorVerdict::Contradict => "CONTRADICT",
        ValidatorVerdict::Unknown => "UNKNOWN",
    }
}

const fn reason_name(value: OwnershipValidationReason) -> &'static str {
    match value {
        OwnershipValidationReason::UncontestedOwnershipClaim => "UNCONTESTED_OWNERSHIP_CLAIM",
        OwnershipValidationReason::ValidOwnershipTransfer => "VALID_OWNERSHIP_TRANSFER",
        OwnershipValidationReason::SupersededAtLaterWorldTime => "SUPERSEDED_AT_LATER_WORLD_TIME",
        OwnershipValidationReason::ConflictingActiveOwnership => "CONFLICTING_ACTIVE_OWNERSHIP",
        OwnershipValidationReason::InvalidWorldValidInterval => "INVALID_WORLD_VALID_INTERVAL",
        OwnershipValidationReason::TransferNotLaterInWorldTime => {
            "TRANSFER_NOT_LATER_IN_WORLD_TIME"
        }
        OwnershipValidationReason::SubjectMismatch => "SUBJECT_MISMATCH",
    }
}

#[derive(Serialize)]
pub(crate) struct OwnershipTrace {
    outcome: &'static str,
    subject: SubjectTrace,
    belief: BeliefTrace,
    claims: Vec<ClaimTrace>,
    history: Vec<HistoryTrace>,
}

#[derive(Serialize)]
struct SubjectTrace {
    entity_id: Uuid,
    display_name: Option<String>,
    status: String,
}

#[derive(Clone, Serialize)]
struct OwnerTrace {
    entity_id: Uuid,
    display_name: Option<String>,
}

#[derive(Serialize)]
struct BeliefTrace {
    belief_id: Uuid,
    predicate: &'static str,
    status: String,
    selected_owner: Option<OwnerTrace>,
    alternative_owners: Vec<OwnerTrace>,
    probability: f64,
    valid_from: String,
    valid_to: Option<String>,
    computed_at: String,
    projection_version: String,
    adjudicator_version: String,
}

#[derive(Serialize)]
struct ClaimTrace {
    claim_id: Uuid,
    owner: OwnerTrace,
    valid_from: String,
    valid_to: Option<String>,
    recorded_at: String,
    source_event_id: Uuid,
    initial_confidence: f64,
    relationship: String,
    verdict: String,
    reason_codes: Vec<String>,
}

#[derive(Serialize)]
struct HistoryTrace {
    status: String,
    selected_owner: Option<OwnerTrace>,
    alternative_owners: Vec<OwnerTrace>,
    valid_from: String,
    valid_to: Option<String>,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
}

fn build_trace(
    outcome: &'static str,
    subject: &EntityRecord,
    belief_id: Uuid,
    computed_at: &str,
    material: &MaterialBelief,
    history: &[StoredHistorySnapshot],
    claims: &[ClaimRecord],
) -> Result<OwnershipTrace, OwnershipStoreError> {
    let owners = claims
        .iter()
        .map(|claim| (claim.owner.entity_id, claim.owner.clone()))
        .collect::<BTreeMap<_, _>>();
    let receipts: &[StoredClaimReceipt] = history
        .iter()
        .find(|snapshot| !snapshot.claims.is_empty())
        .map_or(&[], |snapshot| snapshot.claims.as_slice());
    let claim_records = claims
        .iter()
        .map(|claim| (claim.claim_id, claim))
        .collect::<BTreeMap<_, _>>();
    let claims = receipts
        .iter()
        .map(|receipt| {
            let claim = claim_records
                .get(&receipt.claim_id)
                .ok_or(OwnershipStoreError::InvalidStoredState)?;
            Ok::<ClaimTrace, OwnershipStoreError>(ClaimTrace {
                claim_id: claim.claim_id,
                owner: owner_trace(claim.owner.entity_id, &owners)?,
                valid_from: format_time(claim.valid_from),
                valid_to: claim.valid_to.map(format_time),
                recorded_at: format_time(claim.recorded_at),
                source_event_id: claim.source_event_id,
                initial_confidence: claim.initial_confidence,
                relationship: receipt.relationship.clone(),
                verdict: receipt.verdict.clone(),
                reason_codes: receipt.reason_codes.clone(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let history = history
        .iter()
        .map(|snapshot| {
            Ok(HistoryTrace {
                status: snapshot.status.clone(),
                selected_owner: snapshot
                    .selected_owner_entity_id
                    .map(|entity_id| owner_trace(entity_id, &owners))
                    .transpose()?,
                alternative_owners: snapshot
                    .alternative_owner_entity_ids
                    .iter()
                    .copied()
                    .map(|entity_id| owner_trace(entity_id, &owners))
                    .collect::<Result<Vec<_>, _>>()?,
                valid_from: snapshot.valid_from.clone(),
                valid_to: snapshot.valid_to.clone(),
                supporting_claim_ids: snapshot.supporting_claim_ids.clone(),
                contradicting_claim_ids: snapshot.contradicting_claim_ids.clone(),
            })
        })
        .collect::<Result<Vec<_>, OwnershipStoreError>>()?;
    Ok(OwnershipTrace {
        outcome,
        subject: SubjectTrace {
            entity_id: subject.entity_id,
            display_name: subject.display_name.clone(),
            status: subject.status.clone(),
        },
        belief: BeliefTrace {
            belief_id,
            predicate: PREDICATE,
            status: material.status.clone(),
            selected_owner: material
                .selected_owner_entity_id
                .map(|entity_id| owner_trace(entity_id, &owners))
                .transpose()?,
            alternative_owners: material
                .alternative_owner_entity_ids
                .iter()
                .copied()
                .map(|entity_id| owner_trace(entity_id, &owners))
                .collect::<Result<Vec<_>, _>>()?,
            probability: material.probability,
            valid_from: material.valid_from.clone(),
            valid_to: material.valid_to.clone(),
            computed_at: computed_at.to_owned(),
            projection_version: material.projection_version.clone(),
            adjudicator_version: material.adjudicator_version.clone(),
        },
        claims,
        history,
    })
}

fn owner_trace(
    entity_id: Uuid,
    owners: &BTreeMap<Uuid, EntityRecord>,
) -> Result<OwnerTrace, OwnershipStoreError> {
    let owner = owners
        .get(&entity_id)
        .ok_or(OwnershipStoreError::InvalidStoredState)?;
    Ok(OwnerTrace {
        entity_id,
        display_name: owner.display_name.clone(),
    })
}
