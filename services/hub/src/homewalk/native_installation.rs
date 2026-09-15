//! Immutable trusted-startup installation, not native execution or permission.

mod personal;

use engram_core::claim::ExactTimestamp;
use engram_core::entity::ScopeValue;
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::proto::{
    ArtifactVersion, HomewalkNativeAuthentication, HomewalkSourceVerification,
};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use std::fmt;
use uuid::Uuid;

use super::admission::{review::RetainedReviews, LocalHomewalkContext};
use super::native_profile::NativeProfile;

const DESCRIPTOR_LIMIT: usize = 16 * 1024;
const ARTIFACT_LIMIT: usize = 64 * 1024 * 1024;

/// Exact server-retained input. The constructor owns a checked copy, never a path.
#[derive(Clone, Copy)]
pub struct RetainedNativeArtifact<'a> {
    pub reference: &'a ArtifactVersion,
    pub bytes: &'a [u8],
}

/// Value-free failures, including no native body, identifier, key or secret text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeInstallationError {
    ResourceLimit,
    InvalidShape,
    UnsupportedContract,
    HashMismatch,
    ReferenceMismatch,
    AuthenticationMismatch,
    ScopeMismatch,
    ActorMismatch,
    InvalidRetainedVerification,
    OutsideValidity,
}
impl fmt::Display for NativeInstallationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native installation: {self:?}")
    }
}
impl std::error::Error for NativeInstallationError {}
type Error = NativeInstallationError;

/// Out-of-band native HMAC material; neither serializable nor publicly readable.
///
/// ```compile_fail
/// use engram_hub::homewalk::native_installation::NativeHmacSecret;
/// let secret = NativeHmacSecret::from_bytes(vec![0; 32]).unwrap();
/// let leaked = serde_json::to_string(&secret).unwrap();
/// ```
pub struct NativeHmacSecret(Box<[u8]>);
impl NativeHmacSecret {
    /// Retain 32..128 bytes without exporting them. No secure-erasure claim.
    /// # Errors
    /// Rejects native secret lengths outside the pinned authentication contract.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, Error> {
        if !(32..=128).contains(&bytes.len()) {
            return Err(Error::AuthenticationMismatch);
        }
        Ok(Self(bytes.into_boxed_slice()))
    }
}
impl fmt::Debug for NativeHmacSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeHmacSecret([REDACTED])")
    }
}

/// Installed receiver configuration. Construction creates no access authority.
/// Rotate only after quiescing the old owner and resolving transaction outcomes.
///
/// ```compile_fail
/// use engram_hub::homewalk::native_installation::NativeVerifierInstallation;
/// let forged: NativeVerifierInstallation = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativeVerifierInstallation {
    profile: NativeProfile,
    descriptor: Descriptor,
    descriptor_reference: ArtifactVersion,
    descriptor_bytes: Box<[u8]>,
    verifier_reference: ArtifactVersion,
    verifier_bytes: Box<[u8]>,
    export_policy_reference: ArtifactVersion,
    export_policy_bytes: Box<[u8]>,
    authentication: InstalledAuthentication,
    valid_from: ExactTimestamp,
    valid_until: ExactTimestamp,
    personal_policy: Option<personal::InstalledPersonalPolicy>,
}
impl fmt::Debug for NativeVerifierInstallation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeVerifierInstallation([REDACTED])")
    }
}
impl NativeVerifierInstallation {
    /// Install exact retained inputs under explicit trusted receiving bounds.
    /// Native producer bodies stay opaque; this does not run or qualify them.
    /// # Errors
    /// Rejects budgets, closed descriptor shape, references, hashes or auth input.
    pub fn from_retained(
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        hmac_secret: Option<NativeHmacSecret>,
        max_artifact_bytes: usize,
    ) -> Result<Self, Error> {
        Self::from_retained_profile(
            NativeProfile::Fceb11b,
            descriptor,
            verifier,
            export_policy,
            hmac_secret,
            max_artifact_bytes,
            None,
        )
    }

