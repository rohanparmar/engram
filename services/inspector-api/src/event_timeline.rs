//! Bounded fixed-snapshot event timeline composition for the local Inspector.
//!
//! Continuations exclude later arrivals only while the current scoped boot
//! remains within 64 events and 4 MiB of exact Protobuf. Crossing either bound
//! fails closed with the shared resource-limit response; million-event cursors
//! require a future ingestion-ordinal design.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use engram_core::event::MAX_CAUSAL_PARENT_IDS;
use engram_core::proto::EventEnvelope;
use engram_ledger::{EdgeLedger, LedgerError, StoredEvent, MAX_BOUNDED_REPLAY_EVENTS};
use engram_replay::{
    plan, EventId, ReplayAmbiguityReason, ReplayEvent, ReplayLimits, ReplayMode, ReplayRequest,
    ReplayTieBreaker,
};
use prost::Message;
use serde::{Deserialize, Serialize};
use uuid::{Uuid, Variant, Version};

use crate::event_evidence::{constant_time_eq, valid_local_capability};

const CAPABILITY_HASH_CONTEXT: &str = "engram.local-event-timeline.read-capability.v1";
const CURSOR_KEY_CONTEXT: &str = "engram.local-event-timeline.cursor-key.v1";
const MEMBER_KEY_CONTEXT: &str = "engram.local-event-timeline.snapshot-member-key.v1";
const SNAPSHOT_KEY_CONTEXT: &str = "engram.local-event-timeline.snapshot-key.v1";
const CURSOR_MAC_DOMAIN: &[u8] = b"engram.local-event-timeline.cursor-mac.v1\0";
const MEMBER_TOKEN_DOMAIN: &[u8] = b"engram.local-event-timeline.snapshot-member.v1\0";
const SNAPSHOT_DIGEST_DOMAIN: &[u8] = b"engram.local-event-timeline.snapshot.v1\0";
const CONFIGURATION_ID_CONTEXT: &str = "engram.local-event-timeline.configuration-id.v1";
const CURSOR_VERSION: &str = "v1";
const CURSOR_SCHEMA: u8 = 1;
const MAX_CURSOR_BYTES: usize = 8_192;
pub(crate) const MAX_RAW_QUERY_BYTES: usize = 12 * 1_024;
const MAX_EVENT_TYPE_BYTES: usize = 1_024;
const PAGE_SIZE: usize = 16;
const CURSOR_TTL_SECONDS: i64 = 15 * 60;
const MAX_PAIRWISE_RELATIONS: usize =
    MAX_BOUNDED_REPLAY_EVENTS * (MAX_BOUNDED_REPLAY_EVENTS - 1) / 2;
const MAX_CAUSAL_EDGES: usize = MAX_BOUNDED_REPLAY_EVENTS * MAX_CAUSAL_PARENT_IDS;
const MIN_TIMESTAMP_NS: i128 = -62_135_596_800_000_000_000;
const MAX_TIMESTAMP_NS: i128 = 253_402_300_799_999_999_999;

/// Server-owned local capability and independent cursor signer.
pub(crate) struct EventTimeline {
    capability_hash: [u8; 32],
    cursor_key: [u8; 32],
    member_key: [u8; 32],
    snapshot_key: [u8; 32],
    scope: TimelineScope,
    configuration_id: String,
    clock: Arc<dyn TimelineClock>,
}

trait TimelineClock: Send + Sync {
    fn unix_seconds(&self) -> Result<i64, TimelineError>;
}

struct SystemTimelineClock;

impl TimelineClock for SystemTimelineClock {
    fn unix_seconds(&self) -> Result<i64, TimelineError> {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| TimelineError::ClockUnavailable)?;
        i64::try_from(elapsed.as_secs()).map_err(|_| TimelineError::ClockUnavailable)
    }
}

struct TimelineScope {
    tenant_id: [u8; 16],
    site_id: [u8; 16],
    principal_id: [u8; 16],
    purpose: String,
}

impl TimelineScope {
    fn parse(
        tenant_id: &str,
        site_id: &str,
        principal_id: &str,
        purpose: &str,
    ) -> Result<Self, &'static str> {
        let tenant_id = parse_configuration_uuid(tenant_id)?;
        let site_id = parse_configuration_uuid(site_id)?;
        let principal_id = parse_configuration_uuid(principal_id)?;
        if purpose.is_empty()
            || purpose.len() > 256
            || purpose
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_whitespace)
            || purpose
                .as_bytes()
                .last()
                .is_some_and(u8::is_ascii_whitespace)
        {
            return Err("local timeline purpose is invalid");
        }
        Ok(Self {
            tenant_id,
            site_id,
            principal_id,
            purpose: purpose.to_owned(),
        })
    }

    fn configuration_id(&self) -> String {
        let mut hasher = blake3::Hasher::new_derive_key(CONFIGURATION_ID_CONTEXT);
        hash_bytes(&mut hasher, &self.tenant_id);
        hash_bytes(&mut hasher, &self.site_id);
        hash_bytes(&mut hasher, &self.principal_id);
        hash_bytes(&mut hasher, self.purpose.as_bytes());
        hex_lower(hasher.finalize().as_bytes())
    }
}

