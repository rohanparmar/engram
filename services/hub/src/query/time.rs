//! Exact bitemporal Claim queries over canonical-v1 Hub history.

use std::fmt::{self, Debug, Formatter, Write};

use engram_core::claim::{Claim, ExactTimestamp};
use engram_core::entity::{ClaimId, EntityId};
use engram_query::time::{
    ClaimTimeQuery, HistoricalDiffQuery, RecordTimeSelector, WorldTimeSelector,
};
use tokio_postgres::types::ToSql;
use uuid::Uuid;

use crate::claims::postgres::{
    canonical_claim_select_columns, claim_from_row, map_db_error, scope_transaction,
};
use crate::claims::{ClaimStore, ClaimStoreError, PageLimit};

const CANONICAL_V1_QUERY_BASE: &str = concat!(
    "SELECT ",
    canonical_claim_select_columns!(),
    "
     FROM engram.claims AS candidate
     WHERE candidate.tenant_id = engram.current_tenant_id()
       AND candidate.site_id = engram.current_site_id()
       AND candidate.claim_contract_version = 1
       AND candidate.subject_entity_id = $1
       AND candidate.predicate = $2
       AND EXISTS (
            SELECT 1
              FROM engram.entities AS visible_subject
             WHERE visible_subject.tenant_id = engram.current_tenant_id()
               AND visible_subject.site_id = engram.current_site_id()
               AND visible_subject.entity_id = candidate.subject_entity_id
       )
       AND (
            candidate.object_entity_id IS NULL
            OR EXISTS (
                SELECT 1
                  FROM engram.entities AS visible_object
                 WHERE visible_object.tenant_id = engram.current_tenant_id()
                   AND visible_object.site_id = engram.current_site_id()
                   AND visible_object.entity_id = candidate.object_entity_id
            )
       )"
);

/// Exact basis of every record-time decision returned by this candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordTimeBasis {
    /// Immutable database stamp assigned before the inserting transaction commits.
    DatabasePreCommitRecorderStamp,
}

impl ClaimStore {
    /// Queries one independently selected world and recorder-time timeline.
    ///
    /// Relational timestamp/range predicates select the indexed candidate set;
    /// exact seconds/nanoseconds predicates then remove projection false
    /// positives before canonical Claim rehydration.
    ///
    /// The returned page explicitly reports
    /// [`RecordTimeBasis::DatabasePreCommitRecorderStamp`]. It is not a
    /// commit-final durable-knowledge snapshot and must not be used as one.
    ///
    /// # Errors
    ///
    /// Fails closed if query execution or exact canonical-v1 rehydration fails.
    pub async fn query_bitemporal_claims(
        &mut self,
        query: &ClaimTimeQuery,
        cursor: Option<TimeCursor>,
        limit: PageLimit,
    ) -> Result<BitemporalClaimPage, ClaimStoreError> {
        let plan = build_timeline_plan(query, cursor, limit)?;
        let page = execute_claim_page(self, plan, limit).await?;
        Ok(BitemporalClaimPage::new(page.claims, page.next_cursor))
    }

    /// Lists Claims recorder-stamped in `(earlier_record_as_of, later_record_as_of]`.
    ///
    /// Canonical Claims are append-only. This concrete diff therefore returns
    /// newly recorded Claims and never fabricates removals or exact legacy-v0
    /// timestamps. Generic in-memory set comparison remains available from
    /// `engram_query::time::HistoricalSetDiff` for arbitrary snapshots.
    /// The returned page explicitly reports the pre-commit recorder-stamp
    /// basis and does not claim commit-final knowledge time.
    ///
    /// # Errors
    ///
    /// Fails closed if query execution or exact canonical-v1 rehydration fails.
    pub async fn diff_bitemporal_claims(
        &mut self,
        query: &HistoricalDiffQuery,
        cursor: Option<TimeCursor>,
        limit: PageLimit,
    ) -> Result<HistoricalClaimDiffPage, ClaimStoreError> {
        let plan = build_diff_plan(query, cursor, limit)?;
        let page = execute_claim_page(self, plan, limit).await?;
        Ok(HistoricalClaimDiffPage::new(page.claims, page.next_cursor))
    }
}

/// Opaque exclusive cursor for Claim-ID-ordered temporal pages.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct TimeCursor(ClaimId);

