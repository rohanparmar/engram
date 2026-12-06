//! Bounded, site-scoped deterministic replay planning.

use std::{collections::BTreeSet, error::Error, fmt};

use engram_core::event::{EventValidationError, SchemaAdmission, MAX_CAUSAL_PARENT_IDS};
use engram_replay::{
    plan, ReplayError, ReplayEvent, ReplayLimits, ReplayMode, ReplayPlan, ReplayRequest,
};
use tokio_postgres::{IsolationLevel, Row};
use uuid::{Uuid, Variant};

use crate::events::{encode_schema_receipt, scope_transaction, SiteEventLedger};

const MAX_SITE_REPLAY_EVENTS: usize = 64;
const MAX_SITE_REPLAY_INTERVALS: i64 = 4096;
const MAX_SITE_REPLAY_WIRE_BYTES: usize = 4 * 1024 * 1024;
const MAX_SITE_REPLAY_CAUSAL_EDGES: usize = MAX_SITE_REPLAY_EVENTS * MAX_CAUSAL_PARENT_IDS;
const MAX_SITE_REPLAY_PAIRWISE_RELATIONS: usize =
    MAX_SITE_REPLAY_EVENTS * (MAX_SITE_REPLAY_EVENTS - 1) / 2;
const MAX_SITE_REPLAY_AMBIGUITIES: usize = MAX_SITE_REPLAY_PAIRWISE_RELATIONS;

/// Stable failures at the Hub replay-admission boundary.
pub enum SiteReplayError {
    EmptyEventSet,
    InvalidEventId,
    DuplicateEventId,
    TooManyEvents,
    EventSetTooLarge,
    TooManyClaimIntervals,
    AdmissionProfileMismatch,
    UnsupportedWorldTime,
    IncompleteEventSet,
    InvalidStoredState,
    Database,
    Replay(ReplayError),
}

impl fmt::Debug for SiteReplayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyEventSet => "SiteReplayError::EmptyEventSet",
            Self::InvalidEventId => "SiteReplayError::InvalidEventId",
            Self::DuplicateEventId => "SiteReplayError::DuplicateEventId",
            Self::TooManyEvents => "SiteReplayError::TooManyEvents",
            Self::EventSetTooLarge => "SiteReplayError::EventSetTooLarge",
            Self::TooManyClaimIntervals => "SiteReplayError::TooManyClaimIntervals",
            Self::AdmissionProfileMismatch => "SiteReplayError::AdmissionProfileMismatch",
            Self::UnsupportedWorldTime => "SiteReplayError::UnsupportedWorldTime",
            Self::IncompleteEventSet => "SiteReplayError::IncompleteEventSet",
            Self::InvalidStoredState => "SiteReplayError::InvalidStoredState",
            Self::Database => "SiteReplayError::Database",
            Self::Replay(_) => "SiteReplayError::Replay(<redacted>)",
        })
    }
}

impl fmt::Display for SiteReplayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyEventSet => "site replay event set is empty",
            Self::InvalidEventId => "site replay event ID is invalid",
            Self::DuplicateEventId => "site replay event set contains a duplicate ID",
            Self::TooManyEvents => "site replay event set exceeds 64 events",
            Self::EventSetTooLarge => "site replay exact event bytes exceed 4194304 bytes",
            Self::TooManyClaimIntervals => "site replay exceeds 4096 Claim validity intervals",
            Self::AdmissionProfileMismatch => {
                "site replay admission profile does not match stored provenance"
            }
            Self::UnsupportedWorldTime => "site replay requires canonical Claim validity metadata",
            Self::IncompleteEventSet => "site replay event set is incomplete",
            Self::InvalidStoredState => "site replay stored event state is invalid",
            Self::Database => "site replay database operation failed",
            Self::Replay(_) => "site event replay planning failed",
        })
    }
}

impl Error for SiteReplayError {}

