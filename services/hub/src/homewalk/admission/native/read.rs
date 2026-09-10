//! Private native read batch. Preparation finishes receiver I/O before held locks.
use super::{
    Error, HomewalkImportReceipt, LocalHomewalkContext, NativeImportAttempt, NativeImportFailure,
    NativeImportOwner, NativeImportVerification, ReviewAccess, Uuid, WorldMemoryProfile,
};
use crate::homewalk::admission::imports::{retained_native_import, ImportEvidenceVerifier};
use crate::homewalk::admission::qualification::assemble_qualification;
use crate::homewalk::admission::{CapabilitySecret, MeasurementProfile, ReviewQualification};
use engram_core::event::SchemaAdmission;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use tokio_postgres::Transaction;

pub(in crate::homewalk::admission) struct ReadSourceContext<'a, 'registry> {
    pub context: &'a LocalHomewalkContext,
    pub admission: &'a SchemaAdmission<'registry>,
    pub policy: &'a SourceAdmissionPolicySnapshot,
    pub secret: &'a CapabilitySecret,
    pub profile: &'a WorldMemoryProfile,
    pub evidence: Option<&'a dyn ImportEvidenceVerifier>,
}
impl<'registry> ReadSourceContext<'_, 'registry> {
    fn attempt<'a, 'tx>(
        &'a self,
        tx: &'a Transaction<'tx>,
        wire: &'a [u8],
    ) -> NativeImportAttempt<'a, 'tx, 'registry> {
        NativeImportAttempt {
            tx,
            context: self.context,
            admission: self.admission,
            policy: self.policy,
            access: ReviewAccess::MemoryRead(self.secret),
            wire,
            profile: self.profile,
            evidence: self.evidence,
        }
    }
}

// Never returned from the public consuming operation or usable without its owner.
pub(in crate::homewalk::admission) struct NativeReadBatch(Vec<PreparedImport>);
struct PreparedImport {
    id: Uuid,
    wire: Vec<u8>,
    receipt: HomewalkImportReceipt,
    verified: NativeImportVerification,
}
impl NativeImportOwner {
    pub(in crate::homewalk::admission) async fn prepare_read_candidates(
        &mut self,
        tx: &Transaction<'_>,
        context: &ReadSourceContext<'_, '_>,
        ids: &[Uuid],
    ) -> Result<NativeReadBatch, Error> {
        if ids.len() > 32 || ids.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(Error::InvalidEnvelope);
        }
        let mut prepared = Vec::with_capacity(ids.len());
        for id in ids {
            let (wire, receipt) = retained_native_import(tx, context.context, *id).await?;
            let verified = self
                .prepare_sources(&context.attempt(tx, &wire))
                .await
                .map_err(|failure| match failure {
                    NativeImportFailure::Admission(error) => error,
                    NativeImportFailure::Evidence(
                        super::EvidenceCatalogError::StorageUnavailable,
                    ) => Error::Database,
                    NativeImportFailure::Evidence(_) => Error::AccessDenied,
                })?;
            prepared.push(PreparedImport {
                id: *id,
                wire,
                receipt,
                verified,
            });
        }
        Ok(NativeReadBatch(prepared))
    }

    // Buffered current-read explanation, never a source/Claim/projection permit.
    // Only reopen existing canonical normalization; reads must not create Segments.
    pub(in crate::homewalk::admission) async fn explain_read_candidates(
        &self,
        tx: &Transaction<'_>,
        context: &ReadSourceContext<'_, '_>,
        batch: &NativeReadBatch,
        measurements: &MeasurementProfile,
    ) -> Result<Vec<(Uuid, ReviewQualification)>, Error> {
        let mut explanations = Vec::with_capacity(batch.0.len());
        for prepared in &batch.0 {
            let evidence = self
                .reopen_qualification_evidence(
                    &context.attempt(tx, &prepared.wire),
                    &prepared.verified,
                )
                .await?;
            let evaluated_at = super::database_time(tx).await?;
            let report = assemble_qualification(
                context.context,
                context.policy,
                &prepared.verified.retained,
                evidence,
                context.profile,
                evaluated_at,
                Some(measurements),
            )?;
            explanations.push((prepared.id, report));
        }
        Ok(explanations)
    }

    pub(in crate::homewalk::admission) async fn recheck_read_candidates(
        &mut self,
        tx: &Transaction<'_>,
        context: &ReadSourceContext<'_, '_>,
        batch: &NativeReadBatch,
    ) -> Result<(), Error> {
        for prepared in &batch.0 {
            let (wire, receipt) = retained_native_import(tx, context.context, prepared.id).await?;
            if wire != prepared.wire || receipt != prepared.receipt {
                return Err(Error::AccessDenied);
            }
            self.recheck(&context.attempt(tx, &prepared.wire), &prepared.verified)
                .await?;
        }
        Ok(())
    }
}
