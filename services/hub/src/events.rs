//! PostgreSQL-backed site event ledger.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::net::IpAddr;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use engram_core::event::{
    EventSchemaRegistration, EventValidationError, SchemaAdmission, SchemaAdmissionReceipt,
    EVIDENCE_OBJECT_EVENT_TYPE, EVIDENCE_OBJECT_SCHEMA_VERSION, EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, PrivacyClass, RetentionClass,
};
use engram_core::signature::IntegrityReceipt;
use engram_core::source_admission::{
    KeyLifecycle, SourceAdmissionPolicySnapshot, SourcePolicyMatchReceipt,
    SourcePolicyMatchedEventEnvelope,
};
use prost::Message;
use prost_types::{Any, Timestamp};
use sha2::{Digest, Sha256};
use tokio_postgres::config::Host;
use tokio_postgres::{Client, Config, NoTls, Transaction};
use uuid::Uuid;

const LOCAL_ADMISSION_SCOPE: &str = "local-development-only";
const QUARANTINE_PRIVACY_CLASS: &str = "SAFETY_CRITICAL";
const QUARANTINE_RETENTION_CLASS: &str = "AUDIT_REQUIRED";

/// Trusted tenant/site scope installed transaction-locally before ledger access.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteEventContext {
    tenant_id: Uuid,
    site_id: Uuid,
    actor_id: Uuid,
    purpose: String,
}

impl SiteEventContext {
    /// Builds a bounded context after request authentication and authorization.
    ///
    /// # Errors
    ///
    /// Returns [`SiteEventLedgerError::InvalidContext`] when `purpose` is empty
    /// or has surrounding whitespace.
    pub fn new(
        tenant_id: Uuid,
        site_id: Uuid,
        actor_id: Uuid,
        purpose: impl Into<String>,
    ) -> Result<Self, SiteEventLedgerError> {
        let purpose = purpose.into();
        if purpose.is_empty() || purpose.trim() != purpose {
            return Err(SiteEventLedgerError::InvalidContext);
        }
        Ok(Self {
            tenant_id,
            site_id,
            actor_id,
            purpose,
        })
    }
}

/// Durable admission scope attached to every candidate result and row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteEventAdmissionScope {
    /// Explicitly unapproved local-development policy candidate.
    LocalDevelopmentOnly,
}

impl SiteEventAdmissionScope {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LocalDevelopmentOnly => LOCAL_ADMISSION_SCOPE,
        }
    }
}

/// Stable per-event reason without attacker-controlled event or policy data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventAppendReason {
    InvalidEnvelope,
    UnknownSchema,
    IntegrityOrSourceRejected,
    ScopeMismatch,
    StalePolicyMatch,
    IdentityConflict,
}

impl EventAppendReason {
    /// Returns the stable database and public-contract code for this reason.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidEnvelope => "INVALID_ENVELOPE",
            Self::UnknownSchema => "UNKNOWN_SCHEMA",
            Self::IntegrityOrSourceRejected => "INTEGRITY_OR_SOURCE_REJECTED",
            Self::ScopeMismatch => "SCOPE_MISMATCH",
            Self::StalePolicyMatch => "STALE_POLICY_MATCH",
            Self::IdentityConflict => "IDENTITY_CONFLICT",
        }
    }

    /// Returns the stable presentation ordering for reason groups.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::InvalidEnvelope => 0,
            Self::UnknownSchema => 1,
            Self::IntegrityOrSourceRejected => 2,
            Self::ScopeMismatch => 3,
            Self::StalePolicyMatch => 4,
            Self::IdentityConflict => 5,
        }
    }

    /// Parses a stable database or public-contract reason code.
    #[must_use]
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "INVALID_ENVELOPE" => Some(Self::InvalidEnvelope),
            "UNKNOWN_SCHEMA" => Some(Self::UnknownSchema),
            "INTEGRITY_OR_SOURCE_REJECTED" => Some(Self::IntegrityOrSourceRejected),
            "SCOPE_MISMATCH" => Some(Self::ScopeMismatch),
            "STALE_POLICY_MATCH" => Some(Self::StalePolicyMatch),
            "IDENTITY_CONFLICT" => Some(Self::IdentityConflict),
            _ => None,
        }
    }
}

/// A durable event identity returned only after transaction commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DurableSiteEvent {
    pub event_id: Uuid,
    pub robot_id: Option<Uuid>,
    pub robot_boot_id: Option<Uuid>,
    pub source_sequence: Option<u64>,
}

/// One ordered event disposition from a committed candidate batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventAppendDisposition {
    Accepted(DurableSiteEvent),
    Duplicate(DurableSiteEvent),
    Rejected(EventAppendReason),
    Quarantined(EventAppendReason),
}

/// Result for one input wire in the same order as the request batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventAppendResult {
    pub event_id: Option<Uuid>,
    pub disposition: EventAppendDisposition,
    pub admission_scope: SiteEventAdmissionScope,
}

/// Results returned only after the batch transaction commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchAppendReceipt {
    pub results: Vec<EventAppendResult>,
}

/// Stable failures for the complete site-ledger batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteEventLedgerError {
    InvalidContext,
    InvalidSchemaRegistry,
    LocalDatabaseRequired,
    PolicyAuthorityUnavailable,
    Database,
    InvalidStoredState,
}

impl Display for SiteEventLedgerError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidContext => "site event context is invalid",
            Self::InvalidSchemaRegistry => "event schema registry is invalid",
            Self::LocalDatabaseRequired => {
                "the no-TLS site ledger candidate requires a loopback or Unix-socket database"
            }
            Self::PolicyAuthorityUnavailable => {
                "authenticated active source-policy authority is unavailable"
            }
            Self::Database => "site event ledger database operation failed",
            Self::InvalidStoredState => "site event ledger stored state is invalid",
        })
    }
}

impl Error for SiteEventLedgerError {}

impl From<tokio_postgres::Error> for SiteEventLedgerError {
    fn from(_: tokio_postgres::Error) -> Self {
        Self::Database
    }
}

/// Concrete `PostgreSQL` site ledger. `PostgreSQL` details do not cross this seam.
pub struct SiteEventLedger<'registry> {
    pub(crate) client: Client,
    pub(crate) context: SiteEventContext,
    pub(crate) schema_admission: SchemaAdmission<'registry>,
    pub(crate) local_candidate: Option<SourceAdmissionPolicySnapshot>,
}

