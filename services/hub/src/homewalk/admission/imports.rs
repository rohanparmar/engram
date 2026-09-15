//! Durable staged import journal. Exact commands and immutable stage receipts
//! are owned here; source admission is not evidence verification or projection.

mod source_only;
pub(super) use source_only::retained_source_import;

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use engram_core::event::SchemaAdmission;
use engram_core::homewalk_demo::{
    decode_import_receipt, decode_import_request, ContractError, ValidatedImportRequest,
    IMPORT_VERSION,
};
use engram_core::homewalk_ingest::{
    decode_verified_import_receipt, decode_verified_import_request, ValidatedVerifiedImportRequest,
    VERIFIED_IMPORT_RECEIPT_DOMAIN, VERIFIED_IMPORT_VERSION,
};
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::{
    EngramErrorCode, HomewalkFailure, HomewalkFailureReason, HomewalkImportPhase as Phase,
    HomewalkImportReceipt, HomewalkImportRequest, Scope,
};
use engram_evidence::ResolvedEvidence;
use prost::Message;
use sha2::{Digest, Sha256};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

use super::native::{NativeImportAttempt, NativeImportOwner};
use super::postgres::{authorize_in_transaction, lock};
use super::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore,
    LocalHomewalkContext, SourceRole,
};
use crate::events::scope_transaction;
use crate::evidence::{
    EvidenceAccessPolicy, EvidenceCatalogError, McapIndexSource, SiteMcapCatalog,
};

// A route chooses its decoder explicitly. Both versions share permanent keys,
// transaction ordering and receipt storage, never request or receipt digests.
enum ImportCommand {
    V1(ValidatedImportRequest),
    V2(ValidatedVerifiedImportRequest),
}

impl ImportCommand {
    fn decode(wire: &[u8], verified: bool) -> Result<Self, ContractError> {
        if verified {
            decode_verified_import_request(wire).map(Self::V2)
        } else {
            decode_import_request(wire).map(Self::V1)
        }
    }

    fn request(&self) -> &HomewalkImportRequest {
        match self {
            Self::V1(request) => request.request(),
            Self::V2(request) => request
                .request()
                .import_request
                .as_ref()
                .expect("validated v2 command retains its required inner request"),
        }
    }

    fn original_wire(&self) -> &[u8] {
        match self {
            Self::V1(request) => request.original_wire(),
            Self::V2(request) => request.original_wire(),
        }
    }

    fn request_sha256(&self) -> &[u8; 32] {
        match self {
            Self::V1(request) => request.request_sha256(),
            Self::V2(request) => request.request_sha256(),
        }
    }

    fn version(&self) -> &'static str {
        match self {
            Self::V1(_) => IMPORT_VERSION,
            Self::V2(_) => VERIFIED_IMPORT_VERSION,
        }
    }

    fn receipt_domain(&self) -> &'static [u8] {
        match self {
            Self::V1(_) => b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V1\0",
            Self::V2(_) => VERIFIED_IMPORT_RECEIPT_DOMAIN,
        }
    }

    fn decode_receipt(
        &self,
        wire: &[u8],
        scope: &Scope,
    ) -> Result<HomewalkImportReceipt, ContractError> {
        match self {
            Self::V1(request) => decode_import_receipt(wire, request, scope),
            Self::V2(request) => decode_verified_import_receipt(wire, request, scope),
        }
    }
}

// Journal identity is independent of semantic request/receipt fields. Each
// implementation invokes only its own closed canonical receipt decoder.
trait JournalRequest: Sync {
    fn original_wire(&self) -> &[u8];
    fn request_sha256(&self) -> &[u8; 32];
    fn version(&self) -> &'static str;
    fn source_session_id(&self) -> &str;
    fn imported_revision(&self) -> u64;
    fn receipt_metadata(
        &self,
        wire: &[u8],
        scope: &Scope,
    ) -> Result<ReceiptMetadata, ContractError>;
}

struct ReceiptMetadata {
    import_id: Vec<u8>,
    revision: u64,
    phase: i32,
}

