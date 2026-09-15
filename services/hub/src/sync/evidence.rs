//! Durable local-development Evidence upload lifecycle for Hub adapters.
//!
//! This Module persists transfer facts only after matching an existing exact
//! `engram.evidence_objects` parent. It never authors Evidence provenance,
//! returns production receipt authority, or grants Edge reclamation.

use std::error::Error;
use std::fmt::{Display, Formatter};

use chrono::{DateTime, Utc};
use engram_core::event::{
    EVIDENCE_OBJECT_EVENT_TYPE, EVIDENCE_OBJECT_SCHEMA_VERSION, EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, PrivacyClass, RetentionClass,
};
use engram_evidence::LocalLocator;
use prost::Message;
use sha2::{Digest, Sha256};
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, NoTls, Row, Transaction};
use uuid::{Uuid, Variant};

use crate::events::{local_database_config, scope_transaction, SiteEventContext};
use crate::sync::postgres::{LocalSyncScope, OperationApplication};
use crate::sync::state::SessionLease;

const LOCAL_AUTHORITY: &str = "local-development-only";
const CAPABILITY_HASH_DOMAIN: &[u8] = b"ENGRAM\0LOCAL_EVIDENCE_UPLOAD_CAPABILITY\0DRAFT1\0";
const MAX_MIME_TYPE_BYTES: usize = 256;
const MAX_MESSAGE_ID_BYTES: usize = 64;
const MAX_EVIDENCE_EVENT_PROVENANCE_CANDIDATES: usize = 8;

/// Stable, redacted upload-store failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceUploadStoreError {
    InvalidRequest,
    ParentUnavailable,
    TicketUnavailable,
    TicketExpired,
    SessionNotCurrent,
    SessionSuperseded,
    UploadNotVerified,
    IdempotencyConflict,
    Database,
    InvalidStoredState,
}

impl Display for EvidenceUploadStoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidRequest => "Evidence upload request is invalid",
            Self::ParentUnavailable => "exact Evidence parent is unavailable",
            Self::TicketUnavailable => "Evidence upload ticket is unavailable",
            Self::TicketExpired => "Evidence upload ticket expired",
            Self::SessionNotCurrent => "sync session is not current",
            Self::SessionSuperseded => "sync session was superseded",
            Self::UploadNotVerified => "Evidence upload is not durably verified",
            Self::IdempotencyConflict => "Evidence upload identity conflicts with durable state",
            Self::Database => "Evidence upload storage failed",
            Self::InvalidStoredState => "Evidence upload durable state is invalid",
        })
    }
}

impl Error for EvidenceUploadStoreError {}

/// Domain-separated SHA-256 of a local bearer capability.
///
/// # Errors
///
/// Rejects values outside 32–256 visible ASCII octets.
pub fn local_upload_capability_sha256(token: &str) -> Result<[u8; 32], EvidenceUploadStoreError> {
    if !(32..=256).contains(&token.len()) || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    }
    let mut hasher = Sha256::new();
    hasher.update(CAPABILITY_HASH_DOMAIN);
    hasher.update(token.as_bytes());
    Ok(hasher.finalize().into())
}

/// Manifest descriptor fields that must match one authoritative parent row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExactEvidenceDescriptor {
    evidence_id: Uuid,
    site_id: Uuid,
    kind: EvidenceKind,
    mime_type: String,
    byte_size: u64,
    sha256: [u8; 32],
    created_at: DateTime<Utc>,
    encrypted: bool,
    key_reference: Option<Vec<u8>>,
    retention_class: RetentionClass,
    privacy_class: PrivacyClass,
    source_actor_id: Uuid,
}

impl ExactEvidenceDescriptor {
    /// Validates shape only; the store separately requires an exact parent.
    ///
    /// # Errors
    ///
    /// Rejects invalid identities, classifications, MIME, or key coherence.
    #[allow(
        clippy::too_many_arguments,
        reason = "the canonical Evidence descriptor has fixed fields"
    )]
    pub fn try_new(
        evidence_id: Uuid,
        site_id: Uuid,
        kind: EvidenceKind,
        mime_type: &str,
        byte_size: u64,
        sha256: [u8; 32],
        created_at: DateTime<Utc>,
        encrypted: bool,
        key_reference: Option<Vec<u8>>,
        retention_class: RetentionClass,
        privacy_class: PrivacyClass,
        source_actor_id: Uuid,
    ) -> Result<Self, EvidenceUploadStoreError> {
        if !is_uuid_v7(evidence_id)
            || !is_uuid_v7(site_id)
            || !is_uuid_v7(source_actor_id)
            || matches!(kind, EvidenceKind::Unspecified)
            || matches!(retention_class, RetentionClass::Unspecified)
            || matches!(privacy_class, PrivacyClass::Unspecified)
            || mime_type.is_empty()
            || mime_type.len() > MAX_MIME_TYPE_BYTES
            || mime_type.trim() != mime_type
            || !mime_type.bytes().all(|byte| byte.is_ascii_graphic())
            || (!encrypted && key_reference.is_some())
            || (encrypted && key_reference.as_ref().is_none_or(Vec::is_empty))
        {
            return Err(EvidenceUploadStoreError::InvalidRequest);
        }
        let created_at = DateTime::from_timestamp(
            created_at.timestamp(),
            created_at.timestamp_subsec_micros() * 1_000,
        )
        .ok_or(EvidenceUploadStoreError::InvalidRequest)?;
        Ok(Self {
            evidence_id,
            site_id,
            kind,
            mime_type: mime_type.to_owned(),
            byte_size,
            sha256,
            created_at,
            encrypted,
            key_reference,
            retention_class,
            privacy_class,
            source_actor_id,
        })
    }

    #[must_use]
    pub const fn evidence_id(&self) -> Uuid {
        self.evidence_id
    }

    #[must_use]
    pub const fn site_id(&self) -> Uuid {
        self.site_id
    }

    #[must_use]
    pub const fn kind(&self) -> EvidenceKind {
        self.kind
    }

    #[must_use]
    pub fn mime_type(&self) -> &str {
        &self.mime_type
    }

    #[must_use]
    pub const fn byte_size(&self) -> u64 {
        self.byte_size
    }

    #[must_use]
    pub const fn sha256(&self) -> [u8; 32] {
        self.sha256
    }

    #[must_use]
    pub const fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    #[must_use]
    pub const fn encrypted(&self) -> bool {
        self.encrypted
    }

    #[must_use]
    pub fn key_reference(&self) -> Option<&[u8]> {
        self.key_reference.as_deref()
    }

    #[must_use]
    pub const fn retention_class(&self) -> RetentionClass {
        self.retention_class
    }

    #[must_use]
    pub const fn privacy_class(&self) -> PrivacyClass {
        self.privacy_class
    }

    #[must_use]
    pub const fn source_actor_id(&self) -> Uuid {
        self.source_actor_id
    }
}

