//! Private native read batch. Preparation finishes receiver I/O before held locks.
use super::mapping::mapping_inputs;
use super::{
    Error, HomewalkImportReceipt, LocalHomewalkContext, NativeImportAttempt, NativeImportOwner,
    NativeImportVerification, ReviewAccess, Uuid, WorldMemoryProfile,
};
use crate::events::scope_transaction;
use crate::homewalk::admission::imports::{retained_native_import, ImportEvidenceVerifier};
use crate::homewalk::admission::qualification::{assemble_qualification, identity};
use crate::homewalk::admission::{CapabilitySecret, MeasurementProfile, NativeReviewQualification};
use crate::homewalk::identities::mapping::ReviewedNativeIdentity;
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
    identities: Vec<ReviewedNativeIdentity>,
}
impl NativeReadBatch {
    pub(in crate::homewalk::admission) fn take_evidence(
        &mut self,
        at: engram_core::claim::ExactTimestamp,
        policy: [u8; 32],
    ) -> Result<crate::homewalk::admission::NativeSourceEvidence, Error> {
        if self.0.len() != 1 {
            return Err(Error::AccessDenied);
        }
        let prepared = &mut self.0[0];
        let evidence = prepared
            .verified
            .selected_evidence
            .take()
            .ok_or(Error::AccessDenied)?;
        Ok(evidence.finish(
            at,
            *prepared.verified.retained.request().request_sha256(),
            policy,
        ))
    }
}
impl NativeImportOwner {
    pub(in crate::homewalk::admission) async fn prepare_read_candidates(
        &mut self,
        tx: &Transaction<'_>,
        context: &ReadSourceContext<'_, '_>,
        ids: &[Uuid],
    ) -> Result<NativeReadBatch, Error> {
        self.prepare_evidence_candidates(tx, context, ids, None)
            .await
            .map_err(|error| match error {
                crate::homewalk::admission::NativeEvidenceReadError::Admission(error) => error,
                crate::homewalk::admission::NativeEvidenceReadError::ResourceLimit => {
                    Error::AccessDenied
                }
            })
    }

    pub(in crate::homewalk::admission) async fn prepare_evidence_candidates(
        &mut self,
        tx: &Transaction<'_>,
        context: &ReadSourceContext<'_, '_>,
        ids: &[Uuid],
        selected: Option<crate::homewalk::admission::NativeEvidenceSelection>,
    ) -> Result<NativeReadBatch, crate::homewalk::admission::NativeEvidenceReadError> {
        if ids.len() > 32 || ids.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(Error::InvalidEnvelope.into());
        }
        let mut prepared = Vec::with_capacity(ids.len());
        for id in ids {
            let (wire, receipt) = retained_native_import(tx, context.context, *id).await?;
            let mut verified = self
                .prepare_sources_selected(&context.attempt(tx, &wire), selected)
                .await
                .map_err(crate::homewalk::admission::NativeEvidenceReadError::from)?;
            // A measurement-only native import has no identity obligation. Once
            // signed declarations or canonical mapping receipts exist, parsing
            // remains strict: missing/mismatched identity lineage is not absence.
            let has_identity = !receipt.entity_mappings.is_empty()
                || verified.retained.events().values().any(|event| {
                    event.event_type
                        == engram_core::homewalk_review_inputs::review_input_schema_registrations()
                            [0]
                        .event_type
                });
            let identities = if has_identity {
                mapping_inputs(&verified.retained)?
            } else {
                Vec::new()
            };
            if !identities.is_empty() {
                self.read_identity_originals(
                    &context.attempt(tx, &wire),
                    &mut verified,
                    &identities,
                )
                .await?;
            }
            prepared.push(PreparedImport {
                id: *id,
                wire,
                receipt,
                verified,
                identities,
            });
        }
        Ok(NativeReadBatch(prepared))
    }

    // Buffered current-read explanation, never a source/Claim/projection permit.
    // Only reopen existing canonical normalization; reads must not create Segments.
    pub(in crate::homewalk::admission) async fn explain_read_candidates(
        &mut self,
        tx: &Transaction<'_>,
        context: &ReadSourceContext<'_, '_>,
        batch: &NativeReadBatch,
        measurements: Option<&MeasurementProfile>,
    ) -> Result<Vec<NativeReviewQualification>, Error> {
        let mut explanations = Vec::with_capacity(batch.0.len());
        let operator = context
            .context
            .event_context(context.context.operator_actor_id())?;
        for prepared in &batch.0 {
            if prepared.identities.is_empty() && measurements.is_none() {
                continue;
            }
            let attempt = context.attempt(tx, &prepared.wire);
            let evidence = self
                .reopen_qualification_evidence(&attempt, &prepared.verified)
                .await?;
            let checks = if prepared.identities.is_empty() {
                Vec::new()
            } else {
                let checks = self
                    .current_identities(
                        &attempt,
                        &prepared.verified,
                        &prepared.identities,
                        &prepared.receipt,
                        evidence.normalized.as_ref(),
                    )
                    .await?;
                scope_transaction(tx, &operator)
                    .await
                    .map_err(|_| Error::Database)?;
                self.recheck(&attempt, &prepared.verified).await?;
                let current = self
                    .current_identities(
                        &attempt,
                        &prepared.verified,
                        &prepared.identities,
                        &prepared.receipt,
                        evidence.normalized.as_ref(),
                    )
                    .await?;
                if checks != current {
                    return Err(Error::AccessDenied);
                }
                scope_transaction(tx, &operator)
                    .await
                    .map_err(|_| Error::Database)?;
                self.recheck(&attempt, &prepared.verified).await?;
                checks
            };
            let evaluated_at = super::database_time(tx).await?;
            let mut qualification = assemble_qualification(
                context.context,
                context.policy,
                &prepared.verified.retained,
                evidence,
                context.profile,
                evaluated_at,
                measurements,
            )?;
            identity::compose(
                &mut qualification,
                &prepared.verified.retained.correlation().batch().candidates,
                &checks,
            );
            explanations.push(NativeReviewQualification {
                qualification,
                import: prepared.id,
                checked_at: evaluated_at,
                identities: checks,
            });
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
