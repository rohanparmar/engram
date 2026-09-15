//! Exact retained-byte full-tree consistency at pinned Homewalk fceb11b.
//! This supplements a native producer assertion; it proves neither native
//! execution, ZIP validity, source identity, observation, consent nor Authority.

mod json;
mod wire;

use std::collections::BTreeMap;
use std::fmt;

use sha2_auth::{Digest, Sha256};

use crate::homewalk_native_index::{EntryKind, PackageIndex};
use wire::{BuildRequest, HashLeaf as Leaf, HashNode as Node, HashTree as Tree, Projection};

/// Explicit trusted receiving-owner ceilings, not producer-controlled limits.
#[derive(Clone, Copy, Debug)]
pub struct NativeTreeLimits {
    pub max_document_bytes: usize,
    pub max_json_nodes: usize,
    pub max_json_depth: usize,
    pub max_leaves: usize,
    pub max_tree_nodes: usize,
    pub max_parent_digests: usize,
    pub max_member_bytes: u64,
    pub max_selected_bytes: u64,
    pub max_leaf_bytes: u64,
}

/// Original documents and complete decoded archive map (including native index).
/// Archive authenticity and current authorization are separate owner checks.
#[derive(Clone, Copy)]
pub struct NativeTreeInputs<'a> {
    pub tree_document: &'a [u8],
    pub verification_document: &'a [u8],
    pub archive_sha256: &'a [u8; 32],
    pub index: &'a PackageIndex,
    pub members: &'a BTreeMap<&'a str, &'a [u8]>,
}

/// Value-free errors: hostile paths, identities and document text are redacted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeTreeError {
    ResourceLimit,
    InvalidJson,
    InvalidShape,
    UnsupportedProfile,
    ScopeMismatch,
    MemberMismatch,
    UnsupportedMaterialization,
    HashMismatch,
    InvalidReceipt,
}
impl fmt::Display for NativeTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native tree consistency: {self:?}")
    }
}
impl std::error::Error for NativeTreeError {}
type Error = NativeTreeError;

/// Immutable full-tree consistency; never a native execution/trust receipt.
pub struct NativeTreeConsistency {
    archive: [u8; 32],
    index_exact: [u8; 32],
    root: [u8; 32],
    content_root: [u8; 32],
    tree: [u8; 32],
    input: [u8; 32],
    receipt: [u8; 32],
    projection: [u8; 32],
    leaf_count: usize,
    selected_bytes: u64,
}
impl fmt::Debug for NativeTreeConsistency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeTreeConsistency([REDACTED])")
    }
}
impl NativeTreeConsistency {
    /// Archive identity supplied to the projection, not recomputed archive bytes.
    #[must_use]
    pub const fn archive_sha256(&self) -> &[u8; 32] {
        &self.archive
    }
    /// Digest of the checked canonical index bytes that bind the complete member
    /// map. A composing archive owner must match this, not only the archive label.
    #[must_use]
    pub const fn index_exact_sha256(&self) -> &[u8; 32] {
        &self.index_exact
    }
    #[must_use]
    pub const fn root_sha256(&self) -> &[u8; 32] {
        &self.root
    }
    #[must_use]
    pub const fn content_root_sha256(&self) -> &[u8; 32] {
        &self.content_root
    }
    #[must_use]
    pub const fn tree_sha256(&self) -> &[u8; 32] {
        &self.tree
    }
    #[must_use]
    pub const fn input_sha256(&self) -> &[u8; 32] {
        &self.input
    }
    #[must_use]
    pub const fn native_receipt_sha256(&self) -> &[u8; 32] {
        &self.receipt
    }
    #[must_use]
    pub const fn projection_exact_sha256(&self) -> &[u8; 32] {
        &self.projection
    }
    #[must_use]
    pub const fn leaf_count(&self) -> usize {
        self.leaf_count
    }
    #[must_use]
    pub const fn selected_bytes(&self) -> u64 {
        self.selected_bytes
    }
}

