use std::error::Error;
use std::fmt;
use std::fmt::Write as _;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_postgres::{IsolationLevel, Row, Transaction};
use uuid::Uuid;

use crate::ownership::{OwnershipStore, OwnershipStoreError};
use crate::procedure_assessments::{
    append_assessment, fold_assessments, projection_cursor, AppendAssessmentCommand,
    AssessmentAppend, AssessmentError, AssessmentProvenance, EffectRefinement,
    ProcedureAssessmentRecord, ProcedureOperatorProjection, ProjectionCursor,
};

const PROJECTOR_ID: &str = "engram-http/procedure-assessment";
const PROJECTOR_VERSION: &str = "draft-1";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PostgresAssessmentSnapshot {
    pub(crate) revision_zero: ProcedureOperatorProjection,
    pub(crate) current: ProcedureOperatorProjection,
    pub(crate) records: Vec<ProcedureAssessmentRecord>,
    pub(crate) cursor: ProjectionCursor,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PostgresAssessmentAppend {
    pub(crate) outcome: AssessmentAppend,
    pub(crate) current: ProcedureOperatorProjection,
    pub(crate) cursor: ProjectionCursor,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PostgresAssessmentError {
    Database,
    InvalidStoredState,
    Assessment(AssessmentError),
}

impl fmt::Display for PostgresAssessmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Database => "procedure assessment database operation failed",
            Self::InvalidStoredState => "stored procedure assessment state is invalid",
            Self::Assessment(_) => "procedure assessment rejected",
        })
    }
}

impl Error for PostgresAssessmentError {}

impl From<tokio_postgres::Error> for PostgresAssessmentError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

impl From<OwnershipStoreError> for PostgresAssessmentError {
    fn from(error: OwnershipStoreError) -> Self {
        match error {
            OwnershipStoreError::Database => Self::Database,
            OwnershipStoreError::InvalidStoredState | OwnershipStoreError::Projection => {
                Self::InvalidStoredState
            }
        }
    }
}

impl From<AssessmentError> for PostgresAssessmentError {
    fn from(error: AssessmentError) -> Self {
        Self::Assessment(error)
    }
}

pub(crate) async fn latest(
    store: &OwnershipStore,
    execution_id: Uuid,
) -> Result<Option<PostgresAssessmentSnapshot>, PostgresAssessmentError> {
    let mut client = store.connect().await?;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await?;
    store.scope_transaction(&transaction).await?;
    let snapshot = load_snapshot(&transaction, store, execution_id).await?;
    transaction.commit().await?;
    Ok(snapshot)
}

pub(crate) async fn revision_zero(
    store: &OwnershipStore,
    execution_id: Uuid,
) -> Result<Option<ProcedureOperatorProjection>, PostgresAssessmentError> {
    let mut client = store.connect().await?;
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await?;
    store.scope_transaction(&transaction).await?;
    let revision_zero = load_revision_zero(&transaction, store, execution_id).await?;
    transaction.commit().await?;
    Ok(revision_zero)
}

pub(crate) async fn append(
    store: &OwnershipStore,
    command: &AppendAssessmentCommand,
) -> Result<Option<PostgresAssessmentAppend>, PostgresAssessmentError> {
    let mut client = store.connect().await?;
    let transaction = client
        .build_transaction()
        // The advisory locks serialize global assessment identity and per-Execution append order.
        // READ COMMITTED intentionally takes a fresh snapshot after a waiter acquires them, so a
        // race loser observes the winner and returns a semantic conflict instead of a serialization
        // failure.
        .isolation_level(IsolationLevel::ReadCommitted)
        .start()
        .await?;
    store.scope_transaction(&transaction).await?;
    acquire_append_locks(&transaction, store, command).await?;
    let Some(snapshot) = load_snapshot(&transaction, store, command.execution_id).await? else {
        transaction.commit().await?;
        return Ok(None);
    };

    if assessment_id_belongs_to_another_run(&transaction, store, command).await? {
        return Err(AssessmentError::IdempotencyConflict(command.assessment_id).into());
    }
    let recorded_at = transaction
        .query_one("SELECT clock_timestamp() AS recorded_at", &[])
        .await?
        .get::<_, DateTime<Utc>>("recorded_at");
    let provenance = AssessmentProvenance {
        actor_id: store.context().actor_id,
        projector_id: PROJECTOR_ID.to_owned(),
        projector_version: PROJECTOR_VERSION.to_owned(),
        recorded_at,
    };
    let outcome = append_assessment(
        command.execution_id,
        &snapshot.revision_zero,
        &snapshot.records,
        command,
        &provenance,
    )?;
    let current = match &outcome {
        AssessmentAppend::Appended(record) => {
            insert_record(&transaction, store, record).await?;
            record.resulting_projection.clone()
        }
        AssessmentAppend::Replayed(record) => record.resulting_projection.clone(),
    };
    let cursor = projection_cursor(&current)?;
    transaction.commit().await?;
    Ok(Some(PostgresAssessmentAppend {
        outcome,
        current,
        cursor,
    }))
}