impl TimeCursor {
    #[must_use]
    pub const fn new(claim_id: ClaimId) -> Self {
        Self(claim_id)
    }
}

impl Debug for TimeCursor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("TimeCursor")
            .field(&"[REDACTED]")
            .finish()
    }
}

/// One bounded page of exact canonical-v1 Claims.
pub struct BitemporalClaimPage {
    claims: Vec<Claim>,
    next_cursor: Option<TimeCursor>,
    record_time_basis: RecordTimeBasis,
}

impl BitemporalClaimPage {
    fn new(claims: Vec<Claim>, next_cursor: Option<TimeCursor>) -> Self {
        Self {
            claims,
            next_cursor,
            record_time_basis: RecordTimeBasis::DatabasePreCommitRecorderStamp,
        }
    }

    #[must_use]
    pub fn claims(&self) -> &[Claim] {
        &self.claims
    }

    #[must_use]
    pub const fn next_cursor(&self) -> Option<TimeCursor> {
        self.next_cursor
    }

    /// Makes the candidate's non-commit-final recorder-time semantics explicit.
    #[must_use]
    pub const fn record_time_basis(&self) -> RecordTimeBasis {
        self.record_time_basis
    }
}

impl Debug for BitemporalClaimPage {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BitemporalClaimPage")
            .field("claims", &"[REDACTED]")
            .field("next_cursor", &self.next_cursor)
            .field("record_time_basis", &self.record_time_basis)
            .finish()
    }
}

/// One bounded page of Claims recorder-stamped in an exact open-closed window.
pub struct HistoricalClaimDiffPage {
    recorded_claims: Vec<Claim>,
    next_cursor: Option<TimeCursor>,
    record_time_basis: RecordTimeBasis,
}

impl HistoricalClaimDiffPage {
    fn new(recorded_claims: Vec<Claim>, next_cursor: Option<TimeCursor>) -> Self {
        Self {
            recorded_claims,
            next_cursor,
            record_time_basis: RecordTimeBasis::DatabasePreCommitRecorderStamp,
        }
    }

    #[must_use]
    pub fn recorded_claims(&self) -> &[Claim] {
        &self.recorded_claims
    }

    #[must_use]
    pub const fn next_cursor(&self) -> Option<TimeCursor> {
        self.next_cursor
    }

    /// Makes the candidate's non-commit-final recorder-time semantics explicit.
    #[must_use]
    pub const fn record_time_basis(&self) -> RecordTimeBasis {
        self.record_time_basis
    }
}

impl Debug for HistoricalClaimDiffPage {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HistoricalClaimDiffPage")
            .field("recorded_claims", &"[REDACTED]")
            .field("next_cursor", &self.next_cursor)
            .field("record_time_basis", &self.record_time_basis)
            .finish()
    }
}

struct ClaimQueryPlan {
    sql: String,
    parameters: Vec<Box<dyn ToSql + Sync>>,
}

struct StoredClaimPage {
    claims: Vec<Claim>,
    next_cursor: Option<TimeCursor>,
}

fn build_timeline_plan(
    query: &ClaimTimeQuery,
    cursor: Option<TimeCursor>,
    limit: PageLimit,
) -> Result<ClaimQueryPlan, ClaimStoreError> {
    let mut plan = base_plan(query.subject(), query.predicate().as_str());
    push_world_filter(&mut plan, query.world())?;
    if let RecordTimeSelector::AsOf(recorded_at) = query.record() {
        push_record_as_of(&mut plan, recorded_at.timestamp())?;
    }
    finish_plan(&mut plan, cursor, limit);
    Ok(plan)
}

fn build_diff_plan(
    query: &HistoricalDiffQuery,
    cursor: Option<TimeCursor>,
    limit: PageLimit,
) -> Result<ClaimQueryPlan, ClaimStoreError> {
    let mut plan = base_plan(query.subject(), query.predicate().as_str());
    push_world_filter(&mut plan, query.world())?;
    push_record_window(
        &mut plan,
        query.from_recorded_as_of().timestamp(),
        query.to_recorded_as_of().timestamp(),
    )?;
    finish_plan(&mut plan, cursor, limit);
    Ok(plan)
}

