//! Scoped local capability admission, separate from action Authority.

use std::fmt::{self, Debug, Display, Formatter, Write as _};
use std::io::Read as _;

mod current_read;
mod native_evidence;
pub use current_read::{NativeReadCandidates, NativeReadConsumption};
pub use native_evidence::{
    NativeEvidenceReadError, NativeEvidenceSelection, NativeSourceEvidence, SourceImportEvidence,
};
mod aa9_source;
mod app_source;
mod human_teaching;
mod human_teaching_resolution;
pub(crate) use human_teaching_resolution::retained_human_event;
mod image_correction;
mod image_entities;
mod image_identity;
mod image_teaching;
pub(crate) mod imports;
mod native;
pub(crate) mod native_sources;
mod postgres;
pub(crate) mod qualification;
pub(crate) mod review;
mod schemas;
mod source_evidence;
pub use aa9_source::Aa9SourceAdmissionStore;
pub use app_source::AppSourceAdmissionStore;
pub use human_teaching::HumanTeachingAdmissionStore;
pub use image_correction::ImageCorrectionAdmissionStore;
pub use image_identity::{ImageIdentityAdmissionStore, ImageIdentityMemory, ImageIdentityResult};
pub use image_teaching::{
    ImageCorrectionMemory, ImageCorrectionResult, ImageCorrectionSelection, ImageLineage,
    ImageTeachingAdmissionStore, ImageTeachingMemory, ImageTeachingQuery, ImageTeachingRead,
    ImageTeachingResult,
};
pub use native::{NativeHumanTeaching, NativeImportOwner};
pub use postgres::{
    AuthorizedSource, HomewalkAdmissionStore, IssuedCapability, LocalHomewalkContext,
};
pub use qualification::identity::{
    CandidateIdentityCheck, CurrentNativeIdentity, IdentityCheckState, NativeReviewQualification,
};
pub use qualification::{
    CandidateQualification, EvidenceDependencyRoot, MeasurementProfile,
    RetainedMeasurementArtifact, RetainedMeasurementSource, ReviewQualification,
};
pub use review::ResolvedReviews;
pub(crate) use schemas::decode_retained_source;

/// Value-free failures; never expose SQL, private profiles or bearer material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomewalkAdmissionError {
    /// Invalid trusted startup/operator configuration.
    InvalidConfiguration,
    /// Bearer bytes are not the closed local token representation.
    InvalidCapability,
    /// Current scope, actor, grant, lifecycle or role does not authorize access.
    AccessDenied,
    /// An immutable key is already bound to different content.
    Conflict,
    /// Durable storage is unavailable or inconsistent.
    Database,
    /// Secure operating-system entropy was unavailable; no fallback is allowed.
    EntropyUnavailable,
    /// Event schema, signature or source context is invalid.
    InvalidEnvelope,
    /// Closed command shape is understood but its contract version is unsupported.
    UnsupportedContract,
}

impl Display for HomewalkAdmissionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidConfiguration => "invalid_homewalk_configuration",
            Self::InvalidCapability => "invalid_homewalk_capability",
            Self::AccessDenied => "homewalk_access_denied",
            Self::Conflict => "homewalk_immutable_conflict",
            Self::Database => "homewalk_storage_unavailable",
            Self::EntropyUnavailable => "homewalk_entropy_unavailable",
            Self::InvalidEnvelope => "invalid_homewalk_event",
            Self::UnsupportedContract => "unsupported_homewalk_contract",
        })
    }
}

impl std::error::Error for HomewalkAdmissionError {}

/// Independently issued credential purpose. None replaces a current Decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityKind {
    /// Admit source bytes or request a staged reviewed import.
    Import,
    /// Submit an exact signed HUMAN review Event.
    Review,
    /// Read currently accessible source evidence.
    EvidenceRead,
    /// Read currently accessible memory/experience.
    MemoryRead,
    /// Use the separately qualified simulation-only adapter with a valid Decision.
    SimulatorControl,
}

/// Registered source role, verified against the current database actor type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRole {
    /// Capture adapter; never a synthetic robot identity or human reviewer.
    Capture,
    /// Human review author.
    Human,
    /// Model proposal author, not a source of permission or accepted truth.
    Model,
    /// Homewalk bridge/controller service; cannot author a HUMAN review.
    Bridge,
    /// Explicitly allowlisted simulated robot observation source.
    Simulator,
}

