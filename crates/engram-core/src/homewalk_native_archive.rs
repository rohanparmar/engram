//! Complete native container/index/member byte consistency, never source trust.

mod container;
mod literal;

use crate::homewalk_native_index::{decode_package_index, NativeIndexError, PackageIndex};
use sha2_auth::{Digest, Sha256};
use std::borrow::Cow;
use std::fmt;

/// Explicit receiving-owner budgets, including the index in every aggregate.
/// Values must be nonzero and cannot exceed the selected native execution ceilings.
#[derive(Clone, Copy, Debug)]
pub struct NativeArchiveLimits {
    pub max_archive_bytes: usize,
    pub max_decoded_bytes: usize,
    pub max_members: usize,
}

/// Value-free failure. No failed decode exposes a successful member prefix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeArchiveError {
    ResourceLimit,
    InvalidArchive,
    NonCanonical,
    UnsupportedCompression,
    MemberMismatch,
    Index(NativeIndexError),
}
impl fmt::Display for NativeArchiveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ResourceLimit => "native archive resource limit",
            Self::InvalidArchive => "invalid native archive",
            Self::NonCanonical => "noncanonical native archive",
            Self::UnsupportedCompression => "unsupported native compression",
            Self::MemberMismatch => "native member mismatch",
            Self::Index(_) => "invalid native package index",
        })
    }
}
impl std::error::Error for NativeArchiveError {}
type Error = NativeArchiveError;

/// Immutable checked container, not a native receipt, authentication or permit.
///
/// ```compile_fail
/// use engram_core::homewalk_native_archive::NativeArchive;
/// let forged: NativeArchive<'_> = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativeArchive<'a> {
    exact_wire: &'a [u8],
    archive_sha256: [u8; 32],
    index: PackageIndex,
    members: Vec<NativeMember<'a>>,
}

/// Exact original encoded member and checked decoded bytes. Metadata, including
/// paths, is sensitive source data; Debug never displays it.
pub struct NativeMember<'a> {
    path: &'a str,
    stored: &'a [u8],
    decoded: Cow<'a, [u8]>,
    header: &'a [u8],
    offset: usize,
    method: u16,
}
impl fmt::Debug for NativeArchive<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeArchive([REDACTED])")
    }
}
impl fmt::Debug for NativeMember<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeMember([REDACTED])")
    }
}
impl NativeMember<'_> {
    #[must_use]
    pub const fn path(&self) -> &str {
        self.path
    }
    #[must_use]
    pub const fn stored_bytes(&self) -> &[u8] {
        self.stored
    }
    #[must_use]
    pub fn decoded_bytes(&self) -> &[u8] {
        &self.decoded
    }
}
impl<'a> NativeArchive<'a> {
    #[must_use]
    pub const fn exact_bytes(&self) -> &[u8] {
        self.exact_wire
    }
    #[must_use]
    pub const fn archive_sha256(&self) -> &[u8; 32] {
        &self.archive_sha256
    }
    #[must_use]
    pub const fn index(&self) -> &PackageIndex {
        &self.index
    }
    /// Retain checked index facts after discarding the original container view.
    pub(crate) fn into_index(self) -> PackageIndex {
        self.index
    }
    /// Includes `index/package-index.json` first, followed by sorted members.
    #[must_use]
    pub fn members(&self) -> &[NativeMember<'a>] {
        &self.members
    }
    #[must_use]
    pub fn member_by_path(&self, path: &str) -> Option<&NativeMember<'a>> {
        if path == container::INDEX_PATH {
            return self.members.first();
        }
        self.members[1..]
            .binary_search_by(|member| member.path.cmp(path))
            .ok()
            .map(|position| &self.members[position + 1])
    }
    /// Native artifact IDs may name multiple distinct paths; never pick one.
    /// # Errors
    /// Returns the canonical index owner's explicit artifact ambiguity.
    pub fn member_by_artifact_id(&self, id: &str) -> Result<Option<&NativeMember<'a>>, Error> {
        Ok(self
            .index
            .entry_by_artifact_id(id)
            .map_err(Error::Index)?
            .and_then(|entry| self.member_by_path(entry.path())))
    }
}

/// Decode the complete pinned `HOMEWALK_ZIP_V1` profile without filesystem I/O.
/// Both STORE and exact literal-only fixed DEFLATE are supported. Before any
/// member allocation, the receiving owner's total byte/count budgets apply.
/// Raw archive, canonical index, self/logical identities and all member bytes
/// stay distinct. Member contents are opaque: this is not `FULL_HASH_TREE`,
/// MCAP/native-document validation, capture authenticity, consent or permission.
/// # Errors
/// Rejects incomplete/noncanonical containers, malformed compression, resource
/// excess, invalid indices and any missing/extra/mismatched member.
pub fn decode_native_archive(
    wire: &[u8],
    limits: NativeArchiveLimits,
) -> Result<NativeArchive<'_>, Error> {
    decode_archive(wire, limits, 67_108_864)
}

/// Decode the same closed native container under the explicitly selected bounded
/// profile's 1 GiB archive and aggregate decoded-byte ceilings. Smaller caller
/// budgets still apply. This grants no source, controller or read authority and
/// does not verify the hash tree, source manifest, MCAP semantics or receipts.
/// # Errors
/// Preserves every failure of [`decode_native_archive`], with separate larger
/// byte ceilings; no partial member set is returned when any budget is exceeded.
pub fn decode_bounded_native_archive(
    wire: &[u8],
    limits: NativeArchiveLimits,
) -> Result<NativeArchive<'_>, Error> {
    decode_archive(wire, limits, 1_073_741_824)
}

fn decode_archive(
    wire: &[u8],
    limits: NativeArchiveLimits,
    maximum_execution_bytes: usize,
) -> Result<NativeArchive<'_>, Error> {
    if !(1..=maximum_execution_bytes).contains(&limits.max_archive_bytes)
        || !(1..=maximum_execution_bytes).contains(&limits.max_decoded_bytes)
        || !(1..=65_536).contains(&limits.max_members)
        || wire.is_empty()
        || wire.len() > limits.max_archive_bytes
    {
        return Err(Error::ResourceLimit);
    }
    let members = container::decode(wire, limits)?;
    let index = decode_package_index(members[0].decoded_bytes(), limits.max_decoded_bytes)
        .map_err(Error::Index)?;
    if index.entries().len() + 1 != members.len() {
        return Err(Error::MemberMismatch);
    }
    for (entry, member) in index.entries().iter().zip(&members[1..]) {
        let method = if member.method == 0 {
            "STORE"
        } else {
            "DEFLATE_FIXED_V1"
        };
        if entry.path() != member.path
            || entry.stored_size_bytes()
                != u64::try_from(member.stored.len()).map_err(|_| Error::ResourceLimit)?
            || entry.uncompressed_size_bytes()
                != u64::try_from(member.decoded.len()).map_err(|_| Error::ResourceLimit)?
            || entry.compression() != method
            || entry.content_sha256() != sha256_hex(member.decoded_bytes())
        {
            return Err(Error::MemberMismatch);
        }
    }
    Ok(NativeArchive {
        exact_wire: wire,
        archive_sha256: Sha256::digest(wire).into(),
        index,
        members,
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    use fmt::Write;
    let mut result = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(result, "{byte:02x}").expect("String write");
    }
    result
}
