//! Explicit original history plus authenticated current intent, never a reset.

use super::{validation, wire as common, ConsentError as Error, InstalledConsentAuthority};
use crate::homewalk::native_profile::NativeProfile;
use engram_core::homewalk_native_consent::decode_consent_corpus;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) mod wire;

pub(super) fn decode_enrollment(
    authority: &InstalledConsentAuthority,
    exact: &[u8],
) -> Result<common::EnrollmentCommand, Error> {
    // Dispatch only on the original discriminator; each selected decoder reads
    // the original bytes again and rejects unknown/duplicate fields at all levels.
    #[derive(Deserialize)]
    struct Version {
        contract_version: String,
    }
    let version: Version = serde_json::from_slice(exact).map_err(|_| Error::InvalidCommand)?;
    match version.contract_version.as_str() {
        "engram.current-consent-enrollment/v1" => {
            serde_json::from_slice(exact).map_err(|_| Error::InvalidCommand)
        }
        "engram.current-consent-enrollment/v2"
            if authority.native_profile() == NativeProfile::App2271d48 =>
        {
            serde_json::from_slice::<wire::EnrollmentInput>(exact)
                .map(wire::EnrollmentInput::into_command)
                .map_err(|_| Error::InvalidCommand)
        }
        _ => Err(Error::InvalidCommand),
    }
}

pub(super) fn decode_coverage(
    body: &mut common::EnrollmentCommand,
    exact: &[u8],
) -> Result<common::CoverageAgreement, Error> {
    if body.historical_corpus.is_none() {
        return serde_json::from_slice(exact).map_err(|_| Error::InvalidCommand);
    }
    let coverage: wire::CoverageInput =
        serde_json::from_slice(exact).map_err(|_| Error::InvalidCommand)?;
    let coverage = coverage.into_agreement();
    body.current_grants.clone_from(
        &coverage
            .historical
            .as_ref()
            .ok_or(Error::InvalidCommand)?
            .current_grants,
    );
    Ok(coverage)
}

pub(super) fn check_coverage(
    authority: &InstalledConsentAuthority,
    body: &common::EnrollmentCommand,
    coverage: &common::CoverageAgreement,
) -> Result<(), Error> {
    if let Some(source) = &body.historical_corpus {
        let binding = coverage.historical.as_ref().ok_or(Error::AccessDenied)?;
        if body.contract_version != "engram.current-consent-enrollment/v2"
            || coverage.contract_version != "engram.current-consent-coverage/v2"
            || coverage.coverage_protocol != "engram.current-consent-owner/v2"
            || binding.authority_profile_sha256 != hex_profile(authority)
            || binding.historical_corpus_sha256
                != validation::sha_hex(&validation::source_bytes(
                    source,
                    authority.profile.maximum_corpus_bytes,
                )?)
            || binding.current_grants.len() != body.participant_authorities.len()
            || binding
                .current_grants
                .iter()
                .map(|g| &g.participant_id)
                .ne(body
                    .participant_authorities
                    .iter()
                    .map(|p| &p.participant_id))
        {
            return Err(Error::AccessDenied);
        }
    } else if body.contract_version != "engram.current-consent-enrollment/v1"
        || coverage.contract_version != "engram.current-consent-coverage/v1"
        || coverage.coverage_protocol != "engram.current-consent-owner/v1"
    {
        return Err(Error::AccessDenied);
    }
    Ok(())
}

fn hex_profile(authority: &InstalledConsentAuthority) -> String {
    use std::fmt::Write as _;
    authority
        .sha256
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            write!(out, "{byte:02x}").expect("String write");
            out
        })
}

