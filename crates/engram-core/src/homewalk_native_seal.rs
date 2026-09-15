//! Pinned native seal/verification consistency, never import permission.

mod wire;

use crate::homewalk_native_archive::NativeArchive;
use crate::homewalk_native_tree::NativeTreeConsistency;
use hmac::{Hmac, KeyInit, Mac};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use std::fmt;

/// Algorithm input only. The receiving Hub must resolve the key and exact key ID
/// from its own current scoped configuration, never request JSON. Choosing this
/// enum does not install that configuration or approve an unsigned export.
pub enum NativeSealAuthenticationInput<'a> {
    NotConfigured,
    Hmac {
        expected_key_id: &'a str,
        secret: &'a [u8],
    },
}
impl fmt::Debug for NativeSealAuthenticationInput<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeSealAuthenticationInput([REDACTED])")
    }
}

/// Local algorithm outcome, not native execution, Ed25519 admission or Authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeAuthenticationConsistency {
    NotConfigured,
    HmacMatched,
}

/// Value-free failures: no paths, keys, signatures or document content in errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSealError {
    ResourceLimit,
    InvalidShape,
    MetadataMismatch,
    HashMismatch,
    AuthenticationMismatch,
}
impl fmt::Display for NativeSealError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native package receipt consistency: {self:?}")
    }
}
impl std::error::Error for NativeSealError {}
type Error = NativeSealError;

/// Immutable checked receipts. Historical publication and working-directory
/// metadata are producer provenance, not receiver filesystem/recovery evidence.
///
/// ```compile_fail
/// use engram_core::homewalk_native_seal::NativePackageReceiptConsistency;
/// let forged: NativePackageReceiptConsistency = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativePackageReceiptConsistency {
    seal: wire::Seal,
    verification: wire::Verification,
    seal_exact: [u8; 32],
    verification_exact: [u8; 32],
    authentication: NativeAuthenticationConsistency,
}
impl fmt::Debug for NativePackageReceiptConsistency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativePackageReceiptConsistency([REDACTED])")
    }
}
impl NativePackageReceiptConsistency {
    #[must_use]
    pub const fn authentication(&self) -> NativeAuthenticationConsistency {
        self.authentication
    }
    #[must_use]
    pub fn seal_receipt_sha256_hex(&self) -> &str {
        &self.seal.receipt_sha256
    }
    #[must_use]
    pub fn verification_receipt_sha256_hex(&self) -> &str {
        &self.verification.receipt_sha256
    }
    #[must_use]
    pub fn unsigned_receipt_sha256_hex(&self) -> &str {
        &self.seal.unsigned_receipt_sha256
    }
    #[must_use]
    pub const fn seal_exact_sha256(&self) -> &[u8; 32] {
        &self.seal_exact
    }
    #[must_use]
    pub const fn verification_exact_sha256(&self) -> &[u8; 32] {
        &self.verification_exact
    }
    #[must_use]
    pub fn working_directory_sha256_hex(&self) -> &str {
        &self.seal.working_directory_sha256
    }
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.seal.session_id
    }
    #[must_use]
    pub fn archive_sha256_hex(&self) -> &str {
        &self.seal.archive_sha256
    }
    #[must_use]
    pub fn authentication_key_id(&self) -> Option<&str> {
        self.seal.authentication.as_ref().map(|v| v.key_id.as_str())
    }
    #[must_use]
    pub fn destination_path(&self) -> &str {
        &self.seal.destination_path
    }
    #[must_use]
    pub fn publish_disposition(&self) -> &str {
        &self.seal.publish_disposition
    }
    #[must_use]
    pub fn container_metadata_differences(&self) -> &[String] {
        &self.seal.container_metadata_differences
    }
}

fn require(ok: bool, error: Error) -> Result<(), Error> {
    if ok {
        Ok(())
    } else {
        Err(error)
    }
}
fn digest(value: &str) -> Result<[u8; 32], Error> {
    require(
        value.len() == 64
            && value
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
        Error::InvalidShape,
    )?;
    let mut bytes = [0; 32];
    for (i, slot) in bytes.iter_mut().enumerate() {
        *slot =
            u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).map_err(|_| Error::InvalidShape)?;
    }
    Ok(bytes)
}
fn parse<T: DeserializeOwned>(wire: &[u8], maximum: usize) -> Result<T, Error> {
    require(
        (1..=1_048_576).contains(&maximum) && !wire.is_empty() && wire.len() <= maximum,
        Error::ResourceLimit,
    )?;
    serde_json::from_slice(wire).map_err(|_| Error::InvalidShape)
}
fn frame(hash: &mut Sha256, label: &str, value: &str) {
    hash.update((label.len() as u64).to_be_bytes());
    hash.update(label.as_bytes());
    hash.update((value.len() as u64).to_be_bytes());
    hash.update(value.as_bytes());
}
fn receipt_hash(domain: &[u8], fields: &[(&str, &str)]) -> Sha256 {
    let mut hash = Sha256::new();
    hash.update(domain);
    for (label, value) in fields {
        frame(&mut hash, label, value);
    }
    hash
}
const SEAL_DOMAIN: &[u8] = b"homewalk-package-seal-receipt\0v1\0";
const VERIFY_DOMAIN: &[u8] = b"homewalk-package-verification-receipt\0v1\0";