impl<'registry> SiteEventLedger<'registry> {
    /// Opens the production-shaped ledger. Append remains fail-closed until an
    /// authenticated active-policy authority exists.
    ///
    /// # Errors
    ///
    /// Returns an error when the schema registry is invalid, the no-TLS
    /// database endpoint is not local, or the connection cannot be established.
    pub async fn open(
        database_url: &str,
        context: SiteEventContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
    ) -> Result<Self, SiteEventLedgerError> {
        let schema_admission = SchemaAdmission::new(registry)
            .map_err(|_| SiteEventLedgerError::InvalidSchemaRegistry)?;
        let database_config = local_database_config(database_url)?;
        let (client, connection) = database_config.connect(NoTls).await?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Self {
            client,
            context,
            schema_admission,
            local_candidate: None,
        })
    }

    /// Opens the explicitly local-development candidate ledger.
    ///
    /// # Errors
    ///
    /// Returns an error when opening the ledger fails or the append-once local
    /// policy row does not exactly match `candidate`.
    pub async fn open_local_candidate(
        database_url: &str,
        context: SiteEventContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
        candidate: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, SiteEventLedgerError> {
        let mut ledger = Self::open(database_url, context, registry).await?;
        ledger.record_local_candidate(&candidate).await?;
        ledger.local_candidate = Some(candidate);
        Ok(ledger)
    }

    /// Reopen an existing local candidate without provisioning a policy row.
    ///
    /// # Errors
    /// Missing or changed retained policy, scope or database state refuses.
    pub(crate) async fn reopen_local_candidate(
        database_url: &str,
        context: SiteEventContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
        candidate: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, SiteEventLedgerError> {
        let mut ledger = Self::open(database_url, context, registry).await?;
        let tx = ledger.client.transaction().await?;
        scope_transaction(&tx, &ledger.context).await?;
        require_current_local_candidate(&tx, &ledger.context, &candidate).await?;
        let row = tx.query_one(
            "SELECT exact_policy FROM engram.site_event_local_policy WHERE tenant_id=$1 AND site_id=$2",
            &[&ledger.context.tenant_id, &ledger.context.site_id],
        ).await?;
        if row.get::<_, Vec<u8>>(0) != candidate.exact_bytes() {
            return Err(SiteEventLedgerError::InvalidStoredState);
        }
        tx.commit().await?;
        ledger.local_candidate = Some(candidate);
        Ok(ledger)
    }

    /// Production append fails closed until authenticated authority is wired.
    ///
    /// # Errors
    ///
    /// Always returns [`SiteEventLedgerError::PolicyAuthorityUnavailable`]
    /// until authenticated active-policy authority is implemented.
    #[allow(
        clippy::unused_async,
        reason = "production and local append retain one asynchronous call shape"
    )]
    pub async fn append_batch(
        &mut self,
        _wires: &[&[u8]],
    ) -> Result<BatchAppendReceipt, SiteEventLedgerError> {
        Err(SiteEventLedgerError::PolicyAuthorityUnavailable)
    }

    /// Validates and appends a raw-wire batch under the explicit local candidate.
    ///
    /// # Errors
    ///
    /// Returns an error when local policy authority is unavailable, stored
    /// authority is invalid, or any operation in the database transaction
    /// fails. Per-event validation failures are returned as dispositions.
    pub async fn append_local_candidate_batch(
        &mut self,
        wires: &[&[u8]],
    ) -> Result<BatchAppendReceipt, SiteEventLedgerError> {
        self.append_local_candidate_batch_with_robot_scope(wires, None)
            .await
    }

    /// Validates and appends a raw-wire batch for one authenticated robot boot.
    ///
    /// Robot and boot assertions are checked only after signature and source
    /// policy admission, so unauthenticated inputs cannot probe trusted Scope.
    ///
    /// # Errors
    ///
    /// Returns the same failures as [`Self::append_local_candidate_batch`].
    pub async fn append_local_candidate_robot_batch(
        &mut self,
        wires: &[&[u8]],
        robot_id: Uuid,
        robot_boot_id: Uuid,
    ) -> Result<BatchAppendReceipt, SiteEventLedgerError> {
        self.append_local_candidate_batch_with_robot_scope(
            wires,
            Some(RobotScope {
                robot_id,
                robot_boot_id,
            }),
        )
        .await
    }

    async fn append_local_candidate_batch_with_robot_scope(
        &mut self,
        wires: &[&[u8]],
        robot_scope: Option<RobotScope>,
    ) -> Result<BatchAppendReceipt, SiteEventLedgerError> {
        let candidate = self
            .local_candidate
            .as_ref()
            .ok_or(SiteEventLedgerError::PolicyAuthorityUnavailable)?;
        let prepared = prepare_batch(
            &self.schema_admission,
            candidate,
            &self.context,
            robot_scope,
            wires,
        )?;
        self.commit_local_batch(prepared).await
    }

    async fn record_local_candidate(
        &mut self,
        candidate: &SourceAdmissionPolicySnapshot,
    ) -> Result<(), SiteEventLedgerError> {
        let transaction = self.client.transaction().await?;
        scope_transaction(&transaction, &self.context).await?;
        let policy_epoch = candidate.policy_epoch().to_string();
        transaction
            .execute(
                "INSERT INTO engram.site_event_local_policy (
                    tenant_id, site_id, policy_snapshot_sha256, policy_epoch,
                    exact_policy, admission_scope, purpose_scope
                 ) VALUES ($1, $2, $3, $4::text::numeric, $5, $6, ARRAY[$7]::text[])
                 ON CONFLICT (tenant_id, site_id) DO NOTHING",
                &[
                    &self.context.tenant_id,
                    &self.context.site_id,
                    &&candidate.sha256()[..],
                    &policy_epoch,
                    &candidate.exact_bytes(),
                    &LOCAL_ADMISSION_SCOPE,
                    &self.context.purpose,
                ],
            )
            .await?;
        let row = transaction
            .query_opt(
                "SELECT policy_snapshot_sha256, policy_epoch::text, exact_policy
                 FROM engram.site_event_local_policy
                 WHERE tenant_id = $1 AND site_id = $2",
                &[&self.context.tenant_id, &self.context.site_id],
            )
            .await?
            .ok_or(SiteEventLedgerError::InvalidStoredState)?;
        let digest: Vec<u8> = row.get(0);
        let epoch: String = row.get(1);
        let exact: Vec<u8> = row.get(2);
        if digest.as_slice() != candidate.sha256()
            || epoch != policy_epoch
            || exact != candidate.exact_bytes()
        {
            return Err(SiteEventLedgerError::InvalidStoredState);
        }
        transaction.commit().await?;
        Ok(())
    }

    async fn commit_local_batch(
        &mut self,
        prepared: Vec<PreparedBatchItem>,
    ) -> Result<BatchAppendReceipt, SiteEventLedgerError> {
        let transaction = self.client.transaction().await?;
        scope_transaction(&transaction, &self.context).await?;
        let current_policy = load_current_local_policy(&transaction, &self.context).await?;
        let mut results = Vec::with_capacity(prepared.len());

        for item in prepared {
            results.push(
                append_prepared_item_in_transaction(
                    &transaction,
                    &self.context,
                    &current_policy,
                    item,
                )
                .await?,
            );
        }

        transaction.commit().await?;
        Ok(BatchAppendReceipt { results })
    }
}

