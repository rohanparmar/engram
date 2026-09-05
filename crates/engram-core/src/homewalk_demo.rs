//! Closed, additive Homewalk command schemas. Shape validity is not admission,
//! source trust, human review, evidence qualification, or action Authority.

use std::fmt::{Debug, Display, Formatter};

use prost::Message;
use sha2::{Digest, Sha256};

use crate::proto::{
    HomewalkImportRequest, HomewalkReviewDecision, HomewalkReviewReceipt, HomewalkSourceSelection,
};

/// Version of this unreleased import command profile.
pub const IMPORT_VERSION: &str = "engram.homewalk-import/v1";
/// Version of opaque producer identity mapping semantics.
pub const IDENTITY_VERSION: &str = "engram.homewalk-identity/v1";
/// Version of the typed review payload (not a registered or admitted source).
pub const REVIEW_VERSION: &str = "engram.homewalk-review/v1";
/// Inclusive encoded command/payload bound, independent of Event bounds.
pub const MAX_COMMAND_BYTES: usize = 1024 * 1024;

/// Secret-free contract failure; does not echo caller data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContractError {
    /// Unsupported contract or mapping version.
    UnsupportedContract,
    /// Missing, invalid, duplicate, oversized or non-profile wire data.
    InvalidArgument,
    /// A logical key has already been bound to different exact request bytes.
    DigestConflict,
}

impl Display for ContractError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::UnsupportedContract => "unsupported_contract",
            Self::InvalidArgument => "invalid_argument",
            Self::DigestConflict => "digest_conflict",
        })
    }
}

impl std::error::Error for ContractError {}

/// Validated shape plus exact retained command identity, not a durable receipt.
#[derive(Clone)]
pub struct ValidatedImportRequest {
    request: HomewalkImportRequest,
    wire: Vec<u8>,
    digest: [u8; 32],
}

impl Debug for ValidatedImportRequest {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValidatedImportRequest")
            .field("wire_len", &self.wire.len())
            .field("request", &"<redacted>")
            .field("digest", &"<redacted>")
            .finish()
    }
}

impl ValidatedImportRequest {
    /// Immutable typed view. Scope and source admission remain server checks.
    #[must_use]
    pub fn request(&self) -> &HomewalkImportRequest {
        &self.request
    }

    /// Exact received bytes, not a reconstructed signed Event.
    #[must_use]
    pub fn original_wire(&self) -> &[u8] {
        &self.wire
    }

    /// SHA-256(domain || exact command bytes), not an Event/procedure hash.
    #[must_use]
    pub fn request_sha256(&self) -> &[u8; 32] {
        &self.digest
    }

    /// Compare the digest persisted under the SAME authenticated logical key.
    /// The caller must perform this check atomically with journal/effect writes.
    /// This pure check neither reserves a key nor implements a durable import.
    ///
    /// # Errors
    /// Returns [`ContractError::DigestConflict`] for a different retained digest.
    pub fn reconcile_digest(&self, persisted: &[u8; 32]) -> Result<(), ContractError> {
        require(&self.digest == persisted, ContractError::DigestConflict)
    }
}

/// Validate the closed command profile before a staged import can use it.
///
/// # Errors
/// Rejects unsupported versions, invalid shape, limits, and non-profile wire.
pub fn decode_import_request(wire: &[u8]) -> Result<ValidatedImportRequest, ContractError> {
    let request: HomewalkImportRequest = decode_closed(wire)?;
    require(
        request.contract_version == IMPORT_VERSION
            && request.external_identity_mapping_version == IDENTITY_VERSION,
        ContractError::UnsupportedContract,
    )?;
    require(
        opaque_id(&request.source_session_id)
            && request.imported_revision > 0
            && request.source_package_sha256.len() == 32
            && request.source_manifest_sha256.len() == 32
            && request.reviewed_candidate_batch_sha256.len() == 32
            && ids(&request.source_event_ids)
            && ids(&request.review_receipt_event_ids)
            && (1..=256).contains(&request.source_evidence.len()),
        ContractError::InvalidArgument,
    )?;
    selections(&request.source_evidence)?;
    require(
        request.source_evidence.iter().all(|selection| {
            request
                .source_event_ids
                .binary_search(&selection.event_id)
                .is_ok()
        }),
        ContractError::InvalidArgument,
    )?;
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V1\0");
    hash.update(wire);
    Ok(ValidatedImportRequest {
        request,
        wire: wire.to_vec(),
        digest: hash.finalize().into(),
    })
}

