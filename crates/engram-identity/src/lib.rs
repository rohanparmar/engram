#![forbid(unsafe_code)]

//! Certificate-backed workload identity authorization for Engram transports.
//!
//! TLS remains responsible for certificate-chain and proof-of-possession
//! validation. This adapter applies Engram's authorization policy to the
//! already verified leaf certificate: exactly one SPIFFE URI SAN, bounded
//! lifetime, explicit tenant/site/robot registration, and local revocations.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Display, Formatter};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest as _, Sha256};
use spiffe::SpiffeId;
use uuid::{Uuid, Variant};
use x509_parser::extensions::GeneralName;
use x509_parser::pem::parse_x509_pem;
use x509_parser::prelude::{parse_x509_certificate, ASN1Time, X509Certificate};

#[cfg(unix)]
use rustix::fs::{open, Mode, OFlags};

/// Maximum bytes accepted for one materialized certificate, key, or bundle.
pub const MAXIMUM_PEM_FILE_BYTES: u64 = 1_048_576;

/// Exact tenant/site/robot binding assigned to one workload identity.
#[allow(
    clippy::struct_field_names,
    reason = "canonical Engram Scope identity field names"
)]
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct RobotWorkloadScope {
    tenant_id: [u8; 16],
    site_id: [u8; 16],
    robot_id: [u8; 16],
}

impl Debug for RobotWorkloadScope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RobotWorkloadScope")
            .field("tenant_id", &"<redacted>")
            .field("site_id", &"<redacted>")
            .field("robot_id", &"<redacted>")
            .finish()
    }
}

impl RobotWorkloadScope {
    /// Validates one `UUIDv7` tenant/site/robot binding.
    ///
    /// # Errors
    ///
    /// Returns [`WorkloadIdentityError::InvalidScope`] if any component is not
    /// an RFC 4122 `UUIDv7` value.
    pub fn try_new(
        tenant_id: [u8; 16],
        site_id: [u8; 16],
        robot_id: [u8; 16],
    ) -> Result<Self, WorkloadIdentityError> {
        if [tenant_id, site_id, robot_id]
            .into_iter()
            .any(|identity| !is_uuid_v7(identity))
        {
            return Err(WorkloadIdentityError::InvalidScope);
        }
        Ok(Self {
            tenant_id,
            site_id,
            robot_id,
        })
    }

    #[must_use]
    pub const fn tenant_id(self) -> [u8; 16] {
        self.tenant_id
    }

    #[must_use]
    pub const fn site_id(self) -> [u8; 16] {
        self.site_id
    }

    #[must_use]
    pub const fn robot_id(self) -> [u8; 16] {
        self.robot_id
    }
}

/// One configured SPIFFE identity and its authorized robot scope.
#[derive(Clone, Eq, PartialEq)]
pub struct WorkloadRegistration {
    spiffe_id: SpiffeId,
    scope: RobotWorkloadScope,
}

impl Debug for WorkloadRegistration {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorkloadRegistration")
            .field("spiffe_id", &"<redacted>")
            .field("scope", &self.scope)
            .finish()
    }
}

impl WorkloadRegistration {
    /// Creates one exact SPIFFE-ID-to-robot-Scope binding.
    ///
    /// # Errors
    ///
    /// Rejects an invalid SPIFFE ID.
    pub fn try_new(
        spiffe_id: impl AsRef<str>,
        scope: RobotWorkloadScope,
    ) -> Result<Self, WorkloadIdentityError> {
        let spiffe_id =
            SpiffeId::new(spiffe_id).map_err(|_| WorkloadIdentityError::InvalidSpiffeId)?;
        Ok(Self { spiffe_id, scope })
    }
}

/// Explicit identity and leaf-certificate revocations.
#[derive(Clone, Default, Eq, PartialEq)]
pub struct WorkloadRevocations {
    spiffe_ids: Vec<String>,
    certificate_sha256: BTreeSet<[u8; 32]>,
}

impl Debug for WorkloadRevocations {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorkloadRevocations")
            .field("spiffe_id_count", &self.spiffe_ids.len())
            .field("certificate_sha256_count", &self.certificate_sha256.len())
            .finish()
    }
}

impl WorkloadRevocations {
    /// Adds an identity-level revocation. Configuration is validated when the
    /// authorizer is built.
    #[must_use]
    pub fn revoke_spiffe_id(mut self, spiffe_id: impl Into<String>) -> Self {
        self.spiffe_ids.push(spiffe_id.into());
        self
    }

    /// Adds a leaf-certificate-specific SHA-256 revocation.
    #[must_use]
    pub fn revoke_certificate_sha256(mut self, fingerprint: [u8; 32]) -> Self {
        self.certificate_sha256.insert(fingerprint);
        self
    }
}

