//! Local-only composition of the raw sync transport, state, and durable store.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::net::IpAddr;
use std::sync::Arc;

use axum::http::Uri;
use chrono::{DateTime, Duration, Utc};
use engram_core::artifact::{canonicalize_artifact_versions, ArtifactVersionError};
use engram_core::event::EventSchemaRegistration;
use engram_core::proto::{
    sync_message, ArtifactVersion, BackpressureDirective, EngramErrorCode, ErrorDetail,
    EventAppendReasonCode, EventAppendStatus, EvidenceDurabilityAck, EvidenceKind,
    EvidenceManifestAck, EvidenceManifestResult, EvidenceManifestStatus, EvidenceUploadTicket,
    HubDurabilityAuthority, HubDurabilityReceipt, PrivacyClass, RetentionClass, SyncBackpressure,
    SyncDirectiveStatus, SyncError, SyncEventAck, SyncEventResult, SyncGoodbye, SyncHelloAck,
    SyncLane, SyncMessage,
};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_evidence::LocalLocator;
use engram_version::{sync_operator_pause_enabled, sync_runtime_observations_enabled, BuildInfo};
use prost::Message;
use sha2::{Digest, Sha256};
use tonic::Status;
use uuid::{Uuid, Variant};

use crate::events::EventAppendReason;
use crate::grpc::sync::{
    ExactSyncMessage, RawSyncHandler, RawSyncHandlerFuture, RawSyncOutcome, RawSyncStreamContext,
    RawSyncStreamHandler,
};
use crate::sync::evidence::{
    local_upload_capability_sha256, EvidenceObjectVersion, EvidenceTicketIssue,
    EvidenceUploadCompletion, EvidenceUploadStoreError, ExactEvidenceDescriptor,
    LocalEvidenceDurabilityReceipt, PostgresEvidenceUploadStore, StoredEvidenceUploadTicket,
};
use crate::sync::postgres::{
    LocalEventStatus, LocalSyncScope, OperationApplication, PauseDispatchOpportunity,
    PostgresSyncError, PostgresSyncStore, RuntimeTransportProfile, StoredEventBatch,
    StoredEventResult, StoredPauseDispatch, ValidatedEventBatch, ValidatedRuntimeObservation,
};
use crate::sync::state::{
    operation_digest, BodyKind, Direction, HubSyncState, RawSyncMessage, SessionLease, StreamPhase,
    SyncStateError,
};

const LOCAL_AUTHORITY: &str = "local-development-only";
const MAXIMUM_EVENT_BATCH_SIZE: u32 = 64;
const MAXIMUM_EVIDENCE_BATCH_BYTES: u64 = 64 * 1024 * 1024;
const EVIDENCE_UPLOAD_HEADER: &str = "x-engram-evidence-upload-capability";
const EVIDENCE_UPLOAD_ROOT_ID: &str = "hub-evidence";
const EVIDENCE_TICKET_LIFETIME: Duration = Duration::minutes(10);
const MAXIMUM_BACKPRESSURE_LIFETIME: Duration = Duration::minutes(10);

/// One explicitly local, mTLS-only backpressure directive issued once per
/// session on the first accepted Event batch or Heartbeat.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalBackpressureProfile {
    effect: LocalBackpressureEffect,
    lifetime: Duration,
    safe_reason: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LocalBackpressureEffect {
    ReduceEventBatch(u32),
    PauseEvidence,
}

/// Stable local backpressure configuration failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalBackpressureConfigurationError {
    InvalidBatchSize,
    InvalidLifetime,
    InvalidSafeReason,
}

impl Display for LocalBackpressureConfigurationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidBatchSize => "local backpressure batch size is invalid",
            Self::InvalidLifetime => "local backpressure lifetime is invalid",
            Self::InvalidSafeReason => "local backpressure reason is invalid",
        })
    }
}

impl Error for LocalBackpressureConfigurationError {}

impl LocalBackpressureProfile {
    /// Configures an Event-count reduction below the negotiated ceiling.
    ///
    /// # Errors
    ///
    /// Rejects zero or non-reducing counts, unbounded lifetimes, and unsafe text.
    pub fn try_reduce_event_batch(
        maximum_events: u32,
        lifetime: Duration,
        safe_reason: &str,
    ) -> Result<Self, LocalBackpressureConfigurationError> {
        if maximum_events == 0 || maximum_events >= MAXIMUM_EVENT_BATCH_SIZE {
            return Err(LocalBackpressureConfigurationError::InvalidBatchSize);
        }
        Self::try_new(
            LocalBackpressureEffect::ReduceEventBatch(maximum_events),
            lifetime,
            safe_reason,
        )
    }

    /// Configures a pause of new Evidence selection without pausing Events.
    ///
    /// # Errors
    ///
    /// Rejects unbounded lifetimes and unsafe text.
    pub fn try_pause_evidence(
        lifetime: Duration,
        safe_reason: &str,
    ) -> Result<Self, LocalBackpressureConfigurationError> {
        Self::try_new(
            LocalBackpressureEffect::PauseEvidence,
            lifetime,
            safe_reason,
        )
    }

    fn try_new(
        effect: LocalBackpressureEffect,
        lifetime: Duration,
        safe_reason: &str,
    ) -> Result<Self, LocalBackpressureConfigurationError> {
        if lifetime <= Duration::zero() || lifetime > MAXIMUM_BACKPRESSURE_LIFETIME {
            return Err(LocalBackpressureConfigurationError::InvalidLifetime);
        }
        if safe_reason.is_empty()
            || safe_reason.len() > 1_024
            || safe_reason.contains(['\0', '\r', '\n'])
        {
            return Err(LocalBackpressureConfigurationError::InvalidSafeReason);
        }
        Ok(Self {
            effect,
            lifetime,
            safe_reason: safe_reason.to_owned(),
        })
    }
}

/// Explicit local-only Evidence transfer configuration for the sync service.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalEvidenceSyncProfile {
    upload_origin: String,
    capability_sha256: [u8; 32],
}

/// Stable, value-free local Evidence transfer configuration failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalEvidenceSyncConfigurationError {
    /// The upload origin is not explicit numeric loopback HTTP.
    InvalidUploadOrigin,
    /// The shared local upload capability violates its bounded profile.
    InvalidCapability,
}

impl Display for LocalEvidenceSyncConfigurationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidUploadOrigin => "local Evidence upload origin is invalid",
            Self::InvalidCapability => "local Evidence upload capability is invalid",
        })
    }
}

impl Error for LocalEvidenceSyncConfigurationError {}

impl LocalEvidenceSyncProfile {
    /// Constructs the explicitly local profile advertised through sync tickets.
    ///
    /// # Errors
    ///
    /// Rejects non-loopback, non-HTTP, path-bearing, or unbounded inputs.
    pub fn try_new(
        upload_origin: &str,
        capability: &str,
    ) -> Result<Self, LocalEvidenceSyncConfigurationError> {
        let uri = upload_origin
            .parse::<Uri>()
            .map_err(|_| LocalEvidenceSyncConfigurationError::InvalidUploadOrigin)?;
        let authority = uri
            .authority()
            .ok_or(LocalEvidenceSyncConfigurationError::InvalidUploadOrigin)?;
        let address = authority
            .host()
            .parse::<IpAddr>()
            .map_err(|_| LocalEvidenceSyncConfigurationError::InvalidUploadOrigin)?;
        if uri.scheme_str() != Some("http")
            || !address.is_loopback()
            || authority.port_u16().is_none()
            || uri
                .path_and_query()
                .is_some_and(|value| value.as_str() != "/")
        {
            return Err(LocalEvidenceSyncConfigurationError::InvalidUploadOrigin);
        }
        let capability_sha256 = local_upload_capability_sha256(capability)
            .map_err(|_| LocalEvidenceSyncConfigurationError::InvalidCapability)?;
        Ok(Self {
            upload_origin: format!("http://{authority}"),
            capability_sha256,
        })
    }
}

/// Factory for isolated local-development sync streams.
#[derive(Clone)]
pub struct LocalSyncHandler {
    database_url: String,
    scope: LocalSyncScope,
    registry: &'static [EventSchemaRegistration<'static>],
    policy_bytes: Arc<[u8]>,
    supported_versions: Vec<String>,
    compatible_major: u64,
    evidence: Option<LocalEvidenceSyncProfile>,
    backpressure: Option<LocalBackpressureProfile>,
    site_artifact_versions: Vec<ArtifactVersion>,
}