impl JournalRequest for ImportCommand {
    fn original_wire(&self) -> &[u8] {
        self.original_wire()
    }
    fn request_sha256(&self) -> &[u8; 32] {
        self.request_sha256()
    }
    fn version(&self) -> &'static str {
        self.version()
    }
    fn source_session_id(&self) -> &str {
        &self.request().source_session_id
    }
    fn imported_revision(&self) -> u64 {
        self.request().imported_revision
    }
    fn receipt_metadata(
        &self,
        wire: &[u8],
        scope: &Scope,
    ) -> Result<ReceiptMetadata, ContractError> {
        let receipt = self.decode_receipt(wire, scope)?;
        Ok(ReceiptMetadata {
            import_id: receipt.import_id,
            revision: receipt.receipt_revision,
            phase: receipt.phase,
        })
    }
}

// Local files and presigned reads share the existing catalog owner. Only that
// owner can construct ResolvedEvidence; import callers cannot supply a verdict.
pub(crate) trait ImportEvidenceVerifier: Send + Sync {
    fn access_context(&self) -> &crate::evidence::EvidenceAccessContext;

    fn recheck<'a>(
        &'a self,
        tx: &'a Transaction<'_>,
        event_id: Uuid,
        ordinal: usize,
        exact_wire: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<(), EvidenceCatalogError>> + Send + 'a>>;

    fn verify<'a>(
        &'a self,
        event_id: Uuid,
        ordinal: usize,
        exact_wire: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<ResolvedEvidence, EvidenceCatalogError>> + Send + 'a>>;

    fn verify_existing<'a>(
        &'a self,
        event_id: Uuid,
        ordinal: usize,
        exact_wire: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<ResolvedEvidence, EvidenceCatalogError>> + Send + 'a>>;
}

impl<S, P> ImportEvidenceVerifier for SiteMcapCatalog<S, P>
where
    S: McapIndexSource + Clone + Send + Sync,
    P: EvidenceAccessPolicy + Clone + Send + Sync,
{
    fn access_context(&self) -> &crate::evidence::EvidenceAccessContext {
        self.access_context()
    }

    fn recheck<'a>(
        &'a self,
        tx: &'a Transaction<'_>,
        event_id: Uuid,
        ordinal: usize,
        exact_wire: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<(), EvidenceCatalogError>> + Send + 'a>> {
        Box::pin(self.recheck_native_event_reference(tx, event_id, ordinal, exact_wire))
    }

    fn verify<'a>(
        &'a self,
        event_id: Uuid,
        ordinal: usize,
        exact_wire: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<ResolvedEvidence, EvidenceCatalogError>> + Send + 'a>>
    {
        Box::pin(self.open_exact_event_reference(event_id, ordinal, exact_wire))
    }

    fn verify_existing<'a>(
        &'a self,
        event_id: Uuid,
        ordinal: usize,
        exact_wire: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<ResolvedEvidence, EvidenceCatalogError>> + Send + 'a>>
    {
        Box::pin(self.open_existing_exact_event_reference(event_id, ordinal, exact_wire))
    }
}

