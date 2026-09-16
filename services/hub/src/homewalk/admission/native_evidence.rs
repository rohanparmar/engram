//! Buffered locator-free native evidence, released only after current owner checks.
use super::{native::NativeImportFailure, HomewalkAdmissionError as Error};
use engram_core::claim::ExactTimestamp;
use engram_core::proto::EvidenceReference;
use engram_evidence::{McapMessage, PrivacyClass, ResolvedEvidence};
use sha2::{Digest, Sha256};
use uuid::Uuid;

mod projection;
pub(super) use crate::homewalk::native_profile::SOURCE_INDEX_LIMITS;
pub use projection::SourceImportEvidence;

/// Exact import-bound selector, never a grant.
#[derive(Clone, Copy, Debug)]
pub struct NativeEvidenceSelection {
    pub(super) import: Uuid,
    pub(super) event: Uuid,
    pub(super) ordinal: u8,
}
impl NativeEvidenceSelection {
    /// # Errors
    /// Rejects noncanonical UUID versions and variants.
    pub fn new(import: Uuid, event: Uuid, ordinal: u8) -> Result<Self, Error> {
        if [import, event]
            .iter()
            .any(|id| id.get_version_num() != 7 || id.get_variant() != uuid::Variant::RFC4122)
        {
            return Err(Error::InvalidEnvelope);
        }
        Ok(Self {
            import,
            event,
            ordinal,
        })
    }
    pub(super) fn require_membership(
        &self,
        assertion: &engram_core::proto::HomewalkSourceVerification,
        retained: &super::review::RetainedReviews,
    ) -> Result<(), Error> {
        let matches = |source: &engram_core::proto::HomewalkSourceSelection| {
            source.event_id == self.event.as_bytes()
                && source.evidence_ref_ordinal == Some(u32::from(self.ordinal))
        };
        if !assertion
            .members
            .iter()
            .any(|member| member.source.as_ref().is_some_and(matches))
            || !retained
                .correlation()
                .batch()
                .candidates
                .iter()
                .any(|candidate| candidate.source_evidence.iter().any(matches))
        {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }

    /// Exact retained import selected by this request, never authorization.
    #[must_use]
    pub const fn import_id(&self) -> Uuid {
        self.import
    }
    /// Exact source Event selected within the import.
    #[must_use]
    pub const fn event_id(&self) -> Uuid {
        self.event
    }
    /// Zero-based signed Event evidence-reference ordinal.
    #[must_use]
    pub const fn reference_ordinal(&self) -> u8 {
        self.ordinal
    }
}
/// Value-free read errors distinguish bounded output from admission denial.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeEvidenceReadError {
    Admission(Error),
    ResourceLimit,
}
impl From<Error> for NativeEvidenceReadError {
    fn from(value: Error) -> Self {
        Self::Admission(value)
    }
}
impl From<NativeImportFailure> for NativeEvidenceReadError {
    fn from(value: NativeImportFailure) -> Self {
        match value {
            NativeImportFailure::Admission(error) => Self::Admission(error),
            NativeImportFailure::Evidence(crate::evidence::EvidenceCatalogError::LimitExceeded) => {
                Self::ResourceLimit
            }
            NativeImportFailure::Evidence(
                crate::evidence::EvidenceCatalogError::StorageUnavailable,
            ) => Self::Admission(Error::Database),
            NativeImportFailure::Evidence(_) => Self::Admission(Error::AccessDenied),
        }
    }
}
pub(super) struct PreparedEvidence {
    selection: NativeEvidenceSelection,
    event_wire_sha256: [u8; 32],
    evidence: Uuid,
    content: [u8; 32],
    bytes: u64,
    privacy: PrivacyClass,
    topic: String,
    reference: EvidenceReference,
    messages: Vec<McapMessage>,
}
impl PreparedEvidence {
    pub(super) fn new(
        selection: NativeEvidenceSelection,
        wire: &[u8],
        reference: &EvidenceReference,
        resolved: &ResolvedEvidence,
    ) -> Result<Self, NativeImportFailure> {
        if resolved.messages().len() > 256 {
            return Err(NativeImportFailure::Evidence(
                crate::evidence::EvidenceCatalogError::LimitExceeded,
            ));
        }
        Ok(Self {
            selection,
            event_wire_sha256: Sha256::digest(wire).into(),
            evidence: Uuid::from_bytes(*resolved.evidence_id().as_bytes()),
            content: *resolved.content().as_bytes(),
            bytes: resolved.file_bytes(),
            privacy: resolved.privacy(),
            topic: resolved.topic().to_owned(),
            reference: reference.clone(),
            messages: resolved.messages().to_vec(),
        })
    }
    pub(super) fn finish(
        self,
        at: ExactTimestamp,
        request: [u8; 32],
        policy: [u8; 32],
    ) -> NativeSourceEvidence {
        NativeSourceEvidence {
            prepared: self,
            at,
            request,
            policy,
        }
    }
}
/// Exact retained metadata. Construction is restricted to the consuming owner.
pub struct NativeSourceEvidence {
    prepared: PreparedEvidence,
    at: ExactTimestamp,
    request: [u8; 32],
    policy: [u8; 32],
}
impl NativeSourceEvidence {
    #[must_use]
    pub const fn import_id(&self) -> Uuid {
        self.prepared.selection.import
    }
    #[must_use]
    pub const fn event_id(&self) -> Uuid {
        self.prepared.selection.event
    }
    #[must_use]
    pub const fn reference_ordinal(&self) -> u8 {
        self.prepared.selection.ordinal
    }
    #[must_use]
    pub const fn checked_at(&self) -> ExactTimestamp {
        self.at
    }
    #[must_use]
    pub const fn request_sha256(&self) -> &[u8; 32] {
        &self.request
    }
    #[must_use]
    pub const fn source_policy_sha256(&self) -> &[u8; 32] {
        &self.policy
    }
    #[must_use]
    pub const fn event_wire_sha256(&self) -> &[u8; 32] {
        &self.prepared.event_wire_sha256
    }
    #[must_use]
    pub const fn evidence_id(&self) -> Uuid {
        self.prepared.evidence
    }
    #[must_use]
    pub const fn content_sha256(&self) -> &[u8; 32] {
        &self.prepared.content
    }
    #[must_use]
    pub const fn file_bytes(&self) -> u64 {
        self.prepared.bytes
    }
    #[must_use]
    pub const fn privacy_class(&self) -> PrivacyClass {
        self.prepared.privacy
    }
    #[must_use]
    pub fn topic(&self) -> &str {
        &self.prepared.topic
    }
    #[must_use]
    pub const fn signed_reference(&self) -> &EvidenceReference {
        &self.prepared.reference
    }
    #[must_use]
    pub fn messages(&self) -> &[McapMessage] {
        &self.prepared.messages
    }
}

#[cfg(test)]
#[path = "native_evidence/resource_tests.rs"]
mod resource_tests;
