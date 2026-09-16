//! Complete supplied native material consistency, never current permission.

pub mod observed_binding;
pub mod personal;

use std::fmt;

use serde_json::Value;
use sha2_auth::{Digest, Sha256};

use crate::homewalk_demo::MAX_COMMAND_BYTES;
use crate::homewalk_ingest::{
    decode_aa9_source_verification, decode_app_2271d48_source_verification,
    decode_app_source_verification, decode_source_verification,
};
use crate::homewalk_native_access_receipts::personal::PersonalDevicePolicy;
use crate::homewalk_native_access_receipts::{
    decode_consent_receipt, decode_export_receipt, NativeAccessReceiptError,
};
use crate::homewalk_native_archive::{
    decode_bounded_native_archive, decode_native_archive, NativeArchive, NativeArchiveError,
    NativeArchiveLimits,
};
use crate::homewalk_native_consent::{
    decode_consent_corpus, evaluate_consistency, ConsentRequest, NativeConsentError,
};
use crate::homewalk_native_index::{EntryKind, PackageIndex};
use crate::homewalk_native_manifest::{
    decode_bounded_personal_manifest_validation_receipt, decode_bounded_personal_session_manifest,
    decode_manifest_validation_receipt, decode_personal_manifest_receipt_with_inputs,
    decode_personal_session_manifest, decode_session_manifest, ManifestParseLimits,
    ManifestValidationInputs, NativeManifestError, NativeSessionManifest,
};
use crate::homewalk_native_seal::{
    verify_bounded_package_receipts, verify_package_receipts, NativeAuthenticationConsistency,
    NativeSealAuthenticationInput, NativeSealError,
};
use crate::homewalk_native_timestamp::timestamp_micros;
use crate::homewalk_native_tree::{
    verify_bounded_full_hash_tree, verify_full_hash_tree, NativeTreeError, NativeTreeInputs,
    NativeTreeLimits,
};
use crate::proto::HomewalkSourceVerification;

/// Original bytes resolved by the caller. This interface performs no I/O,
/// authenticates no source, and establishes no current consent completeness.
pub struct NativeMaterialInputs<'a> {
    pub assertion_wire: &'a [u8],
    /// Exactly roles 1..=10 in the canonical assertion order.
    pub documents: [&'a [u8]; 10],
    /// Complete original member bytes in the assertion's signed-selection order.
    pub selected_members: &'a [&'a [u8]],
    pub consent_corpus: &'a [u8],
    pub authentication: NativeSealAuthenticationInput<'a>,
}

/// Trusted receiving budgets. The aggregate charges each repeated input before
/// parsing; archive decoded work and tree selected work have additional limits.
#[derive(Clone, Copy, Debug)]
pub struct NativeMaterialLimits {
    pub max_input_bytes: usize,
    pub max_document_bytes: usize,
    pub max_corpus_bytes: usize,
    pub archive: NativeArchiveLimits,
    pub tree: NativeTreeLimits,
}

/// Closed value-free errors, with no source strings, documents or secret values.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeMaterialError {
    ResourceLimit,
    InvalidAssertion,
    InvalidDocument,
    DocumentMismatch,
    DigestMismatch,
    ManifestMismatch,
    NotManifestArtifact,
    MemberMismatch,
    ReceiptMismatch,
    AuthenticationMismatch,
    ConsentMismatch,
    PersonalPolicyMismatch,
    ExportMismatch,
}
impl fmt::Display for NativeMaterialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native material consistency: {self:?}")
    }
}
impl std::error::Error for NativeMaterialError {}
type Error = NativeMaterialError;

/// Correlated supplied facts, not an admitted source or reusable access result.
/// All explicit getters contain sensitive source data and are not log payloads.
///
/// ```compile_fail
/// use engram_core::homewalk_native_material::NativeMaterialConsistency;
/// let _: NativeMaterialConsistency = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativeMaterialConsistency {
    source: NativeSourceMaterial,
    historical_request: ConsentRequest,
    corpus_sha256: [u8; 32],
}

