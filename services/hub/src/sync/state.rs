//! Exact-wire parsing and pure stream-state validation for M3-004A.

use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::fmt::{Display, Formatter};

use engram_core::artifact::validate_artifact_versions;
use engram_core::proto::{
    sync_message, EngramErrorCode, SyncCursor, SyncHello, SyncMessage, SyncSession,
};
use engram_core::sync::operation_digest as core_operation_digest;
use engram_version::{
    select_protocol_version, sync_runtime_observations_enabled, ProtocolCompatibilityError,
};
use prost::Message as _;
use uuid::{Uuid, Variant};

/// Domain separator defined by the unreleased Draft sync contract.
pub const OPERATION_DIGEST_DOMAIN: &[u8] = b"ENGRAM\0SYNC_OPERATION\0DRAFT1\0";
const MAX_SYNC_MESSAGE_BYTES: usize = 5 * 1024 * 1024;
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const MAX_ID_BYTES: usize = 64;
const MAX_WIRE_GROUP_DEPTH: usize = 32;
/// Maximum recent non-Hello message identities retained by one stream.
pub const MAX_RECENT_MESSAGE_IDS_PER_STREAM: usize = 4_096;

/// Authenticated direction of one exact stream message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    EdgeToHub,
    HubToEdge,
}

/// Allocated `SyncMessage.body` kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BodyKind {
    Hello,
    HelloAck,
    EventBatch,
    EventAck,
    EvidenceManifest,
    EvidenceUploadTicket,
    SnapshotRequest,
    SnapshotChunk,
    PolicyUpdate,
    ModelUpdate,
    RiskProfileUpdate,
    SchemaUpdate,
    Tombstone,
    Heartbeat,
    Backpressure,
    Error,
    Goodbye,
    EvidenceManifestAck,
    EvidenceUploadComplete,
    EvidenceDurabilityAck,
    ArtifactPackageAck,
    BackpressureAck,
}

impl BodyKind {
    /// Return the allocated oneof field number.
    #[must_use]
    pub const fn field_number(self) -> u32 {
        match self {
            Self::Hello => 3,
            Self::HelloAck => 4,
            Self::EventBatch => 5,
            Self::EventAck => 6,
            Self::EvidenceManifest => 7,
            Self::EvidenceUploadTicket => 8,
            Self::SnapshotRequest => 9,
            Self::SnapshotChunk => 10,
            Self::PolicyUpdate => 11,
            Self::ModelUpdate => 12,
            Self::RiskProfileUpdate => 13,
            Self::SchemaUpdate => 14,
            Self::Tombstone => 15,
            Self::Heartbeat => 16,
            Self::Backpressure => 17,
            Self::Error => 18,
            Self::Goodbye => 19,
            Self::EvidenceManifestAck => 20,
            Self::EvidenceUploadComplete => 21,
            Self::EvidenceDurabilityAck => 22,
            Self::ArtifactPackageAck => 23,
            Self::BackpressureAck => 24,
        }
    }

    const fn from_field(field: u32) -> Option<Self> {
        Some(match field {
            3 => Self::Hello,
            4 => Self::HelloAck,
            5 => Self::EventBatch,
            6 => Self::EventAck,
            7 => Self::EvidenceManifest,
            8 => Self::EvidenceUploadTicket,
            9 => Self::SnapshotRequest,
            10 => Self::SnapshotChunk,
            11 => Self::PolicyUpdate,
            12 => Self::ModelUpdate,
            13 => Self::RiskProfileUpdate,
            14 => Self::SchemaUpdate,
            15 => Self::Tombstone,
            16 => Self::Heartbeat,
            17 => Self::Backpressure,
            18 => Self::Error,
            19 => Self::Goodbye,
            20 => Self::EvidenceManifestAck,
            21 => Self::EvidenceUploadComplete,
            22 => Self::EvidenceDurabilityAck,
            23 => Self::ArtifactPackageAck,
            24 => Self::BackpressureAck,
            _ => return None,
        })
    }