/// Exact ticket issuance facts supplied by the future gRPC adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceTicketIssue {
    pub message_id: Vec<u8>,
    pub operation_digest: [u8; 32],
    pub descriptor: ExactEvidenceDescriptor,
    pub token_sha256: [u8; 32],
    pub placement: LocalLocator,
    /// Exact `PostgreSQL` microseconds; submicrosecond and leap-second values are rejected.
    pub expires_at: DateTime<Utc>,
}

/// Durable ticket returned after commit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvidenceUploadTicket {
    pub application: OperationApplication,
    pub ticket_id: Uuid,
    pub evidence_id: Uuid,
    pub evidence_sha256: [u8; 32],
    pub maximum_bytes: u64,
    pub placement: LocalLocator,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Exact unexpired ticket facts needed by the future streaming HTTP adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorizedEvidenceUpload {
    pub ticket_id: Uuid,
    pub descriptor: ExactEvidenceDescriptor,
    pub evidence_id: Uuid,
    pub evidence_sha256: [u8; 32],
    pub maximum_bytes: u64,
    pub placement: LocalLocator,
    pub expires_at: DateTime<Utc>,
}

/// Lowercase SHA-256 object version returned by the local PUT endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceObjectVersion(String);

impl EvidenceObjectVersion {
    /// Parses exactly 64 lowercase hexadecimal octets.
    ///
    /// # Errors
    ///
    /// Rejects any other representation, including uppercase hex.
    pub fn try_new(value: &str) -> Result<Self, EvidenceUploadStoreError> {
        if value.len() != 64
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(EvidenceUploadStoreError::InvalidRequest);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Exact upload fact emitted only after the HTTP adapter verifies durable bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedEvidenceUpload {
    pub ticket_id: Uuid,
    pub token_sha256: [u8; 32],
    pub evidence_id: Uuid,
    pub evidence_sha256: [u8; 32],
    pub uploaded_bytes: u64,
    pub object_version: EvidenceObjectVersion,
}

/// Durable upload observation returned after commit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredVerifiedEvidenceUpload {
    pub application: OperationApplication,
    pub ticket_id: Uuid,
    pub evidence_id: Uuid,
    pub evidence_sha256: [u8; 32],
    pub uploaded_bytes: u64,
    pub object_version: EvidenceObjectVersion,
    pub verified_at: DateTime<Utc>,
}

/// Exact completion facts supplied by the future gRPC adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceUploadCompletion {
    pub message_id: Vec<u8>,
    pub operation_digest: [u8; 32],
    pub ticket_id: Uuid,
    pub evidence_id: Uuid,
    pub evidence_sha256: [u8; 32],
    pub uploaded_bytes: u64,
    pub object_version: EvidenceObjectVersion,
}

/// Unsigned local-only receipt for one exact verified upload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalEvidenceDurabilityReceipt {
    pub application: OperationApplication,
    pub receipt_id: Uuid,
    pub operation_id: Uuid,
    pub ticket_id: Uuid,
    pub evidence_id: Uuid,
    pub object_digest: [u8; 32],
    pub durable_bytes: u64,
    pub session_id: Uuid,
    pub persisted_at: DateTime<Utc>,
    pub authority: &'static str,
    pub signature: Vec<u8>,
}

/// `PostgreSQL` Adapter for the local Evidence upload lifecycle Interface.
pub struct PostgresEvidenceUploadStore {
    client: Client,
    scope: LocalSyncScope,
    context: SiteEventContext,
}