impl SiteEventLedger<'_> {
    /// Plans one fixed, site-scoped set from its exact admitted envelope bytes.
    ///
    /// The bounded metadata preflight and wire read share one read-only,
    /// repeatable-read snapshot. Planning runs only after that snapshot closes.
    /// World-time replay requires canonical Claim validity for each event.
    ///
    /// # Errors
    ///
    /// Returns a stable, non-disclosing error when the request is invalid, any
    /// requested admission sidecar is absent or hidden, stored data is invalid,
    /// the database read fails, or deterministic planning fails.
    pub async fn replay_event_set(
        &mut self,
        event_ids: &[Uuid],
        mode: ReplayMode,
    ) -> Result<ReplayPlan, SiteReplayError> {
        self.replay_at_cut(event_ids, mode, None).await
    }

    /// Bitemporal replay of a bounded, RLS-scoped Event set. Claim metadata
    /// and admission receipts are read from the same repeatable snapshot.
    /// # Errors
    /// Returns a scoped replay error for missing Claim metadata or exceeded replay limits.
    pub async fn replay_at_cut(
        &mut self,
        event_ids: &[Uuid],
        mode: ReplayMode,
        cut: Option<(i128, i128)>,
    ) -> Result<ReplayPlan, SiteReplayError> {
        let event_ids = validate_event_ids(event_ids)?;
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| SiteReplayError::Database)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| SiteReplayError::Database)?;

        let metadata = transaction
            .query_one(
                "SELECT count(*)::bigint,
                        COALESCE(sum(octet_length(protobuf)), 0)::bigint
                 FROM engram.event_admission_records
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND event_id = ANY($1::uuid[])",
                &[&event_ids],
            )
            .await
            .map_err(|_| SiteReplayError::Database)?;
        let visible_count = metadata
            .try_get::<_, i64>(0)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        let total_wire_bytes = metadata
            .try_get::<_, i64>(1)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        let visible_count =
            usize::try_from(visible_count).map_err(|_| SiteReplayError::InvalidStoredState)?;
        let total_wire_bytes =
            usize::try_from(total_wire_bytes).map_err(|_| SiteReplayError::InvalidStoredState)?;

        if visible_count != event_ids.len() {
            transaction
                .rollback()
                .await
                .map_err(|_| SiteReplayError::Database)?;
            return Err(SiteReplayError::IncompleteEventSet);
        }
        if total_wire_bytes > MAX_SITE_REPLAY_WIRE_BYTES {
            transaction
                .rollback()
                .await
                .map_err(|_| SiteReplayError::Database)?;
            return Err(SiteReplayError::EventSetTooLarge);
        }

        let rows = transaction
            .query(
                "SELECT event_id, tenant_id, site_id, protobuf, schema_receipt
                 FROM engram.event_admission_records
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND event_id = ANY($1::uuid[])
                 ORDER BY event_id",
                &[&event_ids],
            )
            .await
            .map_err(|_| SiteReplayError::Database)?;
        let mut replay_events =
            decode_replay_rows(&self.schema_admission, rows, &event_ids, total_wire_bytes)?;
        if mode == ReplayMode::WorldTime || cut.is_some() {
            attach_claim_intervals(&transaction, &event_ids, &mut replay_events).await?;
        }
        transaction
            .commit()
            .await
            .map_err(|_| SiteReplayError::Database)?;
        let request = ReplayRequest::new(
            mode,
            ReplayLimits::new(
                MAX_SITE_REPLAY_EVENTS,
                MAX_SITE_REPLAY_CAUSAL_EDGES,
                MAX_CAUSAL_PARENT_IDS,
                MAX_SITE_REPLAY_PAIRWISE_RELATIONS,
                MAX_SITE_REPLAY_AMBIGUITIES,
            ),
            replay_events,
        );
        plan(match cut {
            Some((w, r)) => request.at_cut(w, r),
            None => request,
        })
        .map_err(map_replay_error)
    }
}