impl HomewalkAdmissionStore<'_> {
    /// Attach the existing trusted evidence catalog for this exact operator scope.
    /// Verification reopens source bytes and retains the signed selector. It
    /// confers neither native-session qualification nor permission to act.
    ///
    /// # Errors
    /// Rejects a catalog bound to a different tenant, site, operator or purpose.
    pub fn with_mcap_catalog<S, P>(
        mut self,
        catalog: Arc<SiteMcapCatalog<S, P>>,
    ) -> Result<Self, Error>
    where
        S: McapIndexSource + Clone + Send + Sync + 'static,
        P: EvidenceAccessPolicy + Clone + Send + Sync + 'static,
    {
        let context = catalog.access_context();
        if context.tenant_id() != self.context.tenant.as_bytes()
            || context.site_id() != self.context.site.as_bytes()
            || context.actor_id() != self.context.operator.as_bytes()
            || context.purpose() != self.context.purpose.as_str()
        {
            return Err(Error::InvalidConfiguration);
        }
        self.evidence = Some(catalog);
        Ok(self)
    }

    /// Begin/resume the exact logical import under a current controller grant.
    /// Changed bytes under either permanent key conflict. Missing evidence
    /// leaves a durable pending receipt; it cannot create Claims or Beliefs.
    ///
    /// # Errors
    /// Rejects unauthorized callers, invalid commands, immutable conflicts and
    /// unavailable/inconsistent storage. No caller data appears in an error.
    pub async fn reconcile_import(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
    ) -> Result<Vec<u8>, Error> {
        self.reconcile_versioned_import(secret, key, wire, false, None)
            .await
    }

    /// Begin or resume the exact v2 command, without upgrading a v1 key.
    /// The receipt binds the entire outer request, including retained review
    /// and assessment references. Pending is not complete campaign acceptance.
    ///
    /// # Errors
    /// Rejects invalid, unauthorized or conflicting commands and storage errors.
    pub async fn reconcile_verified_import(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
    ) -> Result<Vec<u8>, Error> {
        self.reconcile_versioned_import(secret, key, wire, true, None)
            .await
    }

    pub(super) async fn reconcile_versioned_import(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
        verified: bool,
        mut native: Option<(&WorldMemoryProfile, &mut NativeImportOwner)>,
    ) -> Result<Vec<u8>, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(database)?;
        scope_transaction(&tx, &self.context.event_context(self.context.operator)?)
            .await
            .map_err(|_| Error::Database)?;
        let source =
            authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::Import).await?;
        controller(source.role())?;
        validate_key(key)?;
        let request = ImportCommand::decode(wire, verified).map_err(contract_error)?;
        lock(&tx, &namespace_lock(&self.context)).await?;
        let id = reserve(&tx, &self.context, source.actor_id(), key, &request).await?;
        let prior = current_or_started(&tx, &self.context, id, &request).await?;
        let mut next = request
            .decode_receipt(&prior, &receipt_scope(&self.context))
            .map_err(|_| Error::Database)?;
        let native_profile = native.as_ref().map(|(profile, _)| *profile);
        let attempt = native_profile
            .map(|profile| {
                Ok::<_, Error>(NativeImportAttempt {
                    tx: &tx,
                    context: &self.context,
                    admission: &self.ledger.schema_admission,
                    policy: self
                        .ledger
                        .local_candidate
                        .as_ref()
                        .ok_or(Error::InvalidConfiguration)?,
                    access: crate::homewalk::admission::review::ReviewAccess::Import(secret),
                    wire,
                    profile,
                    evidence: self.evidence.as_deref(),
                })
            })
            .transpose()?;
        let mut native_verified = None;
        let result = if matches!(
            Phase::try_from(next.phase),
            Ok(Phase::Started | Phase::EvidencePending)
        ) || (native.is_some() && next.phase == Phase::ReviewPending as i32)
        {
            let before = next.clone();
            let sources = accepted_sources(
                &tx,
                &self.context,
                &self.ledger.schema_admission,
                &request.request().source_event_ids,
            )
            .await?;
            next.accepted_event_ids = sources.keys().cloned().collect();
            next.phase = Phase::EvidencePending as i32;
            next.verified_evidence_ids.clear();
            next.failure = None;
            if let (Some((_, owner)), Some(attempt)) = (native.as_mut(), attempt.as_ref()) {
                native_verified = Box::pin(owner.advance_receipt(attempt, &mut next)).await?;
            } else if let Some(verifier) = &self.evidence {
                match tokio::time::timeout(
                    Duration::from_secs(10),
                    verify_evidence(verifier.as_ref(), &sources, &request),
                )
                .await
                {
                    Ok(Ok(ids)) => next.verified_evidence_ids = ids,
                    Ok(Err(error)) => evidence_failure(&mut next, error)?,
                    Err(_) => {
                        evidence_failure(&mut next, EvidenceCatalogError::StorageUnavailable)?;
                    }
                }
            }
            if next == before {
                prior
            } else {
                next.receipt_revision = next
                    .receipt_revision
                    .checked_add(1)
                    .ok_or(Error::Database)?;
                append_receipt(&tx, &self.context, id, next, &request).await?
            }
        } else {
            prior
        };
        if let (Some((_, owner)), Some(attempt)) = (native.as_mut(), attempt.as_ref()) {
            if let Some(verification) = native_verified.as_ref() {
                Box::pin(owner.recheck(attempt, verification)).await?;
            } else {
                owner.recheck_failed_attempt(attempt).await?;
            }
        }
        authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::Import).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    /// Read only a currently authorized retained receipt. Hidden and absent
    /// IDs are indistinguishable; reading never starts or resumes an effect.
    ///
    /// # Errors
    /// Denies expired/revoked/wrong-role grants and inconsistent stored bytes.
    pub async fn get_import(
        &mut self,
        secret: &CapabilitySecret,
        id: Uuid,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.get_versioned_import(secret, id, false).await
    }

    /// Read a retained v2 receipt under current controller authorization.
    /// Absent, hidden and other-version IDs are indistinguishable.
    ///
    /// # Errors
    /// Denies invalid grants and inconsistent retained bytes.
    pub async fn get_verified_import(
        &mut self,
        secret: &CapabilitySecret,
        id: Uuid,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.get_versioned_import(secret, id, true).await
    }

    async fn get_versioned_import(
        &mut self,
        secret: &CapabilitySecret,
        id: Uuid,
        verified: bool,
    ) -> Result<Option<Vec<u8>>, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(database)?;
        scope_transaction(&tx, &self.context.event_context(self.context.operator)?)
            .await
            .map_err(|_| Error::Database)?;
        let source =
            authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::Import).await?;
        controller(source.role())?;
        let version = if verified {
            VERIFIED_IMPORT_VERSION
        } else {
            IMPORT_VERSION
        };
        let row = tx.query_opt("SELECT request_wire,request_sha256 FROM engram.homewalk_imports WHERE import_id=$1 AND profile_sha256=$2 AND producer_namespace=$3 AND purpose=$4 AND contract_version=$5",
            &[&id,&&self.context.fingerprint[..],&self.context.producer.as_str(),&self.context.purpose.as_str(),&version]).await.map_err(database)?;
        let result = if let Some(row) = row {
            let wire: Vec<u8> = row.get(0);
            let request = ImportCommand::decode(&wire, verified).map_err(|_| Error::Database)?;
            if row.get::<_, Vec<u8>>(1) != request.request_sha256() {
                return Err(Error::Database);
            }
            Some(
                current(&tx, &self.context, id, &request)
                    .await?
                    .ok_or(Error::Database)?,
            )
        } else {
            None
        };
        authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::Import).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