const KINDS: [&str; 7] = [
    "LOGICAL_RECORD",
    "STREAM_CHUNK",
    "MEDIA_RANGE",
    "ARTIFACT",
    "INDEX",
    "MANIFEST",
    "FINAL_PACKAGE_RECEIPT",
];
const PREFIXES: [&str; 7] = [
    "logical/",
    "stream/",
    "media/",
    "artifact/",
    "index/",
    "manifest/",
    "receipt/final-package",
];
const INDEX_PATH: &str = "index/package-index.json";
const MAX_LEAVES: usize = 1_000_000;
const MAX_LEAF_BYTES: u64 = 1_073_741_824;

fn require(ok: bool, error: Error) -> Result<(), Error> {
    if ok {
        Ok(())
    } else {
        Err(error)
    }
}
fn hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
fn hex(bytes: &[u8]) -> String {
    use fmt::Write;
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(result, "{byte:02x}").expect("String write");
    }
    result
}
fn digest(value: &str) -> Result<[u8; 32], Error> {
    require(
        value.len() == 64
            && value
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
        Error::InvalidShape,
    )?;
    let mut result = [0; 32];
    for (i, slot) in result.iter_mut().enumerate() {
        *slot =
            u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).map_err(|_| Error::InvalidShape)?;
    }
    Ok(result)
}
fn optional_digest(value: &wire::Nullable) -> Result<(), Error> {
    if let Some(v) = &value.0 {
        digest(v)?;
    }
    Ok(())
}
fn privacy(value: &str) -> Result<u8, Error> {
    match value {
        "PUBLIC" => Ok(0),
        "INTERNAL" => Ok(1),
        "CONFIDENTIAL" => Ok(2),
        "RESTRICTED" => Ok(3),
        _ => Err(Error::InvalidShape),
    }
}
fn applicability(value: &str, degraded: &wire::Nullable) -> Result<(), Error> {
    require(
        match (value, degraded.0.as_deref()) {
            ("APPLICABLE" | "NOT_APPLICABLE", None) => true,
            ("DEGRADED", Some(reason)) => {
                !reason.is_empty() && reason.len() <= 256 && reason.trim() == reason
            }
            _ => false,
        },
        Error::InvalidShape,
    )
}

/// Verify every leaf, node, distinct hash identity and both native receipts.
/// # Errors
/// Rejects exceeded budgets, unknown/ambiguous JSON, missing materializations,
/// altered member bytes, inconsistent scope/privacy, hashes and receipt fields.
pub fn verify_full_hash_tree(
    inputs: NativeTreeInputs<'_>,
    limits: NativeTreeLimits,
) -> Result<NativeTreeConsistency, Error> {
    verify_hash_tree(inputs, limits, 67_108_864)
}

/// Verify the complete tree for a separately selected bounded native archive.
/// The 1 GiB aggregate member ceiling is distinct from the legacy 64 MiB
/// ceiling. Caller budgets, all byte materializations, native hash preimages,
/// lineage, scope and receipt checks use the same owner as the legacy path.
/// # Errors
/// Rejects exceeded budgets, malformed or mismatched documents/members and
/// invalid trees or receipts. A result does not grant import or read authority.
pub fn verify_bounded_full_hash_tree(
    inputs: NativeTreeInputs<'_>,
    limits: NativeTreeLimits,
) -> Result<NativeTreeConsistency, Error> {
    verify_hash_tree(inputs, limits, 1_073_741_824)
}