    const fn permits(self, direction: Direction) -> bool {
        matches!(
            (self, direction),
            (
                Self::Hello
                    | Self::EventBatch
                    | Self::EvidenceManifest
                    | Self::SnapshotRequest
                    | Self::EvidenceUploadComplete
                    | Self::ArtifactPackageAck
                    | Self::BackpressureAck,
                Direction::EdgeToHub,
            ) | (
                Self::HelloAck
                    | Self::EventAck
                    | Self::EvidenceUploadTicket
                    | Self::SnapshotChunk
                    | Self::PolicyUpdate
                    | Self::ModelUpdate
                    | Self::RiskProfileUpdate
                    | Self::SchemaUpdate
                    | Self::Tombstone
                    | Self::Backpressure
                    | Self::EvidenceManifestAck
                    | Self::EvidenceDurabilityAck,
                Direction::HubToEdge,
            ) | (Self::Heartbeat | Self::Error | Self::Goodbye, _)
        )
    }
}

/// Stable fail-closed classes used by state, storage, and transport adapters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncStateError {
    MessageTooLarge,
    MalformedWire,
    DuplicateEnvelopeField,
    MissingBody,
    MultipleBodies,
    WrongDirection,
    InvalidEnvelope,
    InvalidOperationDigest,
    UnexpectedMessage,
    InvalidProtocolVersion,
    InvalidArtifactVersions,
    ProtocolVersion,
    ScopeMismatch,
    AuthorityStale,
    UnsupportedEffect,
    IdempotencyConflict,
    ReplayWindowInvariant,
}

impl SyncStateError {
    /// Allocated EMP error code projected on the wire.
    #[must_use]
    pub const fn engram_error_code(self) -> EngramErrorCode {
        match self {
            Self::ProtocolVersion => EngramErrorCode::ProtocolVersionMismatch,
            Self::ScopeMismatch => EngramErrorCode::ScopeDenied,
            Self::AuthorityStale => EngramErrorCode::AuthorityStale,
            Self::InvalidOperationDigest | Self::IdempotencyConflict => {
                EngramErrorCode::HashMismatch
            }
            Self::UnsupportedEffect => EngramErrorCode::PolicyDenied,
            Self::ReplayWindowInvariant => EngramErrorCode::Internal,
            Self::MessageTooLarge
            | Self::MalformedWire
            | Self::DuplicateEnvelopeField
            | Self::MissingBody
            | Self::MultipleBodies
            | Self::WrongDirection
            | Self::InvalidEnvelope
            | Self::InvalidProtocolVersion
            | Self::InvalidArtifactVersions
            | Self::UnexpectedMessage => EngramErrorCode::InvalidArgument,
        }
    }
}

impl Display for SyncStateError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::MessageTooLarge => "sync message exceeds the bounded candidate size",
            Self::MalformedWire => "sync message wire is malformed",
            Self::DuplicateEnvelopeField => "sync envelope repeats a singular field",
            Self::MissingBody => "sync envelope has no body",
            Self::MultipleBodies => "sync envelope has more than one body",
            Self::WrongDirection => "sync body is forbidden in this direction",
            Self::InvalidEnvelope => "sync envelope fields are invalid",
            Self::InvalidOperationDigest => "sync operation digest does not bind exact body bytes",
            Self::UnexpectedMessage => "sync message is invalid in the current stream state",
            Self::InvalidProtocolVersion => "sync protocol version offer is invalid",
            Self::InvalidArtifactVersions => "sync artifact-version assertion is invalid",
            Self::ProtocolVersion => "no valid exact protocol version can be selected",
            Self::ScopeMismatch => "sync assertion does not match trusted scope",
            Self::AuthorityStale => "sync session lease is no longer authoritative",
            Self::UnsupportedEffect => "sync effect is unavailable in this local candidate",
            Self::IdempotencyConflict => "sync message ID was reused for a different operation",
            Self::ReplayWindowInvariant => "sync replay window state is inconsistent",
        })
    }
}

impl Error for SyncStateError {}

/// One decoded message retaining the exact nested body bytes used for digest checks.
#[derive(Clone, Debug)]
pub struct RawSyncMessage {
    message: SyncMessage,
    kind: BodyKind,
    body_wire: Vec<u8>,
}