fn base_plan(subject: EntityId, predicate: &str) -> ClaimQueryPlan {
    ClaimQueryPlan {
        sql: CANONICAL_V1_QUERY_BASE.to_owned(),
        parameters: vec![
            Box::new(Uuid::from_bytes(subject.into_bytes())),
            Box::new(predicate.to_owned()),
        ],
    }
}

fn push_world_filter(
    plan: &mut ClaimQueryPlan,
    selector: WorldTimeSelector,
) -> Result<(), ClaimStoreError> {
    match selector {
        WorldTimeSelector::Any => {}
        WorldTimeSelector::At(timestamp) => {
            let seconds = push_parameter(plan, timestamp.seconds());
            let nanos = push_parameter(plan, timestamp_nanos(timestamp)?);
            write!(
                plan.sql,
                "
       AND valid_time @> engram.protobuf_timestamp_projection(${seconds}::bigint, ${nanos}::integer)
       AND (valid_from_seconds, valid_from_nanos) <= (${seconds}::bigint, ${nanos}::integer)
       AND (
            valid_until_seconds IS NULL
            OR (valid_until_seconds, valid_until_nanos) > (${seconds}::bigint, ${nanos}::integer)
       )"
            )
            .expect("writing to String cannot fail");
        }
        WorldTimeSelector::Overlaps(interval) => {
            let start = interval.start();
            let end = interval.end();
            let start_seconds = push_parameter(plan, start.seconds());
            let start_nanos = push_parameter(plan, timestamp_nanos(start)?);
            let end_seconds = push_parameter(plan, end.map(ExactTimestamp::seconds));
            let end_nanos = push_parameter(plan, end.map(timestamp_nanos).transpose()?);
            write!(
                plan.sql,
                "
       AND valid_time && tstzrange(
            engram.protobuf_timestamp_projection(${start_seconds}::bigint, ${start_nanos}::integer),
            CASE WHEN ${end_seconds}::bigint IS NULL THEN NULL
                 ELSE engram.protobuf_timestamp_upper_projection(${end_seconds}::bigint, ${end_nanos}::integer)
            END,
            '[)'
       )
       AND (
            ${end_seconds}::bigint IS NULL
            OR (valid_from_seconds, valid_from_nanos) < (${end_seconds}::bigint, ${end_nanos}::integer)
       )
       AND (
            valid_until_seconds IS NULL
            OR (valid_until_seconds, valid_until_nanos) > (${start_seconds}::bigint, ${start_nanos}::integer)
       )"
            )
            .expect("writing to String cannot fail");
        }
    }
    Ok(())
}

fn push_record_as_of(
    plan: &mut ClaimQueryPlan,
    timestamp: ExactTimestamp,
) -> Result<(), ClaimStoreError> {
    let seconds = push_parameter(plan, timestamp.seconds());
    let nanos = push_parameter(plan, timestamp_nanos(timestamp)?);
    write!(
        plan.sql,
        "
       AND recorded_at <= engram.protobuf_timestamp_projection(${seconds}::bigint, ${nanos}::integer)
       AND (recorded_at_seconds, recorded_at_nanos) <= (${seconds}::bigint, ${nanos}::integer)"
    )
    .expect("writing to String cannot fail");
    Ok(())
}

fn push_record_window(
    plan: &mut ClaimQueryPlan,
    earlier_record_as_of: ExactTimestamp,
    later_record_as_of: ExactTimestamp,
) -> Result<(), ClaimStoreError> {
    let earlier_seconds = push_parameter(plan, earlier_record_as_of.seconds());
    let earlier_nanos = push_parameter(plan, timestamp_nanos(earlier_record_as_of)?);
    let later_seconds = push_parameter(plan, later_record_as_of.seconds());
    let later_nanos = push_parameter(plan, timestamp_nanos(later_record_as_of)?);
    write!(
        plan.sql,
        "
       AND recorded_at > engram.protobuf_timestamp_projection(${earlier_seconds}::bigint, ${earlier_nanos}::integer)
       AND (recorded_at_seconds, recorded_at_nanos) > (${earlier_seconds}::bigint, ${earlier_nanos}::integer)
       AND recorded_at <= engram.protobuf_timestamp_projection(${later_seconds}::bigint, ${later_nanos}::integer)
       AND (recorded_at_seconds, recorded_at_nanos) <= (${later_seconds}::bigint, ${later_nanos}::integer)"
    )
    .expect("writing to String cannot fail");
    Ok(())
}

