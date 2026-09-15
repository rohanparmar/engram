//! Actual ancillary reads and identity effects remain in the import transaction.

use super::{
    consent_error, evidence_id, Error, EvidenceKind, EvidenceObject, HomewalkImportReceipt,
    HomewalkSourceSelection, Message, NativeImportAttempt, NativeImportOwner,
    NativeImportVerification, RetainedReviews, Uuid,
};
use crate::homewalk::identities::mapping::ReviewedNativeIdentity;
use crate::homewalk::identities::normalize_identity_evidence_in_transaction;
use engram_core::homewalk_review_inputs::{
    decode_observed_identity_declaration, review_input_schema_registrations,
};
use engram_core::proto::{
    HomewalkCandidateReference, HomewalkEntityMapping, HomewalkIdentitySlot,
    HomewalkObservedIdentityDeclaration, HomewalkObservedIdentityKind,
};
use sha2::{Digest, Sha256};

pub(super) struct AncillarySource {
    pub(super) source: HomewalkSourceSelection,
    pub(super) hash: Vec<u8>,
    pub(super) bytes: u64,
}

impl NativeImportOwner {
    pub(super) async fn apply_reviewed_mappings(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &mut NativeImportVerification,
        receipt: &mut HomewalkImportReceipt,
    ) -> Result<(), Error> {
        self.require_writable()?;
        let Some(owner) = self.mappings.as_ref() else {
            return Ok(());
        };
        owner.check_scope(attempt.context)?;
        owner.check_claim_profile(attempt.profile)?;
        let inputs = mapping_inputs(&verified.retained)?;
        charge_mapping_reads(verified, &inputs, self.limits.max_input_bytes, owner)?;
        let mut mappings = Vec::with_capacity(inputs.len());
        let mut claims = Vec::with_capacity(inputs.len());
        for input in &inputs {
            let (parent, ancillary) = selected_sources(verified, input)?;
            check_claim_sources(verified, input, owner)?;
            let object = source_object(&verified.retained, ancillary)?;
            if object.byte_size > self.limits.max_document_bytes.min(1_048_576) as u64 {
                return Err(Error::InvalidEnvelope);
            }
            let exact = verified
                .retained
                .exact_sources()
                .get(&ancillary.event_id)
                .ok_or(Error::AccessDenied)?;
            self.access
                .participant()?
                .check_current_in_transaction(
                    attempt.tx,
                    &verified.request,
                    verified.material.manifest(),
                )
                .await
                .map_err(consent_error)?;
            let raw = self
                .reader
                .read_ancillary_in_transaction(
                    attempt.tx,
                    &self.context,
                    ancillary,
                    &object.sha256,
                    object.byte_size,
                    exact,
                )
                .await
                .map_err(|_| Error::AccessDenied)?;
            self.access
                .participant()?
                .check_current_in_transaction(
                    attempt.tx,
                    &verified.request,
                    verified.material.manifest(),
                )
                .await
                .map_err(consent_error)?;
            check_native_observation(
                verified,
                input,
                parent,
                &object,
                raw.bytes(),
                self.limits.max_document_bytes.min(1_048_576),
                owner,
            )?;
            let selections = if owner.creates_claims() {
                input.review.source_evidence.as_slice()
            } else {
                std::slice::from_ref(parent)
            };
            let evidence = normalize_identity_evidence_in_transaction(
                attempt.tx,
                &self.context,
                verified.retained.exact_sources(),
                attempt.evidence.ok_or(Error::AccessDenied)?,
                selections,
            )
            .await
            .map_err(|_| Error::AccessDenied)?;
            let observation = evidence.get(parent).ok_or(Error::AccessDenied)?;
            let (mapping, claim) = owner
                .apply(
                    attempt.tx,
                    attempt.policy,
                    input,
                    observation,
                    &verified.retained,
                    owner.creates_claims().then_some(&evidence),
                )
                .await?;
            mappings.push(mapping);
            claims.extend(claim.map(|id| id.into_bytes().to_vec()));
            verified.ancillary.push(AncillarySource {
                source: ancillary.clone(),
                hash: object.sha256,
                bytes: object.byte_size,
            });
        }
        let retained_claims = owner.creates_claims().then_some(claims);
        record_mapping_receipt(verified, receipt, mappings, retained_claims)?;
        self.recheck(attempt, verified).await
    }