    /// Install the separately versioned aa9 descriptor and exact opaque artifacts.
    /// This creates no enrollment, source authority or empirical qualification.
    /// # Errors
    /// Rejects other profiles and the same bounds, hashes and authentication
    /// mismatches as [`Self::from_retained`].
    pub fn from_aa9_retained(
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        hmac_secret: Option<NativeHmacSecret>,
        max_artifact_bytes: usize,
    ) -> Result<Self, Error> {
        Self::from_retained_profile(
            NativeProfile::Aa9aad6,
            descriptor,
            verifier,
            export_policy,
            hmac_secret,
            max_artifact_bytes,
            None,
        )
    }

    /// Install the explicit unsigned app profile and exact opaque artifacts.
    /// Native authentication stays `NOT_CONFIGURED`; source signatures and current
    /// consent are checked separately and are not native HMAC verification.
    /// # Errors
    /// Rejects HMAC input, other profiles and all ordinary installation failures.
    pub fn from_app_retained(
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        hmac_secret: Option<NativeHmacSecret>,
        max_artifact_bytes: usize,
    ) -> Result<Self, Error> {
        if hmac_secret.is_some() {
            return Err(Error::AuthenticationMismatch);
        }
        Self::from_retained_profile(
            NativeProfile::App8f16d1b,
            descriptor,
            verifier,
            export_policy,
            hmac_secret,
            max_artifact_bytes,
            None,
        )
    }

    /// Install only the explicit unsigned 2271d48 app descriptor. This neither
    /// changes prior installations nor grants current source or consent access.
    /// # Errors
    /// Rejects other profiles, HMAC input and ordinary installation failures.
    pub fn from_app_2271d48_retained(
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        hmac_secret: Option<NativeHmacSecret>,
        max_artifact_bytes: usize,
    ) -> Result<Self, Error> {
        if hmac_secret.is_some() {
            return Err(Error::AuthenticationMismatch);
        }
        Self::from_retained_profile(
            NativeProfile::App2271d48,
            descriptor,
            verifier,
            export_policy,
            hmac_secret,
            max_artifact_bytes,
            None,
        )
    }

    /// Install the explicitly approved personal policy and unsigned native
    /// profile. The fourth artifact is distinct from both opaque producer bodies;
    /// no participant journal, grant or ownership attestation is manufactured.
    /// Construction creates no current controller or source/read permission.
    /// # Errors
    /// Rejects missing, mixed, unbound, unsupported or over-budget configuration.
    pub fn from_personal_retained(
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        personal_policy: RetainedNativeArtifact<'_>,
        max_artifact_bytes: usize,
    ) -> Result<Self, Error> {
        Self::from_retained_profile(
            NativeProfile::Personal3def75f,
            descriptor,
            verifier,
            export_policy,
            None,
            max_artifact_bytes,
            Some(personal_policy),
        )
    }

    /// Install only the exact b830 personal descriptor and approved applicability.
    /// Construction creates no current source/controller/read authority.
    /// # Errors
    /// Rejects mixed profiles, unbound policy, unsupported configuration and budgets.
    pub fn from_personal_b830c82_retained(
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        personal_policy: RetainedNativeArtifact<'_>,
        max_artifact_bytes: usize,
    ) -> Result<Self, Error> {
        Self::from_retained_profile(
            NativeProfile::PersonalB830c82,
            descriptor,
            verifier,
            export_policy,
            None,
            max_artifact_bytes,
            Some(personal_policy),
        )
    }

    /// Retain only the exact bounded personal descriptor and approved policy.
    /// Construction grants no source/controller/read authority or native qualification.
    /// # Errors
    /// Rejects mixed profiles, unbound policy, unsupported configuration and budgets.
    pub fn from_personal_bounded_retained(
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        personal_policy: RetainedNativeArtifact<'_>,
        max_artifact_bytes: usize,
    ) -> Result<Self, Error> {
        Self::from_retained_profile(
            NativeProfile::PersonalBounded22ba9d8,
            descriptor,
            verifier,
            export_policy,
            None,
            max_artifact_bytes,
            Some(personal_policy),
        )
    }