fn verify_hash_tree(
    inputs: NativeTreeInputs<'_>,
    limits: NativeTreeLimits,
    maximum_member_bytes: u64,
) -> Result<NativeTreeConsistency, Error> {
    let mut parser = json::Preflight::new(limits)?;
    parser.check(inputs.tree_document)?;
    parser.check(inputs.verification_document)?;
    let tree: Tree =
        serde_json::from_slice(inputs.tree_document).map_err(|_| Error::InvalidShape)?;
    let projection: Projection =
        serde_json::from_slice(inputs.verification_document).map_err(|_| Error::InvalidShape)?;
    require(
        projection.contract_version == "engram.homewalk-tree-verification-document/v1",
        Error::UnsupportedProfile,
    )?;
    require(
        digest(&projection.archive_sha256)? == *inputs.archive_sha256
            && projection.hash_tree_exact_sha256 == hash(inputs.tree_document),
        Error::HashMismatch,
    )?;
    validate_request(&tree, &projection, inputs.index, limits)?;
    validate_members(&inputs, limits, maximum_member_bytes)?;
    let count = tree.leaves.len();
    let mut coverage = [0usize; 7];
    let mut previous = None;
    let mut selected = 0u64;
    let mut leaf_hashes = Vec::with_capacity(count);
    let mut strictest = privacy(&projection.build_request.privacy_label)?;
    let mut final_bytes = None;
    for (i, (leaf, binding)) in tree
        .leaves
        .iter()
        .zip(&projection.leaf_bindings)
        .enumerate()
    {
        let kind = validate_leaf(leaf, &projection.build_request, limits)?;
        let key = (kind, leaf.logical_id.as_str());
        require(
            previous.is_none_or(|previous| previous < key),
            Error::InvalidShape,
        )?;
        previous = Some(key);
        coverage[kind] += 1;
        strictest = strictest.max(privacy(&leaf.privacy_label)?);
        require(binding.leaf_index == i, Error::InvalidShape)?;
        let bytes = materialize(&inputs, leaf, binding, kind, limits, &mut selected)?;
        if kind == 6 {
            final_bytes = Some(bytes);
        }
        let mut h = Framed::new("leaf");
        leaf_frames(&mut h, leaf, true);
        let leaf_hash = h.finish();
        require(leaf_hash == leaf.leaf_sha256, Error::HashMismatch)?;
        leaf_hashes.push(leaf_hash);
    }
    require(
        coverage.iter().all(|n| *n > 0) && coverage[6] == 1,
        Error::InvalidShape,
    )?;
    let content_rows = build_levels(&leaf_hashes[..count - 1], limits.max_tree_nodes)?;
    let content_root = root("content-root", count - 1, &content_rows)?;
    require(
        tree.content_root_sha256 == content_root
            && tree.leaves[count - 1]
                .binds_content_root_sha256
                .0
                .as_deref()
                == Some(content_root.as_str()),
        Error::HashMismatch,
    )?;
    check_final_payload(
        &projection.final_receipt_payload_profile,
        final_bytes.ok_or(Error::InvalidReceipt)?,
        &content_root,
        &mut parser,
    )?;
    let rows = build_levels(&leaf_hashes, limits.max_tree_nodes)?;
    require(tree.levels == rows, Error::HashMismatch)?;
    let final_root = root("final-root", count, &rows)?;
    require(tree.root_sha256 == final_root, Error::HashMismatch)?;
    let tree_hash = tree_identity(&tree, &leaf_hashes, &rows);
    require(tree.tree_sha256 == tree_hash, Error::HashMismatch)?;
    let input_hash = request_hash(&projection.build_request, &tree.leaves);
    check_receipts(&tree, &projection, &input_hash, strictest)?;
    Ok(NativeTreeConsistency {
        archive: *inputs.archive_sha256,
        index_exact: *inputs.index.exact_sha256(),
        root: digest(&final_root)?,
        content_root: digest(&content_root)?,
        tree: digest(&tree_hash)?,
        input: digest(&input_hash)?,
        receipt: digest(&projection.native_receipt.receipt_sha256)?,
        projection: Sha256::digest(inputs.verification_document).into(),
        leaf_count: count,
        selected_bytes: selected,
    })
}