/// Authorized peer evidence returned by the certificate adapter.
#[derive(Clone, Eq, PartialEq)]
pub struct AuthorizedRobotWorkload {
    spiffe_id: SpiffeId,
    scope: RobotWorkloadScope,
    certificate_sha256: [u8; 32],
}

impl Debug for AuthorizedRobotWorkload {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorizedRobotWorkload")
            .field("spiffe_id", &"<redacted>")
            .field("scope", &self.scope)
            .field("certificate_sha256", &"<redacted>")
            .finish()
    }
}

impl AuthorizedRobotWorkload {
    #[must_use]
    pub fn spiffe_id(&self) -> String {
        self.spiffe_id.to_string()
    }

    #[must_use]
    pub const fn scope(&self) -> RobotWorkloadScope {
        self.scope
    }

    #[must_use]
    pub const fn certificate_sha256(&self) -> [u8; 32] {
        self.certificate_sha256
    }
}

/// Certificate adapter applied after the TLS stack verifies the peer chain.
#[derive(Clone)]
pub struct CertificateWorkloadAuthorizer {
    maximum_certificate_lifetime: Duration,
    registrations: BTreeMap<SpiffeId, RobotWorkloadScope>,
    revoked_spiffe_ids: BTreeSet<SpiffeId>,
    revoked_certificate_sha256: BTreeSet<[u8; 32]>,
}

impl Debug for CertificateWorkloadAuthorizer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CertificateWorkloadAuthorizer")
            .field(
                "maximum_certificate_lifetime",
                &self.maximum_certificate_lifetime,
            )
            .field("registration_count", &self.registrations.len())
            .field("revoked_identity_count", &self.revoked_spiffe_ids.len())
            .field(
                "revoked_certificate_count",
                &self.revoked_certificate_sha256.len(),
            )
            .finish()
    }
}

impl CertificateWorkloadAuthorizer {
    /// Builds a fail-closed certificate policy.
    ///
    /// # Errors
    ///
    /// Rejects a zero lifetime, no registrations, duplicate identities, or an
    /// invalid revoked SPIFFE ID.
    pub fn try_new(
        maximum_certificate_lifetime: Duration,
        registrations: Vec<WorkloadRegistration>,
        revocations: WorkloadRevocations,
    ) -> Result<Self, WorkloadIdentityError> {
        if maximum_certificate_lifetime.is_zero() || registrations.is_empty() {
            return Err(WorkloadIdentityError::InvalidConfiguration);
        }
        let mut by_id = BTreeMap::new();
        for registration in registrations {
            if by_id
                .insert(registration.spiffe_id, registration.scope)
                .is_some()
            {
                return Err(WorkloadIdentityError::DuplicateIdentity);
            }
        }
        let revoked_spiffe_ids = revocations
            .spiffe_ids
            .into_iter()
            .map(|identity| {
                SpiffeId::new(identity).map_err(|_| WorkloadIdentityError::InvalidSpiffeId)
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            maximum_certificate_lifetime,
            registrations: by_id,
            revoked_spiffe_ids,
            revoked_certificate_sha256: revocations.certificate_sha256,
        })
    }

    /// Authorizes an already TLS-verified leaf certificate for one expected
    /// tenant/site/robot Scope at a caller-supplied time.
    ///
    /// # Errors
    ///
    /// Fails closed for malformed, ambiguous, invalid, unknown, revoked,
    /// expired, not-yet-valid, overlong, or wrong-Scope certificates.
    pub fn authorize_leaf_der(
        &self,
        leaf_der: &[u8],
        expected_scope: RobotWorkloadScope,
        now: SystemTime,
    ) -> Result<AuthorizedRobotWorkload, WorkloadIdentityError> {
        let (remainder, certificate) = parse_x509_certificate(leaf_der)
            .map_err(|_| WorkloadIdentityError::MalformedCertificate)?;
        if !remainder.is_empty() {
            return Err(WorkloadIdentityError::MalformedCertificate);
        }
        validate_certificate_lifetime(&certificate, self.maximum_certificate_lifetime, now)?;

        let san = certificate
            .subject_alternative_name()
            .map_err(|_| WorkloadIdentityError::MalformedCertificate)?
            .ok_or(WorkloadIdentityError::MissingSpiffeId)?;
        let mut uri_names = san
            .value
            .general_names
            .iter()
            .filter_map(|name| match name {
                GeneralName::URI(uri) => Some(*uri),
                _ => None,
            });
        let uri = uri_names
            .next()
            .ok_or(WorkloadIdentityError::MissingSpiffeId)?;
        if uri_names.next().is_some() {
            return Err(WorkloadIdentityError::AmbiguousSpiffeId);
        }
        let spiffe_id = SpiffeId::new(uri).map_err(|_| WorkloadIdentityError::InvalidSpiffeId)?;
        validate_x509_svid_leaf_profile(&certificate, &spiffe_id, san.critical)?;
        let fingerprint: [u8; 32] = Sha256::digest(leaf_der).into();
        if self.revoked_spiffe_ids.contains(&spiffe_id)
            || self.revoked_certificate_sha256.contains(&fingerprint)
        {
            return Err(WorkloadIdentityError::RevokedIdentity);
        }
        let scope = self
            .registrations
            .get(&spiffe_id)
            .copied()
            .ok_or(WorkloadIdentityError::UnknownIdentity)?;
        if scope != expected_scope {
            return Err(WorkloadIdentityError::ScopeMismatch);
        }
        Ok(AuthorizedRobotWorkload {
            spiffe_id,
            scope,
            certificate_sha256: fingerprint,
        })
    }
}