    fn from_retained_profile(
        profile: NativeProfile,
        descriptor: RetainedNativeArtifact<'_>,
        verifier: RetainedNativeArtifact<'_>,
        export_policy: RetainedNativeArtifact<'_>,
        hmac_secret: Option<NativeHmacSecret>,
        max_artifact_bytes: usize,
        personal_policy: Option<RetainedNativeArtifact<'_>>,
    ) -> Result<Self, Error> {
        // Charge all inputs before hashing, parsing or copying any of them.
        if !(1..=ARTIFACT_LIMIT).contains(&max_artifact_bytes)
            || descriptor.bytes.is_empty()
            || descriptor.bytes.len() > DESCRIPTOR_LIMIT
            || verifier.bytes.is_empty()
            || verifier.bytes.len() > max_artifact_bytes
            || export_policy.bytes.is_empty()
            || export_policy.bytes.len() > max_artifact_bytes
            || personal_policy.is_some_and(|artifact| {
                artifact.bytes.is_empty()
                    || artifact.bytes.len() > DESCRIPTOR_LIMIT
                    || artifact.bytes.len() > max_artifact_bytes
            })
        {
            return Err(Error::ResourceLimit);
        }
        for artifact in [&descriptor, &verifier, &export_policy] {
            check_artifact(artifact)?;
        }
        if let Some(artifact) = &personal_policy {
            check_artifact(artifact)?;
        }
        let body: Descriptor =
            serde_json::from_slice(descriptor.bytes).map_err(|_| Error::InvalidShape)?;
        let (valid_from, valid_until) = body.check(profile)?;
        if profile.is_personal() != personal_policy.is_some() {
            return Err(Error::InvalidShape);
        }
        if body.name != descriptor.reference.name
            || body.version != descriptor.reference.version
            || body.verifier_artifact.reference()? != *verifier.reference
            || body.export_policy.reference()? != *export_policy.reference
        {
            return Err(Error::ReferenceMismatch);
        }
        let personal_policy = personal_policy
            .map(|artifact| personal::InstalledPersonalPolicy::from_retained(artifact, &body))
            .transpose()?;
        let authentication = match (&body.authentication, hmac_secret) {
            (Authentication::Hmac { key_id }, Some(secret)) => InstalledAuthentication::Hmac {
                key_id: key_id.clone(),
                secret,
            },
            (Authentication::SignedExport {}, None) => InstalledAuthentication::SignedExport,
            _ => return Err(Error::AuthenticationMismatch),
        };
        Ok(Self {
            profile,
            descriptor: body,
            descriptor_reference: descriptor.reference.clone(),
            descriptor_bytes: descriptor.bytes.into(),
            verifier_reference: verifier.reference.clone(),
            verifier_bytes: verifier.bytes.into(),
            export_policy_reference: export_policy.reference.clone(),
            export_policy_bytes: export_policy.bytes.into(),
            authentication,
            valid_from,
            valid_until,
            personal_policy,
        })
    }

    pub(crate) const fn native_profile(&self) -> NativeProfile {
        self.profile
    }

