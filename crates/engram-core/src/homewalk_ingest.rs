//! Closed source/model assertions. Shape validity confers no source trust,
//! model qualification, Claim acceptance, identity resolution or Authority.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Formatter};

use prost::Message;
use sha2::{Digest, Sha256};

use crate::homewalk_demo::{
    decode_closed, decode_import_request, ids, opaque_id, require, selections, uuid_v7,
    ContractError,
};
use crate::homewalk_operations::canonical_artifact;
use crate::proto::{
    homewalk_identity_probability::Candidate, HomewalkCandidateAssessment,
    HomewalkSourceVerification, HomewalkVerifiedImportRequest,
};

/// Unreleased additive inference-assessment profile; candidate v1 is unchanged.
pub const ASSESSMENT_VERSION: &str = "engram.homewalk-assessment/v1";
/// Native producer assertion version, not an independently verified Engram result.
pub const VERIFICATION_VERSION: &str = "engram.homewalk-source-verification/v1";
/// Exact original producer contract set; see the immutable full pin in C-02.
pub const NATIVE_PROFILE: &str = "homewalk-fceb11b-native-verification/v1";
/// Explicit additive source assertion version for the aa9 native profile.
pub const AA9_VERIFICATION_VERSION: &str = "engram.homewalk-source-verification/v2";
/// Exact aa9 producer contract set; it does not upgrade the original decoder.
pub const AA9_NATIVE_PROFILE: &str = "homewalk-aa9aad6-native-verification/v1";
/// Explicit unsigned app assertion; previous native profiles retain their decoders.
pub const APP_VERIFICATION_VERSION: &str = "engram.homewalk-source-verification/v3";
/// Fixed app producer contract set, not a claim of source or physical qualification.
pub const APP_NATIVE_PROFILE: &str = "homewalk-8f16d1b-app-verification/v1";
/// Explicit unsigned assertion for the separately installed 2271d48 app profile.
pub const APP_2271D48_VERIFICATION_VERSION: &str = "engram.homewalk-source-verification/v4";
/// Fixed 2271d48 producer pairing; the original app decoder remains unchanged.
pub const APP_2271D48_NATIVE_PROFILE: &str = "homewalk-2271d48-app-verification/v1";
/// Explicit personal assertion; older participant profiles retain their contracts.
pub const PERSONAL_VERIFICATION_VERSION: &str = "engram.homewalk-source-verification/v5";
/// Personal producer3def with separately pinned validator29ff; no current authority.
pub const PERSONAL_NATIVE_PROFILE: &str = "homewalk-3def75f-personal-verification/v1";
/// Exact successor assertion version; the original personal pair stays fixed.
pub const PERSONAL_B830C82_VERIFICATION_VERSION: &str = "engram.homewalk-source-verification/v6";
/// Explicit b830 producer pairing, never an arbitrary native revision.
pub const PERSONAL_B830C82_NATIVE_PROFILE: &str = "homewalk-b830c82-personal-verification/v1";
/// Unreleased bounded assertion; every older source pairing stays immutable.
pub const PERSONAL_BOUNDED_VERIFICATION_VERSION: &str = "engram.homewalk-source-verification/v7";
/// Exact producer22ba/validatorba715806 pairing, never arbitrary source qualification.
pub const PERSONAL_BOUNDED_NATIVE_PROFILE: &str =
    "homewalk-22ba9d8-personal-bounded-verification/v1";
/// New required import inputs; existing v1 commands and digests are unchanged.
pub const VERIFIED_IMPORT_VERSION: &str = "engram.homewalk-import/v2";
/// SHA-256 prefix for the unchanged receipt message with its digest omitted.
/// This versioned domain must never seal a v1 receipt.
pub const VERIFIED_IMPORT_RECEIPT_DOMAIN: &[u8] = b"ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V2\0";

