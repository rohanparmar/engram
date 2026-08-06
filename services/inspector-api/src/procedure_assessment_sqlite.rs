use std::error::Error;
use std::fmt;
use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use uuid::{Uuid, Variant};

use crate::procedure_assessments::{
    append_assessment, fold_assessments, projection_cursor, AppendAssessmentCommand,
    AssessmentAppend, AssessmentError, AssessmentProvenance, EffectRefinement,
    ProcedureAssessmentRecord, ProcedureOperatorProjection, ProjectionCursor,
    MAX_PROJECTION_REVISION,
};

const SCHEMA: &str = r"
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS procedure_run_assessments (
    assessment_id BLOB PRIMARY KEY
        CHECK (typeof(assessment_id) = 'blob' AND length(assessment_id) = 16
            AND substr(hex(assessment_id), 13, 1) = '7'
            AND substr(hex(assessment_id), 17, 1) GLOB '[89AB]'),
    execution_id BLOB NOT NULL
        CHECK (typeof(execution_id) = 'blob' AND length(execution_id) = 16
            AND substr(hex(execution_id), 13, 1) = '7'
            AND substr(hex(execution_id), 17, 1) GLOB '[89AB]'),
    revision TEXT NOT NULL
        CHECK (length(revision) = 20 AND revision NOT GLOB '*[^0-9]*'
            AND revision >= '00000000000000000001'
            AND revision <= '00009007199254740991'),
    based_on_revision TEXT NOT NULL
        CHECK (length(based_on_revision) = 20
            AND based_on_revision NOT GLOB '*[^0-9]*'
            AND based_on_revision <= '00009007199254740991'),
    based_on_projection_hash TEXT NOT NULL
        CHECK (length(based_on_projection_hash) = 64
            AND based_on_projection_hash NOT GLOB '*[^0-9a-f]*'),
    command_hash TEXT NOT NULL
        CHECK (length(command_hash) = 64 AND command_hash NOT GLOB '*[^0-9a-f]*'),
    projection_hash TEXT NOT NULL
        CHECK (length(projection_hash) = 64 AND projection_hash NOT GLOB '*[^0-9a-f]*'),
    actor_id BLOB NOT NULL
        CHECK (typeof(actor_id) = 'blob' AND length(actor_id) = 16
            AND substr(hex(actor_id), 13, 1) = '7'
            AND substr(hex(actor_id), 17, 1) GLOB '[89AB]'),
    projector_id TEXT NOT NULL
        CHECK (projector_id <> '' AND trim(projector_id) = projector_id),
    projector_version TEXT NOT NULL
        CHECK (projector_version <> '' AND trim(projector_version) = projector_version),
    recorded_at TEXT NOT NULL
        CHECK (recorded_at <> '' AND trim(recorded_at) = recorded_at),
    refinement_json TEXT NOT NULL
        CHECK (json_valid(refinement_json) AND json_type(refinement_json) = 'array'),
    resulting_projection_json TEXT NOT NULL
        CHECK (json_valid(resulting_projection_json)
            AND json_type(resulting_projection_json) = 'object'),
    UNIQUE (execution_id, revision)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER IF NOT EXISTS procedure_run_assessments_reject_update
BEFORE UPDATE ON procedure_run_assessments
BEGIN
    SELECT RAISE(ABORT, 'procedure run assessments are immutable');
END;

CREATE TRIGGER IF NOT EXISTS procedure_run_assessments_reject_delete
BEFORE DELETE ON procedure_run_assessments
BEGIN
    SELECT RAISE(ABORT, 'procedure run assessments are immutable');
END;
";

#[derive(Debug)]
pub(crate) enum SqliteAssessmentError {
    Database(rusqlite::Error),
    Assessment(AssessmentError),
    Json(serde_json::Error),
    Timestamp(chrono::ParseError),
    InvalidStoredState(&'static str),
}

impl fmt::Display for SqliteAssessmentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(_) => formatter.write_str("SQLite assessment journal failed"),
            Self::Assessment(error) => error.fmt(formatter),
            Self::Json(_) => formatter.write_str("SQLite assessment JSON is invalid"),
            Self::Timestamp(_) => formatter.write_str("SQLite assessment time is invalid"),
            Self::InvalidStoredState(reason) => {
                write!(formatter, "SQLite assessment journal is invalid: {reason}")
            }
        }
    }
}

impl Error for SqliteAssessmentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            Self::Assessment(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::Timestamp(error) => Some(error),
            Self::InvalidStoredState(_) => None,
        }
    }
}

impl From<rusqlite::Error> for SqliteAssessmentError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

impl From<AssessmentError> for SqliteAssessmentError {
    fn from(error: AssessmentError) -> Self {
        Self::Assessment(error)
    }
}

