//! Bounded, redacted Hub synchronization facts for the local Inspector.
//!
//! This module reads durable local-development observations only. A sync head
//! is not a heartbeat, so this projection intentionally does not infer robot
//! connectivity, Edge backlog, disk pressure, degraded mode, or authority.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Display, Formatter};

use chrono::{DateTime, Utc};
use tokio_postgres::{Row, Transaction};
use uuid::{Uuid, Variant};

use crate::events::EventAppendReason;

const MAX_FLEET_ROBOTS: u64 = 256;
const MAX_SYNC_HEADS: u64 = 256;
const MAX_RESULT_ROWS: usize = 512;
const MAX_SYNC_HISTORY_ROWS_PER_DOMAIN: u64 = 16_384;
const SYNC_HISTORY_ROW_FETCH_LIMIT: i64 = 16_385;
const MAX_EVENT_ERROR_RESULTS: usize = 64;
const EVENT_ERROR_RESULT_FETCH_LIMIT: usize = MAX_EVENT_ERROR_RESULTS + 1;

/// Stable failures for the bounded synchronization Inspector read model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncInspectorReadError {
    /// `PostgreSQL` failed the read.
    Database,
    /// Durable rows violated the expected local schema invariants.
    InvalidStoredState,
    /// The scoped fleet exceeds the bounded Draft projection.
    ResourceLimit,
}

impl Display for SyncInspectorReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Database => "synchronization Inspector database read failed",
            Self::InvalidStoredState => "synchronization Inspector stored state is invalid",
            Self::ResourceLimit => {
                "synchronization Inspector read exceeded its bounded result limit"
            }
        })
    }
}

impl Error for SyncInspectorReadError {}

impl From<tokio_postgres::Error> for SyncInspectorReadError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

/// Optional active manifest facts joined to one robot without decoding its wire.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncManifestSnapshot {
    pub manifest_version: String,
    pub activation_generation: u64,
    pub registered_at: DateTime<Utc>,
    pub integrity_verified: bool,
}

/// Durable Event result counts for one robot boot.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SyncEventResultCounts {
    pub accepted: u64,
    pub duplicate: u64,
    pub rejected: u64,
    pub quarantined: u64,
}

/// Status of one rejected or quarantined Event result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncEventErrorStatus {
    Rejected,
    Quarantined,
}

impl SyncEventErrorStatus {
    /// Returns the stable public-contract code for this status.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Rejected => "REJECTED",
            Self::Quarantined => "QUARANTINED",
        }
    }

    /// Returns the stable presentation ordering for status groups.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Rejected => 0,
            Self::Quarantined => 1,
        }
    }
}

/// One bounded reason-code group from the latest Event results.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncEventErrorGroup {
    pub status: SyncEventErrorStatus,
    pub reason_code: EventAppendReason,
    pub recent_occurrence_count: u64,
    pub latest_result_persisted_at: DateTime<Utc>,
}

/// Latest bounded rejected/quarantined Event-result reasons for one exact boot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncEventErrorDrilldown {
    pub robot_id: Uuid,
    pub robot_boot_id: Uuid,
    pub included_error_count: u64,
    pub more_errors_available: bool,
    pub groups: Vec<SyncEventErrorGroup>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SyncEventErrorRow {
    message_id: Vec<u8>,
    input_index: i16,
    persisted_at: DateTime<Utc>,
    status: SyncEventErrorStatus,
    reason_code: EventAppendReason,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ProjectedEventErrors {
    included_error_count: u64,
    more_errors_available: bool,
    groups: Vec<SyncEventErrorGroup>,
}

/// Durable Hub-side Evidence transfer lifecycle counts for one robot boot.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SyncEvidenceCounts {
    pub tickets: u64,
    pub upload_observations: u64,
    pub durability_receipts: u64,
    pub tickets_without_upload_observation: u64,
    pub uploads_without_durability_receipt: u64,
}

/// One current Hub synchronization head and its bounded aggregate history.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RobotBootSyncSnapshot {
    pub robot_boot_id: Uuid,
    pub active_session_id: Uuid,
    pub active_session_epoch: u64,
    pub session_count: u64,
    pub selected_protocol_version: String,
    pub active_session_opened_at: DateTime<Utc>,
    /// Exact head mutation time; never a heartbeat or last-seen claim.
    pub head_updated_at: DateTime<Utc>,
    pub cursor_receipt_id: Uuid,
    pub resolved_through_source_sequence: Option<u64>,
    pub durable_watermark: Option<u64>,
    pub event_batch_operation_count: u64,
    pub event_results: SyncEventResultCounts,
    pub latest_result_persisted_at: Option<DateTime<Utc>>,
    pub evidence: SyncEvidenceCounts,
    pub latest_ticket_issued_at: Option<DateTime<Utc>>,
    pub latest_upload_verified_at: Option<DateTime<Utc>>,
    pub latest_durability_persisted_at: Option<DateTime<Utc>>,
}

impl RobotBootSyncSnapshot {
    /// Whether the stored watermark is beyond the stored contiguous prefix.
    #[must_use]
    pub const fn durable_beyond_contiguous_prefix(&self) -> bool {
        match (
            self.resolved_through_source_sequence,
            self.durable_watermark,
        ) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(resolved), Some(watermark)) => watermark > resolved,
        }
    }
}

/// One scoped robot, including manifest-only and sync-only fleet members.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RobotSyncSnapshot {
    pub robot_id: Uuid,
    pub active_manifest: Option<SyncManifestSnapshot>,
    pub boots: Vec<RobotBootSyncSnapshot>,
}