enum PreparedBatchItem {
    Event(Box<PreparedEvent>),
    Rejected(EventAppendResult),
    Quarantine(PreparedQuarantine),
}

struct PreparedQuarantine {
    event_id: Uuid,
    tenant_id: Uuid,
    site_id: Uuid,
    claimed_source_actor_id: Uuid,
    exact_wire: Vec<u8>,
    exact_wire_sha256: [u8; 32],
    claimed_privacy_class: &'static str,
    claimed_retention_class: &'static str,
}

struct PreparedEvent {
    event_id: Uuid,
    tenant_id: Uuid,
    site_id: Uuid,
    source_actor_id: Uuid,
    robot_id: Option<Uuid>,
    robot_boot_id: Option<Uuid>,
    source_sequence: Option<u64>,
    observed_at: DateTime<Utc>,
    observed_at_seconds: i64,
    observed_at_nanos: i32,
    recorded_at: DateTime<Utc>,
    recorded_at_seconds: i64,
    recorded_at_nanos: i32,
    clock_uncertainty_ms: i64,
    hlc_physical_ms: i64,
    hlc_logical: i64,
    hlc_node_id: Vec<u8>,
    hlc_source_clock_uncertainty_ms: i64,
    event_type: String,
    schema_version: String,
    payload: Vec<u8>,
    payload_type_url: String,
    trace_id: Option<Vec<u8>>,
    content_hash: Vec<u8>,
    signature: Vec<u8>,
    privacy_class: &'static str,
    retention_class: &'static str,
    exact_wire: Vec<u8>,
    schema_receipt: Vec<u8>,
    integrity_profile: &'static str,
    integrity_receipt: Vec<u8>,
    source_policy_profile: &'static str,
    source_policy_receipt: Vec<u8>,
    policy_snapshot_sha256: [u8; 32],
    policy_epoch: u64,
    evidence_object: Option<PreparedEvidenceObject>,
}

struct PreparedEvidenceObject {
    evidence_id: Uuid,
    site_id: Uuid,
    kind: &'static str,
    uri: String,
    mime_type: String,
    byte_size: u64,
    sha256: [u8; 32],
    created_at: DateTime<Utc>,
    encrypted: bool,
    key_reference: Option<Vec<u8>>,
    retention_class: &'static str,
    privacy_class: &'static str,
    source_actor_id: Uuid,
}

struct StoredLocalPolicy {
    sha256: [u8; 32],
    epoch: u64,
}

/// Validates and appends one Event inside an already scoped caller-owned transaction.
///
/// The explicit local-candidate policy remains subject to the current durable
/// policy check. The caller owns transaction isolation and commit/rollback.
///
/// # Errors
///
/// Returns the same validation, policy-authority, and storage failures as the
/// local candidate batch append.
#[allow(
    dead_code,
    reason = "the M2-008 correction module consumes this caller-owned transaction seam"
)]
pub(crate) async fn append_local_candidate_event_in_transaction(
    transaction: &Transaction<'_>,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    context: &SiteEventContext,
    wire: &[u8],
) -> Result<EventAppendResult, SiteEventLedgerError> {
    let current_policy = load_current_local_policy(transaction, context).await?;
    let prepared = prepare_item(admission, candidate, context, None, wire)?;
    append_prepared_item_in_transaction(transaction, context, &current_policy, prepared).await
}

/// Validates and appends one robot-scoped Event inside a caller-owned transaction.
///
/// This is the atomic sync-ingest seam: it preserves the shared Event admission
/// implementation while allowing the sync journal, local receipts, and cursor
/// checkpoint to commit in the same `PostgreSQL` transaction.
///
/// # Errors
///
/// Returns the same validation, policy-authority, and storage failures as the
/// local candidate robot batch append.
pub(crate) async fn append_local_candidate_robot_event_in_transaction(
    transaction: &Transaction<'_>,
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    context: &SiteEventContext,
    wire: &[u8],
    robot_id: Uuid,
    robot_boot_id: Uuid,
) -> Result<EventAppendResult, SiteEventLedgerError> {
    let current_policy = load_current_local_policy(transaction, context).await?;
    let prepared = prepare_item(
        admission,
        candidate,
        context,
        Some(RobotScope {
            robot_id,
            robot_boot_id,
        }),
        wire,
    )?;
    append_prepared_item_in_transaction(transaction, context, &current_policy, prepared).await
}

async fn append_prepared_item_in_transaction(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    current_policy: &StoredLocalPolicy,
    prepared: PreparedBatchItem,
) -> Result<EventAppendResult, SiteEventLedgerError> {
    match prepared {
        PreparedBatchItem::Event(event) => {
            append_prepared_event(transaction, context, current_policy, &event).await
        }
        PreparedBatchItem::Rejected(result) => Ok(result),
        PreparedBatchItem::Quarantine(event) => {
            quarantine_unknown_schema(transaction, context, &event).await?;
            Ok(EventAppendResult {
                event_id: Some(event.event_id),
                disposition: EventAppendDisposition::Quarantined(EventAppendReason::UnknownSchema),
                admission_scope: SiteEventAdmissionScope::LocalDevelopmentOnly,
            })
        }
    }
}

/// Compare the full compiled local policy identity under this transaction's
/// current scope. This returns no reusable permit and changes no activation.
pub(crate) async fn require_current_local_candidate(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    candidate: &SourceAdmissionPolicySnapshot,
) -> Result<(), SiteEventLedgerError> {
    let current = load_current_local_policy(transaction, context).await?;
    if current.sha256 != *candidate.sha256() || current.epoch != candidate.policy_epoch() {
        return Err(SiteEventLedgerError::PolicyAuthorityUnavailable);
    }
    Ok(())
}

async fn load_current_local_policy(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
) -> Result<StoredLocalPolicy, SiteEventLedgerError> {
    let row = transaction
        .query_opt(
            "SELECT policy_snapshot_sha256, policy_epoch::text, admission_scope
             FROM engram.site_event_local_policy
             WHERE tenant_id = $1 AND site_id = $2",
            &[&context.tenant_id, &context.site_id],
        )
        .await?
        .ok_or(SiteEventLedgerError::PolicyAuthorityUnavailable)?;
    let sha256: Vec<u8> = row.get(0);
    let sha256 = sha256
        .try_into()
        .map_err(|_| SiteEventLedgerError::InvalidStoredState)?;
    let epoch = row
        .get::<_, String>(1)
        .parse::<u64>()
        .map_err(|_| SiteEventLedgerError::InvalidStoredState)?;
    if row.get::<_, String>(2) != LOCAL_ADMISSION_SCOPE {
        return Err(SiteEventLedgerError::InvalidStoredState);
    }
    Ok(StoredLocalPolicy { sha256, epoch })
}

