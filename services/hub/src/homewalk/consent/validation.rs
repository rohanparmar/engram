//! Exact signed commands and verifier-bound native records, without authority I/O.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature, VerifyingKey};
use engram_core::homewalk_native_consent::{decode_consent_corpus, validate_authority_identity};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

use super::{historical, wire, ConsentError as Error, InstalledConsentAuthority};

pub(super) fn signed(
    authority: &InstalledConsentAuthority,
    key: &wire::Key,
    wire: &[u8],
    signature: &[u8],
) -> Result<(), Error> {
    if wire.is_empty() || wire.len() > 134_217_728 {
        return Err(Error::InvalidCommand);
    }
    let mut input = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
    input.extend(authority.sha256);
    input.extend((wire.len() as u64).to_be_bytes());
    input.extend(wire);
    let key = VerifyingKey::from_bytes(&super::hex::<32>(&key.public_key_hex)?)
        .map_err(|_| Error::AccessDenied)?;
    key.verify_strict(
        &input,
        &Signature::from_slice(signature).map_err(|_| Error::AccessDenied)?,
    )
    .map_err(|_| Error::AccessDenied)
}

pub(super) fn current_key(key: &wire::Key, now: DateTime<Utc>) -> Result<(), Error> {
    if now < super::timestamp(&key.not_before_utc)? || now >= super::timestamp(&key.not_after_utc)?
    {
        return Err(Error::AccessDenied);
    }
    Ok(())
}

pub(super) fn source_bytes(source: &wire::Source, maximum: usize) -> Result<Vec<u8>, Error> {
    super::uuid(&source.event_id)?;
    super::uuid(&source.evidence_id)?;
    if source.bytes_base64.len() > maximum.div_ceil(3) * 4 {
        return Err(Error::InvalidCommand);
    }
    let bytes = STANDARD
        .decode(&source.bytes_base64)
        .map_err(|_| Error::InvalidCommand)?;
    if bytes.is_empty() || bytes.len() > maximum || STANDARD.encode(&bytes) != source.bytes_base64 {
        return Err(Error::InvalidCommand);
    }
    Ok(bytes)
}