/// Lists a bounded, deterministic synchronization projection in one scoped transaction.
///
/// The caller owns transaction isolation, read-only mode, and RLS context setup.
///
/// # Errors
///
/// Returns [`SyncInspectorReadError`] for database, resource, or stored-state failures.
pub async fn list_sync_inspector_snapshots_in_scoped_transaction(
    transaction: &Transaction<'_>,
) -> Result<Vec<RobotSyncSnapshot>, SyncInspectorReadError> {
    let bounds = transaction
        .query_one(SYNC_INDEX_BOUNDS_QUERY, &[&SYNC_HISTORY_ROW_FETCH_LIMIT])
        .await?;
    let history_counts = [
        exact_u64(bounds.get(2))?,
        exact_u64(bounds.get(3))?,
        exact_u64(bounds.get(4))?,
        exact_u64(bounds.get(5))?,
        exact_u64(bounds.get(6))?,
        exact_u64(bounds.get(7))?,
    ];
    if exact_u64(bounds.get(0))? > MAX_FLEET_ROBOTS
        || exact_u64(bounds.get(1))? > MAX_SYNC_HEADS
        || !sync_history_within_bounds(history_counts)
    {
        return Err(SyncInspectorReadError::ResourceLimit);
    }

    let rows = transaction.query(SYNC_INDEX_QUERY, &[]).await?;
    if rows.len() > MAX_RESULT_ROWS {
        return Err(SyncInspectorReadError::ResourceLimit);
    }
    snapshots_from_rows(&rows)
}

fn sync_history_within_bounds(history_counts: [u64; 6]) -> bool {
    history_counts
        .into_iter()
        .all(|count| count <= MAX_SYNC_HISTORY_ROWS_PER_DOMAIN)
}

/// Reads the bounded rejected/quarantined Event-result reasons for one exact, visible boot.
///
/// The caller owns capability admission, transaction isolation, and RLS context setup. A
/// missing or RLS-hidden head is deliberately indistinguishable from any other missing boot.
///
/// # Errors
///
/// Returns [`SyncInspectorReadError`] for database, resource, or stored-state failures.
pub async fn read_sync_event_errors_in_scoped_transaction(
    transaction: &Transaction<'_>,
    robot_id: Uuid,
    robot_boot_id: Uuid,
) -> Result<Option<SyncEventErrorDrilldown>, SyncInspectorReadError> {
    let robot_id = checked_uuid(robot_id)?;
    let robot_boot_id = checked_uuid(robot_boot_id)?;
    if transaction
        .query_opt(SYNC_EVENT_ERROR_BOOT_QUERY, &[&robot_id, &robot_boot_id])
        .await?
        .is_none()
    {
        return Ok(None);
    }

    let purpose = transaction
        .query_one("SELECT engram.current_purpose()", &[])
        .await?
        .get::<_, Option<String>>(0)
        .ok_or(SyncInspectorReadError::Database)?;
    let rows = transaction
        .query(
            SYNC_EVENT_ERROR_QUERY,
            &[&robot_id, &robot_boot_id, &purpose],
        )
        .await?;
    if rows.len() > EVENT_ERROR_RESULT_FETCH_LIMIT {
        return Err(SyncInspectorReadError::ResourceLimit);
    }
    let rows = rows
        .iter()
        .map(event_error_row_from_row)
        .collect::<Result<Vec<_>, _>>()?;
    let projection = project_event_error_rows(rows)?;
    Ok(Some(SyncEventErrorDrilldown {
        robot_id,
        robot_boot_id,
        included_error_count: projection.included_error_count,
        more_errors_available: projection.more_errors_available,
        groups: projection.groups,
    }))
}

const SYNC_EVENT_ERROR_BOOT_QUERY: &str = "SELECT 1
         FROM engram.hub_sync_heads AS head
        WHERE head.tenant_id = engram.current_tenant_id()
          AND head.site_id = engram.current_site_id()
          AND head.robot_id = $1
          AND head.robot_boot_id = $2
        LIMIT 1";

pub const SYNC_EVENT_ERROR_QUERY: &str = "WITH purpose_rows AS (
        (SELECT result.message_id,
                result.input_index,
                result.persisted_at,
                result.result_status,
                result.reason_code
           FROM engram.hub_sync_event_results AS result
          WHERE result.tenant_id = engram.current_tenant_id()
            AND result.site_id = engram.current_site_id()
            AND result.purpose_scope[1] = $3::text
            AND result.robot_id = $1
            AND result.robot_boot_id = $2
            AND result.result_status IN ('REJECTED', 'QUARANTINED')
          ORDER BY result.persisted_at DESC,
                   result.message_id DESC,
                   result.input_index DESC
          LIMIT 65)
        UNION ALL
        (SELECT result.message_id,
                result.input_index,
                result.persisted_at,
                result.result_status,
                result.reason_code
           FROM engram.hub_sync_event_results AS result
          WHERE result.tenant_id = engram.current_tenant_id()
            AND result.site_id = engram.current_site_id()
            AND $3::text <> '*'
            AND result.purpose_scope[1] = '*'
            AND result.robot_id = $1
            AND result.robot_boot_id = $2
            AND result.result_status IN ('REJECTED', 'QUARANTINED')
          ORDER BY result.persisted_at DESC,
                   result.message_id DESC,
                   result.input_index DESC
          LIMIT 65)
     )
      SELECT message_id, input_index, persisted_at, result_status, reason_code
        FROM purpose_rows
       ORDER BY persisted_at DESC, message_id DESC, input_index DESC
       LIMIT 65";