impl LocalSyncHandler {
    /// Binds the handler to one explicit trusted local Scope.
    #[must_use]
    pub fn new(
        database_url: impl Into<String>,
        scope: LocalSyncScope,
        registry: &'static [EventSchemaRegistration<'static>],
        policy_bytes: &[u8],
    ) -> Self {
        let build = BuildInfo::current();
        Self {
            database_url: database_url.into(),
            scope,
            registry,
            policy_bytes: Arc::from(policy_bytes),
            supported_versions: build
                .emp_supported_versions
                .into_iter()
                .map(str::to_owned)
                .collect(),
            compatible_major: build.emp_compatible_major,
            evidence: None,
            backpressure: None,
            site_artifact_versions: Vec::new(),
        }
    }

    /// Enables the explicitly local Evidence transfer lane.
    #[must_use]
    pub fn with_local_evidence(mut self, profile: LocalEvidenceSyncProfile) -> Self {
        self.evidence = Some(profile);
        self
    }

    /// Enables one mTLS-only local-development backpressure directive.
    #[must_use]
    pub fn with_local_backpressure(mut self, profile: LocalBackpressureProfile) -> Self {
        self.backpressure = Some(profile);
        self
    }

    /// Configures the complete current site artifact snapshot advertised in `HELLO_ACK`.
    ///
    /// This comparison snapshot conveys no download, signature, staging, or
    /// activation authority.
    ///
    /// # Errors
    ///
    /// Rejects malformed, duplicate, or oversized artifact collections.
    pub fn try_with_site_artifact_versions(
        mut self,
        versions: Vec<ArtifactVersion>,
    ) -> Result<Self, ArtifactVersionError> {
        self.site_artifact_versions = canonicalize_artifact_versions(versions)?;
        Ok(self)
    }
}

impl RawSyncHandler for LocalSyncHandler {
    type StreamHandler = LocalSyncStream;

    fn open_stream(&self, context: RawSyncStreamContext) -> Self::StreamHandler {
        let supported_versions = if self.scope.purpose() == "*" {
            self.supported_versions
                .iter()
                .filter(|version| !sync_runtime_observations_enabled(version))
                .cloned()
                .collect()
        } else {
            self.supported_versions.clone()
        };
        LocalSyncStream {
            state: HubSyncState::new(
                self.scope.trusted().clone(),
                supported_versions,
                self.compatible_major,
            ),
            database_url: self.database_url.clone(),
            scope: self.scope.clone(),
            registry: self.registry,
            policy_bytes: Arc::clone(&self.policy_bytes),
            evidence: self.evidence.clone(),
            backpressure: context
                .workload_authenticated()
                .then(|| self.backpressure.clone())
                .flatten()
                .filter(|profile| {
                    profile.effect != LocalBackpressureEffect::PauseEvidence
                        || self.evidence.is_some()
                }),
            site_artifact_versions: self.site_artifact_versions.clone(),
            store: None,
            evidence_store: None,
            lease: None,
            transport_profile: RuntimeTransportProfile::from_workload_authenticated(
                context.workload_authenticated(),
            ),
            runtime_observations_enabled: false,
            selected_protocol_version: None,
            durable_pause_controls_enabled: context.workload_authenticated()
                && self.evidence.is_some()
                && self.scope.purpose() != "*",
            terminal: false,
            issued_backpressure: None,
            issued_pause_dispatch: None,
            acknowledged_backpressure: None,
        }
    }
}

/// One stream's isolated state and database connection.
pub struct LocalSyncStream {
    state: HubSyncState,
    database_url: String,
    scope: LocalSyncScope,
    registry: &'static [EventSchemaRegistration<'static>],
    policy_bytes: Arc<[u8]>,
    evidence: Option<LocalEvidenceSyncProfile>,
    backpressure: Option<LocalBackpressureProfile>,
    site_artifact_versions: Vec<ArtifactVersion>,
    store: Option<PostgresSyncStore<'static>>,
    evidence_store: Option<PostgresEvidenceUploadStore>,
    lease: Option<SessionLease>,
    transport_profile: RuntimeTransportProfile,
    runtime_observations_enabled: bool,
    selected_protocol_version: Option<String>,
    durable_pause_controls_enabled: bool,
    terminal: bool,
    issued_backpressure: Option<SyncMessage>,
    issued_pause_dispatch: Option<StoredPauseDispatch>,
    acknowledged_backpressure: Option<([u8; 16], [u8; 32], SyncDirectiveStatus)>,
}

impl RawSyncStreamHandler for LocalSyncStream {
    fn handle(&mut self, exact: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        Box::pin(async move {
            let mut responses = self.handle_exact(exact).await?;
            if self.terminal {
                Ok(match responses.len() {
                    0 => RawSyncOutcome::Close(None),
                    1 => RawSyncOutcome::Close(responses.pop()),
                    _ => RawSyncOutcome::CloseMany(responses),
                })
            } else {
                Ok(match responses.len() {
                    0 => RawSyncOutcome::Continue(None),
                    1 => RawSyncOutcome::Continue(responses.pop()),
                    _ => RawSyncOutcome::ContinueMany(responses),
                })
            }
        })
    }
}

impl LocalSyncStream {
    async fn handle_exact(&mut self, exact: ExactSyncMessage) -> Result<Vec<SyncMessage>, Status> {
        if self.terminal {
            return Err(Status::failed_precondition("sync stream is terminal"));
        }
        let request = exact.message().clone();
        let raw =
            match RawSyncMessage::parse_exact(exact.exact_message_wire(), Direction::EdgeToHub) {
                Ok(raw) => raw,
                Err(error) => return Ok(vec![self.state_error(&request, error)]),
            };
        let responses = match raw.body_kind() {
            BodyKind::Hello => Ok(vec![self.handle_hello(&request, &raw).await?]),
            BodyKind::EventBatch => self.handle_event_batch(&request, &raw).await,
            BodyKind::EvidenceManifest => self.handle_evidence_manifest(&request, &raw).await,
            BodyKind::EvidenceUploadComplete => Ok(vec![
                self.handle_evidence_upload_complete(&request, &raw).await?,
            ]),
            BodyKind::Heartbeat => self.handle_heartbeat(&request, &raw).await,
            BodyKind::BackpressureAck => self.handle_backpressure_ack(&request, &raw).await,
            BodyKind::Goodbye => Ok(vec![self.handle_goodbye(&request, &raw).await?]),
            BodyKind::Error => Ok(self
                .handle_edge_error(&request, &raw)
                .await?
                .into_iter()
                .collect()),
            _ => Ok(vec![self.handle_unsupported(&request, &raw).await?]),
        }?;
        Ok(responses)
    }

    async fn handle_hello(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        let hello = match self.state.validate_hello(raw) {
            Ok(hello) => hello,
            Err(error) => return Ok(self.state_error(request, error)),
        };
        let Ok(policy) = SourceAdmissionPolicySnapshot::compile(self.policy_bytes.as_ref().into())
        else {
            return Ok(self.postgres_error(request, PostgresSyncError::EventAdmission));
        };
        let mut store = match PostgresSyncStore::open_local_candidate(
            &self.database_url,
            self.scope.clone(),
            self.registry,
            policy,
        )
        .await
        {
            Ok(store) => store,
            Err(error) => return Ok(self.postgres_error(request, error)),
        };
        let durable = match store.begin_validated_session(Uuid::now_v7(), &hello).await {
            Ok(durable) => durable,
            Err(error) => return Ok(self.postgres_error(request, error)),
        };
        let evidence_store = if self.evidence.is_some() {
            match PostgresEvidenceUploadStore::open_local_candidate(
                &self.database_url,
                self.scope.clone(),
            )
            .await
            {
                Ok(store) => Some(store),
                Err(error) => return Ok(self.evidence_error(request, error)),
            }
        } else {
            None
        };
        let negotiated = match self.state.activate(hello, durable.lease) {
            Ok(negotiated) => negotiated,
            Err(error) => return Ok(self.state_error(request, error)),
        };
        self.lease = Some(durable.lease);
        self.runtime_observations_enabled = negotiated.runtime_observations_enabled;
        self.selected_protocol_version = Some(negotiated.selected_version.clone());
        self.store = Some(store);
        self.evidence_store = evidence_store;
        let body = SyncHelloAck {
            site_artifact_versions: self.site_artifact_versions.clone(),
            maximum_event_batch_size: MAXIMUM_EVENT_BATCH_SIZE,
            maximum_evidence_batch_bytes: self
                .evidence
                .as_ref()
                .map_or(0, |_| MAXIMUM_EVIDENCE_BATCH_BYTES),
            selected_version: Some(engram_core::proto::ProtocolVersion {
                canonical_semver: negotiated.selected_version,
            }),
            resume_cursor: Some(durable.cursor.to_proto(self.scope.trusted())),
            session: Some(negotiated.session),
            ..SyncHelloAck::default()
        };
        Ok(reply(
            request,
            durable.lease,
            BodyKind::HelloAck,
            body,
            sync_message::Body::HelloAck,
        ))
    }

