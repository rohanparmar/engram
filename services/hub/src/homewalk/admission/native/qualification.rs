//! Reopen a retained native import for report-only canonical identity checks.
use super::mapping::{
    check_native_observation, mapping_inputs, selected_sources, source_object, AncillarySource,
};
use super::{
    database_time, CapabilitySecret, Duration, Error, EvidenceCatalogError, ExactTimestamp,
    HomewalkAdmissionStore, HomewalkImportReceipt, NativeImportAttempt, NativeImportFailure,
    NativeImportOwner, NativeImportVerification, Uuid, WorldMemoryProfile,
};
use crate::events::scope_transaction;
use crate::homewalk::admission::imports::retained_native_import;
use crate::homewalk::admission::qualification::{
    assemble_qualification,
    evidence::{native_member_bytes_match, QualifiedEvidence},
    identity::{self, CandidateIdentityCheck, IdentityCheckState, NativeReviewQualification},
};
use crate::homewalk::admission::review::recheck_review_controller;
use crate::homewalk::identities::{
    reopen_identity_evidence_in_transaction, NormalizedIdentityEvidence,
};
use engram_validators::homewalk_demo::Reason;
use tokio_postgres::IsolationLevel;

impl HomewalkAdmissionStore<'_> {
    /// Report current SUBJECT/OBJECT identity from an existing native import.
    /// No missing canonical state is created; no result is a use/Claim permit.
    /// `at` evaluates candidate world time; identity currentness uses database time.
    /// # Errors
    /// Denies stale access, invalid lineage, missing native originals or storage failure.
    pub async fn qualify_native_reviews(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        profile: &WorldMemoryProfile,
        at: ExactTimestamp,
        owner: &mut NativeImportOwner,
    ) -> Result<NativeReviewQualification, Error> {
        tokio::time::timeout(
            Duration::from_secs(30),
            self.qualify_native_current(secret, import_id, profile, at, owner),
        )
        .await
        .map_err(|_| Error::Database)?
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one transaction keeps source checks, canonical locks, final rechecks and commit visibly ordered"
    )]
    async fn qualify_native_current(
        &mut self,
        secret: &CapabilitySecret,
        import_id: Uuid,
        profile: &WorldMemoryProfile,
        at: ExactTimestamp,
        owner: &mut NativeImportOwner,
    ) -> Result<NativeReviewQualification, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        let operator = self
            .context
            .event_context(self.context.operator_actor_id())?;
        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        let (wire, receipt) = retained_native_import(&tx, &self.context, import_id).await?;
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
                    NativeImportFailure::Admission(e) => e,
                    NativeImportFailure::Evidence(EvidenceCatalogError::StorageUnavailable) => {
                        Error::Database
                    }
                    NativeImportFailure::Evidence(_) => Error::AccessDenied,
                })?;

        let inputs = mapping_inputs(&verified.retained)?;
        owner
            .read_identity_originals(&attempt, &mut verified, &inputs)
            .await?;

        let source_checks = owner
            .reopen_qualification_evidence(&attempt, &verified)
            .await?;

        let checks = owner
            .current_identities(
                &attempt,
                &verified,
                &inputs,
                &receipt,
                source_checks.normalized.as_ref(),
            )
            .await?;

        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        owner.recheck(&attempt, &verified).await?;
        let current = owner
            .current_identities(
                &attempt,
                &verified,
                &inputs,
                &receipt,
                source_checks.normalized.as_ref(),
            )
            .await?;
        if checks != current {
            return Err(Error::AccessDenied);
        }
        scope_transaction(&tx, &operator)
            .await
            .map_err(|_| Error::Database)?;
        owner.recheck(&attempt, &verified).await?;
        recheck_review_controller(&tx, &self.context, policy, secret).await?;
        let checked_at = database_time(&tx).await?;
        let mut qualification = assemble_qualification(
            &self.context,
            policy,
            &verified.retained,
            source_checks,
            profile,
            at,
            None,
        )?;
        identity::compose(
            &mut qualification,
            &verified.retained.correlation().batch().candidates,
            &checks,
        );
        let result = NativeReviewQualification {
            qualification,
            import: import_id,
            checked_at,
            identities: checks,
        };
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(result)
    }
}

