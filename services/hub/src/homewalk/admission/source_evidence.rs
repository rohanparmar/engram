//! Fresh source-only evidence read over the configured canonical native owner.
use super::imports::retained_source_import;
use super::native::{database_time, SourceImportAttempt};
use super::postgres::authorize_in_transaction;
use super::review::ReviewAccess;
use super::{
    AuthorizedSource, CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error,
    HomewalkAdmissionStore, LocalHomewalkContext, NativeEvidenceReadError, NativeEvidenceSelection,
    NativeImportOwner, SourceImportEvidence,
};
use crate::events::{require_current_local_candidate, scope_transaction};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use std::time::Duration;
use tokio_postgres::{IsolationLevel, Transaction};

impl HomewalkAdmissionStore<'_> {
    /// Preflight both independent current read grants and source policy before HTTP input.
    /// No returned identity is reusable authorization for a subsequent read.
    pub(crate) async fn authorize_source_evidence(
        &mut self,
        memory: &CapabilitySecret,
        evidence: &CapabilitySecret,
    ) -> Result<(), Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        scope_transaction(&tx, &self.context.event_context(self.context.operator)?)
            .await
            .map_err(|_| Error::Database)?;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        principals(&tx, &self.context, policy, memory, evidence).await?;
        tx.commit().await.map_err(|_| Error::Database)
    }

    /// Retrieve only selected original MCAP messages from an exact source-only import.
    /// Current source policy, both same-actor grants, whole material, catalog and
    /// participant consent are rechecked before buffered bytes leave the transaction.
    /// No request, receipt, catalog binding, Entity or Claim is written by this read.
    /// # Errors
    /// Denies hidden/unsupported imports and changed or unavailable sources; bounded
    /// representation overflow is distinct from denial and unavailable storage.
    pub async fn read_source_import_evidence(
        &mut self,
        memory: &CapabilitySecret,
        evidence: &CapabilitySecret,
        selection: NativeEvidenceSelection,
        native: &mut NativeImportOwner,
    ) -> Result<SourceImportEvidence, NativeEvidenceReadError> {
        tokio::time::timeout(Duration::from_secs(30), async {
            let tx = self
                .ledger
                .client
                .build_transaction()
                .isolation_level(IsolationLevel::ReadCommitted)
                .start()
                .await
                .map_err(|_| Error::Database)?;
            scope_transaction(&tx, &self.context.event_context(self.context.operator)?)
                .await
                .map_err(|_| Error::Database)?;
            tx.batch_execute("SET LOCAL lock_timeout='5s'; SET LOCAL statement_timeout='10s'")
                .await
                .map_err(|_| Error::Database)?;
            let policy = self
                .ledger
                .local_candidate
                .as_ref()
                .ok_or(Error::InvalidConfiguration)?;
            let before = principals(&tx, &self.context, policy, memory, evidence).await?;
            let (wire, receipt) = retained_source_import(
                &tx,
                &self.context,
                selection.import,
                native.source_import_contract(),
            )
            .await?;
            let attempt = SourceImportAttempt {
                tx: &tx,
                context: &self.context,
                admission: &self.ledger.schema_admission,
                policy,
                access: ReviewAccess::MemoryRead(memory),
                wire: &wire,
                evidence: self.evidence.as_deref(),
            };
            let mut prepared = native
                .prepare_source_import(&attempt, Some(selection))
                .await?;
            native.recheck_source_import(&attempt, &prepared).await?;
            let current = retained_source_import(
                &tx,
                &self.context,
                selection.import,
                native.source_import_contract(),
            )
            .await?;
            if current != (wire.clone(), receipt.clone()) {
                return Err(Error::AccessDenied.into());
            }
            let checked_at = database_time(&tx).await?;
            native.recheck_source_import(&attempt, &prepared).await?;
            let after = principals(&tx, &self.context, policy, memory, evidence).await?;
            for (before, after) in [(&before.0, &after.0), (&before.1, &after.1)] {
                if before.actor_id() != after.actor_id()
                    || before.grant_id() != after.grant_id()
                    || before.role() != after.role()
                {
                    return Err(Error::AccessDenied.into());
                }
            }
            let output = prepared.take_evidence(checked_at, *policy.sha256(), &receipt)?;
            tx.commit().await.map_err(|_| Error::Database)?;
            Ok(output)
        })
        .await
        .map_err(|_| Error::Database)?
    }
}

async fn principals(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    memory: &CapabilitySecret,
    evidence: &CapabilitySecret,
) -> Result<(AuthorizedSource, AuthorizedSource), Error> {
    require_current_local_candidate(tx, &context.event_context(context.operator)?, policy)
        .await
        .map_err(|_| Error::AccessDenied)?;
    let memory = authorize_in_transaction(tx, context, memory, CapabilityKind::MemoryRead).await?;
    let evidence =
        authorize_in_transaction(tx, context, evidence, CapabilityKind::EvidenceRead).await?;
    if memory.actor_id() != evidence.actor_id()
        || memory.role() != evidence.role()
        || memory.grant_id() == evidence.grant_id()
    {
        return Err(Error::AccessDenied);
    }
    Ok((memory, evidence))
}
