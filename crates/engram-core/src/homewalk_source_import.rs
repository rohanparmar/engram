//! Closed model-independent source import. Shape checks confer no source trust,
//! current permission, native accuracy or semantic memory effects.

use std::fmt;

use prost::Message;
use sha2::{Digest, Sha256};

use crate::homewalk_demo::{
    decode_closed, ids, opaque_id, require, selections, uuid_v7, validate_failure, ContractError,
};
use crate::homewalk_ingest::{
    decode_aa9_source_verification, decode_app_2271d48_source_verification,
    decode_app_source_verification,
};
use crate::proto::{
    HomewalkFailureReason as Reason, HomewalkSourceImportPhase as Phase,
    HomewalkSourceImportReceipt, HomewalkSourceImportRequest, HomewalkSourceVerification, Scope,
};

/// Explicit unreleased source-only command and receipt version.
pub const SOURCE_IMPORT_VERSION: &str = "engram.homewalk-source-import/v1";
/// Exact source-only request hash domain; old import domains are unchanged.
pub const SOURCE_IMPORT_REQUEST_DOMAIN: &[u8] = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_REQUEST\0V1\0";
/// Exact source-only receipt hash domain with its hash field omitted.
pub const SOURCE_IMPORT_RECEIPT_DOMAIN: &[u8] = b"ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V1\0";

/// Immutable validated intent; not a key reservation or evidence verdict.
#[derive(Clone)]
pub struct ValidatedSourceImportRequest {
    request: HomewalkSourceImportRequest,
    wire: Vec<u8>,
    digest: [u8; 32],
}

impl fmt::Debug for ValidatedSourceImportRequest {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output
            .debug_struct("ValidatedSourceImportRequest")
            .field("wire_len", &self.wire.len())
            .field("request", &"<redacted>")
            .field("digest", &"<redacted>")
            .finish()
    }
}

impl ValidatedSourceImportRequest {
    /// Typed immutable view; source admission remains a receiver check.
    #[must_use]
    pub fn request(&self) -> &HomewalkSourceImportRequest {
        &self.request
    }

    /// Original caller command bytes, not a reconstructed signed Event.
    #[must_use]
    pub fn original_wire(&self) -> &[u8] {
        &self.wire
    }

    /// Domain-separated SHA-256 of the exact original command.
    #[must_use]
    pub fn request_sha256(&self) -> &[u8; 32] {
        &self.digest
    }
}

/// Decode bounded exact source-only intent without fabricating MODEL/review fields.
///
/// # Errors
/// Rejects unknown versions, non-profile wire, invalid IDs, selections or bounds.
pub fn decode_source_import_request(
    wire: &[u8],
) -> Result<ValidatedSourceImportRequest, ContractError> {
    let request: HomewalkSourceImportRequest = decode_closed(wire)?;
    require(
        request.contract_version == SOURCE_IMPORT_VERSION,
        ContractError::UnsupportedContract,
    )?;
    require(
        opaque_id(&request.source_session_id)
            && request.imported_revision > 0
            && request.source_package_sha256.len() == 32
            && request.source_manifest_sha256.len() == 32
            && ids(&request.source_event_ids)
            && uuid_v7(&request.source_verification_event_id)
            && request
                .source_event_ids
                .binary_search(&request.source_verification_event_id)
                .is_ok(),
        ContractError::InvalidArgument,
    )?;
    selections(&request.source_evidence)?;
    require(
        request.source_evidence.iter().all(|item| {
            request
                .source_event_ids
                .binary_search(&item.event_id)
                .is_ok()
        }),
        ContractError::InvalidArgument,
    )?;
    let mut hash = Sha256::new();
    hash.update(SOURCE_IMPORT_REQUEST_DOMAIN);
    hash.update(wire);
    Ok(ValidatedSourceImportRequest {
        request,
        wire: wire.to_vec(),
        digest: hash.finalize().into(),
    })
}

/// Correlate the explicit aa9 assertion and exact document/member source closure.
/// The receiver must separately prove its current admitted BRIDGE provenance.
///
/// # Errors
/// Rejects wrong profiles or mismatched exact request and source identities.
pub fn decode_source_import_verification(
    wire: &[u8],
    expected: &ValidatedSourceImportRequest,
) -> Result<HomewalkSourceVerification, ContractError> {
    let value = decode_aa9_source_verification(wire)?;
    correlate_source_import(value, expected)
}

/// Correlate only the explicit unsigned app assertion and exact source closure.
/// Current admitted provenance, material validation and access remain Hub checks.
///
/// # Errors
/// Rejects other profiles, native VERIFIED mode and mismatched source identities.
pub fn decode_app_source_import_verification(
    wire: &[u8],
    expected: &ValidatedSourceImportRequest,
) -> Result<HomewalkSourceVerification, ContractError> {
    let value = decode_app_source_verification(wire)?;
    correlate_source_import(value, expected)
}

/// Correlate the explicit unsigned 2271d48 pair with the unchanged source command.
/// Current source authentication, complete material and permission remain Hub checks.
/// # Errors
/// Rejects other profiles and any mismatched exact command or source identity.
pub fn decode_app_2271d48_source_import_verification(
    wire: &[u8],
    expected: &ValidatedSourceImportRequest,
) -> Result<HomewalkSourceVerification, ContractError> {
    correlate_source_import(decode_app_2271d48_source_verification(wire)?, expected)
}