fn tree_identity(tree: &Tree, leaves: &[String], rows: &[Vec<Node>]) -> String {
    let mut h = Framed::new("identity");
    for (key, value) in [
        ("algorithm", &tree.algorithm),
        ("canonicalization", &tree.canonicalization),
        ("session_id", &tree.session_id),
        ("content_root_sha256", &tree.content_root_sha256),
        ("root_sha256", &tree.root_sha256),
    ] {
        h.text(key, value);
    }
    for leaf in leaves {
        h.text("leaf_sha256", leaf);
    }
    for row in rows {
        for node in row {
            h.text("node_sha256", &node.node_sha256);
        }
    }
    h.finish()
}

fn validate_request(
    tree: &Tree,
    projection: &Projection,
    index: &PackageIndex,
    limits: NativeTreeLimits,
) -> Result<(), Error> {
    let request = &projection.build_request;
    let count = tree.leaves.len();
    require(
        (7..=MAX_LEAVES.min(limits.max_leaves)).contains(&count),
        Error::ResourceLimit,
    )?;
    require(
        tree.leaf_count == count
            && projection.leaf_bindings.len() == count
            && tree.limits.max_leaves == MAX_LEAVES
            && tree.limits.max_leaf_bytes == MAX_LEAF_BYTES,
        Error::InvalidShape,
    )?;
    require(
        request.schema_version == "1.0.0"
            && request.algorithm == "SHA256_MERKLE_V1"
            && request.canonicalization == "HOMEWALK_HASH_TREE_V1",
        Error::UnsupportedProfile,
    )?;
    require(
        tree.schema_version == request.schema_version
            && tree.algorithm == request.algorithm
            && tree.canonicalization == request.canonicalization,
        Error::UnsupportedProfile,
    )?;
    require(
        request.session_id == index.session_id() && tree.session_id == request.session_id,
        Error::ScopeMismatch,
    )?;
    optional_digest(&request.parent_receipt_sha256)?;
    privacy(&request.privacy_label)?;
    applicability(&request.applicability, &request.degraded_state)?;
    require(
        request.privacy_label == index.privacy_label()
            && request.applicability == index.applicability()
            && request.degraded_state.0.as_deref() == index.degraded_state(),
        Error::ScopeMismatch,
    )?;
    Ok(())
}

fn validate_members(
    inputs: &NativeTreeInputs<'_>,
    limits: NativeTreeLimits,
    maximum_member_bytes: u64,
) -> Result<(), Error> {
    require(
        inputs.members.len() == inputs.index.entries().len() + 1,
        Error::MemberMismatch,
    )?;
    require(inputs.members.len() <= 65_536, Error::ResourceLimit)?;
    let mut total = 0u64;
    for bytes in inputs.members.values() {
        total = total
            .checked_add(u64::try_from(bytes.len()).map_err(|_| Error::ResourceLimit)?)
            .ok_or(Error::ResourceLimit)?;
        require(
            total <= limits.max_member_bytes.min(maximum_member_bytes),
            Error::ResourceLimit,
        )?;
    }
    require(
        inputs.members.get(INDEX_PATH).copied() == Some(inputs.index.exact_bytes()),
        Error::MemberMismatch,
    )?;
    for entry in inputs.index.entries() {
        let bytes = inputs
            .members
            .get(entry.path())
            .ok_or(Error::MemberMismatch)?;
        require(
            u64::try_from(bytes.len()).map_err(|_| Error::ResourceLimit)?
                == entry.uncompressed_size_bytes()
                && hash(bytes) == entry.content_sha256(),
            Error::MemberMismatch,
        )?;
    }
    Ok(())
}