pub const SYNC_INDEX_BOUNDS_QUERY: &str = "WITH heads AS MATERIALIZED (
         SELECT scoped_head.tenant_id, scoped_head.site_id,
                scoped_head.robot_id, scoped_head.robot_boot_id
           FROM (
               (SELECT head.tenant_id, head.site_id, head.robot_id,
                       head.robot_boot_id
                  FROM engram.hub_sync_heads AS head
                 WHERE head.tenant_id = engram.current_tenant_id()
                   AND head.site_id = engram.current_site_id()
                   AND head.purpose_scope[1] = engram.current_purpose()
                 LIMIT 257)
               UNION ALL
               (SELECT head.tenant_id, head.site_id, head.robot_id,
                       head.robot_boot_id
                  FROM engram.hub_sync_heads AS head
                 WHERE head.tenant_id = engram.current_tenant_id()
                   AND head.site_id = engram.current_site_id()
                   AND engram.current_purpose() <> '*'
                   AND head.purpose_scope[1] = '*'
                 LIMIT 257)
           ) AS scoped_head
          ORDER BY scoped_head.robot_id, scoped_head.robot_boot_id
          LIMIT 257
     ), manifest_keys AS MATERIALIZED (
         SELECT scoped_manifest.robot_id
           FROM (
               (SELECT active.robot_id
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND active.purpose_scope[1] = engram.current_purpose()
                 ORDER BY active.robot_id
                 LIMIT 257)
               UNION ALL
               (SELECT active.robot_id
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND engram.current_purpose() <> '*'
                   AND active.purpose_scope[1] = '*'
                 ORDER BY active.robot_id
                 LIMIT 257)
           ) AS scoped_manifest
          ORDER BY scoped_manifest.robot_id
          LIMIT 257
     ), fleet AS (
         SELECT fleet_union.robot_id
           FROM (
               SELECT manifest.robot_id FROM manifest_keys AS manifest
               UNION
               SELECT head.robot_id FROM heads AS head
           ) AS fleet_union
          ORDER BY fleet_union.robot_id
          LIMIT 257
     ), sessions AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_sync_sessions AS session
             ON session.tenant_id = head.tenant_id
            AND session.site_id = head.site_id
            AND session.robot_id = head.robot_id
            AND session.robot_boot_id = head.robot_boot_id
          WHERE session.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), operations AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_sync_operations AS operation
             ON operation.tenant_id = head.tenant_id
            AND operation.site_id = head.site_id
            AND operation.robot_id = head.robot_id
            AND operation.robot_boot_id = head.robot_boot_id
          WHERE operation.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), event_results AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_sync_event_results AS result
             ON result.tenant_id = head.tenant_id
            AND result.site_id = head.site_id
            AND result.robot_id = head.robot_id
            AND result.robot_boot_id = head.robot_boot_id
          WHERE result.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), tickets AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_evidence_upload_tickets AS ticket
             ON ticket.tenant_id = head.tenant_id
            AND ticket.site_id = head.site_id
            AND ticket.robot_id = head.robot_id
            AND ticket.robot_boot_id = head.robot_boot_id
          WHERE ticket.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), observations AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_evidence_upload_observations AS observation
             ON observation.tenant_id = head.tenant_id
            AND observation.site_id = head.site_id
            AND observation.robot_id = head.robot_id
            AND observation.robot_boot_id = head.robot_boot_id
          WHERE observation.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     ), receipts AS MATERIALIZED (
         SELECT 1
           FROM heads AS head
           JOIN engram.hub_evidence_durability_receipts AS receipt
             ON receipt.tenant_id = head.tenant_id
            AND receipt.site_id = head.site_id
            AND receipt.robot_id = head.robot_id
            AND receipt.robot_boot_id = head.robot_boot_id
          WHERE receipt.purpose_scope[1] IN (engram.current_purpose(), '*')
          LIMIT $1
     )
     SELECT (SELECT count(*)::text FROM fleet),
            (SELECT count(*)::text FROM heads),
            (SELECT count(*)::text FROM sessions),
            (SELECT count(*)::text FROM operations),
            (SELECT count(*)::text FROM event_results),
            (SELECT count(*)::text FROM tickets),
            (SELECT count(*)::text FROM observations),
            (SELECT count(*)::text FROM receipts)";