/// Exact supplied source facts shared by the separately checked access profiles.
/// This is neither authenticated admission nor historical/current permission.
/// Fields are private and only complete package consistency constructs a value.
pub struct NativeSourceMaterial {
    assertion: HomewalkSourceVerification,
    manifest: NativeSessionManifest,
    assertion_sha256: [u8; 32],
    authentication: NativeAuthenticationConsistency,
    package_index: PackageIndex,
    maximum_ancillary_bytes: usize,
}
impl fmt::Debug for NativeMaterialConsistency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeMaterialConsistency([REDACTED])")
    }
}
impl NativeMaterialConsistency {
    /// This is still a producer assertion, not trusted signer/provenance data.
    #[must_use]
    pub const fn assertion(&self) -> &HomewalkSourceVerification {
        self.source.assertion()
    }
    #[must_use]
    pub const fn manifest(&self) -> &NativeSessionManifest {
        self.source.manifest()
    }
    #[must_use]
    pub const fn historical_request(&self) -> &ConsentRequest {
        &self.historical_request
    }
    #[must_use]
    pub const fn assertion_sha256(&self) -> &[u8; 32] {
        self.source.assertion_sha256()
    }
    #[must_use]
    pub const fn corpus_sha256(&self) -> &[u8; 32] {
        &self.corpus_sha256
    }
    #[must_use]
    pub const fn authentication(&self) -> NativeAuthenticationConsistency {
        self.source.authentication()
    }
    #[must_use]
    pub const fn source_material(&self) -> &NativeSourceMaterial {
        &self.source
    }
}

impl fmt::Debug for NativeSourceMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeSourceMaterial([REDACTED])")
    }
}

impl NativeSourceMaterial {
    #[must_use]
    pub const fn assertion(&self) -> &HomewalkSourceVerification {
        &self.assertion
    }
    #[must_use]
    pub const fn manifest(&self) -> &NativeSessionManifest {
        &self.manifest
    }
    #[must_use]
    pub const fn assertion_sha256(&self) -> &[u8; 32] {
        &self.assertion_sha256
    }
    #[must_use]
    pub const fn authentication(&self) -> NativeAuthenticationConsistency {
        self.authentication
    }
}

/// Check all exact asserted documents and imported members together. Current
/// admission, evidence visibility, native execution, trusted verifier/export
/// artifacts, current consent and commit-time authorization remain Hub checks.
/// # Errors
/// Rejects excessive input/work, malformed documents, any mismatched identity,
/// non-manifest imported artifacts and inconsistent historical access receipts.
pub fn verify_native_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
) -> Result<NativeMaterialConsistency, Error> {
    preflight(&inputs, limits)?;
    let assertion =
        decode_source_verification(inputs.assertion_wire).map_err(|_| Error::InvalidAssertion)?;
    verify_material(
        inputs,
        limits,
        assertion,
        &ManifestValidationInputs::pinned_fceb11b(),
    )
}

/// Explicit aa9 counterpart of [`verify_native_material`]. The same exact-byte,
/// budget, archive, manifest, tree, authentication and historical-consent checks
/// apply. This pure result authenticates no source and grants no current access.
/// # Errors
/// Rejects other assertion profiles and every material inconsistency or limit
/// described by [`verify_native_material`].
pub fn verify_aa9_native_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
) -> Result<NativeMaterialConsistency, Error> {
    preflight(&inputs, limits)?;
    let assertion = decode_aa9_source_verification(inputs.assertion_wire)
        .map_err(|_| Error::InvalidAssertion)?;
    verify_material(
        inputs,
        limits,
        assertion,
        &ManifestValidationInputs::pinned_aa9aad6(),
    )
}

/// Check the explicit unsigned app's ten native documents and selected members.
/// The same archive, manifest, tree and historical-consent checks apply. App
/// inventory/MCAP correlations, admitted provenance and current access remain
/// separate Hub checks; this result is not a complete source-import receipt.
/// # Errors
/// Rejects other profiles, HMAC input and every ordinary material inconsistency.
pub fn verify_app_native_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
) -> Result<NativeMaterialConsistency, Error> {
    preflight(&inputs, limits)?;
    let assertion = decode_app_source_verification(inputs.assertion_wire)
        .map_err(|_| Error::InvalidAssertion)?;
    verify_unsigned_app_material(
        inputs,
        limits,
        assertion,
        &ManifestValidationInputs::pinned_8f16d1b(),
    )
}