fn validate_leaf(
    leaf: &Leaf,
    request: &BuildRequest,
    limits: NativeTreeLimits,
) -> Result<usize, Error> {
    let kind = KINDS
        .iter()
        .position(|v| *v == leaf.kind)
        .ok_or(Error::UnsupportedProfile)?;
    let suffix = leaf
        .logical_id
        .strip_prefix(PREFIXES[kind])
        .ok_or(Error::InvalidShape)?;
    require(
        leaf.logical_id.len() <= 240
            && if kind == 6 {
                suffix.is_empty()
            } else {
                suffix
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                    && leaf.logical_id.split('/').all(|part| {
                        !part.is_empty()
                            && part != "."
                            && part != ".."
                            && part.bytes().all(|c| {
                                c.is_ascii_lowercase()
                                    || c.is_ascii_digit()
                                    || matches!(c, b'.' | b'-' | b'_' | b':')
                            })
                    })
            },
        Error::InvalidShape,
    )?;
    require(
        leaf.length_bytes > 0 && leaf.length_bytes <= MAX_LEAF_BYTES.min(limits.max_leaf_bytes),
        Error::ResourceLimit,
    )?;
    require(
        leaf.parent_sha256.len() <= 1024.min(limits.max_parent_digests),
        Error::ResourceLimit,
    )?;
    require(
        leaf.parent_sha256.windows(2).all(|p| p[0] < p[1]),
        Error::InvalidShape,
    )?;
    for parent in &leaf.parent_sha256 {
        digest(parent)?;
    }
    digest(&leaf.content_sha256)?;
    digest(&leaf.leaf_sha256)?;
    optional_digest(&leaf.binds_content_root_sha256)?;
    require(
        leaf.binds_content_root_sha256.0.is_some() == (kind == 6),
        Error::InvalidShape,
    )?;
    require(
        privacy(&leaf.privacy_label)? >= privacy(&request.privacy_label)?,
        Error::InvalidShape,
    )?;
    applicability(&leaf.applicability, &leaf.degraded_state)?;
    Ok(kind)
}

fn materialize<'a>(
    inputs: &NativeTreeInputs<'a>,
    leaf: &Leaf,
    binding: &wire::Binding,
    kind: usize,
    limits: NativeTreeLimits,
    selected: &mut u64,
) -> Result<&'a [u8], Error> {
    require(
        binding.length_bytes == leaf.length_bytes,
        Error::InvalidShape,
    )?;
    *selected = selected
        .checked_add(binding.length_bytes)
        .ok_or(Error::ResourceLimit)?;
    require(*selected <= limits.max_selected_bytes, Error::ResourceLimit)?;
    let bytes = *inputs
        .members
        .get(binding.member_path.as_str())
        .ok_or(Error::UnsupportedMaterialization)?;
    let source_privacy = if binding.member_path == INDEX_PATH {
        inputs.index.privacy_label()
    } else {
        inputs
            .index
            .entry_by_path(&binding.member_path)
            .ok_or(Error::MemberMismatch)?
            .privacy_label()
    };
    require(
        privacy(&leaf.privacy_label)? >= privacy(source_privacy)?,
        Error::InvalidShape,
    )?;
    let end = binding
        .offset_bytes
        .checked_add(binding.length_bytes)
        .ok_or(Error::ResourceLimit)?;
    let start = usize::try_from(binding.offset_bytes).map_err(|_| Error::ResourceLimit)?;
    let end = usize::try_from(end).map_err(|_| Error::ResourceLimit)?;
    let part = bytes
        .get(start..end)
        .ok_or(Error::UnsupportedMaterialization)?;
    require(hash(part) == leaf.content_sha256, Error::HashMismatch)?;
    if kind == 6 {
        let entry = inputs
            .index
            .entry_by_path(&binding.member_path)
            .ok_or(Error::InvalidReceipt)?;
        require(
            entry.kind() == EntryKind::Receipt && start == 0 && end == bytes.len(),
            Error::InvalidReceipt,
        )?;
    }
    Ok(part)
}

