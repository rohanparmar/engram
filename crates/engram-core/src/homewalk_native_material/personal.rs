//! Personal supplied material consistency, never current controller authority.

use super::{
    ManifestProfile, MaterialBytes, NativeMaterialError, NativeMaterialLimits, NativeSourceMaterial,
};
use crate::homewalk_ingest::{
    decode_personal_b830c82_source_verification, decode_personal_bounded_source_verification,
    decode_personal_source_verification,
};
use crate::homewalk_native_access_receipts::personal::{
    decode_personal_policy, verify_personal_export, verify_personal_privacy, PersonalDevicePolicy,
};
use crate::homewalk_native_access_receipts::NativeAccessReceiptError;
use crate::homewalk_native_manifest::ManifestValidationInputs;
use crate::homewalk_native_seal::NativeSealAuthenticationInput;
use std::fmt;

/// Original personal documents with no participant corpus or fabricated grant.
pub struct PersonalMaterialInputs<'a> {
    pub assertion_wire: &'a [u8],
    /// Exactly roles 1..8,11,12,13 in the personal assertion order.
    pub documents: [&'a [u8]; 11],
    pub selected_members: &'a [&'a [u8]],
    pub authentication: NativeSealAuthenticationInput<'a>,
}

/// Correlated source and personal policy, not a current permission or admission.
/// There is no participant request/corpus and no unchecked construction path.
///
/// ```compile_fail
/// use engram_core::homewalk_native_material::personal::PersonalMaterialConsistency;
/// let _: PersonalMaterialConsistency = serde_json::from_str("{}").unwrap();
/// ```
pub struct PersonalMaterialConsistency {
    source: NativeSourceMaterial,
    policy: PersonalDevicePolicy,
}

impl fmt::Debug for PersonalMaterialConsistency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PersonalMaterialConsistency([REDACTED])")
    }
}

impl PersonalMaterialConsistency {
    #[must_use]
    pub const fn source_material(&self) -> &NativeSourceMaterial {
        &self.source
    }
    #[must_use]
    pub const fn policy(&self) -> &PersonalDevicePolicy {
        &self.policy
    }
}

/// Check the explicit personal material without opening files or granting access.
/// # Errors
/// Rejects mismatched documents, policy, archive, members, receipts or limits.
pub fn verify_personal_material(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
) -> Result<PersonalMaterialConsistency, NativeMaterialError> {
    verify_personal_with_profile(
        inputs,
        limits,
        decode_personal_source_verification,
        &ManifestValidationInputs::personal_29ffae6(),
        false,
    )
}

/// Verify the exact b830 personal material under its separately retained input map.
/// # Errors
/// Rejects other assertion pairs and every inconsistency or exhausted material budget.
pub fn verify_personal_b830c82_material(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
) -> Result<PersonalMaterialConsistency, NativeMaterialError> {
    verify_personal_with_profile(
        inputs,
        limits,
        decode_personal_b830c82_source_verification,
        &ManifestValidationInputs::personal_b830c82(),
        false,
    )
}

/// Verify the exact bounded producer22ba/validatorba715806 package as one profile.
/// Personal policy/privacy/export checks remain unchanged and grant no current access.
/// # Errors
/// Rejects mixed assertions or package profiles, configured HMAC, inconsistencies and limits.
pub fn verify_personal_bounded_material(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
) -> Result<PersonalMaterialConsistency, NativeMaterialError> {
    verify_personal_with_profile(
        inputs,
        limits,
        decode_personal_bounded_source_verification,
        &ManifestValidationInputs::personal_bounded_ba715806(),
        true,
    )
}

fn verify_personal_with_profile(
    inputs: PersonalMaterialInputs<'_>,
    limits: NativeMaterialLimits,
    decode: fn(
        &[u8],
    ) -> Result<
        crate::proto::HomewalkSourceVerification,
        crate::homewalk_demo::ContractError,
    >,
    pins: &ManifestValidationInputs,
    bounded: bool,
) -> Result<PersonalMaterialConsistency, NativeMaterialError> {
    let bytes = MaterialBytes {
        assertion_wire: inputs.assertion_wire,
        documents: &inputs.documents,
        selected_members: inputs.selected_members,
    };
    super::preflight_material(&bytes, 0, limits)?;
    let assertion =
        decode(inputs.assertion_wire).map_err(|_| NativeMaterialError::InvalidAssertion)?;
    if !matches!(
        inputs.authentication,
        NativeSealAuthenticationInput::NotConfigured
    ) {
        return Err(NativeMaterialError::AuthenticationMismatch);
    }
    let maximum = limits.max_document_bytes.min(1_048_576);
    let policy = decode_personal_policy(inputs.documents[8], maximum).map_err(policy_error)?;
    let source = super::verify_package_material(
        bytes,
        limits,
        assertion,
        if bounded {
            ManifestProfile::PersonalBounded(&policy)
        } else {
            ManifestProfile::Personal(&policy, pins)
        },
        inputs.authentication,
    )?;
    let privacy_sha256 = verify_personal_privacy(
        &policy,
        source.manifest().privacy_canonical_bytes(),
        maximum,
    )
    .map_err(policy_error)?;
    verify_personal_export(
        &policy,
        inputs.documents[9],
        inputs.documents[10],
        source
            .assertion()
            .archive_sha256
            .as_slice()
            .try_into()
            .map_err(|_| NativeMaterialError::DigestMismatch)?,
        privacy_sha256,
        maximum,
    )
    .map_err(|error| match error {
        NativeAccessReceiptError::ResourceLimit => NativeMaterialError::ResourceLimit,
        _ => NativeMaterialError::ExportMismatch,
    })?;
    Ok(PersonalMaterialConsistency { source, policy })
}

fn policy_error(error: NativeAccessReceiptError) -> NativeMaterialError {
    match error {
        NativeAccessReceiptError::ResourceLimit => NativeMaterialError::ResourceLimit,
        _ => NativeMaterialError::PersonalPolicyMismatch,
    }
}