/// Check only the explicitly paired 2271d48 original native documents and members.
/// Complete app composition, source authentication and current consent remain separate.
/// # Errors
/// Rejects other profiles, HMAC input and all ordinary material inconsistencies.
pub fn verify_app_2271d48_native_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
) -> Result<NativeMaterialConsistency, Error> {
    preflight(&inputs, limits)?;
    let assertion = decode_app_2271d48_source_verification(inputs.assertion_wire)
        .map_err(|_| Error::InvalidAssertion)?;
    verify_unsigned_app_material(
        inputs,
        limits,
        assertion,
        &ManifestValidationInputs::pinned_2271d48(),
    )
}

fn verify_unsigned_app_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    assertion: HomewalkSourceVerification,
    manifest_inputs: &ManifestValidationInputs,
) -> Result<NativeMaterialConsistency, Error> {
    if !matches!(
        inputs.authentication,
        NativeSealAuthenticationInput::NotConfigured
    ) {
        return Err(Error::AuthenticationMismatch);
    }
    verify_material(inputs, limits, assertion, manifest_inputs)
}

fn verify_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    assertion: HomewalkSourceVerification,
    manifest_inputs: &ManifestValidationInputs,
) -> Result<NativeMaterialConsistency, Error> {
    let source = verify_package_material(
        MaterialBytes {
            assertion_wire: inputs.assertion_wire,
            documents: &inputs.documents,
            selected_members: inputs.selected_members,
        },
        limits,
        assertion,
        ManifestProfile::Participant(manifest_inputs),
        inputs.authentication,
    )?;
    let historical_request = check_access(
        inputs.documents[8],
        inputs.documents[9],
        inputs.consent_corpus,
        source.manifest(),
        limits,
    )?;
    Ok(NativeMaterialConsistency {
        source,
        historical_request,
        corpus_sha256: sha(inputs.consent_corpus),
    })
}

#[derive(Clone, Copy)]
struct MaterialBytes<'a> {
    assertion_wire: &'a [u8],
    documents: &'a [&'a [u8]],
    selected_members: &'a [&'a [u8]],
}