impl PostgresEvidenceUploadStore {
    /// Opens only the explicit local, no-TLS candidate.
    ///
    /// # Errors
    ///
    /// Rejects invalid Scope, non-local endpoints, and connection failures.
    pub async fn open_local_candidate(
        database_url: &str,
        scope: LocalSyncScope,
    ) -> Result<Self, EvidenceUploadStoreError> {
        let context = SiteEventContext::new(
            scope.trusted().tenant_id(),
            scope.trusted().site_id(),
            scope.actor_id(),
            scope.purpose(),
        )
        .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
        let config =
            local_database_config(database_url).map_err(|_| EvidenceUploadStoreError::Database)?;
        let (client, connection) = config
            .connect(NoTls)
            .await
            .map_err(|_| EvidenceUploadStoreError::Database)?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Self {
            client,
            scope,
            context,
        })
    }

    /// Persists one exact ticket or returns its exact durable replay.
    ///
    /// # Errors
    ///
    /// Rejects stale sessions, absent/mismatched parents, invalid requests,
    /// and identity reuse with changed facts.
    pub async fn issue_ticket(
        &mut self,
        lease: SessionLease,
        issue: &EvidenceTicketIssue,
    ) -> Result<StoredEvidenceUploadTicket, EvidenceUploadStoreError> {
        validate_issue(&self.scope, issue)?;
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| EvidenceUploadStoreError::Database)?;
        require_current_lease(&transaction, &self.scope, lease).await?;

        if let Some(row) =
            load_ticket_by_message(&transaction, &self.scope, &issue.message_id).await?
        {
            let stored = ticket_from_row(&row, OperationApplication::Replayed)?;
            if !ticket_matches_issue(&row, issue)? {
                return Err(EvidenceUploadStoreError::IdempotencyConflict);
            }
            transaction.commit().await.map_err(map_db_error)?;
            return Ok(stored);
        }

        require_exact_parent(&transaction, &self.scope, &issue.descriptor).await?;
        require_current_scope_evidence_event(&transaction, &self.scope, &issue.descriptor).await?;
        let row = transaction
            .query_one(
                "INSERT INTO engram.hub_evidence_upload_tickets (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    manifest_message_id, manifest_operation_digest,
                    evidence_id, evidence_kind, mime_type, evidence_byte_size,
                    evidence_sha256, source_created_at, encrypted, key_reference,
                    retention_class, privacy_class, source_actor_id,
                    ticket_token_sha256, local_root_id, relative_path, expires_at,
                    applied_session_id, applied_session_epoch, purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5, $6,
                    $7, $8::text::engram.evidence_kind, $9, $10::text::numeric,
                    $11, $12, $13, $14,
                    $15::text::engram.retention_class,
                    $16::text::engram.privacy_class, $17,
                    $18, $19, $20, $21, $22, $23::text::numeric,
                    ARRAY[$24::text]::text[]
                 )
                 RETURNING ticket_id, evidence_id, evidence_sha256,
                           evidence_byte_size::text, local_root_id, relative_path,
                           issued_at, expires_at",
                &[
                    &self.scope.trusted().tenant_id(),
                    &self.scope.trusted().site_id(),
                    &self.scope.trusted().robot_id(),
                    &self.scope.trusted().robot_boot_id(),
                    &issue.message_id,
                    &issue.operation_digest.as_slice(),
                    &issue.descriptor.evidence_id,
                    &evidence_kind(issue.descriptor.kind),
                    &issue.descriptor.mime_type,
                    &issue.descriptor.byte_size.to_string(),
                    &issue.descriptor.sha256.as_slice(),
                    &issue.descriptor.created_at,
                    &issue.descriptor.encrypted,
                    &issue.descriptor.key_reference,
                    &retention_class(issue.descriptor.retention_class),
                    &privacy_class(issue.descriptor.privacy_class),
                    &issue.descriptor.source_actor_id,
                    &issue.token_sha256.as_slice(),
                    &issue.placement.root_id(),
                    &issue.placement.relative_path(),
                    &issue.expires_at,
                    &lease.session_id,
                    &lease.session_epoch.to_string(),
                    &self.scope.purpose(),
                ],
            )
            .await
            .map_err(map_db_error)?;
        let ticket = ticket_from_row(&row, OperationApplication::Applied)?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(ticket)
    }

    /// Loads one exact, unexpired ticket by ID and capability digest.
    ///
    /// # Errors
    ///
    /// Returns a stable unavailable or expired result without disclosing which
    /// identifier or digest failed.
    pub async fn authorize_upload(
        &mut self,
        ticket_id: Uuid,
        token_sha256: [u8; 32],
    ) -> Result<AuthorizedEvidenceUpload, EvidenceUploadStoreError> {
        if !is_uuid_v7(ticket_id) {
            return Err(EvidenceUploadStoreError::TicketUnavailable);
        }
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| EvidenceUploadStoreError::Database)?;
        let row = transaction
            .query_opt(
                "SELECT ticket_id, evidence_id, evidence_sha256,
                        evidence_byte_size::text, local_root_id, relative_path,
                        expires_at, expires_at > clock_timestamp(),
                        evidence_kind::text, mime_type, source_created_at,
                        encrypted, key_reference, retention_class::text,
                        privacy_class::text, source_actor_id, site_id
                 FROM engram.hub_evidence_upload_tickets
                 WHERE tenant_id = $1 AND site_id = $2
                   AND robot_id = $3 AND robot_boot_id = $4
                   AND ticket_id = $5 AND ticket_token_sha256 = $6",
                &[
                    &self.scope.trusted().tenant_id(),
                    &self.scope.trusted().site_id(),
                    &self.scope.trusted().robot_id(),
                    &self.scope.trusted().robot_boot_id(),
                    &ticket_id,
                    &token_sha256.as_slice(),
                ],
            )
            .await
            .map_err(map_db_error)?
            .ok_or(EvidenceUploadStoreError::TicketUnavailable)?;
        if !row.get::<_, bool>(7) {
            return Err(EvidenceUploadStoreError::TicketExpired);
        }
        let authorized = authorized_from_row(&row)?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(authorized)
    }

    /// Persists one exact verified upload observation or returns its replay.
    ///
    /// # Errors
    ///
    /// Rejects unavailable/expired tickets, mismatched verified facts, and a
    /// ticket reused for a different object version.
    pub async fn record_verified_upload(
        &mut self,
        upload: &VerifiedEvidenceUpload,
    ) -> Result<StoredVerifiedEvidenceUpload, EvidenceUploadStoreError> {
        validate_verified_upload(upload)?;
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| EvidenceUploadStoreError::Database)?;
        let ticket = load_ticket_by_capability(
            &transaction,
            &self.scope,
            upload.ticket_id,
            upload.token_sha256,
        )
        .await?
        .ok_or(EvidenceUploadStoreError::TicketUnavailable)?;

        if let Some(row) =
            load_upload_observation(&transaction, &self.scope, upload.ticket_id).await?
        {
            if !observation_matches_upload(&row, upload)? {
                return Err(EvidenceUploadStoreError::IdempotencyConflict);
            }
            let stored = observation_from_row(&row, OperationApplication::Replayed)?;
            transaction.commit().await.map_err(map_db_error)?;
            return Ok(stored);
        }
        if !ticket.get::<_, bool>(4) {
            return Err(EvidenceUploadStoreError::TicketExpired);
        }
        if ticket.get::<_, Uuid>(0) != upload.evidence_id
            || exact_digest(&ticket, 1)? != upload.evidence_sha256
            || parse_u64(&ticket, 2)? != upload.uploaded_bytes
            || object_version_digest(&upload.object_version)? != upload.evidence_sha256
        {
            return Err(EvidenceUploadStoreError::InvalidRequest);
        }

        let row = transaction
            .query_opt(
                "INSERT INTO engram.hub_evidence_upload_observations (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    ticket_id, evidence_id, evidence_sha256,
                    uploaded_bytes, object_version, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8::text::numeric, $9,
                           ARRAY[$10::text]::text[])
                 ON CONFLICT DO NOTHING
                 RETURNING ticket_id, evidence_id, evidence_sha256,
                           uploaded_bytes::text, object_version, verified_at",
                &[
                    &self.scope.trusted().tenant_id(),
                    &self.scope.trusted().site_id(),
                    &self.scope.trusted().robot_id(),
                    &self.scope.trusted().robot_boot_id(),
                    &upload.ticket_id,
                    &upload.evidence_id,
                    &upload.evidence_sha256.as_slice(),
                    &upload.uploaded_bytes.to_string(),
                    &upload.object_version.as_str(),
                    &self.scope.purpose(),
                ],
            )
            .await
            .map_err(map_db_error)?;
        let stored = if let Some(row) = row {
            observation_from_row(&row, OperationApplication::Applied)?
        } else {
            let row = load_upload_observation(&transaction, &self.scope, upload.ticket_id)
                .await?
                .ok_or(EvidenceUploadStoreError::InvalidStoredState)?;
            if !observation_matches_upload(&row, upload)? {
                return Err(EvidenceUploadStoreError::IdempotencyConflict);
            }
            observation_from_row(&row, OperationApplication::Replayed)?
        };
        transaction.commit().await.map_err(map_db_error)?;
        Ok(stored)
    }

    /// Persists an unsigned local receipt for one exact verified upload.
    ///
    /// # Errors
    ///
    /// Rejects stale sessions, completion before upload verification, and any
    /// message/ticket reuse with changed facts.
    pub async fn acknowledge_durable(
        &mut self,
        lease: SessionLease,
        completion: &EvidenceUploadCompletion,
    ) -> Result<LocalEvidenceDurabilityReceipt, EvidenceUploadStoreError> {
        validate_completion(completion)?;
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| EvidenceUploadStoreError::Database)?;
        require_current_lease(&transaction, &self.scope, lease).await?;

        if let Some(row) =
            load_receipt_by_message(&transaction, &self.scope, &completion.message_id).await?
        {
            if !receipt_matches_completion(&row, completion)? {
                return Err(EvidenceUploadStoreError::IdempotencyConflict);
            }
            let receipt = receipt_from_row(&row, OperationApplication::Replayed)?;
            transaction.commit().await.map_err(map_db_error)?;
            return Ok(receipt);
        }

        let observation = load_upload_observation(&transaction, &self.scope, completion.ticket_id)
            .await?
            .ok_or(EvidenceUploadStoreError::UploadNotVerified)?;
        if !observation_matches_completion(&observation, completion)? {
            return Err(EvidenceUploadStoreError::IdempotencyConflict);
        }

        let row = transaction
            .query_one(
                "INSERT INTO engram.hub_evidence_durability_receipts (
                    tenant_id, site_id, robot_id, robot_boot_id,
                    completion_message_id, completion_operation_digest,
                    ticket_id, evidence_id, object_digest, durable_bytes,
                    verified_object_version, applied_session_id,
                    applied_session_epoch, purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5, $6, $7, $8, $9,
                    $10::text::numeric, $11, $12, $13::text::numeric,
                    ARRAY[$14::text]::text[]
                 )
                 RETURNING receipt_id, ticket_id, evidence_id, object_digest,
                           durable_bytes::text, applied_session_id, persisted_at,
                           receipt_authority, signature,
                           completion_operation_digest, verified_object_version",
                &[
                    &self.scope.trusted().tenant_id(),
                    &self.scope.trusted().site_id(),
                    &self.scope.trusted().robot_id(),
                    &self.scope.trusted().robot_boot_id(),
                    &completion.message_id,
                    &completion.operation_digest.as_slice(),
                    &completion.ticket_id,
                    &completion.evidence_id,
                    &completion.evidence_sha256.as_slice(),
                    &completion.uploaded_bytes.to_string(),
                    &completion.object_version.as_str(),
                    &lease.session_id,
                    &lease.session_epoch.to_string(),
                    &self.scope.purpose(),
                ],
            )
            .await
            .map_err(map_db_error)?;
        let receipt = receipt_from_row(&row, OperationApplication::Applied)?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(receipt)
    }

    /// Returns an exact local durability receipt for manifest recovery.
    ///
    /// # Errors
    ///
    /// Rejects a mismatched/hidden parent or corrupt durable receipt.
    pub async fn already_durable(
        &mut self,
        descriptor: &ExactEvidenceDescriptor,
    ) -> Result<Option<LocalEvidenceDurabilityReceipt>, EvidenceUploadStoreError> {
        if descriptor.site_id != self.scope.trusted().site_id() {
            return Err(EvidenceUploadStoreError::InvalidRequest);
        }
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(|_| EvidenceUploadStoreError::Database)?;
        require_exact_parent(&transaction, &self.scope, descriptor).await?;
        let row = transaction
            .query_opt(
                "SELECT receipt.receipt_id, receipt.ticket_id,
                        receipt.evidence_id, receipt.object_digest,
                        receipt.durable_bytes::text, receipt.applied_session_id,
                        receipt.persisted_at, receipt.receipt_authority,
                        receipt.signature, receipt.completion_operation_digest,
                        receipt.verified_object_version
                 FROM engram.hub_evidence_durability_receipts AS receipt
                 JOIN engram.hub_evidence_upload_tickets AS ticket
                   ON ticket.tenant_id = receipt.tenant_id
                  AND ticket.site_id = receipt.site_id
                  AND ticket.robot_id = receipt.robot_id
                  AND ticket.robot_boot_id = receipt.robot_boot_id
                  AND ticket.ticket_id = receipt.ticket_id
                 WHERE receipt.tenant_id = $1 AND receipt.site_id = $2
                   AND receipt.robot_id = $3 AND receipt.robot_boot_id = $4
                   AND receipt.evidence_id = $5 AND receipt.object_digest = $6
                   AND receipt.durable_bytes = $7::text::numeric
                   AND ticket.evidence_kind = $8::text::engram.evidence_kind
                   AND ticket.mime_type = $9
                   AND ticket.source_created_at = $10
                   AND ticket.encrypted = $11
                   AND ticket.key_reference IS NOT DISTINCT FROM $12
                   AND ticket.retention_class = $13::text::engram.retention_class
                   AND ticket.privacy_class = $14::text::engram.privacy_class
                   AND ticket.source_actor_id = $15",
                &[
                    &self.scope.trusted().tenant_id(),
                    &self.scope.trusted().site_id(),
                    &self.scope.trusted().robot_id(),
                    &self.scope.trusted().robot_boot_id(),
                    &descriptor.evidence_id,
                    &descriptor.sha256.as_slice(),
                    &descriptor.byte_size.to_string(),
                    &evidence_kind(descriptor.kind),
                    &descriptor.mime_type,
                    &descriptor.created_at,
                    &descriptor.encrypted,
                    &descriptor.key_reference,
                    &retention_class(descriptor.retention_class),
                    &privacy_class(descriptor.privacy_class),
                    &descriptor.source_actor_id,
                ],
            )
            .await
            .map_err(map_db_error)?;
        let receipt = row
            .as_ref()
            .map(|row| receipt_from_row(row, OperationApplication::Replayed))
            .transpose()?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(receipt)
    }
}