impl EventTimeline {
    pub(crate) fn new(
        capability: &str,
        cursor_secret: &str,
        tenant_id: &str,
        site_id: &str,
        principal_id: &str,
        purpose: &str,
    ) -> Result<Self, &'static str> {
        Self::with_clock(
            capability,
            cursor_secret,
            tenant_id,
            site_id,
            principal_id,
            purpose,
            Arc::new(SystemTimelineClock),
        )
    }

    fn with_clock(
        capability: &str,
        cursor_secret: &str,
        tenant_id: &str,
        site_id: &str,
        principal_id: &str,
        purpose: &str,
        clock: Arc<dyn TimelineClock>,
    ) -> Result<Self, &'static str> {
        if !valid_local_capability(capability) || !valid_local_capability(cursor_secret) {
            return Err("local timeline capability configuration is invalid");
        }
        if constant_time_eq(capability.as_bytes(), cursor_secret.as_bytes()) {
            return Err("local timeline cursor secret must be independent");
        }
        let scope = TimelineScope::parse(tenant_id, site_id, principal_id, purpose)?;
        let configuration_id = scope.configuration_id();
        Ok(Self {
            capability_hash: blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
            cursor_key: blake3::derive_key(CURSOR_KEY_CONTEXT, cursor_secret.as_bytes()),
            member_key: blake3::derive_key(MEMBER_KEY_CONTEXT, cursor_secret.as_bytes()),
            snapshot_key: blake3::derive_key(SNAPSHOT_KEY_CONTEXT, cursor_secret.as_bytes()),
            scope,
            configuration_id,
            clock,
        })
    }

    pub(crate) fn configuration_id(&self) -> &str {
        &self.configuration_id
    }

    pub(crate) fn authorize_capability(&self, capability: &str) -> bool {
        valid_local_capability(capability)
            && constant_time_eq(
                &blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
                &self.capability_hash,
            )
    }

    pub(crate) fn page(
        &self,
        ledger: &EdgeLedger,
        query: &TimelineQuery,
    ) -> Result<TimelinePage, TimelineError> {
        let decoded_cursor = query
            .page_cursor
            .as_deref()
            .map(|cursor| self.decode_cursor(cursor, query))
            .transpose()?;
        let stored = ledger
            .read_scoped_boot_bounded(
                &self.scope.tenant_id,
                &self.scope.site_id,
                &query.robot_id,
                &query.boot_id,
            )
            .map_err(|error| map_initial_ledger_error(&error))?;
        let current = build_snapshot(stored, query, &self.scope)?;
        let (snapshot, offset, cursor_lifetime) = if let Some(decoded) = decoded_cursor {
            let snapshot = self.select_cursor_members(current, &decoded.member_tokens)?;
            if !constant_time_eq(&self.snapshot_digest(&snapshot), &decoded.snapshot_digest) {
                return Err(TimelineError::CursorRejected);
            }
            (snapshot, decoded.offset, Some(decoded.lifetime))
        } else {
            (current, 0, None)
        };

        let replay_events = snapshot.iter().map(|event| event.replay.clone()).collect();
        let replay_plan = plan(ReplayRequest::new(
            query.mode.replay_mode(),
            replay_limits(),
            replay_events,
        ))
        .map_err(|_| TimelineError::ReplayUnavailable)?;

        let by_id = snapshot
            .iter()
            .map(|event| (event.event_id, event))
            .collect::<BTreeMap<_, _>>();
        let filtered = replay_plan
            .ordered_event_ids()
            .iter()
            .map(|event_id| {
                by_id
                    .get(&event_id.into_bytes())
                    .copied()
                    .ok_or(TimelineError::ReplayUnavailable)
            })
            .filter_map(|event| match event {
                Ok(event) if event_matches(event, query) => Some(Ok(event)),
                Ok(_) => None,
                Err(error) => Some(Err(error)),
            })
            .collect::<Result<Vec<_>, _>>()?;

        if offset > 0 && (!offset.is_multiple_of(PAGE_SIZE) || offset >= filtered.len()) {
            return Err(TimelineError::CursorRejected);
        }
        let end = offset.saturating_add(PAGE_SIZE).min(filtered.len());
        let events = filtered[offset..end]
            .iter()
            .map(|event| event.stored.clone())
            .collect();
        let next_page_cursor = if end < filtered.len() {
            Some(self.encode_cursor(query, &snapshot, end, cursor_lifetime)?)
        } else {
            None
        };

        let ambiguities = replay_plan
            .ambiguities()
            .iter()
            .copied()
            .map(TimelineAmbiguity::from)
            .collect();
        let causal_time_conflicts = replay_plan
            .causal_time_conflicts()
            .iter()
            .copied()
            .map(TimelineCausalTimeConflict::from)
            .collect();

        Ok(TimelinePage {
            profile: replay_plan.profile(),
            mode: query.mode.as_str(),
            events,
            ambiguities,
            causal_time_conflicts,
            next_page_cursor,
        })
    }

    fn select_cursor_members(
        &self,
        current: Vec<SnapshotEvent>,
        expected_tokens: &[[u8; 32]],
    ) -> Result<Vec<SnapshotEvent>, TimelineError> {
        let mut candidates = BTreeMap::new();
        for event in current {
            if candidates
                .insert(self.member_token(&event.stored), event)
                .is_some()
            {
                return Err(TimelineError::CursorRejected);
            }
        }
        let mut selected = Vec::with_capacity(expected_tokens.len());
        for token in expected_tokens {
            selected.push(
                candidates
                    .remove(token)
                    .ok_or(TimelineError::CursorRejected)?,
            );
        }
        selected.sort_unstable_by_key(|event| event.event_id);
        Ok(selected)
    }

    fn encode_cursor(
        &self,
        query: &TimelineQuery,
        snapshot: &[SnapshotEvent],
        offset: usize,
        lifetime: Option<CursorLifetime>,
    ) -> Result<String, TimelineError> {
        let lifetime = if let Some(lifetime) = lifetime {
            lifetime
        } else {
            let issued_at_s = self.clock.unix_seconds()?;
            CursorLifetime {
                issued_at_s,
                expires_at_s: issued_at_s
                    .checked_add(CURSOR_TTL_SECONDS)
                    .ok_or(TimelineError::ClockUnavailable)?,
            }
        };
        let mut member_tokens = snapshot
            .iter()
            .map(|event| self.member_token(&event.stored))
            .collect::<Vec<_>>();
        member_tokens.sort_unstable();
        let payload = CursorPayload {
            schema: CURSOR_SCHEMA,
            configuration_id: self.configuration_id.clone(),
            robot_id: query.robot_id_text.clone(),
            boot_id: query.boot_id_text.clone(),
            mode: query.mode.as_str().to_owned(),
            event_type: query.event_type.clone(),
            from_ns: query.from_ns.map(|value| value.to_string()),
            through_ns: query.through_ns.map(|value| value.to_string()),
            member_tokens: member_tokens
                .into_iter()
                .map(|token| URL_SAFE_NO_PAD.encode(token))
                .collect(),
            snapshot_digest: URL_SAFE_NO_PAD.encode(self.snapshot_digest(snapshot)),
            offset,
            issued_at_s: lifetime.issued_at_s,
            expires_at_s: lifetime.expires_at_s,
        };
        let payload_bytes =
            serde_json::to_vec(&payload).map_err(|_| TimelineError::ReplayUnavailable)?;
        let payload_text = URL_SAFE_NO_PAD.encode(&payload_bytes);
        let tag = self.cursor_tag(&payload_bytes);
        let cursor = format!(
            "{CURSOR_VERSION}.{payload_text}.{}",
            URL_SAFE_NO_PAD.encode(tag)
        );
        if cursor.len() > MAX_CURSOR_BYTES {
            return Err(TimelineError::ResourceLimit);
        }
        Ok(cursor)
    }

    fn decode_cursor(
        &self,
        cursor: &str,
        query: &TimelineQuery,
    ) -> Result<DecodedCursor, TimelineError> {
        if cursor.is_empty() || cursor.len() > MAX_CURSOR_BYTES || !cursor.is_ascii() {
            return Err(TimelineError::CursorRejected);
        }
        let mut parts = cursor.split('.');
        let version = parts.next().ok_or(TimelineError::CursorRejected)?;
        let payload_text = parts.next().ok_or(TimelineError::CursorRejected)?;
        let tag_text = parts.next().ok_or(TimelineError::CursorRejected)?;
        if version != CURSOR_VERSION || parts.next().is_some() {
            return Err(TimelineError::CursorRejected);
        }
        let payload_bytes = decode_canonical_base64(payload_text)?;
        let tag = decode_canonical_base64(tag_text)?;
        if tag.len() != 32 || !constant_time_eq(&self.cursor_tag(&payload_bytes), &tag) {
            return Err(TimelineError::CursorRejected);
        }
        let payload: CursorPayload =
            serde_json::from_slice(&payload_bytes).map_err(|_| TimelineError::CursorRejected)?;
        if serde_json::to_vec(&payload).map_err(|_| TimelineError::CursorRejected)? != payload_bytes
        {
            return Err(TimelineError::CursorRejected);
        }
        if payload.schema != CURSOR_SCHEMA
            || payload.configuration_id != self.configuration_id
            || payload.robot_id != query.robot_id_text
            || payload.boot_id != query.boot_id_text
            || payload.mode != query.mode.as_str()
            || payload.event_type != query.event_type
            || payload.from_ns != query.from_ns.map(|value| value.to_string())
            || payload.through_ns != query.through_ns.map(|value| value.to_string())
            || payload.offset == 0
            || !payload.offset.is_multiple_of(PAGE_SIZE)
            || payload.member_tokens.is_empty()
            || payload.member_tokens.len() > MAX_BOUNDED_REPLAY_EVENTS
            || payload.expires_at_s.checked_sub(payload.issued_at_s) != Some(CURSOR_TTL_SECONDS)
        {
            return Err(TimelineError::CursorRejected);
        }
        let now = self
            .clock
            .unix_seconds()
            .map_err(|_| TimelineError::CursorRejected)?;
        if now < payload.issued_at_s || now >= payload.expires_at_s {
            return Err(TimelineError::CursorRejected);
        }
        let member_tokens = payload
            .member_tokens
            .iter()
            .map(|token| {
                let decoded = decode_canonical_base64(token)?;
                decoded
                    .as_slice()
                    .try_into()
                    .map_err(|_| TimelineError::CursorRejected)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if member_tokens.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(TimelineError::CursorRejected);
        }
        let digest = decode_canonical_base64(&payload.snapshot_digest)?;
        let snapshot_digest: [u8; 32] = digest
            .as_slice()
            .try_into()
            .map_err(|_| TimelineError::CursorRejected)?;
        Ok(DecodedCursor {
            member_tokens,
            snapshot_digest,
            offset: payload.offset,
            lifetime: CursorLifetime {
                issued_at_s: payload.issued_at_s,
                expires_at_s: payload.expires_at_s,
            },
        })
    }

    fn cursor_tag(&self, payload: &[u8]) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new_keyed(&self.cursor_key);
        hasher.update(CURSOR_MAC_DOMAIN);
        hasher.update(payload);
        *hasher.finalize().as_bytes()
    }

    fn member_token(&self, event: &StoredEvent) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new_keyed(&self.member_key);
        hasher.update(MEMBER_TOKEN_DOMAIN);
        hash_stored_event(&mut hasher, event);
        *hasher.finalize().as_bytes()
    }

    fn snapshot_digest(&self, snapshot: &[SnapshotEvent]) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new_keyed(&self.snapshot_key);
        hasher.update(SNAPSHOT_DIGEST_DOMAIN);
        hash_length(&mut hasher, snapshot.len());
        for event in snapshot {
            hash_stored_event(&mut hasher, &event.stored);
        }
        *hasher.finalize().as_bytes()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TimelineQuery {
    robot_id: [u8; 16],
    boot_id: [u8; 16],
    robot_id_text: String,
    boot_id_text: String,
    mode: TimelineMode,
    event_type: Option<String>,
    from_ns: Option<i128>,
    through_ns: Option<i128>,
    page_cursor: Option<String>,
}