pub(super) fn enrollment(
    authority: &InstalledConsentAuthority,
    wire: &[u8],
    signature: &[u8],
) -> Result<(wire::EnrollmentCommand, Vec<u8>), Error> {
    signed(
        authority,
        &authority.profile.enrollment_key,
        wire,
        signature,
    )?;
    let mut body = historical::decode_enrollment(authority, wire)?;
    if body.imported_revision == 0
        || body.participant_authorities.is_empty()
        || body.participant_authorities.len() > 64
        || body.use_mappings.is_empty()
        || body.use_mappings.len() > 64
        || !super::token(&body.retention_policy_id)
    {
        return Err(Error::InvalidCommand);
    }
    super::uuid(&body.enrollment_id)?;
    super::hex::<32>(&body.manifest_sha256)?;
    super::hex::<32>(&body.deletion_policy_sha256)?;
    let corpus = source_bytes(&body.corpus, authority.profile.maximum_corpus_bytes)?;
    let coverage_bytes = source_bytes(&body.coverage, 1_048_576)?;
    let coverage = historical::decode_coverage(&mut body, &coverage_bytes)?;
    historical::check_coverage(authority, &body, &coverage)?;
    let document = check_corpus(&body, &corpus, authority.profile.maximum_corpus_bytes)?;
    let p = &authority.profile;
    let participants = body
        .participant_authorities
        .iter()
        .map(|a| a.participant_id.clone())
        .collect::<Vec<_>>();
    if coverage.training_permission != "DENIED"
        || coverage.enrollment_id != body.enrollment_id
        || coverage.tenant_id != p.tenant_id
        || coverage.site_id != p.site_id
        || coverage.receiver_actor_id != p.receiver_actor_id
        || coverage.enrollment_actor_id != p.enrollment_key.actor_id
        || coverage.native_tenant_id != body.native_tenant_id
        || coverage.native_site_id != body.native_site_id
        || coverage.native_session_id != body.native_session_id
        || coverage.imported_revision != body.imported_revision
        || coverage.manifest_sha256 != body.manifest_sha256
        || coverage.baseline_corpus_sha256 != sha_hex(&corpus)
        || coverage.participant_ids != participants
        || coverage.use_mappings != body.use_mappings
        || coverage.retention_policy_id != body.retention_policy_id
        || coverage.deletion_policy_sha256 != body.deletion_policy_sha256
    {
        return Err(Error::AccessDenied);
    }
    mappings(&body.use_mappings)?;
    let mut actors = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut material_bytes = coverage_bytes.len();
    for a in &body.participant_authorities {
        validate_authority_identity(
            &a.authority_id,
            &a.basis,
            &a.attestation_method,
            &a.participant_id,
            &body.native_site_id,
        )
        .map_err(|_| Error::InvalidCommand)?;
        a.key.validate()?;
        if !actors.insert(&a.key.actor_id)
            || !keys.insert(&a.key.public_key_hex)
            || [
                &p.enrollment_key.actor_id,
                &p.verifier_key.actor_id,
                &p.receiver_actor_id,
            ]
            .contains(&&a.key.actor_id)
            || [
                &p.enrollment_key.public_key_hex,
                &p.verifier_key.public_key_hex,
            ]
            .contains(&&a.key.public_key_hex)
        {
            return Err(Error::InvalidConfiguration);
        }
        let attestation = source_bytes(&a.attestation, 4 * 1_048_576)?;
        let verification = source_bytes(&a.verification, 1_048_576)?;
        material_bytes += attestation.len() + verification.len();
        if material_bytes > 32 * 1_048_576 {
            return Err(Error::InvalidCommand);
        }
        delegation(&body, a, &verification, &attestation)?;
    }
    historical::check_attestations(authority, &body, &document)?;
    Ok((body, corpus))
}

fn delegation(
    body: &wire::EnrollmentCommand,
    a: &wire::ParticipantAuthority,
    verification: &[u8],
    attestation: &[u8],
) -> Result<(), Error> {
    let v: wire::Delegation =
        serde_json::from_slice(verification).map_err(|_| Error::InvalidCommand)?;
    if v.contract_version != "engram.current-consent-delegation/v1"
        || v.enrollment_id != body.enrollment_id
        || v.native_tenant_id != body.native_tenant_id
        || v.native_site_id != body.native_site_id
        || v.native_session_id != body.native_session_id
        || v.participant_id != a.participant_id
        || v.authority_id != a.authority_id
        || v.basis != a.basis
        || v.attestation_method != a.attestation_method
        || v.attestation_sha256 != sha_hex(attestation)
        || v.signer_actor_id != a.key.actor_id
        || v.signer_public_key_hex != a.key.public_key_hex
        || v.assertions != ["EXPLICIT_CONSENT", "EXPLICIT_REVOCATION"]
    {
        return Err(Error::AccessDenied);
    }
    Ok(())
}

fn mappings(mappings: &[wire::UseMapping]) -> Result<(), Error> {
    let mut purposes = BTreeSet::new();
    for mapping in mappings {
        if !super::token(&mapping.engram_purpose)
            || !purposes.insert(&mapping.engram_purpose)
            || ![
                "BENCHMARK_SELECTION",
                "CAPTURE",
                "EXPORT",
                "MODEL_ACCESS",
                "PROCESSING",
                "RENDERING",
                "RETRIEVAL",
                "SUPPORT_PACKAGE",
            ]
            .contains(&mapping.operation.as_str())
            || ![
                "BENCHMARK",
                "CAPTURE",
                "DELETION",
                "EXPORT",
                "RECONSTRUCTION",
                "REVIEW",
                "SIMULATION",
                "SUPPORT",
            ]
            .contains(&mapping.native_purpose.as_str())
            || !mapping.zone_id.starts_with("zone:")
            || mapping.zone_id.len() > 96
            || !super::token(&mapping.zone_id)
        {
            return Err(Error::InvalidCommand);
        }
    }
    Ok(())
}