impl From<serde_json::Error> for SqliteAssessmentError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<chrono::ParseError> for SqliteAssessmentError {
    fn from(error: chrono::ParseError) -> Self {
        Self::Timestamp(error)
    }
}

pub(crate) struct SqliteAssessmentJournal {
    connection: Connection,
}

pub(crate) struct SqliteAssessmentSnapshot {
    pub(crate) records: Vec<ProcedureAssessmentRecord>,
    pub(crate) current: ProcedureOperatorProjection,
    pub(crate) cursor: ProjectionCursor,
}

impl SqliteAssessmentJournal {
    pub(crate) fn open(path: impl AsRef<Path>) -> Result<Self, SqliteAssessmentError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self { connection })
    }

    #[cfg(test)]
    fn open_in_memory() -> Result<Self, SqliteAssessmentError> {
        let connection = Connection::open_in_memory()?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self { connection })
    }

    pub(crate) fn append(
        &mut self,
        revision_zero: &ProcedureOperatorProjection,
        command: &AppendAssessmentCommand,
        provenance: &AssessmentProvenance,
    ) -> Result<AssessmentAppend, SqliteAssessmentError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing_execution = transaction
            .query_row(
                "SELECT execution_id FROM procedure_run_assessments WHERE assessment_id = ?1",
                [command.assessment_id.as_bytes().as_slice()],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?;
        if let Some(value) = existing_execution {
            let existing_execution_id = decode_uuid(&value)?;
            if existing_execution_id != command.execution_id {
                return Err(AssessmentError::IdempotencyConflict(command.assessment_id).into());
            }
        }
        let records = load_records(&transaction, command.execution_id)?;
        let append = append_assessment(
            command.execution_id,
            revision_zero,
            &records,
            command,
            provenance,
        )?;
        if let AssessmentAppend::Appended(record) = &append {
            let refinement_json = serde_json::to_string(&record.effect_refinements)?;
            let resulting_projection_json = serde_json::to_string(&record.resulting_projection)?;
            transaction.execute(
                "INSERT INTO procedure_run_assessments (
                    assessment_id, execution_id, revision, based_on_revision,
                    based_on_projection_hash, command_hash, projection_hash,
                    actor_id, projector_id, projector_version, recorded_at,
                    refinement_json, resulting_projection_json
                 ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13
                 )",
                params![
                    record.assessment_id.as_bytes().as_slice(),
                    record.execution_id.as_bytes().as_slice(),
                    encode_revision(record.revision),
                    encode_revision(record.based_on.revision),
                    &record.based_on.projection_hash,
                    &record.command_hash,
                    &record.projection_hash,
                    record.actor_id.as_bytes().as_slice(),
                    &record.projector_id,
                    &record.projector_version,
                    encode_time(record.recorded_at),
                    refinement_json,
                    resulting_projection_json,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(append)
    }

    pub(crate) fn snapshot(
        &self,
        execution_id: Uuid,
        revision_zero: &ProcedureOperatorProjection,
    ) -> Result<SqliteAssessmentSnapshot, SqliteAssessmentError> {
        let records = self.records(execution_id)?;
        let current = fold_assessments(execution_id, revision_zero, &records)?;
        let cursor = projection_cursor(&current)?;
        Ok(SqliteAssessmentSnapshot {
            records,
            current,
            cursor,
        })
    }

    pub(crate) fn records(
        &self,
        execution_id: Uuid,
    ) -> Result<Vec<ProcedureAssessmentRecord>, SqliteAssessmentError> {
        load_records(&self.connection, execution_id)
    }
}

struct StoredAssessment {
    assessment_id: Vec<u8>,
    execution_id: Vec<u8>,
    revision: String,
    based_on_revision: String,
    based_on_projection_hash: String,
    command_hash: String,
    projection_hash: String,
    actor_id: Vec<u8>,
    projector_id: String,
    projector_version: String,
    recorded_at: String,
    refinement_json: String,
    resulting_projection_json: String,
}

fn load_records(
    connection: &Connection,
    execution_id: Uuid,
) -> Result<Vec<ProcedureAssessmentRecord>, SqliteAssessmentError> {
    let mut statement = connection.prepare(
        "SELECT assessment_id, execution_id, revision, based_on_revision,
                based_on_projection_hash, command_hash, projection_hash,
                actor_id, projector_id, projector_version, recorded_at,
                refinement_json, resulting_projection_json
         FROM procedure_run_assessments
         WHERE execution_id = ?1
         ORDER BY revision",
    )?;
    let stored = statement
        .query_map([execution_id.as_bytes().as_slice()], |row| {
            Ok(StoredAssessment {
                assessment_id: row.get(0)?,
                execution_id: row.get(1)?,
                revision: row.get(2)?,
                based_on_revision: row.get(3)?,
                based_on_projection_hash: row.get(4)?,
                command_hash: row.get(5)?,
                projection_hash: row.get(6)?,
                actor_id: row.get(7)?,
                projector_id: row.get(8)?,
                projector_version: row.get(9)?,
                recorded_at: row.get(10)?,
                refinement_json: row.get(11)?,
                resulting_projection_json: row.get(12)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    stored.into_iter().map(decode_record).collect()
}

fn decode_record(
    stored: StoredAssessment,
) -> Result<ProcedureAssessmentRecord, SqliteAssessmentError> {
    Ok(ProcedureAssessmentRecord {
        assessment_id: decode_uuid(&stored.assessment_id)?,
        execution_id: decode_uuid(&stored.execution_id)?,
        revision: decode_revision(&stored.revision)?,
        based_on: ProjectionCursor {
            revision: decode_revision(&stored.based_on_revision)?,
            projection_hash: stored.based_on_projection_hash,
        },
        command_hash: stored.command_hash,
        projection_hash: stored.projection_hash,
        actor_id: decode_uuid(&stored.actor_id)?,
        projector_id: stored.projector_id,
        projector_version: stored.projector_version,
        recorded_at: DateTime::parse_from_rfc3339(&stored.recorded_at)?.with_timezone(&Utc),
        effect_refinements: serde_json::from_str::<Vec<EffectRefinement>>(&stored.refinement_json)?,
        resulting_projection: serde_json::from_str::<ProcedureOperatorProjection>(
            &stored.resulting_projection_json,
        )?,
    })
}

fn encode_revision(revision: u64) -> String {
    format!("{revision:020}")
}

fn decode_revision(value: &str) -> Result<u64, SqliteAssessmentError> {
    if value.len() != 20 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(SqliteAssessmentError::InvalidStoredState("revision"));
    }
    let revision = value
        .parse()
        .map_err(|_| SqliteAssessmentError::InvalidStoredState("revision"))?;
    if revision > MAX_PROJECTION_REVISION {
        return Err(SqliteAssessmentError::InvalidStoredState("revision"));
    }
    Ok(revision)
}

fn decode_uuid(value: &[u8]) -> Result<Uuid, SqliteAssessmentError> {
    let bytes: [u8; 16] = value
        .try_into()
        .map_err(|_| SqliteAssessmentError::InvalidStoredState("UUID"))?;
    let uuid = Uuid::from_bytes(bytes);
    if uuid.get_version_num() != 7 || uuid.get_variant() != Variant::RFC4122 {
        return Err(SqliteAssessmentError::InvalidStoredState("UUIDv7"));
    }
    Ok(uuid)
}

fn encode_time(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Nanos, true)
}

#[cfg(test)]
mod tests {
    use engram_execution::ProcedureEffectVerdict;

    use super::*;
    use crate::procedure_assessments::{
        projection_cursor, ProcedureCompensationProjection, ProcedureLateEvidenceProjection,
        ProcedureOperatorEffect, ProcedureOperatorTermination,
    };

    fn id(last: u8) -> Uuid {
        Uuid::from_bytes([1, 148, 0, 0, 0, 0, 112, 0, 128, 0, 0, 0, 0, 0, 0, last])
    }

    fn revision_zero() -> ProcedureOperatorProjection {
        ProcedureOperatorProjection {
            schema_version: 1,
            revision: 0,
            termination: ProcedureOperatorTermination::SafeStopped {
                cancellation_id: id(3).to_string(),
                evidence_ref: "fixture://safe-stop".to_owned(),
            },
            effect_verdict_at_termination: ProcedureEffectVerdict::Unknown,
            effects: vec![
                ProcedureOperatorEffect {
                    sequence: 1,
                    effect: "held($item)".to_owned(),
                    expected: true,
                    verdict: "UNKNOWN".to_owned(),
                    reason_code: "EFFECT_EVIDENCE_UNRESOLVED".to_owned(),
                    evidence_refs: vec!["fixture://grasp".to_owned()],
                },
                ProcedureOperatorEffect {
                    sequence: 2,
                    effect: "located_in($item,$destination)".to_owned(),
                    expected: true,
                    verdict: "UNKNOWN".to_owned(),
                    reason_code: "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED".to_owned(),
                    evidence_refs: Vec::new(),
                },
            ],
            compensation: ProcedureCompensationProjection {
                needed: "UNKNOWN".to_owned(),
                reason_codes: vec![
                    "EFFECTS_UNRESOLVED".to_owned(),
                    "NO_COMPENSATION_POLICY_DECISION".to_owned(),
                ],
                action_authorized: false,
            },
            late_evidence: ProcedureLateEvidenceProjection {
                apply_as: "APPEND_AND_REPROJECT".to_owned(),
                fresh_authorization_required: true,
                may_change: vec![
                    "EFFECT_VERDICTS".to_owned(),
                    "COMPENSATION_NEEDED".to_owned(),
                    "CURRENT_ASSURANCE".to_owned(),
                ],
                cannot_change: vec![
                    "ACTION_OUTCOME_STATUS".to_owned(),
                    "EXECUTION_HISTORY".to_owned(),
                    "RECORDED_TERMINATION".to_owned(),
                ],
            },
        }
    }

    fn command(root: &ProcedureOperatorProjection) -> AppendAssessmentCommand {
        AppendAssessmentCommand {
            assessment_id: id(5),
            execution_id: id(1),
            based_on: projection_cursor(root).expect("revision zero hashes"),
            effect_refinements: vec![EffectRefinement {
                sequence: 1,
                verdict: ProcedureEffectVerdict::Achieved,
                reason_code: "LATE_EVIDENCE_SUPPORTS_EFFECT".to_owned(),
                evidence_refs: vec!["fixture://grasp".to_owned()],
            }],
        }
    }

    fn provenance() -> AssessmentProvenance {
        AssessmentProvenance {
            actor_id: id(4),
            projector_id: "engram-http/procedure-assessment".to_owned(),
            projector_version: "draft-1".to_owned(),
            recorded_at: "2026-08-06T10:00:00Z"
                .parse()
                .expect("fixture time is valid"),
        }
    }

    #[test]
    fn append_replay_and_latest_share_one_durable_record() {
        let mut journal = SqliteAssessmentJournal::open_in_memory().expect("journal opens");
        let root = revision_zero();
        let command = command(&root);
        let AssessmentAppend::Appended(record) = journal
            .append(&root, &command, &provenance())
            .expect("first command appends")
        else {
            panic!("first command must append");
        };

        assert_eq!(
            journal
                .append(&root, &command, &provenance())
                .expect("identical command replays"),
            AssessmentAppend::Replayed(record.clone())
        );
        let snapshot = journal
            .snapshot(id(1), &root)
            .expect("one snapshot load folds latest");
        assert_eq!(snapshot.records, std::slice::from_ref(&record));
        assert_eq!(snapshot.current, record.resulting_projection);
        assert_eq!(snapshot.cursor.revision, 1);
    }

    #[test]
    fn conflict_stale_cursor_and_mutation_fail_closed() {
        let mut journal = SqliteAssessmentJournal::open_in_memory().expect("journal opens");
        let root = revision_zero();
        let command = command(&root);
        journal
            .append(&root, &command, &provenance())
            .expect("first command appends");

        let mut conflict = command.clone();
        conflict.effect_refinements[0].verdict = ProcedureEffectVerdict::Unknown;
        conflict.effect_refinements[0].reason_code = "LATE_EVIDENCE_INCONCLUSIVE".to_owned();
        assert!(matches!(
            journal.append(&root, &conflict, &provenance()),
            Err(SqliteAssessmentError::Assessment(
                AssessmentError::IdempotencyConflict(_)
            ))
        ));

        let mut stale = command;
        stale.assessment_id = id(6);
        assert!(matches!(
            journal.append(&root, &stale, &provenance()),
            Err(SqliteAssessmentError::Assessment(
                AssessmentError::StaleCursor { .. }
            ))
        ));

        let copy_row = "INSERT INTO procedure_run_assessments (
                assessment_id, execution_id, revision, based_on_revision,
                based_on_projection_hash, command_hash, projection_hash,
                actor_id, projector_id, projector_version, recorded_at,
                refinement_json, resulting_projection_json
             ) SELECT ?1, execution_id, ?2, based_on_revision,
                      based_on_projection_hash, command_hash, projection_hash,
                      actor_id, projector_id, projector_version, recorded_at,
                      refinement_json, resulting_projection_json
               FROM procedure_run_assessments LIMIT 1";
        assert!(journal
            .connection
            .execute(
                copy_row,
                params![id(7).as_bytes().as_slice(), "00000000000000000000"],
            )
            .is_err());
        assert!(journal
            .connection
            .execute(copy_row, params![&[0_u8; 16][..], "00000000000000000002"],)
            .is_err());

        for statement in [
            "UPDATE procedure_run_assessments SET projector_version = 'drift'",
            "DELETE FROM procedure_run_assessments",
        ] {
            let error = journal
                .connection
                .execute(statement, [])
                .expect_err("assessment history is immutable");
            assert!(error
                .to_string()
                .contains("procedure run assessments are immutable"));
        }
        assert_eq!(journal.records(id(1)).expect("record remains").len(), 1);
    }
}
