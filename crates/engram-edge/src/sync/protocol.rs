//! Pure local-development projection of the unreleased Draft sync protocol.
//!
//! Tonic's generated client decodes `SyncMessage` before this module sees it.
//! Consequently, retained acknowledgement and receipt bytes are canonical Prost
//! re-encodings for the local candidate, not exact inbound wire evidence. They
//! have no production identity, signature, or Hub-durability authority.

use std::collections::{BTreeSet, HashSet};
use std::error::Error;
use std::fmt::{Debug, Display, Formatter};
use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::Uri;
use engram_core::artifact::canonicalize_artifact_versions;
use engram_core::proto::{
    sync_message, ArtifactVersion, BackpressureDirective, Compression, EdgeRuntimeArtifactStatus,
    EdgeRuntimeBacklog, EdgeRuntimeDegradedMode, EdgeRuntimeDegradedReasonCode,
    EdgeRuntimeDurableCapturePosture, EdgeRuntimeMemoryReadPosture, EdgeRuntimeObservation,
    EdgeRuntimeObservationStatus, EdgeRuntimeOperationalEnvelope,
    EdgeRuntimeProtectedActionPosture, EdgeRuntimeVerificationPosture, EngramErrorCode,
    ErrorDetail, EventAppendReasonCode, EventAppendStatus, EventEnvelope, EvidenceDurabilityAck,
    EvidenceKind, EvidenceManifest, EvidenceManifestEntry, EvidenceManifestStatus,
    EvidenceUploadComplete, HubDurabilityAuthority, HubDurabilityReceipt, PrivacyClass,
    ProtocolVersion, RetentionClass, RobotManifest, SyncBackpressure, SyncBackpressureAck,
    SyncCursor, SyncDirectiveStatus, SyncEventAck, SyncEventBatch, SyncGoodbye, SyncHeartbeat,
    SyncHello, SyncLane, SyncMessage,
};
use engram_core::sync::{
    is_canonical_runtime_text, operation_digest, ordered_event_batch_hash, MAX_EVENT_BATCH_BYTES,
    MAX_EVENT_BATCH_COUNT, MAX_EVENT_WIRE_BYTES,
};
use engram_version::{select_protocol_version, sync_runtime_observations_enabled, BuildInfo};
use prost::Message;
use sha2::{Digest as _, Sha256};
use uuid::{Uuid, Variant};

const HELLO_FIELD: u32 = 3;
const HELLO_ACK_FIELD: u32 = 4;
const EVENT_BATCH_FIELD: u32 = 5;
const EVENT_ACK_FIELD: u32 = 6;
const EVIDENCE_MANIFEST_FIELD: u32 = 7;
const EVIDENCE_UPLOAD_TICKET_FIELD: u32 = 8;
const HEARTBEAT_FIELD: u32 = 16;
const BACKPRESSURE_FIELD: u32 = 17;
const ERROR_FIELD: u32 = 18;
const GOODBYE_FIELD: u32 = 19;
const EVIDENCE_MANIFEST_ACK_FIELD: u32 = 20;
const EVIDENCE_UPLOAD_COMPLETE_FIELD: u32 = 21;
const EVIDENCE_DURABILITY_ACK_FIELD: u32 = 22;
const BACKPRESSURE_ACK_FIELD: u32 = 24;
const MAX_EVIDENCE_UPLOAD_BYTES: u64 = 64 * 1_024 * 1_024;
const EVIDENCE_UPLOAD_CAPABILITY_HEADER: &str = "x-engram-evidence-upload-capability";
const MAX_PROTOCOL_VERSIONS: usize = 32;
const MAX_PROTOCOL_VERSION_BYTES: usize = 128;
const MAX_BATCH_ID_BYTES: usize = 64;
const MAX_SAFE_TEXT_BYTES: usize = 1_024;
const MAX_RELATED_OBJECT_IDS: usize = 64;
const MAX_RELATED_OBJECT_ID_BYTES: usize = 64;
const MAX_LOCAL_BACKPRESSURE_LIFETIME: std::time::Duration = std::time::Duration::from_mins(10);
const MAX_CACHED_BACKPRESSURE_OUTCOMES: usize = 64;

/// Exact local tenant/site/robot/boot Scope asserted during the Draft handshake.
#[allow(
    clippy::struct_field_names,
    reason = "canonical EMP Scope identity field names"
)]
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct LocalSyncScope {
    tenant_id: [u8; 16],
    site_id: [u8; 16],
    robot_id: [u8; 16],
    robot_boot_id: [u8; 16],
}

impl Debug for LocalSyncScope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LocalSyncScope")
            .field("tenant_id", &"<redacted>")
            .field("site_id", &"<redacted>")
            .field("robot_id", &"<redacted>")
            .field("robot_boot_id", &"<redacted>")
            .finish()
    }
}

impl LocalSyncScope {
    /// Constructs one local Scope from four `UUIDv7` identities.
    ///
    /// # Errors
    ///
    /// Returns [`ProtocolError::InvalidScope`] if any identity is not `UUIDv7`.
    pub fn try_new(
        tenant_id: [u8; 16],
        site_id: [u8; 16],
        robot_id: [u8; 16],
        robot_boot_id: [u8; 16],
    ) -> Result<Self, ProtocolError> {
        if [tenant_id, site_id, robot_id, robot_boot_id]
            .into_iter()
            .any(|identity| !is_uuid_v7(identity))
        {
            return Err(ProtocolError::InvalidScope);
        }
        Ok(Self {
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
        })
    }

    #[must_use]
    pub const fn tenant_id(self) -> [u8; 16] {
        self.tenant_id
    }

    #[must_use]
    pub const fn site_id(self) -> [u8; 16] {
        self.site_id
    }

    #[must_use]
    pub const fn robot_id(self) -> [u8; 16] {
        self.robot_id
    }

    #[must_use]
    pub const fn robot_boot_id(self) -> [u8; 16] {
        self.robot_boot_id
    }
}

/// Stable, value-free local Draft protocol failure classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    InvalidScope,
    InvalidProtocolVersion,
    InvalidCursor,
    InvalidBatch,
    InvalidEnvelope,
    InvalidOperationDigest,
    InvalidAcknowledgement,
    InvalidEvidence,
    InvalidBackpressure,
    InvalidRuntimeObservation,
    UnsupportedLocalEffect,
    RemoteRetryable,
    RemoteTerminal,
}