fn controller(role: SourceRole) -> Result<(), Error> {
    if matches!(role, SourceRole::Bridge | SourceRole::Human) {
        Ok(())
    } else {
        Err(Error::AccessDenied)
    }
}

/// Read the immutable v2 command and exact retained receipt inside the consuming
/// owner's already-authorized transaction. Neither is a current-use permit.
pub(super) async fn retained_native_import(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
) -> Result<(Vec<u8>, HomewalkImportReceipt), Error> {
    let row = tx.query_opt("SELECT request_wire,request_sha256 FROM engram.homewalk_imports
        WHERE import_id=$1 AND profile_sha256=$2 AND producer_namespace=$3 AND purpose=$4 AND contract_version=$5",
        &[&id, &&context.fingerprint[..], &context.producer.as_str(), &context.purpose.as_str(), &VERIFIED_IMPORT_VERSION])
        .await.map_err(database)?.ok_or(Error::AccessDenied)?;
    let wire: Vec<u8> = row.get(0);
    let request = ImportCommand::decode(&wire, true).map_err(|_| Error::Database)?;
    if row.get::<_, Vec<u8>>(1) != request.request_sha256() {
        return Err(Error::Database);
    }
    let receipt_wire = current(tx, context, id, &request)
        .await?
        .ok_or(Error::AccessDenied)?;
    let receipt = request
        .decode_receipt(&receipt_wire, &receipt_scope(context))
        .map_err(|_| Error::Database)?;
    if receipt.phase != Phase::ReviewPending as i32 {
        return Err(Error::AccessDenied);
    }
    Ok((wire, receipt))
}