fn finish_plan(plan: &mut ClaimQueryPlan, cursor: Option<TimeCursor>, limit: PageLimit) {
    let cursor = cursor.map(|value| Uuid::from_bytes(value.0.into_bytes()));
    let cursor_parameter = push_parameter(plan, cursor);
    let fetch_limit = i64::from(limit.get()) + 1;
    let limit_parameter = push_parameter(plan, fetch_limit);
    write!(
        plan.sql,
        "
       AND (${cursor_parameter}::uuid IS NULL OR claim_id > ${cursor_parameter}::uuid)
     ORDER BY claim_id
     LIMIT ${limit_parameter}::bigint"
    )
    .expect("writing to String cannot fail");
}

fn push_parameter<T>(plan: &mut ClaimQueryPlan, value: T) -> usize
where
    T: ToSql + Sync + 'static,
{
    plan.parameters.push(Box::new(value));
    plan.parameters.len()
}

async fn execute_claim_page(
    store: &mut ClaimStore,
    plan: ClaimQueryPlan,
    limit: PageLimit,
) -> Result<StoredClaimPage, ClaimStoreError> {
    let transaction = store.client.transaction().await.map_err(map_db_error)?;
    scope_transaction(&transaction, &store.context).await?;
    let parameters = plan
        .parameters
        .iter()
        .map(AsRef::as_ref)
        .collect::<Vec<_>>();
    let mut rows = transaction
        .query(&plan.sql, &parameters)
        .await
        .map_err(map_db_error)?;
    let has_next_page = rows.len() > usize::from(limit.get());
    if has_next_page {
        rows.truncate(usize::from(limit.get()));
    }
    let claims = rows
        .iter()
        .map(claim_from_row)
        .collect::<Result<Vec<_>, _>>()?;
    let next_cursor = if has_next_page {
        claims.last().map(Claim::claim_id).map(TimeCursor::new)
    } else {
        None
    };
    transaction.commit().await.map_err(map_db_error)?;
    Ok(StoredClaimPage {
        claims,
        next_cursor,
    })
}

fn timestamp_nanos(timestamp: ExactTimestamp) -> Result<i32, ClaimStoreError> {
    i32::try_from(timestamp.nanos()).map_err(|_| ClaimStoreError::InvalidRequest)
}

#[cfg(test)]
mod tests {
    use engram_core::claim::{ExactTimestamp, Predicate, RecordedTime, WorldValidInterval};
    use engram_core::entity::{ClaimId, EntityId};
    use engram_query::time::{
        ClaimTimeQuery, HistoricalDiffQuery, RecordTimeSelector, WorldTimeSelector,
    };
    use uuid::Uuid;

    use super::{build_diff_plan, build_timeline_plan, TimeCursor};
    use crate::claims::PageLimit;

    fn uuid(value: u8) -> Uuid {
        let mut bytes = [0_u8; 16];
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[15] = value;
        Uuid::from_bytes(bytes)
    }

    fn timestamp(seconds: i64, nanos: u32) -> ExactTimestamp {
        ExactTimestamp::new(seconds, nanos).expect("exact timestamp")
    }

    fn query(world: WorldTimeSelector, record: RecordTimeSelector) -> ClaimTimeQuery {
        ClaimTimeQuery::new(
            EntityId::from_bytes(*uuid(1).as_bytes()).expect("UUIDv7 Entity ID"),
            Predicate::new("owned_by").expect("predicate"),
            world,
            record,
        )
    }

    fn limit() -> PageLimit {
        PageLimit::new(16).expect("bounded limit")
    }

    #[test]
    fn world_at_uses_indexable_range_then_exact_nanosecond_refinement() {
        let plan = build_timeline_plan(
            &query(
                WorldTimeSelector::world_at(timestamp(100, 123)),
                RecordTimeSelector::Any,
            ),
            None,
            limit(),
        )
        .expect("plan");

        assert!(plan.sql.contains("valid_time @>"));
        assert!(plan
            .sql
            .contains("(valid_from_seconds, valid_from_nanos) <="));
        assert!(plan
            .sql
            .contains("(valid_until_seconds, valid_until_nanos) >"));
        assert!(plan.sql.contains("claim_contract_version = 1"));
    }