impl RawSyncMessage {
    /// Parse and validate one exact `SyncMessage` wire without re-encoding its body.
    ///
    /// # Errors
    ///
    /// Rejects malformed, oversized, duplicate-field, wrong-direction, or
    /// digest-mismatched envelopes.
    pub fn parse_exact(wire: &[u8], direction: Direction) -> Result<Self, SyncStateError> {
        if wire.len() > MAX_SYNC_MESSAGE_BYTES {
            return Err(SyncStateError::MessageTooLarge);
        }
        let scanned = scan_envelope(wire)?;
        if !scanned.kind.permits(direction) {
            return Err(SyncStateError::WrongDirection);
        }
        if scanned.body_wire.len() > MAX_BODY_BYTES {
            return Err(SyncStateError::MessageTooLarge);
        }
        let message = SyncMessage::decode(wire).map_err(|_| SyncStateError::MalformedWire)?;
        validate_envelope_shape(&message, scanned.kind)?;
        let expected = operation_digest(scanned.kind, &scanned.body_wire);
        if message.operation_digest.as_slice() != expected {
            return Err(SyncStateError::InvalidOperationDigest);
        }
        Ok(Self {
            message,
            kind: scanned.kind,
            body_wire: scanned.body_wire,
        })
    }

    #[must_use]
    pub const fn message(&self) -> &SyncMessage {
        &self.message
    }

    #[must_use]
    pub const fn body_kind(&self) -> BodyKind {
        self.kind
    }

    #[must_use]
    pub fn body_wire(&self) -> &[u8] {
        &self.body_wire
    }

    #[must_use]
    pub fn operation_digest(&self) -> &[u8] {
        &self.message.operation_digest
    }
}

/// Compute the Draft digest from the allocated body tag and exact nested bytes.
#[must_use]
pub fn operation_digest(kind: BodyKind, body_wire: &[u8]) -> [u8; 32] {
    core_operation_digest(kind.field_number(), body_wire)
}

fn validate_envelope_shape(
    message: &SyncMessage,
    expected_kind: BodyKind,
) -> Result<(), SyncStateError> {
    if message.message_id.is_empty()
        || message.message_id.len() > MAX_ID_BYTES
        || message.trace_id.len() != 16
        || message.session_id.len() > MAX_ID_BYTES
        || message.in_reply_to_message_id.len() > MAX_ID_BYTES
        || message.operation_digest.len() != 32
    {
        return Err(SyncStateError::InvalidEnvelope);
    }
    let actual = match message.body.as_ref().ok_or(SyncStateError::MissingBody)? {
        sync_message::Body::Hello(_) => BodyKind::Hello,
        sync_message::Body::HelloAck(_) => BodyKind::HelloAck,
        sync_message::Body::EventBatch(_) => BodyKind::EventBatch,
        sync_message::Body::EventAck(_) => BodyKind::EventAck,
        sync_message::Body::EvidenceManifest(_) => BodyKind::EvidenceManifest,
        sync_message::Body::EvidenceUploadTicket(_) => BodyKind::EvidenceUploadTicket,
        sync_message::Body::SnapshotRequest(_) => BodyKind::SnapshotRequest,
        sync_message::Body::SnapshotChunk(_) => BodyKind::SnapshotChunk,
        sync_message::Body::PolicyUpdate(_) => BodyKind::PolicyUpdate,
        sync_message::Body::ModelUpdate(_) => BodyKind::ModelUpdate,
        sync_message::Body::RiskProfileUpdate(_) => BodyKind::RiskProfileUpdate,
        sync_message::Body::SchemaUpdate(_) => BodyKind::SchemaUpdate,
        sync_message::Body::Tombstone(_) => BodyKind::Tombstone,
        sync_message::Body::Heartbeat(_) => BodyKind::Heartbeat,
        sync_message::Body::Backpressure(_) => BodyKind::Backpressure,
        sync_message::Body::Error(_) => BodyKind::Error,
        sync_message::Body::Goodbye(_) => BodyKind::Goodbye,
        sync_message::Body::EvidenceManifestAck(_) => BodyKind::EvidenceManifestAck,
        sync_message::Body::EvidenceUploadComplete(_) => BodyKind::EvidenceUploadComplete,
        sync_message::Body::EvidenceDurabilityAck(_) => BodyKind::EvidenceDurabilityAck,
        sync_message::Body::ArtifactPackageAck(_) => BodyKind::ArtifactPackageAck,
        sync_message::Body::BackpressureAck(_) => BodyKind::BackpressureAck,
    };
    if actual == expected_kind {
        Ok(())
    } else {
        Err(SyncStateError::InvalidEnvelope)
    }
}