fn validate_key(key: &str) -> Result<(), Error> {
    if key.is_empty()
        || key.len() > 128
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
    {
        return Err(Error::InvalidEnvelope);
    }
    Ok(())
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "matches Result::map_err without repetitive adapter closures"
)]
fn database(error: tokio_postgres::Error) -> Error {
    if error.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) {
        Error::Conflict
    } else {
        Error::Database
    }
}

pub(super) async fn accepted_sources(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    admission: &SchemaAdmission<'_>,
    source_event_ids: &[Vec<u8>],
) -> Result<BTreeMap<Vec<u8>, Vec<u8>>, Error> {
    // Producer provenance comes from admission, never from the later request.
    let ids = source_event_ids
        .iter()
        .map(|bytes| Uuid::from_slice(bytes).map_err(|_| Error::Database))
        .collect::<Result<Vec<_>, _>>()?;
    let rows = tx.query("SELECT s.event_id,a.protobuf,s.wire_sha256,a.schema_receipt FROM engram.homewalk_source_admissions s
        JOIN engram.event_admission_records a USING (tenant_id,site_id,event_id)
        WHERE s.event_id=ANY($1) AND s.profile_sha256=$2 AND s.producer_namespace=$3 AND s.purpose=$4 ORDER BY s.event_id",
        &[&ids,&&context.fingerprint[..],&context.producer.as_str(),&context.purpose.as_str()]).await.map_err(database)?;
    let mut sources = BTreeMap::new();
    for row in rows {
        let wire: Vec<u8> = row.get(1);
        let digest: Vec<u8> = row.get(2);
        if Sha256::digest(&wire).as_slice() != digest {
            return Err(Error::Database);
        }
        let event = super::schemas::decode_configured_or_retained_source(
            admission,
            &wire,
            &row.get::<_, Vec<u8>>(3),
        )?;
        let id: Uuid = row.get(0);
        if event.event().event_id != id.as_bytes()
            || event.event().tenant_id != context.tenant.as_bytes()
            || event.event().site_id != context.site.as_bytes()
            || event.event().privacy_class != context.privacy as i32
        {
            return Err(Error::Database);
        }
        sources.insert(id.as_bytes().to_vec(), wire);
    }
    Ok(sources)
}

async fn verify_evidence(
    verifier: &dyn ImportEvidenceVerifier,
    sources: &BTreeMap<Vec<u8>, Vec<u8>>,
    request: &ImportCommand,
) -> Result<Vec<Vec<u8>>, EvidenceCatalogError> {
    let mut evidence_ids = Vec::new();
    for selection in &request.request().source_evidence {
        let exact = sources
            .get(&selection.event_id)
            .ok_or(EvidenceCatalogError::NotFound)?;
        let id =
            Uuid::from_slice(&selection.event_id).map_err(|_| EvidenceCatalogError::Corrupt)?;
        let ordinal = usize::try_from(
            selection
                .evidence_ref_ordinal
                .ok_or(EvidenceCatalogError::InvalidReference)?,
        )
        .map_err(|_| EvidenceCatalogError::InvalidReference)?;
        let evidence = verifier.verify(id, ordinal, exact).await?;
        evidence_ids.push(evidence.evidence_id().as_bytes().to_vec());
    }
    evidence_ids.sort();
    evidence_ids.dedup();
    Ok(evidence_ids)
}

pub(super) fn evidence_failure(
    receipt: &mut HomewalkImportReceipt,
    error: EvidenceCatalogError,
) -> Result<(), Error> {
    let failure = evidence_failure_value(error)?;
    receipt.phase = if failure.retryable {
        Phase::EvidencePending
    } else {
        Phase::Quarantined
    } as i32;
    receipt.failure = Some(failure);
    Ok(())
}