#[derive(Clone, Copy)]
enum ManifestProfile<'a> {
    Participant(&'a ManifestValidationInputs),
    Personal(&'a PersonalDevicePolicy, &'a ManifestValidationInputs),
    PersonalBounded(&'a PersonalDevicePolicy),
}

fn verify_package_material(
    inputs: MaterialBytes<'_>,
    limits: NativeMaterialLimits,
    assertion: HomewalkSourceVerification,
    profile: ManifestProfile<'_>,
    authentication: NativeSealAuthenticationInput<'_>,
) -> Result<NativeSourceMaterial, Error> {
    check(
        assertion.members.len() == inputs.selected_members.len(),
        Error::MemberMismatch,
    )?;
    for (declared, bytes) in assertion.documents.iter().zip(inputs.documents) {
        check(
            declared.byte_count == bytes.len() as u64 && declared.exact_sha256 == sha(bytes),
            Error::DocumentMismatch,
        )?;
    }
    let bounded = matches!(profile, ManifestProfile::PersonalBounded(_));
    let decode_archive = if bounded {
        decode_bounded_native_archive
    } else {
        decode_native_archive
    };
    let archive =
        decode_archive(inputs.documents[0], limits.archive).map_err(|error| match error {
            NativeArchiveError::ResourceLimit => Error::ResourceLimit,
            _ => Error::InvalidDocument,
        })?;
    let manifest = checked_manifest(&inputs, &assertion, &archive, limits, profile)?;
    check_members(&inputs, &assertion, &archive, &manifest)?;
    let members = archive
        .members()
        .iter()
        .map(|member| (member.path(), member.decoded_bytes()))
        .collect();
    let verify_tree = if bounded {
        verify_bounded_full_hash_tree
    } else {
        verify_full_hash_tree
    };
    let tree = verify_tree(
        NativeTreeInputs {
            tree_document: inputs.documents[5],
            verification_document: inputs.documents[6],
            archive_sha256: archive.archive_sha256(),
            index: archive.index(),
            members: &members,
        },
        limits.tree,
    )
    .map_err(|error| match error {
        NativeTreeError::ResourceLimit => Error::ResourceLimit,
        _ => Error::InvalidDocument,
    })?;
    for (declared, actual) in [
        (&assertion.archive_sha256, archive.archive_sha256()),
        (&assertion.index_self_sha256, archive.index().index_sha256()),
        (
            &assertion.logical_root_sha256,
            archive.index().content_sha256(),
        ),
        (
            &assertion.content_merkle_root_sha256,
            tree.content_root_sha256(),
        ),
        (&assertion.final_merkle_root_sha256, tree.root_sha256()),
        (&assertion.tree_sha256, tree.tree_sha256()),
    ] {
        check(declared.as_slice() == actual, Error::DigestMismatch)?;
    }
    let verify_receipts = if bounded {
        verify_bounded_package_receipts
    } else {
        verify_package_receipts
    };
    let receipts = verify_receipts(
        inputs.documents[3],
        inputs.documents[4],
        &archive,
        &tree,
        authentication,
        limits.max_document_bytes.min(1_048_576),
    )
    .map_err(|error| match error {
        NativeSealError::ResourceLimit => Error::ResourceLimit,
        _ => Error::ReceiptMismatch,
    })?;
    check(
        hex(&assertion.seal_receipt_sha256) == receipts.seal_receipt_sha256_hex()
            && hex(&assertion.verification_receipt_sha256)
                == receipts.verification_receipt_sha256_hex(),
        Error::DigestMismatch,
    )?;
    let authentication = receipts.authentication();
    check_authentication(assertion.authentication, authentication)?;
    Ok(NativeSourceMaterial {
        assertion,
        manifest,
        authentication,
        assertion_sha256: sha(inputs.assertion_wire),
        package_index: archive.into_index(),
        maximum_ancillary_bytes: limits.archive.max_decoded_bytes,
    })
}

fn check_authentication(
    declared: i32,
    actual: NativeAuthenticationConsistency,
) -> Result<(), Error> {
    check(
        declared
            == match actual {
                NativeAuthenticationConsistency::NotConfigured => 1,
                NativeAuthenticationConsistency::HmacMatched => 2,
            },
        Error::AuthenticationMismatch,
    )
}

fn preflight(inputs: &NativeMaterialInputs<'_>, limits: NativeMaterialLimits) -> Result<(), Error> {
    check(
        limits.max_corpus_bytes > 0
            && inputs.consent_corpus.len() <= limits.max_corpus_bytes.min(64 * 1_048_576),
        Error::ResourceLimit,
    )?;
    preflight_material(
        &MaterialBytes {
            assertion_wire: inputs.assertion_wire,
            documents: &inputs.documents,
            selected_members: inputs.selected_members,
        },
        inputs.consent_corpus.len(),
        limits,
    )
}

fn preflight_material(
    inputs: &MaterialBytes<'_>,
    additional_bytes: usize,
    limits: NativeMaterialLimits,
) -> Result<(), Error> {
    check(
        limits.max_input_bytes > 0
            && limits.max_document_bytes > 0
            && inputs.assertion_wire.len() <= MAX_COMMAND_BYTES
            && (1..=256).contains(&inputs.selected_members.len())
            && inputs.documents[1..]
                .iter()
                .all(|wire| wire.len() <= limits.max_document_bytes)
            && inputs.documents[3..5]
                .iter()
                .chain(inputs.documents[8..].iter())
                .all(|wire| wire.len() <= 1_048_576),
        Error::ResourceLimit,
    )?;
    let mut total = additional_bytes;
    check(total <= limits.max_input_bytes, Error::ResourceLimit)?;
    for wire in std::iter::once(inputs.assertion_wire)
        .chain(inputs.documents.iter().copied())
        .chain(inputs.selected_members.iter().copied())
    {
        total = total.checked_add(wire.len()).ok_or(Error::ResourceLimit)?;
        check(total <= limits.max_input_bytes, Error::ResourceLimit)?;
    }
    Ok(())
}

fn checked_manifest(
    inputs: &MaterialBytes<'_>,
    assertion: &HomewalkSourceVerification,
    archive: &NativeArchive<'_>,
    limits: NativeMaterialLimits,
    profile: ManifestProfile<'_>,
) -> Result<NativeSessionManifest, Error> {
    check(
        inputs.documents[2] == archive.index().exact_bytes()
            && archive
                .member_by_path("manifest/session.json")
                .is_some_and(|m| m.decoded_bytes() == inputs.documents[1]),
        Error::DocumentMismatch,
    )?;
    let parse = ManifestParseLimits::new(limits.max_document_bytes, limits.tree.max_json_depth)
        .map_err(|_| Error::ResourceLimit)?;
    let manifest = match profile {
        ManifestProfile::Participant(_) => decode_session_manifest(inputs.documents[1], parse),
        ManifestProfile::Personal(policy, _) => {
            decode_personal_session_manifest(inputs.documents[1], parse, policy)
        }
        ManifestProfile::PersonalBounded(policy) => {
            decode_bounded_personal_session_manifest(inputs.documents[1], parse, policy)
        }
    }
    .map_err(|error| match error {
        NativeManifestError::InputLimit => Error::ResourceLimit,
        _ => Error::InvalidDocument,
    })?;
    check(
        manifest.session_id() == assertion.source_session_id
            && manifest.session_id() == archive.index().session_id(),
        Error::ManifestMismatch,
    )?;
    check(
        manifest.raw_sha256_hex() == archive.index().session_manifest_sha256()
            && manifest.manifest_sha256_hex() == hex(&assertion.manifest_self_sha256),
        Error::DigestMismatch,
    )?;
    match profile {
        ManifestProfile::Participant(pins) => {
            decode_manifest_validation_receipt(inputs.documents[7], &manifest, pins, parse)
        }
        ManifestProfile::Personal(_, pins) => decode_personal_manifest_receipt_with_inputs(
            inputs.documents[7],
            &manifest,
            pins,
            parse,
        ),
        ManifestProfile::PersonalBounded(_) => decode_bounded_personal_manifest_validation_receipt(
            inputs.documents[7],
            &manifest,
            parse,
        ),
    }
    .map_err(|error| match error {
        NativeManifestError::InputLimit => Error::ResourceLimit,
        _ => Error::ReceiptMismatch,
    })?;
    Ok(manifest)
}

fn check_members(
    inputs: &MaterialBytes<'_>,
    assertion: &HomewalkSourceVerification,
    archive: &NativeArchive<'_>,
    manifest: &NativeSessionManifest,
) -> Result<(), Error> {
    for (declared, original) in assertion.members.iter().zip(inputs.selected_members) {
        let artifact = manifest
            .artifacts()
            .iter()
            .find(|a| a.artifact_id() == declared.manifest_artifact_id)
            .ok_or(Error::NotManifestArtifact)?;
        // Native EVIDENCE_LOG entries deliberately have no artifact ID. The
        // validated manifest owns the identity; its role and exact digest bind
        // the canonical stream path, never a generic digest/filename fallback.
        let stream = artifact.role() == "EVIDENCE_LOG";
        let member = if stream {
            archive.member_by_path(&format!("evidence/streams/{}.mcap", artifact.sha256_hex()))
        } else {
            archive
                .member_by_artifact_id(artifact.artifact_id())
                .map_err(|_| Error::MemberMismatch)?
        }
        .ok_or(Error::MemberMismatch)?;
        let entry = archive
            .index()
            .entry_by_path(member.path())
            .ok_or(Error::MemberMismatch)?;
        check(
            (!stream || (entry.kind() == EntryKind::EvidenceLog && entry.artifact_id().is_none()))
                && *original == member.decoded_bytes()
                && declared.exact_sha256 == sha(original)
                && declared.byte_count == original.len() as u64
                && artifact.sha256_hex() == hex(&declared.exact_sha256)
                && artifact.byte_count() == declared.byte_count
                && privacy_rank(entry.privacy_label()) >= privacy_rank(artifact.privacy_label()),
            Error::MemberMismatch,
        )?;
    }
    Ok(())
}

fn check_access(
    consent_wire: &[u8],
    export_wire: &[u8],
    corpus_wire: &[u8],
    manifest: &NativeSessionManifest,
    limits: NativeMaterialLimits,
) -> Result<ConsentRequest, Error> {
    let consent = decode_consent_receipt(consent_wire, limits.max_document_bytes.min(1_048_576))
        .map_err(|error| match error {
            NativeAccessReceiptError::ResourceLimit => Error::ResourceLimit,
            _ => Error::ConsentMismatch,
        })?;
    let corpus =
        decode_consent_corpus(corpus_wire, limits.max_corpus_bytes).map_err(
            |error| match error {
                NativeConsentError::ResourceLimit => Error::ResourceLimit,
                _ => Error::ConsentMismatch,
            },
        )?;
    let mut participants = corpus.participant_ids().collect::<Vec<_>>();
    participants.sort_unstable();
    check(
        corpus.site_id() == manifest.site_id()
            && corpus.session_id() == manifest.session_id()
            && participants.iter().copied().eq(manifest.participant_ids())
            && consent
                .participant_ids()
                .iter()
                .map(String::as_str)
                .eq(manifest.participant_ids()),
        Error::ConsentMismatch,
    )?;
    let request = ConsentRequest {
        tenant_id: corpus.tenant_id().into(),
        site_id: corpus.site_id().into(),
        session_id: corpus.session_id().into(),
        participant_ids: consent.participant_ids().to_vec(),
        operation: "EXPORT".into(),
        purpose: consent.purpose().into(),
        zone_id: consent.zone_id().into(),
        planned_at_utc: consent.planned_at_utc().into(),
        commit_at_utc: consent.commit_at_utc().into(),
    };
    let evaluated = evaluate_consistency(&corpus, &request).map_err(|error| match error {
        NativeConsentError::ResourceLimit => Error::ResourceLimit,
        _ => Error::ConsentMismatch,
    })?;
    check(
        evaluated.receipt_sha256_hex() == consent.receipt_sha256(),
        Error::ConsentMismatch,
    )?;
    let export = decode_export_receipt(export_wire, limits.max_document_bytes.min(1_048_576))
        .map_err(|error| match error {
            NativeAccessReceiptError::ResourceLimit => Error::ResourceLimit,
            _ => Error::ExportMismatch,
        })?;
    let privacy: Value = serde_json::from_slice(manifest.privacy_canonical_bytes())
        .map_err(|_| Error::ExportMismatch)?;
    check(
        export.label_sha256() == hex(&sha(manifest.privacy_canonical_bytes()))
            && export.tenant_id() == corpus.tenant_id()
            && export.site_id() == corpus.site_id()
            && privacy["tenant_id"] == corpus.tenant_id()
            && export.purpose() == request.purpose
            && export.evaluated_at_utc() == request.commit_at_utc
            && privacy["applicability"] == "APPLICABLE"
            && privacy["consent"]["state"] == "GRANTED"
            && privacy["allowed_purposes"]
                .as_array()
                .is_some_and(|p| p.iter().any(|p| p == &request.purpose)),
        Error::ExportMismatch,
    )?;
    let expiry = privacy["retention"]["expires_at_utc"]
        .as_str()
        .ok_or(Error::ExportMismatch)?;
    check(
        timestamp_micros(export.evaluated_at_utc()).map_err(|_| Error::ExportMismatch)?
            < timestamp_micros(expiry).map_err(|_| Error::ExportMismatch)?,
        Error::ExportMismatch,
    )?;
    Ok(request)
}

fn privacy_rank(value: &str) -> u8 {
    match value {
        "PUBLIC" => 0,
        "INTERNAL" => 1,
        "CONFIDENTIAL" => 2,
        _ => 3,
    }
}
fn check(valid: bool, error: Error) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(error)
    }
}
fn sha(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
fn hex(bytes: &[u8]) -> String {
    use fmt::Write;
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").expect("String write");
    }
    result
}