impl ProtocolError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidScope => "INVALID_SCOPE",
            Self::InvalidProtocolVersion => "INVALID_PROTOCOL_VERSION",
            Self::InvalidCursor => "INVALID_CURSOR",
            Self::InvalidBatch => "INVALID_BATCH",
            Self::InvalidEnvelope => "INVALID_ENVELOPE",
            Self::InvalidOperationDigest => "INVALID_OPERATION_DIGEST",
            Self::InvalidAcknowledgement => "INVALID_ACKNOWLEDGEMENT",
            Self::InvalidEvidence => "INVALID_EVIDENCE",
            Self::InvalidBackpressure => "INVALID_BACKPRESSURE",
            Self::InvalidRuntimeObservation => "INVALID_RUNTIME_OBSERVATION",
            Self::UnsupportedLocalEffect => "UNSUPPORTED_LOCAL_EFFECT",
            Self::RemoteRetryable => "REMOTE_RETRYABLE",
            Self::RemoteTerminal => "REMOTE_TERMINAL",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LocalBackpressureEffect {
    EventBatchSize(u32),
    PauseEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ActiveBackpressure {
    expires_at: SystemTime,
    effect: LocalBackpressureEffect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct BackpressureHead {
    directive_id: [u8; 16],
    revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct BackpressureOutcome {
    directive_id: [u8; 16],
    directive_message_id: [u8; 16],
    directive_trace_id: [u8; 16],
    acknowledgement_message_id: [u8; 16],
    revision: u64,
    operation_digest: [u8; 32],
    status: SyncDirectiveStatus,
}

/// In-memory, session-bound controller for the authenticated local-development
/// subset of the Draft backpressure protocol.
///
/// One controller owns at most one active directive. Reconnect constructs a
/// fresh controller from the new negotiation and therefore restores defaults.
/// Every admitted outcome remains cached for exact replay; a session fails
/// closed at the fixed cache bound rather than evicting replay identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackpressureController {
    session_id: [u8; 16],
    negotiated_event_batch_size: u32,
    authenticated_hub: bool,
    evidence_available: bool,
    active: Option<ActiveBackpressure>,
    head: Option<BackpressureHead>,
    outcomes: Vec<BackpressureOutcome>,
    applied_directives: u64,
}

impl BackpressureController {
    /// Starts one session at its negotiated defaults.
    #[must_use]
    pub const fn new(
        session: &ValidatedHelloAck,
        authenticated_hub: bool,
        evidence_configured: bool,
    ) -> Self {
        Self {
            session_id: session.session_id,
            negotiated_event_batch_size: session.maximum_event_batch_size,
            authenticated_hub,
            evidence_available: session.maximum_evidence_batch_bytes > 0 && evidence_configured,
            active: None,
            head: None,
            outcomes: Vec::new(),
            applied_directives: 0,
        }
    }

    /// Applies one independently initiated Hub directive and constructs the
    /// exact session-bound acknowledgement.
    ///
    /// # Errors
    ///
    /// Rejects unauthenticated issuers, malformed envelopes or bodies, invalid
    /// revision/supersession, unsafe limits, and lifetimes beyond ten minutes.
    #[allow(
        clippy::too_many_lines,
        reason = "one ordered backpressure revision and acknowledgement state machine"
    )]
    pub fn apply(
        &mut self,
        response: &SyncMessage,
        now: SystemTime,
        acknowledgement_message_id: [u8; 16],
    ) -> Result<SyncMessage, ProtocolError> {
        if !self.authenticated_hub {
            return Err(ProtocolError::UnsupportedLocalEffect);
        }
        if !is_uuid_v7(acknowledgement_message_id) {
            return Err(ProtocolError::InvalidEnvelope);
        }
        let Some(sync_message::Body::Backpressure(body)) = response.body.as_ref() else {
            return Err(ProtocolError::InvalidBackpressure);
        };
        let envelope = validate_independent_backpressure_envelope(response, self.session_id, body)?;
        let directive_id =
            fixed_uuid_v7(&body.directive_id).ok_or(ProtocolError::InvalidBackpressure)?;
        if body.revision == 0
            || body.retry_after_ms != 0
            || !bounded_text(&body.safe_reason)
            || SyncLane::try_from(body.lane).map_or(true, |lane| lane == SyncLane::Unspecified)
        {
            return Err(ProtocolError::InvalidBackpressure);
        }
        if !body.supersedes_directive_id.is_empty()
            && fixed_uuid_v7(&body.supersedes_directive_id).is_none()
        {
            return Err(ProtocolError::InvalidBackpressure);
        }
        if let Some(outcome) = self
            .outcomes
            .iter()
            .find(|outcome| {
                outcome.directive_id == directive_id
                    || outcome.directive_message_id == envelope.message_id
                    || outcome.revision == body.revision
            })
            .copied()
        {
            if outcome.directive_id != directive_id
                || outcome.directive_message_id != envelope.message_id
                || outcome.directive_trace_id.as_slice() != response.trace_id
                || outcome.revision != body.revision
                || outcome.operation_digest != envelope.operation_digest
            {
                return Err(ProtocolError::InvalidBackpressure);
            }
            return Ok(backpressure_ack(
                response,
                directive_id,
                body.revision,
                outcome.status,
                outcome.acknowledgement_message_id,
            ));
        }
        if self.outcomes.len() >= MAX_CACHED_BACKPRESSURE_OUTCOMES {
            return Err(ProtocolError::InvalidBackpressure);
        }

        let expires_at = body
            .expires_at
            .as_ref()
            .and_then(timestamp_to_system_time)
            .ok_or(ProtocolError::InvalidBackpressure)?;
        let effect = validated_local_backpressure_effect(
            body,
            self.negotiated_event_batch_size,
            self.evidence_available,
        )?;
        if expires_at > now
            && expires_at
                .duration_since(now)
                .map_err(|_| ProtocolError::InvalidBackpressure)?
                > MAX_LOCAL_BACKPRESSURE_LIFETIME
        {
            return Err(ProtocolError::InvalidBackpressure);
        }

        if let Some(head) = self.head {
            if body.revision < head.revision {
                return self.cache_backpressure_ack(
                    response,
                    &envelope,
                    directive_id,
                    body.revision,
                    SyncDirectiveStatus::Superseded,
                    acknowledgement_message_id,
                );
            }
            if body.revision == head.revision {
                return Err(ProtocolError::InvalidBackpressure);
            }
            if body.supersedes_directive_id.as_slice() != head.directive_id {
                return self.cache_backpressure_ack(
                    response,
                    &envelope,
                    directive_id,
                    body.revision,
                    SyncDirectiveStatus::Rejected,
                    acknowledgement_message_id,
                );
            }
        } else if !body.supersedes_directive_id.is_empty() {
            return self.cache_backpressure_ack(
                response,
                &envelope,
                directive_id,
                body.revision,
                SyncDirectiveStatus::Rejected,
                acknowledgement_message_id,
            );
        }

        let status = match effect {
            None => SyncDirectiveStatus::Rejected,
            Some(effect) => {
                if expires_at <= now {
                    self.active = None;
                    SyncDirectiveStatus::Expired
                } else {
                    self.active = Some(ActiveBackpressure { expires_at, effect });
                    self.applied_directives = self.applied_directives.saturating_add(1);
                    SyncDirectiveStatus::Applied
                }
            }
        };
        self.head = Some(BackpressureHead {
            directive_id,
            revision: body.revision,
        });
        self.cache_backpressure_ack(
            response,
            &envelope,
            directive_id,
            body.revision,
            status,
            acknowledgement_message_id,
        )
    }

    fn cache_backpressure_ack(
        &mut self,
        response: &SyncMessage,
        envelope: &ValidatedEnvelope,
        directive_id: [u8; 16],
        revision: u64,
        status: SyncDirectiveStatus,
        acknowledgement_message_id: [u8; 16],
    ) -> Result<SyncMessage, ProtocolError> {
        if self.outcomes.len() >= MAX_CACHED_BACKPRESSURE_OUTCOMES {
            return Err(ProtocolError::InvalidBackpressure);
        }
        self.outcomes.push(BackpressureOutcome {
            directive_id,
            directive_message_id: envelope.message_id,
            directive_trace_id: fixed_bytes(&response.trace_id)
                .ok_or(ProtocolError::InvalidEnvelope)?,
            acknowledgement_message_id,
            revision,
            operation_digest: envelope.operation_digest,
            status,
        });
        Ok(backpressure_ack(
            response,
            directive_id,
            revision,
            status,
            acknowledgement_message_id,
        ))
    }

    /// Effective Event count ceiling, restoring the negotiated default after
    /// expiry. Evidence directives never alter this value.
    #[must_use]
    pub fn maximum_event_batch_size(&self, now: SystemTime) -> u32 {
        self.active
            .filter(|active| active.expires_at > now)
            .and_then(|active| match active.effect {
                LocalBackpressureEffect::EventBatchSize(value) => Some(value),
                LocalBackpressureEffect::PauseEvidence => None,
            })
            .unwrap_or(self.negotiated_event_batch_size)
    }

    /// Whether selection of a new Evidence upload is paused. Event metadata is
    /// deliberately outside this effect.
    #[must_use]
    pub fn evidence_upload_paused(&self, now: SystemTime) -> bool {
        self.active.is_some_and(|active| {
            active.expires_at > now && active.effect == LocalBackpressureEffect::PauseEvidence
        })
    }

    /// Expiry of the active Evidence pause, if one remains in force.
    #[must_use]
    pub fn evidence_resume_at(&self, now: SystemTime) -> Option<SystemTime> {
        self.active.and_then(|active| {
            (active.expires_at > now && active.effect == LocalBackpressureEffect::PauseEvidence)
                .then_some(active.expires_at)
        })
    }

    /// Number of unique supported directives applied in this session.
    #[must_use]
    pub const fn applied_directives(&self) -> u64 {
        self.applied_directives
    }
}

fn validate_independent_backpressure_envelope(
    response: &SyncMessage,
    session_id: [u8; 16],
    body: &SyncBackpressure,
) -> Result<ValidatedEnvelope, ProtocolError> {
    let message_id = fixed_uuid_v7(&response.message_id).ok_or(ProtocolError::InvalidEnvelope)?;
    let observed_digest: [u8; 32] = response
        .operation_digest
        .as_slice()
        .try_into()
        .map_err(|_| ProtocolError::InvalidOperationDigest)?;
    if response.trace_id.len() != 16
        || response.session_id.as_slice() != session_id
        || !response.in_reply_to_message_id.is_empty()
    {
        return Err(ProtocolError::InvalidEnvelope);
    }
    if observed_digest != operation_digest(BACKPRESSURE_FIELD, &body.encode_to_vec()) {
        return Err(ProtocolError::InvalidOperationDigest);
    }
    Ok(ValidatedEnvelope {
        message_id,
        operation_digest: observed_digest,
        session_id: Some(session_id),
    })
}

fn validated_local_backpressure_effect(
    body: &SyncBackpressure,
    negotiated_event_batch_size: u32,
    evidence_available: bool,
) -> Result<Option<LocalBackpressureEffect>, ProtocolError> {
    let directive = BackpressureDirective::try_from(body.directive)
        .map_err(|_| ProtocolError::InvalidBackpressure)?;
    let lane = SyncLane::try_from(body.lane).map_err(|_| ProtocolError::InvalidBackpressure)?;
    if body.maximum_event_batch_bytes != 0 || body.maximum_evidence_upload_bytes != 0 {
        return Err(ProtocolError::InvalidBackpressure);
    }
    match (directive, lane) {
        (BackpressureDirective::ReduceBatchSize, SyncLane::Events)
            if (1..negotiated_event_batch_size).contains(&body.recommended_batch_size) =>
        {
            Ok(Some(LocalBackpressureEffect::EventBatchSize(
                body.recommended_batch_size,
            )))
        }
        (BackpressureDirective::PauseEvidenceUpload, SyncLane::Evidence)
            if body.recommended_batch_size == 0 && evidence_available =>
        {
            Ok(Some(LocalBackpressureEffect::PauseEvidence))
        }
        (BackpressureDirective::PauseEvidenceUpload, SyncLane::Evidence)
            if body.recommended_batch_size == 0 =>
        {
            Ok(None)
        }
        (
            BackpressureDirective::MetadataOnly
            | BackpressureDirective::RetainSelectedLocally
            | BackpressureDirective::DropPolicyPermittedPayloads,
            _,
        ) if body.recommended_batch_size == 0 => Ok(None),
        _ => Err(ProtocolError::InvalidBackpressure),
    }
}

fn backpressure_ack(
    response: &SyncMessage,
    directive_id: [u8; 16],
    revision: u64,
    status: SyncDirectiveStatus,
    message_id: [u8; 16],
) -> SyncMessage {
    let error = (status == SyncDirectiveStatus::Rejected).then(|| ErrorDetail {
        code: EngramErrorCode::SyncBackpressure as i32,
        human_safe_message: "backpressure directive is outside the local candidate".to_owned(),
        retryable: false,
        trace_id: response.trace_id.clone(),
        suggested_recovery: "issue REDUCE_BATCH_SIZE or PAUSE_EVIDENCE_UPLOAD".to_owned(),
        ..ErrorDetail::default()
    });
    let body = SyncBackpressureAck {
        directive_id: directive_id.to_vec(),
        revision,
        status: status as i32,
        error,
    };
    let mut message = outbound_message(
        BACKPRESSURE_ACK_FIELD,
        &body,
        sync_message::Body::BackpressureAck(body.clone()),
        message_id,
        fixed_bytes(&response.trace_id).unwrap_or([0; 16]),
        Some(fixed_bytes(&response.session_id).unwrap_or([0; 16])),
    );
    message
        .in_reply_to_message_id
        .clone_from(&response.message_id);
    message
}

impl Display for ProtocolError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl Error for ProtocolError {}

/// Negotiated local session state safe to pass to the transport and store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedHelloAck {
    session_id: [u8; 16],
    session_epoch: u64,
    selected_version: String,
    cursor: SyncCursor,
    maximum_event_batch_size: u32,
    maximum_evidence_batch_bytes: u64,
    artifact_update_hints: Vec<ArtifactVersion>,
}

impl ValidatedHelloAck {
    /// Returns the Hub-issued session identity.
    #[must_use]
    pub const fn session_id(&self) -> [u8; 16] {
        self.session_id
    }

    /// Returns the monotonic local session epoch.
    #[must_use]
    pub const fn session_epoch(&self) -> u64 {
        self.session_epoch
    }

    /// Returns the exact negotiated Draft protocol version.
    #[must_use]
    pub fn selected_version(&self) -> &str {
        &self.selected_version
    }

    /// Returns whether the exact negotiated Draft version authorizes runtime
    /// heartbeat and Goodbye fields.
    #[must_use]
    pub fn runtime_observations_enabled(&self) -> bool {
        sync_runtime_observations_enabled(&self.selected_version)
    }

    /// Returns the Scope-bound cursor supplied by the Hub.
    #[must_use]
    pub const fn cursor(&self) -> &SyncCursor {
        &self.cursor
    }

    /// Returns the negotiated maximum number of Events per batch.
    #[must_use]
    pub const fn maximum_event_batch_size(&self) -> u32 {
        self.maximum_event_batch_size
    }