/// Cross-check both closed native documents against the complete actual archive
/// and its full-tree result. Explicit 1..=1 MiB receiving budget applies to each
/// receipt. Native HMAC matching proves only possession of the supplied secret;
/// current source/key authority, consent and unsigned-export policy remain Hub
/// responsibilities. This never witnesses native executable verification.
/// # Errors
/// Rejects malformed/extra/missing fields, unsupported versions, resource excess,
/// all mismatched hashes or copied metadata, and every key/auth presence mismatch.
pub fn verify_package_receipts(
    seal_wire: &[u8],
    verification_wire: &[u8],
    archive: &NativeArchive<'_>,
    tree: &NativeTreeConsistency,
    authentication: NativeSealAuthenticationInput<'_>,
    maximum_document_bytes: usize,
) -> Result<NativePackageReceiptConsistency, Error> {
    verify_receipts(
        seal_wire,
        verification_wire,
        archive,
        tree,
        authentication,
        maximum_document_bytes,
        ReceiptProfile::LEGACY,
    )
}

/// Check separately selected bounded-profile 1.1.0 seal and verification
/// receipts against the complete archive and full tree. The existing receipt
/// hash/HMAC domains and 1 MiB receipt budgets remain unchanged. This proves
/// consistency only; current source/key authority and import permission belong
/// to the receiving Hub.
/// # Errors
/// Rejects mixed/unknown profiles, exceeded budgets and every malformed,
/// mismatched receipt, including every supplied-key/authentication mismatch.
pub fn verify_bounded_package_receipts(
    seal_wire: &[u8],
    verification_wire: &[u8],
    archive: &NativeArchive<'_>,
    tree: &NativeTreeConsistency,
    authentication: NativeSealAuthenticationInput<'_>,
    maximum_document_bytes: usize,
) -> Result<NativePackageReceiptConsistency, Error> {
    verify_receipts(
        seal_wire,
        verification_wire,
        archive,
        tree,
        authentication,
        maximum_document_bytes,
        ReceiptProfile::BOUNDED,
    )
}

#[derive(Clone, Copy)]
struct ReceiptProfile {
    schema_version: &'static str,
    maximum_archive_bytes: usize,
    maximum_required_space: u64,
}
impl ReceiptProfile {
    const LEGACY: Self = Self {
        schema_version: "1.0.0",
        maximum_archive_bytes: 67_108_864,
        maximum_required_space: 135_266_304,
    };
    const BOUNDED: Self = Self {
        schema_version: "1.1.0",
        maximum_archive_bytes: 1_073_741_824,
        maximum_required_space: 4_294_967_296,
    };
}

fn verify_receipts(
    seal_wire: &[u8],
    verification_wire: &[u8],
    archive: &NativeArchive<'_>,
    tree: &NativeTreeConsistency,
    authentication: NativeSealAuthenticationInput<'_>,
    maximum_document_bytes: usize,
    profile: ReceiptProfile,
) -> Result<NativePackageReceiptConsistency, Error> {
    // The shared archive type can now come from either decoder. Preserve the
    // selected receipt profile's original archive boundary at this public seam.
    require(
        archive.exact_bytes().len() <= profile.maximum_archive_bytes,
        Error::ResourceLimit,
    )?;
    let seal: wire::Seal = parse(seal_wire, maximum_document_bytes)?;
    let verification: wire::Verification = parse(verification_wire, maximum_document_bytes)?;
    check_seal(&seal, archive, tree, profile)?;
    let authentication = check_authentication(&seal, authentication)?;
    check_verification(&verification, &seal, archive, authentication)?;
    Ok(NativePackageReceiptConsistency {
        seal,
        verification,
        seal_exact: Sha256::digest(seal_wire).into(),
        verification_exact: Sha256::digest(verification_wire).into(),
        authentication,
    })
}

