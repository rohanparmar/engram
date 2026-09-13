//! The dedicated source-only contract shares permanent keys, not semantic receipts.

use super::{
    accepted_sources, authorize_in_transaction, contract_error, controller, current, database,
    lock, namespace_lock, receipt_scope, reserve, scope_transaction, store_receipt_wire,
    validate_key, CapabilityKind, CapabilitySecret, ContractError, Error, HomewalkAdmissionStore,
    IsolationLevel, JournalRequest, LocalHomewalkContext, NativeImportOwner, ReceiptMetadata,
    Scope, Transaction, Uuid,
};
use crate::homewalk::admission::native::SourceImportAttempt;
use crate::homewalk::admission::review::{recheck_review_controller, ReviewAccess};
use engram_core::homewalk_source_import::{SourceImportContract, ValidatedSourceImportRequest};
use engram_core::proto::{HomewalkSourceImportPhase as Phase, HomewalkSourceImportReceipt};
use prost::Message;
use sha2::{Digest, Sha256};
use std::time::Duration;

impl JournalRequest for ValidatedSourceImportRequest {
    fn original_wire(&self) -> &[u8] {
        self.original_wire()
    }
    fn request_sha256(&self) -> &[u8; 32] {
        self.request_sha256()
    }
    fn version(&self) -> &'static str {
        self.contract_version()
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

impl HomewalkAdmissionStore<'_> {
    /// Preflight current source policy and controller before HTTP input reads.
    /// The operation itself must recheck; this returns no reusable permit.
    pub(crate) async fn authorize_source_import(
        &mut self,
        secret: &CapabilitySecret,
    ) -> Result<(), Error> {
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
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        tx.commit().await.map_err(database)
    }

    /// Verify exact aa9 source material without MODEL, identity or Claim effects.
    /// Every successful retry reopens bytes and rechecks current provenance and
    /// consent. Permanent keys are shared with both historical import versions.
    /// # Errors
    /// Refuses unauthorized, invalid or conflicting commands. Missing/corrupt
    /// evidence produces typed pending/quarantine metadata. An ambiguous timeout
    /// must be reconciled with the same exact command and key.
    pub async fn reconcile_source_import(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
        owner: &mut NativeImportOwner,
    ) -> Result<Vec<u8>, Error> {
        self.reconcile_versioned_source(secret, key, wire, owner, SourceImportContract::Participant)
            .await
    }

    /// Verify only the explicitly installed personal source profile. No participant
    /// enrollment/corpus is required; current source/controller/evidence checks remain.
    /// # Errors
    /// Refuses other owners, mixed contracts, unauthorized or conflicting commands.
    pub async fn reconcile_personal_source_import(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
        owner: &mut NativeImportOwner,
    ) -> Result<Vec<u8>, Error> {
        self.reconcile_versioned_source(secret, key, wire, owner, SourceImportContract::Personal)
            .await
    }