    async fn handle_event_batch(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<Vec<SyncMessage>, Status> {
        if let Err(error) = validate_event_cursor(raw, &self.scope) {
            return Ok(vec![self.postgres_error(request, error)]);
        }
        let batch = match ValidatedEventBatch::from_raw(raw) {
            Ok(batch) => batch,
            Err(error) => return Ok(vec![self.postgres_error(request, error)]),
        };
        let Some(store) = self.store.as_mut() else {
            return Ok(vec![
                self.state_error(request, SyncStateError::UnexpectedMessage)
            ]);
        };
        let authoritative = match store.authoritative_lease().await {
            Ok(lease) => lease,
            Err(error) => return Ok(vec![self.postgres_error(request, error)]),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(vec![self.state_error(request, error)]);
        }
        let Some(lease) = self.lease else {
            return Ok(vec![
                self.state_error(request, SyncStateError::AuthorityStale)
            ]);
        };
        let stored = match store.append_event_batch(lease, batch).await {
            Ok(stored) => stored,
            Err(error) => return Ok(vec![self.postgres_error(request, error)]),
        };
        match event_ack(request, lease, &self.scope, stored) {
            Ok(reply) => {
                let mut responses: Vec<SyncMessage> =
                    match self.issue_backpressure(request, lease).await {
                        Ok(directive) => directive.into_iter().collect(),
                        Err(error) => return Ok(vec![self.postgres_error(request, error)]),
                    };
                responses.push(reply);
                Ok(responses)
            }
            Err(error) => Ok(vec![self.postgres_error(request, error)]),
        }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the ordered manifest replay and first-application paths stay visible together"
    )]
    async fn handle_evidence_manifest(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<Vec<SyncMessage>, Status> {
        let Some(profile) = self.evidence.clone() else {
            return self
                .handle_unsupported(request, raw)
                .await
                .map(|reply| vec![reply]);
        };
        let manifest = match validated_evidence_manifest(raw, &self.scope) {
            Ok(manifest) => manifest,
            Err(error) => return Ok(vec![self.evidence_error(request, error)]),
        };
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(vec![reply]),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(vec![self.state_error(request, error)]);
        }
        let Some(lease) = self.lease else {
            return Ok(vec![
                self.state_error(request, SyncStateError::AuthorityStale)
            ]);
        };
        let Some(store) = self.evidence_store.as_mut() else {
            return Ok(vec![
                self.state_error(request, SyncStateError::UnexpectedMessage)
            ]);
        };
        let issue = EvidenceTicketIssue {
            message_id: request.message_id.clone(),
            operation_digest: raw
                .operation_digest()
                .try_into()
                .map_err(|_| Status::internal("validated operation digest changed"))?,
            descriptor: manifest.descriptor.clone(),
            token_sha256: profile.capability_sha256,
            placement: LocalLocator::new(
                EVIDENCE_UPLOAD_ROOT_ID,
                &format!("{}.mcap", manifest.evidence_id),
            )
            .map_err(|_| Status::internal("local Evidence placement is invalid"))?,
            expires_at: manifest.ticket_expires_at,
        };
        let ticket = if manifest.ticket_expires_at <= Utc::now() {
            match require_expired_manifest_replay(store.issue_ticket(lease, &issue).await) {
                Ok(ticket) => ticket,
                Err(error) => return Ok(vec![self.evidence_error(request, error)]),
            }
        } else {
            match store.already_durable(&manifest.descriptor).await {
                Ok(Some(receipt)) => {
                    let ack = evidence_manifest_ack(
                        request,
                        lease,
                        &manifest,
                        EvidenceManifestStatus::AlreadyDurable,
                        Some(local_evidence_receipt(&receipt, manifest.manifest_id)),
                        None,
                    );
                    return Ok(vec![ack]);
                }
                Ok(None) => {}
                Err(error) => return Ok(vec![self.evidence_error(request, error)]),
            }
            match store.issue_ticket(lease, &issue).await {
                Ok(ticket) => ticket,
                Err(error) => return Ok(vec![self.evidence_error(request, error)]),
            }
        };
        let ack = evidence_manifest_ack(
            request,
            lease,
            &manifest,
            EvidenceManifestStatus::UploadRequired,
            None,
            None,
        );
        let ticket_body = EvidenceUploadTicket {
            evidence_id: ticket.evidence_id.as_bytes().to_vec(),
            upload_uri: format!(
                "{}/v1/sync/evidence-uploads/{}",
                profile.upload_origin, ticket.ticket_id
            ),
            expires_at: Some(timestamp(ticket.expires_at)),
            maximum_bytes: ticket.maximum_bytes,
            required_headers: vec![EVIDENCE_UPLOAD_HEADER.to_owned()],
            ticket_id: ticket.ticket_id.as_bytes().to_vec(),
            evidence_sha256: ticket.evidence_sha256.to_vec(),
            evidence_byte_size: ticket.maximum_bytes,
            method: "PUT".to_owned(),
            issued_at: Some(timestamp(ticket.issued_at)),
        };
        let ticket_reply = reply(
            request,
            lease,
            BodyKind::EvidenceUploadTicket,
            ticket_body,
            sync_message::Body::EvidenceUploadTicket,
        );
        Ok(vec![ack, ticket_reply])
    }