    /// Returns the negotiated maximum bytes for one local MCAP upload.
    #[must_use]
    pub const fn maximum_evidence_batch_bytes(&self) -> u64 {
        self.maximum_evidence_batch_bytes
    }

    /// Returns the Hub's complete validated site artifact snapshot.
    ///
    /// These are comparison hints only. They do not authorize package download,
    /// signature acceptance, staging, or activation.
    #[must_use]
    pub fn artifact_update_hints(&self) -> &[ArtifactVersion] {
        &self.artifact_update_hints
    }
}

/// Local Event result classes retained without upgrading their authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalEventResultStatus {
    Accepted,
    Duplicate,
    Retryable,
    Rejected,
    Quarantined,
}

/// Bounded structured error facts from one local Event result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidatedLocalError {
    pub(crate) code: i32,
    pub(crate) retryable: bool,
}

/// Validated local-only receipt binding. Canonical bytes are not inbound wire evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedLocalReceipt {
    pub(crate) receipt_id: [u8; 16],
    pub(crate) original_session_id: [u8; 16],
    pub(crate) canonical_receipt_bytes: Vec<u8>,
}

impl ValidatedLocalReceipt {
    /// Exact local-only receipt identity.
    #[must_use]
    pub const fn receipt_id(&self) -> [u8; 16] {
        self.receipt_id
    }

    /// Returns the session that originally issued this local-only receipt.
    #[must_use]
    pub const fn original_session_id(&self) -> [u8; 16] {
        self.original_session_id
    }

    /// Returns the canonical typed receipt bytes retained as local evidence.
    #[must_use]
    pub fn canonical_receipt_bytes(&self) -> &[u8] {
        &self.canonical_receipt_bytes
    }
}

/// One ordered, item-bound local Event result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedLocalEventResult {
    pub(crate) input_index: u32,
    pub(crate) event_id: [u8; 16],
    pub(crate) event_wire_sha256: [u8; 32],
    pub(crate) status: LocalEventResultStatus,
    pub(crate) reason_code: i32,
    pub(crate) error: Option<ValidatedLocalError>,
    pub(crate) receipt: Option<ValidatedLocalReceipt>,
}

impl ValidatedLocalEventResult {
    /// Returns the validated local result class.
    #[must_use]
    pub const fn status(&self) -> LocalEventResultStatus {
        self.status
    }

    /// Returns the validated local-only receipt, when this result is durable.
    #[must_use]
    pub const fn receipt(&self) -> Option<&ValidatedLocalReceipt> {
        self.receipt.as_ref()
    }
}

/// Protocol-validated local Event acknowledgement ready for one `SQLite` transaction.
///
/// The durable store still proves the committed cursor against all previously
/// journaled item receipts. That stateful proof cannot be completed from one
/// acknowledgement in isolation after a partial retry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedLocalEventAck {
    pub(crate) response_message_id: [u8; 16],
    pub(crate) response_operation_digest: [u8; 32],
    pub(crate) canonical_ack_body_bytes: Vec<u8>,
    pub(crate) committed_cursor: SyncCursor,
    pub(crate) batch_id: Vec<u8>,
    pub(crate) batch_hash: [u8; 32],
    pub(crate) results: Vec<ValidatedLocalEventResult>,
}

impl ValidatedLocalEventAck {
    /// Returns the validated committed cursor.
    #[must_use]
    pub const fn committed_cursor(&self) -> &SyncCursor {
        &self.committed_cursor
    }

    /// Returns the validated batch identifier.
    #[must_use]
    pub fn batch_id(&self) -> &[u8] {
        &self.batch_id
    }

    /// Returns the validated ordered batch hash.
    #[must_use]
    pub const fn batch_hash(&self) -> [u8; 32] {
        self.batch_hash
    }

    /// Returns all validated ordered item results.
    #[must_use]
    pub fn results(&self) -> &[ValidatedLocalEventResult] {
        &self.results
    }

    /// Returns the canonical typed acknowledgement bytes retained locally.
    #[must_use]
    pub fn canonical_ack_body_bytes(&self) -> &[u8] {
        &self.canonical_ack_body_bytes
    }
}

/// One locally durable Event identity and its exact immutable wire.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalEventWire {
    pub event_id: [u8; 16],
    pub exact_wire: Vec<u8>,
}

/// Constructed Event operation plus canonical body evidence for durable retry.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedLocalEventBatch {
    pub message: SyncMessage,
    pub canonical_body_bytes: Vec<u8>,
    pub batch_hash: [u8; 32],
}

/// One exact one-entry local Evidence manifest ready for transport.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedLocalEvidenceManifest {
    pub message: SyncMessage,
    entry: EvidenceManifestEntry,
    manifest_id: [u8; 16],
    manifest_hash: [u8; 32],
}

impl PreparedLocalEvidenceManifest {
    /// Exact descriptor advertised without its private local locator.
    #[must_use]
    pub const fn entry(&self) -> &EvidenceManifestEntry {
        &self.entry
    }

    /// Local candidate manifest identity.
    #[must_use]
    pub const fn manifest_id(&self) -> [u8; 16] {
        self.manifest_id
    }

    /// Candidate SHA-256 over the sole canonical descriptor bytes.
    #[must_use]
    pub const fn manifest_hash(&self) -> [u8; 32] {
        self.manifest_hash
    }
}

/// Validated result of advertising one local Evidence descriptor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LocalEvidenceManifestDisposition {
    /// Hub issued no durability receipt and requires an upload ticket next.
    UploadRequired,
    /// Exact Evidence was already locally durable at the Hub candidate.
    AlreadyDurable(ValidatedLocalReceipt),
}

/// Strict numeric-loopback PUT capability bound to one Evidence identity.
#[derive(Clone, Eq, PartialEq)]
pub struct ValidatedEvidenceUploadTicket {
    ticket_id: [u8; 16],
    evidence_id: [u8; 16],
    evidence_sha256: [u8; 32],
    evidence_byte_size: u64,
    upload_uri: Uri,
    expires_at_seconds: i64,
    expires_at_nanos: u32,
}

impl Debug for ValidatedEvidenceUploadTicket {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ValidatedEvidenceUploadTicket")
            .field("ticket_id", &"<redacted>")
            .field("evidence_id", &"<redacted>")
            .field("evidence_sha256", &"<redacted>")
            .field("evidence_byte_size", &self.evidence_byte_size)
            .field("upload_uri", &"<redacted>")
            .field("expires_at_seconds", &self.expires_at_seconds)
            .field("expires_at_nanos", &self.expires_at_nanos)
            .finish()
    }
}

impl ValidatedEvidenceUploadTicket {
    /// Exact Hub-issued local candidate ticket identity.
    #[must_use]
    pub const fn ticket_id(&self) -> [u8; 16] {
        self.ticket_id
    }

    /// Exact Evidence identity bound by the ticket.
    #[must_use]
    pub const fn evidence_id(&self) -> [u8; 16] {
        self.evidence_id
    }

    /// Exact expected Evidence SHA-256.
    #[must_use]
    pub const fn evidence_sha256(&self) -> [u8; 32] {
        self.evidence_sha256
    }

    /// Exact expected Evidence size.
    #[must_use]
    pub const fn evidence_byte_size(&self) -> u64 {
        self.evidence_byte_size
    }

    pub(crate) const fn upload_uri(&self) -> &Uri {
        &self.upload_uri
    }

    pub(crate) const fn expires_at_seconds(&self) -> i64 {
        self.expires_at_seconds
    }

    pub(crate) const fn expires_at_nanos(&self) -> u32 {
        self.expires_at_nanos
    }
}