/// Validate exact review bindings and explicit decision. The receiving Event
/// admission/identity workflow must additionally verify the HUMAN source,
/// current policy, scope, exact batch/candidate and admitted evidence lineage.
///
/// # Errors
/// Rejects unsupported versions, invalid bindings/decisions and non-profile wire.
pub fn decode_review_receipt(wire: &[u8]) -> Result<HomewalkReviewReceipt, ContractError> {
    let review: HomewalkReviewReceipt = decode_closed(wire)?;
    require(
        review.contract_version == REVIEW_VERSION,
        ContractError::UnsupportedContract,
    )?;
    let decision = HomewalkReviewDecision::try_from(review.decision)
        .map_err(|_| ContractError::InvalidArgument)?;
    require(
        opaque_id(&review.source_session_id)
            && opaque_id(&review.external_candidate_id)
            && review.imported_revision > 0
            && review.source_package_sha256.len() == 32
            && review.reviewed_candidate_batch_sha256.len() == 32
            && review.candidate_sha256.len() == 32
            && (review.alternative_entity_ids.is_empty() || ids(&review.alternative_entity_ids))
            && !review
                .alternative_entity_ids
                .contains(&review.target_entity_id)
            && (review.supersedes_review_event_id.is_empty()
                || uuid_v7(&review.supersedes_review_event_id)),
        ContractError::InvalidArgument,
    )?;
    selections(&review.source_evidence)?;
    let valid_decision = match decision {
        HomewalkReviewDecision::ConfirmSame => uuid_v7(&review.target_entity_id),
        HomewalkReviewDecision::ConfirmNew | HomewalkReviewDecision::Reject => {
            review.target_entity_id.is_empty() && review.alternative_entity_ids.is_empty()
        }
        HomewalkReviewDecision::Unresolved => review.target_entity_id.is_empty(),
        HomewalkReviewDecision::Unspecified => false,
    };
    require(valid_decision, ContractError::InvalidArgument)?;
    Ok(review)
}

fn selections(values: &[HomewalkSourceSelection]) -> Result<(), ContractError> {
    require(
        (1..=256).contains(&values.len()),
        ContractError::InvalidArgument,
    )?;
    let mut previous = None;
    for selection in values {
        let ordinal = selection
            .evidence_ref_ordinal
            .ok_or(ContractError::InvalidArgument)?;
        let key = (&selection.event_id, ordinal);
        require(
            uuid_v7(&selection.event_id)
                && ordinal <= 255
                && previous.is_none_or(|prior| prior < key),
            ContractError::InvalidArgument,
        )?;
        previous = Some(key);
    }
    Ok(())
}

// An explicitly restricted NEW command encoding profile, not a general claim
// that protobuf is canonical. There are no maps, Structs or signed Events in
// these messages. This rejects unknown/nested tags, duplicate singular fields,
// nonminimal varints, explicit implicit defaults and out-of-order fields.
fn decode_closed<M: Message + Default>(wire: &[u8]) -> Result<M, ContractError> {
    require(
        !wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES,
        ContractError::InvalidArgument,
    )?;
    let message = M::decode(wire).map_err(|_| ContractError::InvalidArgument)?;
    require(
        message.encode_to_vec() == wire,
        ContractError::InvalidArgument,
    )?;
    Ok(message)
}

fn require(condition: bool, error: ContractError) -> Result<(), ContractError> {
    if condition {
        Ok(())
    } else {
        Err(error)
    }
}

fn opaque_id(value: &str) -> bool {
    (1..=256).contains(&value.len()) && !value.chars().any(char::is_control)
}

fn uuid_v7(value: &[u8]) -> bool {
    value.len() == 16 && value[6] >> 4 == 7 && value[8] & 0xc0 == 0x80
}

fn ids(values: &[Vec<u8>]) -> bool {
    (1..=256).contains(&values.len())
        && values.iter().all(|id| uuid_v7(id))
        && values.windows(2).all(|pair| pair[0] < pair[1])
}
