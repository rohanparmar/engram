//! Closed review inputs. Decoding never authenticates a source or qualifies a
//! Claim, measurement, identity, teaching instruction or canonical owner effect.

use crate::homewalk_demo::{
    decode_closed, opaque_id, require, selections, uuid_v7, ContractError, MAX_COMMAND_BYTES,
};
use crate::proto::{HomewalkCandidateReference, HomewalkObservedIdentityDeclaration};
use prost::encoding::decode_varint;

/// Session-local PUBLIC_OBSERVED assertion, not an identity resolution.
pub const IDENTITY_DECLARATION_VERSION: &str = "engram.homewalk-observed-identity/v1";

/// Decode an assertion whose native provenance still requires owner verification.
///
/// # Errors
/// Rejects unsupported versions, unbounded/non-profile wire and invalid bindings.
pub fn decode_observed_identity_declaration(
    wire: &[u8],
) -> Result<HomewalkObservedIdentityDeclaration, ContractError> {
    preflight(wire, Node::Declaration)?;
    let value: HomewalkObservedIdentityDeclaration = decode_closed(wire)?;
    version(&value.contract_version, IDENTITY_DECLARATION_VERSION)?;
    candidate(required(value.candidate.as_ref())?)?;
    check(
        (1..=2).contains(&value.slot)
            && (1..=2).contains(&value.identity_kind)
            && opaque_id(&value.external_identity_id),
    )?;
    selections(&value.observed_sources)?;
    Ok(value)
}

fn candidate(value: &HomewalkCandidateReference) -> Result<(), ContractError> {
    check(
        opaque_id(&value.source_session_id)
            && value.source_package_sha256.len() == 32
            && value.imported_revision > 0
            && uuid_v7(&value.candidate_batch_event_id)
            && value.candidate_batch_sha256.len() == 32
            && opaque_id(&value.external_candidate_id)
            && value.candidate_sha256.len() == 32,
    )
}

fn required<T>(value: Option<&T>) -> Result<&T, ContractError> {
    value.ok_or(ContractError::InvalidArgument)
}

fn check(value: bool) -> Result<(), ContractError> {
    require(value, ContractError::InvalidArgument)
}

fn version(actual: &str, expected: &str) -> Result<(), ContractError> {
    require(actual == expected, ContractError::UnsupportedContract)
}

#[derive(Clone, Copy)]
enum Node {
    Declaration,
    Candidate,
    Selection,
}

// Reject unknown paths and budget field occurrences before allocating generated
// messages. All strings/byte fields in this profile fit within 256 bytes.
fn preflight(wire: &[u8], node: Node) -> Result<(), ContractError> {
    check(!wire.is_empty() && wire.len() <= MAX_COMMAND_BYTES)?;
    scan(wire, node, 1, &mut 0)
}

fn scan(mut wire: &[u8], node: Node, depth: usize, count: &mut usize) -> Result<(), ContractError> {
    check(depth <= 8)?;
    while !wire.is_empty() {
        *count += 1;
        check(*count <= 4096)?;
        let key = decode_varint(&mut wire).map_err(|_| ContractError::InvalidArgument)?;
        let (kind, child) = match (node, key >> 3) {
            (Node::Declaration, 2) => (2, Some(Node::Candidate)),
            (Node::Declaration, 6) => (2, Some(Node::Selection)),
            (Node::Declaration, 3 | 4) | (Node::Candidate, 3) | (Node::Selection, 2) => (0, None),
            (Node::Declaration, 1 | 5)
            | (Node::Candidate, 1 | 2 | 4..=7)
            | (Node::Selection, 1) => (2, None),
            _ => return Err(ContractError::InvalidArgument),
        };
        check(key & 7 == kind)?;
        let value = decode_varint(&mut wire).map_err(|_| ContractError::InvalidArgument)?;
        if kind == 0 {
            continue;
        }
        let length = usize::try_from(value).map_err(|_| ContractError::InvalidArgument)?;
        check(length <= wire.len())?;
        let (field, rest) = wire.split_at(length);
        wire = rest;
        if let Some(child) = child {
            scan(field, child, depth + 1, count)?;
        } else {
            check(length <= 256)?;
        }
    }
    Ok(())
}