fn validate_issue(
    scope: &LocalSyncScope,
    issue: &EvidenceTicketIssue,
) -> Result<(), EvidenceUploadStoreError> {
    let expiry_nanos = issue.expires_at.timestamp_subsec_nanos();
    if issue.descriptor.site_id != scope.trusted().site_id()
        || issue.message_id.is_empty()
        || issue.message_id.len() > MAX_MESSAGE_ID_BYTES
        || expiry_nanos >= 1_000_000_000
        || !expiry_nanos.is_multiple_of(1_000)
    {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    }
    Ok(())
}

fn validate_verified_upload(
    upload: &VerifiedEvidenceUpload,
) -> Result<(), EvidenceUploadStoreError> {
    if !is_uuid_v7(upload.ticket_id)
        || !is_uuid_v7(upload.evidence_id)
        || object_version_digest(&upload.object_version)? != upload.evidence_sha256
    {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    }
    Ok(())
}

fn validate_completion(
    completion: &EvidenceUploadCompletion,
) -> Result<(), EvidenceUploadStoreError> {
    if completion.message_id.is_empty()
        || completion.message_id.len() > MAX_MESSAGE_ID_BYTES
        || !is_uuid_v7(completion.ticket_id)
        || !is_uuid_v7(completion.evidence_id)
        || object_version_digest(&completion.object_version)? != completion.evidence_sha256
    {
        return Err(EvidenceUploadStoreError::InvalidRequest);
    }
    Ok(())
}