    async fn handle_evidence_upload_complete(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        if self.evidence.is_none() {
            return self.handle_unsupported(request, raw).await;
        }
        let completion = match validated_evidence_completion(raw) {
            Ok(completion) => completion,
            Err(error) => return Ok(self.evidence_error(request, error)),
        };
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(reply),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(self.state_error(request, error));
        }
        let Some(lease) = self.lease else {
            return Ok(self.state_error(request, SyncStateError::AuthorityStale));
        };
        let Some(store) = self.evidence_store.as_mut() else {
            return Ok(self.state_error(request, SyncStateError::UnexpectedMessage));
        };
        let receipt = match store.acknowledge_durable(lease, &completion).await {
            Ok(receipt) => receipt,
            Err(error) => return Ok(self.evidence_error(request, error)),
        };
        let body = EvidenceDurabilityAck {
            ticket_id: receipt.ticket_id.as_bytes().to_vec(),
            evidence_id: receipt.evidence_id.as_bytes().to_vec(),
            evidence_sha256: receipt.object_digest.to_vec(),
            durable_bytes: receipt.durable_bytes,
            durability_receipt: Some(local_evidence_receipt(&receipt, receipt.ticket_id)),
        };
        Ok(reply(
            request,
            lease,
            BodyKind::EvidenceDurabilityAck,
            body,
            sync_message::Body::EvidenceDurabilityAck,
        ))
    }

    async fn handle_heartbeat(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<Vec<SyncMessage>, Status> {
        let Some(store) = self.store.as_mut() else {
            return Ok(vec![
                self.state_error(request, SyncStateError::UnexpectedMessage)
            ]);
        };
        let authoritative = match store.authoritative_lease().await {
            Ok(lease) => lease,
            Err(error) => return Ok(vec![self.postgres_error(request, error)]),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(vec![self.state_error(request, error)]);
        }
        let Some(lease) = self.lease else {
            return Ok(vec![
                self.state_error(request, SyncStateError::AuthorityStale)
            ]);
        };
        let observation =
            match negotiated_runtime_observation(raw, self.runtime_observations_enabled) {
                Ok(observation) => observation,
                Err(error) => return Ok(vec![self.postgres_error(request, error)]),
            };
        let stored = match (self.store.as_mut(), observation) {
            (Some(store), Some(observation)) => store
                .append_runtime_observation(lease, self.transport_profile, observation)
                .await
                .map(Some),
            (Some(_), None) => Ok(None),
            (None, _) => Err(PostgresSyncError::InvalidStoredState),
        };
        match stored {
            Ok(_) => match self.issue_backpressure(request, lease).await {
                Ok(directive) => Ok(directive.into_iter().collect()),
                Err(error) => Ok(vec![self.postgres_error(request, error)]),
            },
            Err(error) => Ok(vec![self.postgres_error(request, error)]),
        }
    }

    async fn handle_backpressure_ack(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<Vec<SyncMessage>, Status> {
        let acknowledgement = match self.validate_backpressure_ack(request, raw) {
            Ok(acknowledgement) => acknowledgement,
            Err(error) => return Ok(vec![self.state_error(request, error)]),
        };
        if let Some(dispatch) = self.issued_pause_dispatch.clone() {
            if let Err(error) = self
                .state
                .accept_issued_backpressure_ack(raw, &dispatch.lease)
            {
                return Ok(vec![self.state_error(request, error)]);
            }
            let Some(store) = self.store.as_mut() else {
                return Ok(vec![
                    self.postgres_error(request, PostgresSyncError::InvalidStoredState)
                ]);
            };
            if let Err(error) = store
                .record_pause_acknowledgement(
                    &dispatch,
                    Uuid::from_bytes(acknowledgement.0),
                    acknowledgement.1,
                    acknowledgement.2,
                )
                .await
            {
                return Ok(vec![self.postgres_error(request, error)]);
            }
        } else {
            let authoritative = match self.authoritative_lease(request).await {
                Ok(lease) => lease,
                Err(reply) => return Ok(vec![reply]),
            };
            if let Err(error) = self.state.accept(raw, &authoritative) {
                return Ok(vec![self.state_error(request, error)]);
            }
        }
        self.acknowledged_backpressure = Some(acknowledgement);
        Ok(Vec::new())
    }

    async fn issue_backpressure(
        &mut self,
        request: &SyncMessage,
        lease: SessionLease,
    ) -> Result<Option<SyncMessage>, PostgresSyncError> {
        if self.issued_backpressure.is_some() {
            return Ok(None);
        }
        if self.durable_pause_controls_enabled {
            let selected_protocol_version = self
                .selected_protocol_version
                .as_deref()
                .ok_or(PostgresSyncError::InvalidStoredState)?;
            if sync_operator_pause_enabled(selected_protocol_version) {
                let store = self
                    .store
                    .as_mut()
                    .ok_or(PostgresSyncError::InvalidStoredState)?;
                match store
                    .dispatch_pending_pause(lease, selected_protocol_version)
                    .await?
                {
                    PauseDispatchOpportunity::Deliver(dispatch) => {
                        let body = SyncBackpressure {
                            directive: BackpressureDirective::PauseEvidenceUpload as i32,
                            recommended_batch_size: 0,
                            retry_after_ms: 0,
                            safe_reason: dispatch.safe_reason.clone(),
                            directive_id: dispatch.directive_id.as_bytes().to_vec(),
                            revision: dispatch.directive_revision,
                            lane: SyncLane::Evidence as i32,
                            expires_at: Some(timestamp(dispatch.expires_at)),
                            supersedes_directive_id: Vec::new(),
                            maximum_event_batch_bytes: 0,
                            maximum_evidence_upload_bytes: 0,
                        };
                        let message = independent_message_with_trace(
                            lease,
                            BodyKind::Backpressure,
                            body,
                            sync_message::Body::Backpressure,
                            dispatch.trace_id.to_vec(),
                        );
                        self.issued_pause_dispatch = Some(dispatch);
                        self.issued_backpressure = Some(message.clone());
                        return Ok(Some(message));
                    }
                    PauseDispatchOpportunity::NoDelivery => return Ok(None),
                    PauseDispatchOpportunity::NoRequest => {}
                }
            }
        }
        let Some(profile) = self.backpressure.as_ref() else {
            return Ok(None);
        };
        let directive_id = Uuid::now_v7();
        let (directive, recommended_batch_size, lane) = match profile.effect {
            LocalBackpressureEffect::ReduceEventBatch(maximum_events) => (
                BackpressureDirective::ReduceBatchSize,
                maximum_events,
                SyncLane::Events,
            ),
            LocalBackpressureEffect::PauseEvidence => (
                BackpressureDirective::PauseEvidenceUpload,
                0,
                SyncLane::Evidence,
            ),
        };
        let body = SyncBackpressure {
            directive: directive as i32,
            recommended_batch_size,
            retry_after_ms: 0,
            safe_reason: profile.safe_reason.clone(),
            directive_id: directive_id.as_bytes().to_vec(),
            revision: 1,
            lane: lane as i32,
            expires_at: Some(timestamp(Utc::now() + profile.lifetime)),
            supersedes_directive_id: Vec::new(),
            maximum_event_batch_bytes: 0,
            maximum_evidence_upload_bytes: 0,
        };
        let message = independent_message(
            request,
            lease,
            BodyKind::Backpressure,
            body,
            sync_message::Body::Backpressure,
        );
        self.issued_backpressure = Some(message.clone());
        Ok(Some(message))
    }

    fn validate_backpressure_ack(
        &self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<([u8; 16], [u8; 32], SyncDirectiveStatus), SyncStateError> {
        let issued = self
            .issued_backpressure
            .as_ref()
            .ok_or(SyncStateError::UnexpectedMessage)?;
        let Some(sync_message::Body::Backpressure(directive)) = issued.body.as_ref() else {
            return Err(SyncStateError::UnexpectedMessage);
        };
        let Some(sync_message::Body::BackpressureAck(ack)) = request.body.as_ref() else {
            return Err(SyncStateError::UnexpectedMessage);
        };
        let status = SyncDirectiveStatus::try_from(ack.status)
            .map_err(|_| SyncStateError::UnexpectedMessage)?;
        let message_id = Uuid::from_slice(&request.message_id)
            .ok()
            .filter(|value| value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122)
            .map(Uuid::into_bytes)
            .ok_or(SyncStateError::InvalidEnvelope)?;
        let digest = raw
            .operation_digest()
            .try_into()
            .map_err(|_| SyncStateError::InvalidOperationDigest)?;
        if let Some((seen_id, seen_digest, seen_status)) = self.acknowledged_backpressure {
            if seen_id != message_id || seen_digest != digest || seen_status != status {
                return Err(SyncStateError::IdempotencyConflict);
            }
        }
        // The Ack carries no authenticated Edge receipt timestamp. Comparing
        // APPLIED/EXPIRED with this later Hub clock would reject truthful Acks
        // delayed in transport, so only their exact error shape is admissible.
        if request.in_reply_to_message_id != issued.message_id
            || request.trace_id != issued.trace_id
            || request.session_id != issued.session_id
            || ack.directive_id != directive.directive_id
            || ack.revision != directive.revision
            || !valid_backpressure_ack_status(status, ack.error.as_ref(), &issued.trace_id)
        {
            return Err(SyncStateError::UnexpectedMessage);
        }
        Ok((message_id, digest, status))
    }

    async fn handle_unsupported(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(reply),
        };
        match self.state.accept(raw, &authoritative) {
            Ok(_) => Ok(self.state_error(request, SyncStateError::UnsupportedEffect)),
            Err(error) => Ok(self.state_error(request, error)),
        }
    }

    async fn handle_goodbye(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<SyncMessage, Status> {
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(reply),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(self.state_error(request, error));
        }
        let Some(lease) = self.lease else {
            return Ok(self.state_error(request, SyncStateError::AuthorityStale));
        };
        let observation =
            match negotiated_runtime_observation(raw, self.runtime_observations_enabled) {
                Ok(observation) => observation,
                Err(error) => {
                    self.terminal = true;
                    return Ok(self.postgres_error(request, error));
                }
            };
        let persisted = match (self.store.as_mut(), observation) {
            (Some(store), Some(observation)) => store
                .append_runtime_observation(lease, self.transport_profile, observation)
                .await
                .map(Some),
            (Some(_), None) => Ok(None),
            (None, _) => Err(PostgresSyncError::InvalidStoredState),
        };
        if let Err(error) = persisted {
            self.terminal = true;
            return Ok(self.postgres_error(request, error));
        }
        if let Err(error) = self.state.close_gracefully() {
            return Ok(self.state_error(request, error));
        }
        self.terminal = true;
        let body = SyncGoodbye {
            safe_reason: "local sync stream closed".to_owned(),
            clean_shutdown: true,
            producer_revision: 0,
            observed_at: None,
        };
        Ok(reply(
            request,
            lease,
            BodyKind::Goodbye,
            body,
            sync_message::Body::Goodbye,
        ))
    }

    async fn handle_edge_error(
        &mut self,
        request: &SyncMessage,
        raw: &RawSyncMessage,
    ) -> Result<Option<SyncMessage>, Status> {
        let authoritative = match self.authoritative_lease(request).await {
            Ok(lease) => lease,
            Err(reply) => return Ok(Some(reply)),
        };
        if let Err(error) = self.state.accept(raw, &authoritative) {
            return Ok(Some(self.state_error(request, error)));
        }
        self.terminal = stream_phase_closes_transport(self.state.phase());
        Ok(None)
    }

    async fn authoritative_lease(
        &mut self,
        request: &SyncMessage,
    ) -> Result<SessionLease, SyncMessage> {
        let Some(store) = self.store.as_mut() else {
            return Err(self.state_error(request, SyncStateError::UnexpectedMessage));
        };
        store
            .authoritative_lease()
            .await
            .map_err(|error| self.postgres_error(request, error))
    }

    fn state_error(&mut self, request: &SyncMessage, error: SyncStateError) -> SyncMessage {
        let terminal = !matches!(error, SyncStateError::UnsupportedEffect);
        if terminal {
            self.terminal = true;
        }
        error_reply(
            request,
            self.lease,
            error.engram_error_code(),
            error.to_string(),
            false,
            terminal,
        )
    }

    fn postgres_error(&mut self, request: &SyncMessage, error: PostgresSyncError) -> SyncMessage {
        let (code, retryable, terminal) = match error {
            PostgresSyncError::InvalidScope => (EngramErrorCode::ScopeDenied, false, true),
            PostgresSyncError::InvalidProtocolVersion
            | PostgresSyncError::InvalidSession
            | PostgresSyncError::InvalidCursor
            | PostgresSyncError::InvalidBatch
            | PostgresSyncError::InvalidRuntimeObservation => {
                (EngramErrorCode::InvalidArgument, false, true)
            }
            PostgresSyncError::RuntimeObservationLimit => {
                (EngramErrorCode::SyncBackpressure, false, true)
            }
            PostgresSyncError::SessionNotCurrent | PostgresSyncError::SessionSuperseded => {
                (EngramErrorCode::AuthorityStale, false, true)
            }
            PostgresSyncError::IdempotencyConflict => (EngramErrorCode::HashMismatch, false, true),
            PostgresSyncError::EventAdmission => (EngramErrorCode::PolicyDenied, false, true),
            PostgresSyncError::Database => (EngramErrorCode::Retryable, true, false),
            PostgresSyncError::InvalidStoredState => (EngramErrorCode::Internal, false, true),
        };
        if terminal {
            self.terminal = true;
        }
        error_reply(
            request,
            self.lease,
            code,
            error.to_string(),
            retryable,
            terminal,
        )
    }

    fn evidence_error(
        &mut self,
        request: &SyncMessage,
        error: EvidenceUploadStoreError,
    ) -> SyncMessage {
        let (code, retryable, terminal) = match error {
            EvidenceUploadStoreError::ParentUnavailable => {
                (EngramErrorCode::EvidenceMissing, false, true)
            }
            EvidenceUploadStoreError::Database => (EngramErrorCode::Retryable, true, false),
            EvidenceUploadStoreError::SessionNotCurrent
            | EvidenceUploadStoreError::SessionSuperseded => {
                (EngramErrorCode::AuthorityStale, false, true)
            }
            EvidenceUploadStoreError::IdempotencyConflict => {
                (EngramErrorCode::HashMismatch, false, true)
            }
            EvidenceUploadStoreError::TicketExpired
            | EvidenceUploadStoreError::InvalidRequest
            | EvidenceUploadStoreError::TicketUnavailable
            | EvidenceUploadStoreError::UploadNotVerified => {
                (EngramErrorCode::InvalidArgument, false, true)
            }
            EvidenceUploadStoreError::InvalidStoredState => {
                (EngramErrorCode::Internal, false, true)
            }
        };
        if terminal {
            self.terminal = true;
        }
        error_reply(
            request,
            self.lease,
            code,
            error.to_string(),
            retryable,
            terminal,
        )
    }
}

fn valid_backpressure_ack_status(
    status: SyncDirectiveStatus,
    error: Option<&ErrorDetail>,
    trace_id: &[u8],
) -> bool {
    match (status, error) {
        (SyncDirectiveStatus::Applied | SyncDirectiveStatus::Expired, None) => true,
        (SyncDirectiveStatus::Rejected, Some(error)) => {
            error.code == EngramErrorCode::SyncBackpressure as i32
                && !error.retryable
                && error.trace_id == trace_id
                && bounded_safe_text(&error.human_safe_message)
                && bounded_safe_text(&error.suggested_recovery)
                && error.related_object_ids.is_empty()
        }
        // This bounded Hub issues only one revision per session. It cannot
        // truthfully receive SUPERSEDED without an untracked newer directive.
        _ => false,
    }
}

fn bounded_safe_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 1_024
        && !value.contains('\0')
        && !value.contains(['\r', '\n'])
}