async fn load_snapshot(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    execution_id: Uuid,
) -> Result<Option<PostgresAssessmentSnapshot>, PostgresAssessmentError> {
    let Some(revision_zero) = load_revision_zero(transaction, store, execution_id).await? else {
        return Ok(None);
    };
    let rows = transaction
        .query(
            "SELECT assessment_id, execution_id, revision, request_hash,
                    previous_projection_hash, projection_hash, refinement,
                    resulting_projection, assessed_by, projector_id,
                    projector_version, recorded_at
             FROM engram.procedure_run_assessments
             WHERE tenant_id = $1 AND site_id = $2 AND execution_id = $3
             ORDER BY revision ASC",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &execution_id,
            ],
        )
        .await?;
    let records = rows
        .iter()
        .map(row_to_record)
        .collect::<Result<Vec<_>, _>>()?;
    let current = fold_assessments(execution_id, &revision_zero, &records)?;
    let cursor = projection_cursor(&current)?;
    Ok(Some(PostgresAssessmentSnapshot {
        revision_zero,
        current,
        records,
        cursor,
    }))
}

async fn load_revision_zero(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    execution_id: Uuid,
) -> Result<Option<ProcedureOperatorProjection>, PostgresAssessmentError> {
    let row = transaction
        .query_opt(
            "SELECT receipt.response_receipt
             FROM engram.procedure_run_receipts AS receipt
             JOIN engram.procedure_run_reservations AS reservation
               ON reservation.tenant_id = receipt.tenant_id
              AND reservation.site_id = receipt.site_id
              AND reservation.execution_id = receipt.execution_id
             WHERE receipt.tenant_id = $1 AND receipt.site_id = $2
               AND receipt.execution_id = $3",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &execution_id,
            ],
        )
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let response: Value = row.get("response_receipt");
    let Some(value) = response.get("operator_projection") else {
        return Ok(None);
    };
    if value.is_null() {
        return Err(PostgresAssessmentError::InvalidStoredState);
    }
    let revision_zero = serde_json::from_value::<ProcedureOperatorProjection>(value.clone())
        .map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    Ok(Some(revision_zero))
}

async fn acquire_append_locks(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    command: &AppendAssessmentCommand,
) -> Result<(), PostgresAssessmentError> {
    let lock_keys = [
        format!(
            "engram/procedure-assessment/v1/assessment/{}",
            command.assessment_id
        ),
        format!(
            "engram/procedure-assessment/v1/execution/{}/{}/{}",
            store.context().tenant_id,
            store.context().site_id,
            command.execution_id
        ),
    ];
    for lock_key in &lock_keys {
        transaction
            .query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
                &[lock_key],
            )
            .await?;
    }
    Ok(())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredRefinement {
    effect_refinements: Vec<EffectRefinement>,
}