    /// Pure diagnostic check of the half-open owner-time installation interval.
    /// It neither checks current policy/consent nor grants permission.
    /// # Errors
    /// Rejects instants before `valid_from` or at/after `valid_until`.
    pub fn check_installation_time(&self, at: ExactTimestamp) -> Result<(), Error> {
        if at < self.valid_from || at >= self.valid_until {
            return Err(Error::OutsideValidity);
        }
        Ok(())
    }
    #[must_use]
    pub const fn descriptor_reference(&self) -> &ArtifactVersion {
        &self.descriptor_reference
    }
    #[must_use]
    pub fn descriptor_bytes(&self) -> &[u8] {
        &self.descriptor_bytes
    }
    #[must_use]
    pub const fn verifier_reference(&self) -> &ArtifactVersion {
        &self.verifier_reference
    }
    #[must_use]
    pub fn verifier_bytes(&self) -> &[u8] {
        &self.verifier_bytes
    }
    #[must_use]
    pub const fn export_policy_reference(&self) -> &ArtifactVersion {
        &self.export_policy_reference
    }
    #[must_use]
    pub fn export_policy_bytes(&self) -> &[u8] {
        &self.export_policy_bytes
    }
    /// Exact separately retained personal policy identity, never a capability.
    #[must_use]
    pub fn personal_policy_reference(&self) -> Option<&ArtifactVersion> {
        self.personal_policy
            .as_ref()
            .map(|policy| &policy.reference)
    }
    /// Sensitive trusted policy bytes; callers must not place them in logs.
    #[must_use]
    pub fn personal_policy_bytes(&self) -> Option<&[u8]> {
        self.personal_policy
            .as_ref()
            .map(|policy| policy.bytes.as_ref())
    }
    #[must_use]
    pub fn native_tenant_id(&self) -> &str {
        &self.descriptor.native_tenant_id
    }
    #[must_use]
    pub fn native_site_id(&self) -> &str {
        &self.descriptor.native_site_id
    }
    #[must_use]
    pub fn native_export_purpose(&self) -> &str {
        &self.descriptor.native_export_purpose
    }

    pub(crate) fn check_personal_context(
        &self,
        context: &LocalHomewalkContext,
    ) -> Result<&ArtifactVersion, Error> {
        if !self.profile.is_personal() {
            return Err(Error::UnsupportedContract);
        }
        self.check_context(context)?;
        let policy = self.personal_policy.as_ref().ok_or(Error::InvalidShape)?;
        policy.check_controller(context)?;
        Ok(&policy.reference)
    }

    pub(crate) fn check_personal_capture(
        &self,
        context: &LocalHomewalkContext,
        capture: &engram_core::homewalk_native_access_receipts::personal::PersonalDevicePolicy,
    ) -> Result<(), Error> {
        self.check_personal_context(context)?;
        if capture.tenant_id() != self.native_tenant_id()
            || capture.site_id() != self.native_site_id()
        {
            return Err(Error::ScopeMismatch);
        }
        self.personal_policy
            .as_ref()
            .ok_or(Error::InvalidShape)?
            .check_capture(capture)
    }

    fn check_context(&self, context: &LocalHomewalkContext) -> Result<(), Error> {
        let body = &self.descriptor;
        if uuid(&body.engram_tenant_id)? != context.tenant_id()
            || uuid(&body.engram_site_id)? != context.site_id()
            || body.engram_purpose != context.purpose()
            || body.producer_namespace != context.producer_namespace()
            || digest(&body.source_profile_sha256)? != *context.profile_sha256()
        {
            return Err(Error::ScopeMismatch);
        }
        Ok(())
    }

    /// `RetainedReviews` already resolves immutable SERVICE/BRIDGE admission and
    /// current source policy. Re-resolve and bind again after I/O; this is not a
    /// cached permit. Final owner time and current-consent checks remain required.
    pub(crate) fn bind<'a>(
        &'a self,
        context: &LocalHomewalkContext,
        retained: &RetainedReviews,
        at: ExactTimestamp,
    ) -> Result<BoundNativeInstallation<'a>, Error> {
        self.bind_sources(context, retained.native_sources(), at)
    }

    pub(crate) fn bind_sources<'a>(
        &'a self,
        context: &LocalHomewalkContext,
        retained: &super::admission::native_sources::RetainedNativeSources,
        at: ExactTimestamp,
    ) -> Result<BoundNativeInstallation<'a>, Error> {
        self.check_installation_time(at)?;
        if let Some(policy) = &self.personal_policy {
            policy.check_controller(context)?;
        }
        if retained.profile() != self.profile {
            return Err(Error::InvalidRetainedVerification);
        }
        self.check_context(context)?;
        let body = &self.descriptor;
        let event = retained.assertion_event();
        let actor = Uuid::from_slice(&event.source_actor_id).map_err(|_| Error::ActorMismatch)?;
        if body
            .verification_actor_ids
            .binary_search(&actor.to_string())
            .is_err()
        {
            return Err(Error::ActorMismatch);
        }
        let assertion = retained.assertion();
        if assertion.verifier_artifact.as_ref() != Some(&self.verifier_reference)
            || assertion.export_policy.as_ref() != Some(&self.export_policy_reference)
        {
            return Err(Error::ReferenceMismatch);
        }
        let expected_auth = match body.authentication {
            Authentication::Hmac { .. } => HomewalkNativeAuthentication::Verified,
            Authentication::SignedExport {} => HomewalkNativeAuthentication::NotConfigured,
        };
        if assertion.native_profile != body.native_profile
            || assertion.authentication != expected_auth as i32
        {
            return Err(Error::AuthenticationMismatch);
        }
        Ok(BoundNativeInstallation {
            installation: self,
            assertion: assertion.clone(),
        })
    }
}