async fn append_prepared_event(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    current_policy: &StoredLocalPolicy,
    event: &PreparedEvent,
) -> Result<EventAppendResult, SiteEventLedgerError> {
    if event.policy_snapshot_sha256 != current_policy.sha256
        || event.policy_epoch != current_policy.epoch
    {
        return Ok(event_result(
            event,
            EventAppendDisposition::Rejected(EventAppendReason::StalePolicyMatch),
        ));
    }
    if let Some(disposition) = classify_existing(transaction, context, event).await? {
        if matches!(disposition, EventAppendDisposition::Duplicate(_)) {
            ensure_evidence_object_parent(transaction, context, event).await?;
        }
        return Ok(event_result(event, disposition));
    }

    if !insert_event(transaction, context, event).await? {
        let disposition = classify_existing(transaction, context, event)
            .await?
            .unwrap_or(EventAppendDisposition::Rejected(
                EventAppendReason::IdentityConflict,
            ));
        if matches!(disposition, EventAppendDisposition::Duplicate(_)) {
            ensure_evidence_object_parent(transaction, context, event).await?;
        }
        return Ok(event_result(event, disposition));
    }
    insert_admission(transaction, context, event).await?;
    ensure_evidence_object_parent(transaction, context, event).await?;
    Ok(event_result(
        event,
        EventAppendDisposition::Accepted(durable_event(event)),
    ))
}

async fn ensure_evidence_object_parent(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    event: &PreparedEvent,
) -> Result<(), SiteEventLedgerError> {
    let Some(evidence) = event.evidence_object.as_ref() else {
        return Ok(());
    };
    let byte_size = evidence.byte_size.to_string();
    transaction
        .execute(
            "INSERT INTO engram.evidence_objects (
                evidence_id, tenant_id, site_id, kind, uri, mime_type,
                byte_size, sha256, created_at, encrypted, key_reference,
                retention_class, privacy_class, source_actor_id, purpose_scope
             ) VALUES (
                $1, $2, $3, $4::text::engram.evidence_kind, $5, $6,
                $7::text::numeric, $8, $9, $10, $11,
                $12::text::engram.retention_class,
                $13::text::engram.privacy_class,
                $14, ARRAY[$15::text]::text[]
             )
             ON CONFLICT DO NOTHING",
            &[
                &evidence.evidence_id,
                &event.tenant_id,
                &evidence.site_id,
                &evidence.kind,
                &evidence.uri,
                &evidence.mime_type,
                &byte_size,
                &evidence.sha256.as_slice(),
                &evidence.created_at,
                &evidence.encrypted,
                &evidence.key_reference,
                &evidence.retention_class,
                &evidence.privacy_class,
                &evidence.source_actor_id,
                &context.purpose,
            ],
        )
        .await?;

    let row = transaction
        .query_opt(
            "SELECT evidence_id, tenant_id, site_id, kind::text, uri, mime_type,
                    byte_size::text, sha256, created_at, encrypted, key_reference,
                    retention_class::text, privacy_class::text, source_actor_id,
                    purpose_scope
             FROM engram.evidence_objects
             WHERE tenant_id = $1 AND site_id = $2 AND evidence_id = $3",
            &[&event.tenant_id, &evidence.site_id, &evidence.evidence_id],
        )
        .await?
        .ok_or(SiteEventLedgerError::InvalidStoredState)?;
    let exact = row.get::<_, Uuid>(0) == evidence.evidence_id
        && row.get::<_, Uuid>(1) == event.tenant_id
        && row.get::<_, Uuid>(2) == evidence.site_id
        && row.get::<_, String>(3) == evidence.kind
        && row.get::<_, String>(4).as_str() == evidence.uri
        && row.get::<_, String>(5).as_str() == evidence.mime_type
        && row.get::<_, String>(6) == byte_size
        && row.get::<_, Vec<u8>>(7).as_slice() == evidence.sha256.as_slice()
        && row.get::<_, DateTime<Utc>>(8) == evidence.created_at
        && row.get::<_, bool>(9) == evidence.encrypted
        && row.get::<_, Option<Vec<u8>>>(10).as_deref() == evidence.key_reference.as_deref()
        && row.get::<_, String>(11) == evidence.retention_class
        && row.get::<_, String>(12) == evidence.privacy_class
        && row.get::<_, Uuid>(13) == evidence.source_actor_id
        && row.get::<_, Vec<String>>(14) == [context.purpose.clone()];
    if exact {
        Ok(())
    } else {
        Err(SiteEventLedgerError::InvalidStoredState)
    }
}

async fn insert_event(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    event: &PreparedEvent,
) -> Result<bool, SiteEventLedgerError> {
    let source_sequence = event.source_sequence.map(|value| value.to_string());
    let inserted = transaction
        .query_opt(
            "INSERT INTO engram.events (
                event_id, tenant_id, site_id, source_actor_id, robot_id,
                robot_boot_id, source_sequence, observed_at, recorded_at,
                clock_uncertainty_ms, hlc_physical_ms, hlc_logical,
                hlc_node_id, hlc_source_clock_uncertainty_ms, event_type,
                schema_version, payload, trace_id, content_hash, signature,
                privacy_class, retention_class, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6, $7::text::numeric, $8, $9,
                $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20,
                $21::text::engram.privacy_class,
                $22::text::engram.retention_class,
                ARRAY[$23::text]::text[]
             )
             ON CONFLICT DO NOTHING
             RETURNING event_id",
            &[
                &event.event_id,
                &event.tenant_id,
                &event.site_id,
                &event.source_actor_id,
                &event.robot_id,
                &event.robot_boot_id,
                &source_sequence,
                &event.observed_at,
                &event.recorded_at,
                &event.clock_uncertainty_ms,
                &event.hlc_physical_ms,
                &event.hlc_logical,
                &event.hlc_node_id,
                &event.hlc_source_clock_uncertainty_ms,
                &event.event_type,
                &event.schema_version,
                &event.payload,
                &event.trace_id,
                &event.content_hash,
                &event.signature,
                &event.privacy_class,
                &event.retention_class,
                &context.purpose,
            ],
        )
        .await?;
    Ok(inserted.is_some())
}