const SYNC_INDEX_QUERY: &str = "WITH manifest_pointers AS MATERIALIZED (
         SELECT scoped_manifest.tenant_id, scoped_manifest.site_id,
                scoped_manifest.robot_id,
                scoped_manifest.active_manifest_version,
                scoped_manifest.activation_generation
           FROM (
               (SELECT active.tenant_id, active.site_id, active.robot_id,
                       active.active_manifest_version,
                       active.activation_generation
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND active.purpose_scope[1] = engram.current_purpose()
                 ORDER BY active.robot_id
                 LIMIT 257)
               UNION ALL
               (SELECT active.tenant_id, active.site_id, active.robot_id,
                       active.active_manifest_version,
                       active.activation_generation
                  FROM engram.robot_manifest_active AS active
                 WHERE active.tenant_id = engram.current_tenant_id()
                   AND active.site_id = engram.current_site_id()
                   AND engram.current_purpose() <> '*'
                   AND active.purpose_scope[1] = '*'
                 ORDER BY active.robot_id
                 LIMIT 257)
           ) AS scoped_manifest
          ORDER BY scoped_manifest.robot_id
          LIMIT 257
     ), manifests AS (
         SELECT active.tenant_id, active.site_id, active.robot_id,
                active.active_manifest_version,
                active.activation_generation::text,
                version.registered_at, version.integrity_verified
           FROM manifest_pointers AS active
           JOIN engram.robot_manifest_versions AS version
             ON version.tenant_id = active.tenant_id
            AND version.site_id = active.site_id
            AND version.robot_id = active.robot_id
            AND version.manifest_version = active.active_manifest_version
     ), heads AS MATERIALIZED (
         SELECT scoped_head.tenant_id, scoped_head.site_id,
                scoped_head.robot_id, scoped_head.robot_boot_id,
                scoped_head.active_session_id,
                scoped_head.active_session_epoch,
                scoped_head.cursor_receipt_id,
                scoped_head.resolved_through_source_sequence,
                scoped_head.durable_watermark, scoped_head.updated_at
           FROM (
               SELECT head.tenant_id, head.site_id, head.robot_id,
                      head.robot_boot_id, head.active_session_id,
                      head.active_session_epoch, head.cursor_receipt_id,
                      head.resolved_through_source_sequence,
                      head.durable_watermark, head.updated_at
                 FROM engram.hub_sync_heads AS head
                WHERE head.tenant_id = engram.current_tenant_id()
                  AND head.site_id = engram.current_site_id()
                  AND head.purpose_scope[1] = engram.current_purpose()
               UNION ALL
               SELECT head.tenant_id, head.site_id, head.robot_id,
                      head.robot_boot_id, head.active_session_id,
                      head.active_session_epoch, head.cursor_receipt_id,
                      head.resolved_through_source_sequence,
                      head.durable_watermark, head.updated_at
                 FROM engram.hub_sync_heads AS head
                WHERE head.tenant_id = engram.current_tenant_id()
                  AND head.site_id = engram.current_site_id()
                  AND engram.current_purpose() <> '*'
                  AND head.purpose_scope[1] = '*'
           ) AS scoped_head
     ), sessions AS MATERIALIZED (
         SELECT session.tenant_id, session.site_id, session.robot_id,
                session.robot_boot_id, session.session_id,
                session.session_epoch, session.selected_protocol_version,
                session.opened_at
           FROM heads AS head
           JOIN engram.hub_sync_sessions AS session
             ON session.tenant_id = head.tenant_id
            AND session.site_id = head.site_id
            AND session.robot_id = head.robot_id
            AND session.robot_boot_id = head.robot_boot_id
          WHERE session.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), session_counts AS (
         SELECT session.tenant_id, session.site_id, session.robot_id,
                session.robot_boot_id, count(*)::text AS session_count
           FROM sessions AS session
          GROUP BY session.tenant_id, session.site_id,
                   session.robot_id, session.robot_boot_id
     ), operations AS MATERIALIZED (
         SELECT operation.tenant_id, operation.site_id, operation.robot_id,
                operation.robot_boot_id
           FROM heads AS head
           JOIN engram.hub_sync_operations AS operation
             ON operation.tenant_id = head.tenant_id
            AND operation.site_id = head.site_id
            AND operation.robot_id = head.robot_id
            AND operation.robot_boot_id = head.robot_boot_id
          WHERE operation.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), event_batch_operation_counts AS (
         SELECT operation.tenant_id, operation.site_id, operation.robot_id,
                operation.robot_boot_id,
                count(*)::text AS event_batch_operation_count
           FROM operations AS operation
          GROUP BY operation.tenant_id, operation.site_id,
                   operation.robot_id, operation.robot_boot_id
     ), event_results AS MATERIALIZED (
         SELECT result.tenant_id, result.site_id, result.robot_id,
                result.robot_boot_id, result.result_status,
                result.persisted_at
           FROM heads AS head
           JOIN engram.hub_sync_event_results AS result
             ON result.tenant_id = head.tenant_id
            AND result.site_id = head.site_id
            AND result.robot_id = head.robot_id
            AND result.robot_boot_id = head.robot_boot_id
          WHERE result.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), event_counts AS (
         SELECT result.tenant_id, result.site_id, result.robot_id,
                result.robot_boot_id,
                count(*) FILTER (WHERE result.result_status = 'ACCEPTED')::text
                    AS accepted_count,
                count(*) FILTER (WHERE result.result_status = 'DUPLICATE')::text
                    AS duplicate_count,
                count(*) FILTER (WHERE result.result_status = 'REJECTED')::text
                    AS rejected_count,
                count(*) FILTER (WHERE result.result_status = 'QUARANTINED')::text
                    AS quarantined_count,
                max(result.persisted_at) AS latest_result_persisted_at
           FROM event_results AS result
          GROUP BY result.tenant_id, result.site_id,
                   result.robot_id, result.robot_boot_id
     ), tickets AS MATERIALIZED (
         SELECT ticket.tenant_id, ticket.site_id, ticket.robot_id,
                ticket.robot_boot_id, ticket.ticket_id, ticket.issued_at
           FROM heads AS head
           JOIN engram.hub_evidence_upload_tickets AS ticket
             ON ticket.tenant_id = head.tenant_id
            AND ticket.site_id = head.site_id
            AND ticket.robot_id = head.robot_id
            AND ticket.robot_boot_id = head.robot_boot_id
          WHERE ticket.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), observations AS MATERIALIZED (
         SELECT observation.tenant_id, observation.site_id, observation.robot_id,
                observation.robot_boot_id, observation.ticket_id,
                observation.verified_at
           FROM heads AS head
           JOIN engram.hub_evidence_upload_observations AS observation
             ON observation.tenant_id = head.tenant_id
            AND observation.site_id = head.site_id
            AND observation.robot_id = head.robot_id
            AND observation.robot_boot_id = head.robot_boot_id
          WHERE observation.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), receipts AS MATERIALIZED (
         SELECT receipt.tenant_id, receipt.site_id, receipt.robot_id,
                receipt.robot_boot_id, receipt.ticket_id, receipt.persisted_at
           FROM heads AS head
           JOIN engram.hub_evidence_durability_receipts AS receipt
             ON receipt.tenant_id = head.tenant_id
            AND receipt.site_id = head.site_id
            AND receipt.robot_id = head.robot_id
            AND receipt.robot_boot_id = head.robot_boot_id
          WHERE receipt.purpose_scope[1] IN (engram.current_purpose(), '*')
     ), ticket_counts AS (
         SELECT ticket.tenant_id, ticket.site_id, ticket.robot_id,
                ticket.robot_boot_id, count(*)::text AS ticket_count,
                count(*) FILTER (WHERE observation.ticket_id IS NULL)::text
                    AS tickets_without_observation_count,
                max(ticket.issued_at) AS latest_ticket_issued_at
           FROM tickets AS ticket
           LEFT JOIN observations AS observation
             ON observation.tenant_id = ticket.tenant_id
            AND observation.site_id = ticket.site_id
            AND observation.robot_id = ticket.robot_id
            AND observation.robot_boot_id = ticket.robot_boot_id
            AND observation.ticket_id = ticket.ticket_id
          GROUP BY ticket.tenant_id, ticket.site_id,
                   ticket.robot_id, ticket.robot_boot_id
     ), observation_counts AS (
         SELECT observation.tenant_id, observation.site_id, observation.robot_id,
                observation.robot_boot_id,
                count(*)::text AS observation_count,
                count(*) FILTER (WHERE receipt.ticket_id IS NULL)::text
                    AS observations_without_receipt_count,
                max(observation.verified_at) AS latest_upload_verified_at
           FROM observations AS observation
           LEFT JOIN receipts AS receipt
             ON receipt.tenant_id = observation.tenant_id
            AND receipt.site_id = observation.site_id
            AND receipt.robot_id = observation.robot_id
            AND receipt.robot_boot_id = observation.robot_boot_id
            AND receipt.ticket_id = observation.ticket_id
          GROUP BY observation.tenant_id, observation.site_id,
                   observation.robot_id, observation.robot_boot_id
     ), receipt_counts AS (
         SELECT receipt.tenant_id, receipt.site_id, receipt.robot_id,
                receipt.robot_boot_id, count(*)::text AS receipt_count,
                max(receipt.persisted_at) AS latest_durability_persisted_at
           FROM receipts AS receipt
          GROUP BY receipt.tenant_id, receipt.site_id,
                   receipt.robot_id, receipt.robot_boot_id
     )
     SELECT COALESCE(manifest.robot_id, head.robot_id) AS robot_id,
            manifest.active_manifest_version,
            manifest.activation_generation,
            manifest.registered_at,
            manifest.integrity_verified,
            head.robot_boot_id,
            head.active_session_id,
            head.active_session_epoch::text,
            session_counts.session_count,
            active_session.selected_protocol_version,
            active_session.opened_at AS active_session_opened_at,
            head.updated_at AS head_updated_at,
            head.cursor_receipt_id,
            head.resolved_through_source_sequence::text,
            head.durable_watermark::text,
            COALESCE(event_batch_operation_counts.event_batch_operation_count, '0')
                AS event_batch_operation_count,
            COALESCE(event_counts.accepted_count, '0') AS accepted_count,
            COALESCE(event_counts.duplicate_count, '0') AS duplicate_count,
            COALESCE(event_counts.rejected_count, '0') AS rejected_count,
            COALESCE(event_counts.quarantined_count, '0') AS quarantined_count,
            event_counts.latest_result_persisted_at,
            COALESCE(ticket_counts.ticket_count, '0') AS ticket_count,
            COALESCE(observation_counts.observation_count, '0') AS observation_count,
            COALESCE(receipt_counts.receipt_count, '0') AS receipt_count,
            COALESCE(ticket_counts.tickets_without_observation_count, '0')
                AS tickets_without_observation_count,
            COALESCE(observation_counts.observations_without_receipt_count, '0')
                AS observations_without_receipt_count,
            ticket_counts.latest_ticket_issued_at,
            observation_counts.latest_upload_verified_at,
            receipt_counts.latest_durability_persisted_at
       FROM manifests AS manifest
       FULL OUTER JOIN heads AS head
         ON head.tenant_id = manifest.tenant_id
        AND head.site_id = manifest.site_id
        AND head.robot_id = manifest.robot_id
       LEFT JOIN sessions AS active_session
         ON active_session.tenant_id = head.tenant_id
        AND active_session.site_id = head.site_id
        AND active_session.robot_id = head.robot_id
        AND active_session.robot_boot_id = head.robot_boot_id
        AND active_session.session_id = head.active_session_id
        AND active_session.session_epoch = head.active_session_epoch
       LEFT JOIN session_counts
         ON session_counts.tenant_id = head.tenant_id
        AND session_counts.site_id = head.site_id
        AND session_counts.robot_id = head.robot_id
        AND session_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN event_batch_operation_counts
         ON event_batch_operation_counts.tenant_id = head.tenant_id
        AND event_batch_operation_counts.site_id = head.site_id
        AND event_batch_operation_counts.robot_id = head.robot_id
        AND event_batch_operation_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN event_counts
         ON event_counts.tenant_id = head.tenant_id
        AND event_counts.site_id = head.site_id
        AND event_counts.robot_id = head.robot_id
        AND event_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN ticket_counts
         ON ticket_counts.tenant_id = head.tenant_id
        AND ticket_counts.site_id = head.site_id
        AND ticket_counts.robot_id = head.robot_id
        AND ticket_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN observation_counts
         ON observation_counts.tenant_id = head.tenant_id
        AND observation_counts.site_id = head.site_id
        AND observation_counts.robot_id = head.robot_id
        AND observation_counts.robot_boot_id = head.robot_boot_id
       LEFT JOIN receipt_counts
         ON receipt_counts.tenant_id = head.tenant_id
        AND receipt_counts.site_id = head.site_id
        AND receipt_counts.robot_id = head.robot_id
        AND receipt_counts.robot_boot_id = head.robot_boot_id
      ORDER BY COALESCE(manifest.robot_id, head.robot_id),
               head.robot_boot_id NULLS FIRST";