impl TimelineQuery {
    pub(crate) fn parse(
        robot_id: &str,
        boot_id: &str,
        mode: Option<&str>,
        event_type: Option<&str>,
        from_ns: Option<&str>,
        through_ns: Option<&str>,
        page_cursor: Option<&str>,
    ) -> Result<Self, TimelineError> {
        let parsed_robot_id = parse_canonical_uuid_v7(robot_id)
            .map_err(|_| TimelineError::InvalidQuery("robot_id must be a canonical UUIDv7"))?;
        let parsed_boot_id = parse_canonical_uuid_v7(boot_id)
            .map_err(|_| TimelineError::InvalidQuery("boot_id must be a canonical UUIDv7"))?;
        let mode = TimelineMode::parse(mode)?;
        let event_type = event_type
            .map(|value| {
                if value.is_empty()
                    || value.len() > MAX_EVENT_TYPE_BYTES
                    || value
                        .as_bytes()
                        .first()
                        .is_some_and(u8::is_ascii_whitespace)
                    || value
                        .as_bytes()
                        .last()
                        .is_some_and(u8::is_ascii_whitespace)
                {
                    return Err(TimelineError::InvalidQuery(
                        "event_type must be 1 to 1024 UTF-8 bytes without surrounding ASCII whitespace",
                    ));
                }
                Ok(value.to_owned())
            })
            .transpose()?;
        let from_ns = from_ns.map(parse_timestamp_ns).transpose()?;
        let through_ns = through_ns.map(parse_timestamp_ns).transpose()?;
        if from_ns
            .zip(through_ns)
            .is_some_and(|(from, through)| from > through)
        {
            return Err(TimelineError::InvalidQuery(
                "from_ns must be less than or equal to through_ns",
            ));
        }
        if page_cursor.is_some_and(|cursor| cursor.len() > MAX_CURSOR_BYTES) {
            return Err(TimelineError::CursorRejected);
        }
        Ok(Self {
            robot_id: parsed_robot_id,
            boot_id: parsed_boot_id,
            robot_id_text: robot_id.to_owned(),
            boot_id_text: boot_id.to_owned(),
            mode,
            event_type,
            from_ns,
            through_ns,
            page_cursor: page_cursor.map(str::to_owned),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum TimelineMode {
    Observed,
    Record,
}

impl TimelineMode {
    fn parse(value: Option<&str>) -> Result<Self, TimelineError> {
        match value.unwrap_or("observed") {
            "observed" => Ok(Self::Observed),
            "record" => Ok(Self::Record),
            _ => Err(TimelineError::InvalidQuery(
                "mode must be observed or record",
            )),
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Record => "record",
        }
    }

    const fn replay_mode(self) -> ReplayMode {
        match self {
            Self::Observed => ReplayMode::ObservedTime,
            Self::Record => ReplayMode::RecordTime,
        }
    }
}

pub(crate) struct TimelinePage {
    pub(crate) profile: &'static str,
    pub(crate) mode: &'static str,
    pub(crate) events: Vec<StoredEvent>,
    pub(crate) ambiguities: Vec<TimelineAmbiguity>,
    pub(crate) causal_time_conflicts: Vec<TimelineCausalTimeConflict>,
    pub(crate) next_page_cursor: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct TimelineAmbiguity {
    first_event_id: String,
    second_event_id: String,
    mode: &'static str,
    reason: &'static str,
    emitted_first_event_id: String,
    tie_breaker: &'static str,
}

impl From<engram_replay::ReplayAmbiguity> for TimelineAmbiguity {
    fn from(value: engram_replay::ReplayAmbiguity) -> Self {
        Self {
            first_event_id: event_id_text(value.first_event_id()),
            second_event_id: event_id_text(value.second_event_id()),
            mode: replay_mode_name(value.mode()),
            reason: match value.reason() {
                ReplayAmbiguityReason::OverlappingObservedTime => "OVERLAPPING_OBSERVED_TIME",
                ReplayAmbiguityReason::EqualWorldTime => "EQUAL_WORLD_TIME",
                ReplayAmbiguityReason::EqualRecordedTime => "EQUAL_RECORDED_TIME",
            },
            emitted_first_event_id: event_id_text(value.emitted_first_event_id()),
            tie_breaker: match value.tie_breaker() {
                ReplayTieBreaker::HybridLogicalClock => "HYBRID_LOGICAL_CLOCK",
                ReplayTieBreaker::EventId => "EVENT_ID",
                ReplayTieBreaker::TraversalReadiness => "TRAVERSAL_READINESS",
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct TimelineCausalTimeConflict {
    ancestor_event_id: String,
    descendant_event_id: String,
    mode: &'static str,
}

impl From<engram_replay::ReplayCausalTimeConflict> for TimelineCausalTimeConflict {
    fn from(value: engram_replay::ReplayCausalTimeConflict) -> Self {
        Self {
            ancestor_event_id: event_id_text(value.ancestor_event_id()),
            descendant_event_id: event_id_text(value.descendant_event_id()),
            mode: replay_mode_name(value.mode()),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TimelineError {
    InvalidQuery(&'static str),
    CursorRejected,
    ResourceLimit,
    ReplayUnavailable,
    LedgerUnavailable,
    ClockUnavailable,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CursorPayload {
    schema: u8,
    configuration_id: String,
    robot_id: String,
    boot_id: String,
    mode: String,
    event_type: Option<String>,
    from_ns: Option<String>,
    through_ns: Option<String>,
    member_tokens: Vec<String>,
    snapshot_digest: String,
    offset: usize,
    issued_at_s: i64,
    expires_at_s: i64,
}

struct DecodedCursor {
    member_tokens: Vec<[u8; 32]>,
    snapshot_digest: [u8; 32],
    offset: usize,
    lifetime: CursorLifetime,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CursorLifetime {
    issued_at_s: i64,
    expires_at_s: i64,
}

struct SnapshotEvent {
    event_id: [u8; 16],
    stored: StoredEvent,
    envelope: EventEnvelope,
    replay: ReplayEvent,
}

fn build_snapshot(
    stored_events: Vec<StoredEvent>,
    query: &TimelineQuery,
    scope: &TimelineScope,
) -> Result<Vec<SnapshotEvent>, TimelineError> {
    if stored_events.len() > MAX_BOUNDED_REPLAY_EVENTS {
        return Err(TimelineError::ResourceLimit);
    }
    let mut snapshot = Vec::with_capacity(stored_events.len());
    for stored in stored_events {
        let envelope = EventEnvelope::decode(stored.protobuf.as_slice())
            .map_err(|_| TimelineError::ReplayUnavailable)?;
        let event_id: [u8; 16] = envelope
            .event_id
            .as_slice()
            .try_into()
            .map_err(|_| TimelineError::ReplayUnavailable)?;
        if !stored_matches_envelope(&stored, &envelope, event_id, query, scope) {
            return Err(TimelineError::ReplayUnavailable);
        }
        let replay =
            ReplayEvent::try_from(&envelope).map_err(|_| TimelineError::ReplayUnavailable)?;
        snapshot.push(SnapshotEvent {
            event_id,
            stored,
            envelope,
            replay,
        });
    }
    snapshot.sort_unstable_by_key(|event| event.event_id);
    if snapshot
        .windows(2)
        .any(|pair| pair[0].event_id == pair[1].event_id)
    {
        return Err(TimelineError::ReplayUnavailable);
    }
    Ok(snapshot)
}

fn event_matches(event: &SnapshotEvent, query: &TimelineQuery) -> bool {
    if query
        .event_type
        .as_ref()
        .is_some_and(|expected| event.envelope.event_type != *expected)
    {
        return false;
    }
    let timestamp = match query.mode {
        TimelineMode::Observed => event.envelope.observed_at.as_ref(),
        TimelineMode::Record => event.envelope.recorded_at.as_ref(),
    };
    let Some(timestamp) = timestamp else {
        return false;
    };
    let value = i128::from(timestamp.seconds) * 1_000_000_000 + i128::from(timestamp.nanos);
    query.from_ns.is_none_or(|from| value >= from)
        && query.through_ns.is_none_or(|through| value <= through)
}

fn replay_limits() -> ReplayLimits {
    ReplayLimits::new(
        MAX_BOUNDED_REPLAY_EVENTS,
        MAX_CAUSAL_EDGES,
        MAX_CAUSAL_PARENT_IDS,
        MAX_PAIRWISE_RELATIONS,
        MAX_PAIRWISE_RELATIONS,
    )
}

fn map_initial_ledger_error(error: &LedgerError) -> TimelineError {
    if matches!(error, LedgerError::ReplayLimitExceeded) {
        TimelineError::ResourceLimit
    } else {
        TimelineError::LedgerUnavailable
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(encoded, "{byte:02x}").expect("writing to String cannot fail");
    }
    encoded
}

fn stored_matches_envelope(
    stored: &StoredEvent,
    envelope: &EventEnvelope,
    event_id: [u8; 16],
    query: &TimelineQuery,
    scope: &TimelineScope,
) -> bool {
    let Some(observed_at) = envelope.observed_at.as_ref() else {
        return false;
    };
    let Some(recorded_at) = envelope.recorded_at.as_ref() else {
        return false;
    };
    let Some(hlc) = envelope.hlc.as_ref() else {
        return false;
    };
    let Some(payload) = envelope.payload.as_ref() else {
        return false;
    };
    is_uuid_v7_bytes(&event_id)
        && is_uuid_v7_bytes(&envelope.source_actor_id)
        && envelope
            .causal_parent_ids
            .iter()
            .all(|parent| is_uuid_v7_bytes(parent))
        && envelope
            .evidence_refs
            .iter()
            .all(|reference| is_uuid_v7_bytes(&reference.evidence_id))
        && stored.event_id.as_slice() == event_id
        && stored.tenant_id.as_slice() == scope.tenant_id
        && stored.site_id.as_slice() == scope.site_id
        && stored.robot_id.as_slice() == query.robot_id
        && stored.robot_boot_id.as_slice() == query.boot_id
        && envelope.tenant_id.as_slice() == scope.tenant_id
        && envelope.site_id.as_slice() == scope.site_id
        && envelope.robot_id.as_slice() == query.robot_id
        && envelope.robot_boot_id.as_slice() == query.boot_id
        && stored.source_actor_id == envelope.source_actor_id
        && envelope.source_sequence == Some(stored.source_sequence)
        && stored.observed_at_seconds == observed_at.seconds
        && i32::try_from(stored.observed_at_nanos) == Ok(observed_at.nanos)
        && stored.recorded_at_seconds == recorded_at.seconds
        && i32::try_from(stored.recorded_at_nanos) == Ok(recorded_at.nanos)
        && stored.clock_uncertainty_ms == envelope.clock_uncertainty_ms
        && stored.hlc_physical_time_ms == hlc.physical_time_ms
        && stored.hlc_logical_counter == hlc.logical_counter
        && stored.hlc_node_id == hlc.node_id
        && stored.hlc_source_clock_uncertainty_ms == hlc.source_clock_uncertainty_ms
        && stored.event_type == envelope.event_type
        && stored.schema_version == envelope.schema_version
        && stored.payload_type_url == payload.type_url
        && stored.trace_id == envelope.trace_id
        && stored.content_hash == envelope.content_hash
        && stored.privacy_class == envelope.privacy_class
        && stored.retention_class == envelope.retention_class
}

fn hash_stored_event(hasher: &mut blake3::Hasher, event: &StoredEvent) {
    hash_bytes(hasher, &event.event_id);
    hash_bytes(hasher, &event.tenant_id);
    hash_bytes(hasher, &event.site_id);
    hash_bytes(hasher, &event.source_actor_id);
    hash_bytes(hasher, &event.robot_id);
    hash_bytes(hasher, &event.robot_boot_id);
    hash_u64(hasher, event.source_sequence);
    hash_i64(hasher, event.observed_at_seconds);
    hash_u32(hasher, event.observed_at_nanos);
    hash_i64(hasher, event.recorded_at_seconds);
    hash_u32(hasher, event.recorded_at_nanos);
    hash_u32(hasher, event.clock_uncertainty_ms);
    hash_i64(hasher, event.hlc_physical_time_ms);
    hash_u32(hasher, event.hlc_logical_counter);
    hash_bytes(hasher, &event.hlc_node_id);
    hash_u32(hasher, event.hlc_source_clock_uncertainty_ms);
    hash_bytes(hasher, event.event_type.as_bytes());
    hash_bytes(hasher, event.schema_version.as_bytes());
    hash_bytes(hasher, event.payload_type_url.as_bytes());
    hash_bytes(hasher, &event.trace_id);
    hash_bytes(hasher, &event.content_hash);
    hash_i32(hasher, event.privacy_class);
    hash_i32(hasher, event.retention_class);
    hash_bytes(hasher, &event.protobuf);
    hash_bytes(hasher, &event.receipts.schema);
    hash_bytes(hasher, event.receipts.integrity_profile.as_bytes());
    hash_bytes(hasher, &event.receipts.integrity);
    hash_bytes(hasher, event.receipts.source_policy_profile.as_bytes());
    hash_bytes(hasher, &event.receipts.source_policy);
    hash_bytes(hasher, event.admission_scope.as_str().as_bytes());
    hash_bytes(hasher, &event.policy_snapshot_sha256);
    hash_u64(hasher, event.policy_epoch);
}

fn hash_bytes(hasher: &mut blake3::Hasher, bytes: &[u8]) {
    hash_length(hasher, bytes.len());
    hasher.update(bytes);
}

fn hash_length(hasher: &mut blake3::Hasher, length: usize) {
    let length = u64::try_from(length).expect("bounded timeline length fits u64");
    hasher.update(&length.to_be_bytes());
}

fn hash_u64(hasher: &mut blake3::Hasher, value: u64) {
    hasher.update(&value.to_be_bytes());
}

fn hash_i64(hasher: &mut blake3::Hasher, value: i64) {
    hasher.update(&value.to_be_bytes());
}

fn hash_u32(hasher: &mut blake3::Hasher, value: u32) {
    hasher.update(&value.to_be_bytes());
}

fn hash_i32(hasher: &mut blake3::Hasher, value: i32) {
    hasher.update(&value.to_be_bytes());
}

fn decode_canonical_base64(value: &str) -> Result<Vec<u8>, TimelineError> {
    if value.is_empty() || !value.is_ascii() {
        return Err(TimelineError::CursorRejected);
    }
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| TimelineError::CursorRejected)?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(TimelineError::CursorRejected);
    }
    Ok(decoded)
}

fn parse_canonical_uuid_v7(value: &str) -> Result<[u8; 16], TimelineError> {
    canonical_uuid_v7(value).ok_or(TimelineError::CursorRejected)
}

fn parse_configuration_uuid(value: &str) -> Result<[u8; 16], &'static str> {
    canonical_uuid_v7(value).ok_or("local timeline scope UUID is invalid")
}

fn canonical_uuid_v7(value: &str) -> Option<[u8; 16]> {
    if value.len() != 36 {
        return None;
    }
    let uuid = Uuid::parse_str(value).ok()?;
    (uuid.to_string() == value
        && uuid.get_version() == Some(Version::SortRand)
        && uuid.get_variant() == Variant::RFC4122)
        .then(|| *uuid.as_bytes())
}

fn is_uuid_v7_bytes(value: &[u8]) -> bool {
    let Ok(bytes) = <[u8; 16]>::try_from(value) else {
        return false;
    };
    let uuid = Uuid::from_bytes(bytes);
    uuid.get_version() == Some(Version::SortRand) && uuid.get_variant() == Variant::RFC4122
}

fn parse_timestamp_ns(value: &str) -> Result<i128, TimelineError> {
    let parsed = value.parse::<i128>().map_err(|_| {
        TimelineError::InvalidQuery("time filters must be canonical nanosecond decimal strings")
    })?;
    if parsed.to_string() != value || !(MIN_TIMESTAMP_NS..=MAX_TIMESTAMP_NS).contains(&parsed) {
        return Err(TimelineError::InvalidQuery(
            "time filters must be canonical in-range nanosecond decimal strings",
        ));
    }
    Ok(parsed)
}

fn event_id_text(event_id: EventId) -> String {
    Uuid::from_bytes(event_id.into_bytes()).to_string()
}

const fn replay_mode_name(mode: ReplayMode) -> &'static str {
    match mode {
        ReplayMode::ObservedTime => "observed",
        ReplayMode::RecordTime => "record",
        ReplayMode::WorldTime => "world",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engram_core::proto::HybridLogicalClock;
    use engram_ledger::{AdmissionScope, StoredAdmissionReceipts};
    use prost_types::{Any, Timestamp};

    const CAPABILITY: &str = "timeline-capability-0123456789-abcdef";
    const CURSOR_SECRET: &str = "timeline-cursor-secret-0123456789-abcdef";

    struct FixedClock(i64);

    impl TimelineClock for FixedClock {
        fn unix_seconds(&self) -> Result<i64, TimelineError> {
            Ok(self.0)
        }
    }

    #[test]
    fn query_requires_canonical_uuid_time_mode_and_event_type() {
        assert!(query(None, None, None, None, None).is_ok());
        assert_eq!(
            query(Some("record"), Some("kind"), Some("0"), Some("0"), None)
                .unwrap()
                .mode,
            TimelineMode::Record
        );
        for invalid_time in ["-0", "+1", "01", "253402300800000000000"] {
            assert!(matches!(
                query(None, None, Some(invalid_time), None, None),
                Err(TimelineError::InvalidQuery(_))
            ));
        }
        assert!(matches!(
            query(None, None, Some("2"), Some("1"), None),
            Err(TimelineError::InvalidQuery(_))
        ));
        assert!(matches!(
            query(Some("world"), None, None, None, None),
            Err(TimelineError::InvalidQuery(_))
        ));
        for invalid_type in ["", " type", "type ", "\ttype"] {
            assert!(matches!(
                query(None, Some(invalid_type), None, None, None),
                Err(TimelineError::InvalidQuery(_))
            ));
        }
        assert!(matches!(
            TimelineQuery::parse(
                "01989ABC-0000-7000-8000-000000000005",
                "01989abc-0000-7000-8000-000000000006",
                None,
                None,
                None,
                None,
                None,
            ),
            Err(TimelineError::InvalidQuery(_))
        ));
    }

    #[test]
    fn cursor_is_restart_stable_secret_signed_and_query_bound() {
        let timeline = make_timeline(CURSOR_SECRET, 1_700_000_000, "local-inspection");
        let timeline_query = query(None, Some("kind"), Some("0"), Some("1"), None).unwrap();
        let payload = cursor_payload(&timeline_query);
        let cursor = encode_test_cursor(&timeline, &payload);
        let decoded = timeline.decode_cursor(&cursor, &timeline_query).unwrap();
        assert_eq!(decoded.member_tokens.len(), 2);
        assert_eq!(decoded.offset, PAGE_SIZE);

        let restarted = make_timeline(CURSOR_SECRET, 1_700_000_001, "local-inspection");
        assert_eq!(
            restarted
                .decode_cursor(&cursor, &timeline_query)
                .unwrap()
                .member_tokens,
            decoded.member_tokens
        );
        let snapshot = build_snapshot(
            vec![stored_event(1, 10), stored_event(2, 20)],
            &timeline_query,
            &test_scope(),
        )
        .unwrap();
        let continued = restarted
            .encode_cursor(
                &timeline_query,
                &snapshot,
                PAGE_SIZE,
                Some(decoded.lifetime),
            )
            .unwrap();
        assert_eq!(
            restarted
                .decode_cursor(&continued, &timeline_query)
                .unwrap()
                .lifetime,
            decoded.lifetime
        );
        let other_secret = make_timeline(
            "different-cursor-secret-0123456789-abcdef",
            1_700_000_001,
            "local-inspection",
        );
        assert_eq!(
            other_secret.decode_cursor(&cursor, &timeline_query).err(),
            Some(TimelineError::CursorRejected)
        );

        let other_configuration = make_timeline(CURSOR_SECRET, 1_700_000_001, "other-purpose");
        assert_eq!(
            other_configuration
                .decode_cursor(&encode_test_cursor(&timeline, &payload), &timeline_query)
                .err(),
            Some(TimelineError::CursorRejected)
        );

        let expired = make_timeline(
            CURSOR_SECRET,
            1_700_000_000 + CURSOR_TTL_SECONDS,
            "local-inspection",
        );
        assert_eq!(
            expired
                .decode_cursor(&encode_test_cursor(&timeline, &payload), &timeline_query)
                .err(),
            Some(TimelineError::CursorRejected)
        );

        let mut tampered = cursor.into_bytes();
        let last = tampered.last_mut().unwrap();
        *last = if *last == b'A' { b'B' } else { b'A' };
        let tampered = String::from_utf8(tampered).unwrap();
        assert_eq!(
            timeline.decode_cursor(&tampered, &timeline_query).err(),
            Some(TimelineError::CursorRejected)
        );

        let mismatched = query(Some("record"), Some("kind"), Some("0"), Some("1"), None).unwrap();
        assert_eq!(
            timeline
                .decode_cursor(&encode_test_cursor(&timeline, &payload), &mismatched)
                .err(),
            Some(TimelineError::CursorRejected)
        );
    }

    #[test]
    fn cursor_rejects_noncanonical_unknown_and_overlong_inputs() {
        let timeline = make_timeline(CURSOR_SECRET, 1_700_000_000, "local-inspection");
        let query = query(None, None, None, None, None).unwrap();
        let payload = cursor_payload(&query);
        let canonical = serde_json::to_vec(&payload).unwrap();
        let noncanonical = [b" ".as_slice(), canonical.as_slice()].concat();
        let cursor = signed_raw_cursor(&timeline, &noncanonical);
        assert_eq!(
            timeline.decode_cursor(&cursor, &query).err(),
            Some(TimelineError::CursorRejected)
        );

        let mut unknown: serde_json::Value = serde_json::from_slice(&canonical).unwrap();
        unknown["unexpected"] = serde_json::json!(true);
        let cursor = signed_raw_cursor(&timeline, &serde_json::to_vec(&unknown).unwrap());
        assert_eq!(
            timeline.decode_cursor(&cursor, &query).err(),
            Some(TimelineError::CursorRejected)
        );

        let cursor = "x".repeat(MAX_CURSOR_BYTES + 1);
        assert_eq!(
            timeline.decode_cursor(&cursor, &query).err(),
            Some(TimelineError::CursorRejected)
        );
    }

    #[test]
    fn full_provenance_member_tokens_exclude_later_arrivals() {
        let timeline = make_timeline(CURSOR_SECRET, 1_700_000_000, "local-inspection");
        let query = query(None, None, None, None, None).unwrap();
        let scope = test_scope();
        let original = build_snapshot(
            vec![stored_event(1, 10), stored_event(2, 20)],
            &query,
            &scope,
        )
        .unwrap();
        let mut tokens = original
            .iter()
            .map(|event| timeline.member_token(&event.stored))
            .collect::<Vec<_>>();
        tokens.sort_unstable();

        let current = build_snapshot(
            vec![stored_event(1, 10), stored_event(2, 20), stored_event(3, 1)],
            &query,
            &scope,
        )
        .unwrap();
        let selected = timeline.select_cursor_members(current, &tokens).unwrap();
        assert_eq!(selected.len(), 2);
        assert!(selected.iter().all(|event| event.event_id[15] < 3));

        let missing = build_snapshot(vec![stored_event(2, 20)], &query, &scope).unwrap();
        assert!(matches!(
            timeline.select_cursor_members(missing, &tokens),
            Err(TimelineError::CursorRejected)
        ));

        let base = stored_event(1, 10);
        let expected = timeline.member_token(&base);
        let mut mutations = Vec::new();
        let mut protobuf = base.clone();
        protobuf.protobuf.push(0);
        mutations.push(protobuf);
        let mut receipt = base.clone();
        receipt.receipts.schema.push(0);
        mutations.push(receipt);
        let mut policy = base.clone();
        policy.policy_epoch += 1;
        mutations.push(policy);
        let mut indexed = base.clone();
        indexed.source_sequence += 1;
        mutations.push(indexed);
        assert!(mutations
            .iter()
            .all(|event| timeline.member_token(event) != expected));
    }

    fn query(
        mode: Option<&str>,
        event_type: Option<&str>,
        from_ns: Option<&str>,
        through_ns: Option<&str>,
        cursor: Option<&str>,
    ) -> Result<TimelineQuery, TimelineError> {
        TimelineQuery::parse(
            "01989abc-0000-7000-8000-000000000005",
            "01989abc-0000-7000-8000-000000000006",
            mode,
            event_type,
            from_ns,
            through_ns,
            cursor,
        )
    }

    fn cursor_payload(query: &TimelineQuery) -> CursorPayload {
        CursorPayload {
            schema: CURSOR_SCHEMA,
            configuration_id: make_timeline(CURSOR_SECRET, 1_700_000_000, "local-inspection")
                .configuration_id,
            robot_id: query.robot_id_text.clone(),
            boot_id: query.boot_id_text.clone(),
            mode: query.mode.as_str().to_owned(),
            event_type: query.event_type.clone(),
            from_ns: query.from_ns.map(|value| value.to_string()),
            through_ns: query.through_ns.map(|value| value.to_string()),
            member_tokens: vec![
                URL_SAFE_NO_PAD.encode([1_u8; 32]),
                URL_SAFE_NO_PAD.encode([2_u8; 32]),
            ],
            snapshot_digest: URL_SAFE_NO_PAD.encode([7_u8; 32]),
            offset: PAGE_SIZE,
            issued_at_s: 1_700_000_000,
            expires_at_s: 1_700_000_000 + CURSOR_TTL_SECONDS,
        }
    }

    fn test_scope() -> TimelineScope {
        TimelineScope::parse(
            "01989abc-0000-7000-8000-000000000002",
            "01989abc-0000-7000-8000-000000000003",
            "01989abc-0000-7000-8000-000000000004",
            "local-inspection",
        )
        .unwrap()
    }

    fn make_timeline(secret: &str, now: i64, purpose: &str) -> EventTimeline {
        EventTimeline::with_clock(
            CAPABILITY,
            secret,
            "01989abc-0000-7000-8000-000000000002",
            "01989abc-0000-7000-8000-000000000003",
            "01989abc-0000-7000-8000-000000000004",
            purpose,
            Arc::new(FixedClock(now)),
        )
        .unwrap()
    }

    fn encode_test_cursor(timeline: &EventTimeline, payload: &CursorPayload) -> String {
        signed_raw_cursor(timeline, &serde_json::to_vec(payload).unwrap())
    }

    fn signed_raw_cursor(timeline: &EventTimeline, payload: &[u8]) -> String {
        format!(
            "{CURSOR_VERSION}.{}.{}",
            URL_SAFE_NO_PAD.encode(payload),
            URL_SAFE_NO_PAD.encode(timeline.cursor_tag(payload))
        )
    }

    fn stored_event(event_id_last_byte: u8, source_sequence: u64) -> StoredEvent {
        let event_id = uuid_bytes(event_id_last_byte);
        let tenant_id = uuid_bytes(2);
        let site_id = uuid_bytes(3);
        let source_actor_id = uuid_bytes(4);
        let robot_id = uuid_bytes(5);
        let robot_boot_id = uuid_bytes(6);
        let observed_at = Timestamp {
            seconds: 1_700_000_000,
            nanos: 100,
        };
        let recorded_at = Timestamp {
            seconds: 1_700_000_001,
            nanos: 200,
        };
        let hlc = HybridLogicalClock {
            physical_time_ms: 1_700_000_000_000,
            logical_counter: 1,
            node_id: vec![1],
            source_clock_uncertainty_ms: 2,
        };
        let envelope = EventEnvelope {
            event_id: event_id.to_vec(),
            tenant_id: tenant_id.to_vec(),
            site_id: site_id.to_vec(),
            source_actor_id: source_actor_id.to_vec(),
            robot_id: robot_id.to_vec(),
            robot_boot_id: robot_boot_id.to_vec(),
            source_sequence: Some(source_sequence),
            observed_at: Some(observed_at),
            recorded_at: Some(recorded_at),
            clock_uncertainty_ms: 2,
            hlc: Some(hlc.clone()),
            event_type: "kind".to_owned(),
            schema_version: "v1".to_owned(),
            payload: Some(Any {
                type_url: "type".to_owned(),
                value: vec![1],
            }),
            causal_parent_ids: Vec::new(),
            evidence_refs: Vec::new(),
            trace_id: vec![3; 16],
            content_hash: vec![4; 32],
            signature: None,
            privacy_class: 1,
            retention_class: 1,
        };
        StoredEvent {
            event_id: event_id.to_vec(),
            tenant_id: tenant_id.to_vec(),
            site_id: site_id.to_vec(),
            source_actor_id: source_actor_id.to_vec(),
            robot_id: robot_id.to_vec(),
            robot_boot_id: robot_boot_id.to_vec(),
            source_sequence,
            observed_at_seconds: observed_at.seconds,
            observed_at_nanos: u32::try_from(observed_at.nanos).unwrap(),
            recorded_at_seconds: recorded_at.seconds,
            recorded_at_nanos: u32::try_from(recorded_at.nanos).unwrap(),
            clock_uncertainty_ms: 2,
            hlc_physical_time_ms: hlc.physical_time_ms,
            hlc_logical_counter: hlc.logical_counter,
            hlc_node_id: hlc.node_id,
            hlc_source_clock_uncertainty_ms: hlc.source_clock_uncertainty_ms,
            event_type: envelope.event_type.clone(),
            schema_version: envelope.schema_version.clone(),
            payload_type_url: envelope.payload.as_ref().unwrap().type_url.clone(),
            trace_id: envelope.trace_id.clone(),
            content_hash: envelope.content_hash.clone(),
            privacy_class: envelope.privacy_class,
            retention_class: envelope.retention_class,
            protobuf: envelope.encode_to_vec(),
            receipts: StoredAdmissionReceipts {
                schema: vec![5],
                integrity_profile: "integrity".to_owned(),
                integrity: vec![6],
                source_policy_profile: "source".to_owned(),
                source_policy: vec![7],
            },
            admission_scope: AdmissionScope::LocalDevelopmentOnly,
            policy_snapshot_sha256: [8; 32],
            policy_epoch: 9,
        }
    }

    fn uuid_bytes(last_byte: u8) -> [u8; 16] {
        let mut uuid = *Uuid::parse_str("01989abc-0000-7000-8000-000000000000")
            .unwrap()
            .as_bytes();
        uuid[15] = last_byte;
        uuid
    }
}