/// Reads one bounded, nonempty regular PEM file without following symlinks.
///
/// # Errors
///
/// Returns [`WorkloadIdentityError::InvalidCredentialFile`] if metadata or
/// reads fail, the path is not a regular file, or the file exceeds the fixed
/// one-mebibyte material bound.
pub fn read_bounded_pem_file(path: &Path) -> Result<Vec<u8>, WorkloadIdentityError> {
    let file = open_direct_nonblocking_file(path)?;
    let opened_metadata = file
        .metadata()
        .map_err(|_| WorkloadIdentityError::InvalidCredentialFile)?;
    if !opened_metadata.file_type().is_file()
        || opened_metadata.len() == 0
        || opened_metadata.len() > MAXIMUM_PEM_FILE_BYTES
    {
        return Err(WorkloadIdentityError::InvalidCredentialFile);
    }
    let mut bytes = Vec::with_capacity(
        usize::try_from(opened_metadata.len())
            .map_err(|_| WorkloadIdentityError::InvalidCredentialFile)?,
    );
    file.take(MAXIMUM_PEM_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| WorkloadIdentityError::InvalidCredentialFile)?;
    if bytes.is_empty()
        || u64::try_from(bytes.len()).map_or(true, |length| length > MAXIMUM_PEM_FILE_BYTES)
    {
        return Err(WorkloadIdentityError::InvalidCredentialFile);
    }
    Ok(bytes)
}

#[cfg(unix)]
fn open_direct_nonblocking_file(path: &Path) -> Result<File, WorkloadIdentityError> {
    let descriptor = open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| WorkloadIdentityError::InvalidCredentialFile)?;
    Ok(File::from(descriptor))
}

#[cfg(not(unix))]
fn open_direct_nonblocking_file(_path: &Path) -> Result<File, WorkloadIdentityError> {
    Err(WorkloadIdentityError::InvalidCredentialFile)
}

/// Validates the first certificate in a PEM chain against a current-time and
/// maximum-lifetime policy. This is used for the Hub service leaf, whose
/// current adapter identity is DNS SAN plus a pinned site CA rather than a
/// workload SPIFFE URI.
///
/// # Errors
///
/// Fails for malformed PEM/DER, invalid time, non-current leaves, a zero
/// policy lifetime, or a leaf whose total validity exceeds the policy.
pub fn validate_certificate_pem_lifetime(
    pem_bytes: &[u8],
    maximum_certificate_lifetime: Duration,
    now: SystemTime,
) -> Result<(), WorkloadIdentityError> {
    if maximum_certificate_lifetime.is_zero() {
        return Err(WorkloadIdentityError::InvalidConfiguration);
    }
    let (_, pem) =
        parse_x509_pem(pem_bytes).map_err(|_| WorkloadIdentityError::MalformedCertificate)?;
    if pem.label != "CERTIFICATE" {
        return Err(WorkloadIdentityError::MalformedCertificate);
    }
    let (remainder, certificate) = parse_x509_certificate(&pem.contents)
        .map_err(|_| WorkloadIdentityError::MalformedCertificate)?;
    if !remainder.is_empty() {
        return Err(WorkloadIdentityError::MalformedCertificate);
    }
    validate_certificate_lifetime(&certificate, maximum_certificate_lifetime, now)
}

/// Computes the exact leaf DER fingerprint used by certificate revocations.
#[must_use]
pub fn certificate_sha256(leaf_der: &[u8]) -> [u8; 32] {
    Sha256::digest(leaf_der).into()
}

/// Stable fail-closed authorization classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkloadIdentityError {
    InvalidConfiguration,
    InvalidScope,
    InvalidSpiffeId,
    DuplicateIdentity,
    InvalidTime,
    InvalidCredentialFile,
    MalformedCertificate,
    InvalidX509SvidProfile,
    MissingSpiffeId,
    AmbiguousSpiffeId,
    CertificateNotYetValid,
    CertificateExpired,
    CertificateLifetimeExceeded,
    UnknownIdentity,
    RevokedIdentity,
    ScopeMismatch,
}