async fn insert_admission(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    event: &PreparedEvent,
) -> Result<(), SiteEventLedgerError> {
    let policy_epoch = event.policy_epoch.to_string();
    transaction
        .execute(
            "INSERT INTO engram.event_admission_records (
                event_id, tenant_id, site_id, observed_at_seconds,
                observed_at_nanos, recorded_at_seconds, recorded_at_nanos,
                payload_type_url, protobuf, schema_receipt, integrity_profile,
                integrity_receipt, source_policy_profile, source_policy_receipt,
                admission_scope, policy_snapshot_sha256, policy_epoch,
                purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
                $14, $15, $16, $17::text::numeric, ARRAY[$18::text]::text[]
             )",
            &[
                &event.event_id,
                &event.tenant_id,
                &event.site_id,
                &event.observed_at_seconds,
                &event.observed_at_nanos,
                &event.recorded_at_seconds,
                &event.recorded_at_nanos,
                &event.payload_type_url,
                &event.exact_wire,
                &event.schema_receipt,
                &event.integrity_profile,
                &event.integrity_receipt,
                &event.source_policy_profile,
                &event.source_policy_receipt,
                &LOCAL_ADMISSION_SCOPE,
                &event.policy_snapshot_sha256.as_slice(),
                &policy_epoch,
                &context.purpose,
            ],
        )
        .await?;
    Ok(())
}

async fn classify_existing(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    event: &PreparedEvent,
) -> Result<Option<EventAppendDisposition>, SiteEventLedgerError> {
    let rows = match (event.robot_id, event.robot_boot_id, event.source_sequence) {
        (Some(robot_id), Some(robot_boot_id), Some(source_sequence)) => {
            let source_sequence = source_sequence.to_string();
            transaction
                .query(
                    "SELECT e.event_id, e.robot_id, e.robot_boot_id,
                            e.source_sequence::text, a.protobuf
                     FROM engram.events AS e
                     LEFT JOIN engram.event_admission_records AS a
                       ON a.tenant_id = e.tenant_id
                      AND a.site_id = e.site_id
                      AND a.event_id = e.event_id
                     WHERE e.tenant_id = $1 AND e.site_id = $2
                       AND (
                           e.event_id = $3
                           OR (
                               e.robot_id = $4
                               AND e.robot_boot_id = $5
                               AND e.source_sequence = $6::text::numeric
                           )
                       )
                     ORDER BY (e.event_id = $3) DESC",
                    &[
                        &context.tenant_id,
                        &context.site_id,
                        &event.event_id,
                        &robot_id,
                        &robot_boot_id,
                        &source_sequence,
                    ],
                )
                .await?
        }
        (None, None, None) => {
            transaction
                .query(
                    "SELECT e.event_id, e.robot_id, e.robot_boot_id,
                            e.source_sequence::text, a.protobuf
                     FROM engram.events AS e
                     LEFT JOIN engram.event_admission_records AS a
                       ON a.tenant_id = e.tenant_id
                      AND a.site_id = e.site_id
                      AND a.event_id = e.event_id
                     WHERE e.tenant_id = $1 AND e.site_id = $2
                       AND e.event_id = $3",
                    &[&context.tenant_id, &context.site_id, &event.event_id],
                )
                .await?
        }
        _ => return Err(SiteEventLedgerError::InvalidStoredState),
    };
    if rows.is_empty() {
        return Ok(None);
    }
    if rows.len() != 1 {
        return Ok(Some(EventAppendDisposition::Rejected(
            EventAppendReason::IdentityConflict,
        )));
    }

    let row = &rows[0];
    let stored_sequence = row
        .get::<_, Option<String>>(3)
        .map(|value| {
            value
                .parse::<u64>()
                .map_err(|_| SiteEventLedgerError::InvalidStoredState)
        })
        .transpose()?;
    let exact_wire: Option<Vec<u8>> = row.get(4);
    let exact_identity = row.get::<_, Uuid>(0) == event.event_id
        && row.get::<_, Option<Uuid>>(1) == event.robot_id
        && row.get::<_, Option<Uuid>>(2) == event.robot_boot_id
        && stored_sequence == event.source_sequence;
    if exact_identity && exact_wire.as_deref() == Some(event.exact_wire.as_slice()) {
        Ok(Some(EventAppendDisposition::Duplicate(durable_event(
            event,
        ))))
    } else {
        Ok(Some(EventAppendDisposition::Rejected(
            EventAppendReason::IdentityConflict,
        )))
    }
}

async fn quarantine_unknown_schema(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
    event: &PreparedQuarantine,
) -> Result<(), SiteEventLedgerError> {
    transaction
        .execute(
            "INSERT INTO engram.event_quarantine (
                tenant_id, site_id, claimed_source_actor_id, protobuf, wire_sha256,
                reason_code, claimed_privacy_class, claimed_retention_class,
                privacy_class, retention_class, admission_scope, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, 'UNKNOWN_SCHEMA',
                $6::text::engram.privacy_class,
                $7::text::engram.retention_class,
                $8::text::engram.privacy_class,
                $9::text::engram.retention_class,
                $10, ARRAY[$11::text]::text[]
             )
             ON CONFLICT (tenant_id, site_id, wire_sha256) DO NOTHING",
            &[
                &event.tenant_id,
                &event.site_id,
                &event.claimed_source_actor_id,
                &event.exact_wire,
                &event.exact_wire_sha256.as_slice(),
                &event.claimed_privacy_class,
                &event.claimed_retention_class,
                &QUARANTINE_PRIVACY_CLASS,
                &QUARANTINE_RETENTION_CLASS,
                &LOCAL_ADMISSION_SCOPE,
                &context.purpose,
            ],
        )
        .await?;
    Ok(())
}

fn event_result(event: &PreparedEvent, disposition: EventAppendDisposition) -> EventAppendResult {
    EventAppendResult {
        event_id: Some(event.event_id),
        disposition,
        admission_scope: SiteEventAdmissionScope::LocalDevelopmentOnly,
    }
}

fn durable_event(event: &PreparedEvent) -> DurableSiteEvent {
    DurableSiteEvent {
        event_id: event.event_id,
        robot_id: event.robot_id,
        robot_boot_id: event.robot_boot_id,
        source_sequence: event.source_sequence,
    }
}

#[derive(Clone, Copy)]
struct RobotScope {
    robot_id: Uuid,
    robot_boot_id: Uuid,
}

fn prepare_batch(
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    context: &SiteEventContext,
    robot_scope: Option<RobotScope>,
    wires: &[&[u8]],
) -> Result<Vec<PreparedBatchItem>, SiteEventLedgerError> {
    wires
        .iter()
        .map(|wire| prepare_item(admission, candidate, context, robot_scope, wire))
        .collect()
}

