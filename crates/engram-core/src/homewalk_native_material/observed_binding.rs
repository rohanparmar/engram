//! Ancillary native source consistency, never source admission or permission.

use super::NativeMaterialConsistency;
use crate::homewalk_native_index::{EntryKind, PackageEntry};
use crate::homewalk_native_observations::{
    decode_ar_anchor, NativeAnchor, NativeAnchorArtifact, NativeAnchorKind,
};
use crate::proto::{
    HomewalkNativeMemberBinding, HomewalkObservedIdentityKind, HomewalkSourceSelection,
};
use std::fmt;

/// Value-free rejection of supplied ancillary relationships.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeObservedBindingError {
    /// Original bytes exceed the receiving or previously verified archive budget.
    ResourceLimit,
    /// Native AR syntax, intrinsic validation or self-hash failed.
    InvalidObservation,
    /// The original artifact is not the unique checked package member.
    MemberMismatch,
    /// The parent was not explicitly selected in the verified material.
    ParentMismatch,
    /// The exact native anchor ID is absent.
    AnchorNotFound,
    /// The actual AR session does not match the verified package manifest.
    SessionMismatch,
    /// Native kind does not support the declared observed identity kind.
    KindMismatch,
    /// The AR document or package entry downgrades its native source privacy.
    PrivacyMismatch,
    /// The bounded receiver profile requires applicable original observations.
    NotApplicable,
}

impl fmt::Display for NativeObservedBindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native observed binding: {self:?}")
    }
}
impl std::error::Error for NativeObservedBindingError {}
type Error = NativeObservedBindingError;

/// Borrowed original-source facts, never a current-access or identity permit.
/// Explicit getters contain sensitive source data and must not be logged.
///
/// ```compile_fail
/// use engram_core::homewalk_native_material::observed_binding::NativeObservedAnchorConsistency;
/// let _: NativeObservedAnchorConsistency<'_> = serde_json::from_str("{}").unwrap();
/// ```
///
/// ```compile_fail
/// use engram_core::homewalk_native_material::observed_binding::NativeObservedAnchorConsistency;
/// fn detach(value: NativeObservedAnchorConsistency<'_>) -> NativeObservedAnchorConsistency<'static> {
///     value
/// }
/// ```
pub struct NativeObservedAnchorConsistency<'a> {
    material: &'a NativeMaterialConsistency,
    artifact: NativeAnchorArtifact,
    member: &'a PackageEntry,
    parent: &'a HomewalkNativeMemberBinding,
    anchor_index: usize,
    identity_kind: HomewalkObservedIdentityKind,
}
impl fmt::Debug for NativeObservedAnchorConsistency<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeObservedAnchorConsistency([REDACTED])")
    }
}
impl NativeObservedAnchorConsistency<'_> {
    #[must_use]
    pub const fn material(&self) -> &NativeMaterialConsistency {
        self.material
    }
    #[must_use]
    pub const fn artifact(&self) -> &NativeAnchorArtifact {
        &self.artifact
    }
    #[must_use]
    pub const fn indexed_member(&self) -> &PackageEntry {
        self.member
    }
    #[must_use]
    pub const fn selected_parent(&self) -> &HomewalkNativeMemberBinding {
        self.parent
    }
    #[must_use]
    pub fn anchor(&self) -> &NativeAnchor {
        &self.artifact.anchors()[self.anchor_index]
    }
    #[must_use]
    pub const fn identity_kind(&self) -> HomewalkObservedIdentityKind {
        self.identity_kind
    }
}

impl NativeMaterialConsistency {
    /// Bind an explicitly selected native parent to original ancillary AR bytes.
    /// The generic ARTIFACT need not be a selected manifest artifact. Its own
    /// original identity, raw hash/count and native privacy remain distinct from
    /// the parent, self hash and declared observed identity kind. BODY stays BODY.
    /// This pure seam performs no I/O, source authentication, declaration/candidate
    /// correlation, native execution, geometry qualification or current checks.
    /// Each invocation is bounded; the owner must also charge aggregate repeated
    /// reads and independently recheck both sources and current consent.
    /// # Errors
    /// Rejects inconsistent supplied original bytes and source relationships.
    pub fn bind_ar_anchor_consistency(
        &self,
        exact_ar_bytes: &[u8],
        selected_parent: &HomewalkSourceSelection,
        anchor_id: &str,
        declared_kind: HomewalkObservedIdentityKind,
        maximum_bytes: usize,
    ) -> Result<NativeObservedAnchorConsistency<'_>, Error> {
        if maximum_bytes == 0
            || exact_ar_bytes.len() > maximum_bytes.min(self.source.maximum_ancillary_bytes)
        {
            return Err(Error::ResourceLimit);
        }
        let artifact = decode_ar_anchor(exact_ar_bytes, maximum_bytes)
            .map_err(|_| Error::InvalidObservation)?;
        if artifact.session_id() != self.source.manifest.session_id() {
            return Err(Error::SessionMismatch);
        }
        let member = self
            .source
            .package_index
            .entry_by_artifact_id(artifact.artifact_id())
            .map_err(|_| Error::MemberMismatch)?
            .ok_or(Error::MemberMismatch)?;
        if member.kind() != EntryKind::Artifact
            || member.content_sha256() != super::hex(artifact.raw_sha256())
            || member.uncompressed_size_bytes() != exact_ar_bytes.len() as u64
        {
            return Err(Error::MemberMismatch);
        }
        let parent = self
            .source
            .assertion
            .members
            .iter()
            .find(|m| m.source.as_ref() == Some(selected_parent))
            .ok_or(Error::ParentMismatch)?;
        if artifact.source_artifact_id() != parent.manifest_artifact_id
            || artifact.source_content_sha256() != super::hex(&parent.exact_sha256)
        {
            return Err(Error::ParentMismatch);
        }
        if artifact.applicability() != "APPLICABLE" || member.applicability() != "APPLICABLE" {
            return Err(Error::NotApplicable);
        }
        let manifest_parent = self
            .source
            .manifest
            .artifacts()
            .iter()
            .find(|a| a.artifact_id() == parent.manifest_artifact_id)
            .ok_or(Error::ParentMismatch)?;
        let privacy = super::privacy_rank(artifact.privacy_label());
        if privacy < super::privacy_rank(manifest_parent.privacy_label())
            || privacy < super::privacy_rank(self.source.manifest.privacy_label())
            || super::privacy_rank(member.privacy_label()) < privacy
        {
            return Err(Error::PrivacyMismatch);
        }
        let anchor_index = artifact
            .anchors()
            .iter()
            .position(|a| a.anchor_id() == anchor_id)
            .ok_or(Error::AnchorNotFound)?;
        match declared_kind {
            HomewalkObservedIdentityKind::ObservedAnchor => {}
            HomewalkObservedIdentityKind::Object
                if artifact.anchors()[anchor_index].kind() == NativeAnchorKind::Object => {}
            _ => return Err(Error::KindMismatch),
        }
        Ok(NativeObservedAnchorConsistency {
            material: self,
            artifact,
            member,
            parent,
            anchor_index,
            identity_kind: declared_kind,
        })
    }
}
