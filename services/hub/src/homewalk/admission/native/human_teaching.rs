//! Consume a separate retained HUMAN source; never confer Review authority.

use engram_core::homewalk_profiles::WorldMemoryProfile;
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

use super::super::{
    human_teaching_resolution, imports::retained_native_import, review::recheck_review_controller,
};
use super::human_teaching_claim::{place, HumanClaimAppend};
use super::{
    CapabilitySecret, Error, HomewalkAdmissionStore, NativeImportAttempt, NativeImportOwner,
};
use crate::claims::ClaimAppendReceipt;
use crate::events::scope_transaction;

#[cfg(test)]
#[path = "human_teaching_vectors.rs"]
mod vectors;

impl HomewalkAdmissionStore<'_> {
    /// Consume an existing native import and an independently admitted assertion.
    /// The assertion is not part of the original import key or receipt.
    ///
    /// # Errors
    /// Refuses unavailable, stale, ambiguous or inexact source/current-use inputs.
    pub async fn append_native_human_teaching_claim(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        assertion_event_id: Uuid,
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
    ) -> Result<ClaimAppendReceipt, Error> {
        owner.require_writable()?;
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            Box::pin(self.consume_human_source(
                secret,
                import_id,
                assertion_event_id,
                profile,
                owner,
            )),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    async fn consume_human_source(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        assertion_event_id: Uuid,
        profile: &WorldMemoryProfile,
        owner: &mut NativeImportOwner,
    ) -> Result<ClaimAppendReceipt, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        let operator = self.context.event_context(self.context.operator)?;
        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        // Existing Import authorization precedes every protected lookup. The
        // independently retained HUMAN/Review source is attribution, not a grant.
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        let key = format!(
            "engram.native-human-normal-location-claim/v1/{}/{}/{}/{}",
            self.context.tenant_id(),
            self.context.site_id(),
            self.context.purpose(),
            assertion_event_id
        );
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            &[&key],
        )
        .await
        .map_err(|_| Error::Database)?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        let (wire, prior) = retained_native_import(&tx, &self.context, import_id).await?;
        let attempt = NativeImportAttempt {
            tx: &tx,
            context: &self.context,
            admission: &self.ledger.schema_admission,
            policy,
            access: crate::homewalk::admission::review::ReviewAccess::Import(secret),
            wire: &wire,
            profile,
            evidence: self.evidence.as_deref(),
        };
        let mut verified =
            owner
                .verify_sources(&attempt)
                .await
                .map_err(|failure| match failure {
                    super::NativeImportFailure::Admission(error) => error,
                    super::NativeImportFailure::Evidence(
                        super::EvidenceCatalogError::StorageUnavailable,
                    ) => Error::Database,
                    super::NativeImportFailure::Evidence(_) => Error::AccessDenied,
                })?;
        let source = human_teaching_resolution::resolve(
            &tx,
            &self.context,
            policy,
            assertion_event_id,
            &verified.retained,
        )
        .await?;
        let place = place(&source)?;
        let read = owner
            .read_human_mapping(&attempt, &mut verified, &source, &prior, place)
            .await?;
        let append = HumanClaimAppend {
            context: &self.context,
            import_id,
            request_sha256: verified.retained.request().request_sha256(),
            source: &source,
            input: &read.input,
            mapping: &read.mapping,
            resolution: read.resolution,
        };
        let receipt = append
            .append_as_source(&tx, &read.evidence, &operator)
            .await?;
        let current = human_teaching_resolution::resolve(
            &tx,
            &self.context,
            policy,
            assertion_event_id,
            &verified.retained,
        )
        .await?;
        if current.wire_sha256 != source.wire_sha256 {
            return Err(Error::AccessDenied);
        }
        owner
            .recheck_human_mapping(&attempt, &verified, &read, place)
            .await?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        owner.recheck(&attempt, &verified).await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(receipt)
    }
}