fn event_error_row_from_row(row: &Row) -> Result<SyncEventErrorRow, SyncInspectorReadError> {
    let message_id: Vec<u8> = row.get("message_id");
    let input_index: i16 = row.get("input_index");
    if !(1..=64).contains(&message_id.len()) || !(0..=63).contains(&input_index) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    let status = match row.get::<_, String>("result_status").as_str() {
        "REJECTED" => SyncEventErrorStatus::Rejected,
        "QUARANTINED" => SyncEventErrorStatus::Quarantined,
        _ => return Err(SyncInspectorReadError::InvalidStoredState),
    };
    let reason_code = parse_event_error_reason(
        row.get::<_, Option<String>>("reason_code")
            .as_deref()
            .ok_or(SyncInspectorReadError::InvalidStoredState)?,
    )?;
    Ok(SyncEventErrorRow {
        message_id,
        input_index,
        persisted_at: row.get("persisted_at"),
        status,
        reason_code,
    })
}

fn parse_event_error_reason(value: &str) -> Result<EventAppendReason, SyncInspectorReadError> {
    EventAppendReason::from_code(value).ok_or(SyncInspectorReadError::InvalidStoredState)
}

fn project_event_error_rows(
    mut rows: Vec<SyncEventErrorRow>,
) -> Result<ProjectedEventErrors, SyncInspectorReadError> {
    rows.sort_by(|left, right| {
        right
            .persisted_at
            .cmp(&left.persisted_at)
            .then_with(|| right.message_id.cmp(&left.message_id))
            .then_with(|| right.input_index.cmp(&left.input_index))
    });
    let more_errors_available = rows.len() > MAX_EVENT_ERROR_RESULTS;
    rows.truncate(MAX_EVENT_ERROR_RESULTS);
    let included_error_count =
        u64::try_from(rows.len()).map_err(|_| SyncInspectorReadError::InvalidStoredState)?;
    let mut groups = Vec::new();
    for row in rows {
        if let Some(group) = groups.iter_mut().find(|group: &&mut SyncEventErrorGroup| {
            group.status == row.status && group.reason_code == row.reason_code
        }) {
            group.recent_occurrence_count = group
                .recent_occurrence_count
                .checked_add(1)
                .ok_or(SyncInspectorReadError::InvalidStoredState)?;
            if row.persisted_at > group.latest_result_persisted_at {
                group.latest_result_persisted_at = row.persisted_at;
            }
        } else {
            groups.push(SyncEventErrorGroup {
                status: row.status,
                reason_code: row.reason_code,
                recent_occurrence_count: 1,
                latest_result_persisted_at: row.persisted_at,
            });
        }
    }
    groups.sort_by(|left, right| {
        right
            .latest_result_persisted_at
            .cmp(&left.latest_result_persisted_at)
            .then_with(|| left.status.rank().cmp(&right.status.rank()))
            .then_with(|| left.reason_code.rank().cmp(&right.reason_code.rank()))
    });
    Ok(ProjectedEventErrors {
        included_error_count,
        more_errors_available,
        groups,
    })
}