fn negotiated_runtime_observation(
    raw: &RawSyncMessage,
    runtime_observations_enabled: bool,
) -> Result<Option<ValidatedRuntimeObservation<'_>>, PostgresSyncError> {
    if runtime_observations_enabled {
        return ValidatedRuntimeObservation::from_raw(raw).map(Some);
    }
    match raw.message().body.as_ref() {
        Some(sync_message::Body::Heartbeat(heartbeat))
            if heartbeat.producer_revision == 0 && heartbeat.runtime_observation.is_none() => {}
        Some(sync_message::Body::Goodbye(goodbye))
            if goodbye.clean_shutdown
                && bounded_safe_text(&goodbye.safe_reason)
                && goodbye.producer_revision == 0
                && goodbye.observed_at.is_none() => {}
        _ => return Err(PostgresSyncError::InvalidRuntimeObservation),
    }
    Ok(None)
}

struct ValidatedEvidenceManifest {
    manifest_id: Uuid,
    manifest_hash: [u8; 32],
    evidence_id: Uuid,
    evidence_sha256: [u8; 32],
    descriptor: ExactEvidenceDescriptor,
    ticket_expires_at: DateTime<Utc>,
}

fn validated_evidence_manifest(
    raw: &RawSyncMessage,
    scope: &LocalSyncScope,
) -> Result<ValidatedEvidenceManifest, EvidenceUploadStoreError> {
    let Some(sync_message::Body::EvidenceManifest(manifest)) = raw.message().body.as_ref() else {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    };
    #[allow(
        deprecated,
        reason = "the local profile requires the allocated typed field to remain empty"
    )]
    if !manifest.evidence.is_empty() || manifest.descriptors.len() != 1 {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    }
    let manifest_id = uuid_v7(&manifest.manifest_id)?;
    let message_id = uuid_v7(&raw.message().message_id)?;
    let manifest_hash: [u8; 32] = manifest
        .manifest_hash
        .as_slice()
        .try_into()
        .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    let entry = &manifest.descriptors[0];
    let expected_manifest_hash: [u8; 32] = Sha256::digest(entry.encode_to_vec()).into();
    if manifest_hash != expected_manifest_hash {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    }
    let evidence_id = uuid_v7(&entry.evidence_id)?;
    let site_id = uuid_v7(&entry.site_id)?;
    if site_id != scope.trusted().site_id()
        || entry.kind != EvidenceKind::Mcap as i32
        || entry.mime_type != "application/mcap"
        || entry.byte_size > MAXIMUM_EVIDENCE_BATCH_BYTES
        || entry.encrypted
        || !entry.key_reference.is_empty()
    {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    }
    let evidence_sha256 = entry
        .sha256
        .as_slice()
        .try_into()
        .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    let created_at = entry
        .created_at
        .as_ref()
        .and_then(|value| {
            u32::try_from(value.nanos)
                .ok()
                .and_then(|nanos| DateTime::from_timestamp(value.seconds, nanos))
        })
        .ok_or(EvidenceUploadStoreError::InvalidRequest)?;
    let kind =
        EvidenceKind::try_from(entry.kind).map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    let retention_class = RetentionClass::try_from(entry.retention_class)
        .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    let privacy_class = PrivacyClass::try_from(entry.privacy_class)
        .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    let source_actor_id = uuid_v7(&entry.source_actor_id)?;
    let descriptor = ExactEvidenceDescriptor::try_new(
        evidence_id,
        site_id,
        kind,
        &entry.mime_type,
        entry.byte_size,
        evidence_sha256,
        created_at,
        entry.encrypted,
        None,
        retention_class,
        privacy_class,
        source_actor_id,
    )?;
    let ticket_expires_at = uuid_v7_datetime(message_id)? + EVIDENCE_TICKET_LIFETIME;
    Ok(ValidatedEvidenceManifest {
        manifest_id,
        manifest_hash,
        evidence_id,
        evidence_sha256,
        descriptor,
        ticket_expires_at,
    })
}

fn require_expired_manifest_replay(
    ticket: Result<StoredEvidenceUploadTicket, EvidenceUploadStoreError>,
) -> Result<StoredEvidenceUploadTicket, EvidenceUploadStoreError> {
    match ticket {
        Ok(ticket) if ticket.application == OperationApplication::Replayed => Ok(ticket),
        Ok(_)
        | Err(
            EvidenceUploadStoreError::InvalidRequest | EvidenceUploadStoreError::ParentUnavailable,
        ) => Err(EvidenceUploadStoreError::TicketExpired),
        Err(error) => Err(error),
    }
}

fn validated_evidence_completion(
    raw: &RawSyncMessage,
) -> Result<EvidenceUploadCompletion, EvidenceUploadStoreError> {
    let Some(sync_message::Body::EvidenceUploadComplete(completion)) = raw.message().body.as_ref()
    else {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    };
    let operation_digest = raw
        .operation_digest()
        .try_into()
        .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    let evidence_sha256 = completion
        .evidence_sha256
        .as_slice()
        .try_into()
        .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    Ok(EvidenceUploadCompletion {
        message_id: raw.message().message_id.clone(),
        operation_digest,
        ticket_id: uuid_v7(&completion.ticket_id)?,
        evidence_id: uuid_v7(&completion.evidence_id)?,
        evidence_sha256,
        uploaded_bytes: completion.uploaded_bytes,
        object_version: EvidenceObjectVersion::try_new(&completion.object_version)?,
    })
}

fn evidence_manifest_ack(
    request: &SyncMessage,
    lease: SessionLease,
    manifest: &ValidatedEvidenceManifest,
    status: EvidenceManifestStatus,
    durability_receipt: Option<HubDurabilityReceipt>,
    error: Option<ErrorDetail>,
) -> SyncMessage {
    let result = EvidenceManifestResult {
        evidence_id: manifest.evidence_id.as_bytes().to_vec(),
        evidence_sha256: manifest.evidence_sha256.to_vec(),
        status: status as i32,
        error,
        durability_receipt,
    };
    let body = EvidenceManifestAck {
        manifest_id: manifest.manifest_id.as_bytes().to_vec(),
        manifest_hash: manifest.manifest_hash.to_vec(),
        results: vec![result],
    };
    reply(
        request,
        lease,
        BodyKind::EvidenceManifestAck,
        body,
        sync_message::Body::EvidenceManifestAck,
    )
}

fn local_evidence_receipt(
    receipt: &LocalEvidenceDurabilityReceipt,
    operation_id: Uuid,
) -> HubDurabilityReceipt {
    HubDurabilityReceipt {
        receipt_id: receipt.receipt_id.as_bytes().to_vec(),
        operation_id: operation_id.as_bytes().to_vec(),
        object_digest: receipt.object_digest.to_vec(),
        durable_object_ids: vec![receipt.evidence_id.as_bytes().to_vec()],
        session_id: receipt.session_id.as_bytes().to_vec(),
        persisted_at: None,
        authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
        signature: None,
    }
}