    pub(super) async fn recheck_mapping_sources(
        &self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &NativeImportVerification,
    ) -> Result<(), Error> {
        for source in &verified.ancillary {
            let exact = verified
                .retained
                .exact_sources()
                .get(&source.source.event_id)
                .ok_or(Error::AccessDenied)?;
            self.reader
                .recheck_in_transaction(
                    attempt.tx,
                    &self.context,
                    &source.source,
                    &source.hash,
                    source.bytes,
                    exact,
                )
                .await
                .map_err(|_| Error::AccessDenied)?;
        }
        if let Some(owner) = &self.mappings {
            owner.check_scope(attempt.context)?;
            for (id, _) in verified.retained.correlation().assessments() {
                owner
                    .recheck(
                        attempt.tx,
                        attempt.policy,
                        Uuid::from_slice(id).map_err(|_| Error::InvalidEnvelope)?,
                    )
                    .await?;
            }
        }
        Ok(())
    }
}

pub(super) fn check_native_observation(
    verified: &NativeImportVerification,
    input: &ReviewedNativeIdentity,
    parent: &HomewalkSourceSelection,
    object: &EvidenceObject,
    raw: &[u8],
    limit: usize,
    owner: &crate::homewalk::identities::NativeIdentityMappingOwner,
) -> Result<(), Error> {
    let binding = verified
        .material
        .bind_ar_anchor_consistency(
            raw,
            parent,
            &input.declaration.external_identity_id,
            HomewalkObservedIdentityKind::Object,
            limit,
        )
        .map_err(|_| Error::AccessDenied)?;
    let native_parent = verified
        .material
        .manifest()
        .artifacts()
        .iter()
        .find(|a| a.artifact_id() == binding.selected_parent().manifest_artifact_id)
        .ok_or(Error::AccessDenied)?;
    owner.check_privacy(binding.artifact().privacy_label(), object.privacy_class)?;
    owner.check_privacy(
        native_parent.privacy_label(),
        source_object(&verified.retained, parent)?.privacy_class,
    )
}

pub(super) fn source_object(
    retained: &RetainedReviews,
    selection: &HomewalkSourceSelection,
) -> Result<EvidenceObject, Error> {
    let event = retained
        .events()
        .get(&selection.event_id)
        .ok_or(Error::AccessDenied)?;
    if event.event_type != engram_core::event::EVIDENCE_OBJECT_EVENT_TYPE {
        return Err(Error::InvalidEnvelope);
    }
    EvidenceObject::decode(
        event
            .payload
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?
            .value
            .as_slice(),
    )
    .map_err(|_| Error::InvalidEnvelope)
}

pub(super) fn selected_sources<'a>(
    verified: &'a NativeImportVerification,
    input: &'a ReviewedNativeIdentity,
) -> Result<(&'a HomewalkSourceSelection, &'a HomewalkSourceSelection), Error> {
    let selected = &verified.material.assertion().members;
    let sources = &input.declaration.observed_sources;
    if sources.len() != 2 {
        return Err(Error::InvalidEnvelope);
    }
    let parent = sources
        .iter()
        .find(|s| selected.iter().any(|m| m.source.as_ref() == Some(*s)))
        .ok_or(Error::AccessDenied)?;
    let ancillary = sources
        .iter()
        .find(|s| *s != parent)
        .ok_or(Error::InvalidEnvelope)?;
    if selected
        .iter()
        .any(|m| m.source.as_ref() == Some(ancillary))
        || !input.review.source_evidence.contains(parent)
        || source_object(&verified.retained, parent)?.kind != EvidenceKind::Mcap as i32
        || source_object(&verified.retained, ancillary)?.kind != EvidenceKind::Document as i32
    {
        return Err(Error::AccessDenied);
    }
    Ok((parent, ancillary))
}