fn snapshots_from_rows(rows: &[Row]) -> Result<Vec<RobotSyncSnapshot>, SyncInspectorReadError> {
    let mut robots = BTreeMap::<Uuid, RobotSyncSnapshot>::new();
    for row in rows {
        let robot_id = checked_uuid(row.get("robot_id"))?;
        let manifest = manifest_from_row(row)?;
        let entry = robots.entry(robot_id).or_insert_with(|| RobotSyncSnapshot {
            robot_id,
            active_manifest: manifest.clone(),
            boots: Vec::new(),
        });
        if entry.active_manifest != manifest {
            return Err(SyncInspectorReadError::InvalidStoredState);
        }
        if row.get::<_, Option<Uuid>>("robot_boot_id").is_some() {
            entry.boots.push(boot_from_row(row)?);
        }
    }
    Ok(robots.into_values().collect())
}

fn manifest_from_row(row: &Row) -> Result<Option<SyncManifestSnapshot>, SyncInspectorReadError> {
    let version: Option<String> = row.get("active_manifest_version");
    let generation: Option<String> = row.get("activation_generation");
    let registered_at: Option<DateTime<Utc>> = row.get("registered_at");
    let integrity_verified: Option<bool> = row.get("integrity_verified");
    match (version, generation, registered_at, integrity_verified) {
        (None, None, None, None) => Ok(None),
        (Some(version), Some(generation), Some(registered_at), Some(false)) => {
            Ok(Some(SyncManifestSnapshot {
                manifest_version: nonempty(version)?,
                activation_generation: exact_u64(&generation)?,
                registered_at,
                integrity_verified: false,
            }))
        }
        _ => Err(SyncInspectorReadError::InvalidStoredState),
    }
}