async fn require_current_lease(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    lease: SessionLease,
) -> Result<(), EvidenceUploadStoreError> {
    let row = transaction
        .query_opt(
            "SELECT active_session_id, active_session_epoch::text
             FROM engram.hub_sync_heads
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
             FOR UPDATE",
            &[
                &scope.trusted().tenant_id(),
                &scope.trusted().site_id(),
                &scope.trusted().robot_id(),
                &scope.trusted().robot_boot_id(),
            ],
        )
        .await
        .map_err(map_db_error)?
        .ok_or(EvidenceUploadStoreError::SessionNotCurrent)?;
    let session_id = row.get::<_, Uuid>(0);
    let session_epoch = parse_u64(&row, 1)?;
    if lease.session_id == session_id && lease.session_epoch == session_epoch {
        Ok(())
    } else if lease.session_epoch < session_epoch {
        Err(EvidenceUploadStoreError::SessionSuperseded)
    } else {
        Err(EvidenceUploadStoreError::SessionNotCurrent)
    }
}

async fn require_exact_parent(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    descriptor: &ExactEvidenceDescriptor,
) -> Result<(), EvidenceUploadStoreError> {
    let exists = transaction
        .query_opt(
            "SELECT 1
             FROM engram.evidence_objects
             WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3
               AND kind = $4::text::engram.evidence_kind
               AND mime_type = $5 AND byte_size = $6::text::numeric
               AND sha256 = $7 AND created_at = $8 AND encrypted = $9
               AND key_reference IS NOT DISTINCT FROM $10
               AND retention_class = $11::text::engram.retention_class
               AND privacy_class = $12::text::engram.privacy_class
               AND source_actor_id = $13",
            &[
                &scope.trusted().tenant_id(),
                &scope.trusted().site_id(),
                &descriptor.evidence_id,
                &evidence_kind(descriptor.kind),
                &descriptor.mime_type,
                &descriptor.byte_size.to_string(),
                &descriptor.sha256.as_slice(),
                &descriptor.created_at,
                &descriptor.encrypted,
                &descriptor.key_reference,
                &retention_class(descriptor.retention_class),
                &privacy_class(descriptor.privacy_class),
                &descriptor.source_actor_id,
            ],
        )
        .await
        .map_err(map_db_error)?
        .is_some();
    if exists {
        Ok(())
    } else {
        Err(EvidenceUploadStoreError::ParentUnavailable)
    }
}

async fn require_current_scope_evidence_event(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    descriptor: &ExactEvidenceDescriptor,
) -> Result<(), EvidenceUploadStoreError> {
    let candidate_limit = i64::try_from(MAX_EVIDENCE_EVENT_PROVENANCE_CANDIDATES + 1)
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    let rows = transaction
        .query(
            "SELECT event.event_id, admission.protobuf
             FROM engram.events AS event
             JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = event.tenant_id
              AND admission.site_id = event.site_id
              AND admission.event_id = event.event_id
             WHERE event.tenant_id = $1 AND event.site_id = $2
               AND event.robot_id = $3 AND event.robot_boot_id = $4
               AND event.event_type = $5 AND event.schema_version = $6
               AND admission.payload_type_url = $7
               AND position($8::bytea in admission.protobuf) > 0
             ORDER BY event.event_id
             LIMIT $9",
            &[
                &scope.trusted().tenant_id(),
                &scope.trusted().site_id(),
                &scope.trusted().robot_id(),
                &scope.trusted().robot_boot_id(),
                &EVIDENCE_OBJECT_EVENT_TYPE,
                &EVIDENCE_OBJECT_SCHEMA_VERSION,
                &EVIDENCE_OBJECT_TYPE_URL,
                &descriptor.evidence_id.as_bytes().as_slice(),
                &candidate_limit,
            ],
        )
        .await
        .map_err(map_db_error)?;
    if rows.len() > MAX_EVIDENCE_EVENT_PROVENANCE_CANDIDATES {
        return Err(EvidenceUploadStoreError::InvalidStoredState);
    }

    let mut exact_matches = 0_usize;
    for row in rows {
        let event_id = row.get::<_, Uuid>(0);
        let exact_wire = row.get::<_, Vec<u8>>(1);
        let event = EventEnvelope::decode(exact_wire.as_slice())
            .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
        if event.event_id.as_slice() != event_id.as_bytes()
            || event.tenant_id.as_slice() != scope.trusted().tenant_id().as_bytes()
            || event.site_id.as_slice() != scope.trusted().site_id().as_bytes()
            || event.source_actor_id.as_slice() != descriptor.source_actor_id.as_bytes()
            || event.robot_id.as_slice() != scope.trusted().robot_id().as_bytes()
            || event.robot_boot_id.as_slice() != scope.trusted().robot_boot_id().as_bytes()
            || event.event_type != EVIDENCE_OBJECT_EVENT_TYPE
            || event.schema_version != EVIDENCE_OBJECT_SCHEMA_VERSION
            || event.privacy_class != descriptor.privacy_class as i32
            || event.retention_class != descriptor.retention_class as i32
        {
            return Err(EvidenceUploadStoreError::InvalidStoredState);
        }
        let payload = event
            .payload
            .ok_or(EvidenceUploadStoreError::InvalidStoredState)?;
        if payload.type_url != EVIDENCE_OBJECT_TYPE_URL {
            return Err(EvidenceUploadStoreError::InvalidStoredState);
        }
        let evidence = EvidenceObject::decode(payload.value.as_slice())
            .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
        let event_descriptor = exact_descriptor_from_evidence(evidence)?;
        if event_descriptor.evidence_id == descriptor.evidence_id && event_descriptor != *descriptor
        {
            return Err(EvidenceUploadStoreError::InvalidStoredState);
        }
        if event_descriptor == *descriptor {
            exact_matches += 1;
        }
    }

    match exact_matches {
        1 => Ok(()),
        0 => Err(EvidenceUploadStoreError::ParentUnavailable),
        _ => Err(EvidenceUploadStoreError::InvalidStoredState),
    }
}