async fn attach_claim_intervals(
    transaction: &tokio_postgres::Transaction<'_>,
    event_ids: &[Uuid],
    replay_events: &mut [ReplayEvent],
) -> Result<(), SiteReplayError> {
    let rows = transaction.query(
        "SELECT DISTINCT ON (source_event_id,valid_from_seconds,valid_from_nanos,valid_until_seconds,valid_until_nanos)
                source_event_id,valid_from_seconds,valid_from_nanos,valid_until_seconds,valid_until_nanos,recorded_at_seconds,recorded_at_nanos
         FROM engram.claims
         WHERE tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id()
               AND claim_contract_version=1 AND source_event_id=ANY($1::uuid[])
         ORDER BY source_event_id,valid_from_seconds,valid_from_nanos,valid_until_seconds,valid_until_nanos,recorded_at_seconds,recorded_at_nanos
         LIMIT $2", &[&event_ids, &(MAX_SITE_REPLAY_INTERVALS+1)]
    ).await.map_err(|_|SiteReplayError::Database)?;
    if i64::try_from(rows.len()).unwrap_or(i64::MAX) > MAX_SITE_REPLAY_INTERVALS {
        return Err(SiteReplayError::TooManyClaimIntervals);
    }
    let mut by_event: std::collections::BTreeMap<_, _> = replay_events
        .iter_mut()
        .map(|e| (Uuid::from_bytes(e.event_id().into_bytes()), e))
        .collect();
    let ns = |seconds: i64, nanos: i32| i128::from(seconds) * 1_000_000_000 + i128::from(nanos);
    for row in rows {
        let id: Uuid = row
            .try_get(0)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        let event = by_event
            .get_mut(&id)
            .ok_or(SiteReplayError::InvalidStoredState)?;
        let end = row
            .get::<_, Option<i64>>(3)
            .zip(row.get::<_, Option<i32>>(4))
            .map(|(s, n)| ns(s, n));
        event
            .add_claim_interval(ns(row.get(1), row.get(2)), end, ns(row.get(5), row.get(6)))
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
    }
    Ok(())
}

fn decode_replay_rows(
    schema_admission: &SchemaAdmission<'_>,
    rows: Vec<Row>,
    event_ids: &[Uuid],
    total_wire_bytes: usize,
) -> Result<Vec<ReplayEvent>, SiteReplayError> {
    if rows.len() != event_ids.len() {
        return Err(SiteReplayError::IncompleteEventSet);
    }

    let mut fetched_ids = BTreeSet::new();
    let mut fetched_wire_bytes = 0_usize;
    let mut replay_events = Vec::with_capacity(rows.len());
    for row in rows {
        let row_event_id = row
            .try_get::<_, Uuid>(0)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        let row_tenant_id = row
            .try_get::<_, Uuid>(1)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        let row_site_id = row
            .try_get::<_, Uuid>(2)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        let exact_wire = row
            .try_get::<_, Vec<u8>>(3)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        let stored_schema_receipt = row
            .try_get::<_, Vec<u8>>(4)
            .map_err(|_| SiteReplayError::InvalidStoredState)?;
        fetched_wire_bytes = fetched_wire_bytes
            .checked_add(exact_wire.len())
            .ok_or(SiteReplayError::InvalidStoredState)?;
        if !fetched_ids.insert(row_event_id) {
            return Err(SiteReplayError::InvalidStoredState);
        }

        let validated = schema_admission
            .decode(&exact_wire)
            .map_err(|error| map_schema_validation_error(&error))?;
        let event = validated.event();
        if decoded_uuid(&event.event_id)? != row_event_id
            || decoded_uuid(&event.tenant_id)? != row_tenant_id
            || decoded_uuid(&event.site_id)? != row_site_id
        {
            return Err(SiteReplayError::InvalidStoredState);
        }
        let current_schema_receipt = encode_schema_receipt(validated.schema_receipt());
        validate_schema_receipt(&stored_schema_receipt, &current_schema_receipt)?;
        replay_events
            .push(ReplayEvent::try_from(event).map_err(|_| SiteReplayError::InvalidStoredState)?);
    }
    if fetched_ids.into_iter().collect::<Vec<_>>() != event_ids
        || fetched_wire_bytes != total_wire_bytes
        || fetched_wire_bytes > MAX_SITE_REPLAY_WIRE_BYTES
    {
        return Err(SiteReplayError::InvalidStoredState);
    }
    Ok(replay_events)
}