struct ScannedEnvelope {
    kind: BodyKind,
    body_wire: Vec<u8>,
}

fn scan_envelope(wire: &[u8]) -> Result<ScannedEnvelope, SyncStateError> {
    let mut cursor = WireCursor::new(wire);
    let mut envelope_seen = [false; 5];
    let mut body: Option<(BodyKind, &[u8])> = None;
    while !cursor.is_empty() {
        let (field, wire_type) = cursor.key()?;
        if let Some(kind) = BodyKind::from_field(field) {
            require_wire_type(wire_type, 2)?;
            if body.is_some() {
                return Err(SyncStateError::MultipleBodies);
            }
            body = Some((kind, cursor.length_delimited()?));
            continue;
        }
        let singular_index = match field {
            1 => Some(0),
            2 => Some(1),
            25 => Some(2),
            26 => Some(3),
            27 => Some(4),
            _ => None,
        };
        if let Some(index) = singular_index {
            require_wire_type(wire_type, 2)?;
            if envelope_seen[index] {
                return Err(SyncStateError::DuplicateEnvelopeField);
            }
            envelope_seen[index] = true;
            cursor.length_delimited()?;
        } else {
            cursor.skip(field, wire_type, 0)?;
        }
    }
    let (kind, body_wire) = body.ok_or(SyncStateError::MissingBody)?;
    Ok(ScannedEnvelope {
        kind,
        body_wire: body_wire.to_vec(),
    })
}

fn require_wire_type(actual: u8, expected: u8) -> Result<(), SyncStateError> {
    if actual == expected {
        Ok(())
    } else {
        Err(SyncStateError::MalformedWire)
    }
}

struct WireCursor<'a> {
    remaining: &'a [u8],
}

impl<'a> WireCursor<'a> {
    const fn new(remaining: &'a [u8]) -> Self {
        Self { remaining }
    }

    const fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }

    fn key(&mut self) -> Result<(u32, u8), SyncStateError> {
        let key = self.varint()?;
        let field = u32::try_from(key >> 3)
            .ok()
            .filter(|value| (1..=(1 << 29) - 1).contains(value))
            .ok_or(SyncStateError::MalformedWire)?;
        let wire_type = u8::try_from(key & 7).map_err(|_| SyncStateError::MalformedWire)?;
        Ok((field, wire_type))
    }

    fn varint(&mut self) -> Result<u64, SyncStateError> {
        let mut value = 0_u64;
        for index in 0..10 {
            let byte = *self
                .remaining
                .first()
                .ok_or(SyncStateError::MalformedWire)?;
            self.remaining = &self.remaining[1..];
            if index == 9 && byte > 1 {
                return Err(SyncStateError::MalformedWire);
            }
            value |= u64::from(byte & 0x7f) << (index * 7);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(SyncStateError::MalformedWire)
    }

    fn length_delimited(&mut self) -> Result<&'a [u8], SyncStateError> {
        let length = usize::try_from(self.varint()?).map_err(|_| SyncStateError::MalformedWire)?;
        self.take(length)
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], SyncStateError> {
        if length > self.remaining.len() {
            return Err(SyncStateError::MalformedWire);
        }
        let (value, rest) = self.remaining.split_at(length);
        self.remaining = rest;
        Ok(value)
    }

    fn skip(&mut self, field: u32, wire_type: u8, depth: usize) -> Result<(), SyncStateError> {
        match wire_type {
            0 => {
                self.varint()?;
            }
            1 => {
                self.take(8)?;
            }
            2 => {
                self.length_delimited()?;
            }
            3 => self.skip_group(field, depth + 1)?,
            5 => {
                self.take(4)?;
            }
            _ => return Err(SyncStateError::MalformedWire),
        }
        Ok(())
    }

    fn skip_group(&mut self, expected: u32, depth: usize) -> Result<(), SyncStateError> {
        if depth > MAX_WIRE_GROUP_DEPTH {
            return Err(SyncStateError::MalformedWire);
        }
        loop {
            let (field, wire_type) = self.key()?;
            if wire_type == 4 {
                return if field == expected {
                    Ok(())
                } else {
                    Err(SyncStateError::MalformedWire)
                };
            }
            self.skip(field, wire_type, depth)?;
        }
    }
}

