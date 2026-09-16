//! Pinned Homewalk index consistency, not archive verification or source trust.

use std::collections::BTreeMap;
use std::fmt::{Debug, Formatter};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Value-free failures; untrusted document data is never attached to diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeIndexError {
    ResourceLimit,
    InvalidShape,
    NonCanonical,
    InvalidIndex,
    HashMismatch,
    AmbiguousArtifact,
}

/// Native format member kind, never an assertion of observed physical origin.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EntryKind {
    SessionManifest,
    EvidenceLog,
    Artifact,
    ClockMapping,
    Receipt,
    Extension,
}

impl EntryKind {
    fn name(self) -> &'static str {
        match self {
            Self::SessionManifest => "SESSION_MANIFEST",
            Self::EvidenceLog => "EVIDENCE_LOG",
            Self::Artifact => "ARTIFACT",
            Self::ClockMapping => "CLOCK_MAPPING",
            Self::Receipt => "RECEIPT",
            Self::Extension => "EXTENSION",
        }
    }
}

/// Immutable indexed metadata. Its hash is not proof the member bytes exist.
pub struct PackageEntry(EntryDocument);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EntryDocument {
    applicability: String,
    artifact_id: Option<String>,
    compression: String,
    content_sha256: String,
    degraded_state: Option<String>,
    kind: EntryKind,
    media_type: String,
    parent_sha256: Vec<String>,
    path: String,
    privacy_label: String,
    stored_size_bytes: u64,
    uncompressed_size_bytes: u64,
}

impl PackageEntry {
    #[must_use]
    pub fn path(&self) -> &str {
        &self.0.path
    }
    #[must_use]
    pub const fn kind(&self) -> EntryKind {
        self.0.kind
    }
    #[must_use]
    pub fn content_sha256(&self) -> &str {
        &self.0.content_sha256
    }
    #[must_use]
    pub const fn uncompressed_size_bytes(&self) -> u64 {
        self.0.uncompressed_size_bytes
    }
    #[must_use]
    pub const fn stored_size_bytes(&self) -> u64 {
        self.0.stored_size_bytes
    }
    #[must_use]
    pub fn artifact_id(&self) -> Option<&str> {
        self.0.artifact_id.as_deref()
    }
    #[must_use]
    pub fn compression(&self) -> &str {
        &self.0.compression
    }
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.0.media_type
    }
    #[must_use]
    pub fn privacy_label(&self) -> &str {
        &self.0.privacy_label
    }
    #[must_use]
    pub fn applicability(&self) -> &str {
        &self.0.applicability
    }
    #[must_use]
    pub fn degraded_state(&self) -> Option<&str> {
        self.0.degraded_state.as_deref()
    }
    #[must_use]
    pub fn parent_sha256(&self) -> &[String] {
        &self.0.parent_sha256
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct IndexDocument {
    applicability: String,
    archive_format: String,
    canonicalization: String,
    compression_profile: String,
    content_sha256: String,
    degraded_state: Option<String>,
    entries: Vec<EntryDocument>,
    extensions: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    index_sha256: Option<String>,
    limits: FormatLimits,
    package_format_version: String,
    parent_receipt_sha256: Option<String>,
    privacy_label: String,
    schema_version: String,
    session_id: String,
    session_manifest_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FormatLimits {
    #[serde(rename = "max_compression_ratio")]
    compression_ratio: u64,
    #[serde(rename = "max_entries")]
    entries: u64,
    #[serde(rename = "max_entry_uncompressed_bytes")]
    entry_uncompressed_bytes: u64,
    #[serde(rename = "max_path_utf8_bytes")]
    path_utf8_bytes: u64,
    #[serde(rename = "max_total_stored_bytes")]
    total_stored_bytes: u64,
    #[serde(rename = "max_total_uncompressed_bytes")]
    total_uncompressed_bytes: u64,
}

/// Consistent canonical index only. No authentication, consent, archive/tree
/// verification, native qualification, source permission or Claim proof.
pub struct PackageIndex {
    document: IndexDocument,
    entries: Vec<PackageEntry>,
    // None retains an ambiguous ID; repeated paths never become first-match proof.
    artifact_entries: BTreeMap<String, Option<usize>>,
    exact: Vec<u8>,
    exact_digest: [u8; 32],
    index_digest: [u8; 32],
    content_digest: [u8; 32],
}

impl Debug for PackageIndex {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("PackageIndex([REDACTED])")
    }
}

impl PackageIndex {
    #[must_use]
    pub fn exact_bytes(&self) -> &[u8] {
        &self.exact
    }
    #[must_use]
    pub const fn exact_sha256(&self) -> &[u8; 32] {
        &self.exact_digest
    }
    #[must_use]
    pub const fn index_sha256(&self) -> &[u8; 32] {
        &self.index_digest
    }
    #[must_use]
    pub const fn content_sha256(&self) -> &[u8; 32] {
        &self.content_digest
    }
    #[must_use]
    pub fn entries(&self) -> &[PackageEntry] {
        &self.entries
    }
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.document.session_id
    }
    #[must_use]
    pub fn session_manifest_sha256(&self) -> &str {
        &self.document.session_manifest_sha256
    }
    #[must_use]
    pub fn privacy_label(&self) -> &str {
        &self.document.privacy_label
    }
    #[must_use]
    pub fn applicability(&self) -> &str {
        &self.document.applicability
    }
    #[must_use]
    pub fn degraded_state(&self) -> Option<&str> {
        self.document.degraded_state.as_deref()
    }
    #[must_use]
    pub fn parent_receipt_sha256(&self) -> Option<&str> {
        self.document.parent_receipt_sha256.as_deref()
    }
    #[must_use]
    pub fn extensions(&self) -> &BTreeMap<String, String> {
        &self.document.extensions
    }
    #[must_use]
    pub fn entry_by_path(&self, path: &str) -> Option<&PackageEntry> {
        self.entries
            .binary_search_by(|entry| entry.path().cmp(path))
            .ok()
            .map(|index| &self.entries[index])
    }
    /// Native format permits reused artifact IDs across distinct member paths.
    /// # Errors
    /// Returns explicit ambiguity; never picks a first matching member as proof.
    pub fn entry_by_artifact_id(
        &self,
        id: &str,
    ) -> Result<Option<&PackageEntry>, NativeIndexError> {
        match self.artifact_entries.get(id) {
            None => Ok(None),
            Some(None) => Err(NativeIndexError::AmbiguousArtifact),
            Some(Some(position)) => Ok(Some(&self.entries[*position])),
        }
    }
}

