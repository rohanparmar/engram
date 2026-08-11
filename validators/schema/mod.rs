//! Deterministic immutable-Claim schema validator.

use engram_core::claim::{Claim, ClaimError};

use crate::contract::{ReasonCode, ValidatorResult};

/// Claim-domain construction outcome presented to the schema validator.
#[derive(Clone, Copy)]
pub enum SchemaInput<'claim> {
    /// Core retained a fully validated immutable Claim.
    Validated(&'claim Claim),
    /// Core rejected Claim construction with a typed domain error.
    Rejected(ClaimError),
    /// The caller could not obtain a schema-validation input.
    Unavailable,
}

/// Maps the typed Claim-domain construction outcome to an epistemic verdict.
///
/// A typed [`Claim`] is already valid at the Core seam. Rejection contradicts
/// schema validity, while absent input remains the valid `UNKNOWN` state.
#[must_use]
pub fn validate_schema(input: SchemaInput<'_>) -> ValidatorResult {
    let reason = match input {
        SchemaInput::Validated(_claim) => ReasonCode::ClaimSchemaValid,
        SchemaInput::Rejected(_error) => ReasonCode::ClaimSchemaRejected,
        SchemaInput::Unavailable => ReasonCode::ClaimSchemaUnavailable,
    };
    ValidatorResult::single(reason)
}