fn timestamp(value: DateTime<Utc>) -> prost_types::Timestamp {
    prost_types::Timestamp {
        seconds: value.timestamp(),
        nanos: i32::try_from(value.timestamp_subsec_nanos()).expect("nanoseconds fit i32"),
    }
}

fn uuid_v7(bytes: &[u8]) -> Result<Uuid, EvidenceUploadStoreError> {
    let value = Uuid::from_slice(bytes).map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    if value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122 {
        Ok(value)
    } else {
        Err(EvidenceUploadStoreError::InvalidRequest)
    }
}

fn uuid_v7_datetime(value: Uuid) -> Result<DateTime<Utc>, EvidenceUploadStoreError> {
    let bytes = value.as_bytes();
    let milliseconds = u64::from_be_bytes([
        0, 0, bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5],
    ]);
    let milliseconds =
        i64::try_from(milliseconds).map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    DateTime::from_timestamp_millis(milliseconds).ok_or(EvidenceUploadStoreError::InvalidRequest)
}

const fn stream_phase_closes_transport(phase: StreamPhase) -> bool {
    matches!(phase, StreamPhase::Closed | StreamPhase::TerminalError)
}

fn validate_event_cursor(
    raw: &RawSyncMessage,
    scope: &LocalSyncScope,
) -> Result<(), PostgresSyncError> {
    let Some(sync_message::Body::EventBatch(batch)) = raw.message().body.as_ref() else {
        return Err(PostgresSyncError::InvalidBatch);
    };
    let cursor = batch
        .prior_cursor
        .as_ref()
        .ok_or(PostgresSyncError::InvalidCursor)?;
    if cursor.opaque_token.len() != 32
        || cursor.checkpoint_receipt_id.len() != 16
        || cursor.tenant_id.as_slice() != scope.trusted().tenant_id().as_bytes()
        || cursor.site_id.as_slice() != scope.trusted().site_id().as_bytes()
        || cursor.robot_id.as_slice() != scope.trusted().robot_id().as_bytes()
        || cursor.robot_boot_id.as_slice() != scope.trusted().robot_boot_id().as_bytes()
    {
        return Err(PostgresSyncError::InvalidCursor);
    }
    Ok(())
}