pub(super) fn mapping_inputs(
    retained: &RetainedReviews,
) -> Result<Vec<ReviewedNativeIdentity>, Error> {
    let request = retained.request().request();
    let inner = request
        .import_request
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let correlation = retained.correlation();
    let mut result = Vec::new();
    for (review_id, review) in correlation.reviews() {
        let candidate = correlation
            .batch()
            .candidates
            .iter()
            .find(|c| c.external_candidate_id == review.external_candidate_id)
            .ok_or(Error::InvalidEnvelope)?;
        let reference = HomewalkCandidateReference {
            source_session_id: inner.source_session_id.clone(),
            source_package_sha256: inner.source_package_sha256.clone(),
            imported_revision: inner.imported_revision,
            candidate_batch_event_id: request.candidate_batch_event_id.clone(),
            candidate_batch_sha256: inner.reviewed_candidate_batch_sha256.clone(),
            external_candidate_id: candidate.external_candidate_id.clone(),
            candidate_sha256: Sha256::digest(candidate.encode_to_vec()).to_vec(),
        };
        let declarations = retained
            .events()
            .iter()
            .filter(|(_, event)| {
                event.event_type == review_input_schema_registrations()[0].event_type
            })
            .map(|(id, event)| {
                Ok((
                    id,
                    decode_observed_identity_declaration(
                        &event.payload.as_ref().ok_or(Error::InvalidEnvelope)?.value,
                    )
                    .map_err(|_| Error::InvalidEnvelope)?,
                ))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let matches = declarations
            .into_iter()
            .filter(|(_, d)| {
                d.candidate.as_ref() == Some(&reference)
                    && d.slot == HomewalkIdentitySlot::Subject as i32
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            return Err(Error::AccessDenied);
        }
        let (id, declaration): (&Vec<u8>, HomewalkObservedIdentityDeclaration) =
            matches.into_iter().next().ok_or(Error::AccessDenied)?;
        if declaration.identity_kind != HomewalkObservedIdentityKind::Object as i32
            || declaration.external_identity_id != candidate.subject_external_id
        {
            return Err(Error::AccessDenied);
        }
        let assessments = correlation
            .assessments()
            .iter()
            .filter(|(_, a)| a.external_candidate_id == candidate.external_candidate_id)
            .collect::<Vec<_>>();
        if assessments.len() != 1 {
            return Err(Error::InvalidEnvelope);
        }
        result.push(ReviewedNativeIdentity {
            declaration_id: Uuid::from_slice(id).map_err(|_| Error::InvalidEnvelope)?,
            declaration,
            review_id: Uuid::from_slice(review_id).map_err(|_| Error::InvalidEnvelope)?,
            review: review.clone(),
            assessment_id: Uuid::from_slice(&assessments[0].0)
                .map_err(|_| Error::InvalidEnvelope)?,
            assessment: assessments[0].1.clone(),
        });
    }
    if result.is_empty() || result.len() > 256 {
        return Err(Error::InvalidEnvelope);
    }
    Ok(result)
}

pub(super) fn charge_mapping_reads(
    verified: &NativeImportVerification,
    inputs: &[ReviewedNativeIdentity],
    max_input_bytes: usize,
    owner: &crate::homewalk::identities::NativeIdentityMappingOwner,
) -> Result<usize, Error> {
    // Fail closed before any extra source I/O. Repeated original/MCAP reads
    // count against the same aggregate import budget, not a new allowance.
    let mut total = verified.input_bytes;
    for input in inputs {
        let extra = input.review.source_evidence.iter().filter(|source| {
            owner.creates_claims() && !input.declaration.observed_sources.contains(source)
        });
        for source in input.declaration.observed_sources.iter().chain(extra) {
            let object = source_object(&verified.retained, source)?;
            total = total
                .checked_add(usize::try_from(object.byte_size).map_err(|_| Error::InvalidEnvelope)?)
                .ok_or(Error::InvalidEnvelope)?;
            if total > max_input_bytes {
                return Err(Error::InvalidEnvelope);
            }
        }
    }
    Ok(total)
}

fn check_claim_sources(
    verified: &NativeImportVerification,
    input: &ReviewedNativeIdentity,
    owner: &crate::homewalk::identities::NativeIdentityMappingOwner,
) -> Result<(), Error> {
    if !owner.creates_claims() {
        return Ok(());
    }
    for source in &input.review.source_evidence {
        let member = verified
            .material
            .assertion()
            .members
            .iter()
            .find(|member| member.source.as_ref() == Some(source))
            .ok_or(Error::AccessDenied)?;
        let artifact = verified
            .material
            .manifest()
            .artifacts()
            .iter()
            .find(|artifact| artifact.artifact_id() == member.manifest_artifact_id)
            .ok_or(Error::AccessDenied)?;
        let object = source_object(&verified.retained, source)?;
        if object.kind != EvidenceKind::Mcap as i32 {
            return Err(Error::AccessDenied);
        }
        owner.check_privacy(artifact.privacy_label(), object.privacy_class)?;
    }
    Ok(())
}

fn record_mapping_receipt(
    verified: &mut NativeImportVerification,
    receipt: &mut HomewalkImportReceipt,
    mut mappings: Vec<HomewalkEntityMapping>,
    claims: Option<Vec<Vec<u8>>>,
) -> Result<(), Error> {
    if let Some(mut claims) = claims {
        claims.sort();
        claims.dedup();
        if !receipt.claim_ids.is_empty() && receipt.claim_ids != claims {
            return Err(Error::Conflict);
        }
        receipt.claim_ids = claims;
    }
    mappings.sort_by(|a, b| {
        (&a.producer_namespace, &a.external_candidate_id)
            .cmp(&(&b.producer_namespace, &b.external_candidate_id))
    });
    receipt.entity_mappings = mappings;
    for source in &verified.ancillary {
        verified.evidence_ids.push(evidence_id(
            verified.retained.native_sources(),
            &source.source,
        )?);
    }
    verified.evidence_ids.sort();
    verified.evidence_ids.dedup();
    Ok(())
}