/// Decode the pinned `fceb11b` native index with an explicit caller byte budget.
/// The authenticated document owner must supply its own bounded runtime limit;
/// format limits are not the separate 64 MiB native archive execution ceiling.
/// # Errors
/// Rejects zero/exceeded budgets, noncanonical/unknown JSON and invalid indices.
pub fn decode_package_index(
    wire: &[u8],
    maximum_manifest_bytes: usize,
) -> Result<PackageIndex, NativeIndexError> {
    if maximum_manifest_bytes == 0 || wire.is_empty() || wire.len() > maximum_manifest_bytes {
        return Err(NativeIndexError::ResourceLimit);
    }
    let mut document: IndexDocument =
        serde_json::from_slice(wire).map_err(|_| NativeIndexError::InvalidShape)?;
    if serde_json::to_vec(&document).map_err(|_| NativeIndexError::InvalidShape)? != wire {
        return Err(NativeIndexError::NonCanonical);
    }
    let index_digest = parse_digest(
        document
            .index_sha256
            .as_deref()
            .ok_or(NativeIndexError::InvalidIndex)?,
    )?;
    let content_digest = parse_digest(&document.content_sha256)?;
    validate_document(&document)?;
    let field = document.index_sha256.take();
    let computed: [u8; 32] =
        Sha256::digest(serde_json::to_vec(&document).map_err(|_| NativeIndexError::InvalidShape)?)
            .into();
    document.index_sha256 = field;
    if computed != index_digest || logical_digest(&document)? != content_digest {
        return Err(NativeIndexError::HashMismatch);
    }
    // Build only after complete shape, count and hash validation. The native
    // format permits duplicate IDs, so retain their ambiguity without rescanning
    // every member for every attachment in a complete source inventory.
    let mut artifact_entries = BTreeMap::new();
    for (position, entry) in document.entries.iter().enumerate() {
        if let Some(id) = &entry.artifact_id {
            artifact_entries
                .entry(id.clone())
                .and_modify(|position| *position = None)
                .or_insert(Some(position));
        }
    }
    Ok(PackageIndex {
        artifact_entries,
        entries: std::mem::take(&mut document.entries)
            .into_iter()
            .map(PackageEntry)
            .collect(),
        document,
        exact: wire.to_vec(),
        exact_digest: Sha256::digest(wire).into(),
        index_digest,
        content_digest,
    })
}