impl WorkloadIdentityError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidConfiguration => "INVALID_IDENTITY_CONFIGURATION",
            Self::InvalidScope => "INVALID_WORKLOAD_SCOPE",
            Self::InvalidSpiffeId => "INVALID_SPIFFE_ID",
            Self::DuplicateIdentity => "DUPLICATE_WORKLOAD_IDENTITY",
            Self::InvalidTime => "INVALID_AUTHORIZATION_TIME",
            Self::InvalidCredentialFile => "INVALID_WORKLOAD_CREDENTIAL_FILE",
            Self::MalformedCertificate => "MALFORMED_WORKLOAD_CERTIFICATE",
            Self::InvalidX509SvidProfile => "INVALID_X509_SVID_PROFILE",
            Self::MissingSpiffeId => "MISSING_SPIFFE_ID",
            Self::AmbiguousSpiffeId => "AMBIGUOUS_SPIFFE_ID",
            Self::CertificateNotYetValid => "WORKLOAD_CERTIFICATE_NOT_YET_VALID",
            Self::CertificateExpired => "WORKLOAD_CERTIFICATE_EXPIRED",
            Self::CertificateLifetimeExceeded => "WORKLOAD_CERTIFICATE_LIFETIME_EXCEEDED",
            Self::UnknownIdentity => "UNKNOWN_WORKLOAD_IDENTITY",
            Self::RevokedIdentity => "REVOKED_WORKLOAD_IDENTITY",
            Self::ScopeMismatch => "WORKLOAD_SCOPE_MISMATCH",
        }
    }
}

fn validate_certificate_lifetime(
    certificate: &X509Certificate<'_>,
    maximum_certificate_lifetime: Duration,
    now: SystemTime,
) -> Result<(), WorkloadIdentityError> {
    let validity = certificate.validity();
    let now_seconds = now
        .duration_since(UNIX_EPOCH)
        .map_err(|_| WorkloadIdentityError::InvalidTime)?
        .as_secs()
        .try_into()
        .map_err(|_| WorkloadIdentityError::InvalidTime)?;
    let now =
        ASN1Time::from_timestamp(now_seconds).map_err(|_| WorkloadIdentityError::InvalidTime)?;
    if now < validity.not_before {
        return Err(WorkloadIdentityError::CertificateNotYetValid);
    }
    if now > validity.not_after {
        return Err(WorkloadIdentityError::CertificateExpired);
    }
    let lifetime_seconds = validity
        .not_after
        .timestamp()
        .checked_sub(validity.not_before.timestamp())
        .and_then(|seconds| u64::try_from(seconds).ok())
        .ok_or(WorkloadIdentityError::MalformedCertificate)?;
    if Duration::from_secs(lifetime_seconds) > maximum_certificate_lifetime {
        return Err(WorkloadIdentityError::CertificateLifetimeExceeded);
    }
    Ok(())
}

fn validate_x509_svid_leaf_profile(
    certificate: &X509Certificate<'_>,
    spiffe_id: &SpiffeId,
    subject_alternative_name_is_critical: bool,
) -> Result<(), WorkloadIdentityError> {
    if spiffe_id.path().is_empty()
        || (certificate.subject().iter().next().is_none() && !subject_alternative_name_is_critical)
    {
        return Err(WorkloadIdentityError::InvalidX509SvidProfile);
    }
    let basic_constraints = certificate
        .basic_constraints()
        .map_err(|_| WorkloadIdentityError::InvalidX509SvidProfile)?
        .ok_or(WorkloadIdentityError::InvalidX509SvidProfile)?;
    if basic_constraints.value.ca {
        return Err(WorkloadIdentityError::InvalidX509SvidProfile);
    }
    let key_usage = certificate
        .key_usage()
        .map_err(|_| WorkloadIdentityError::InvalidX509SvidProfile)?
        .ok_or(WorkloadIdentityError::InvalidX509SvidProfile)?;
    if !key_usage.critical
        || !key_usage.value.digital_signature()
        || key_usage.value.key_cert_sign()
        || key_usage.value.crl_sign()
    {
        return Err(WorkloadIdentityError::InvalidX509SvidProfile);
    }
    if let Some(extended_key_usage) = certificate
        .extended_key_usage()
        .map_err(|_| WorkloadIdentityError::InvalidX509SvidProfile)?
    {
        if !extended_key_usage.value.client_auth || !extended_key_usage.value.server_auth {
            return Err(WorkloadIdentityError::InvalidX509SvidProfile);
        }
    }
    Ok(())
}

impl Display for WorkloadIdentityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for WorkloadIdentityError {}

fn is_uuid_v7(bytes: [u8; 16]) -> bool {
    let uuid = Uuid::from_bytes(bytes);
    uuid.get_version_num() == 7 && uuid.get_variant() == Variant::RFC4122
}