struct Framed(Sha256);
impl Framed {
    fn new(domain: &str) -> Self {
        let mut h = Sha256::new();
        h.update(format!("homewalk-hash-tree-{domain}\0v1\0"));
        Self(h)
    }
    fn frame(&mut self, key: &str, value: &[u8]) {
        self.0.update((key.len() as u64).to_be_bytes());
        self.0.update(key.as_bytes());
        self.0.update((value.len() as u64).to_be_bytes());
        self.0.update(value);
    }
    fn text(&mut self, key: &str, value: &str) {
        self.frame(key, value.as_bytes());
    }
    fn number(&mut self, key: &str, value: u64) {
        self.frame(key, &value.to_be_bytes());
    }
    fn finish(self) -> String {
        hex(&self.0.finalize())
    }
}
fn leaf_frames(h: &mut Framed, leaf: &Leaf, length: bool) {
    for (key, value) in [
        ("kind", &leaf.kind),
        ("logical_id", &leaf.logical_id),
        ("content_sha256", &leaf.content_sha256),
    ] {
        h.text(key, value);
    }
    if length {
        h.number("length_bytes", leaf.length_bytes);
    }
    for parent in &leaf.parent_sha256 {
        h.text("parent_sha256", parent);
    }
    h.text(
        "binds_content_root_sha256",
        leaf.binds_content_root_sha256.text(),
    );
    h.text("privacy_label", &leaf.privacy_label);
    h.text("applicability", &leaf.applicability);
    h.text("degraded_state", leaf.degraded_state.text());
}
fn request_hash(request: &BuildRequest, leaves: &[Leaf]) -> String {
    let mut h = Framed::new("identity");
    for (key, value) in [
        ("schema_version", &request.schema_version),
        ("algorithm", &request.algorithm),
        ("canonicalization", &request.canonicalization),
        ("session_id", &request.session_id),
    ] {
        h.text(key, value);
    }
    for leaf in leaves {
        leaf_frames(&mut h, leaf, false);
    }
    h.text(
        "parent_receipt_sha256",
        request.parent_receipt_sha256.text(),
    );
    h.text("privacy_label", &request.privacy_label);
    h.text("applicability", &request.applicability);
    h.text("degraded_state", request.degraded_state.text());
    h.finish()
}
fn build_levels(leaves: &[String], budget: usize) -> Result<Vec<Vec<Node>>, Error> {
    let mut width = leaves.len();
    let mut total = width;
    while width > 1 {
        width = width.div_ceil(2);
        total = total.checked_add(width).ok_or(Error::ResourceLimit)?;
    }
    require(total <= budget, Error::ResourceLimit)?;
    let mut levels = vec![leaves
        .iter()
        .enumerate()
        .map(|(i, h)| Node {
            level: 0,
            index: i,
            start_leaf: i,
            end_leaf_exclusive: i + 1,
            node_sha256: h.clone(),
        })
        .collect::<Vec<_>>()];
    while levels.last().is_some_and(|v| v.len() > 1) {
        let previous = levels.last().ok_or(Error::InvalidShape)?;
        let mut next = Vec::with_capacity(previous.len().div_ceil(2));
        for (i, pair) in previous.chunks(2).enumerate() {
            let left = &pair[0];
            let right = pair.get(1).unwrap_or(left);
            let mut h = Framed::new("node");
            h.text("left", &left.node_sha256);
            h.text("right", &right.node_sha256);
            next.push(Node {
                level: levels.len(),
                index: i,
                start_leaf: left.start_leaf,
                end_leaf_exclusive: right.end_leaf_exclusive,
                node_sha256: h.finish(),
            });
        }
        levels.push(next);
    }
    Ok(levels)
}
fn root(domain: &str, count: usize, rows: &[Vec<Node>]) -> Result<String, Error> {
    let mut h = Framed::new(domain);
    h.number(
        "leaf_count",
        u64::try_from(count).map_err(|_| Error::ResourceLimit)?,
    );
    h.text(
        "top_sha256",
        &rows
            .last()
            .and_then(|v| v.first())
            .ok_or(Error::InvalidShape)?
            .node_sha256,
    );
    Ok(h.finish())
}