fn decoded_uuid(bytes: &[u8]) -> Result<Uuid, SiteReplayError> {
    Uuid::from_slice(bytes).map_err(|_| SiteReplayError::InvalidStoredState)
}

fn map_schema_validation_error(error: &EventValidationError) -> SiteReplayError {
    match error {
        EventValidationError::InvalidSchemaRegistry(_)
        | EventValidationError::UnregisteredSchema(_)
        | EventValidationError::InvalidPayload { .. } => SiteReplayError::AdmissionProfileMismatch,
        _ => SiteReplayError::InvalidStoredState,
    }
}

fn validate_schema_receipt(stored: &[u8], current: &[u8]) -> Result<(), SiteReplayError> {
    if stored.len() != current.len() {
        return Err(SiteReplayError::InvalidStoredState);
    }
    if stored != current {
        return Err(SiteReplayError::AdmissionProfileMismatch);
    }
    Ok(())
}

fn map_replay_error(error: ReplayError) -> SiteReplayError {
    match error {
        ReplayError::UnsupportedWorldTime => SiteReplayError::UnsupportedWorldTime,
        ReplayError::MissingCausalParent { .. } => SiteReplayError::IncompleteEventSet,
        ReplayError::DuplicateEvent { .. }
        | ReplayError::EventEquivocation { .. }
        | ReplayError::MixedScope => SiteReplayError::InvalidStoredState,
        error @ (ReplayError::ResourceLimitExceeded { .. } | ReplayError::CausalCycle { .. }) => {
            SiteReplayError::Replay(error)
        }
    }
}

