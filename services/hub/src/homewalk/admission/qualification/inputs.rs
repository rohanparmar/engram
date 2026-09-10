//! Correlation of already owner-admitted typed sources. No caller role strings.

use std::collections::BTreeMap;

use engram_core::homewalk_review_inputs::{
    decode_observation_measurement, decode_predicate_teaching,
};
use engram_core::proto::{
    homewalk_predicate_teaching::TaughtValue, homewalk_world_candidate::ProposedValue,
    scalar_value::Value, EventEnvelope, HomewalkCandidateReference, HomewalkPredicateTeaching,
    HomewalkWorldCandidate, Scope,
};
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::super::review::RetainedReviews;
use super::super::HomewalkAdmissionError as Error;
use super::RetainedMeasurementSource;

pub(super) struct BoundInputs {
    pub(super) teachings: BTreeMap<String, Vec<HomewalkPredicateTeaching>>,
    pub(super) measurements: BTreeMap<String, Vec<RetainedMeasurementSource>>,
}

impl BoundInputs {
    /// Events must come from the fresh retained admission owner in this same tx.
    pub(super) fn from_sources(
        retained: &RetainedReviews,
        events: &BTreeMap<Vec<u8>, EventEnvelope>,
        scope: &Scope,
    ) -> Result<Self, Error> {
        let mut result = Self {
            teachings: BTreeMap::new(),
            measurements: BTreeMap::new(),
        };
        for event in events.values() {
            let payload = event.payload.as_ref().ok_or(Error::InvalidEnvelope)?;
            match payload.type_url.as_str() {
                "type.googleapis.com/engram.v1.HomewalkPredicateTeaching" => {
                    let teaching = decode_predicate_teaching(&payload.value)
                        .map_err(|_| Error::InvalidEnvelope)?;
                    let candidate = correlate(teaching.candidate.as_ref(), retained)?;
                    if teaching.scope.as_ref() != Some(scope)
                        || teaching.subject_external_id != candidate.subject_external_id
                        || teaching.predicate != candidate.predicate
                        || teaching.world_valid_time != candidate.world_valid_time
                        || teaching.source_evidence != candidate.source_evidence
                        || !same_value(&teaching, candidate)
                    {
                        return Err(Error::InvalidEnvelope);
                    }
                    result
                        .teachings
                        .entry(candidate.external_candidate_id.clone())
                        .or_default()
                        .push(teaching);
                }
                "type.googleapis.com/engram.v1.HomewalkObservationMeasurement" => {
                    let measurement = decode_observation_measurement(&payload.value)
                        .map_err(|_| Error::InvalidEnvelope)?;
                    let candidate = correlate(measurement.candidate.as_ref(), retained)?;
                    if measurement.source_evidence != candidate.source_evidence {
                        return Err(Error::InvalidEnvelope);
                    }
                    let actor = Uuid::from_slice(&event.source_actor_id)
                        .map_err(|_| Error::InvalidEnvelope)?;
                    result
                        .measurements
                        .entry(candidate.external_candidate_id.clone())
                        .or_default()
                        .push(RetainedMeasurementSource {
                            event_id: Uuid::from_slice(&event.event_id)
                                .map_err(|_| Error::InvalidEnvelope)?,
                            actor_id: actor,
                            measurement,
                        });
                }
                _ => {}
            }
        }
        Ok(result)
    }
}

fn correlate<'a>(
    reference: Option<&HomewalkCandidateReference>,
    retained: &'a RetainedReviews,
) -> Result<&'a HomewalkWorldCandidate, Error> {
    let reference = reference.ok_or(Error::InvalidEnvelope)?;
    let batch = retained.correlation().batch();
    let candidate = batch
        .candidates
        .iter()
        .find(|candidate| candidate.external_candidate_id == reference.external_candidate_id)
        .ok_or(Error::InvalidEnvelope)?;
    let inner = retained
        .request()
        .request()
        .import_request
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    if reference.source_session_id != batch.source_session_id
        || reference.source_package_sha256 != batch.source_package_sha256
        || reference.imported_revision != batch.imported_revision
        || reference.candidate_batch_event_id
            != retained.request().request().candidate_batch_event_id
        || reference.candidate_batch_sha256 != inner.reviewed_candidate_batch_sha256
        || reference.candidate_sha256 != Sha256::digest(candidate.encode_to_vec()).as_slice()
    {
        return Err(Error::InvalidEnvelope);
    }
    Ok(candidate)
}

fn same_value(teaching: &HomewalkPredicateTeaching, candidate: &HomewalkWorldCandidate) -> bool {
    match (
        teaching.taught_value.as_ref(),
        candidate.proposed_value.as_ref(),
    ) {
        (
            Some(TaughtValue::ExternalEntityValue(left)),
            Some(ProposedValue::ExternalEntityValue(right)),
        ) => left == right,
        (
            Some(TaughtValue::CanonicalEntityId(left)),
            Some(ProposedValue::CanonicalValue(right)),
        ) => {
            matches!(&right.value, Some(Value::EntityId(id)) if id == left)
        }
        _ => false,
    }
}