fn validate_document(document: &IndexDocument) -> Result<(), NativeIndexError> {
    ensure(
        document.schema_version == "1.0.0"
            && document.package_format_version == "1.0.0"
            && document.archive_format == "ZIP64"
            && document.canonicalization
                == "UTF8_ASCII_PATHS_SORTED_KEYS_NO_INSIGNIFICANT_WHITESPACE"
            && document.compression_profile == "HOMEWALK_ZIP_V1",
    )?;
    let limits = &document.limits;
    ensure(
        [
            limits.compression_ratio,
            limits.entries,
            limits.entry_uncompressed_bytes,
            limits.path_utf8_bytes,
            limits.total_stored_bytes,
            limits.total_uncompressed_bytes,
        ] == [
            100,
            65_536,
            68_719_476_736,
            240,
            549_755_813_888,
            549_755_813_888,
        ],
    )?;
    let scope =
        identity_scope(&document.session_id, "session").ok_or(NativeIndexError::InvalidIndex)?;
    parse_digest(&document.session_manifest_sha256)?;
    if let Some(parent) = &document.parent_receipt_sha256 {
        parse_digest(parent)?;
    }
    let privacy = privacy_rank(&document.privacy_label)?;
    ensure(applicable(
        &document.applicability,
        document.degraded_state.as_deref(),
    ))?;
    if document.entries.is_empty()
        || document.entries.len() > 65_536
        || document.extensions.len() > 32
    {
        return Err(NativeIndexError::ResourceLimit);
    }
    for (key, hash) in &document.extensions {
        ensure(
            key.len() <= 64
                && key.strip_prefix("x-").is_some_and(|rest| {
                    !rest.is_empty()
                        && rest.split(['.', '-']).all(|part| {
                            !part.is_empty()
                                && part
                                    .bytes()
                                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                        })
                }),
        )?;
        parse_digest(hash)?;
    }
    ensure(
        document
            .entries
            .windows(2)
            .all(|pair| pair[0].path < pair[1].path),
    )?;
    let mut total_stored = 0u64;
    let mut total_uncompressed = 0u64;
    let mut manifests = 0;
    for entry in &document.entries {
        validate_entry(entry, scope, privacy)?;
        if entry.kind == EntryKind::SessionManifest {
            manifests += 1;
            ensure(entry.content_sha256 == document.session_manifest_sha256)?;
        }
        total_stored = total_stored
            .checked_add(entry.stored_size_bytes)
            .ok_or(NativeIndexError::ResourceLimit)?;
        total_uncompressed = total_uncompressed
            .checked_add(entry.uncompressed_size_bytes)
            .ok_or(NativeIndexError::ResourceLimit)?;
    }
    ensure(manifests == 1)?;
    if total_stored > limits.total_stored_bytes
        || total_uncompressed > limits.total_uncompressed_bytes
    {
        return Err(NativeIndexError::ResourceLimit);
    }
    Ok(())
}

