//! Pure stopped-app material composition. No source or consent authority is granted.

mod archive;
mod attachments;
mod context;
mod controls;
mod lineage;
mod mcap;
mod personal_context;
mod terminal;

use engram_core::homewalk_app_inventory::{
    decode_app_source_inventory, decode_bounded_personal_app_source_inventory,
    decode_personal_app_source_inventory, AppInventoryError,
};
use engram_core::homewalk_native_access_receipts::personal::PersonalDevicePolicy;
use engram_core::homewalk_native_archive::{
    decode_bounded_native_archive, decode_native_archive, NativeArchiveError,
};
use engram_core::homewalk_native_material::personal::{
    verify_personal_b830c82_material, verify_personal_bounded_material, verify_personal_material,
    PersonalMaterialConsistency, PersonalMaterialInputs,
};
use engram_core::homewalk_native_material::{
    verify_app_2271d48_native_material, verify_app_native_material, NativeMaterialConsistency,
    NativeMaterialError as Error, NativeMaterialInputs, NativeMaterialLimits, NativeSourceMaterial,
};
use engram_mcap_adapter::IndexLimits;
use serde_json::Value;
use sha2_auth::{Digest, Sha256};

/// Correlate the explicit producer3def personal stopped capture's original bytes.
/// This pure check grants no current controller, source, read or model authority.
/// # Errors
/// Rejects unsupported profiles, contradictory originals or exhausted budgets.
pub fn verify_personal_app_source_material(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
) -> Result<PersonalMaterialConsistency, Error> {
    verify_personal_app_material(
        inputs,
        limits,
        mcap_limits,
        verify_personal_material,
        "3def75fba38da3eb7006c2d34ff1dc32da73018e",
        false,
    )
}

/// Correlate only the exact b830 personal producer and validator pairing.
/// The original personal profile remains separate; no current permission is granted.
/// # Errors
/// Rejects mixed assertion/projector revisions, contradictory originals and exhausted budgets.
pub fn verify_personal_b830c82_app_source_material(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
) -> Result<PersonalMaterialConsistency, Error> {
    verify_personal_app_material(
        inputs,
        limits,
        mcap_limits,
        verify_personal_b830c82_material,
        "b830c82f0c329e7ca0c84efc737ae5a42aad641d",
        false,
    )
}

/// Correlate the explicitly paired 22ba bounded producer and ba715806 validator.
/// Complete source groups retain one acquisition lineage. This pure verifier
/// grants no current source, controller, read or physical/model authority.
/// # Errors
/// Rejects mixed profiles, incomplete group closure, contradictory original
/// bytes or metadata, malformed MCAP/stop records and exhausted receiving budgets.
pub fn verify_personal_bounded_app_source_material(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
) -> Result<PersonalMaterialConsistency, Error> {
    verify_personal_app_material(
        inputs,
        limits,
        mcap_limits,
        verify_personal_bounded_material,
        "22ba9d8782713267f78d9e222faa77fe8a51889e",
        true,
    )
}

fn verify_personal_app_material(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
    verify_native: fn(
        PersonalMaterialInputs<'_>,
        NativeMaterialLimits,
    ) -> Result<PersonalMaterialConsistency, Error>,
    projector_revision: &'static str,
    bounded: bool,
) -> Result<PersonalMaterialConsistency, Error> {
    let archive_wire = inputs.documents[0];
    let manifest_wire = inputs.documents[1];
    let material = verify_native(inputs, limits)?;
    verify_app_parts(
        archive_wire,
        manifest_wire,
        material.source_material(),
        limits,
        mcap_limits,
        AppProfile::Personal {
            policy: material.policy(),
            projector_revision,
            bounded,
        },
    )?;
    Ok(material)
}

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
    verify_app_parts(
        archive_wire,
        manifest_wire,
        material.source_material(),
        limits,
        mcap_limits,
        AppProfile::Participant {
            projector_revision,
            corpus: corpus_wire,
        },
    )?;
    Ok(material)
}

#[derive(Clone, Copy)]
enum AppProfile<'a> {
    Participant {
        projector_revision: &'static str,
        corpus: &'a [u8],
    },
    Personal {
        policy: &'a PersonalDevicePolicy,
        projector_revision: &'static str,
        bounded: bool,
    },
}

fn verify_app_parts(
    archive_wire: &[u8],
    manifest_wire: &[u8],
    material: &NativeSourceMaterial,
    limits: NativeMaterialLimits,
    mcap_limits: &IndexLimits,
    profile: AppProfile<'_>,
) -> Result<(), Error> {
    let bounded = matches!(profile, AppProfile::Personal { bounded: true, .. });
    let archive = if bounded {
        decode_bounded_native_archive(archive_wire, limits.archive)
    } else {
        decode_native_archive(archive_wire, limits.archive)
    }
    .map_err(|error| match error {
        NativeArchiveError::ResourceLimit => Error::ResourceLimit,
        _ => Error::InvalidDocument,
    })?;
    check(archive.archive_sha256().as_slice() == material.assertion().archive_sha256)?;
    let manifest: Value =
        serde_json::from_slice(manifest_wire).map_err(|_| Error::InvalidDocument)?;
    check(sha(manifest_wire) == material.manifest().raw_sha256_hex())?;
    let projector_revision = match profile {
        AppProfile::Participant {
            projector_revision, ..
        }
        | AppProfile::Personal {
            projector_revision, ..
        } => projector_revision,
    };
    let view = archive::View::new(&archive, &manifest, projector_revision, bounded)?;
    let inventory = match profile {
        AppProfile::Participant { .. } => {
            decode_app_source_inventory(view.inventory_bytes()?, 1_048_576)
        }
        AppProfile::Personal { bounded: true, .. } => decode_bounded_personal_app_source_inventory(
            view.inventory_bytes()?,
            limits.max_document_bytes,
        ),
        AppProfile::Personal { bounded: false, .. } => {
            decode_personal_app_source_inventory(view.inventory_bytes()?, 1_048_576)
        }
    }
    .map_err(inventory_error)?;
    let lineage_groups = view.check_inventory(inventory.document())?;
    view.check_index_closure(&material.assertion().content_merkle_root_sha256)?;
    controls::verify_acquisition(&view, inventory.document())?;
    match profile {
        AppProfile::Participant { corpus, .. } => {
            context::verify(&view, inventory.document(), corpus)?;
        }
        AppProfile::Personal { policy, .. } => {
            personal_context::verify(&view, inventory.document(), policy)?;
        }
    }
    mcap::verify(&view, inventory.document(), mcap_limits, lineage_groups)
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
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(result, "{byte:02x}").expect("String write");
    }
    result
}
fn canonical(value: &Value) -> Result<Vec<u8>, Error> {
    // Keep sorted object keys even when another crate enables preserve_order.
    let mut value = value.clone();
    value.sort_all_objects();
    serde_json::to_vec(&value).map_err(|_| Error::InvalidDocument)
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
