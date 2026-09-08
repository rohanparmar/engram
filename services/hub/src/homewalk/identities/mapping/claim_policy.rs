//! Explicit unqualified proposal applicability, never source qualification.

use engram_core::claim::ClaimScope;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::ArtifactVersion;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{Error, NativeIdentityMappingOwner};
use crate::homewalk::admission::LocalHomewalkContext;

const PROFILE: &str = "engram.native-proposed-normal-location/v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    contract_version: String,
    status: String,
    predicate: String,
    subject_type: String,
    value_type: String,
    source_role: String,
    evidence_relation: String,
    world_profile_sha256: String,
    model_binding_event_id: String,
}

/// Immutable trusted receiver opt-in. The exact bytes are also the candidate's
/// required applicability artifact; they never attest scene/model qualification.
pub struct NativeProposedClaimPolicy {
    scope: ClaimScope,
    source_profile: [u8; 32],
    artifact: ArtifactVersion,
    world_profile: String,
    model_binding: Uuid,
}

impl std::fmt::Debug for NativeProposedClaimPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NativeProposedClaimPolicy([REDACTED])")
    }
}

impl NativeProposedClaimPolicy {
    /// Installs no authority, Actor, source policy, model or Entity. The caller
    /// explicitly supplies the receiving Claim scope; it is not inferred from
    /// native privacy labels or Entity `PrivacyScope`.
    ///
    /// # Errors
    /// Rejects scope mismatch, oversized/unknown/duplicate profile fields and
    /// any applicability other than unqualified MODEL normal-location proposals.
    pub fn from_trusted_local(
        context: &LocalHomewalkContext,
        scope: ClaimScope,
        raw: &[u8],
    ) -> Result<Self, Error> {
        if raw.len() > 8_192 {
            return Err(Error::InvalidConfiguration);
        }
        let document: Document =
            serde_json::from_slice(raw).map_err(|_| Error::InvalidConfiguration)?;
        let model_binding = Uuid::parse_str(&document.model_binding_event_id)
            .map_err(|_| Error::InvalidConfiguration)?;
        if document.contract_version != PROFILE
            || document.status != "LOCAL_UNQUALIFIED"
            || document.predicate != "normal_location"
            || document.subject_type != "OBJECT_INSTANCE"
            || document.value_type != "PLACE"
            || document.source_role != "MODEL"
            || document.evidence_relation != "DERIVED_FROM"
            || document.world_profile_sha256.len() != 64
            || !document
                .world_profile_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || model_binding.get_version_num() != 7
            || model_binding.get_variant() != uuid::Variant::RFC4122
            || scope.tenant_id().as_bytes() != context.tenant_id().as_bytes()
            || scope.site_id().as_bytes() != context.site_id().as_bytes()
            || scope.purpose().as_str() != context.purpose()
            || Some(scope.privacy().as_str())
                != context
                    .privacy_class()
                    .as_str_name()
                    .strip_prefix("PRIVACY_CLASS_")
        {
            return Err(Error::InvalidConfiguration);
        }
        Ok(Self {
            scope,
            source_profile: *context.profile_sha256(),
            artifact: ArtifactVersion {
                name: "engram.native-proposed-normal-location".into(),
                version: "1".into(),
                content_hash: Sha256::digest(raw).to_vec(),
            },
            world_profile: document.world_profile_sha256,
            model_binding,
        })
    }

    /// Exact required candidate applicability artifact, not a qualification receipt.
    #[must_use]
    pub const fn artifact(&self) -> &ArtifactVersion {
        &self.artifact
    }

    pub(super) const fn scope(&self) -> &ClaimScope {
        &self.scope
    }
    pub(super) const fn model_binding(&self) -> Uuid {
        self.model_binding
    }
}

impl NativeIdentityMappingOwner {
    /// Explicit trusted startup opt-in; existing owners remain Claim-disabled.
    #[must_use]
    pub fn with_proposed_claims(mut self, policy: NativeProposedClaimPolicy) -> Self {
        self.claims = Some(policy);
        self
    }

    pub(crate) fn check_claim_profile(&self, profile: &WorldMemoryProfile) -> Result<(), Error> {
        if let Some(policy) = &self.claims {
            if policy.source_profile != *self.context.profile_sha256()
                || policy.world_profile != format!("{:x}", Sha256::digest(profile.exact_bytes()))
                || !profile.missing_qualification()
            {
                return Err(Error::AccessDenied);
            }
        }
        Ok(())
    }

    pub(crate) const fn creates_claims(&self) -> bool {
        self.claims.is_some()
    }
}