impl CapabilityKind {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Import => "IMPORT",
            Self::Review => "REVIEW",
            Self::EvidenceRead => "EVIDENCE_READ",
            Self::MemoryRead => "MEMORY_READ",
            Self::SimulatorControl => "SIMULATOR_CONTROL",
        }
    }
    /// Header spelling matches the C-02 contracts (HTTP names are case-insensitive).
    #[must_use]
    pub const fn header_name(self) -> &'static str {
        match self {
            Self::Import => "x-engram-import-capability",
            Self::Review => "x-engram-review-capability",
            Self::EvidenceRead => "x-engram-evidence-capability",
            Self::MemoryRead => "x-engram-memory-capability",
            Self::SimulatorControl => "x-engram-simulator-capability",
        }
    }

    /// Fixed local ceiling on grant issuance, not proof of an actual grant.
    #[must_use]
    pub const fn allows_role(self, role: SourceRole) -> bool {
        match self {
            Self::Review => matches!(role, SourceRole::Human),
            Self::SimulatorControl => matches!(role, SourceRole::Human | SourceRole::Bridge),
            Self::EvidenceRead | Self::MemoryRead => matches!(
                role,
                SourceRole::Human | SourceRole::Model | SourceRole::Bridge
            ),
            Self::Import => true,
        }
    }
}

impl SourceRole {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Capture => "CAPTURE",
            Self::Human => "HUMAN",
            Self::Model => "MODEL",
            Self::Bridge => "BRIDGE",
            Self::Simulator => "SIMULATOR",
        }
    }

    pub(super) const fn actor_type(self) -> &'static str {
        match self {
            Self::Capture => "ADAPTER",
            Self::Human => "HUMAN",
            Self::Model => "MODEL",
            Self::Bridge => "SERVICE",
            Self::Simulator => "ROBOT",
        }
    }

    pub(super) fn from_str(value: &str) -> Option<Self> {
        match value {
            "CAPTURE" => Some(Self::Capture),
            "HUMAN" => Some(Self::Human),
            "MODEL" => Some(Self::Model),
            "BRIDGE" => Some(Self::Bridge),
            "SIMULATOR" => Some(Self::Simulator),
            _ => None,
        }
    }
}

/// Exactly 256 bits of secret material. No Display/Serialize or credential Debug.
pub struct CapabilitySecret([u8; 32]);

impl Debug for CapabilitySecret {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CapabilitySecret([REDACTED])")
    }
}

impl CapabilitySecret {
    pub(super) fn fingerprint(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(b"ENGRAM\0HOMEWALK_CAPABILITY\0V1\0");
        hash.update(self.0);
        hash.finalize().into()
    }
    /// Mint from the native Linux/macOS cryptographic random source.
    ///
    /// # Errors
    /// Fails closed if system entropy cannot be read; never falls back to UUIDs.
    pub fn generate() -> Result<Self, HomewalkAdmissionError> {
        let mut bytes = [0; 32];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut source| source.read_exact(&mut bytes))
            .map_err(|_| HomewalkAdmissionError::EntropyUnavailable)?;
        Ok(Self(bytes))
    }

    /// Parse an exact lowercase hexadecimal HTTP header, never a URL/query token.
    ///
    /// # Errors
    /// Rejects empty, repeated, padded, non-ASCII or wrong-size material.
    pub fn from_header(header: &str) -> Result<Self, HomewalkAdmissionError> {
        if header.len() != 64
            || !header
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(HomewalkAdmissionError::InvalidCapability);
        }
        let mut bytes = [0; 32];
        for (byte, text) in bytes.iter_mut().zip(header.as_bytes().chunks_exact(2)) {
            *byte = u8::from_str_radix(
                std::str::from_utf8(text).map_err(|_| HomewalkAdmissionError::InvalidCapability)?,
                16,
            )
            .map_err(|_| HomewalkAdmissionError::InvalidCapability)?;
        }
        Ok(Self(bytes))
    }

    /// Explicit secret exposure only for a header or private credential file.
    /// Never place this value in a prompt, URL, receipt or diagnostic.
    #[must_use]
    pub fn expose_header(&self) -> String {
        let mut value = String::with_capacity(64);
        for byte in self.0 {
            write!(&mut value, "{byte:02x}").expect("formatting a byte into a String cannot fail");
        }
        value
    }
}