fn check_final_payload(
    profile: &str,
    bytes: &[u8],
    root: &str,
    parser: &mut json::Preflight,
) -> Result<(), Error> {
    match profile {
        "engram.homewalk-final-package-receipt-json/v1" => {
            parser.check(bytes)?;
            let value: wire::FinalReceipt =
                serde_json::from_slice(bytes).map_err(|_| Error::InvalidReceipt)?;
            require(
                value.content_root_sha256 == root && value.status == "PASS",
                Error::InvalidReceipt,
            )
        }
        "engram.homewalk-final-package-receipt-golden-v2-json/v1" => {
            parser.check(bytes)?;
            let value: wire::GoldenFinalReceipt =
                serde_json::from_slice(bytes).map_err(|_| Error::InvalidReceipt)?;
            require(
                value.content_root_sha256 == root
                    && value.status == "PASS"
                    && value.fixture_id == "homewalk-golden-v2",
                Error::InvalidReceipt,
            )
        }
        "engram.homewalk-final-package-receipt-test-text/v1" => require(
            bytes == format!("final-package-receipt\ncontent_root_sha256={root}\n").as_bytes(),
            Error::InvalidReceipt,
        ),
        _ => Err(Error::UnsupportedProfile),
    }
}

fn check_receipts(
    tree: &Tree,
    projection: &Projection,
    input: &str,
    strictest: u8,
) -> Result<(), Error> {
    let request = &projection.build_request;
    let build = &tree.receipt;
    let native = &projection.native_receipt;
    let mut h = Framed::new("receipt");
    h.text("operation", "build");
    h.text("input_sha256", input);
    h.text("content_root_sha256", &tree.content_root_sha256);
    h.text("root_sha256", &tree.root_sha256);
    h.text("tree_sha256", &tree.tree_sha256);
    h.text(
        "parent_receipt_sha256",
        request.parent_receipt_sha256.text(),
    );
    let build_hash = h.finish();
    require(
        build.status == "PASS"
            && build.operation_id == format!("hash-tree-build-{}", &build_hash[..24])
            && build.receipt_sha256 == build_hash
            && build.input_sha256 == input
            && build.content_root_sha256 == tree.content_root_sha256
            && build.root_sha256 == tree.root_sha256
            && build.tree_sha256 == tree.tree_sha256
            && build.leaf_count == tree.leaves.len(),
        Error::InvalidReceipt,
    )?;
    for (parent, label, applicable, degraded) in [
        (
            &tree.parent_receipt_sha256,
            &tree.privacy_label,
            &tree.applicability,
            &tree.degraded_state,
        ),
        (
            &build.parent_receipt_sha256,
            &build.privacy_label,
            &build.applicability,
            &build.degraded_state,
        ),
        (
            &native.parent_receipt_sha256,
            &native.privacy_label,
            &native.applicability,
            &native.degraded_state,
        ),
    ] {
        require(
            parent == &request.parent_receipt_sha256
                && privacy(label)? == strictest
                && applicable == &request.applicability
                && degraded == &request.degraded_state,
            Error::InvalidReceipt,
        )?;
    }
    let mut h = Framed::new("receipt");
    h.text("operation", "verify");
    h.text("input_sha256", input);
    h.text("expected_root_sha256", &tree.root_sha256);
    h.text("actual_root_sha256", &tree.root_sha256);
    let verification_hash = h.finish();
    require(
        native.status == "PASS"
            && native.failing_subtree.0.is_none()
            && native.input_sha256 == input
            && native.expected_root_sha256 == tree.root_sha256
            && native.actual_root_sha256.0.as_deref() == Some(tree.root_sha256.as_str())
            && native.receipt_sha256 == verification_hash
            && native.operation_id == format!("hash-tree-verify-{}", &verification_hash[..24]),
        Error::InvalidReceipt,
    )
}
