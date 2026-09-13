//! Pure stopped-app material composition. No source or consent authority is granted.

mod archive;
mod attachments;
mod context;
mod controls;
mod mcap;
mod terminal;

use engram_core::homewalk_app_inventory::{decode_app_source_inventory, AppInventoryError};
use engram_core::homewalk_native_archive::{decode_native_archive, NativeArchiveError};
use engram_core::homewalk_native_material::{
    verify_app_2271d48_native_material, verify_app_native_material, NativeMaterialConsistency,
    NativeMaterialError as Error, NativeMaterialInputs, NativeMaterialLimits,
};
use engram_mcap_adapter::IndexLimits;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Correlate the pinned app's original native documents, declared source closure
/// and complete MCAP. All receiving budgets are explicit. Inputs remain original
/// bytes; no files are opened, source signatures authenticated, current consent
/// established, or physical/model qualification inferred. The configured native
/// owner must still perform its current provenance/permission checks.
/// # Errors
/// Returns value-free native material failures for malformed/inconsistent input,
/// unsupported source facts, or any exceeded receiving budget.
pub fn verify_app_source_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
) -> Result<NativeMaterialConsistency, Error> {
    verify_app_material(
        inputs,
        limits,
        mcap_limits,
        verify_app_native_material,
        "8f16d1ba6fe126491ec7607e3101cafb6a4f423d",
    )
}

/// Verify the explicitly paired 2271d48 app publication with the same complete
/// source, acquisition, inventory and MCAP checks as the earlier app profile.
/// This pure result grants no source authority, current consent or qualification.
/// # Errors
/// Rejects a different assertion or projector revision and all inconsistencies
/// or exceeded budgets described by [`verify_app_source_material`].
pub fn verify_app_2271d48_source_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
) -> Result<NativeMaterialConsistency, Error> {
    verify_app_material(
        inputs,
        limits,
        mcap_limits,
        verify_app_2271d48_native_material,
        "2271d4846bd3dd2ddcad544d68ef7118fefadfe2",
    )
}

fn verify_app_material(
    inputs: NativeMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
    verify_native: fn(
        NativeMaterialInputs<'_>,
        NativeMaterialLimits,
    ) -> Result<NativeMaterialConsistency, Error>,
    projector_revision: &'static str,
) -> Result<NativeMaterialConsistency, Error> {
    let archive_wire = inputs.documents[0];
    let manifest_wire = inputs.documents[1];
    let corpus_wire = inputs.consent_corpus;
    let material = verify_native(inputs, limits)?;
    let archive =
        decode_native_archive(archive_wire, limits.archive).map_err(|error| match error {
            NativeArchiveError::ResourceLimit => Error::ResourceLimit,
            _ => Error::InvalidDocument,
        })?;
    check(archive.archive_sha256().as_slice() == material.assertion().archive_sha256)?;
    let manifest: Value =
        serde_json::from_slice(manifest_wire).map_err(|_| Error::InvalidDocument)?;
    check(sha(manifest_wire) == material.manifest().raw_sha256_hex())?;
    let view = archive::View::new(&archive, &manifest, projector_revision)?;
    let inventory =
        decode_app_source_inventory(view.inventory_bytes()?, 1_048_576).map_err(inventory_error)?;
    view.check_inventory(inventory.document())?;
    view.check_index_closure(&material.assertion().content_merkle_root_sha256)?;
    controls::verify_acquisition(&view, inventory.document())?;
    context::verify(&view, inventory.document(), corpus_wire)?;
    mcap::verify(&view, inventory.document(), mcap_limits)?;
    Ok(material)
}

fn check(valid: bool) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidDocument)
    }
}
fn text(value: &Value) -> Result<&str, Error> {
    value.as_str().ok_or(Error::InvalidDocument)
}
fn array(value: &Value) -> Result<&[Value], Error> {
    value
        .as_array()
        .map(Vec::as_slice)
        .ok_or(Error::InvalidDocument)
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn canonical(value: &Value) -> Result<Vec<u8>, Error> {
    serde_json::to_vec(value).map_err(|_| Error::InvalidDocument)
}
fn joined(values: &[&str]) -> String {
    sha(values.join("\u{1f}").as_bytes())
}
fn digest(value: &str) -> Result<[u8; 32], Error> {
    check(
        value.len() == 64
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
    )?;
    let mut bytes = [0; 32];
    for (i, output) in bytes.iter_mut().enumerate() {
        *output =
            u8::from_str_radix(&value[2 * i..2 * i + 2], 16).map_err(|_| Error::InvalidDocument)?;
    }
    Ok(bytes)
}
fn inventory_error(error: AppInventoryError) -> Error {
    if error == AppInventoryError::ResourceLimit {
        Error::ResourceLimit
    } else {
        Error::InvalidDocument
    }
}