fn prepare_item(
    admission: &SchemaAdmission<'_>,
    candidate: &SourceAdmissionPolicySnapshot,
    context: &SiteEventContext,
    robot_scope: Option<RobotScope>,
    wire: &[u8],
) -> Result<PreparedBatchItem, SiteEventLedgerError> {
    let validated = match admission.decode(wire) {
        Ok(validated) => validated,
        Err(error) => {
            if matches!(error, EventValidationError::UnregisteredSchema(_)) {
                return prepare_unknown_schema_quarantine(context, robot_scope, wire);
            }
            return Ok(rejected(
                decoded_event_id(wire),
                EventAppendReason::InvalidEnvelope,
            ));
        }
    };
    let event_id = event_uuid(validated.event());
    let Ok(matched) = candidate.evaluate(validated) else {
        return Ok(rejected(
            event_id,
            EventAppendReason::IntegrityOrSourceRejected,
        ));
    };
    if matched.event().tenant_id.as_slice() != context.tenant_id.as_bytes()
        || matched.event().site_id.as_slice() != context.site_id.as_bytes()
    {
        return Ok(rejected(event_id, EventAppendReason::ScopeMismatch));
    }
    if robot_scope.is_some_and(|scope| {
        matched.event().robot_id.as_slice() != scope.robot_id.as_bytes()
            || matched.event().robot_boot_id.as_slice() != scope.robot_boot_id.as_bytes()
    }) {
        return Ok(rejected(event_id, EventAppendReason::ScopeMismatch));
    }
    Ok(PreparedBatchItem::Event(Box::new(prepare_event(matched)?)))
}

fn prepare_unknown_schema_quarantine(
    context: &SiteEventContext,
    robot_scope: Option<RobotScope>,
    wire: &[u8],
) -> Result<PreparedBatchItem, SiteEventLedgerError> {
    let event =
        EventEnvelope::decode(wire).map_err(|_| SiteEventLedgerError::InvalidStoredState)?;
    let event_id = required_uuid(&event.event_id)?;
    let tenant_id = required_uuid(&event.tenant_id)?;
    let site_id = required_uuid(&event.site_id)?;
    if tenant_id != context.tenant_id || site_id != context.site_id {
        return Ok(rejected(Some(event_id), EventAppendReason::ScopeMismatch));
    }
    if robot_scope.is_some_and(|scope| {
        event.robot_id.as_slice() != scope.robot_id.as_bytes()
            || event.robot_boot_id.as_slice() != scope.robot_boot_id.as_bytes()
    }) {
        return Ok(rejected(Some(event_id), EventAppendReason::ScopeMismatch));
    }
    let Ok(claimed_privacy_class) = privacy_class(event.privacy_class) else {
        return Ok(rejected(Some(event_id), EventAppendReason::InvalidEnvelope));
    };
    let Ok(claimed_retention_class) = retention_class(event.retention_class) else {
        return Ok(rejected(Some(event_id), EventAppendReason::InvalidEnvelope));
    };
    Ok(PreparedBatchItem::Quarantine(PreparedQuarantine {
        event_id,
        tenant_id,
        site_id,
        claimed_source_actor_id: required_uuid(&event.source_actor_id)?,
        exact_wire: wire.to_vec(),
        exact_wire_sha256: Sha256::digest(wire).into(),
        claimed_privacy_class,
        claimed_retention_class,
    }))
}

pub(crate) fn local_database_config(database_url: &str) -> Result<Config, SiteEventLedgerError> {
    let config = Config::from_str(database_url).map_err(|_| SiteEventLedgerError::Database)?;
    let hosts_are_local = !config.get_hosts().is_empty()
        && config.get_hosts().iter().all(|host| match host {
            Host::Tcp(hostname) => {
                hostname.eq_ignore_ascii_case("localhost")
                    || hostname
                        .parse::<IpAddr>()
                        .is_ok_and(|address| address.is_loopback())
            }
            #[cfg(unix)]
            Host::Unix(_) => true,
        });
    let addresses_are_local = config.get_hostaddrs().iter().all(IpAddr::is_loopback);
    if !hosts_are_local || !addresses_are_local {
        return Err(SiteEventLedgerError::LocalDatabaseRequired);
    }
    Ok(config)
}

fn rejected(event_id: Option<Uuid>, reason: EventAppendReason) -> PreparedBatchItem {
    PreparedBatchItem::Rejected(EventAppendResult {
        event_id,
        disposition: EventAppendDisposition::Rejected(reason),
        admission_scope: SiteEventAdmissionScope::LocalDevelopmentOnly,
    })
}

fn prepare_event(
    matched: SourcePolicyMatchedEventEnvelope,
) -> Result<PreparedEvent, SiteEventLedgerError> {
    let event = matched.event();
    let observed = event
        .observed_at
        .as_ref()
        .ok_or(SiteEventLedgerError::InvalidStoredState)?;
    let recorded = event
        .recorded_at
        .as_ref()
        .ok_or(SiteEventLedgerError::InvalidStoredState)?;
    let hlc = event
        .hlc
        .as_ref()
        .ok_or(SiteEventLedgerError::InvalidStoredState)?;
    let payload = event
        .payload
        .as_ref()
        .ok_or(SiteEventLedgerError::InvalidStoredState)?;
    let signature = event
        .signature
        .as_ref()
        .ok_or(SiteEventLedgerError::InvalidStoredState)?;
    let policy_receipt = matched.source_policy_match_receipt();
    let event_id = required_uuid(&event.event_id)?;
    let tenant_id = required_uuid(&event.tenant_id)?;
    let site_id = required_uuid(&event.site_id)?;
    let source_actor_id = required_uuid(&event.source_actor_id)?;
    let event_privacy_class = privacy_class(event.privacy_class)?;
    let event_retention_class = retention_class(event.retention_class)?;
    let evidence_object = prepare_evidence_object(
        event,
        payload,
        site_id,
        source_actor_id,
        event_retention_class,
        event_privacy_class,
    )?;
    let prepared = PreparedEvent {
        event_id,
        tenant_id,
        site_id,
        source_actor_id,
        robot_id: optional_uuid(&event.robot_id)?,
        robot_boot_id: optional_uuid(&event.robot_boot_id)?,
        source_sequence: event.source_sequence,
        observed_at: timestamp(observed.seconds, observed.nanos)?,
        observed_at_seconds: observed.seconds,
        observed_at_nanos: observed.nanos,
        recorded_at: timestamp(recorded.seconds, recorded.nanos)?,
        recorded_at_seconds: recorded.seconds,
        recorded_at_nanos: recorded.nanos,
        clock_uncertainty_ms: i64::from(event.clock_uncertainty_ms),
        hlc_physical_ms: hlc.physical_time_ms,
        hlc_logical: i64::from(hlc.logical_counter),
        hlc_node_id: hlc.node_id.clone(),
        hlc_source_clock_uncertainty_ms: i64::from(hlc.source_clock_uncertainty_ms),
        event_type: event.event_type.clone(),
        schema_version: event.schema_version.clone(),
        payload: payload.encode_to_vec(),
        payload_type_url: payload.type_url.clone(),
        trace_id: (!event.trace_id.is_empty()).then(|| event.trace_id.clone()),
        content_hash: event.content_hash.clone(),
        signature: signature.encode_to_vec(),
        privacy_class: event_privacy_class,
        retention_class: event_retention_class,
        exact_wire: matched.original_wire().to_vec(),
        schema_receipt: encode_schema_receipt(matched.schema_receipt()),
        integrity_profile: matched.integrity_receipt().profile(),
        integrity_receipt: encode_integrity_receipt(matched.integrity_receipt()),
        source_policy_profile: policy_receipt.profile(),
        source_policy_receipt: encode_source_policy_receipt(policy_receipt),
        policy_snapshot_sha256: *policy_receipt.policy_snapshot_sha256(),
        policy_epoch: policy_receipt.policy_epoch(),
        evidence_object,
    };
    drop(matched);
    Ok(prepared)
}