/// Server-owned synchronization scope; Hello fields are checked assertions.
#[allow(clippy::struct_field_names)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedSyncScope {
    tenant_id: Uuid,
    site_id: Uuid,
    robot_id: Uuid,
    robot_boot_id: Uuid,
}

impl TrustedSyncScope {
    /// Constructs a trusted Scope only from RFC 4122-variant `UUIDv7` identities.
    ///
    /// # Errors
    ///
    /// Rejects any identity that is not an RFC 4122-variant `UUIDv7`.
    pub fn try_new(
        tenant_id: Uuid,
        site_id: Uuid,
        robot_id: Uuid,
        robot_boot_id: Uuid,
    ) -> Result<Self, SyncStateError> {
        if [tenant_id, site_id, robot_id, robot_boot_id]
            .into_iter()
            .any(|value| value.get_version_num() != 7 || value.get_variant() != Variant::RFC4122)
        {
            return Err(SyncStateError::ScopeMismatch);
        }
        Ok(Self::new(tenant_id, site_id, robot_id, robot_boot_id))
    }

    #[must_use]
    const fn new(tenant_id: Uuid, site_id: Uuid, robot_id: Uuid, robot_boot_id: Uuid) -> Self {
        Self {
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
        }
    }

    #[must_use]
    pub const fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    #[must_use]
    pub const fn site_id(&self) -> Uuid {
        self.site_id
    }

    #[must_use]
    pub const fn robot_id(&self) -> Uuid {
        self.robot_id
    }

    #[must_use]
    pub const fn robot_boot_id(&self) -> Uuid {
        self.robot_boot_id
    }
}

/// Durable session identity returned by the store after atomic arbitration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionLease {
    pub session_id: Uuid,
    pub session_epoch: u64,
}

/// Current durable head used to reject superseded or inconsistent leases.
pub type AuthoritativeLease = SessionLease;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LeaseStatus {
    Current,
    Superseded,
    Stale,
}