fn boot_from_row(row: &Row) -> Result<RobotBootSyncSnapshot, SyncInspectorReadError> {
    let robot_boot_id = required_uuid(row, "robot_boot_id")?;
    let active_session_id = required_uuid(row, "active_session_id")?;
    let cursor_receipt_id = required_uuid(row, "cursor_receipt_id")?;
    let resolved_text: Option<String> = row.get("resolved_through_source_sequence");
    let watermark_text: Option<String> = row.get("durable_watermark");
    let resolved = optional_u64(resolved_text.as_deref())?;
    let watermark = optional_u64(watermark_text.as_deref())?;
    if resolved.is_some_and(|value| watermark.is_none_or(|durable| durable < value)) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    Ok(RobotBootSyncSnapshot {
        robot_boot_id,
        active_session_id,
        active_session_epoch: required_u64(row, "active_session_epoch")?,
        session_count: required_u64(row, "session_count")?,
        selected_protocol_version: nonempty(required(row, "selected_protocol_version")?)?,
        active_session_opened_at: required(row, "active_session_opened_at")?,
        head_updated_at: required(row, "head_updated_at")?,
        cursor_receipt_id,
        resolved_through_source_sequence: resolved,
        durable_watermark: watermark,
        event_batch_operation_count: required_u64(row, "event_batch_operation_count")?,
        event_results: SyncEventResultCounts {
            accepted: required_u64(row, "accepted_count")?,
            duplicate: required_u64(row, "duplicate_count")?,
            rejected: required_u64(row, "rejected_count")?,
            quarantined: required_u64(row, "quarantined_count")?,
        },
        latest_result_persisted_at: row.get("latest_result_persisted_at"),
        evidence: SyncEvidenceCounts {
            tickets: required_u64(row, "ticket_count")?,
            upload_observations: required_u64(row, "observation_count")?,
            durability_receipts: required_u64(row, "receipt_count")?,
            tickets_without_upload_observation: required_u64(
                row,
                "tickets_without_observation_count",
            )?,
            uploads_without_durability_receipt: required_u64(
                row,
                "observations_without_receipt_count",
            )?,
        },
        latest_ticket_issued_at: row.get("latest_ticket_issued_at"),
        latest_upload_verified_at: row.get("latest_upload_verified_at"),
        latest_durability_persisted_at: row.get("latest_durability_persisted_at"),
    })
}

fn required<T>(row: &Row, name: &str) -> Result<T, SyncInspectorReadError>
where
    T: tokio_postgres::types::FromSqlOwned,
{
    row.get::<_, Option<T>>(name)
        .ok_or(SyncInspectorReadError::InvalidStoredState)
}

fn required_uuid(row: &Row, name: &str) -> Result<Uuid, SyncInspectorReadError> {
    checked_uuid(required(row, name)?)
}

fn required_u64(row: &Row, name: &str) -> Result<u64, SyncInspectorReadError> {
    exact_u64(&required::<String>(row, name)?)
}

fn optional_u64(value: Option<&str>) -> Result<Option<u64>, SyncInspectorReadError> {
    value.map(exact_u64).transpose()
}

fn checked_uuid(value: Uuid) -> Result<Uuid, SyncInspectorReadError> {
    if value.get_variant() == Variant::RFC4122 && value.get_version_num() == 7 {
        Ok(value)
    } else {
        Err(SyncInspectorReadError::InvalidStoredState)
    }
}

fn exact_u64(value: &str) -> Result<u64, SyncInspectorReadError> {
    if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
        return Err(SyncInspectorReadError::InvalidStoredState);
    }
    value
        .parse()
        .map_err(|_| SyncInspectorReadError::InvalidStoredState)
}

