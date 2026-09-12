//! Canonical mapping configuration shared by explicit reader and writer startup.
use super::{pins::Pin, Error};
use crate::homewalk::admission::LocalHomewalkContext;
use crate::homewalk::identities::mapping::{
    NativeIdentityMappingOwner, NativeMappingPolicy, NativePrivacyPair,
};
use crate::homewalk::model_bindings::LocalModelBindingContext;
use ed25519_dalek::SigningKey;
use engram_core::entity::{MergePolicy, PrivacyScope, ProbabilityTolerance, ScopeValue};
use engram_core::proto::PrivacyClass;
use engram_core::signature::KeyValidity;
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IdentityConfiguration {
    pub(super) signer_actor_id: String,
    pub(super) valid_from_seconds: i64,
    pub(super) valid_from_nanos: u32,
    pub(super) valid_until_seconds: i64,
    pub(super) valid_until_nanos: u32,
    pub(super) model_registrar_profile: Pin,
    pub(super) privacy_pairs: Vec<PrivacyPair>,
    pub(super) entity_privacy_scope: Vec<String>,
    pub(super) merge_minimum_probability: f64,
    pub(super) merge_probability_tolerance: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PrivacyPair {
    native: String,
    engram: String,
}

impl IdentityConfiguration {
    pub(super) async fn build(
        self,
        context: &LocalHomewalkContext,
        key: Option<SigningKey>,
    ) -> Result<NativeIdentityMappingOwner, Error> {
        let signer = Uuid::parse_str(&self.signer_actor_id).map_err(|_| Error)?;
        if signer.to_string() != self.signer_actor_id {
            return Err(Error);
        }
        let validity = KeyValidity::new(
            self.valid_from_seconds,
            self.valid_from_nanos,
            self.valid_until_seconds,
            self.valid_until_nanos,
        )
        .map_err(|_| Error)?;
        let model_bytes = self.model_registrar_profile.read(4_096, false).await?;
        let model = LocalModelBindingContext::decode_profile(&model_bytes).map_err(|_| Error)?;
        // Project only already canonically decoded fields; never infer a registrar from a request.
        let model_scope: serde_json::Value =
            serde_json::from_slice(&model_bytes).map_err(|_| Error)?;
        if model_scope["tenant_id"].as_str() != Some(context.tenant_id().to_string().as_str())
            || model_scope["site_id"].as_str() != Some(context.site_id().to_string().as_str())
            || model_scope["purpose"].as_str() != Some(context.purpose())
            || model_scope["privacy_class"].as_str() != Some(context.privacy_class().as_str_name())
        {
            return Err(Error);
        }
        let pairs = self
            .privacy_pairs
            .into_iter()
            .map(|pair| {
                NativePrivacyPair::new(
                    &pair.native,
                    PrivacyClass::from_str_name(&pair.engram).ok_or(Error)?,
                )
                .map_err(|_| Error)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let entity_scope = PrivacyScope::new(
            self.entity_privacy_scope
                .into_iter()
                .map(ScopeValue::new)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| Error)?,
        )
        .map_err(|_| Error)?;
        let receiving = NativeMappingPolicy::new(
            pairs,
            entity_scope,
            MergePolicy::new(
                self.merge_minimum_probability,
                ProbabilityTolerance::new(self.merge_probability_tolerance).map_err(|_| Error)?,
            )
            .map_err(|_| Error)?,
        )
        .map_err(|_| Error)?;
        match key {
            Some(key) => NativeIdentityMappingOwner::from_trusted_local(
                context, signer, key, validity, model, receiving,
            ),
            None => NativeIdentityMappingOwner::from_trusted_local_read_only(
                context, signer, validity, model, receiving,
            ),
        }
        .map_err(|_| Error)
    }
}