fn validate_event_ids(event_ids: &[Uuid]) -> Result<Vec<Uuid>, SiteReplayError> {
    if event_ids.is_empty() {
        return Err(SiteReplayError::EmptyEventSet);
    }
    if event_ids.len() > MAX_SITE_REPLAY_EVENTS {
        return Err(SiteReplayError::TooManyEvents);
    }

    let mut fixed_set = BTreeSet::new();
    for event_id in event_ids {
        if event_id.get_version_num() != 7 || event_id.get_variant() != Variant::RFC4122 {
            return Err(SiteReplayError::InvalidEventId);
        }
        if !fixed_set.insert(*event_id) {
            return Err(SiteReplayError::DuplicateEventId);
        }
    }
    Ok(fixed_set.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uuid_v7(sequence: u16) -> uuid::Uuid {
        let mut bytes = [0_u8; 16];
        bytes[..6].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[14..].copy_from_slice(&sequence.to_be_bytes());
        uuid::Uuid::from_bytes(bytes)
    }

    #[test]
    fn fixed_event_set_rejects_invalid_shapes_before_storage_access() {
        assert!(matches!(
            validate_event_ids(&[]),
            Err(SiteReplayError::EmptyEventSet)
        ));
        assert!(matches!(
            validate_event_ids(&[uuid::Uuid::nil()]),
            Err(SiteReplayError::InvalidEventId)
        ));
        let mut wrong_variant = uuid_v7(2).into_bytes();
        wrong_variant[8] = 0;
        assert!(matches!(
            validate_event_ids(&[uuid::Uuid::from_bytes(wrong_variant)]),
            Err(SiteReplayError::InvalidEventId)
        ));

        let duplicate = uuid_v7(1);
        assert!(matches!(
            validate_event_ids(&[duplicate, duplicate]),
            Err(SiteReplayError::DuplicateEventId)
        ));

        let too_many = (0..=64).map(uuid_v7).collect::<Vec<_>>();
        assert!(matches!(
            validate_event_ids(&too_many),
            Err(SiteReplayError::TooManyEvents)
        ));

        let maximum = (0..64).map(uuid_v7).collect::<Vec<_>>();
        assert_eq!(
            validate_event_ids(&maximum).expect("64 IDs are within the fixed bound"),
            maximum
        );
    }

    #[test]
    fn missing_claim_interval_maps_to_world_time_error() {
        assert!(matches!(
            map_replay_error(ReplayError::UnsupportedWorldTime),
            SiteReplayError::UnsupportedWorldTime
        ));
    }

    #[test]
    fn fixed_event_set_is_canonicalized_for_snapshot_queries() {
        let first = uuid_v7(1);
        let second = uuid_v7(2);

        assert_eq!(
            validate_event_ids(&[second, first]).expect("fixed set is valid"),
            vec![first, second]
        );
    }

    #[test]
    fn missing_parent_diagnostics_collapse_at_the_site_boundary() {
        let event_id = engram_replay::EventId::from_bytes([1; 16]);
        let parent_event_id = engram_replay::EventId::from_bytes([2; 16]);

        assert!(matches!(
            map_replay_error(ReplayError::MissingCausalParent {
                event_id,
                parent_event_id,
            }),
            SiteReplayError::IncompleteEventSet
        ));
    }

    #[test]
    fn schema_profile_errors_are_distinct_from_corrupt_stored_state() {
        let unavailable = engram_core::event::EventValidationError::UnregisteredSchema(
            engram_core::event::OwnedEventSchemaKey {
                event_type: "secret-event-type".to_owned(),
                payload_type_url: "secret-payload-type".to_owned(),
                schema_version: "secret-version".to_owned(),
            },
        );
        assert!(matches!(
            map_schema_validation_error(&unavailable),
            SiteReplayError::AdmissionProfileMismatch
        ));
        assert!(matches!(
            map_schema_validation_error(&EventValidationError::DecodeFailed(
                engram_core::event::WireViolation::ProstDecode,
            )),
            SiteReplayError::InvalidStoredState
        ));

        let current_receipt = [0x22; 161];
        assert!(validate_schema_receipt(&current_receipt, &current_receipt).is_ok());
        let different_receipt = [0x33; 161];
        assert!(matches!(
            validate_schema_receipt(&different_receipt, &current_receipt),
            Err(SiteReplayError::AdmissionProfileMismatch)
        ));
        assert!(matches!(
            validate_schema_receipt(&current_receipt[..160], &current_receipt),
            Err(SiteReplayError::InvalidStoredState)
        ));
    }

    #[test]
    fn remaining_core_errors_have_explicit_site_classifications() {
        use engram_replay::ReplayResource;

        let event_id = engram_replay::EventId::from_bytes([1; 16]);
        let other_id = engram_replay::EventId::from_bytes([2; 16]);
        for error in [
            ReplayError::DuplicateEvent { event_id },
            ReplayError::EventEquivocation { event_id },
            ReplayError::MixedScope,
        ] {
            assert!(matches!(
                map_replay_error(error),
                SiteReplayError::InvalidStoredState
            ));
        }
        assert!(matches!(
            map_replay_error(ReplayError::MissingCausalParent {
                event_id,
                parent_event_id: other_id,
            }),
            SiteReplayError::IncompleteEventSet
        ));
        assert!(matches!(
            map_replay_error(ReplayError::ResourceLimitExceeded {
                resource: ReplayResource::Events,
                limit: 64,
            }),
            SiteReplayError::Replay(_)
        ));
        assert!(matches!(
            map_replay_error(ReplayError::CausalCycle {
                cycle: vec![event_id, event_id],
            }),
            SiteReplayError::Replay(_)
        ));
    }
}