fn event_ack(
    request: &SyncMessage,
    lease: SessionLease,
    scope: &LocalSyncScope,
    stored: StoredEventBatch,
) -> Result<SyncMessage, PostgresSyncError> {
    let results = stored
        .results
        .iter()
        .map(|result| {
            event_result(
                result,
                &stored.batch_id,
                stored.applied_lease,
                &request.trace_id,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    #[allow(deprecated)]
    let body = SyncEventAck {
        batch_id: stored.batch_id,
        results: Vec::new(),
        highest_durable_source_sequence: 0,
        committed_cursor: Some(stored.committed_cursor.to_proto(scope.trusted())),
        batch_hash: stored.batch_sha256.to_vec(),
        sync_results: results,
    };
    Ok(reply(
        request,
        lease,
        BodyKind::EventAck,
        body,
        sync_message::Body::EventAck,
    ))
}

fn event_result(
    result: &StoredEventResult,
    batch_id: &[u8],
    lease: SessionLease,
    trace_id: &[u8],
) -> Result<SyncEventResult, PostgresSyncError> {
    let receipt = result
        .receipt
        .map(|receipt| {
            let event_id = result
                .event_id
                .ok_or(PostgresSyncError::InvalidStoredState)?;
            if receipt.authority != LOCAL_AUTHORITY || receipt.durable_event_id != event_id {
                return Err(PostgresSyncError::InvalidStoredState);
            }
            Ok(HubDurabilityReceipt {
                receipt_id: receipt.receipt_id.as_bytes().to_vec(),
                operation_id: batch_id.to_vec(),
                object_digest: result.exact_wire_sha256.to_vec(),
                durable_object_ids: vec![event_id.as_bytes().to_vec()],
                session_id: lease.session_id.as_bytes().to_vec(),
                persisted_at: None,
                authority: HubDurabilityAuthority::LocalDevelopmentOnly as i32,
                signature: None,
            })
        })
        .transpose()?;
    Ok(SyncEventResult {
        input_index: result.input_index,
        event_id: result
            .event_id
            .map_or_else(Vec::new, |event_id| event_id.as_bytes().to_vec()),
        event_wire_sha256: result.exact_wire_sha256.to_vec(),
        status: proto_status(result.status) as i32,
        reason_code: result
            .reason
            .map_or(EventAppendReasonCode::Unspecified as i32, |reason| {
                proto_reason(reason) as i32
            }),
        error: result.reason.map(|reason| item_error(reason, trace_id)),
        durability_receipt: receipt,
    })
}

const fn proto_status(status: LocalEventStatus) -> EventAppendStatus {
    match status {
        LocalEventStatus::Accepted => EventAppendStatus::Accepted,
        LocalEventStatus::Duplicate => EventAppendStatus::Duplicate,
        LocalEventStatus::Rejected => EventAppendStatus::Rejected,
        LocalEventStatus::Quarantined => EventAppendStatus::Quarantined,
    }
}

const fn proto_reason(reason: EventAppendReason) -> EventAppendReasonCode {
    match reason {
        EventAppendReason::InvalidEnvelope => EventAppendReasonCode::InvalidEnvelope,
        EventAppendReason::UnknownSchema => EventAppendReasonCode::UnknownSchema,
        EventAppendReason::IntegrityOrSourceRejected => {
            EventAppendReasonCode::IntegrityOrSourceRejected
        }
        EventAppendReason::ScopeMismatch => EventAppendReasonCode::ScopeMismatch,
        EventAppendReason::StalePolicyMatch => EventAppendReasonCode::StalePolicyMatch,
        EventAppendReason::IdentityConflict => EventAppendReasonCode::IdentityConflict,
    }
}

fn item_error(reason: EventAppendReason, trace_id: &[u8]) -> ErrorDetail {
    let (code, message, recovery) = match reason {
        EventAppendReason::InvalidEnvelope => (
            EngramErrorCode::InvalidArgument,
            "Event envelope is invalid",
            "repair the Event envelope before retrying",
        ),
        EventAppendReason::UnknownSchema => (
            EngramErrorCode::UnsupportedSchema,
            "Event schema is not registered",
            "refresh the active schema package before retrying",
        ),
        EventAppendReason::IntegrityOrSourceRejected => (
            EngramErrorCode::PolicyDenied,
            "Event integrity or source policy rejected the Event",
            "repair source identity and signature material before retrying",
        ),
        EventAppendReason::ScopeMismatch => (
            EngramErrorCode::ScopeDenied,
            "Event Scope does not match the stream Scope",
            "send the Event only to its authenticated Scope",
        ),
        EventAppendReason::StalePolicyMatch => (
            EngramErrorCode::AuthorityStale,
            "Event policy match is stale",
            "refresh current policy before retrying",
        ),
        EventAppendReason::IdentityConflict => (
            EngramErrorCode::InvalidArgument,
            "Event identity conflicts with immutable history",
            "do not reuse Event identity or source sequence",
        ),
    };
    ErrorDetail {
        code: code as i32,
        human_safe_message: message.to_owned(),
        retryable: false,
        trace_id: trace_id.to_vec(),
        related_object_ids: Vec::new(),
        suggested_recovery: recovery.to_owned(),
    }
}

fn error_reply(
    request: &SyncMessage,
    lease: Option<SessionLease>,
    code: EngramErrorCode,
    message: String,
    retryable: bool,
    stream_terminal: bool,
) -> SyncMessage {
    let trace_id = response_trace_id(request);
    let body = SyncError {
        detail: Some(ErrorDetail {
            code: code as i32,
            human_safe_message: message,
            retryable,
            trace_id: trace_id.clone(),
            related_object_ids: Vec::new(),
            suggested_recovery: if retryable {
                "retry the identical operation after the local service recovers".to_owned()
            } else {
                "open a new stream only after repairing the reported condition".to_owned()
            },
        }),
        stream_terminal,
    };
    let lease = lease.unwrap_or(SessionLease {
        session_id: Uuid::nil(),
        session_epoch: 0,
    });
    reply_with_trace(
        request,
        lease,
        BodyKind::Error,
        body,
        sync_message::Body::Error,
        trace_id,
    )
}

fn reply<M>(
    request: &SyncMessage,
    lease: SessionLease,
    kind: BodyKind,
    body: M,
    wrap: impl FnOnce(M) -> sync_message::Body,
) -> SyncMessage
where
    M: Message,
{
    let trace_id = response_trace_id(request);
    reply_with_trace(request, lease, kind, body, wrap, trace_id)
}

fn independent_message<M>(
    request: &SyncMessage,
    lease: SessionLease,
    kind: BodyKind,
    body: M,
    wrap: impl FnOnce(M) -> sync_message::Body,
) -> SyncMessage
where
    M: Message,
{
    independent_message_with_trace(lease, kind, body, wrap, response_trace_id(request))
}

fn independent_message_with_trace<M>(
    lease: SessionLease,
    kind: BodyKind,
    body: M,
    wrap: impl FnOnce(M) -> sync_message::Body,
    trace_id: Vec<u8>,
) -> SyncMessage
where
    M: Message,
{
    let body_wire = body.encode_to_vec();
    SyncMessage {
        message_id: Uuid::now_v7().as_bytes().to_vec(),
        trace_id,
        session_id: lease.session_id.as_bytes().to_vec(),
        in_reply_to_message_id: Vec::new(),
        operation_digest: operation_digest(kind, &body_wire).to_vec(),
        body: Some(wrap(body)),
    }
}

fn reply_with_trace<M>(
    request: &SyncMessage,
    lease: SessionLease,
    kind: BodyKind,
    body: M,
    wrap: impl FnOnce(M) -> sync_message::Body,
    trace_id: Vec<u8>,
) -> SyncMessage
where
    M: Message,
{
    let body_wire = body.encode_to_vec();
    SyncMessage {
        message_id: Uuid::now_v7().as_bytes().to_vec(),
        trace_id,
        session_id: if lease.session_epoch == 0 {
            Vec::new()
        } else {
            lease.session_id.as_bytes().to_vec()
        },
        in_reply_to_message_id: request.message_id.clone(),
        operation_digest: operation_digest(kind, &body_wire).to_vec(),
        body: Some(wrap(body)),
    }
}

fn response_trace_id(request: &SyncMessage) -> Vec<u8> {
    if request.trace_id.len() == 16 {
        request.trace_id.clone()
    } else {
        Uuid::now_v7().as_bytes().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use engram_core::proto::{
        sync_message, EvidenceManifest, EvidenceManifestEntry, SyncCursor, SyncEventBatch,
        SyncGoodbye, SyncHeartbeat, SyncMessage,
    };

    use super::*;
    use crate::sync::state::StreamPhase;

    fn trusted_sync_scope() -> crate::sync::state::TrustedSyncScope {
        crate::sync::state::TrustedSyncScope::try_new(
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
        )
        .expect("test Scope uses UUIDv7 identities")
    }

    fn runtime_raw(body: sync_message::Body, kind: BodyKind) -> RawSyncMessage {
        let body_wire = match &body {
            sync_message::Body::Heartbeat(value) => value.encode_to_vec(),
            sync_message::Body::Goodbye(value) => value.encode_to_vec(),
            _ => panic!("runtime fixture requires heartbeat or Goodbye"),
        };
        let message = SyncMessage {
            message_id: Uuid::now_v7().as_bytes().to_vec(),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            session_id: Uuid::now_v7().as_bytes().to_vec(),
            operation_digest: operation_digest(kind, &body_wire).to_vec(),
            body: Some(body),
            ..SyncMessage::default()
        };
        RawSyncMessage::parse_exact(&message.encode_to_vec(), Direction::EdgeToHub)
            .expect("runtime fixture has exact canonical envelope")
    }

    #[test]
    fn exact_version_gates_runtime_and_legacy_shapes() {
        let legacy_heartbeat = runtime_raw(
            sync_message::Body::Heartbeat(SyncHeartbeat::default()),
            BodyKind::Heartbeat,
        );
        assert!(matches!(
            negotiated_runtime_observation(&legacy_heartbeat, false),
            Ok(None)
        ));
        assert!(matches!(
            negotiated_runtime_observation(&legacy_heartbeat, true),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));

        let additive_under_legacy = runtime_raw(
            sync_message::Body::Heartbeat(SyncHeartbeat {
                producer_revision: 1,
                ..SyncHeartbeat::default()
            }),
            BodyKind::Heartbeat,
        );
        assert!(matches!(
            negotiated_runtime_observation(&additive_under_legacy, false),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));

        let legacy_goodbye = runtime_raw(
            sync_message::Body::Goodbye(SyncGoodbye {
                safe_reason: "edge shutdown".to_owned(),
                clean_shutdown: true,
                ..SyncGoodbye::default()
            }),
            BodyKind::Goodbye,
        );
        assert!(matches!(
            negotiated_runtime_observation(&legacy_goodbye, false),
            Ok(None)
        ));
        assert!(matches!(
            negotiated_runtime_observation(&legacy_goodbye, true),
            Err(PostgresSyncError::InvalidRuntimeObservation)
        ));
    }

    #[test]
    fn retryable_peer_error_phase_keeps_transport_open() {
        assert!(!stream_phase_closes_transport(StreamPhase::Negotiated));
        assert!(stream_phase_closes_transport(StreamPhase::TerminalError));
        assert!(stream_phase_closes_transport(StreamPhase::Closed));
    }

    #[test]
    fn bounded_hub_acknowledgement_statuses_are_explicit() {
        let trace_id = Uuid::now_v7().as_bytes().to_vec();
        assert!(valid_backpressure_ack_status(
            SyncDirectiveStatus::Applied,
            None,
            &trace_id,
        ));
        assert!(valid_backpressure_ack_status(
            SyncDirectiveStatus::Expired,
            None,
            &trace_id,
        ));
        let rejection = ErrorDetail {
            code: EngramErrorCode::SyncBackpressure as i32,
            human_safe_message: "directive unsupported".to_owned(),
            retryable: false,
            trace_id: trace_id.clone(),
            suggested_recovery: "issue a supported directive".to_owned(),
            ..ErrorDetail::default()
        };
        assert!(valid_backpressure_ack_status(
            SyncDirectiveStatus::Rejected,
            Some(&rejection),
            &trace_id,
        ));
        assert!(!valid_backpressure_ack_status(
            SyncDirectiveStatus::Superseded,
            None,
            &trace_id,
        ));
        assert!(!valid_backpressure_ack_status(
            SyncDirectiveStatus::Unspecified,
            None,
            &trace_id,
        ));
    }

    #[test]
    fn malformed_backpressure_ack_preflight_has_no_stream_or_ack_ledger_effect() {
        let trusted = trusted_sync_scope();
        let scope = LocalSyncScope::try_new(trusted.clone(), Uuid::now_v7(), "fixture")
            .expect("local Scope");
        let lease = SessionLease {
            session_id: Uuid::now_v7(),
            session_epoch: 1,
        };
        let triggering_request = SyncMessage {
            message_id: Uuid::now_v7().as_bytes().to_vec(),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            session_id: lease.session_id.as_bytes().to_vec(),
            ..SyncMessage::default()
        };
        let directive_id = Uuid::now_v7();
        let directive = SyncBackpressure {
            directive: BackpressureDirective::ReduceBatchSize as i32,
            recommended_batch_size: 1,
            safe_reason: "fixture".to_owned(),
            directive_id: directive_id.as_bytes().to_vec(),
            revision: 1,
            lane: SyncLane::Events as i32,
            expires_at: Some(timestamp(Utc::now() + Duration::seconds(1))),
            ..SyncBackpressure::default()
        };
        let issued = independent_message(
            &triggering_request,
            lease,
            BodyKind::Backpressure,
            directive,
            sync_message::Body::Backpressure,
        );
        let ack = engram_core::proto::SyncBackpressureAck {
            directive_id: directive_id.as_bytes().to_vec(),
            revision: 2,
            status: SyncDirectiveStatus::Applied as i32,
            error: None,
        };
        let ack_wire = ack.encode_to_vec();
        let request = SyncMessage {
            message_id: Uuid::now_v7().as_bytes().to_vec(),
            trace_id: issued.trace_id.clone(),
            session_id: issued.session_id.clone(),
            in_reply_to_message_id: issued.message_id.clone(),
            operation_digest: operation_digest(BodyKind::BackpressureAck, &ack_wire).to_vec(),
            body: Some(sync_message::Body::BackpressureAck(ack)),
        };
        let raw = RawSyncMessage::parse_exact(&request.encode_to_vec(), Direction::EdgeToHub)
            .expect("malformed semantics still have valid exact wire");
        let stream = LocalSyncStream {
            state: HubSyncState::new(trusted, vec!["1.0.0-draft.1".to_owned()], 1),
            database_url: String::new(),
            scope,
            registry: &[],
            policy_bytes: Arc::from(b"".as_slice()),
            evidence: None,
            backpressure: None,
            site_artifact_versions: Vec::new(),
            store: None,
            evidence_store: None,
            lease: Some(lease),
            transport_profile: RuntimeTransportProfile::LocalDevelopmentOnly,
            runtime_observations_enabled: false,
            selected_protocol_version: Some("1.0.0-draft.1".to_owned()),
            durable_pause_controls_enabled: false,
            terminal: false,
            issued_backpressure: Some(issued),
            issued_pause_dispatch: None,
            acknowledged_backpressure: None,
        };

        assert_eq!(stream.state.phase(), StreamPhase::AwaitingHello);
        assert_eq!(
            stream.validate_backpressure_ack(&request, &raw),
            Err(SyncStateError::UnexpectedMessage)
        );
        assert_eq!(stream.state.phase(), StreamPhase::AwaitingHello);
        assert!(stream.acknowledged_backpressure.is_none());
    }

    #[test]
    fn expired_evidence_manifest_reaches_durable_ticket_replay() {
        let scope = LocalSyncScope::try_new(trusted_sync_scope(), Uuid::now_v7(), "fixture")
            .expect("test local Scope is valid");
        let entry = EvidenceManifestEntry {
            evidence_id: Uuid::now_v7().as_bytes().to_vec(),
            site_id: scope.trusted().site_id().as_bytes().to_vec(),
            kind: EvidenceKind::Mcap as i32,
            mime_type: "application/mcap".to_owned(),
            byte_size: 857,
            sha256: vec![7; 32],
            created_at: Some(prost_types::Timestamp {
                seconds: 1_700_000_000,
                nanos: 0,
            }),
            encrypted: false,
            key_reference: Vec::new(),
            retention_class: RetentionClass::AuditRequired as i32,
            privacy_class: PrivacyClass::SiteInternal as i32,
            source_actor_id: Uuid::now_v7().as_bytes().to_vec(),
        };
        let body = EvidenceManifest {
            manifest_hash: Sha256::digest(entry.encode_to_vec()).to_vec(),
            manifest_id: Uuid::now_v7().as_bytes().to_vec(),
            descriptors: vec![entry],
            ..EvidenceManifest::default()
        };
        let body_wire = body.encode_to_vec();
        let message = SyncMessage {
            message_id: uuid_v7_at_unix_millis(1_700_000_000_000)
                .as_bytes()
                .to_vec(),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            operation_digest: operation_digest(BodyKind::EvidenceManifest, &body_wire).to_vec(),
            body: Some(sync_message::Body::EvidenceManifest(body)),
            ..SyncMessage::default()
        };
        let raw = RawSyncMessage::parse_exact(&message.encode_to_vec(), Direction::EdgeToHub)
            .expect("expired manifest remains an exact valid message");

        let manifest = validated_evidence_manifest(&raw, &scope)
            .expect("expired exact message reaches the durable replay lookup");
        assert!(manifest.ticket_expires_at < Utc::now());

        let replayed = StoredEvidenceUploadTicket {
            application: OperationApplication::Replayed,
            ticket_id: Uuid::now_v7(),
            evidence_id: manifest.evidence_id,
            evidence_sha256: manifest.evidence_sha256,
            maximum_bytes: 857,
            placement: LocalLocator::new("hub-evidence", "fixture.mcap")
                .expect("fixture placement is valid"),
            issued_at: manifest.ticket_expires_at - Duration::minutes(10),
            expires_at: manifest.ticket_expires_at,
        };
        assert_eq!(
            require_expired_manifest_replay(Ok(replayed.clone())),
            Ok(replayed.clone())
        );
        let mut first_seen = replayed;
        first_seen.application = OperationApplication::Applied;
        assert_eq!(
            require_expired_manifest_replay(Ok(first_seen)),
            Err(EvidenceUploadStoreError::TicketExpired)
        );
        assert_eq!(
            require_expired_manifest_replay(Err(EvidenceUploadStoreError::InvalidRequest)),
            Err(EvidenceUploadStoreError::TicketExpired)
        );
    }

    fn uuid_v7_at_unix_millis(milliseconds: u64) -> Uuid {
        let encoded = milliseconds.to_be_bytes();
        let mut bytes = [0_u8; 16];
        bytes[..6].copy_from_slice(&encoded[2..]);
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        Uuid::from_bytes(bytes)
    }

    #[test]
    fn event_cursor_cross_checks_every_inspectable_scope_field() {
        let scope = LocalSyncScope::try_new(trusted_sync_scope(), Uuid::now_v7(), "fixture")
            .expect("test local Scope is valid");
        let cursor = SyncCursor {
            opaque_token: vec![1; 32],
            tenant_id: scope.trusted().tenant_id().as_bytes().to_vec(),
            site_id: scope.trusted().site_id().as_bytes().to_vec(),
            robot_id: scope.trusted().robot_id().as_bytes().to_vec(),
            robot_boot_id: scope.trusted().robot_boot_id().as_bytes().to_vec(),
            checkpoint_receipt_id: Uuid::from_u128(6).as_bytes().to_vec(),
            ..SyncCursor::default()
        };
        let batch = SyncEventBatch {
            prior_cursor: Some(cursor),
            ..SyncEventBatch::default()
        };
        let body_wire = batch.encode_to_vec();
        let message = SyncMessage {
            message_id: b"message".to_vec(),
            trace_id: vec![0; 16],
            operation_digest: operation_digest(BodyKind::EventBatch, &body_wire).to_vec(),
            body: Some(sync_message::Body::EventBatch(batch)),
            ..SyncMessage::default()
        };
        let raw = RawSyncMessage::parse_exact(&message.encode_to_vec(), Direction::EdgeToHub)
            .expect("candidate message passes exact wire validation");
        assert_eq!(validate_event_cursor(&raw, &scope), Ok(()));

        let sync_message::Body::EventBatch(mut changed) = message.body.expect("Event body") else {
            unreachable!("test constructed an Event body");
        };
        changed.prior_cursor.as_mut().expect("test cursor").site_id =
            Uuid::from_u128(99).as_bytes().to_vec();
        let changed_wire = changed.encode_to_vec();
        let changed_message = SyncMessage {
            message_id: b"message".to_vec(),
            trace_id: vec![0; 16],
            operation_digest: operation_digest(BodyKind::EventBatch, &changed_wire).to_vec(),
            body: Some(sync_message::Body::EventBatch(changed)),
            ..SyncMessage::default()
        };
        let changed_raw =
            RawSyncMessage::parse_exact(&changed_message.encode_to_vec(), Direction::EdgeToHub)
                .expect("changed candidate still passes exact wire validation");
        assert_eq!(
            validate_event_cursor(&changed_raw, &scope),
            Err(PostgresSyncError::InvalidCursor)
        );
    }

    #[test]
    fn local_receipt_projection_never_claims_authenticated_hub_authority() {
        let result = StoredEventResult {
            input_index: 0,
            exact_wire_sha256: [9; 32],
            event_id: Some(Uuid::from_u128(7)),
            source_sequence: Some(0),
            status: LocalEventStatus::Accepted,
            reason: None,
            receipt: Some(crate::sync::postgres::LocalDurabilityReceipt {
                receipt_id: Uuid::from_u128(8),
                authority: LOCAL_AUTHORITY,
                durable_event_id: Uuid::from_u128(7),
            }),
        };
        let projected = event_result(
            &result,
            b"batch",
            SessionLease {
                session_id: Uuid::from_u128(9),
                session_epoch: 1,
            },
            &[0; 16],
        )
        .expect("valid local receipt projects");
        let receipt = projected.durability_receipt.expect("local receipt present");
        assert_eq!(
            receipt.authority,
            HubDurabilityAuthority::LocalDevelopmentOnly as i32
        );
        assert!(receipt.signature.is_none());
        assert!(receipt.persisted_at.is_none());
    }

    #[test]
    fn replay_ack_uses_current_envelope_and_original_receipt_sessions() {
        let scope = LocalSyncScope::try_new(trusted_sync_scope(), Uuid::now_v7(), "fixture")
            .expect("test local Scope is valid");
        let applied_lease = SessionLease {
            session_id: Uuid::from_u128(16),
            session_epoch: 1,
        };
        let current_lease = SessionLease {
            session_id: Uuid::from_u128(17),
            session_epoch: 2,
        };
        let stored = StoredEventBatch {
            application: crate::sync::postgres::OperationApplication::Replayed,
            message_id: b"message".to_vec(),
            batch_id: b"batch".to_vec(),
            batch_sha256: [8; 32],
            applied_lease,
            results: vec![StoredEventResult {
                input_index: 0,
                exact_wire_sha256: [9; 32],
                event_id: Some(Uuid::from_u128(18)),
                source_sequence: Some(0),
                status: LocalEventStatus::Accepted,
                reason: None,
                receipt: Some(crate::sync::postgres::LocalDurabilityReceipt {
                    receipt_id: Uuid::from_u128(19),
                    authority: LOCAL_AUTHORITY,
                    durable_event_id: Uuid::from_u128(18),
                }),
            }],
            committed_cursor: crate::sync::postgres::LocalSyncCursor {
                opaque_token: [7; 32],
                checkpoint_receipt_id: Uuid::from_u128(20),
                resolved_through_source_sequence: Some(0),
                durable_watermark: Some(0),
            },
        };
        let request = SyncMessage {
            message_id: b"message".to_vec(),
            trace_id: vec![0; 16],
            ..SyncMessage::default()
        };

        let reply = event_ack(&request, current_lease, &scope, stored)
            .expect("stored replay projects into an EventAck");
        assert_eq!(reply.session_id, current_lease.session_id.as_bytes());
        let Some(sync_message::Body::EventAck(ack)) = reply.body else {
            panic!("reply must carry EventAck");
        };
        assert_eq!(
            ack.sync_results[0]
                .durability_receipt
                .as_ref()
                .expect("durable result has its original receipt")
                .session_id,
            applied_lease.session_id.as_bytes()
        );
    }
}