fn exact_descriptor_from_evidence(
    evidence: EvidenceObject,
) -> Result<ExactEvidenceDescriptor, EvidenceUploadStoreError> {
    let evidence_id = Uuid::from_slice(&evidence.evidence_id)
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    let site_id = Uuid::from_slice(&evidence.site_id)
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    let source_actor_id = Uuid::from_slice(&evidence.source_actor_id)
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    let kind = EvidenceKind::try_from(evidence.kind)
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    let sha256 = evidence
        .sha256
        .as_slice()
        .try_into()
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    let created_at = evidence
        .created_at
        .ok_or(EvidenceUploadStoreError::InvalidStoredState)
        .and_then(|timestamp| {
            let nanos = u32::try_from(timestamp.nanos)
                .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
            DateTime::from_timestamp(timestamp.seconds, nanos)
                .ok_or(EvidenceUploadStoreError::InvalidStoredState)
        })?;
    let key_reference = match (evidence.encrypted, evidence.key_reference.is_empty()) {
        (false, true) => None,
        (true, false) => Some(evidence.key_reference),
        _ => return Err(EvidenceUploadStoreError::InvalidStoredState),
    };
    let retention_class = RetentionClass::try_from(evidence.retention_class)
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    let privacy_class = PrivacyClass::try_from(evidence.privacy_class)
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;

    ExactEvidenceDescriptor::try_new(
        evidence_id,
        site_id,
        kind,
        &evidence.mime_type,
        evidence.byte_size,
        sha256,
        created_at,
        evidence.encrypted,
        key_reference,
        retention_class,
        privacy_class,
        source_actor_id,
    )
    .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)
}

async fn load_ticket_by_message(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    message_id: &[u8],
) -> Result<Option<Row>, EvidenceUploadStoreError> {
    transaction
        .query_opt(
            "SELECT ticket_id, evidence_id, evidence_sha256,
                    evidence_byte_size::text, local_root_id, relative_path,
                    issued_at, expires_at, manifest_operation_digest,
                    evidence_kind::text, mime_type, source_created_at,
                    encrypted, key_reference, retention_class::text,
                    privacy_class::text, source_actor_id, ticket_token_sha256
             FROM engram.hub_evidence_upload_tickets
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND manifest_message_id = $5",
            &[
                &scope.trusted().tenant_id(),
                &scope.trusted().site_id(),
                &scope.trusted().robot_id(),
                &scope.trusted().robot_boot_id(),
                &message_id,
            ],
        )
        .await
        .map_err(map_db_error)
}

async fn load_ticket_by_capability(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    ticket_id: Uuid,
    token_sha256: [u8; 32],
) -> Result<Option<Row>, EvidenceUploadStoreError> {
    transaction
        .query_opt(
            "SELECT evidence_id, evidence_sha256, evidence_byte_size::text,
                    expires_at, expires_at > clock_timestamp()
             FROM engram.hub_evidence_upload_tickets
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND ticket_id = $5 AND ticket_token_sha256 = $6",
            &[
                &scope.trusted().tenant_id(),
                &scope.trusted().site_id(),
                &scope.trusted().robot_id(),
                &scope.trusted().robot_boot_id(),
                &ticket_id,
                &token_sha256.as_slice(),
            ],
        )
        .await
        .map_err(map_db_error)
}

async fn load_upload_observation(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    ticket_id: Uuid,
) -> Result<Option<Row>, EvidenceUploadStoreError> {
    transaction
        .query_opt(
            "SELECT ticket_id, evidence_id, evidence_sha256,
                    uploaded_bytes::text, object_version, verified_at
             FROM engram.hub_evidence_upload_observations
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4 AND ticket_id = $5",
            &[
                &scope.trusted().tenant_id(),
                &scope.trusted().site_id(),
                &scope.trusted().robot_id(),
                &scope.trusted().robot_boot_id(),
                &ticket_id,
            ],
        )
        .await
        .map_err(map_db_error)
}

async fn load_receipt_by_message(
    transaction: &Transaction<'_>,
    scope: &LocalSyncScope,
    message_id: &[u8],
) -> Result<Option<Row>, EvidenceUploadStoreError> {
    transaction
        .query_opt(
            "SELECT receipt_id, ticket_id, evidence_id, object_digest,
                    durable_bytes::text, applied_session_id, persisted_at,
                    receipt_authority, signature, completion_operation_digest,
                    verified_object_version
             FROM engram.hub_evidence_durability_receipts
             WHERE tenant_id = $1 AND site_id = $2
               AND robot_id = $3 AND robot_boot_id = $4
               AND completion_message_id = $5",
            &[
                &scope.trusted().tenant_id(),
                &scope.trusted().site_id(),
                &scope.trusted().robot_id(),
                &scope.trusted().robot_boot_id(),
                &message_id,
            ],
        )
        .await
        .map_err(map_db_error)
}