/// Correlate a v2 receipt with the entire exact wrapper and trusted caller scope.
/// Verifies shape/hash/stage fields, not persistence, qualification or permission.
///
/// # Errors
/// Rejects v1/unknown versions, non-profile bytes, wrong request/scope/digest and
/// incomplete or conflicting stage effect declarations.
pub fn decode_verified_import_receipt(
    wire: &[u8],
    expected: &ValidatedVerifiedImportRequest,
    scope: &crate::proto::Scope,
) -> Result<crate::proto::HomewalkImportReceipt, ContractError> {
    crate::homewalk_demo::decode_receipt_profile(
        wire,
        expected
            .request()
            .import_request
            .as_ref()
            .ok_or(ContractError::InvalidArgument)?,
        expected.request_sha256(),
        scope,
        VERIFIED_IMPORT_VERSION,
        VERIFIED_IMPORT_RECEIPT_DOMAIN,
    )
}

/// Exact command shape/identity, not a source admission or durable stage receipt.
#[derive(Clone)]
pub struct ValidatedVerifiedImportRequest {
    request: HomewalkVerifiedImportRequest,
    wire: Vec<u8>,
    digest: [u8; 32],
}

impl Debug for ValidatedVerifiedImportRequest {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValidatedVerifiedImportRequest")
            .field("wire_len", &self.wire.len())
            .field("request", &"<redacted>")
            .field("digest", &"<redacted>")
            .finish()
    }
}

impl ValidatedVerifiedImportRequest {
    /// Immutable typed command; owner-side authorization remains required.
    #[must_use]
    pub const fn request(&self) -> &HomewalkVerifiedImportRequest {
        &self.request
    }

    /// Exact received bytes, never a reserialized signed Event.
    #[must_use]
    pub fn original_wire(&self) -> &[u8] {
        &self.wire
    }

    /// SHA-256 of the V2 request domain followed by the exact command bytes.
    #[must_use]
    pub const fn request_sha256(&self) -> &[u8; 32] {
        &self.digest
    }
}