    #[test]
    fn overlap_uses_indexable_range_then_exact_half_open_refinement() {
        let interval = WorldValidInterval::new(timestamp(100, 123), Some(timestamp(200, 456)))
            .expect("interval");
        let plan = build_timeline_plan(
            &query(
                WorldTimeSelector::overlapping(interval),
                RecordTimeSelector::Any,
            ),
            None,
            limit(),
        )
        .expect("plan");

        assert!(plan.sql.contains("valid_time && tstzrange"));
        assert!(plan.sql.contains("protobuf_timestamp_upper_projection"));
        assert!(plan
            .sql
            .contains("(valid_from_seconds, valid_from_nanos) <"));
        assert!(plan
            .sql
            .contains("(valid_until_seconds, valid_until_nanos) >"));
    }

    #[test]
    fn record_snapshot_and_diff_use_exact_open_closed_endpoints() {
        let snapshot = build_timeline_plan(
            &query(
                WorldTimeSelector::Any,
                RecordTimeSelector::recorded_as_of(RecordedTime::new(timestamp(300, 789))),
            ),
            None,
            limit(),
        )
        .expect("snapshot plan");
        assert!(snapshot.sql.contains("recorded_at <="));
        assert!(snapshot
            .sql
            .contains("(recorded_at_seconds, recorded_at_nanos) <="));

        let diff = HistoricalDiffQuery::new(
            EntityId::from_bytes(*uuid(1).as_bytes()).expect("UUIDv7 Entity ID"),
            Predicate::new("owned_by").expect("predicate"),
            WorldTimeSelector::Any,
            RecordedTime::new(timestamp(400, 1)),
            RecordedTime::new(timestamp(500, 2)),
        )
        .expect("ordered diff");
        let plan = build_diff_plan(&diff, None, limit()).expect("diff plan");
        assert!(plan.sql.contains("recorded_at >"));
        assert!(plan.sql.contains("recorded_at <="));
        assert!(plan
            .sql
            .contains("(recorded_at_seconds, recorded_at_nanos) >"));
        assert!(plan
            .sql
            .contains("(recorded_at_seconds, recorded_at_nanos) <="));
    }

    #[test]
    fn pages_are_parameterized_id_ordered_and_buffer_only_seventeen() {
        let claim_id = ClaimId::from_bytes(*uuid(9).as_bytes()).expect("UUIDv7 Claim ID");
        let plan = build_timeline_plan(
            &query(WorldTimeSelector::Any, RecordTimeSelector::Any),
            Some(TimeCursor::new(claim_id)),
            limit(),
        )
        .expect("plan");

        assert!(plan.sql.contains("candidate.subject_entity_id = $1"));
        assert!(plan.sql.contains("candidate.predicate = $2"));
        assert!(plan.sql.contains("FROM engram.entities AS visible_subject"));
        assert!(plan
            .sql
            .contains("visible_subject.entity_id = candidate.subject_entity_id"));
        assert!(plan.sql.contains("candidate.object_entity_id IS NULL"));
        assert!(plan.sql.contains("FROM engram.entities AS visible_object"));
        assert!(plan
            .sql
            .contains("visible_object.entity_id = candidate.object_entity_id"));
        assert!(plan.sql.contains("ORDER BY claim_id"));
        assert!(plan.sql.contains("LIMIT $4::bigint"));
        assert_eq!(plan.parameters.len(), 4);
    }

    #[test]
    fn temporal_cursor_keeps_claim_identity_private() {
        let claim_id = ClaimId::from_bytes(*uuid(9).as_bytes()).expect("UUIDv7 Claim ID");
        let debug = format!("{:?}", TimeCursor::new(claim_id));

        assert!(!debug.contains("00000000"));
        assert!(debug.contains("REDACTED"));
    }

    #[test]
    fn response_basis_never_claims_commit_final_knowledge_time() {
        assert_eq!(
            super::RecordTimeBasis::DatabasePreCommitRecorderStamp,
            super::BitemporalClaimPage::new(Vec::new(), None).record_time_basis()
        );
        assert_eq!(
            super::RecordTimeBasis::DatabasePreCommitRecorderStamp,
            super::HistoricalClaimDiffPage::new(Vec::new(), None).record_time_basis()
        );
    }
}
