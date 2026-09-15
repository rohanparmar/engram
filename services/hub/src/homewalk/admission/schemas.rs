//! Retained Events must be decoded under their original complete registry.

use engram_core::event::{SchemaAdmission, SchemaValidatedEventEnvelope};
use engram_core::homewalk_admission::{
    aa9_source_verification_schema_registrations,
    app_2271d48_source_verification_schema_registrations,
    app_source_verification_schema_registrations,
    personal_b830c82_source_verification_schema_registrations,
    personal_bounded_source_verification_schema_registrations,
    personal_source_verification_schema_registrations, source_schema_registrations,
};
use engram_core::homewalk_review_inputs::reviewed_source_schema_registrations;

use super::HomewalkAdmissionError as Error;
use crate::events::encode_schema_receipt;

/// Resolve only the explicitly supported source profiles by their complete
/// immutable admission receipt. This is not an integrity or authorization check.
pub(crate) fn decode_retained_source(
    wire: &[u8],
    original_schema_receipt: &[u8],
) -> Result<SchemaValidatedEventEnvelope, Error> {
    let mut resolved = None;
    for registrations in [
        source_schema_registrations(),
        reviewed_source_schema_registrations(),
        aa9_source_verification_schema_registrations(),
        app_source_verification_schema_registrations(),
        app_2271d48_source_verification_schema_registrations(),
        personal_source_verification_schema_registrations(),
        personal_b830c82_source_verification_schema_registrations(),
        personal_bounded_source_verification_schema_registrations(),
    ] {
        let admission = SchemaAdmission::new(registrations).map_err(|_| Error::Database)?;
        if let Ok(event) = admission.decode(wire) {
            if encode_schema_receipt(event.schema_receipt()) == original_schema_receipt {
                if resolved.is_some() {
                    return Err(Error::Database);
                }
                resolved = Some(event);
            }
        }
    }
    resolved.ok_or(Error::Database)
}

/// Preserve explicitly configured historical registries without silently
/// recomputing an old receipt under the new additive registry.
pub(super) fn decode_configured_or_retained_source(
    admission: &SchemaAdmission<'_>,
    wire: &[u8],
    original_schema_receipt: &[u8],
) -> Result<SchemaValidatedEventEnvelope, Error> {
    match admission.decode(wire) {
        Ok(event) if encode_schema_receipt(event.schema_receipt()) == original_schema_receipt => {
            Ok(event)
        }
        _ => super::decode_retained_source(wire, original_schema_receipt),
    }
}