    async fn reconcile_versioned_source(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
        owner: &mut NativeImportOwner,
        contract: SourceImportContract,
    ) -> Result<Vec<u8>, Error> {
        owner.require_writable()?;
        if owner.source_import_contract() != contract {
            return Err(Error::AccessDenied);
        }
        tokio::time::timeout(
            Duration::from_secs(30),
            self.reconcile_source_only(secret, key, wire, owner, contract),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    async fn reconcile_source_only(
        &mut self,
        secret: &CapabilitySecret,
        key: &str,
        wire: &[u8],
        owner: &mut NativeImportOwner,
        contract: SourceImportContract,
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
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        let caller =
            authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::Import).await?;
        controller(caller.role())?;
        validate_key(key)?;
        let request = contract.decode_request(wire).map_err(contract_error)?;
        lock(&tx, &namespace_lock(&self.context)).await?;
        let id = reserve(&tx, &self.context, caller.actor_id(), key, &request).await?;
        let prior = match current(&tx, &self.context, id, &request).await? {
            Some(wire) => wire,
            None => {
                append(
                    &tx,
                    &self.context,
                    id,
                    HomewalkSourceImportReceipt {
                        contract_version: contract.version().into(),
                        import_id: id.as_bytes().to_vec(),
                        phase: Phase::Started as i32,
                        source_package_sha256: request.request().source_package_sha256.clone(),
                        request_sha256: request.request_sha256().to_vec(),
                        scope: Some(receipt_scope(&self.context)),
                        receipt_revision: 1,
                        ..HomewalkSourceImportReceipt::default()
                    },
                    &request,
                )
                .await?
            }
        };
        let mut next = request
            .decode_receipt(&prior, &receipt_scope(&self.context))
            .map_err(|_| Error::Database)?;
        let attempt = SourceImportAttempt {
            tx: &tx,
            context: &self.context,
            admission: &self.ledger.schema_admission,
            policy,
            access: ReviewAccess::Import(secret),
            wire,
            evidence: self.evidence.as_deref(),
        };
        let mut verified = None;
        let result = if matches!(
            Phase::try_from(next.phase),
            Ok(Phase::Started | Phase::EvidencePending | Phase::SourceVerified)
        ) {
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
            verified = owner.advance_source_receipt(&attempt, &mut next).await?;
            if next == before {
                prior
            } else {
                next.receipt_revision = next
                    .receipt_revision
                    .checked_add(1)
                    .ok_or(Error::Database)?;
                append(&tx, &self.context, id, next, &request).await?
            }
        } else {
            prior
        };
        if let Some(verified) = verified.as_ref() {
            owner.recheck_source_import(&attempt, verified).await?;
        } else {
            owner.recheck_failed_source_import(&attempt).await?;
        }
        authorize_in_transaction(&tx, &self.context, secret, CapabilityKind::Import).await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }

    /// Read source-only receipt history with current Import authorization.
    /// This metadata does not grant present use of source evidence.
    /// # Errors
    /// Refuses revoked/wrong-role grants or inconsistent retained bytes. Missing,
    /// hidden and other-version imports are indistinguishable.
    pub async fn get_source_import(
        &mut self,
        secret: &CapabilitySecret,
        id: Uuid,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.get_versioned_source_import(secret, id, SourceImportContract::Participant)
            .await
    }

    /// Read only personal source-import/v2 metadata with current Import access.
    /// # Errors
    /// Denies invalid/currently revoked access or inconsistent retained bytes.
    /// Absent, hidden and participant-version records remain indistinguishable.
    pub async fn get_personal_source_import(
        &mut self,
        secret: &CapabilitySecret,
        id: Uuid,
    ) -> Result<Option<Vec<u8>>, Error> {
        self.get_versioned_source_import(secret, id, SourceImportContract::Personal)
            .await
    }

    async fn get_versioned_source_import(
        &mut self,
        secret: &CapabilitySecret,
        id: Uuid,
        contract: SourceImportContract,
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
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        crate::homewalk::admission::review::recheck_review_access(
            &tx,
            &self.context,
            policy,
            ReviewAccess::Import(secret),
        )
        .await?;
        let row = tx.query_opt("SELECT request_wire,request_sha256 FROM engram.homewalk_imports WHERE import_id=$1 AND profile_sha256=$2 AND producer_namespace=$3 AND purpose=$4 AND contract_version=$5",
            &[&id, &&self.context.fingerprint[..], &self.context.producer.as_str(), &self.context.purpose.as_str(), &contract.version()]).await.map_err(database)?;
        let result = if let Some(row) = row {
            let wire: Vec<u8> = row.get(0);
            let request = contract
                .decode_request(&wire)
                .map_err(|_| Error::Database)?;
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
        crate::homewalk::admission::review::recheck_review_access(
            &tx,
            &self.context,
            policy,
            ReviewAccess::Import(secret),
        )
        .await?;
        tx.commit().await.map_err(database)?;
        Ok(result)
    }
}

async fn append(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
    mut receipt: HomewalkSourceImportReceipt,
    request: &ValidatedSourceImportRequest,
) -> Result<Vec<u8>, Error> {
    receipt.receipt_sha256.clear();
    let mut hash = Sha256::new();
    hash.update(request.receipt_hash_domain());
    hash.update(receipt.encode_to_vec());
    receipt.receipt_sha256 = hash.finalize().to_vec();
    store_receipt_wire(tx, context, id, receipt.encode_to_vec(), request).await
}

/// Read-only consumer loader; a source receipt never resumes native verification.
pub(in crate::homewalk::admission) async fn retained_source_import(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    id: Uuid,
    contract: SourceImportContract,
) -> Result<(Vec<u8>, HomewalkSourceImportReceipt), Error> {
    let row = tx.query_opt("SELECT request_wire,request_sha256 FROM engram.homewalk_imports WHERE import_id=$1 AND profile_sha256=$2 AND producer_namespace=$3 AND purpose=$4 AND contract_version=$5",
        &[&id, &&context.fingerprint[..], &context.producer.as_str(), &context.purpose.as_str(), &contract.version()]).await.map_err(database)?.ok_or(Error::AccessDenied)?;
    let wire: Vec<u8> = row.get(0);
    let request = contract
        .decode_request(&wire)
        .map_err(|_| Error::Database)?;
    if row.get::<_, Vec<u8>>(1) != request.request_sha256() {
        return Err(Error::Database);
    }
    let receipt_wire = current(tx, context, id, &request)
        .await?
        .ok_or(Error::Database)?;
    let receipt = request
        .decode_receipt(&receipt_wire, &receipt_scope(context))
        .map_err(|_| Error::Database)?;
    if receipt.phase != Phase::SourceVerified as i32 {
        return Err(Error::AccessDenied);
    }
    Ok((wire, receipt))
}