impl SessionLease {
    #[must_use]
    pub fn validate_against(&self, authoritative: &AuthoritativeLease) -> LeaseStatus {
        if self.session_epoch == authoritative.session_epoch
            && self.session_id == authoritative.session_id
        {
            LeaseStatus::Current
        } else if self.session_epoch < authoritative.session_epoch {
            LeaseStatus::Superseded
        } else {
            LeaseStatus::Stale
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamPhase {
    AwaitingHello,
    Negotiated,
    Draining,
    Closed,
    TerminalError,
}

/// A Hello validated before any durable session effect.
#[derive(Clone, Debug)]
pub struct ValidatedHello {
    message_id: Vec<u8>,
    operation_digest: [u8; 32],
    selected_version: String,
    runtime_observations_enabled: bool,
    resume_cursor: Option<SyncCursor>,
}

impl ValidatedHello {
    #[must_use]
    pub fn selected_version(&self) -> &str {
        &self.selected_version
    }

    #[must_use]
    pub const fn resume_cursor(&self) -> Option<&SyncCursor> {
        self.resume_cursor.as_ref()
    }
}

/// Result of activating a store-issued session lease.
#[derive(Clone, Debug)]
pub struct NegotiatedHello {
    pub selected_version: String,
    pub runtime_observations_enabled: bool,
    pub session: SyncSession,
    pub resume_cursor: Option<SyncCursor>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayDisposition {
    FirstSeen,
    ExactReplay,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AcceptedInbound {
    pub kind: BodyKind,
    pub replay: ReplayDisposition,
}

/// Pure state machine. Durable session/journal truth remains in the store.
pub struct HubSyncState {
    scope: TrustedSyncScope,
    local_versions: Vec<String>,
    compatible_major: u64,
    phase: StreamPhase,
    lease: Option<SessionLease>,
    hello_identity: Option<(Vec<u8>, [u8; 32])>,
    seen: HashMap<Vec<u8>, [u8; 32]>,
    seen_order: VecDeque<Vec<u8>>,
}

impl HubSyncState {
    #[must_use]
    pub fn new(
        scope: TrustedSyncScope,
        local_versions: Vec<String>,
        compatible_major: u64,
    ) -> Self {
        Self {
            scope,
            local_versions,
            compatible_major,
            phase: StreamPhase::AwaitingHello,
            lease: None,
            hello_identity: None,
            seen: HashMap::new(),
            seen_order: VecDeque::new(),
        }
    }

    #[must_use]
    pub const fn phase(&self) -> StreamPhase {
        self.phase
    }

    /// Complete a graceful drain after its final reply is ready.
    ///
    /// # Errors
    ///
    /// Rejects closure before a valid `GOODBYE` entered `DRAINING`.
    pub fn close_gracefully(&mut self) -> Result<(), SyncStateError> {
        if self.phase != StreamPhase::Draining {
            return Err(SyncStateError::UnexpectedMessage);
        }
        self.phase = StreamPhase::Closed;
        Ok(())
    }

    /// Validate the first Hello without creating a session effect.
    ///
    /// # Errors
    ///
    /// Rejects ordering, scope, cursor, artifact-assertion, or version failures.
    pub fn validate_hello(&self, raw: &RawSyncMessage) -> Result<ValidatedHello, SyncStateError> {
        if self.phase != StreamPhase::AwaitingHello
            || raw.kind != BodyKind::Hello
            || !raw.message.session_id.is_empty()
            || !raw.message.in_reply_to_message_id.is_empty()
        {
            return Err(SyncStateError::UnexpectedMessage);
        }
        let Some(sync_message::Body::Hello(hello)) = raw.message.body.as_ref() else {
            return Err(SyncStateError::UnexpectedMessage);
        };
        validate_hello_scope(&self.scope, hello)?;
        validate_artifact_versions(&hello.local_artifact_versions)
            .map_err(|_| SyncStateError::InvalidArtifactVersions)?;
        let local = self
            .local_versions
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        let peer = hello
            .protocol_versions
            .iter()
            .map(|value| value.canonical_semver.as_str())
            .collect::<Vec<_>>();
        let selected = select_protocol_version(&local, &peer, self.compatible_major)
            .map_err(|error| map_version_error(&error))?;
        let selected_version = selected.to_string();
        Ok(ValidatedHello {
            message_id: raw.message.message_id.clone(),
            operation_digest: raw
                .message
                .operation_digest
                .as_slice()
                .try_into()
                .map_err(|_| SyncStateError::InvalidOperationDigest)?,
            runtime_observations_enabled: sync_runtime_observations_enabled(&selected_version),
            selected_version,
            resume_cursor: hello.resume_cursor.clone(),
        })
    }

    /// Activate a store-issued lease after durable arbitration.
    ///
    /// # Errors
    ///
    /// Rejects a zero epoch or a second activation.
    pub fn activate(
        &mut self,
        hello: ValidatedHello,
        lease: SessionLease,
    ) -> Result<NegotiatedHello, SyncStateError> {
        if self.phase != StreamPhase::AwaitingHello || lease.session_epoch == 0 {
            return Err(SyncStateError::UnexpectedMessage);
        }
        self.phase = StreamPhase::Negotiated;
        self.lease = Some(lease);
        self.hello_identity = Some((hello.message_id, hello.operation_digest));
        Ok(NegotiatedHello {
            selected_version: hello.selected_version,
            runtime_observations_enabled: hello.runtime_observations_enabled,
            session: SyncSession {
                session_id: lease.session_id.as_bytes().to_vec(),
                session_epoch: lease.session_epoch,
                tenant_id: self.scope.tenant_id.as_bytes().to_vec(),
                site_id: self.scope.site_id.as_bytes().to_vec(),
                robot_id: self.scope.robot_id.as_bytes().to_vec(),
                robot_boot_id: self.scope.robot_boot_id.as_bytes().to_vec(),
            },
            resume_cursor: hello.resume_cursor,
        })
    }

    /// Validate a negotiated Edge message against the current durable lease.
    ///
    /// # Errors
    ///
    /// Rejects superseded leases, wrong sessions, ordering/direction errors,
    /// message-ID conflicts, and effects not owned by M3-004A.
    pub fn accept(
        &mut self,
        raw: &RawSyncMessage,
        authoritative: &AuthoritativeLease,
    ) -> Result<AcceptedInbound, SyncStateError> {
        if self.phase != StreamPhase::Negotiated {
            return Err(SyncStateError::UnexpectedMessage);
        }
        let lease = self.lease.ok_or(SyncStateError::AuthorityStale)?;
        if lease.validate_against(authoritative) != LeaseStatus::Current {
            self.phase = StreamPhase::TerminalError;
            return Err(SyncStateError::AuthorityStale);
        }
        self.accept_for_lease(raw, &lease)
    }

    /// Validate an exact acknowledgement against the lease that owns its
    /// already-committed directive, even if a reconnect has since advanced the
    /// current session head.
    ///
    /// # Errors
    ///
    /// Rejects non-acknowledgements, a lease other than this stream's issued
    /// lease, wrong sessions, ordering/direction errors, or identity conflicts.
    pub fn accept_issued_backpressure_ack(
        &mut self,
        raw: &RawSyncMessage,
        issued_lease: &SessionLease,
    ) -> Result<AcceptedInbound, SyncStateError> {
        if raw.kind != BodyKind::BackpressureAck {
            return Err(SyncStateError::UnexpectedMessage);
        }
        self.accept_for_lease(raw, issued_lease)
    }

    fn accept_for_lease(
        &mut self,
        raw: &RawSyncMessage,
        expected_lease: &SessionLease,
    ) -> Result<AcceptedInbound, SyncStateError> {
        if self.phase != StreamPhase::Negotiated {
            return Err(SyncStateError::UnexpectedMessage);
        }
        if self.lease.as_ref() != Some(expected_lease)
            || raw.message.session_id.as_slice() != expected_lease.session_id.as_bytes()
        {
            self.phase = StreamPhase::TerminalError;
            return Err(SyncStateError::AuthorityStale);
        }
        match raw.kind {
            BodyKind::EventBatch
            | BodyKind::EvidenceManifest
            | BodyKind::EvidenceUploadComplete
            | BodyKind::BackpressureAck
            | BodyKind::Heartbeat
            | BodyKind::Goodbye
            | BodyKind::Error => {}
            BodyKind::Hello => return Err(SyncStateError::UnexpectedMessage),
            BodyKind::SnapshotRequest | BodyKind::ArtifactPackageAck => {
                return Err(SyncStateError::UnsupportedEffect)
            }
            _ => return Err(SyncStateError::WrongDirection),
        }
        let digest: [u8; 32] = raw
            .message
            .operation_digest
            .as_slice()
            .try_into()
            .map_err(|_| SyncStateError::InvalidOperationDigest)?;
        let existing = self
            .hello_identity
            .as_ref()
            .filter(|(message_id, _)| message_id == &raw.message.message_id)
            .map(|(_, digest)| digest)
            .or_else(|| self.seen.get(&raw.message.message_id));
        let replay = match existing {
            Some(existing) if *existing == digest => ReplayDisposition::ExactReplay,
            Some(_) => {
                self.phase = StreamPhase::TerminalError;
                return Err(SyncStateError::IdempotencyConflict);
            }
            None => {
                if self.seen.len() >= MAX_RECENT_MESSAGE_IDS_PER_STREAM {
                    let Some(oldest) = self.seen_order.pop_front() else {
                        self.phase = StreamPhase::TerminalError;
                        return Err(SyncStateError::ReplayWindowInvariant);
                    };
                    if self.seen.remove(&oldest).is_none() {
                        self.phase = StreamPhase::TerminalError;
                        return Err(SyncStateError::ReplayWindowInvariant);
                    }
                }
                let message_id = raw.message.message_id.clone();
                self.seen.insert(message_id.clone(), digest);
                self.seen_order.push_back(message_id);
                ReplayDisposition::FirstSeen
            }
        };
        match raw.kind {
            BodyKind::EventBatch
            | BodyKind::EvidenceManifest
            | BodyKind::EvidenceUploadComplete
            | BodyKind::BackpressureAck
            | BodyKind::Heartbeat => {}
            BodyKind::Goodbye => self.phase = StreamPhase::Draining,
            BodyKind::Error => {
                let Some(sync_message::Body::Error(error)) = raw.message.body.as_ref() else {
                    return Err(SyncStateError::UnexpectedMessage);
                };
                let detail = error
                    .detail
                    .as_ref()
                    .ok_or(SyncStateError::UnexpectedMessage)?;
                let code = EngramErrorCode::try_from(detail.code)
                    .map_err(|_| SyncStateError::UnexpectedMessage)?;
                let retryable = matches!(
                    code,
                    EngramErrorCode::SequenceGap
                        | EngramErrorCode::SyncBackpressure
                        | EngramErrorCode::Retryable
                );
                if error.stream_terminal == retryable || detail.retryable != retryable {
                    return Err(SyncStateError::UnexpectedMessage);
                }
                if error.stream_terminal {
                    self.phase = StreamPhase::TerminalError;
                }
            }
            _ => unreachable!("body kind was validated before journal admission"),
        }
        Ok(AcceptedInbound {
            kind: raw.kind,
            replay,
        })
    }
}

#[allow(deprecated)]
fn validate_hello_scope(scope: &TrustedSyncScope, hello: &SyncHello) -> Result<(), SyncStateError> {
    if hello.robot_boot_id.as_slice() != scope.robot_boot_id.as_bytes() {
        return Err(SyncStateError::ScopeMismatch);
    }
    let manifest = hello
        .robot_manifest
        .as_ref()
        .ok_or(SyncStateError::ScopeMismatch)?;
    let deprecated_cursor_is_set = hello.last_acknowledged_source_sequence != 0;
    if manifest.robot_id.as_slice() != scope.robot_id.as_bytes()
        || !hello.supported_protocol_versions.is_empty()
        || deprecated_cursor_is_set
    {
        return Err(SyncStateError::ScopeMismatch);
    }
    if let Some(cursor) = hello.resume_cursor.as_ref() {
        if cursor.opaque_token.len() != 32
            || cursor.checkpoint_receipt_id.len() != 16
            || cursor.tenant_id.as_slice() != scope.tenant_id.as_bytes()
            || cursor.site_id.as_slice() != scope.site_id.as_bytes()
            || cursor.robot_id.as_slice() != scope.robot_id.as_bytes()
            || cursor.robot_boot_id.as_slice() != scope.robot_boot_id.as_bytes()
        {
            return Err(SyncStateError::ScopeMismatch);
        }
    }
    Ok(())
}

fn map_version_error(error: &ProtocolCompatibilityError) -> SyncStateError {
    match error {
        ProtocolCompatibilityError::IncompatibleMajor { .. }
        | ProtocolCompatibilityError::NoMutuallySupportedVersion { .. } => {
            SyncStateError::ProtocolVersion
        }
        ProtocolCompatibilityError::EmptyVersionOffer
        | ProtocolCompatibilityError::MalformedVersion { .. }
        | ProtocolCompatibilityError::TooManyOfferedVersions { .. }
        | ProtocolCompatibilityError::DuplicateOfferedVersion { .. }
        | ProtocolCompatibilityError::BuildMetadataNotAllowed { .. } => {
            SyncStateError::InvalidProtocolVersion
        }
    }
}