fn nonempty(value: String) -> Result<String, SyncInspectorReadError> {
    if value.is_empty() || value.trim() != value {
        Err(SyncInspectorReadError::InvalidStoredState)
    } else {
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_u64_rejects_noncanonical_or_out_of_range_values() {
        assert_eq!(exact_u64("0").unwrap(), 0);
        assert_eq!(exact_u64("18446744073709551615").unwrap(), u64::MAX);
        for invalid in ["", "00", "01", "-1", "18446744073709551616"] {
            assert_eq!(
                exact_u64(invalid),
                Err(SyncInspectorReadError::InvalidStoredState)
            );
        }
    }

    #[test]
    fn every_sync_history_domain_enforces_the_same_exact_boundary() {
        let at_limit = [MAX_SYNC_HISTORY_ROWS_PER_DOMAIN; 6];
        assert!(sync_history_within_bounds(at_limit));

        for domain in 0..at_limit.len() {
            let mut over_limit = at_limit;
            over_limit[domain] += 1;
            assert!(
                !sync_history_within_bounds(over_limit),
                "history domain {domain} accepted the 16,385th row"
            );
        }
    }

    #[test]
    fn fleet_manifest_inputs_are_capped_before_union_and_exact_aggregation() {
        let exact_branch = "active.purpose_scope[1] = engram.current_purpose()";
        let wildcard_branch =
            "engram.current_purpose() <> '*'\n                   AND active.purpose_scope[1] = '*'";
        for query in [SYNC_INDEX_BOUNDS_QUERY, SYNC_INDEX_QUERY] {
            assert!(query.contains(exact_branch));
            assert!(query.contains(wildcard_branch));
            assert!(
                query.contains("FROM engram.robot_manifest_active AS active")
                    && query.contains("LIMIT 257"),
                "manifest inputs must be capped before fleet composition"
            );
        }
    }

    #[test]
    fn durable_gap_is_diagnostic_only() {
        let base = RobotBootSyncSnapshot {
            robot_boot_id: Uuid::now_v7(),
            active_session_id: Uuid::now_v7(),
            active_session_epoch: 1,
            session_count: 1,
            selected_protocol_version: "engram.sync.v1".to_owned(),
            active_session_opened_at: Utc::now(),
            head_updated_at: Utc::now(),
            cursor_receipt_id: Uuid::now_v7(),
            resolved_through_source_sequence: Some(4),
            durable_watermark: Some(7),
            event_batch_operation_count: 1,
            event_results: SyncEventResultCounts::default(),
            latest_result_persisted_at: None,
            evidence: SyncEvidenceCounts::default(),
            latest_ticket_issued_at: None,
            latest_upload_verified_at: None,
            latest_durability_persisted_at: None,
        };
        assert!(base.durable_beyond_contiguous_prefix());
        let contiguous = RobotBootSyncSnapshot {
            durable_watermark: Some(4),
            ..base
        };
        assert!(!contiguous.durable_beyond_contiguous_prefix());
    }

    #[test]
    fn event_error_projection_keeps_latest_64_and_groups_only_safe_reasons() {
        let persisted_at = Utc::now();
        let mut rows = Vec::new();
        for message_byte in 0..65 {
            rows.push(SyncEventErrorRow {
                message_id: vec![u8::try_from(message_byte).unwrap()],
                input_index: 0,
                persisted_at,
                status: SyncEventErrorStatus::Rejected,
                reason_code: EventAppendReason::InvalidEnvelope,
            });
        }
        rows.reverse();
        rows[0].reason_code = EventAppendReason::UnknownSchema;
        rows[1].status = SyncEventErrorStatus::Quarantined;

        let projection = project_event_error_rows(rows).unwrap();

        assert_eq!(projection.included_error_count, 64);
        assert!(projection.more_errors_available);
        assert_eq!(projection.groups.len(), 3);
        assert_eq!(
            projection.groups[0].reason_code,
            EventAppendReason::InvalidEnvelope
        );
        assert_eq!(projection.groups[0].recent_occurrence_count, 62);
        assert_eq!(
            projection.groups[1].reason_code,
            EventAppendReason::UnknownSchema
        );
        assert_eq!(projection.groups[1].recent_occurrence_count, 1);
        assert_eq!(
            projection.groups[2].status,
            SyncEventErrorStatus::Quarantined
        );
        assert_eq!(projection.groups[2].recent_occurrence_count, 1);
    }

    #[test]
    fn event_error_groups_sort_by_latest_then_status_then_reason() {
        let persisted_at = Utc::now();
        let rows = vec![
            SyncEventErrorRow {
                message_id: vec![3],
                input_index: 0,
                persisted_at,
                status: SyncEventErrorStatus::Quarantined,
                reason_code: EventAppendReason::UnknownSchema,
            },
            SyncEventErrorRow {
                message_id: vec![2],
                input_index: 0,
                persisted_at,
                status: SyncEventErrorStatus::Rejected,
                reason_code: EventAppendReason::IdentityConflict,
            },
            SyncEventErrorRow {
                message_id: vec![1],
                input_index: 0,
                persisted_at: persisted_at - chrono::Duration::seconds(1),
                status: SyncEventErrorStatus::Rejected,
                reason_code: EventAppendReason::InvalidEnvelope,
            },
        ];

        let projection = project_event_error_rows(rows).unwrap();

        assert_eq!(
            projection
                .groups
                .iter()
                .map(|group| (group.status, group.reason_code))
                .collect::<Vec<_>>(),
            vec![
                (
                    SyncEventErrorStatus::Rejected,
                    EventAppendReason::IdentityConflict
                ),
                (
                    SyncEventErrorStatus::Quarantined,
                    EventAppendReason::UnknownSchema
                ),
                (
                    SyncEventErrorStatus::Rejected,
                    EventAppendReason::InvalidEnvelope
                ),
            ]
        );
    }

    #[test]
    fn event_error_reason_parser_accepts_only_append_reasons() {
        for (code, reason) in [
            ("INVALID_ENVELOPE", EventAppendReason::InvalidEnvelope),
            ("UNKNOWN_SCHEMA", EventAppendReason::UnknownSchema),
            (
                "INTEGRITY_OR_SOURCE_REJECTED",
                EventAppendReason::IntegrityOrSourceRejected,
            ),
            ("SCOPE_MISMATCH", EventAppendReason::ScopeMismatch),
            ("STALE_POLICY_MATCH", EventAppendReason::StalePolicyMatch),
            ("IDENTITY_CONFLICT", EventAppendReason::IdentityConflict),
        ] {
            assert_eq!(parse_event_error_reason(code), Ok(reason));
        }
        for code in ["", "SECRET_DIGEST", "PRIVATE_MESSAGE", "INVALID_ENVELOPE "] {
            assert_eq!(
                parse_event_error_reason(code),
                Err(SyncInspectorReadError::InvalidStoredState)
            );
        }
    }
}