fn check_seal(
    s: &wire::Seal,
    archive: &NativeArchive<'_>,
    tree: &NativeTreeConsistency,
    profile: ReceiptProfile,
) -> Result<(), Error> {
    require(
        s.schema_version == profile.schema_version
            && s.archive_profile == "HOMEWALK_ZIP_V1"
            && s.status == "PASS",
        Error::InvalidShape,
    )?;
    let path = &s.destination_path;
    require(
        (10..=240).contains(&path.len())
            && path.ends_with(".homewalk")
            && path
                .rsplit('/')
                .next()
                .is_some_and(|name| name.len() > ".homewalk".len())
            && path.split('/').all(|part| {
                !part.is_empty()
                    && part != "."
                    && part != ".."
                    && part.bytes().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c)
                    })
            }),
        Error::InvalidShape,
    )?;
    require(
        matches!(
            s.publish_disposition.as_str(),
            "PUBLISHED" | "ALREADY_PUBLISHED"
        ) && s.container_metadata_differences.len() <= 3
            && s.container_metadata_differences
                .windows(2)
                .all(|p| p[0] < p[1])
            && s.container_metadata_differences.iter().all(|v| {
                matches!(
                    v.as_str(),
                    "FILESYSTEM_ALLOCATION" | "PUBLISH_TIMESTAMP" | "STAGING_VOLUME"
                )
            }),
        Error::InvalidShape,
    )?;
    for value in [
        &s.archive_sha256,
        &s.hash_tree_root_sha256,
        &s.index_sha256,
        &s.logical_root_sha256,
        &s.working_directory_sha256,
        &s.unsigned_receipt_sha256,
        &s.receipt_sha256,
    ] {
        digest(value)?;
    }
    let index = archive.index();
    require(
        tree.archive_sha256() == archive.archive_sha256()
            && tree.index_exact_sha256() == index.exact_sha256()
            && digest(&s.archive_sha256)? == *archive.archive_sha256()
            && s.archive_size_bytes == archive.exact_bytes().len() as u64
            && digest(&s.hash_tree_root_sha256)? == *tree.root_sha256()
            && digest(&s.index_sha256)? == *index.index_sha256()
            && digest(&s.logical_root_sha256)? == *index.content_sha256(),
        Error::MetadataMismatch,
    )?;
    require(
        s.session_id == index.session_id()
            && s.privacy_label == index.privacy_label()
            && s.applicability == index.applicability()
            && s.degraded_state.as_deref() == index.degraded_state()
            && s.parent_receipt_sha256.as_deref() == index.parent_receipt_sha256(),
        Error::MetadataMismatch,
    )?;
    let payload = archive.members()[1..]
        .iter()
        .try_fold(0u64, |sum, member| {
            sum.checked_add(member.decoded_bytes().len() as u64)
                .ok_or(Error::ResourceLimit)
        })?;
    let space = payload
        .checked_mul(2)
        .and_then(|v| v.checked_add((archive.members().len() as u64 - 1) * 1024))
        .and_then(|v| v.checked_add(1_048_576))
        .ok_or(Error::ResourceLimit)?;
    require(
        (1..=profile.maximum_required_space).contains(&s.required_space_bytes)
            && s.required_space_bytes == space,
        Error::MetadataMismatch,
    )?;
    check_seal_hashes(s)
}

fn check_seal_hashes(s: &wire::Seal) -> Result<(), Error> {
    let unsigned = receipt_hash(
        SEAL_DOMAIN,
        &[
            ("schema_version", &s.schema_version),
            ("archive_profile", &s.archive_profile),
            ("session_id", &s.session_id),
            ("destination_path", &s.destination_path),
            ("working_directory_sha256", &s.working_directory_sha256),
            ("logical_root_sha256", &s.logical_root_sha256),
            ("hash_tree_root_sha256", &s.hash_tree_root_sha256),
            ("index_sha256", &s.index_sha256),
            ("archive_sha256", &s.archive_sha256),
            ("archive_size_bytes", &s.archive_size_bytes.to_string()),
        ],
    );
    require(
        format!("{:x}", unsigned.finalize()) == s.unsigned_receipt_sha256,
        Error::HashMismatch,
    )?;
    let auth = s.authentication.as_ref();
    let mut hash = receipt_hash(
        SEAL_DOMAIN,
        &[
            ("unsigned_receipt_sha256", &s.unsigned_receipt_sha256),
            ("archive_sha256", &s.archive_sha256),
            (
                "authentication_algorithm",
                auth.map_or("", |a| a.algorithm.as_str()),
            ),
            (
                "authentication_key_id",
                auth.map_or("", |a| a.key_id.as_str()),
            ),
            (
                "signature_hex",
                auth.map_or("", |a| a.signature_hex.as_str()),
            ),
            ("publish_disposition", &s.publish_disposition),
        ],
    );
    for difference in &s.container_metadata_differences {
        frame(&mut hash, "container_metadata_difference", difference);
    }
    require(
        format!("{:x}", hash.finalize()) == s.receipt_sha256
            && s.operation_id == format!("package-seal-{}", &s.receipt_sha256[..24]),
        Error::HashMismatch,
    )
}