pub(super) fn original_records(
    body: &common::EnrollmentCommand,
    current: &Value,
    maximum: usize,
) -> Result<BTreeMap<(String, String), Value>, Error> {
    let Some(source) = &body.historical_corpus else {
        return Ok(BTreeMap::new());
    };
    let exact = validation::source_bytes(source, maximum)?;
    decode_consent_corpus(&exact, maximum).map_err(|_| Error::InvalidCommand)?;
    let original: Value = serde_json::from_slice(&exact).map_err(|_| Error::InvalidCommand)?;
    if original["participants"] != current["participants"] {
        return Err(Error::AccessDenied);
    }
    let mut records = BTreeMap::new();
    for (kind, id) in [("consents", "consent_id"), ("revocations", "revocation_id")] {
        let mut candidates = BTreeMap::new();
        for record in current[kind].as_array().ok_or(Error::InvalidCommand)? {
            let key = record[id].as_str().ok_or(Error::InvalidCommand)?;
            if candidates.insert(key, record).is_some() {
                return Err(Error::AccessDenied);
            }
        }
        for record in original[kind].as_array().ok_or(Error::InvalidCommand)? {
            let record_id = record[id].as_str().ok_or(Error::InvalidCommand)?;
            let key = (kind.into(), record_id.into());
            if candidates.get(record_id).copied() != Some(record)
                || records.insert(key, record.clone()).is_some()
            {
                return Err(Error::AccessDenied);
            }
        }
    }
    Ok(records)
}

pub(super) fn check_attestations(
    authority: &InstalledConsentAuthority,
    body: &common::EnrollmentCommand,
    corpus: &Value,
) -> Result<(), Error> {
    let Some(historical) = &body.historical_corpus else {
        return Ok(());
    };
    let history_sha = validation::sha_hex(&validation::source_bytes(
        historical,
        authority.profile.maximum_corpus_bytes,
    )?);
    for person in &body.participant_authorities {
        let attestation_bytes = validation::source_bytes(&person.attestation, 4 * 1_048_576)?;
        let attestation: wire::Attestation =
            serde_json::from_slice(&attestation_bytes).map_err(|_| Error::InvalidCommand)?;
        let binding = body
            .current_grants
            .iter()
            .find(|g| g.participant_id == person.participant_id)
            .ok_or(Error::AccessDenied)?;
        let grant = corpus["consents"]
            .as_array()
            .ok_or(Error::InvalidCommand)?
            .iter()
            .find(|g| {
                g["consent_id"] == binding.consent_id
                    && g["consent_record_sha256"] == binding.consent_record_sha256
            })
            .ok_or(Error::AccessDenied)?;
        if attestation.contract_version != "engram.current-consent-attestation/v2"
            || attestation.authority_profile_sha256 != hex_profile(authority)
            || attestation.enrollment_id != body.enrollment_id
            || attestation.imported_revision != body.imported_revision
            || attestation.manifest_sha256 != body.manifest_sha256
            || attestation.historical_corpus_sha256 != history_sha
            || attestation.controller_key != person.key
            || attestation.use_mappings != body.use_mappings
            || attestation.deletion_policy_sha256 != body.deletion_policy_sha256
            || attestation.training_permission != "DENIED"
            || attestation.assertions != ["EXPLICIT_CONSENT", "EXPLICIT_REVOCATION"]
            || binding.attestation_sha256 != validation::sha_hex(&attestation_bytes)
            || binding.delegation_sha256
                != validation::sha_hex(&validation::source_bytes(&person.verification, 1_048_576)?)
            || grant["authority"]["evidence_sha256"] != binding.attestation_sha256
            || grant["authority"]["verification_receipt_sha256"] != binding.delegation_sha256
            || grant["participant_id"] != person.participant_id
            || grant["state"] != "GRANTED"
        {
            return Err(Error::AccessDenied);
        }
        let mut intent = grant.clone();
        let object = intent.as_object_mut().ok_or(Error::InvalidCommand)?;
        object.remove("consent_record_sha256");
        object.remove("operation_receipt_sha256");
        let object = intent["authority"]
            .as_object_mut()
            .ok_or(Error::InvalidCommand)?;
        object.remove("evidence_sha256");
        object.remove("verification_receipt_sha256");
        if serde_json::to_value(attestation.current_grant_intent)
            .map_err(|_| Error::InvalidCommand)?
            != intent
        {
            return Err(Error::AccessDenied);
        }
    }
    Ok(())
}