pub(super) fn check_corpus(
    enrollment: &wire::EnrollmentCommand,
    bytes: &[u8],
    maximum: usize,
) -> Result<Value, Error> {
    let checked = decode_consent_corpus(bytes, maximum).map_err(|_| Error::InvalidCommand)?;
    let participants = enrollment
        .participant_authorities
        .iter()
        .map(|p| p.participant_id.as_str())
        .collect::<Vec<_>>();
    if checked.tenant_id() != enrollment.native_tenant_id
        || checked.site_id() != enrollment.native_site_id
        || checked.session_id() != enrollment.native_session_id
        || checked.participant_ids().collect::<BTreeSet<_>>()
            != participants.iter().copied().collect()
        || !participants.windows(2).all(|p| p[0] < p[1])
    {
        return Err(Error::AccessDenied);
    }
    let document: Value = serde_json::from_slice(bytes).map_err(|_| Error::InvalidCommand)?;
    let original = historical::original_records(enrollment, &document, maximum)?;
    let mut current_grants = BTreeSet::new();
    // Proof bytes belong to the authority, not to each native record. Hash each
    // bounded proof once, including at the 4096-record native endpoints.
    let proofs = enrollment
        .participant_authorities
        .iter()
        .map(|a| {
            Ok((
                a.participant_id.as_str(),
                (
                    a,
                    sha_hex(&source_bytes(&a.attestation, 4 * 1_048_576)?),
                    sha_hex(&source_bytes(&a.verification, 1_048_576)?),
                ),
            ))
        })
        .collect::<Result<BTreeMap<_, _>, Error>>()?;
    for kind in ["consents", "revocations"] {
        for record in document[kind].as_array().ok_or(Error::InvalidCommand)? {
            let id = if kind == "consents" {
                "consent_id"
            } else {
                "revocation_id"
            };
            let key = (
                kind.into(),
                record[id].as_str().ok_or(Error::InvalidCommand)?.into(),
            );
            if original.get(&key) == Some(record) {
                continue;
            }
            if enrollment.historical_corpus.is_some() && kind == "consents" {
                let binding = enrollment
                    .current_grants
                    .iter()
                    .find(|binding| {
                        record["participant_id"] == binding.participant_id
                            && record["consent_id"] == binding.consent_id
                            && record["consent_record_sha256"] == binding.consent_record_sha256
                    })
                    .ok_or(Error::AccessDenied)?;
                if record["state"] != "GRANTED" || !current_grants.insert(&binding.participant_id) {
                    return Err(Error::AccessDenied);
                }
            }
            let (a, attestation_sha256, verification_sha256) = proofs
                .get(
                    record["participant_id"]
                        .as_str()
                        .ok_or(Error::AccessDenied)?,
                )
                .ok_or(Error::AccessDenied)?;
            if record["authority"]["authority_id"] != a.authority_id
                || record["authority"]["basis"] != a.basis
                || record["authority"]["attestation_method"] != a.attestation_method
                || record["authority"]["evidence_sha256"] != *attestation_sha256
                || record["authority"]["verification_receipt_sha256"] != *verification_sha256
                || (kind == "consents"
                    && record["retention"]["policy_id"] != enrollment.retention_policy_id)
            {
                return Err(Error::AccessDenied);
            }
        }
    }
    if enrollment.historical_corpus.is_some()
        && current_grants.len() != enrollment.current_grants.len()
    {
        return Err(Error::AccessDenied);
    }
    Ok(document)
}

pub(super) fn sha_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        write!(&mut out, "{b:02x}").expect("String writing cannot fail");
    }
    out
}
