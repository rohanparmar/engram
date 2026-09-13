//! Authenticated consent receiver; historical source consistency is not permission.

use super::native_profile::NativeProfile;
use std::fmt;

mod bridge;
mod checks;
pub(crate) use checks::RetainedConsentCorpus;
mod historical;
mod journal;
mod sources;
mod updates;
mod validation;
mod wire;

pub use journal::{ConsentJournalHead, ConsentUseRequest, CurrentConsentJournal};

use chrono::{DateTime, Utc};
use ed25519_dalek::VerifyingKey;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Value-free receiver errors; no native IDs, aliases, SQL or signatures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsentError {
    InvalidConfiguration,
    AuthorityUnavailable,
    InvalidCommand,
    AccessDenied,
    Conflict,
    Database,
}

impl fmt::Display for ConsentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for ConsentError {}

/// Trusted startup key policy. Parsing it does not enroll a participant or session.
#[derive(Clone)]
pub struct InstalledConsentAuthority {
    native_profile: NativeProfile,
    profile: wire::Profile,
    sha256: [u8; 32],
}

impl fmt::Debug for InstalledConsentAuthority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InstalledConsentAuthority(REDACTED)")
    }
}

impl InstalledConsentAuthority {
    /// Decode the separately installed receiving authority, never an HTTP profile.
    ///
    /// # Errors
    /// Fails closed without a valid explicit configuration.
    pub fn decode(wire: &[u8]) -> Result<Self, ConsentError> {
        Self::decode_profile(wire, NativeProfile::Fceb11b)
    }

    /// Decode only the separately installed aa9 authority/v2 profile.
    /// Exact bytes create a new enrollment identity; old enrollments do not move.
    /// # Errors
    /// Rejects other profiles and every invalid configuration rejected by `decode`.
    pub fn decode_aa9(wire: &[u8]) -> Result<Self, ConsentError> {
        Self::decode_profile(wire, NativeProfile::Aa9aad6)
    }

    /// Decode only the separately installed app authority/v3 profile.
    /// Exact bytes create a new enrollment identity; historical consent is not
    /// current authorization and existing enrollments do not move.
    /// # Errors
    /// Rejects other profiles and every invalid configuration rejected by `decode`.
    pub fn decode_app(wire: &[u8]) -> Result<Self, ConsentError> {
        Self::decode_profile(wire, NativeProfile::App8f16d1b)
    }

    /// Decode only the separately installed 2271d48 authority/v4 profile.
    /// Existing enrollments retain their exact prior authority identity.
    /// # Errors
    /// Rejects other profiles and all invalid configurations rejected by `decode`.
    pub fn decode_app_2271d48(wire: &[u8]) -> Result<Self, ConsentError> {
        Self::decode_profile(wire, NativeProfile::App2271d48)
    }

    fn decode_profile(wire: &[u8], native_profile: NativeProfile) -> Result<Self, ConsentError> {
        if wire.is_empty() || wire.len() > 65_536 {
            return Err(ConsentError::InvalidConfiguration);
        }
        let profile: wire::Profile =
            serde_json::from_slice(wire).map_err(|_| ConsentError::InvalidConfiguration)?;
        if Some(profile.contract_version.as_str()) != native_profile.consent_authority()
            || profile.native_revision != native_profile.revision()
            || !(1..=64 * 1024 * 1024).contains(&profile.maximum_corpus_bytes)
            || !token(&profile.source_purpose)
        {
            return Err(ConsentError::InvalidConfiguration);
        }
        for id in [
            &profile.tenant_id,
            &profile.site_id,
            &profile.receiver_actor_id,
        ] {
            uuid(id)?;
        }
        profile.enrollment_key.validate()?;
        profile.verifier_key.validate()?;
        if profile.enrollment_key.actor_id == profile.verifier_key.actor_id
            || profile.enrollment_key.public_key_hex == profile.verifier_key.public_key_hex
            || [
                &profile.enrollment_key.actor_id,
                &profile.verifier_key.actor_id,
            ]
            .contains(&&profile.receiver_actor_id)
        {
            return Err(ConsentError::InvalidConfiguration);
        }
        Ok(Self {
            native_profile,
            profile,
            sha256: Sha256::digest(wire).into(),
        })
    }

    /// Exact installed bytes, not proof that any enrollment has happened.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    pub(crate) fn matches_source_context(
        &self,
        context: &super::admission::LocalHomewalkContext,
    ) -> bool {
        self.profile.tenant_id == context.tenant_id().to_string()
            && self.profile.site_id == context.site_id().to_string()
            && self.profile.receiver_actor_id == context.operator_actor_id().to_string()
            && self.profile.source_purpose == context.purpose()
    }

    pub(crate) const fn native_profile(&self) -> NativeProfile {
        self.native_profile
    }
}

impl wire::Key {
    fn validate(&self) -> Result<(), ConsentError> {
        uuid(&self.actor_id)?;
        let key = VerifyingKey::from_bytes(&hex::<32>(&self.public_key_hex)?)
            .map_err(|_| ConsentError::InvalidConfiguration)?;
        if key.is_weak()
            || key.to_edwards().compress().to_bytes() != key.to_bytes()
            || timestamp(&self.not_before_utc)? >= timestamp(&self.not_after_utc)?
        {
            return Err(ConsentError::InvalidConfiguration);
        }
        Ok(())
    }
}

fn timestamp(value: &str) -> Result<DateTime<Utc>, ConsentError> {
    DateTime::parse_from_rfc3339(value)
        .map(|v| v.with_timezone(&Utc))
        .map_err(|_| ConsentError::InvalidConfiguration)
}

fn uuid(value: &str) -> Result<Uuid, ConsentError> {
    let id = Uuid::parse_str(value).map_err(|_| ConsentError::InvalidConfiguration)?;
    if id.get_version_num() != 7
        || id.get_variant() != uuid::Variant::RFC4122
        || id.to_string() != value
    {
        return Err(ConsentError::InvalidConfiguration);
    }
    Ok(id)
}

fn token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}

fn hex<const N: usize>(value: &str) -> Result<[u8; N], ConsentError> {
    if value.len() != N * 2
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(ConsentError::InvalidConfiguration);
    }
    let mut output = [0; N];
    for (byte, pair) in output.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        *byte = u8::from_str_radix(
            std::str::from_utf8(pair).map_err(|_| ConsentError::InvalidConfiguration)?,
            16,
        )
        .map_err(|_| ConsentError::InvalidConfiguration)?;
    }
    Ok(output)
}