impl NativeImportOwner {
    pub(super) async fn read_identity_originals(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &mut NativeImportVerification,
        inputs: &[crate::homewalk::identities::mapping::ReviewedNativeIdentity],
    ) -> Result<(), Error> {
        let mut bytes = verified.input_bytes;
        for selection in verified
            .retained
            .correlation()
            .source_selections()
            .iter()
            .chain(
                inputs
                    .iter()
                    .map(|i| selected_sources(verified, i).map(|(_, a)| a))
                    .collect::<Result<Vec<_>, _>>()?,
            )
        {
            bytes = bytes
                .checked_add(
                    usize::try_from(source_object(&verified.retained, selection)?.byte_size)
                        .map_err(|_| Error::InvalidEnvelope)?,
                )
                .ok_or(Error::InvalidEnvelope)?;
            if bytes > self.limits.max_input_bytes {
                return Err(Error::InvalidEnvelope);
            }
        }
        verified.input_bytes = bytes;
        let Some(mapping_owner) = &self.mappings else {
            return Ok(());
        };
        mapping_owner.check_scope(attempt.context)?;
        for input in inputs {
            let (parent, ancillary) = selected_sources(verified, input)?;
            let (parent, ancillary) = (parent.clone(), ancillary.clone());
            let object = source_object(&verified.retained, &ancillary)?;
            let raw = self
                .read_human_ancillary(attempt, verified, &ancillary, &object)
                .await?;
            check_native_observation(
                verified,
                input,
                &parent,
                &object,
                raw.bytes(),
                self.limits.max_document_bytes.min(1_048_576),
                self.mappings.as_ref().ok_or(Error::AccessDenied)?,
            )?;
            verified.ancillary.push(AncillarySource {
                source: ancillary,
                hash: object.sha256,
                bytes: object.byte_size,
            });
        }
        Ok(())
    }

    pub(super) async fn reopen_qualification_evidence(
        &self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &NativeImportVerification,
    ) -> Result<QualifiedEvidence, Error> {
        let catalog = attempt.evidence.ok_or(Error::AccessDenied)?;
        match reopen_identity_evidence_in_transaction(
            attempt.tx,
            &self.context,
            verified.retained.exact_sources(),
            catalog,
            verified.retained.correlation().source_selections(),
        )
        .await
        {
            Ok(Some(normalized)) => {
                if !native_member_bytes_match(&verified.retained, &normalized)
                    .map_err(|_| Error::AccessDenied)?
                {
                    return Err(Error::AccessDenied);
                }
                Ok(QualifiedEvidence {
                    normalized: Some(normalized),
                    reason: Reason::SourceEvidenceVerified,
                })
            }
            Ok(None) => Ok(QualifiedEvidence {
                normalized: None,
                reason: Reason::SourceEvidenceUnavailable,
            }),
            Err(EvidenceCatalogError::StorageUnavailable) => Err(Error::Database),
            Err(_) => Err(Error::AccessDenied),
        }
    }

    pub(super) async fn current_identities(
        &self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &NativeImportVerification,
        inputs: &[crate::homewalk::identities::mapping::ReviewedNativeIdentity],
        receipt: &HomewalkImportReceipt,
        normalized: Option<&NormalizedIdentityEvidence>,
    ) -> Result<Vec<CandidateIdentityCheck>, Error> {
        if let Some(owner) = &self.mappings {
            owner.lock_identity_reads(attempt.tx, inputs).await?;
        }
        let mut checks = Vec::new();
        for input in inputs {
            let mut mappings = receipt
                .entity_mappings
                .iter()
                .filter(|m| m.external_candidate_id == input.review.external_candidate_id);
            let mapping = mappings.next();
            if mappings.next().is_some() {
                return Err(Error::AccessDenied);
            }
            let (parent, _) = selected_sources(verified, input)?;
            let mut review_hypothesis = None;
            let (state, current) = if let (Some(owner), Some(observation)) =
                (&self.mappings, normalized.and_then(|e| e.get(parent)))
            {
                let result = owner
                    .read_current_mapping(
                        attempt.tx,
                        attempt.policy,
                        input,
                        observation,
                        &verified.retained,
                        mapping,
                    )
                    .await?;
                if result.0 != IdentityCheckState::Unavailable {
                    let retained = mapping.ok_or(Error::AccessDenied)?;
                    review_hypothesis = Some(
                        uuid::Uuid::from_slice(&retained.identity_hypothesis_id)
                            .map_err(|_| Error::AccessDenied)?,
                    );
                }
                result
            } else {
                (
                    match engram_core::proto::HomewalkReviewDecision::try_from(
                        input.review.decision,
                    ) {
                        Ok(engram_core::proto::HomewalkReviewDecision::Reject) => {
                            IdentityCheckState::Rejected
                        }
                        Ok(engram_core::proto::HomewalkReviewDecision::Unresolved) => {
                            IdentityCheckState::Unresolved
                        }
                        _ => IdentityCheckState::Unavailable,
                    },
                    None,
                )
            };
            checks.push(CandidateIdentityCheck {
                candidate: input
                    .declaration
                    .candidate
                    .clone()
                    .ok_or(Error::InvalidEnvelope)?,
                external_identity: input.declaration.external_identity_id.clone(),
                sources: input.declaration.observed_sources.clone(),
                state,
                current,
                review_hypothesis,
            });
        }
        checks.sort_by(|a, b| a.candidate_id().cmp(b.candidate_id()));
        Ok(checks)
    }
}