fn check_authentication(
    s: &wire::Seal,
    input: NativeSealAuthenticationInput<'_>,
) -> Result<NativeAuthenticationConsistency, Error> {
    match (&s.authentication, input) {
        (None, NativeSealAuthenticationInput::NotConfigured) => {
            Ok(NativeAuthenticationConsistency::NotConfigured)
        }
        (
            Some(auth),
            NativeSealAuthenticationInput::Hmac {
                expected_key_id,
                secret,
            },
        ) => {
            require(
                auth.algorithm == "HMAC_SHA256_V1"
                    && auth.signed_receipt_sha256 == s.unsigned_receipt_sha256
                    && auth.key_id == expected_key_id
                    && (1..=128).contains(&auth.key_id.len())
                    && auth.key_id.as_bytes()[0].is_ascii_alphanumeric()
                    && auth.key_id.bytes().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c)
                    })
                    && (32..=128).contains(&secret.len()),
                Error::AuthenticationMismatch,
            )?;
            let mut mac = Hmac::<sha2_auth::Sha256>::new_from_slice(secret)
                .map_err(|_| Error::AuthenticationMismatch)?;
            mac.update(b"homewalk-package-seal-authentication\0v1\0");
            let label = b"signed_receipt_sha256";
            mac.update(&(label.len() as u64).to_be_bytes());
            mac.update(label);
            mac.update(&(s.unsigned_receipt_sha256.len() as u64).to_be_bytes());
            mac.update(s.unsigned_receipt_sha256.as_bytes());
            mac.verify_slice(&digest(&auth.signature_hex)?)
                .map_err(|_| Error::AuthenticationMismatch)?;
            Ok(NativeAuthenticationConsistency::HmacMatched)
        }
        _ => Err(Error::AuthenticationMismatch),
    }
}

fn check_verification(
    v: &wire::Verification,
    s: &wire::Seal,
    archive: &NativeArchive<'_>,
    auth: NativeAuthenticationConsistency,
) -> Result<(), Error> {
    let total = archive.members().iter().try_fold(0u64, |sum, member| {
        sum.checked_add(member.decoded_bytes().len() as u64)
            .ok_or(Error::ResourceLimit)
    })?;
    let status = match auth {
        NativeAuthenticationConsistency::HmacMatched => "VERIFIED",
        NativeAuthenticationConsistency::NotConfigured => "NOT_CONFIGURED",
    };
    require(
        v.schema_version == s.schema_version && v.status == "PASS",
        Error::InvalidShape,
    )?;
    require(
        v.session_id == s.session_id
            && v.archive_sha256 == s.archive_sha256
            && v.archive_size_bytes == s.archive_size_bytes
            && v.index_sha256 == s.index_sha256
            && v.logical_root_sha256 == s.logical_root_sha256
            && v.hash_tree_root_sha256 == s.hash_tree_root_sha256
            && v.seal_receipt_sha256 == s.receipt_sha256
            && v.member_count == archive.members().len() as u64
            && v.total_uncompressed_bytes == total
            && v.authentication_status == status
            && v.parent_receipt_sha256 == s.parent_receipt_sha256
            && v.privacy_label == s.privacy_label
            && v.applicability == s.applicability
            && v.degraded_state == s.degraded_state,
        Error::MetadataMismatch,
    )?;
    digest(&v.receipt_sha256)?;
    let hash = receipt_hash(
        VERIFY_DOMAIN,
        &[
            ("operation", "verify"),
            ("archive_sha256", &v.archive_sha256),
            ("seal_receipt_sha256", &v.seal_receipt_sha256),
            ("member_count", &v.member_count.to_string()),
            ("authentication_status", &v.authentication_status),
        ],
    );
    require(
        format!("{:x}", hash.finalize()) == v.receipt_sha256
            && v.operation_id == format!("package-verify-{}", &v.receipt_sha256[..24]),
        Error::HashMismatch,
    )
}