fn correlate_source_import(
    value: HomewalkSourceVerification,
    expected: &ValidatedSourceImportRequest,
) -> Result<HomewalkSourceVerification, ContractError> {
    let request = expected.request();
    let mut source_ids: Vec<_> = value
        .documents
        .iter()
        .filter_map(|item| item.source.as_ref())
        .chain(value.members.iter().filter_map(|item| item.source.as_ref()))
        .map(|item| item.event_id.clone())
        .collect();
    require(
        !source_ids.contains(&request.source_verification_event_id),
        ContractError::DigestConflict,
    )?;
    source_ids.push(request.source_verification_event_id.clone());
    source_ids.sort();
    source_ids.dedup();
    require(
        value.source_session_id == request.source_session_id
            && value.imported_revision == request.imported_revision
            && value.archive_sha256 == request.source_package_sha256
            && value.documents[1].exact_sha256 == request.source_manifest_sha256
            && value
                .members
                .iter()
                .map(|item| item.source.as_ref())
                .eq(request.source_evidence.iter().map(Some))
            && source_ids == request.source_event_ids,
        ContractError::DigestConflict,
    )?;
    Ok(value)
}

/// Validate a returned source receipt against the exact command and expected scope.
/// This establishes byte correlation, not evidence availability or receiver truth.
///
/// # Errors
/// Rejects wrong scopes, digests, unknown phases and semantic-effect wire fields.
pub fn decode_source_import_receipt(
    wire: &[u8],
    expected: &ValidatedSourceImportRequest,
    scope: &Scope,
) -> Result<HomewalkSourceImportReceipt, ContractError> {
    let receipt: HomewalkSourceImportReceipt = decode_closed(wire)?;
    require(
        receipt.contract_version == SOURCE_IMPORT_VERSION,
        ContractError::UnsupportedContract,
    )?;
    crate::homewalk_operations::scope(scope)?;
    let phase = Phase::try_from(receipt.phase).map_err(|_| ContractError::InvalidArgument)?;
    require(
        uuid_v7(&receipt.import_id)
            && receipt.receipt_revision > 0
            && phase != Phase::Unspecified
            && receipt.receipt_sha256.len() == 32
            && receipt.scope.as_ref() == Some(scope),
        ContractError::InvalidArgument,
    )?;
    require(
        receipt.request_sha256.as_slice() == expected.request_sha256()
            && receipt.source_package_sha256 == expected.request().source_package_sha256,
        ContractError::DigestConflict,
    )?;
    let mut unsigned = receipt.clone();
    unsigned.receipt_sha256.clear();
    let mut hash = Sha256::new();
    hash.update(SOURCE_IMPORT_RECEIPT_DOMAIN);
    hash.update(unsigned.encode_to_vec());
    require(
        hash.finalize().as_slice() == receipt.receipt_sha256,
        ContractError::DigestConflict,
    )?;
    for values in [&receipt.accepted_event_ids, &receipt.verified_evidence_ids] {
        require(
            values.is_empty() || ids(values),
            ContractError::InvalidArgument,
        )?;
    }
    require(
        receipt.accepted_event_ids.iter().all(|id| {
            expected
                .request()
                .source_event_ids
                .binary_search(id)
                .is_ok()
        }),
        ContractError::InvalidArgument,
    )?;
    if let Some(failure) = &receipt.failure {
        validate_failure(failure)?;
        require(
            matches!(
                Reason::try_from(failure.reason),
                Ok(Reason::InvalidArgument
                    | Reason::UnsupportedContract
                    | Reason::UntrustedSource
                    | Reason::RevokedConsent
                    | Reason::ScopeMismatch
                    | Reason::DigestConflict
                    | Reason::MissingEvidence
                    | Reason::RuntimeUnavailable)
            ),
            ContractError::InvalidArgument,
        )?;
    }
    let valid_phase = match phase {
        Phase::Started => {
            receipt.failure.is_none()
                && receipt.accepted_event_ids.is_empty()
                && receipt.verified_evidence_ids.is_empty()
        }
        Phase::EvidencePending => receipt.failure.as_ref().is_some_and(|failure| {
            matches!(
                Reason::try_from(failure.reason),
                Ok(Reason::MissingEvidence | Reason::RuntimeUnavailable)
            ) && failure.retryable
        }),
        Phase::SourceVerified => {
            receipt.failure.is_none()
                && receipt.accepted_event_ids == expected.request().source_event_ids
                && !receipt.verified_evidence_ids.is_empty()
        }
        Phase::Quarantined => receipt.failure.as_ref().is_some_and(|failure| {
            matches!(
                Reason::try_from(failure.reason),
                Ok(Reason::InvalidArgument | Reason::DigestConflict)
            ) && !failure.retryable
        }),
        Phase::Failed => receipt
            .failure
            .as_ref()
            .is_some_and(|failure| !failure.retryable),
        Phase::Unspecified => false,
    };
    require(valid_phase, ContractError::InvalidArgument)?;
    Ok(receipt)
}