pub(super) fn evidence_failure_value(
    error: EvidenceCatalogError,
) -> Result<HomewalkFailure, Error> {
    use EngramErrorCode as C;
    use EvidenceCatalogError as E;
    use HomewalkFailureReason as R;
    let (code, reason, retryable) = match error {
        E::PolicyDenied | E::InvalidCapability | E::InvalidContext | E::ScopeMismatch => {
            return Err(Error::AccessDenied)
        }
        E::ContentChanged | E::Corrupt | E::CatalogConflict => {
            (C::HashMismatch, R::DigestConflict, false)
        }
        E::NotFound => (C::EvidenceMissing, R::MissingEvidence, true),
        E::StorageUnavailable | E::LimitExceeded => (C::Retryable, R::RuntimeUnavailable, true),
        E::InvalidSource
        | E::InvalidReference
        | E::SelectionEmpty
        | E::SelectionAmbiguous
        | E::UnsupportedSource => (C::InvalidArgument, R::InvalidArgument, false),
    };
    Ok(HomewalkFailure {
        code: code as i32,
        reason: reason as i32,
        retryable,
    })
}

fn contract_error(error: ContractError) -> Error {
    match error {
        ContractError::UnsupportedContract => Error::UnsupportedContract,
        _ => Error::InvalidEnvelope,
    }
}

// Serialize both unique keys across purposes. A collision only overserializes;
// token lock is always acquired first, and no operation acquires two producers.
fn namespace_lock(context: &LocalHomewalkContext) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM\0HOMEWALK_IMPORT_NAMESPACE\0V1\0");
    hash.update(context.tenant.as_bytes());
    hash.update(context.site.as_bytes());
    hash.update(context.producer.as_str().as_bytes());
    hash.finalize().into()
}

async fn reserve(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    actor: Uuid,
    key: &str,
    request: &impl JournalRequest,
) -> Result<Uuid, Error> {
    let revision = request.imported_revision().to_string();
    let rows = tx.query("SELECT i.import_id,i.request_sha256,i.request_wire,i.profile_sha256,i.contract_version FROM engram.homewalk_imports i
        WHERE i.tenant_id=$1 AND i.site_id=$2 AND i.producer_namespace=$3 AND
          ((i.source_session_id=$4 AND i.imported_revision=$5::text::numeric) OR EXISTS
            (SELECT 1 FROM engram.homewalk_import_keys k WHERE k.import_id=i.import_id AND k.caller_key=$6))",
        &[&context.tenant,&context.site,&context.producer.as_str(),&request.source_session_id(),&revision,&key]).await.map_err(database)?;
    if rows.len() > 1 {
        return Err(Error::Conflict);
    }
    let id = if let Some(row) = rows.first() {
        let digest: Vec<u8> = row.get(1);
        let wire: Vec<u8> = row.get(2);
        let profile: Vec<u8> = row.get(3);
        if digest != request.request_sha256()
            || wire != request.original_wire()
            || profile != context.fingerprint
            || row.get::<_, String>(4) != request.version()
        {
            return Err(Error::Conflict);
        }
        row.get(0)
    } else {
        let id = Uuid::now_v7();
        tx.execute("INSERT INTO engram.homewalk_imports
            (import_id,tenant_id,site_id,purpose,purpose_scope,profile_sha256,producer_namespace,source_session_id,imported_revision,request_wire,request_sha256,created_by_actor_id,contract_version)
            VALUES ($1,$2,$3,$4,ARRAY[$4]::text[],$5,$6,$7,$8::text::numeric,$9,$10,$11,$12)",
            &[&id,&context.tenant,&context.site,&context.purpose.as_str(),&&context.fingerprint[..],&context.producer.as_str(),
              &request.source_session_id(),&revision,&request.original_wire(),&&request.request_sha256()[..],&actor,&request.version()]).await.map_err(database)?;
        id
    };
    tx.execute("INSERT INTO engram.homewalk_import_keys (tenant_id,site_id,producer_namespace,caller_key,purpose,purpose_scope,import_id)
        VALUES ($1,$2,$3,$4,$5,ARRAY[$5]::text[],$6) ON CONFLICT (tenant_id,site_id,producer_namespace,caller_key) DO NOTHING",
        &[&context.tenant,&context.site,&context.producer.as_str(),&key,&context.purpose.as_str(),&id]).await.map_err(database)?;
    // DO NOTHING must not turn an RLS-hidden key collision into success.
    let bound = tx.query_opt("SELECT import_id FROM engram.homewalk_import_keys WHERE tenant_id=$1 AND site_id=$2 AND producer_namespace=$3 AND caller_key=$4",
        &[&context.tenant,&context.site,&context.producer.as_str(),&key]).await.map_err(database)?.is_some_and(|row| row.get::<_,Uuid>(0) == id);
    if !bound {
        return Err(Error::Conflict);
    }
    Ok(id)
}