fn validate_entry(entry: &EntryDocument, scope: &str, privacy: u8) -> Result<(), NativeIndexError> {
    parse_digest(&entry.content_sha256)?;
    if entry.parent_sha256.len() > 128
        || entry.uncompressed_size_bytes > 68_719_476_736
        || entry.stored_size_bytes > 549_755_813_888
    {
        return Err(NativeIndexError::ResourceLimit);
    }
    ensure(entry.parent_sha256.windows(2).all(|pair| pair[0] < pair[1]))?;
    for parent in &entry.parent_sha256 {
        parse_digest(parent)?;
    }
    ensure(
        privacy_rank(&entry.privacy_label)? >= privacy
            && applicable(&entry.applicability, entry.degraded_state.as_deref()),
    )?;
    ensure(
        entry
            .media_type
            .split_once('/')
            .is_some_and(|(left, right)| {
                [left, right].iter().all(|part| {
                    part.as_bytes()
                        .first()
                        .is_some_and(u8::is_ascii_alphanumeric)
                        && part.bytes().all(|c| {
                            c.is_ascii_lowercase()
                                || c.is_ascii_digit()
                                || matches!(c, b'.' | b'+' | b'-')
                        })
                })
            }),
    )?;
    ensure(match (entry.kind, entry.artifact_id.as_deref()) {
        (EntryKind::Artifact, Some(id)) => identity_scope(id, "artifact") == Some(scope),
        (EntryKind::Artifact, None) => false,
        (_, None) => true,
        _ => false,
    })?;
    validate_path(entry)?;
    let metadata = matches!(
        entry.kind,
        EntryKind::SessionManifest | EntryKind::ClockMapping | EntryKind::Receipt
    );
    ensure(match entry.compression.as_str() {
        "STORE" => !metadata && entry.stored_size_bytes == entry.uncompressed_size_bytes,
        "DEFLATE_FIXED_V1" => {
            metadata
                && if entry.uncompressed_size_bytes == 0 {
                    entry.stored_size_bytes == 0
                } else {
                    entry.stored_size_bytes != 0
                }
        }
        _ => false,
    })?;
    ensure(
        entry.stored_size_bytes == 0
            || entry.uncompressed_size_bytes <= entry.stored_size_bytes.saturating_mul(100),
    )
}

fn validate_path(entry: &EntryDocument) -> Result<(), NativeIndexError> {
    let path = entry.path.as_str();
    ensure(
        !path.is_empty()
            && path.len() <= 240
            && path.as_bytes()[0].is_ascii_alphanumeric()
            && path.bytes().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'/' | b'-')
            })
            && path.split('/').all(|part| !matches!(part, "" | "." | "..")),
    )?;
    let digest = entry.content_sha256.as_str();
    let json = entry.media_type == "application/json";
    ensure(match entry.kind {
        EntryKind::SessionManifest => path == "manifest/session.json" && json,
        EntryKind::EvidenceLog => {
            path.strip_prefix("evidence/streams/")
                .and_then(|v| v.strip_suffix(".mcap"))
                == Some(digest)
                && entry.media_type == "application/x-mcap"
        }
        EntryKind::Artifact => {
            path.strip_prefix("artifacts/sha256/")
                .and_then(|v| v.split_once('/'))
                == Some((&digest[..2], digest))
        }
        EntryKind::ClockMapping => {
            path.strip_prefix("clocks/")
                .and_then(|v| v.strip_suffix(".json"))
                == Some(digest)
                && json
        }
        EntryKind::Receipt => {
            path.strip_prefix("receipts/")
                .and_then(|v| v.strip_suffix(".json"))
                == Some(digest)
                && json
        }
        EntryKind::Extension => path
            .strip_prefix("extensions/")
            .and_then(|v| v.split_once('/'))
            .is_some_and(|(namespace, rest)| {
                namespace.len() >= 3
                    && namespace.len() <= 64
                    && namespace.contains('.')
                    && namespace.split('.').all(|label| {
                        !label.is_empty()
                            && label.len() <= 63
                            && label.as_bytes()[0].is_ascii_alphanumeric()
                            && label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
                            && label
                                .bytes()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                    })
                    && rest.strip_prefix("sha256/").and_then(|v| v.split_once('/'))
                        == Some((&digest[..2], digest))
            }),
    })
}