fn row_to_record(row: &Row) -> Result<ProcedureAssessmentRecord, PostgresAssessmentError> {
    let revision_i64 = row.get::<_, i64>("revision");
    let revision =
        u64::try_from(revision_i64).map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    let based_on_revision = revision
        .checked_sub(1)
        .ok_or(PostgresAssessmentError::InvalidStoredState)?;
    let refinement = serde_json::from_value::<StoredRefinement>(row.get("refinement"))
        .map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    let resulting_projection = serde_json::from_value(row.get("resulting_projection"))
        .map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    Ok(ProcedureAssessmentRecord {
        assessment_id: row.get("assessment_id"),
        execution_id: row.get("execution_id"),
        revision,
        based_on: ProjectionCursor {
            revision: based_on_revision,
            projection_hash: hash_text(&row.get::<_, Vec<u8>>("previous_projection_hash"))?,
        },
        command_hash: hash_text(&row.get::<_, Vec<u8>>("request_hash"))?,
        projection_hash: hash_text(&row.get::<_, Vec<u8>>("projection_hash"))?,
        actor_id: row.get("assessed_by"),
        projector_id: row.get("projector_id"),
        projector_version: row.get("projector_version"),
        recorded_at: row.get("recorded_at"),
        effect_refinements: refinement.effect_refinements,
        resulting_projection,
    })
}

async fn insert_record(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    record: &ProcedureAssessmentRecord,
) -> Result<(), PostgresAssessmentError> {
    let refinement = serde_json::to_value(StoredRefinement {
        effect_refinements: record.effect_refinements.clone(),
    })
    .map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    let resulting_projection = serde_json::to_value(&record.resulting_projection)
        .map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    let revision =
        i64::try_from(record.revision).map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    let insert = transaction
        .execute(
            "INSERT INTO engram.procedure_run_assessments (
                 assessment_id, execution_id, tenant_id, site_id, revision,
                 request_hash, previous_projection_hash, projection_hash,
                 refinement, resulting_projection, assessed_by, projector_id,
                 projector_version, recorded_at, purpose_scope
             ) VALUES (
                 $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                 $13, $14, ARRAY[$15::text]
             )",
            &[
                &record.assessment_id,
                &record.execution_id,
                &store.context().tenant_id,
                &store.context().site_id,
                &revision,
                &hash_bytes(&record.command_hash)?,
                &hash_bytes(&record.based_on.projection_hash)?,
                &hash_bytes(&record.projection_hash)?,
                &refinement,
                &resulting_projection,
                &record.actor_id,
                &record.projector_id,
                &record.projector_version,
                &record.recorded_at,
                &store.context().purpose.as_ref(),
            ],
        )
        .await;
    match insert {
        Ok(_) => Ok(()),
        Err(error) if assessment_id_constraint_conflict(&error) => {
            Err(AssessmentError::IdempotencyConflict(record.assessment_id).into())
        }
        Err(_) => Err(PostgresAssessmentError::Database),
    }
}

fn assessment_id_constraint_conflict(error: &tokio_postgres::Error) -> bool {
    error
        .as_db_error()
        .and_then(tokio_postgres::error::DbError::constraint)
        == Some("procedure_run_assessments_pkey")
}

async fn assessment_id_belongs_to_another_run(
    transaction: &Transaction<'_>,
    store: &OwnershipStore,
    command: &AppendAssessmentCommand,
) -> Result<bool, PostgresAssessmentError> {
    Ok(transaction
        .query_opt(
            "SELECT execution_id FROM engram.procedure_run_assessments
             WHERE tenant_id = $1 AND site_id = $2 AND assessment_id = $3",
            &[
                &store.context().tenant_id,
                &store.context().site_id,
                &command.assessment_id,
            ],
        )
        .await?
        .is_some_and(|row| row.get::<_, Uuid>("execution_id") != command.execution_id))
}

fn hash_bytes(text: &str) -> Result<Vec<u8>, PostgresAssessmentError> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(PostgresAssessmentError::InvalidStoredState);
    }
    (0..64)
        .step_by(2)
        .map(|index| {
            u8::from_str_radix(&text[index..index + 2], 16)
                .map_err(|_| PostgresAssessmentError::InvalidStoredState)
        })
        .collect()
}

fn hash_text(bytes: &[u8]) -> Result<String, PostgresAssessmentError> {
    if bytes.len() != 32 {
        return Err(PostgresAssessmentError::InvalidStoredState);
    }
    let mut encoded = String::with_capacity(64);
    for byte in bytes {
        write!(&mut encoded, "{byte:02x}")
            .map_err(|_| PostgresAssessmentError::InvalidStoredState)?;
    }
    Ok(encoded)
}