fn prepare_evidence_object(
    event: &EventEnvelope,
    payload: &Any,
    event_site_id: Uuid,
    event_source_actor_id: Uuid,
    event_retention_class: &'static str,
    event_privacy_class: &'static str,
) -> Result<Option<PreparedEvidenceObject>, SiteEventLedgerError> {
    if event.event_type != EVIDENCE_OBJECT_EVENT_TYPE
        || event.schema_version != EVIDENCE_OBJECT_SCHEMA_VERSION
        || payload.type_url != EVIDENCE_OBJECT_TYPE_URL
    {
        return Ok(None);
    }

    let evidence = EvidenceObject::decode(payload.value.as_slice())
        .map_err(|_| SiteEventLedgerError::InvalidStoredState)?;
    let evidence_id = required_uuid(&evidence.evidence_id)?;
    let site_id = required_uuid(&evidence.site_id)?;
    let source_actor_id = required_uuid(&evidence.source_actor_id)?;
    let kind = evidence_kind(evidence.kind)?;
    let sha256 = evidence
        .sha256
        .as_slice()
        .try_into()
        .map_err(|_| SiteEventLedgerError::InvalidStoredState)?;
    let created_at = evidence
        .created_at
        .as_ref()
        .ok_or(SiteEventLedgerError::InvalidStoredState)
        .and_then(postgres_timestamp)?;
    let key_reference = match (evidence.encrypted, evidence.key_reference.is_empty()) {
        (false, true) => None,
        (true, false) => Some(evidence.key_reference),
        _ => return Err(SiteEventLedgerError::InvalidStoredState),
    };
    let evidence_retention_class = retention_class(evidence.retention_class)?;
    let evidence_privacy_class = privacy_class(evidence.privacy_class)?;
    if site_id != event_site_id
        || source_actor_id != event_source_actor_id
        || evidence_retention_class != event_retention_class
        || evidence_privacy_class != event_privacy_class
    {
        return Err(SiteEventLedgerError::InvalidStoredState);
    }

    Ok(Some(PreparedEvidenceObject {
        evidence_id,
        site_id,
        kind,
        uri: evidence.uri,
        mime_type: evidence.mime_type,
        byte_size: evidence.byte_size,
        sha256,
        created_at,
        encrypted: evidence.encrypted,
        key_reference,
        retention_class: evidence_retention_class,
        privacy_class: evidence_privacy_class,
        source_actor_id,
    }))
}

pub(crate) async fn scope_transaction(
    transaction: &Transaction<'_>,
    context: &SiteEventContext,
) -> Result<(), SiteEventLedgerError> {
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await?;
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[
                &context.tenant_id.to_string(),
                &context.site_id.to_string(),
                &context.actor_id.to_string(),
                &context.purpose,
            ],
        )
        .await?;
    Ok(())
}

fn decoded_event_id(wire: &[u8]) -> Option<Uuid> {
    EventEnvelope::decode(wire)
        .ok()
        .and_then(|event| event_uuid(&event))
}

fn event_uuid(event: &EventEnvelope) -> Option<Uuid> {
    Uuid::from_slice(&event.event_id).ok()
}

fn required_uuid(value: &[u8]) -> Result<Uuid, SiteEventLedgerError> {
    Uuid::from_slice(value).map_err(|_| SiteEventLedgerError::InvalidStoredState)
}

fn optional_uuid(value: &[u8]) -> Result<Option<Uuid>, SiteEventLedgerError> {
    if value.is_empty() {
        Ok(None)
    } else {
        required_uuid(value).map(Some)
    }
}

fn timestamp(seconds: i64, nanos: i32) -> Result<DateTime<Utc>, SiteEventLedgerError> {
    let nanos = u32::try_from(nanos).map_err(|_| SiteEventLedgerError::InvalidStoredState)?;
    DateTime::from_timestamp(seconds, nanos).ok_or(SiteEventLedgerError::InvalidStoredState)
}

fn postgres_timestamp(value: &Timestamp) -> Result<DateTime<Utc>, SiteEventLedgerError> {
    let nanos = u32::try_from(value.nanos).map_err(|_| SiteEventLedgerError::InvalidStoredState)?
        / 1_000
        * 1_000;
    DateTime::from_timestamp(value.seconds, nanos).ok_or(SiteEventLedgerError::InvalidStoredState)
}

fn evidence_kind(value: i32) -> Result<&'static str, SiteEventLedgerError> {
    Ok(
        match EvidenceKind::try_from(value).map_err(|_| SiteEventLedgerError::InvalidStoredState)? {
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
            EvidenceKind::Unspecified => return Err(SiteEventLedgerError::InvalidStoredState),
        },
    )
}

fn privacy_class(value: i32) -> Result<&'static str, SiteEventLedgerError> {
    Ok(
        match PrivacyClass::try_from(value).map_err(|_| SiteEventLedgerError::InvalidStoredState)? {
            PrivacyClass::Public => "PUBLIC",
            PrivacyClass::SiteInternal => "SITE_INTERNAL",
            PrivacyClass::Personal => "PERSONAL",
            PrivacyClass::SensitivePersonal => "SENSITIVE_PERSONAL",
            PrivacyClass::RestrictedOperational => "RESTRICTED_OPERATIONAL",
            PrivacyClass::SafetyCritical => "SAFETY_CRITICAL",
            PrivacyClass::Unspecified => return Err(SiteEventLedgerError::InvalidStoredState),
        },
    )
}

fn retention_class(value: i32) -> Result<&'static str, SiteEventLedgerError> {
    Ok(
        match RetentionClass::try_from(value)
            .map_err(|_| SiteEventLedgerError::InvalidStoredState)?
        {
            RetentionClass::EphemeralRing => "EPHEMERAL_RING",
            RetentionClass::TaskWindow => "TASK_WINDOW",
            RetentionClass::Incident => "INCIDENT",
            RetentionClass::TrainingOptIn => "TRAINING_OPT_IN",
            RetentionClass::AuditRequired => "AUDIT_REQUIRED",
            RetentionClass::LegalHold => "LEGAL_HOLD",
            RetentionClass::DeleteOnCompletion => "DELETE_ON_COMPLETION",
            RetentionClass::Unspecified => return Err(SiteEventLedgerError::InvalidStoredState),
        },
    )
}