/// Builds the first `HELLO` for a new local stream without artifact assertions.
///
/// This compatibility wrapper preserves the pre-M3-004 Rust call shape.
/// Call [`build_hello_with_artifact_versions`] to make a bounded assertion.
///
/// # Errors
///
/// Rejects malformed version offers or a cursor outside `scope`.
pub fn build_hello(
    scope: &LocalSyncScope,
    offered_versions: &[String],
    resume_cursor: Option<SyncCursor>,
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> Result<SyncMessage, ProtocolError> {
    build_hello_with_artifact_versions(
        scope,
        offered_versions,
        &[],
        resume_cursor,
        message_id,
        trace_id,
    )
}

/// Builds the first `HELLO` for a new local stream with artifact assertions.
///
/// # Errors
///
/// Rejects malformed version offers or artifact assertions, or a cursor outside
/// `scope`.
pub fn build_hello_with_artifact_versions(
    scope: &LocalSyncScope,
    offered_versions: &[String],
    local_artifact_versions: &[ArtifactVersion],
    resume_cursor: Option<SyncCursor>,
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> Result<SyncMessage, ProtocolError> {
    validate_version_offer(offered_versions)?;
    let local_artifact_versions = canonicalize_artifact_versions(local_artifact_versions.to_vec())
        .map_err(|_| ProtocolError::InvalidEnvelope)?;
    if resume_cursor
        .as_ref()
        .is_some_and(|cursor| validate_sync_cursor(scope, cursor).is_err())
    {
        return Err(ProtocolError::InvalidCursor);
    }
    let body = SyncHello {
        robot_manifest: Some(RobotManifest {
            robot_id: scope.robot_id.to_vec(),
            ..RobotManifest::default()
        }),
        robot_boot_id: scope.robot_boot_id.to_vec(),
        protocol_versions: offered_versions
            .iter()
            .map(|version| ProtocolVersion {
                canonical_semver: version.clone(),
            })
            .collect(),
        local_artifact_versions,
        resume_cursor,
        ..SyncHello::default()
    };
    Ok(outbound_message(
        HELLO_FIELD,
        &body,
        sync_message::Body::Hello(body.clone()),
        message_id,
        trace_id,
        None,
    ))
}

/// Validates a generated-client local `HELLO_ACK`.
///
/// # Errors
///
/// Fails closed on envelope, version, session, Scope, cursor, remote error, or
/// unsupported-effect mismatches.
pub fn validate_hello_ack(
    scope: &LocalSyncScope,
    offered_versions: &[String],
    sent_resume_cursor: Option<&SyncCursor>,
    replaying_pending_operation: bool,
    request: &SyncMessage,
    response: &SyncMessage,
) -> Result<ValidatedHelloAck, ProtocolError> {
    validate_version_offer(offered_versions)?;
    validate_hello_request(request)?;
    let body = match response.body.as_ref() {
        Some(sync_message::Body::HelloAck(body)) => body,
        Some(sync_message::Body::Error(error)) => {
            validate_remote_error(request, response, error, SessionExpectation::Empty)?;
            unreachable!("validated remote errors return an error")
        }
        Some(_) => return Err(ProtocolError::UnsupportedLocalEffect),
        None => return Err(ProtocolError::InvalidEnvelope),
    };
    let body_wire = body.encode_to_vec();
    let envelope = validate_response_envelope(
        request,
        response,
        HELLO_ACK_FIELD,
        &body_wire,
        SessionExpectation::AnyUuidV7,
    )?;

    #[allow(deprecated)]
    if !body.selected_protocol_version.is_empty()
        || body.next_required_source_sequence != 0
        || !body.upload_priorities.is_empty()
        || body.maximum_evidence_batch_bytes > MAX_EVIDENCE_UPLOAD_BYTES
        || body.maximum_event_batch_size == 0
        || usize::try_from(body.maximum_event_batch_size)
            .map_or(true, |limit| limit > MAX_EVENT_BATCH_COUNT)
    {
        return Err(ProtocolError::UnsupportedLocalEffect);
    }
    let site_artifact_versions =
        canonicalize_artifact_versions(body.site_artifact_versions.clone())
            .map_err(|_| ProtocolError::InvalidAcknowledgement)?;
    let selected_version = body
        .selected_version
        .as_ref()
        .map(|version| version.canonical_semver.as_str())
        .ok_or(ProtocolError::InvalidProtocolVersion)?;
    if !offered_versions
        .iter()
        .any(|offered| offered == selected_version)
        || !BuildInfo::current()
            .emp_supported_versions
            .contains(&selected_version)
    {
        return Err(ProtocolError::InvalidProtocolVersion);
    }
    let session = body
        .session
        .as_ref()
        .ok_or(ProtocolError::InvalidEnvelope)?;
    let session_id = fixed_uuid_v7(&session.session_id).ok_or(ProtocolError::InvalidEnvelope)?;
    if session.session_epoch == 0
        || envelope.session_id != Some(session_id)
        || session.tenant_id.as_slice() != scope.tenant_id
        || session.site_id.as_slice() != scope.site_id
        || session.robot_id.as_slice() != scope.robot_id
        || session.robot_boot_id.as_slice() != scope.robot_boot_id
    {
        return Err(ProtocolError::InvalidScope);
    }
    let cursor = body
        .resume_cursor
        .clone()
        .ok_or(ProtocolError::InvalidCursor)?;
    validate_sync_cursor(scope, &cursor)?;
    if !replaying_pending_operation && sent_resume_cursor.is_some_and(|sent| sent != &cursor) {
        return Err(ProtocolError::InvalidCursor);
    }
    Ok(ValidatedHelloAck {
        session_id,
        session_epoch: session.session_epoch,
        selected_version: selected_version.to_owned(),
        cursor,
        maximum_event_batch_size: body.maximum_event_batch_size,
        maximum_evidence_batch_bytes: body.maximum_evidence_batch_bytes,
        artifact_update_hints: site_artifact_versions,
    })
}

/// Builds one bounded exact-wire local Event batch.
///
/// # Errors
///
/// Rejects wrong-Scope cursors, invalid identifiers, empty/oversized batches,
/// invalid Event identity bindings, or counts above the negotiated maximum.
pub fn build_event_batch(
    scope: &LocalSyncScope,
    session: &ValidatedHelloAck,
    prior_cursor: SyncCursor,
    message_id: [u8; 16],
    trace_id: [u8; 16],
    batch_id: [u8; 16],
    events: &[LocalEventWire],
) -> Result<PreparedLocalEventBatch, ProtocolError> {
    validate_sync_cursor(scope, &prior_cursor)?;
    let negotiated_limit = usize::try_from(session.maximum_event_batch_size)
        .map_err(|_| ProtocolError::InvalidBatch)?;
    validate_event_wires(events, negotiated_limit)?;
    let wires = events
        .iter()
        .map(|event| event.exact_wire.as_slice())
        .collect::<Vec<_>>();
    let batch_hash = ordered_event_batch_hash(&wires);
    let uncompressed_event_bytes = wires.iter().try_fold(0_u64, |total, wire| {
        total.checked_add(u64::try_from(wire.len()).ok()?)
    });
    let body = SyncEventBatch {
        batch_id: batch_id.to_vec(),
        compression: Compression::None as i32,
        batch_hash: batch_hash.to_vec(),
        event_wires: events
            .iter()
            .map(|event| event.exact_wire.clone())
            .collect(),
        prior_cursor: Some(prior_cursor),
        uncompressed_event_bytes: uncompressed_event_bytes.ok_or(ProtocolError::InvalidBatch)?,
        ..SyncEventBatch::default()
    };
    let canonical_body_bytes = body.encode_to_vec();
    let message = outbound_message(
        EVENT_BATCH_FIELD,
        &body,
        sync_message::Body::EventBatch(body.clone()),
        message_id,
        trace_id,
        Some(session.session_id),
    );
    Ok(PreparedLocalEventBatch {
        message,
        canonical_body_bytes,
        batch_hash,
    })
}

/// Builds one local-only manifest containing exactly one unencrypted MCAP.
///
/// The candidate manifest hash is SHA-256 over the sole canonical descriptor
/// encoding. It is not an accepted production manifest-hash profile.
///
/// # Errors
///
/// Rejects wrong-Scope, malformed, encrypted, non-MCAP, oversized, or invalid
/// identity/classification facts.
pub fn build_evidence_manifest(
    scope: &LocalSyncScope,
    session: &ValidatedHelloAck,
    entry: EvidenceManifestEntry,
    message_id: [u8; 16],
    trace_id: [u8; 16],
    manifest_id: [u8; 16],
) -> Result<PreparedLocalEvidenceManifest, ProtocolError> {
    validate_evidence_entry(scope, &entry, session.maximum_evidence_batch_bytes)?;
    if !is_uuid_v7(message_id) || !is_uuid_v7(trace_id) || !is_uuid_v7(manifest_id) {
        return Err(ProtocolError::InvalidEvidence);
    }
    let manifest_hash: [u8; 32] = Sha256::digest(entry.encode_to_vec()).into();
    let body = EvidenceManifest {
        manifest_hash: manifest_hash.to_vec(),
        manifest_id: manifest_id.to_vec(),
        descriptors: vec![entry.clone()],
        ..EvidenceManifest::default()
    };
    let message = outbound_message(
        EVIDENCE_MANIFEST_FIELD,
        &body,
        sync_message::Body::EvidenceManifest(body.clone()),
        message_id,
        trace_id,
        Some(session.session_id),
    );
    Ok(PreparedLocalEvidenceManifest {
        message,
        entry,
        manifest_id,
        manifest_hash,
    })
}

/// Validates the sole per-item result for a one-entry local manifest.
///
/// # Errors
///
/// Rejects envelope, identity, hash, status/error, or local receipt mismatches.
pub fn validate_evidence_manifest_ack(
    request: &SyncMessage,
    response: &SyncMessage,
) -> Result<LocalEvidenceManifestDisposition, ProtocolError> {
    let (manifest, entry) = validate_manifest_request(request)?;
    let ack = match response.body.as_ref() {
        Some(sync_message::Body::EvidenceManifestAck(ack)) => ack,
        Some(sync_message::Body::Error(error)) => {
            validate_remote_error(
                request,
                response,
                error,
                SessionExpectation::Exact(request_session(request)?),
            )?;
            unreachable!("validated remote errors return an error")
        }
        Some(_) => return Err(ProtocolError::UnsupportedLocalEffect),
        None => return Err(ProtocolError::InvalidEnvelope),
    };
    validate_response_envelope(
        request,
        response,
        EVIDENCE_MANIFEST_ACK_FIELD,
        &ack.encode_to_vec(),
        SessionExpectation::Exact(request_session(request)?),
    )?;
    let [result] = ack.results.as_slice() else {
        return Err(ProtocolError::InvalidEvidence);
    };
    if ack.manifest_id != manifest.manifest_id
        || ack.manifest_hash != manifest.manifest_hash
        || result.evidence_id != entry.evidence_id
        || result.evidence_sha256 != entry.sha256
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    match EvidenceManifestStatus::try_from(result.status) {
        Ok(EvidenceManifestStatus::UploadRequired)
            if result.error.is_none() && result.durability_receipt.is_none() =>
        {
            Ok(LocalEvidenceManifestDisposition::UploadRequired)
        }
        Ok(EvidenceManifestStatus::AlreadyDurable) if result.error.is_none() => {
            let receipt = result
                .durability_receipt
                .as_ref()
                .ok_or(ProtocolError::InvalidEvidence)
                .and_then(|receipt| {
                    validated_local_receipt(
                        receipt,
                        &manifest.manifest_id,
                        fixed_uuid_v7(&entry.evidence_id).ok_or(ProtocolError::InvalidEvidence)?,
                        fixed_bytes(&entry.sha256).ok_or(ProtocolError::InvalidEvidence)?,
                    )
                })?;
            Ok(LocalEvidenceManifestDisposition::AlreadyDurable(receipt))
        }
        Ok(EvidenceManifestStatus::RetryableError) if result.durability_receipt.is_none() => {
            let error = result
                .error
                .as_ref()
                .ok_or(ProtocolError::InvalidEvidence)
                .and_then(|error| validated_item_error(error, &response.trace_id))?;
            if error.retryable {
                Err(ProtocolError::RemoteRetryable)
            } else {
                Err(ProtocolError::InvalidEvidence)
            }
        }
        Ok(EvidenceManifestStatus::Rejected) if result.durability_receipt.is_none() => {
            let error = result
                .error
                .as_ref()
                .ok_or(ProtocolError::InvalidEvidence)
                .and_then(|error| validated_item_error(error, &response.trace_id))?;
            if error.retryable {
                Err(ProtocolError::InvalidEvidence)
            } else {
                Err(ProtocolError::RemoteTerminal)
            }
        }
        _ => Err(ProtocolError::InvalidEvidence),
    }
}

/// Validates the strict local HTTP PUT ticket following `UPLOAD_REQUIRED`.
///
/// # Errors
///
/// Rejects any envelope/identity mismatch, expired or future-issued ticket,
/// non-loopback/origin/path URI, non-PUT method, header mismatch, or byte-cap
/// mismatch.
pub fn validate_evidence_upload_ticket(
    manifest_request: &SyncMessage,
    response: &SyncMessage,
    entry: &EvidenceManifestEntry,
    expected_upload_origin: &str,
    now: SystemTime,
) -> Result<ValidatedEvidenceUploadTicket, ProtocolError> {
    let (_, request_entry) = validate_manifest_request(manifest_request)?;
    if request_entry != entry {
        return Err(ProtocolError::InvalidEvidence);
    }
    let ticket = match response.body.as_ref() {
        Some(sync_message::Body::EvidenceUploadTicket(ticket)) => ticket,
        Some(sync_message::Body::Error(error)) => {
            validate_remote_error(
                manifest_request,
                response,
                error,
                SessionExpectation::Exact(request_session(manifest_request)?),
            )?;
            unreachable!("validated remote errors return an error")
        }
        Some(_) => return Err(ProtocolError::UnsupportedLocalEffect),
        None => return Err(ProtocolError::InvalidEnvelope),
    };
    validate_response_envelope(
        manifest_request,
        response,
        EVIDENCE_UPLOAD_TICKET_FIELD,
        &ticket.encode_to_vec(),
        SessionExpectation::Exact(request_session(manifest_request)?),
    )?;
    let ticket_id = fixed_uuid_v7(&ticket.ticket_id).ok_or(ProtocolError::InvalidEvidence)?;
    let evidence_id = fixed_uuid_v7(&entry.evidence_id).ok_or(ProtocolError::InvalidEvidence)?;
    let evidence_sha256 = fixed_bytes(&entry.sha256).ok_or(ProtocolError::InvalidEvidence)?;
    let upload_uri = valid_upload_uri(&ticket.upload_uri, expected_upload_origin, ticket_id)?;
    let issued_at = ticket
        .issued_at
        .as_ref()
        .and_then(timestamp_to_system_time)
        .ok_or(ProtocolError::InvalidEvidence)?;
    let expires_at_timestamp = ticket
        .expires_at
        .as_ref()
        .ok_or(ProtocolError::InvalidEvidence)?;
    let expires_at =
        timestamp_to_system_time(expires_at_timestamp).ok_or(ProtocolError::InvalidEvidence)?;
    let expires_at_nanos =
        u32::try_from(expires_at_timestamp.nanos).map_err(|_| ProtocolError::InvalidEvidence)?;
    if ticket.evidence_id != entry.evidence_id
        || ticket.evidence_sha256 != entry.sha256
        || ticket.evidence_byte_size != entry.byte_size
        || ticket.maximum_bytes < entry.byte_size
        || ticket.maximum_bytes > MAX_EVIDENCE_UPLOAD_BYTES
        || ticket.method != "PUT"
        || ticket.required_headers.as_slice() != [EVIDENCE_UPLOAD_CAPABILITY_HEADER]
        || issued_at > now
        || now >= expires_at
        || issued_at >= expires_at
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    Ok(ValidatedEvidenceUploadTicket {
        ticket_id,
        evidence_id,
        evidence_sha256,
        evidence_byte_size: entry.byte_size,
        upload_uri,
        expires_at_seconds: expires_at_timestamp.seconds,
        expires_at_nanos,
    })
}

/// Restores one previously validated local ticket from the durable Edge
/// attempt journal. The private URI is revalidated before every retry.
pub(crate) fn restore_evidence_upload_ticket(
    entry: &EvidenceManifestEntry,
    ticket_id: [u8; 16],
    upload_uri: &str,
    expected_upload_origin: &str,
    expires_at_seconds: i64,
    expires_at_nanos: u32,
    now: SystemTime,
) -> Result<ValidatedEvidenceUploadTicket, ProtocolError> {
    if !is_uuid_v7(ticket_id) || entry.byte_size == 0 || entry.byte_size > MAX_EVIDENCE_UPLOAD_BYTES
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    let evidence_id = fixed_uuid_v7(&entry.evidence_id).ok_or(ProtocolError::InvalidEvidence)?;
    let evidence_sha256 = fixed_bytes(&entry.sha256).ok_or(ProtocolError::InvalidEvidence)?;
    let upload_uri = valid_upload_uri(upload_uri, expected_upload_origin, ticket_id)?;
    let expires_at = prost_types::Timestamp {
        seconds: expires_at_seconds,
        nanos: i32::try_from(expires_at_nanos).map_err(|_| ProtocolError::InvalidEvidence)?,
    };
    let expires_at = timestamp_to_system_time(&expires_at).ok_or(ProtocolError::InvalidEvidence)?;
    if now >= expires_at {
        return Err(ProtocolError::InvalidEvidence);
    }
    Ok(ValidatedEvidenceUploadTicket {
        ticket_id,
        evidence_id,
        evidence_sha256,
        evidence_byte_size: entry.byte_size,
        upload_uri,
        expires_at_seconds,
        expires_at_nanos,
    })
}

/// Builds the transfer-complete fact after a successful verified HTTP PUT.
///
/// # Errors
///
/// Rejects any object version other than the lowercase SHA-256 hex bound by
/// the ticket or invalid outbound `UUIDv7` identities.
pub fn build_evidence_upload_complete(
    session: &ValidatedHelloAck,
    ticket: &ValidatedEvidenceUploadTicket,
    object_version: &str,
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> Result<SyncMessage, ProtocolError> {
    if !is_uuid_v7(message_id)
        || !is_uuid_v7(trace_id)
        || object_version != lowercase_hex(&ticket.evidence_sha256)
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    Ok(evidence_upload_complete_message(
        session,
        ticket.ticket_id,
        ticket.evidence_id,
        ticket.evidence_sha256,
        ticket.evidence_byte_size,
        message_id,
        trace_id,
    ))
}

/// Rebuilds the exact completion operation persisted after a successful PUT.
pub(crate) fn replay_evidence_upload_complete(
    session: &ValidatedHelloAck,
    entry: &EvidenceManifestEntry,
    ticket_id: [u8; 16],
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> Result<SyncMessage, ProtocolError> {
    let evidence_id = fixed_uuid_v7(&entry.evidence_id).ok_or(ProtocolError::InvalidEvidence)?;
    let evidence_sha256 = fixed_bytes(&entry.sha256).ok_or(ProtocolError::InvalidEvidence)?;
    if !is_uuid_v7(ticket_id) || !is_uuid_v7(message_id) || !is_uuid_v7(trace_id) {
        return Err(ProtocolError::InvalidEvidence);
    }
    Ok(evidence_upload_complete_message(
        session,
        ticket_id,
        evidence_id,
        evidence_sha256,
        entry.byte_size,
        message_id,
        trace_id,
    ))
}

fn evidence_upload_complete_message(
    session: &ValidatedHelloAck,
    ticket_id: [u8; 16],
    evidence_id: [u8; 16],
    evidence_sha256: [u8; 32],
    evidence_byte_size: u64,
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> SyncMessage {
    let body = EvidenceUploadComplete {
        ticket_id: ticket_id.to_vec(),
        evidence_id: evidence_id.to_vec(),
        evidence_sha256: evidence_sha256.to_vec(),
        uploaded_bytes: evidence_byte_size,
        object_version: lowercase_hex(&evidence_sha256),
    };
    outbound_message(
        EVIDENCE_UPLOAD_COMPLETE_FIELD,
        &body,
        sync_message::Body::EvidenceUploadComplete(body.clone()),
        message_id,
        trace_id,
        Some(session.session_id),
    )
}

/// Validates an exact local-only Hub durability receipt after upload complete.
///
/// # Errors
///
/// Rejects envelope, ticket, Evidence, size, digest, or receipt mismatches.
pub fn validate_evidence_durability_ack(
    request: &SyncMessage,
    response: &SyncMessage,
) -> Result<ValidatedLocalReceipt, ProtocolError> {
    let Some(sync_message::Body::EvidenceUploadComplete(complete)) = request.body.as_ref() else {
        return Err(ProtocolError::InvalidEvidence);
    };
    let ticket_id = fixed_uuid_v7(&complete.ticket_id).ok_or(ProtocolError::InvalidEvidence)?;
    let evidence_id = fixed_uuid_v7(&complete.evidence_id).ok_or(ProtocolError::InvalidEvidence)?;
    let evidence_sha256 =
        fixed_bytes(&complete.evidence_sha256).ok_or(ProtocolError::InvalidEvidence)?;
    if complete.uploaded_bytes == 0
        || complete.uploaded_bytes > MAX_EVIDENCE_UPLOAD_BYTES
        || complete.object_version != lowercase_hex(&evidence_sha256)
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    validate_outbound_digest(
        request,
        EVIDENCE_UPLOAD_COMPLETE_FIELD,
        &complete.encode_to_vec(),
    )?;
    let ack = match response.body.as_ref() {
        Some(sync_message::Body::EvidenceDurabilityAck(ack)) => ack,
        Some(sync_message::Body::Error(error)) => {
            validate_remote_error(
                request,
                response,
                error,
                SessionExpectation::Exact(request_session(request)?),
            )?;
            unreachable!("validated remote errors return an error")
        }
        Some(_) => return Err(ProtocolError::UnsupportedLocalEffect),
        None => return Err(ProtocolError::InvalidEnvelope),
    };
    validate_response_envelope(
        request,
        response,
        EVIDENCE_DURABILITY_ACK_FIELD,
        &ack.encode_to_vec(),
        SessionExpectation::Exact(request_session(request)?),
    )?;
    if !durability_ack_matches(ack, complete) {
        return Err(ProtocolError::InvalidEvidence);
    }
    ack.durability_receipt
        .as_ref()
        .ok_or(ProtocolError::InvalidEvidence)
        .and_then(|receipt| {
            validated_local_receipt(receipt, &ticket_id, evidence_id, evidence_sha256)
        })
}

/// Validates one ordered local-only Event acknowledgement.
///
/// # Errors
///
/// Rejects any envelope, batch, index, Event, digest, status/error, receipt, or
/// cursor mismatch. Authenticated-Hub receipts fail closed in this local slice.
pub fn validate_event_ack(
    scope: &LocalSyncScope,
    request: &SyncMessage,
    response: &SyncMessage,
) -> Result<ValidatedLocalEventAck, ProtocolError> {
    validate_event_ack_with_durable_sequences(scope, request, response, &[])
}

/// Validates an Event acknowledgement using earlier item receipts retained
/// beyond the request cursor after a partial result.
///
/// The supplied sequences are evidence inputs, not authority: the durable
/// store independently recomputes the same union inside the apply transaction.
///
/// # Errors
///
/// Rejects all failures from [`validate_event_ack`] and any committed cursor
/// that is not the exact contiguous prefix of earlier plus current durable
/// item results.
pub fn validate_event_ack_with_durable_sequences(
    scope: &LocalSyncScope,
    request: &SyncMessage,
    response: &SyncMessage,
    previously_durable_sequences: &[u64],
) -> Result<ValidatedLocalEventAck, ProtocolError> {
    let request_batch = event_batch_request(scope, request)?;
    let current_session =
        fixed_uuid_v7(&request.session_id).ok_or(ProtocolError::InvalidEnvelope)?;
    let body = match response.body.as_ref() {
        Some(sync_message::Body::EventAck(body)) => body,
        Some(sync_message::Body::Error(error)) => {
            validate_remote_error(
                request,
                response,
                error,
                SessionExpectation::Exact(current_session),
            )?;
            unreachable!("validated remote errors return an error")
        }
        Some(_) => return Err(ProtocolError::UnsupportedLocalEffect),
        None => return Err(ProtocolError::InvalidEnvelope),
    };
    let canonical_ack_body_bytes = body.encode_to_vec();
    let envelope = validate_response_envelope(
        request,
        response,
        EVENT_ACK_FIELD,
        &canonical_ack_body_bytes,
        SessionExpectation::Exact(current_session),
    )?;
    validate_event_ack_shape(scope, request_batch, body, response.trace_id.as_slice())?;

    let results = body
        .sync_results
        .iter()
        .zip(request_batch.event_wires.iter())
        .enumerate()
        .map(|(index, (result, event_wire))| {
            validated_event_result(
                index,
                result,
                event_wire,
                &request_batch.batch_id,
                &response.trace_id,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let committed_cursor = body
        .committed_cursor
        .clone()
        .ok_or(ProtocolError::InvalidCursor)?;
    validate_committed_resolution(
        request_batch,
        &results,
        previously_durable_sequences,
        &committed_cursor,
    )?;
    Ok(ValidatedLocalEventAck {
        response_message_id: envelope.message_id,
        response_operation_digest: envelope.operation_digest,
        canonical_ack_body_bytes,
        committed_cursor,
        batch_id: body.batch_id.clone(),
        batch_hash: body
            .batch_hash
            .as_slice()
            .try_into()
            .map_err(|_| ProtocolError::InvalidAcknowledgement)?,
        results,
    })
}

fn validate_committed_resolution(
    request: &SyncEventBatch,
    results: &[ValidatedLocalEventResult],
    previously_durable_sequences: &[u64],
    committed: &SyncCursor,
) -> Result<(), ProtocolError> {
    let mut resolved = request
        .prior_cursor
        .as_ref()
        .ok_or(ProtocolError::InvalidCursor)?
        .durably_resolved_through_source_sequence;
    let mut durable = previously_durable_sequences
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    for (wire, result) in request.event_wires.iter().zip(results) {
        let sequence = EventEnvelope::decode(wire.as_slice())
            .map_err(|_| ProtocolError::InvalidBatch)?
            .source_sequence
            .ok_or(ProtocolError::InvalidBatch)?;
        if matches!(
            result.status,
            LocalEventResultStatus::Accepted | LocalEventResultStatus::Duplicate
        ) {
            durable.insert(sequence);
        }
    }
    loop {
        let next = resolved.map_or(Some(0), |current| current.checked_add(1));
        let Some(next) = next else {
            break;
        };
        if !durable.contains(&next) {
            break;
        }
        resolved = Some(next);
    }
    if committed.durably_resolved_through_source_sequence != resolved {
        return Err(ProtocolError::InvalidAcknowledgement);
    }
    Ok(())
}

/// Builds the additive runtime-observation heartbeat for an active local
/// stream. The timestamp is an observation timestamp only; it is never used
/// by the Edge as a liveness lease or ordering authority.
///
/// # Errors
///
/// Returns `InvalidRuntimeObservation` when the revision, timestamp, or
/// source-owned observation is outside the bounded protocol contract.
#[allow(clippy::too_many_arguments)]
pub fn build_heartbeat_with_runtime_observation(
    scope: &LocalSyncScope,
    session_id: [u8; 16],
    cursor: SyncCursor,
    last_local_source_sequence: u64,
    producer_revision: u64,
    sent_at: prost_types::Timestamp,
    runtime_observation: EdgeRuntimeObservation,
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> Result<SyncMessage, ProtocolError> {
    validate_sync_cursor(scope, &cursor)?;
    if producer_revision == 0 || !valid_timestamp(&sent_at) {
        return Err(ProtocolError::InvalidRuntimeObservation);
    }
    validate_runtime_observation(&runtime_observation)?;
    let body = SyncHeartbeat {
        sent_at: Some(sent_at),
        last_local_source_sequence,
        cursor: Some(cursor),
        producer_revision,
        runtime_observation: Some(runtime_observation),
        ..SyncHeartbeat::default()
    };
    Ok(outbound_message(
        HEARTBEAT_FIELD,
        &body,
        sync_message::Body::Heartbeat(body.clone()),
        message_id,
        trace_id,
        Some(session_id),
    ))
}

/// Builds the legacy Draft-1 heartbeat without additive runtime fields.
///
/// # Errors
///
/// Rejects a cursor outside the local Scope.
pub(crate) fn build_legacy_heartbeat(
    scope: &LocalSyncScope,
    session_id: [u8; 16],
    cursor: SyncCursor,
    last_local_source_sequence: u64,
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> Result<SyncMessage, ProtocolError> {
    validate_sync_cursor(scope, &cursor)?;
    let body = SyncHeartbeat {
        last_local_source_sequence,
        cursor: Some(cursor),
        ..SyncHeartbeat::default()
    };
    Ok(outbound_message(
        HEARTBEAT_FIELD,
        &body,
        sync_message::Body::Heartbeat(body.clone()),
        message_id,
        trace_id,
        Some(session_id),
    ))
}

/// Builds an explicit observed clean shutdown for an active local stream.
///
/// # Errors
///
/// Returns `InvalidRuntimeObservation` when the revision or timestamp is
/// outside the bounded protocol contract.
pub fn build_goodbye_with_observation(
    session_id: [u8; 16],
    producer_revision: u64,
    observed_at: prost_types::Timestamp,
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> Result<SyncMessage, ProtocolError> {
    if producer_revision == 0 || !valid_timestamp(&observed_at) {
        return Err(ProtocolError::InvalidRuntimeObservation);
    }
    let body = SyncGoodbye {
        safe_reason: "edge shutdown".to_owned(),
        clean_shutdown: true,
        producer_revision,
        observed_at: Some(observed_at),
    };
    Ok(outbound_message(
        GOODBYE_FIELD,
        &body,
        sync_message::Body::Goodbye(body.clone()),
        message_id,
        trace_id,
        Some(session_id),
    ))
}

/// Builds the legacy Draft-1 clean close without runtime revision/time fields.
#[must_use]
pub(crate) fn build_legacy_goodbye(
    session_id: [u8; 16],
    message_id: [u8; 16],
    trace_id: [u8; 16],
) -> SyncMessage {
    let body = SyncGoodbye {
        safe_reason: "edge shutdown".to_owned(),
        clean_shutdown: true,
        ..SyncGoodbye::default()
    };
    outbound_message(
        GOODBYE_FIELD,
        &body,
        sync_message::Body::Goodbye(body.clone()),
        message_id,
        trace_id,
        Some(session_id),
    )
}

/// Validates one Edge-owned runtime observation at the protocol seam.
///
/// The validation preserves explicit unknown/not-reported states, exact
/// reported values, source-owned degraded reason facts, and canonical artifact
/// order. It does not classify queue pressure or infer liveness.
///
/// # Errors
///
/// Returns `InvalidRuntimeObservation` when a required source fact is absent,
/// an explicit status/value pair is inconsistent, or a bounded collection is
/// not canonical.
pub fn validate_runtime_observation(
    observation: &EdgeRuntimeObservation,
) -> Result<(), ProtocolError> {
    let event_backlog = observation
        .event_backlog
        .as_ref()
        .ok_or(ProtocolError::InvalidRuntimeObservation)?;
    let evidence_backlog = observation
        .evidence_backlog
        .as_ref()
        .ok_or(ProtocolError::InvalidRuntimeObservation)?;
    validate_backlog(event_backlog)?;
    validate_backlog(evidence_backlog)?;

    let disk = observation
        .disk
        .as_ref()
        .ok_or(ProtocolError::InvalidRuntimeObservation)?;
    let disk_status = EdgeRuntimeObservationStatus::try_from(disk.status)
        .map_err(|_| ProtocolError::InvalidRuntimeObservation)?;
    match disk_status {
        EdgeRuntimeObservationStatus::Reported if disk.available_disk_bytes.is_some() => {}
        EdgeRuntimeObservationStatus::Unknown | EdgeRuntimeObservationStatus::NotReported
            if disk.available_disk_bytes.is_none() => {}
        _ => return Err(ProtocolError::InvalidRuntimeObservation),
    }

    let degraded = observation
        .degraded
        .as_ref()
        .ok_or(ProtocolError::InvalidRuntimeObservation)?;
    validate_degraded_snapshot(degraded)?;

    let mut artifacts = Vec::with_capacity(observation.declared_artifacts.len());
    for declared in &observation.declared_artifacts {
        if EdgeRuntimeArtifactStatus::try_from(declared.status)
            != Ok(EdgeRuntimeArtifactStatus::DeclaredAssertion)
        {
            return Err(ProtocolError::InvalidRuntimeObservation);
        }
        artifacts.push(
            declared
                .artifact
                .as_ref()
                .ok_or(ProtocolError::InvalidRuntimeObservation)?
                .clone(),
        );
    }
    let canonical = canonicalize_artifact_versions(artifacts.clone())
        .map_err(|_| ProtocolError::InvalidRuntimeObservation)?;
    if canonical != artifacts {
        return Err(ProtocolError::InvalidRuntimeObservation);
    }
    Ok(())
}

fn validate_backlog(backlog: &EdgeRuntimeBacklog) -> Result<(), ProtocolError> {
    let status = EdgeRuntimeObservationStatus::try_from(backlog.status)
        .map_err(|_| ProtocolError::InvalidRuntimeObservation)?;
    match status {
        EdgeRuntimeObservationStatus::Reported => {}
        EdgeRuntimeObservationStatus::Unknown | EdgeRuntimeObservationStatus::NotReported
            if backlog.unresolved_count == 0 && backlog.unresolved_bytes == 0 => {}
        _ => return Err(ProtocolError::InvalidRuntimeObservation),
    }
    Ok(())
}

fn validate_degraded_snapshot(
    snapshot: &engram_core::proto::EdgeRuntimeDegradedSnapshot,
) -> Result<(), ProtocolError> {
    let mode = EdgeRuntimeDegradedMode::try_from(snapshot.mode)
        .map_err(|_| ProtocolError::InvalidRuntimeObservation)?;
    if mode == EdgeRuntimeDegradedMode::Unspecified {
        return Err(ProtocolError::InvalidRuntimeObservation);
    }
    let envelope = snapshot
        .envelope
        .as_ref()
        .ok_or(ProtocolError::InvalidRuntimeObservation)?;
    validate_operational_envelope(envelope)?;

    let mut previous_code = 0;
    for reason in &snapshot.reasons {
        let code = EdgeRuntimeDegradedReasonCode::try_from(reason.code)
            .map_err(|_| ProtocolError::InvalidRuntimeObservation)?;
        if code == EdgeRuntimeDegradedReasonCode::Unspecified
            || reason.code <= previous_code
            || reason.minimum_mode == EdgeRuntimeDegradedMode::Unspecified as i32
            || reason.minimum_mode > snapshot.mode
            || !bounded_runtime_text(&reason.guidance)
            || !bounded_runtime_text(&reason.recovery_condition)
        {
            return Err(ProtocolError::InvalidRuntimeObservation);
        }
        EdgeRuntimeDegradedMode::try_from(reason.minimum_mode)
            .map_err(|_| ProtocolError::InvalidRuntimeObservation)?;
        previous_code = reason.code;
    }
    Ok(())
}

fn validate_operational_envelope(
    envelope: &EdgeRuntimeOperationalEnvelope,
) -> Result<(), ProtocolError> {
    if EdgeRuntimeDurableCapturePosture::try_from(envelope.durable_capture)
        .map_or(true, |posture| {
            posture == EdgeRuntimeDurableCapturePosture::Unspecified
        })
        || EdgeRuntimeMemoryReadPosture::try_from(envelope.memory_reads).map_or(true, |posture| {
            posture == EdgeRuntimeMemoryReadPosture::Unspecified
        })
        || EdgeRuntimeVerificationPosture::try_from(envelope.verification).map_or(true, |posture| {
            posture == EdgeRuntimeVerificationPosture::Unspecified
        })
        || EdgeRuntimeProtectedActionPosture::try_from(envelope.protected_actions)
            .map_or(true, |posture| {
                posture == EdgeRuntimeProtectedActionPosture::Unspecified
            })
    {
        return Err(ProtocolError::InvalidRuntimeObservation);
    }
    Ok(())
}

fn valid_timestamp(timestamp: &prost_types::Timestamp) -> bool {
    (-62_135_596_800..=253_402_300_799).contains(&timestamp.seconds)
        && (0..1_000_000_000).contains(&timestamp.nanos)
}

/// Validates the Hub's clean local `GOODBYE` reply.
///
/// # Errors
///
/// Rejects remote errors, unsupported effects, mismatched sessions/replies, or
/// an unclean/oversized close body.
pub fn validate_goodbye(
    request: &SyncMessage,
    response: &SyncMessage,
) -> Result<(), ProtocolError> {
    let session_id = fixed_uuid_v7(&request.session_id).ok_or(ProtocolError::InvalidEnvelope)?;
    let body = match response.body.as_ref() {
        Some(sync_message::Body::Goodbye(body)) => body,
        Some(sync_message::Body::Error(error)) => {
            validate_remote_error(
                request,
                response,
                error,
                SessionExpectation::Exact(session_id),
            )?;
            unreachable!("validated remote errors return an error")
        }
        Some(_) => return Err(ProtocolError::UnsupportedLocalEffect),
        None => return Err(ProtocolError::InvalidEnvelope),
    };
    validate_response_envelope(
        request,
        response,
        GOODBYE_FIELD,
        &body.encode_to_vec(),
        SessionExpectation::Exact(session_id),
    )?;
    if !body.clean_shutdown || !bounded_text(&body.safe_reason) {
        return Err(ProtocolError::InvalidAcknowledgement);
    }
    Ok(())
}

fn validate_version_offer(offered: &[String]) -> Result<(), ProtocolError> {
    if offered.is_empty() || offered.len() > MAX_PROTOCOL_VERSIONS {
        return Err(ProtocolError::InvalidProtocolVersion);
    }
    let mut unique = HashSet::with_capacity(offered.len());
    if offered.iter().any(|version| {
        version.is_empty()
            || version.len() > MAX_PROTOCOL_VERSION_BYTES
            || !version.is_ascii()
            || version.trim() != version
            || !unique.insert(version.as_str())
    }) {
        return Err(ProtocolError::InvalidProtocolVersion);
    }
    let values = offered.iter().map(String::as_str).collect::<Vec<_>>();
    select_protocol_version(&values, &values, BuildInfo::current().emp_compatible_major)
        .map(|_| ())
        .map_err(|_| ProtocolError::InvalidProtocolVersion)
}

pub(crate) fn validate_sync_cursor(
    scope: &LocalSyncScope,
    cursor: &SyncCursor,
) -> Result<(), ProtocolError> {
    if cursor.opaque_token.len() != 32
        || cursor.checkpoint_receipt_id.len() != 16
        || cursor.tenant_id.as_slice() != scope.tenant_id
        || cursor.site_id.as_slice() != scope.site_id
        || cursor.robot_id.as_slice() != scope.robot_id
        || cursor.robot_boot_id.as_slice() != scope.robot_boot_id
    {
        return Err(ProtocolError::InvalidCursor);
    }
    Ok(())
}

fn validate_hello_request(request: &SyncMessage) -> Result<(), ProtocolError> {
    let Some(sync_message::Body::Hello(body)) = request.body.as_ref() else {
        return Err(ProtocolError::InvalidEnvelope);
    };
    if !request.session_id.is_empty() || !request.in_reply_to_message_id.is_empty() {
        return Err(ProtocolError::InvalidEnvelope);
    }
    validate_outbound_digest(request, HELLO_FIELD, &body.encode_to_vec())
}

fn validate_event_wires(
    events: &[LocalEventWire],
    negotiated_limit: usize,
) -> Result<(), ProtocolError> {
    if events.is_empty()
        || events.len() > negotiated_limit
        || events.len() > MAX_EVENT_BATCH_COUNT
        || events.iter().any(|event| {
            event.exact_wire.is_empty()
                || event.exact_wire.len() > MAX_EVENT_WIRE_BYTES
                || !is_uuid_v7(event.event_id)
                || EventEnvelope::decode(event.exact_wire.as_slice()).map_or(true, |decoded| {
                    decoded.event_id.as_slice() != event.event_id
                })
        })
        || events
            .iter()
            .try_fold(0_usize, |total, event| {
                total.checked_add(event.exact_wire.len())
            })
            .is_none_or(|total| total > MAX_EVENT_BATCH_BYTES)
    {
        return Err(ProtocolError::InvalidBatch);
    }
    Ok(())
}

fn validate_evidence_entry(
    scope: &LocalSyncScope,
    entry: &EvidenceManifestEntry,
    negotiated_maximum_bytes: u64,
) -> Result<(), ProtocolError> {
    let valid_created_at = entry.created_at.as_ref().is_some_and(|timestamp| {
        (-62_135_596_800..=253_402_300_799).contains(&timestamp.seconds)
            && (0..=999_999_999).contains(&timestamp.nanos)
    });
    if fixed_uuid_v7(&entry.evidence_id).is_none()
        || entry.site_id.as_slice() != scope.site_id
        || EvidenceKind::try_from(entry.kind) != Ok(EvidenceKind::Mcap)
        || entry.mime_type != "application/mcap"
        || entry.byte_size == 0
        || entry.byte_size > negotiated_maximum_bytes
        || entry.byte_size > MAX_EVIDENCE_UPLOAD_BYTES
        || fixed_bytes::<32>(&entry.sha256).is_none()
        || !valid_created_at
        || entry.encrypted
        || !entry.key_reference.is_empty()
        || RetentionClass::try_from(entry.retention_class)
            .map_or(true, |value| value == RetentionClass::Unspecified)
        || PrivacyClass::try_from(entry.privacy_class)
            .map_or(true, |value| value == PrivacyClass::Unspecified)
        || fixed_uuid_v7(&entry.source_actor_id).is_none()
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    Ok(())
}

fn validate_manifest_request(
    request: &SyncMessage,
) -> Result<(&EvidenceManifest, &EvidenceManifestEntry), ProtocolError> {
    let Some(sync_message::Body::EvidenceManifest(manifest)) = request.body.as_ref() else {
        return Err(ProtocolError::InvalidEvidence);
    };
    validate_outbound_digest(request, EVIDENCE_MANIFEST_FIELD, &manifest.encode_to_vec())?;
    request_session(request)?;
    let [entry] = manifest.descriptors.as_slice() else {
        return Err(ProtocolError::InvalidEvidence);
    };
    #[allow(deprecated)]
    if !manifest.evidence.is_empty()
        || !is_uuid_v7(fixed_bytes(&manifest.manifest_id).ok_or(ProtocolError::InvalidEvidence)?)
        || manifest.manifest_hash.as_slice() != Sha256::digest(entry.encode_to_vec()).as_slice()
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    Ok((manifest, entry))
}

fn request_session(request: &SyncMessage) -> Result<[u8; 16], ProtocolError> {
    fixed_uuid_v7(&request.session_id).ok_or(ProtocolError::InvalidEnvelope)
}

fn valid_upload_uri(
    value: &str,
    expected_origin: &str,
    ticket_id: [u8; 16],
) -> Result<Uri, ProtocolError> {
    if value.len() > 2_048
        || expected_origin.len() > 256
        || value
            .bytes()
            .chain(expected_origin.bytes())
            .any(|byte| byte.is_ascii_control())
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    let origin = expected_origin
        .parse::<Uri>()
        .map_err(|_| ProtocolError::InvalidEvidence)?;
    let uri = value
        .parse::<Uri>()
        .map_err(|_| ProtocolError::InvalidEvidence)?;
    let origin_authority = origin.authority().ok_or(ProtocolError::InvalidEvidence)?;
    let authority = uri.authority().ok_or(ProtocolError::InvalidEvidence)?;
    let host = origin_authority
        .host()
        .parse::<IpAddr>()
        .map_err(|_| ProtocolError::InvalidEvidence)?;
    let origin_is_root = origin
        .path_and_query()
        .is_none_or(|path| matches!(path.as_str(), "" | "/"));
    let expected_path = format!("/v1/sync/evidence-uploads/{}", Uuid::from_bytes(ticket_id));
    if origin.scheme_str() != Some("http")
        || origin_authority.port_u16().is_none()
        || !host.is_loopback()
        || !origin_is_root
        || uri.scheme_str() != origin.scheme_str()
        || authority != origin_authority
        || uri
            .path_and_query()
            .is_none_or(|path| path.query().is_some() || path.path() != expected_path)
    {
        return Err(ProtocolError::InvalidEvidence);
    }
    Ok(uri)
}

fn timestamp_to_system_time(timestamp: &prost_types::Timestamp) -> Option<SystemTime> {
    let seconds = u64::try_from(timestamp.seconds).ok()?;
    let nanos = u32::try_from(timestamp.nanos).ok()?;
    (nanos <= 999_999_999)
        .then(|| UNIX_EPOCH.checked_add(std::time::Duration::new(seconds, nanos)))
        .flatten()
}

fn lowercase_hex(value: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in value {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    output
}

fn durability_ack_matches(ack: &EvidenceDurabilityAck, complete: &EvidenceUploadComplete) -> bool {
    ack.ticket_id == complete.ticket_id
        && ack.evidence_id == complete.evidence_id
        && ack.evidence_sha256 == complete.evidence_sha256
        && ack.durable_bytes == complete.uploaded_bytes
}

fn event_batch_request<'a>(
    scope: &LocalSyncScope,
    request: &'a SyncMessage,
) -> Result<&'a SyncEventBatch, ProtocolError> {
    let Some(sync_message::Body::EventBatch(body)) = request.body.as_ref() else {
        return Err(ProtocolError::InvalidEnvelope);
    };
    validate_outbound_digest(request, EVENT_BATCH_FIELD, &body.encode_to_vec())?;
    let cursor = body
        .prior_cursor
        .as_ref()
        .ok_or(ProtocolError::InvalidCursor)?;
    validate_sync_cursor(scope, cursor)?;
    #[allow(deprecated)]
    if request.session_id.len() != 16
        || body.batch_id.is_empty()
        || body.batch_id.len() > MAX_BATCH_ID_BYTES
        || !body.events.is_empty()
        || body.compression != Compression::None as i32
        || body.event_wires.is_empty()
        || body.event_wires.len() > MAX_EVENT_BATCH_COUNT
        || body
            .event_wires
            .iter()
            .any(|wire| wire.is_empty() || wire.len() > MAX_EVENT_WIRE_BYTES)
        || body
            .event_wires
            .iter()
            .try_fold(0_usize, |total, wire| total.checked_add(wire.len()))
            .is_none_or(|total| total > MAX_EVENT_BATCH_BYTES)
        || body.uncompressed_event_bytes
            != body
                .event_wires
                .iter()
                .map(|wire| u64::try_from(wire.len()).unwrap_or(u64::MAX))
                .sum::<u64>()
        || body.batch_hash.as_slice() != ordered_event_batch_hash(&body.event_wires)
    {
        return Err(ProtocolError::InvalidBatch);
    }
    Ok(body)
}

fn validate_event_ack_shape(
    scope: &LocalSyncScope,
    request: &SyncEventBatch,
    ack: &SyncEventAck,
    response_trace_id: &[u8],
) -> Result<(), ProtocolError> {
    #[allow(deprecated)]
    if !ack.results.is_empty()
        || ack.highest_durable_source_sequence != 0
        || ack.batch_id != request.batch_id
        || ack.batch_hash != request.batch_hash
        || ack.sync_results.len() != request.event_wires.len()
        || response_trace_id.len() != 16
    {
        return Err(ProtocolError::InvalidAcknowledgement);
    }
    validate_sync_cursor(
        scope,
        ack.committed_cursor
            .as_ref()
            .ok_or(ProtocolError::InvalidCursor)?,
    )
}

fn validated_event_result(
    index: usize,
    result: &engram_core::proto::SyncEventResult,
    event_wire: &[u8],
    batch_id: &[u8],
    response_trace_id: &[u8],
) -> Result<ValidatedLocalEventResult, ProtocolError> {
    let expected_index = u32::try_from(index).map_err(|_| ProtocolError::InvalidAcknowledgement)?;
    let event = EventEnvelope::decode(event_wire).map_err(|_| ProtocolError::InvalidBatch)?;
    let event_id: [u8; 16] = event
        .event_id
        .as_slice()
        .try_into()
        .map_err(|_| ProtocolError::InvalidBatch)?;
    let event_wire_sha256: [u8; 32] = Sha256::digest(event_wire).into();
    if result.input_index != expected_index
        || result.event_id.as_slice() != event_id
        || result.event_wire_sha256.as_slice() != event_wire_sha256
    {
        return Err(ProtocolError::InvalidAcknowledgement);
    }
    let status = EventAppendStatus::try_from(result.status)
        .map_err(|_| ProtocolError::InvalidAcknowledgement)?;
    let reason = EventAppendReasonCode::try_from(result.reason_code)
        .map_err(|_| ProtocolError::InvalidAcknowledgement)?;
    let error = result
        .error
        .as_ref()
        .map(|error| validated_item_error(error, response_trace_id))
        .transpose()?;
    let receipt = result
        .durability_receipt
        .as_ref()
        .map(|receipt| validated_local_receipt(receipt, batch_id, event_id, event_wire_sha256))
        .transpose()?;
    let status = match status {
        EventAppendStatus::Accepted | EventAppendStatus::Duplicate
            if reason == EventAppendReasonCode::Unspecified
                && error.is_none()
                && receipt.is_some() =>
        {
            if status == EventAppendStatus::Accepted {
                LocalEventResultStatus::Accepted
            } else {
                LocalEventResultStatus::Duplicate
            }
        }
        EventAppendStatus::RetryableError
            if reason == EventAppendReasonCode::StorageUnavailable
                && error.is_some_and(|error| error.retryable)
                && receipt.is_none() =>
        {
            LocalEventResultStatus::Retryable
        }
        EventAppendStatus::Rejected | EventAppendStatus::Quarantined
            if reason != EventAppendReasonCode::Unspecified
                && reason != EventAppendReasonCode::StorageUnavailable
                && error.is_some_and(|error| !error.retryable)
                && receipt.is_none() =>
        {
            if status == EventAppendStatus::Rejected {
                LocalEventResultStatus::Rejected
            } else {
                LocalEventResultStatus::Quarantined
            }
        }
        _ => return Err(ProtocolError::InvalidAcknowledgement),
    };
    Ok(ValidatedLocalEventResult {
        input_index: expected_index,
        event_id,
        event_wire_sha256,
        status,
        reason_code: result.reason_code,
        error,
        receipt,
    })
}

fn validated_item_error(
    error: &ErrorDetail,
    response_trace_id: &[u8],
) -> Result<ValidatedLocalError, ProtocolError> {
    if EngramErrorCode::try_from(error.code)
        .map_or(true, |code| code == EngramErrorCode::Unspecified)
        || !bounded_text(&error.human_safe_message)
        || !bounded_text(&error.suggested_recovery)
        || error.trace_id.as_slice() != response_trace_id
        || error.related_object_ids.len() > MAX_RELATED_OBJECT_IDS
        || error
            .related_object_ids
            .iter()
            .any(|identity| identity.is_empty() || identity.len() > MAX_RELATED_OBJECT_ID_BYTES)
    {
        return Err(ProtocolError::InvalidAcknowledgement);
    }
    Ok(ValidatedLocalError {
        code: error.code,
        retryable: error.retryable,
    })
}

fn validated_local_receipt(
    receipt: &HubDurabilityReceipt,
    batch_id: &[u8],
    event_id: [u8; 16],
    wire_sha256: [u8; 32],
) -> Result<ValidatedLocalReceipt, ProtocolError> {
    let receipt_id =
        fixed_bytes(&receipt.receipt_id).ok_or(ProtocolError::InvalidAcknowledgement)?;
    let original_session_id =
        fixed_uuid_v7(&receipt.session_id).ok_or(ProtocolError::InvalidAcknowledgement)?;
    if receipt.operation_id != batch_id
        || receipt.object_digest.as_slice() != wire_sha256
        || receipt.durable_object_ids.as_slice() != [event_id.as_slice()]
        || receipt.authority != HubDurabilityAuthority::LocalDevelopmentOnly as i32
        || receipt.persisted_at.is_some()
        || receipt.signature.is_some()
    {
        return Err(ProtocolError::InvalidAcknowledgement);
    }
    Ok(ValidatedLocalReceipt {
        receipt_id,
        original_session_id,
        canonical_receipt_bytes: receipt.encode_to_vec(),
    })
}

fn validate_remote_error(
    request: &SyncMessage,
    response: &SyncMessage,
    error: &engram_core::proto::SyncError,
    session: SessionExpectation,
) -> Result<(), ProtocolError> {
    validate_response_envelope(
        request,
        response,
        ERROR_FIELD,
        &error.encode_to_vec(),
        session,
    )?;
    let detail = error
        .detail
        .as_ref()
        .ok_or(ProtocolError::InvalidAcknowledgement)?;
    let validated = validated_item_error(detail, &response.trace_id)?;
    if error.stream_terminal == validated.retryable {
        return Err(ProtocolError::InvalidAcknowledgement);
    }
    if validated.retryable {
        Err(ProtocolError::RemoteRetryable)
    } else {
        Err(ProtocolError::RemoteTerminal)
    }
}

fn validate_outbound_digest(
    message: &SyncMessage,
    field: u32,
    body_wire: &[u8],
) -> Result<(), ProtocolError> {
    if message.message_id.len() != 16 || message.trace_id.len() != 16 {
        return Err(ProtocolError::InvalidEnvelope);
    }
    if message.operation_digest.as_slice() != operation_digest(field, body_wire) {
        return Err(ProtocolError::InvalidOperationDigest);
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum SessionExpectation {
    Empty,
    AnyUuidV7,
    Exact([u8; 16]),
}

struct ValidatedEnvelope {
    message_id: [u8; 16],
    operation_digest: [u8; 32],
    session_id: Option<[u8; 16]>,
}

fn validate_response_envelope(
    request: &SyncMessage,
    response: &SyncMessage,
    body_field: u32,
    body_wire: &[u8],
    session: SessionExpectation,
) -> Result<ValidatedEnvelope, ProtocolError> {
    let message_id = fixed_uuid_v7(&response.message_id).ok_or(ProtocolError::InvalidEnvelope)?;
    let operation: [u8; 32] = response
        .operation_digest
        .as_slice()
        .try_into()
        .map_err(|_| ProtocolError::InvalidOperationDigest)?;
    if response.trace_id != request.trace_id
        || response.in_reply_to_message_id != request.message_id
    {
        return Err(ProtocolError::InvalidEnvelope);
    }
    if operation != operation_digest(body_field, body_wire) {
        return Err(ProtocolError::InvalidOperationDigest);
    }
    let session_id = match session {
        SessionExpectation::Empty if response.session_id.is_empty() => None,
        SessionExpectation::AnyUuidV7 => {
            Some(fixed_uuid_v7(&response.session_id).ok_or(ProtocolError::InvalidEnvelope)?)
        }
        SessionExpectation::Exact(expected) if response.session_id.as_slice() == expected => {
            Some(expected)
        }
        SessionExpectation::Empty | SessionExpectation::Exact(_) => {
            return Err(ProtocolError::InvalidEnvelope);
        }
    };
    Ok(ValidatedEnvelope {
        message_id,
        operation_digest: operation,
        session_id,
    })
}

fn outbound_message<M: Message>(
    body_field: u32,
    body: &M,
    wrapped: sync_message::Body,
    message_id: [u8; 16],
    trace_id: [u8; 16],
    session_id: Option<[u8; 16]>,
) -> SyncMessage {
    let body_wire = body.encode_to_vec();
    SyncMessage {
        message_id: message_id.to_vec(),
        trace_id: trace_id.to_vec(),
        session_id: session_id.map_or_else(Vec::new, |identity| identity.to_vec()),
        in_reply_to_message_id: Vec::new(),
        operation_digest: operation_digest(body_field, &body_wire).to_vec(),
        body: Some(wrapped),
    }
}

fn bounded_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_SAFE_TEXT_BYTES
        && !value.contains('\0')
        && !value.contains(['\r', '\n'])
}

fn bounded_runtime_text(value: &str) -> bool {
    is_canonical_runtime_text(value)
}

fn fixed_bytes<const N: usize>(value: &[u8]) -> Option<[u8; N]> {
    value.try_into().ok()
}

fn fixed_uuid_v7(value: &[u8]) -> Option<[u8; 16]> {
    fixed_bytes(value).filter(|identity| is_uuid_v7(*identity))
}

fn is_uuid_v7(value: [u8; 16]) -> bool {
    let value = Uuid::from_bytes(value);
    value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122
}