/// Decode explicit native verification and assessment references. No v1 input
/// is silently upgraded, and no journal key or effect is reserved here.
///
/// # Errors
/// Rejects unsupported versions, invalid closed shape and unlisted/reused IDs.
pub fn decode_verified_import_request(
    wire: &[u8],
) -> Result<ValidatedVerifiedImportRequest, ContractError> {
    let value: HomewalkVerifiedImportRequest = decode_closed(wire)?;
    require(
        value.contract_version == VERIFIED_IMPORT_VERSION,
        ContractError::UnsupportedContract,
    )?;
    let request = value
        .import_request
        .as_ref()
        .ok_or(ContractError::InvalidArgument)?;
    decode_import_request(&request.encode_to_vec())?;
    check(
        uuid_v7(&value.source_verification_event_id)
            && uuid_v7(&value.candidate_batch_event_id)
            && ids(&value.candidate_assessment_event_ids),
    )?;
    let mut seen = BTreeSet::new();
    for id in [
        &value.source_verification_event_id,
        &value.candidate_batch_event_id,
    ]
    .into_iter()
    .chain(value.candidate_assessment_event_ids.iter())
    {
        check(seen.insert(id) && request.source_event_ids.binary_search(id).is_ok())?;
    }
    let mut digest = Sha256::new();
    digest.update(b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V2\0");
    digest.update(wire);
    Ok(ValidatedVerifiedImportRequest {
        request: value,
        wire: wire.to_vec(),
        digest: digest.finalize().into(),
    })
}

/// Decode separate native digest domains and explicit verification aspects.
/// This checks assertion shape only; even a valid assertion is not authorization
/// or proof that the original producer performed the referenced native checks.
///
/// # Errors
/// Rejects unknown wire, missing documents/aspects, conflicting member identities
/// and unsupported native/consumer profiles.
pub fn decode_source_verification(
    wire: &[u8],
) -> Result<HomewalkSourceVerification, ContractError> {
    decode_verification_profile(wire, VERIFICATION_VERSION, NATIVE_PROFILE)
}

/// Decode only the explicitly selected aa9 assertion profile. Shape validity
/// conveys no source authentication, native execution or current permission.
///
/// # Errors
/// Rejects unknown wire, incomplete identities and any other profile pairing.
pub fn decode_aa9_source_verification(
    wire: &[u8],
) -> Result<HomewalkSourceVerification, ContractError> {
    decode_verification_profile(wire, AA9_VERIFICATION_VERSION, AA9_NATIVE_PROFILE)
}

/// Decode the explicit unsigned app assertion with separately installed export
/// provenance. Shape validity grants neither native authenticity nor current access.
/// # Errors
/// Rejects other profile pairs, HMAC claims and all incomplete native assertions.
pub fn decode_app_source_verification(
    wire: &[u8],
) -> Result<HomewalkSourceVerification, ContractError> {
    let value = decode_verification_profile(wire, APP_VERIFICATION_VERSION, APP_NATIVE_PROFILE)?;
    check(
        value.authentication == crate::proto::HomewalkNativeAuthentication::NotConfigured as i32,
    )?;
    Ok(value)
}

/// Decode only the explicit unsigned 2271d48 pairing, without source authority.
/// # Errors
/// Rejects other profile pairs, native authentication substitution and invalid wire.
pub fn decode_app_2271d48_source_verification(
    wire: &[u8],
) -> Result<HomewalkSourceVerification, ContractError> {
    let value = decode_verification_profile(
        wire,
        APP_2271D48_VERIFICATION_VERSION,
        APP_2271D48_NATIVE_PROFILE,
    )?;
    check(
        value.authentication == crate::proto::HomewalkNativeAuthentication::NotConfigured as i32,
    )?;
    Ok(value)
}

fn decode_verification_profile(
    wire: &[u8],
    version: &str,
    profile: &str,
) -> Result<HomewalkSourceVerification, ContractError> {
    decode_verification_with_roles(wire, version, profile, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
}

fn decode_verification_with_roles(
    wire: &[u8],
    version: &str,
    profile: &str,
    document_roles: &[i32],
) -> Result<HomewalkSourceVerification, ContractError> {
    let value: HomewalkSourceVerification = decode_closed(wire)?;
    require(
        value.contract_version == version && value.native_profile == profile,
        ContractError::UnsupportedContract,
    )?;
    check(opaque_id(&value.source_session_id) && value.imported_revision > 0)?;
    for artifact in [&value.verifier_artifact, &value.export_policy] {
        canonical_artifact(artifact.as_ref().ok_or(ContractError::InvalidArgument)?)?;
    }
    check(
        [
            &value.archive_sha256,
            &value.manifest_self_sha256,
            &value.index_self_sha256,
            &value.logical_root_sha256,
            &value.content_merkle_root_sha256,
            &value.final_merkle_root_sha256,
            &value.tree_sha256,
            &value.seal_receipt_sha256,
            &value.verification_receipt_sha256,
        ]
        .iter()
        .all(|digest| digest.len() == 32)
            && value.archive_byte_count > 0
            && matches!(value.authentication, 1 | 2)
            && value.verified_aspects == [1, 2, 3, 4],
    )?;
    native_documents(&value, document_roles)?;
    native_members(&value)?;
    Ok(value)
}

/// Decode only the explicit personal assertion, never a participant-mode fallback.
/// # Errors
/// Rejects other pairs, HMAC claims, wrong document roles and invalid wire.
pub fn decode_personal_source_verification(
    wire: &[u8],
) -> Result<HomewalkSourceVerification, ContractError> {
    decode_personal_verification(wire, PERSONAL_VERIFICATION_VERSION, PERSONAL_NATIVE_PROFILE)
}

/// Decode only the separately registered b830 personal assertion.
/// # Errors
/// Rejects other pairs, HMAC claims, wrong document roles and invalid wire.
pub fn decode_personal_b830c82_source_verification(
    wire: &[u8],
) -> Result<HomewalkSourceVerification, ContractError> {
    decode_personal_verification(
        wire,
        PERSONAL_B830C82_VERIFICATION_VERSION,
        PERSONAL_B830C82_NATIVE_PROFILE,
    )
}

fn decode_personal_verification(
    wire: &[u8],
    version: &str,
    profile: &str,
) -> Result<HomewalkSourceVerification, ContractError> {
    let value = decode_verification_with_roles(
        wire,
        version,
        profile,
        &[1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13],
    )?;
    check(
        value.authentication == crate::proto::HomewalkNativeAuthentication::NotConfigured as i32,
    )?;
    Ok(value)
}

/// Decode only the separately selected bounded personal assertion.
/// # Errors
/// Rejects mixed profiles, HMAC claims, wrong document roles and invalid wire.
pub fn decode_personal_bounded_source_verification(
    wire: &[u8],
) -> Result<HomewalkSourceVerification, ContractError> {
    decode_personal_verification(
        wire,
        PERSONAL_BOUNDED_VERIFICATION_VERSION,
        PERSONAL_BOUNDED_NATIVE_PROFILE,
    )
}

fn native_documents(
    value: &HomewalkSourceVerification,
    roles: &[i32],
) -> Result<(), ContractError> {
    check(value.documents.len() == roles.len())?;
    let mut seen = BTreeSet::new();
    for (document, role) in value.documents.iter().zip(roles.iter().copied()) {
        check(
            document.role == role && document.exact_sha256.len() == 32 && document.byte_count > 0,
        )?;
        let source = document
            .source
            .as_ref()
            .ok_or(ContractError::InvalidArgument)?;
        selections(std::slice::from_ref(source))?;
        check(seen.insert((&source.event_id, source.evidence_ref_ordinal)))?;
    }
    let archive = &value.documents[0];
    check(
        archive.exact_sha256 == value.archive_sha256
            && archive.byte_count == value.archive_byte_count,
    )
}

/// Correlate native assertion identities with a validated v2 import. The caller
/// still must prove which admitted Event/actor supplied these payload bytes.
///
/// # Errors
/// Rejects malformed assertions or mismatched source, revision, exact hashes,
/// retained document Events and selected package-member evidence.
pub fn decode_import_verification(
    wire: &[u8],
    expected: &ValidatedVerifiedImportRequest,
) -> Result<HomewalkSourceVerification, ContractError> {
    let value = decode_source_verification(wire)?;
    let request = expected
        .request
        .import_request
        .as_ref()
        .ok_or(ContractError::InvalidArgument)?;
    require(
        value.source_session_id == request.source_session_id
            && value.imported_revision == request.imported_revision
            && value.archive_sha256 == request.source_package_sha256
            && value.documents[1].exact_sha256 == request.source_manifest_sha256
            && value
                .members
                .iter()
                .map(|member| member.source.as_ref())
                .eq(request.source_evidence.iter().map(Some))
            && value.documents.iter().all(|document| {
                document.source.as_ref().is_some_and(|source| {
                    request
                        .source_event_ids
                        .binary_search(&source.event_id)
                        .is_ok()
                })
            }),
        ContractError::DigestConflict,
    )?;
    Ok(value)
}

fn native_members(value: &HomewalkSourceVerification) -> Result<(), ContractError> {
    let sources = value
        .members
        .iter()
        .map(|member| member.source.clone().ok_or(ContractError::InvalidArgument))
        .collect::<Result<Vec<_>, _>>()?;
    selections(&sources)?;
    let mut members = BTreeMap::new();
    let documents: BTreeMap<_, _> = value
        .documents
        .iter()
        .filter_map(|document| {
            document.source.as_ref().map(|source| {
                (
                    (&source.event_id, source.evidence_ref_ordinal),
                    (&document.exact_sha256, document.byte_count),
                )
            })
        })
        .collect();
    for member in &value.members {
        check(
            opaque_id(&member.manifest_artifact_id)
                && member.exact_sha256.len() == 32
                && member.byte_count > 0,
        )?;
        let identity = (&member.exact_sha256, member.byte_count);
        check(
            members
                .entry(&member.manifest_artifact_id)
                .or_insert(identity)
                == &identity,
        )?;
        let source = member
            .source
            .as_ref()
            .ok_or(ContractError::InvalidArgument)?;
        check(
            documents
                .get(&(&source.event_id, source.evidence_ref_ordinal))
                .is_none_or(|document| *document == identity),
        )?;
    }
    Ok(())
}

/// Decode explicit confidence and a normalized identity distribution. The owner
/// must separately resolve model registration, admitted source, exact candidate,
/// calibration evidence and current scope/policy before creating canonical state.
///
/// # Errors
/// Rejects unknown/invalid closed wire, missing inputs and unsupported versions.
pub fn decode_candidate_assessment(
    wire: &[u8],
) -> Result<HomewalkCandidateAssessment, ContractError> {
    let value: HomewalkCandidateAssessment = decode_closed(wire)?;
    require(
        value.contract_version == ASSESSMENT_VERSION,
        ContractError::UnsupportedContract,
    )?;
    check(
        uuid_v7(&value.candidate_batch_event_id)
            && value.candidate_batch_sha256.len() == 32
            && value.candidate_sha256.len() == 32
            && opaque_id(&value.external_candidate_id)
            && uuid_v7(&value.model_binding_event_id)
            && uuid_v7(&value.canonical_model_id)
            && opaque_id(&value.proposer_version)
            && value
                .initial_confidence_ppm
                .is_some_and(|ppm| ppm <= 1_000_000),
    )?;
    distribution(&value)?;
    calibration(&value)?;
    Ok(value)
}

fn distribution(value: &HomewalkCandidateAssessment) -> Result<(), ContractError> {
    let tolerance = value
        .probability_tolerance_ppm
        .ok_or(ContractError::InvalidArgument)?;
    check(tolerance <= 1 && (1..=256).contains(&value.identity_distribution.len()))?;
    let mut previous: &[u8] = &[];
    let mut total = 0_u64;
    let mut canonical_total = 0.0_f64;
    for (index, candidate) in value.identity_distribution.iter().enumerate() {
        let probability = candidate
            .probability_ppm
            .ok_or(ContractError::InvalidArgument)?;
        check(probability <= 1_000_000)?;
        match (index, &candidate.candidate) {
            (0, Some(Candidate::NewEntity(true))) => {}
            (1.., Some(Candidate::KnownEntityId(id))) => {
                check(uuid_v7(id) && previous < id.as_slice())?;
                previous = id;
            }
            _ => return Err(ContractError::InvalidArgument),
        }
        total += u64::from(probability);
        canonical_total += f64::from(probability) / 1_000_000.0;
    }
    let canonical_tolerance =
        crate::entity::ProbabilityTolerance::new(f64::from(tolerance) / 1_000_000.0)
            .map_err(|_| ContractError::InvalidArgument)?;
    check(
        total.abs_diff(1_000_000) <= u64::from(tolerance)
            && (canonical_total - 1.0).abs() <= canonical_tolerance.get(),
    )
}

fn calibration(value: &HomewalkCandidateAssessment) -> Result<(), ContractError> {
    match value.calibration_status {
        1 => check(
            value.calibration_domain.is_empty()
                && value.calibration_profile.is_none()
                && value.calibration_evaluation_receipt.is_none(),
        ),
        2 => {
            check(opaque_id(&value.calibration_domain))?;
            canonical_artifact(
                value
                    .calibration_profile
                    .as_ref()
                    .ok_or(ContractError::InvalidArgument)?,
            )?;
            selections(std::slice::from_ref(
                value
                    .calibration_evaluation_receipt
                    .as_ref()
                    .ok_or(ContractError::InvalidArgument)?,
            ))
        }
        _ => Err(ContractError::InvalidArgument),
    }
}

fn check(condition: bool) -> Result<(), ContractError> {
    require(condition, ContractError::InvalidArgument)
}