pub(crate) fn encode_schema_receipt(receipt: &SchemaAdmissionReceipt) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(161);
    encoded.push(receipt.format_version());
    encoded.extend_from_slice(receipt.admission_profile_sha256());
    encoded.extend_from_slice(receipt.registry_snapshot_sha256());
    encoded.extend_from_slice(receipt.schema_entry_sha256());
    encoded.extend_from_slice(receipt.descriptor_sha256());
    encoded.extend_from_slice(receipt.validator_manifest_sha256());
    encoded
}

pub(crate) fn encode_integrity_receipt(receipt: &IntegrityReceipt) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(125);
    encoded.push(receipt.format_version());
    encoded.extend_from_slice(receipt.integrity_profile_sha256());
    encoded.extend_from_slice(receipt.exact_wire_sha256());
    encoded.extend_from_slice(receipt.content_hash());
    encoded.extend_from_slice(receipt.key_id());
    encoded.extend_from_slice(&receipt.signed_at_seconds().to_be_bytes());
    encoded.extend_from_slice(&receipt.signed_at_nanos().to_be_bytes());
    encoded
}

pub(crate) fn encode_source_policy_receipt(receipt: &SourcePolicyMatchReceipt) -> Vec<u8> {
    let mut encoded = Vec::with_capacity(42);
    encoded.push(receipt.format_version());
    encoded.extend_from_slice(receipt.policy_snapshot_sha256());
    encoded.extend_from_slice(&receipt.policy_epoch().to_be_bytes());
    encoded.push(match receipt.key_lifecycle() {
        KeyLifecycle::Active => 1,
        KeyLifecycle::Retired => 2,
        KeyLifecycle::Revoked => 3,
        KeyLifecycle::Compromised => 4,
    });
    encoded
}

#[cfg(test)]
mod transaction_helper_tests {
    use engram_core::proto::{EventEnvelope, PrivacyClass, RetentionClass};
    use prost::Message;
    use uuid::Uuid;

    #[test]
    fn event_append_reason_has_one_stable_code_and_rank_mapping() {
        let expected = [
            (
                super::EventAppendReason::InvalidEnvelope,
                "INVALID_ENVELOPE",
                0,
            ),
            (super::EventAppendReason::UnknownSchema, "UNKNOWN_SCHEMA", 1),
            (
                super::EventAppendReason::IntegrityOrSourceRejected,
                "INTEGRITY_OR_SOURCE_REJECTED",
                2,
            ),
            (super::EventAppendReason::ScopeMismatch, "SCOPE_MISMATCH", 3),
            (
                super::EventAppendReason::StalePolicyMatch,
                "STALE_POLICY_MATCH",
                4,
            ),
            (
                super::EventAppendReason::IdentityConflict,
                "IDENTITY_CONFLICT",
                5,
            ),
        ];

        for (reason, code, rank) in expected {
            assert_eq!(reason.code(), code);
            assert_eq!(reason.rank(), rank);
            assert_eq!(super::EventAppendReason::from_code(code), Some(reason));
        }
        assert_eq!(
            super::EventAppendReason::from_code("STORAGE_UNAVAILABLE"),
            None
        );
    }

    #[allow(dead_code)]
    async fn correction_history_can_append_event_in_caller_transaction(
        transaction: &tokio_postgres::Transaction<'_>,
        admission: &engram_core::event::SchemaAdmission<'_>,
        policy: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
        context: &super::SiteEventContext,
        wire: &[u8],
    ) {
        let _ = super::append_local_candidate_event_in_transaction(
            transaction,
            admission,
            policy,
            context,
            wire,
        )
        .await;
    }

    #[allow(dead_code)]
    async fn correction_history_can_reach_claim_relation_helper(
        transaction: &tokio_postgres::Transaction<'_>,
        context: &crate::claims::ClaimStoreContext,
        relation: &engram_core::claim_edge::NewClaimRelation,
    ) {
        let _ = crate::claims::postgres::append_claim_relation_in_transaction(
            transaction,
            context,
            relation,
        )
        .await;
    }

    #[test]
    fn correction_history_has_one_caller_owned_event_append_seam() {
        let source = include_str!("events.rs");
        assert!(source.contains("pub(crate) async fn append_local_candidate_event_in_transaction"));
    }

    #[test]
    fn correction_event_helper_preserves_default_deny_and_caller_ownership() {
        let source = include_str!("events.rs");
        let helper = source
            .split("pub(crate) async fn append_local_candidate_event_in_transaction")
            .nth(1)
            .expect("transaction-local Event helper")
            .split("async fn append_prepared_item_in_transaction")
            .next()
            .expect("prepared append boundary");
        let policy_check = helper
            .find("load_current_local_policy")
            .expect("durable policy check");
        let prepare = helper.find("prepare_item").expect("Event validation");
        let append = helper
            .find("append_prepared_item_in_transaction")
            .expect("prepared Event append");

        assert!(policy_check < prepare);
        assert!(prepare < append);
        assert!(!helper.contains("scope_transaction"));
        assert!(!helper.contains("transaction.commit()"));
    }

    #[test]
    fn unknown_schema_quarantine_rejects_a_different_robot_boot_scope() {
        let tenant_id = Uuid::now_v7();
        let site_id = Uuid::now_v7();
        let trusted_robot_id = Uuid::now_v7();
        let trusted_robot_boot_id = Uuid::now_v7();
        let context =
            super::SiteEventContext::new(tenant_id, site_id, Uuid::now_v7(), "sync-event-append")
                .expect("bounded context");
        let wire = EventEnvelope {
            event_id: Uuid::now_v7().as_bytes().to_vec(),
            tenant_id: tenant_id.as_bytes().to_vec(),
            site_id: site_id.as_bytes().to_vec(),
            source_actor_id: Uuid::now_v7().as_bytes().to_vec(),
            robot_id: trusted_robot_id.as_bytes().to_vec(),
            robot_boot_id: Uuid::now_v7().as_bytes().to_vec(),
            privacy_class: PrivacyClass::SiteInternal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..EventEnvelope::default()
        }
        .encode_to_vec();

        let prepared = super::prepare_unknown_schema_quarantine(
            &context,
            Some(super::RobotScope {
                robot_id: trusted_robot_id,
                robot_boot_id: trusted_robot_boot_id,
            }),
            &wire,
        )
        .expect("structurally valid unknown-schema envelope");

        assert!(matches!(
            prepared,
            super::PreparedBatchItem::Rejected(super::EventAppendResult {
                disposition: super::EventAppendDisposition::Rejected(
                    super::EventAppendReason::ScopeMismatch
                ),
                ..
            })
        ));
    }
}