/// Internal point-in-time binding; no constructor accepts a caller assertion.
pub(crate) struct BoundNativeInstallation<'a> {
    installation: &'a NativeVerifierInstallation,
    assertion: HomewalkSourceVerification,
}
impl BoundNativeInstallation<'_> {
    pub(crate) const fn assertion(&self) -> &HomewalkSourceVerification {
        &self.assertion
    }
    pub(crate) fn native_tenant_id(&self) -> &str {
        self.installation.native_tenant_id()
    }
    pub(crate) fn native_site_id(&self) -> &str {
        self.installation.native_site_id()
    }
    pub(crate) fn native_export_purpose(&self) -> &str {
        self.installation.native_export_purpose()
    }
    pub(crate) const fn descriptor_reference(&self) -> &ArtifactVersion {
        self.installation.descriptor_reference()
    }
    pub(crate) fn recheck_time(&self, at: ExactTimestamp) -> Result<(), Error> {
        self.installation.check_installation_time(at)
    }
    pub(crate) fn authentication(&self) -> NativeSealAuthenticationInput<'_> {
        match &self.installation.authentication {
            InstalledAuthentication::Hmac { key_id, secret } => {
                NativeSealAuthenticationInput::Hmac {
                    expected_key_id: key_id,
                    secret: &secret.0,
                }
            }
            InstalledAuthentication::SignedExport => NativeSealAuthenticationInput::NotConfigured,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    contract_version: String,
    name: String,
    version: String,
    homewalk_revision: String,
    native_profile: String,
    engram_tenant_id: String,
    engram_site_id: String,
    engram_purpose: String,
    producer_namespace: String,
    source_profile_sha256: String,
    native_tenant_id: String,
    native_site_id: String,
    native_export_purpose: String,
    verification_actor_ids: Vec<String>,
    valid_from: Timestamp,
    valid_until: Timestamp,
    verifier_artifact: Reference,
    export_policy: Reference,
    authentication: Authentication,
    #[serde(default, deserialize_with = "present_reference")]
    personal_policy: Option<Reference>,
}
impl Descriptor {
    fn check(&self, profile: NativeProfile) -> Result<(ExactTimestamp, ExactTimestamp), Error> {
        if self.contract_version != profile.installation()
            || self.homewalk_revision != profile.revision()
            || self.native_profile != profile.verification()
        {
            return Err(Error::UnsupportedContract);
        }
        let personal = profile.is_personal();
        if personal != self.personal_policy.is_some()
            || (personal
                && (self.native_export_purpose != "EXPORT"
                    || !matches!(self.authentication, Authentication::SignedExport {})))
        {
            return Err(Error::InvalidShape);
        }
        uuid(&self.engram_tenant_id)?;
        uuid(&self.engram_site_id)?;
        digest(&self.source_profile_sha256)?;
        ScopeValue::new(self.engram_purpose.clone()).map_err(|_| Error::InvalidShape)?;
        ScopeValue::new(self.producer_namespace.clone()).map_err(|_| Error::InvalidShape)?;
        let tenant = self
            .native_tenant_id
            .strip_prefix("tenant:")
            .ok_or(Error::InvalidShape)?;
        let site = self
            .native_site_id
            .strip_prefix("hw:v2:site:")
            .ok_or(Error::InvalidShape)?;
        if !opaque(&self.name)
            || !opaque(&self.version)
            || self.engram_purpose == "*"
            || !token(tenant, 3, 64)
            || site.len() != 65
            || !site.starts_with(&format!("{}:", "0".repeat(32)))
            || !site[33..].bytes().all(lower_hex)
            || site[33..].bytes().all(|b| b == b'0')
            || !matches!(
                self.native_export_purpose.as_str(),
                "BENCHMARK"
                    | "CAPTURE"
                    | "DELETION"
                    | "EXPORT"
                    | "RECONSTRUCTION"
                    | "REVIEW"
                    | "SIMULATION"
                    | "SUPPORT"
            )
            || !(1..=256).contains(&self.verification_actor_ids.len())
            || !self
                .verification_actor_ids
                .windows(2)
                .all(|pair| pair[0] < pair[1])
        {
            return Err(Error::InvalidShape);
        }
        for actor in &self.verification_actor_ids {
            uuid(actor)?;
        }
        if let Authentication::Hmac { key_id } = &self.authentication {
            if !token(key_id, 1, 128) {
                return Err(Error::InvalidShape);
            }
        }
        let start = self.valid_from.exact()?;
        let end = self.valid_until.exact()?;
        if start >= end {
            return Err(Error::InvalidShape);
        }
        Ok((start, end))
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Timestamp {
    seconds: i64,
    nanos: u32,
}
impl Timestamp {
    fn exact(&self) -> Result<ExactTimestamp, Error> {
        ExactTimestamp::new(self.seconds, self.nanos).map_err(|_| Error::InvalidShape)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    name: String,
    version: String,
    content_sha256: String,
}
fn present_reference<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Reference>, D::Error> {
    // Omission is allowed only for old descriptors. A present null must not
    // become omission and accidentally relax the old closed-shape contract.
    Reference::deserialize(deserializer).map(Some)
}
impl Reference {
    fn reference(&self) -> Result<ArtifactVersion, Error> {
        if !opaque(&self.name) || !opaque(&self.version) {
            return Err(Error::InvalidShape);
        }
        Ok(ArtifactVersion {
            name: self.name.clone(),
            version: self.version.clone(),
            content_hash: digest(&self.content_sha256)?.to_vec(),
        })
    }
}
#[derive(Deserialize)]
#[serde(tag = "mode", deny_unknown_fields)]
enum Authentication {
    #[serde(rename = "HMAC_SHA256_V1")]
    Hmac { key_id: String },
    #[serde(rename = "SIGNED_EXPORT_ASSERTION_WITH_NATIVE_AUTH_NOT_CONFIGURED_V1")]
    SignedExport {},
}
enum InstalledAuthentication {
    Hmac {
        key_id: String,
        secret: NativeHmacSecret,
    },
    SignedExport,
}
fn check_artifact(artifact: &RetainedNativeArtifact<'_>) -> Result<(), Error> {
    if !opaque(&artifact.reference.name)
        || !opaque(&artifact.reference.version)
        || artifact.reference.content_hash.len() != 32
    {
        return Err(Error::InvalidShape);
    }
    if Sha256::digest(artifact.bytes).as_slice() != artifact.reference.content_hash {
        return Err(Error::HashMismatch);
    }
    Ok(())
}
fn opaque(value: &str) -> bool {
    (1..=256).contains(&value.len()) && !value.chars().any(char::is_control)
}
fn uuid(value: &str) -> Result<Uuid, Error> {
    let parsed = Uuid::parse_str(value).map_err(|_| Error::InvalidShape)?;
    if parsed.get_version_num() != 7
        || parsed.get_variant() != uuid::Variant::RFC4122
        || parsed.to_string() != value
    {
        return Err(Error::InvalidShape);
    }
    Ok(parsed)
}
fn token(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.len())
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
fn lower_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
}
fn digest(value: &str) -> Result<[u8; 32], Error> {
    if value.len() != 64 || !value.bytes().all(lower_hex) {
        return Err(Error::InvalidShape);
    }
    let mut out = [0; 32];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
            .map_err(|_| Error::InvalidShape)?;
    }
    Ok(out)
}