fn ticket_matches_issue(
    row: &Row,
    issue: &EvidenceTicketIssue,
) -> Result<bool, EvidenceUploadStoreError> {
    Ok(exact_digest(row, 8)? == issue.operation_digest
        && row.get::<_, Uuid>(1) == issue.descriptor.evidence_id
        && exact_digest(row, 2)? == issue.descriptor.sha256
        && parse_u64(row, 3)? == issue.descriptor.byte_size
        && row.get::<_, String>(4) == issue.placement.root_id()
        && row.get::<_, String>(5) == issue.placement.relative_path()
        && row.get::<_, DateTime<Utc>>(7) == issue.expires_at
        && row.get::<_, String>(9) == evidence_kind(issue.descriptor.kind)
        && row.get::<_, String>(10) == issue.descriptor.mime_type
        && row.get::<_, DateTime<Utc>>(11) == issue.descriptor.created_at
        && row.get::<_, bool>(12) == issue.descriptor.encrypted
        && row.get::<_, Option<Vec<u8>>>(13) == issue.descriptor.key_reference
        && row.get::<_, String>(14) == retention_class(issue.descriptor.retention_class)
        && row.get::<_, String>(15) == privacy_class(issue.descriptor.privacy_class)
        && row.get::<_, Uuid>(16) == issue.descriptor.source_actor_id
        && exact_digest(row, 17)? == issue.token_sha256)
}

fn observation_matches_upload(
    row: &Row,
    upload: &VerifiedEvidenceUpload,
) -> Result<bool, EvidenceUploadStoreError> {
    Ok(row.get::<_, Uuid>(0) == upload.ticket_id
        && row.get::<_, Uuid>(1) == upload.evidence_id
        && exact_digest(row, 2)? == upload.evidence_sha256
        && parse_u64(row, 3)? == upload.uploaded_bytes
        && row.get::<_, String>(4) == upload.object_version.as_str())
}

fn observation_matches_completion(
    row: &Row,
    completion: &EvidenceUploadCompletion,
) -> Result<bool, EvidenceUploadStoreError> {
    Ok(row.get::<_, Uuid>(0) == completion.ticket_id
        && row.get::<_, Uuid>(1) == completion.evidence_id
        && exact_digest(row, 2)? == completion.evidence_sha256
        && parse_u64(row, 3)? == completion.uploaded_bytes
        && row.get::<_, String>(4) == completion.object_version.as_str())
}

fn receipt_matches_completion(
    row: &Row,
    completion: &EvidenceUploadCompletion,
) -> Result<bool, EvidenceUploadStoreError> {
    Ok(row.get::<_, Uuid>(1) == completion.ticket_id
        && row.get::<_, Uuid>(2) == completion.evidence_id
        && exact_digest(row, 3)? == completion.evidence_sha256
        && parse_u64(row, 4)? == completion.uploaded_bytes
        && exact_digest(row, 9)? == completion.operation_digest
        && row.get::<_, String>(10) == completion.object_version.as_str())
}

fn ticket_from_row(
    row: &Row,
    application: OperationApplication,
) -> Result<StoredEvidenceUploadTicket, EvidenceUploadStoreError> {
    Ok(StoredEvidenceUploadTicket {
        application,
        ticket_id: row.get(0),
        evidence_id: row.get(1),
        evidence_sha256: exact_digest(row, 2)?,
        maximum_bytes: parse_u64(row, 3)?,
        placement: LocalLocator::new(&row.get::<_, String>(4), &row.get::<_, String>(5))
            .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?,
        issued_at: row.get(6),
        expires_at: row.get(7),
    })
}

fn authorized_from_row(row: &Row) -> Result<AuthorizedEvidenceUpload, EvidenceUploadStoreError> {
    let evidence_id = row.get(1);
    let evidence_sha256 = exact_digest(row, 2)?;
    let maximum_bytes = parse_u64(row, 3)?;
    let descriptor = ExactEvidenceDescriptor::try_new(
        evidence_id,
        row.get(16),
        parse_evidence_kind(&row.get::<_, String>(8))?,
        &row.get::<_, String>(9),
        maximum_bytes,
        evidence_sha256,
        row.get(10),
        row.get(11),
        row.get(12),
        parse_retention_class(&row.get::<_, String>(13))?,
        parse_privacy_class(&row.get::<_, String>(14))?,
        row.get(15),
    )
    .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?;
    Ok(AuthorizedEvidenceUpload {
        ticket_id: row.get(0),
        descriptor,
        evidence_id,
        evidence_sha256,
        maximum_bytes,
        placement: LocalLocator::new(&row.get::<_, String>(4), &row.get::<_, String>(5))
            .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?,
        expires_at: row.get(6),
    })
}

fn observation_from_row(
    row: &Row,
    application: OperationApplication,
) -> Result<StoredVerifiedEvidenceUpload, EvidenceUploadStoreError> {
    Ok(StoredVerifiedEvidenceUpload {
        application,
        ticket_id: row.get(0),
        evidence_id: row.get(1),
        evidence_sha256: exact_digest(row, 2)?,
        uploaded_bytes: parse_u64(row, 3)?,
        object_version: EvidenceObjectVersion::try_new(&row.get::<_, String>(4))
            .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)?,
        verified_at: row.get(5),
    })
}

fn receipt_from_row(
    row: &Row,
    application: OperationApplication,
) -> Result<LocalEvidenceDurabilityReceipt, EvidenceUploadStoreError> {
    let authority = row.get::<_, String>(7);
    if authority != LOCAL_AUTHORITY {
        return Err(EvidenceUploadStoreError::InvalidStoredState);
    }
    let ticket_id = row.get(1);
    Ok(LocalEvidenceDurabilityReceipt {
        application,
        receipt_id: row.get(0),
        operation_id: ticket_id,
        ticket_id,
        evidence_id: row.get(2),
        object_digest: exact_digest(row, 3)?,
        durable_bytes: parse_u64(row, 4)?,
        session_id: row.get(5),
        persisted_at: row.get(6),
        authority: LOCAL_AUTHORITY,
        signature: row.get(8),
    })
}