pub(super) fn receipt_scope(context: &LocalHomewalkContext) -> Scope {
    Scope {
        tenant_id: context.tenant.as_bytes().to_vec(),
        site_id: context.site.as_bytes().to_vec(),
        purpose: context.purpose.as_str().into(),
        privacy_class: context.privacy as i32,
        ..Scope::default()
    }
}

async fn current(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
    request: &impl JournalRequest,
) -> Result<Option<Vec<u8>>, Error> {
    let row = tx.query_opt("SELECT protobuf,wire_sha256,receipt_revision,phase FROM engram.homewalk_import_receipts WHERE import_id=$1 ORDER BY receipt_revision DESC LIMIT 1", &[&id]).await.map_err(database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let wire: Vec<u8> = row.get(0);
    let digest: Vec<u8> = row.get(1);
    let receipt = request
        .receipt_metadata(&wire, &receipt_scope(context))
        .map_err(|_| Error::Database)?;
    if Sha256::digest(&wire).as_slice() != digest
        || receipt.import_id != id.as_bytes()
        || i64::try_from(receipt.revision).ok() != Some(row.get(2))
        || receipt.phase != i32::from(row.get::<_, i16>(3))
    {
        return Err(Error::Database);
    }
    Ok(Some(wire))
}

async fn current_or_started(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
    request: &ImportCommand,
) -> Result<Vec<u8>, Error> {
    if let Some(prior) = current(tx, context, id, request).await? {
        return Ok(prior);
    }
    let initial = HomewalkImportReceipt {
        contract_version: request.version().into(),
        import_id: id.as_bytes().to_vec(),
        phase: Phase::Started as i32,
        source_package_sha256: request.request().source_package_sha256.clone(),
        request_sha256: request.request_sha256().to_vec(),
        scope: Some(receipt_scope(context)),
        receipt_revision: 1,
        ..HomewalkImportReceipt::default()
    };
    append_receipt(tx, context, id, initial, request).await
}

async fn append_receipt(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
    mut receipt: HomewalkImportReceipt,
    request: &ImportCommand,
) -> Result<Vec<u8>, Error> {
    receipt.receipt_sha256.clear();
    let mut hash = Sha256::new();
    hash.update(request.receipt_domain());
    hash.update(receipt.encode_to_vec());
    receipt.receipt_sha256 = hash.finalize().to_vec();
    let wire = receipt.encode_to_vec();
    store_receipt_wire(tx, context, id, wire, request).await
}

async fn store_receipt_wire(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
    wire: Vec<u8>,
    request: &impl JournalRequest,
) -> Result<Vec<u8>, Error> {
    let receipt = request
        .receipt_metadata(&wire, &receipt_scope(context))
        .map_err(|_| Error::Database)?;
    if receipt.import_id != id.as_bytes() {
        return Err(Error::Database);
    }
    let revision = i64::try_from(receipt.revision).map_err(|_| Error::Database)?;
    let phase = i16::try_from(receipt.phase).map_err(|_| Error::Database)?;
    tx.execute("INSERT INTO engram.homewalk_import_receipts (import_id,receipt_revision,tenant_id,site_id,producer_namespace,purpose,purpose_scope,phase,protobuf,wire_sha256)
        VALUES ($1,$2,$3,$4,$5,$6,ARRAY[$6]::text[],$7,$8,$9)",
        &[&id,&revision,&context.tenant,&context.site,&context.producer.as_str(),&context.purpose.as_str(),&phase,&wire,&&Sha256::digest(&wire)[..]]).await.map_err(database)?;
    Ok(wire)
}