fn identity_scope<'a>(value: &'a str, kind: &str) -> Option<&'a str> {
    let (scope, id) = value
        .strip_prefix("hw:v2:")?
        .strip_prefix(kind)?
        .strip_prefix(':')?
        .split_once(':')?;
    let hexadecimal_id = |part: &str| {
        part.len() == 32
            && part.bytes().any(|c| c != b'0')
            && part
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    };
    (hexadecimal_id(scope) && hexadecimal_id(id)).then_some(scope)
}

fn privacy_rank(value: &str) -> Result<u8, NativeIndexError> {
    match value {
        "PUBLIC" => Ok(0),
        "INTERNAL" => Ok(1),
        "CONFIDENTIAL" => Ok(2),
        "RESTRICTED" => Ok(3),
        _ => Err(NativeIndexError::InvalidIndex),
    }
}

fn applicable(value: &str, degraded: Option<&str>) -> bool {
    match (value, degraded) {
        ("APPLICABLE" | "NOT_APPLICABLE", None) => true,
        ("DEGRADED", Some(reason)) => {
            !reason.is_empty() && reason.len() <= 256 && reason.trim() == reason
        }
        _ => false,
    }
}

fn ensure(condition: bool) -> Result<(), NativeIndexError> {
    if condition {
        Ok(())
    } else {
        Err(NativeIndexError::InvalidIndex)
    }
}

fn logical_digest(document: &IndexDocument) -> Result<[u8; 32], NativeIndexError> {
    let mut hash = Sha256::new();
    hash.update(b"homewalk-package-logical-content\0v1\0");
    for (label, value) in [
        ("session_id", document.session_id.as_str()),
        (
            "session_manifest_sha256",
            document.session_manifest_sha256.as_str(),
        ),
        ("privacy_label", document.privacy_label.as_str()),
        ("applicability", document.applicability.as_str()),
        (
            "degraded_state",
            document.degraded_state.as_deref().unwrap_or(""),
        ),
    ] {
        frame(&mut hash, label, value.as_bytes())?;
    }
    for entry in &document.entries {
        frame(&mut hash, "entry:path", entry.path.as_bytes())?;
        frame(&mut hash, "entry:kind", entry.kind.name().as_bytes())?;
        frame(
            &mut hash,
            "entry:content_sha256",
            entry.content_sha256.as_bytes(),
        )?;
        frame(
            &mut hash,
            "entry:uncompressed_size_bytes",
            &entry.uncompressed_size_bytes.to_be_bytes(),
        )?;
        for (label, value) in [
            ("entry:media_type", entry.media_type.as_str()),
            (
                "entry:artifact_id",
                entry.artifact_id.as_deref().unwrap_or(""),
            ),
            ("entry:privacy_label", entry.privacy_label.as_str()),
            ("entry:applicability", entry.applicability.as_str()),
            (
                "entry:degraded_state",
                entry.degraded_state.as_deref().unwrap_or(""),
            ),
        ] {
            frame(&mut hash, label, value.as_bytes())?;
        }
        for parent in &entry.parent_sha256 {
            frame(&mut hash, "entry:parent_sha256", parent.as_bytes())?;
        }
    }
    for (key, value) in &document.extensions {
        frame(&mut hash, &format!("extension:{key}"), value.as_bytes())?;
    }
    Ok(hash.finalize().into())
}

fn frame(hash: &mut Sha256, label: &str, value: &[u8]) -> Result<(), NativeIndexError> {
    hash.update(
        u32::try_from(label.len())
            .map_err(|_| NativeIndexError::ResourceLimit)?
            .to_be_bytes(),
    );
    hash.update(label.as_bytes());
    hash.update(
        u64::try_from(value.len())
            .map_err(|_| NativeIndexError::ResourceLimit)?
            .to_be_bytes(),
    );
    hash.update(value);
    Ok(())
}

fn parse_digest(value: &str) -> Result<[u8; 32], NativeIndexError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(NativeIndexError::InvalidIndex);
    }
    let mut digest = [0; 32];
    for (byte, pair) in digest.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        let nibble = |c: u8| {
            if c.is_ascii_digit() {
                c - b'0'
            } else {
                c - b'a' + 10
            }
        };
        *byte = nibble(pair[0]) * 16 + nibble(pair[1]);
    }
    Ok(digest)
}