fn evidence_kind(value: EvidenceKind) -> &'static str {
    match value {
        EvidenceKind::Mcap => "MCAP",
        EvidenceKind::Image => "IMAGE",
        EvidenceKind::VideoClip => "VIDEO_CLIP",
        EvidenceKind::AudioClip => "AUDIO_CLIP",
        EvidenceKind::Transcript => "TRANSCRIPT",
        EvidenceKind::PointCloud => "POINT_CLOUD",
        EvidenceKind::Telemetry => "TELEMETRY",
        EvidenceKind::Document => "DOCUMENT",
        EvidenceKind::ExternalRecord => "EXTERNAL_RECORD",
        EvidenceKind::ModelArtifact => "MODEL_ARTIFACT",
        EvidenceKind::HumanAttestation => "HUMAN_ATTESTATION",
        EvidenceKind::Unspecified => "UNSPECIFIED",
    }
}

fn retention_class(value: RetentionClass) -> &'static str {
    match value {
        RetentionClass::EphemeralRing => "EPHEMERAL_RING",
        RetentionClass::TaskWindow => "TASK_WINDOW",
        RetentionClass::Incident => "INCIDENT",
        RetentionClass::TrainingOptIn => "TRAINING_OPT_IN",
        RetentionClass::AuditRequired => "AUDIT_REQUIRED",
        RetentionClass::LegalHold => "LEGAL_HOLD",
        RetentionClass::DeleteOnCompletion => "DELETE_ON_COMPLETION",
        RetentionClass::Unspecified => "UNSPECIFIED",
    }
}

fn privacy_class(value: PrivacyClass) -> &'static str {
    match value {
        PrivacyClass::Public => "PUBLIC",
        PrivacyClass::SiteInternal => "SITE_INTERNAL",
        PrivacyClass::Personal => "PERSONAL",
        PrivacyClass::SensitivePersonal => "SENSITIVE_PERSONAL",
        PrivacyClass::RestrictedOperational => "RESTRICTED_OPERATIONAL",
        PrivacyClass::SafetyCritical => "SAFETY_CRITICAL",
        PrivacyClass::Unspecified => "UNSPECIFIED",
    }
}

fn parse_evidence_kind(value: &str) -> Result<EvidenceKind, EvidenceUploadStoreError> {
    Ok(match value {
        "MCAP" => EvidenceKind::Mcap,
        "IMAGE" => EvidenceKind::Image,
        "VIDEO_CLIP" => EvidenceKind::VideoClip,
        "AUDIO_CLIP" => EvidenceKind::AudioClip,
        "TRANSCRIPT" => EvidenceKind::Transcript,
        "POINT_CLOUD" => EvidenceKind::PointCloud,
        "TELEMETRY" => EvidenceKind::Telemetry,
        "DOCUMENT" => EvidenceKind::Document,
        "EXTERNAL_RECORD" => EvidenceKind::ExternalRecord,
        "MODEL_ARTIFACT" => EvidenceKind::ModelArtifact,
        "HUMAN_ATTESTATION" => EvidenceKind::HumanAttestation,
        _ => return Err(EvidenceUploadStoreError::InvalidStoredState),
    })
}

fn parse_retention_class(value: &str) -> Result<RetentionClass, EvidenceUploadStoreError> {
    Ok(match value {
        "EPHEMERAL_RING" => RetentionClass::EphemeralRing,
        "TASK_WINDOW" => RetentionClass::TaskWindow,
        "INCIDENT" => RetentionClass::Incident,
        "TRAINING_OPT_IN" => RetentionClass::TrainingOptIn,
        "AUDIT_REQUIRED" => RetentionClass::AuditRequired,
        "LEGAL_HOLD" => RetentionClass::LegalHold,
        "DELETE_ON_COMPLETION" => RetentionClass::DeleteOnCompletion,
        _ => return Err(EvidenceUploadStoreError::InvalidStoredState),
    })
}

fn parse_privacy_class(value: &str) -> Result<PrivacyClass, EvidenceUploadStoreError> {
    Ok(match value {
        "PUBLIC" => PrivacyClass::Public,
        "SITE_INTERNAL" => PrivacyClass::SiteInternal,
        "PERSONAL" => PrivacyClass::Personal,
        "SENSITIVE_PERSONAL" => PrivacyClass::SensitivePersonal,
        "RESTRICTED_OPERATIONAL" => PrivacyClass::RestrictedOperational,
        "SAFETY_CRITICAL" => PrivacyClass::SafetyCritical,
        _ => return Err(EvidenceUploadStoreError::InvalidStoredState),
    })
}

fn object_version_digest(
    version: &EvidenceObjectVersion,
) -> Result<[u8; 32], EvidenceUploadStoreError> {
    let mut digest = [0_u8; 32];
    for (index, output) in digest.iter_mut().enumerate() {
        let offset = index * 2;
        *output = u8::from_str_radix(&version.as_str()[offset..offset + 2], 16)
            .map_err(|_| EvidenceUploadStoreError::InvalidRequest)?;
    }
    Ok(digest)
}

fn exact_digest(row: &Row, index: usize) -> Result<[u8; 32], EvidenceUploadStoreError> {
    row.get::<_, Vec<u8>>(index)
        .try_into()
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)
}

fn parse_u64(row: &Row, index: usize) -> Result<u64, EvidenceUploadStoreError> {
    row.get::<_, String>(index)
        .parse()
        .map_err(|_| EvidenceUploadStoreError::InvalidStoredState)
}

fn is_uuid_v7(value: Uuid) -> bool {
    value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "tokio-postgres Result::map_err supplies the owned error"
)]
fn map_db_error(error: tokio_postgres::Error) -> EvidenceUploadStoreError {
    match error.code() {
        Some(&SqlState::FOREIGN_KEY_VIOLATION) => EvidenceUploadStoreError::ParentUnavailable,
        Some(&SqlState::UNIQUE_VIOLATION) => EvidenceUploadStoreError::IdempotencyConflict,
        Some(&SqlState::CHECK_VIOLATION) => EvidenceUploadStoreError::InvalidRequest,
        _ => EvidenceUploadStoreError::Database,
    }
}
