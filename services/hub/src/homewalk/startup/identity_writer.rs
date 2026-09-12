//! Explicit pinned SERVICE signer; never source/key/consent provisioning.
use super::{
    identity::IdentityConfiguration,
    pins::{self, Pin},
    Error,
};
use crate::homewalk::admission::LocalHomewalkContext;
use crate::homewalk::identities::NativeIdentityMappingOwner;
use ed25519_dalek::SigningKey;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    contract_version: String,
    source_profile_sha256: String,
    identity: IdentityConfiguration,
    signing_key: Pin,
}

pub(super) async fn load(
    path: &Path,
    sha256: &str,
    context: &LocalHomewalkContext,
) -> Result<NativeIdentityMappingOwner, Error> {
    let bytes = Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(65_536, true)
    .await?;
    let config: Configuration = serde_json::from_slice(&bytes).map_err(|_| Error)?;
    if config.contract_version != "engram.local-native-identity-writer/v1"
        || pins::digest(&config.source_profile_sha256)? != *context.profile_sha256()
    {
        return Err(Error);
    }
    let mut raw = config.signing_key.read(32, true).await?;
    let key = SigningKey::from_bytes(raw.as_slice().try_into().map_err(|_| Error)?);
    raw.fill(0);
    config.identity.build(context, Some(key)).await
}
