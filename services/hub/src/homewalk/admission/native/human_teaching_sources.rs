//! Reopen exact native originals and existing mapping, with no identity/MODEL effects.

use engram_core::proto::{
    EvidenceObject, HomewalkEntityMapping, HomewalkImportReceipt, HomewalkSourceSelection,
};

use super::super::human_teaching_resolution::HumanTeachingSource;
use super::mapping::{
    check_native_observation, mapping_inputs, selected_sources, source_object, AncillarySource,
};
use super::{
    consent_error, Error, EvidenceKind, NativeImportAttempt, NativeImportOwner,
    NativeImportVerification, Uuid,
};
use crate::evidence::native_documents::VerifiedNativeAncillaryBytes;
use crate::homewalk::identities::mapping::ReviewedNativeIdentity;
use crate::homewalk::identities::{
    reopen_identity_evidence_in_transaction, NormalizedIdentityEvidence,
};

pub(super) struct HumanMappingRead {
    pub(super) input: ReviewedNativeIdentity,
    pub(super) mapping: HomewalkEntityMapping,
    pub(super) resolution: Uuid,
    pub(super) evidence: NormalizedIdentityEvidence,
    parent: HomewalkSourceSelection,
}

impl NativeImportOwner {
    pub(super) async fn read_human_mapping(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &mut NativeImportVerification,
        source: &HumanTeachingSource,
        receipt: &HomewalkImportReceipt,
        place: Uuid,
    ) -> Result<HumanMappingRead, Error> {
        let teaching = source
            .assertion
            .teaching
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let (input, mapping) = exact_mapping_input(verified, source, receipt)?;
        let owner = self.mappings.as_ref().ok_or(Error::AccessDenied)?;
        owner.check_scope(attempt.context)?;
        let (parent, ancillary) = selected_sources(verified, &input)?;
        let (parent, ancillary) = (parent.clone(), ancillary.clone());
        if !teaching.source_evidence.contains(&parent) {
            return Err(Error::AccessDenied);
        }
        charge_human_reads(
            verified,
            &teaching.source_evidence,
            &ancillary,
            self.limits.max_input_bytes,
            owner,
        )?;
        let object = source_object(&verified.retained, &ancillary)?;
        let raw = self
            .read_human_ancillary(attempt, verified, &ancillary, &object)
            .await?;
        let owner = self.mappings.as_ref().ok_or(Error::AccessDenied)?;
        check_native_observation(
            verified,
            &input,
            &parent,
            &object,
            raw.bytes(),
            self.limits.max_document_bytes.min(1_048_576),
            owner,
        )?;
        let evidence = reopen_identity_evidence_in_transaction(
            attempt.tx,
            &self.context,
            verified.retained.exact_sources(),
            attempt.evidence.ok_or(Error::AccessDenied)?,
            &teaching.source_evidence,
        )
        .await
        .map_err(|_| Error::AccessDenied)?
        .ok_or(Error::AccessDenied)?;
        owner
            .lock_identity_inputs(attempt.tx, std::slice::from_ref(&input))
            .await?;
        let observed =
            Uuid::from_slice(&mapping.observed_entity_id).map_err(|_| Error::Database)?;
        owner
            .require_human_claim_endpoints(attempt.tx, observed, place)
            .await?;
        let resolution = owner
            .require_existing_human_mapping(
                attempt.tx,
                attempt.policy,
                &input,
                evidence.get(&parent).ok_or(Error::AccessDenied)?,
                &verified.retained,
                &mapping,
            )
            .await?;
        verified.ancillary.push(AncillarySource {
            source: ancillary,
            hash: object.sha256,
            bytes: object.byte_size,
        });
        Ok(HumanMappingRead {
            input,
            mapping,
            resolution,
            evidence,
            parent,
        })
    }

    pub(super) async fn read_human_ancillary(
        &mut self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &NativeImportVerification,
        ancillary: &HomewalkSourceSelection,
        object: &EvidenceObject,
    ) -> Result<VerifiedNativeAncillaryBytes, Error> {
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
        Ok(raw)
    }

    pub(super) async fn recheck_human_mapping(
        &self,
        attempt: &NativeImportAttempt<'_, '_, '_>,
        verified: &NativeImportVerification,
        read: &HumanMappingRead,
        place: Uuid,
    ) -> Result<(), Error> {
        let owner = self.mappings.as_ref().ok_or(Error::AccessDenied)?;
        owner.check_scope(attempt.context)?;
        owner
            .require_human_claim_endpoints(
                attempt.tx,
                Uuid::from_slice(&read.mapping.observed_entity_id).map_err(|_| Error::Database)?,
                place,
            )
            .await?;
        let resolution = owner
            .require_existing_human_mapping(
                attempt.tx,
                attempt.policy,
                &read.input,
                read.evidence.get(&read.parent).ok_or(Error::AccessDenied)?,
                &verified.retained,
                &read.mapping,
            )
            .await?;
        if resolution != read.resolution {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }
}

fn exact_mapping_input(
    verified: &NativeImportVerification,
    source: &HumanTeachingSource,
    receipt: &HomewalkImportReceipt,
) -> Result<(ReviewedNativeIdentity, HomewalkEntityMapping), Error> {
    let reference = source
        .assertion
        .teaching
        .as_ref()
        .and_then(|teaching| teaching.candidate.as_ref())
        .ok_or(Error::InvalidEnvelope)?;
    let mut inputs = mapping_inputs(&verified.retained)?
        .into_iter()
        .filter(|input| input.review.external_candidate_id == reference.external_candidate_id);
    let input = inputs.next().ok_or(Error::AccessDenied)?;
    if inputs.next().is_some() {
        return Err(Error::AccessDenied);
    }
    let mut mappings = receipt
        .entity_mappings
        .iter()
        .filter(|mapping| mapping.external_candidate_id == reference.external_candidate_id);
    let mapping = mappings.next().ok_or(Error::AccessDenied)?.clone();
    if mappings.next().is_some() {
        return Err(Error::AccessDenied);
    }
    Ok((input, mapping))
}

fn charge_human_reads(
    verified: &NativeImportVerification,
    selections: &[HomewalkSourceSelection],
    ancillary: &HomewalkSourceSelection,
    maximum: usize,
    owner: &crate::homewalk::identities::NativeIdentityMappingOwner,
) -> Result<(), Error> {
    let mut total = verified.input_bytes;
    for selection in selections.iter().chain(std::iter::once(ancillary)) {
        let object = source_object(&verified.retained, selection)?;
        total = total
            .checked_add(usize::try_from(object.byte_size).map_err(|_| Error::InvalidEnvelope)?)
            .ok_or(Error::InvalidEnvelope)?;
        if total > maximum {
            return Err(Error::InvalidEnvelope);
        }
        if selection == ancillary {
            continue;
        }
        let member = verified
            .material
            .assertion()
            .members
            .iter()
            .find(|member| member.source.as_ref() == Some(selection))
            .ok_or(Error::AccessDenied)?;
        let artifact = verified
            .material
            .manifest()
            .artifacts()
            .iter()
            .find(|artifact| artifact.artifact_id() == member.manifest_artifact_id)
            .ok_or(Error::AccessDenied)?;
        if object.kind != EvidenceKind::Mcap as i32 {
            return Err(Error::AccessDenied);
        }
        owner.check_privacy(artifact.privacy_label(), object.privacy_class)?;
    }
    Ok(())
}
