//! Closed native source-observation decoding, not transform/package qualification.

mod canonical;

use std::collections::BTreeSet;
use std::fmt;

use serde::Deserialize;
use sha2::{Digest, Sha256};

const MAX_TIME: u64 = 9_223_372_036_854_775_000;
const MAX_REVISION: u64 = 18_446_744_073_709_550_000;

/// Stable value-free decoding failures; none represents a permission decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeObservationError {
    InputLimit,
    InvalidJson,
    UnsupportedVersion,
    InvalidShape,
    HashMismatch,
    AmbiguousIdentity,
    InvalidTemporal,
    InvalidTransform,
}

impl fmt::Display for NativeObservationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InputLimit => "native observation input limit",
            Self::InvalidJson => "invalid native observation JSON",
            Self::UnsupportedVersion => "unsupported native observation version or family",
            Self::InvalidShape => "invalid native observation shape",
            Self::HashMismatch => "native observation self hash mismatch",
            Self::AmbiguousIdentity => "ambiguous native observation identity",
            Self::InvalidTemporal => "invalid native observation interval",
            Self::InvalidTransform => "invalid native observation transform reference",
        })
    }
}
impl std::error::Error for NativeObservationError {}
type Error = NativeObservationError;

/// Actual native anchor kind. BODY never becomes an Engram object or Person.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NativeAnchorKind {
    Plane,
    Image,
    Object,
    Body,
    WorldMap,
    Unknown,
}

/// Immutable, self-hash-checked shape; not a native validation receipt.
pub struct NativeAnchorArtifact {
    document: AnchorDocument,
    raw_sha256: [u8; 32],
    artifact_sha256: [u8; 32],
}

impl fmt::Debug for NativeAnchorArtifact {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeAnchorArtifact([REDACTED])")
    }
}

impl NativeAnchorArtifact {
    #[must_use]
    pub fn session_id(&self) -> &str {
        &self.document.session_id
    }
    #[must_use]
    pub fn artifact_id(&self) -> &str {
        &self.document.artifact_id
    }
    #[must_use]
    pub fn source_artifact_id(&self) -> &str {
        &self.document.source_artifact_id
    }
    #[must_use]
    pub fn source_content_sha256(&self) -> &str {
        &self.document.source_content_sha256
    }
    #[must_use]
    pub const fn raw_sha256(&self) -> &[u8; 32] {
        &self.raw_sha256
    }
    #[must_use]
    pub const fn artifact_sha256(&self) -> &[u8; 32] {
        &self.artifact_sha256
    }
    #[must_use]
    pub const fn captured_at_session_ns(&self) -> u64 {
        self.document.captured_at_session_ns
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
    pub fn anchors(&self) -> &[NativeAnchor] {
        &self.document.anchors
    }
}

/// Native source fields remain distinct from any reviewed Engram identity.
/// Values can only be obtained from the closed artifact decoder.
///
/// ```compile_fail
/// use engram_core::homewalk_native_observations::NativeAnchor;
/// let forged: NativeAnchor = serde_json::from_str("{}").unwrap();
/// ```
pub struct NativeAnchor {
    record: AnchorRecord,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnchorRecord {
    anchor_id: String,
    kind: NativeAnchorKind,
    source_frame_id: String,
    transform_ref: TransformReference,
    source_from_item: [f64; 16],
    extent_m: [f64; 3],
    #[serde(deserialize_with = "native_integer")]
    observed_at_session_ns: u64,
    #[serde(deserialize_with = "native_integer")]
    last_updated_session_ns: u64,
    #[serde(deserialize_with = "native_integer")]
    valid_until_session_ns: u64,
    tracking_state: String,
    confidence: f64,
    classification: Classification,
}

impl fmt::Debug for NativeAnchor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NativeAnchor([REDACTED])")
    }
}

impl NativeAnchor {
    #[must_use]
    pub fn anchor_id(&self) -> &str {
        &self.record.anchor_id
    }
    #[must_use]
    pub const fn kind(&self) -> NativeAnchorKind {
        self.record.kind
    }
    #[must_use]
    pub fn source_frame_id(&self) -> &str {
        &self.record.source_frame_id
    }
    #[must_use]
    pub fn classification_source(&self) -> &str {
        &self.record.classification.source
    }
    #[must_use]
    pub fn semantic_role(&self) -> &str {
        &self.record.classification.semantic_role
    }
}

/// Decode pinned `AR_ANCHOR` 1.0.0 shape and native self hash from original bytes.
///
/// Raw JSON may be pretty printed. The self hash covers Python-canonical JSON
/// excluding only `artifact_sha256`; the separate raw digest covers every byte.
/// No source signature, graph resolution, package membership or access is proved.
///
/// # Errors
/// Rejects over-budget, duplicate/unknown/malformed fields, unsupported family,
/// invalid intrinsic references/geometry/time, duplicate IDs and self-hash drift.
pub fn decode_ar_anchor(wire: &[u8], maximum_bytes: usize) -> Result<NativeAnchorArtifact, Error> {
    if maximum_bytes == 0 || wire.len() > maximum_bytes {
        return Err(Error::InputLimit);
    }
    // Closed typed objects reject duplicate fields before any generic JSON map
    // could erase them. The bounded raw input is the allocation budget.
    let document: AnchorDocument = serde_json::from_slice(wire).map_err(|_| Error::InvalidJson)?;
    validate(&document)?;
    let mut material: serde_json::Value =
        serde_json::from_slice(wire).map_err(|_| Error::InvalidJson)?;
    material
        .as_object_mut()
        .ok_or(Error::InvalidJson)?
        .remove("artifact_sha256");
    let artifact_sha256: [u8; 32] = Sha256::digest(canonical::encode(&material)?).into();
    if hex(&artifact_sha256) != document.artifact_sha256 {
        return Err(Error::HashMismatch);
    }
    Ok(NativeAnchorArtifact {
        document,
        raw_sha256: Sha256::digest(wire).into(),
        artifact_sha256,
    })
}

fn validate(document: &AnchorDocument) -> Result<(), Error> {
    if document.schema_version != "1.0.0" || document.artifact_type != "AR_ANCHOR" {
        return Err(Error::UnsupportedVersion);
    }
    let site = identifier(&document.session_id, "session")?;
    let graph = &document.transform_graph;
    for (value, kind) in [
        (&document.artifact_id, "artifact"),
        (&document.source_artifact_id, "artifact"),
        (&graph.artifact_id, "artifact"),
        (&graph.graph_id, "artifact"),
        (&graph.canonical_frame_id, "frame"),
    ] {
        check(identifier(value, kind)? == site)?;
    }
    check(
        document.captured_at_session_ns <= MAX_TIME
            && (1..=MAX_REVISION).contains(&graph.graph_revision),
    )?;
    check(
        digest(&graph.content_sha256)
            && digest(&document.artifact_sha256)
            && digest(&document.source_content_sha256),
    )?;
    check(
        (1..=128).contains(&document.parent_lineage_sha256.len())
            && document
                .parent_lineage_sha256
                .iter()
                .all(|value| digest(value))
            && document
                .parent_lineage_sha256
                .windows(2)
                .all(|pair| pair[0] < pair[1]),
    )?;
    check(
        ["PUBLIC", "INTERNAL", "CONFIDENTIAL", "RESTRICTED"]
            .contains(&document.privacy_label.as_str()),
    )?;
    check(match document.applicability.as_str() {
        "DEGRADED" => document
            .degraded_state
            .as_str()
            .is_some_and(|value| text(value, 256)),
        "APPLICABLE" | "NOT_APPLICABLE" => document.degraded_state.is_null(),
        _ => false,
    })?;
    check(document.limits.max_anchors == 65_536 && (1..=65_536).contains(&document.anchors.len()))?;
    let mut identities = BTreeSet::new();
    for anchor in &document.anchors {
        if !identities.insert(anchor.anchor_id()) {
            return Err(Error::AmbiguousIdentity);
        }
        validate_anchor(anchor, document, site)?;
    }
    Ok(())
}

fn validate_anchor(
    anchor: &NativeAnchor,
    document: &AnchorDocument,
    site: &str,
) -> Result<(), Error> {
    let anchor = &anchor.record;
    let id = anchor.anchor_id.as_bytes();
    check(
        (2..=96).contains(&id.len())
            && id[0].is_ascii_lowercase()
            && id[id.len() - 1].is_ascii_alphanumeric()
            && id.iter().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-')
            }),
    )?;
    check(identifier(&anchor.source_frame_id, "frame")? == site)?;
    check(
        anchor
            .extent_m
            .iter()
            .all(|value| value.is_finite() && (0.0..=1_000_000.0).contains(value)),
    )?;
    check(
        anchor.confidence.is_finite()
            && (0.0..=1.0).contains(&anchor.confidence)
            && ["TRACKING", "LIMITED", "PAUSED"].contains(&anchor.tracking_state.as_str()),
    )?;
    let classification = &anchor.classification;
    check(
        classification.source == "APPLE_ARKIT"
            && classification.semantic_role == "SOURCE_OBSERVATION"
            && text(&classification.label, 128)
            && classification.confidence.is_finite()
            && (0.0..=1.0).contains(&classification.confidence),
    )?;
    if anchor.observed_at_session_ns > anchor.last_updated_session_ns
        || anchor.last_updated_session_ns > anchor.valid_until_session_ns
        || anchor.valid_until_session_ns > MAX_TIME
        || document.captured_at_session_ns > anchor.valid_until_session_ns
    {
        return Err(Error::InvalidTemporal);
    }
    let reference = &anchor.transform_ref;
    let graph = &document.transform_graph;
    if reference.graph_id != graph.graph_id
        || reference.graph_revision != graph.graph_revision
        || reference.source_frame_id != anchor.source_frame_id
        || reference.target_frame_id != graph.canonical_frame_id
        || reference.session_time_ns != document.captured_at_session_ns
        || !rigid(&anchor.source_from_item)
    {
        return Err(Error::InvalidTransform);
    }
    Ok(())
}

fn rigid(matrix: &[f64; 16]) -> bool {
    if !matrix
        .iter()
        .all(|value| value.is_finite() && value.abs() <= 1_000_000.0)
    {
        return false;
    }
    // Exact intrinsic tolerance from the pinned Swift spatial validator, not
    // a receiver-invented measured precision or frame qualification threshold.
    let epsilon = 1e-9;
    if matrix[12..15].iter().any(|value| value.abs() > epsilon)
        || (matrix[15] - 1.0).abs() > epsilon
    {
        return false;
    }
    for left in 0..3 {
        for right in left..3 {
            let dot: f64 = (0..3)
                .map(|row| matrix[row * 4 + left] * matrix[row * 4 + right])
                .sum();
            let expected = if left == right { 1.0 } else { 0.0 };
            if (dot - expected).abs() > epsilon {
                return false;
            }
        }
    }
    let determinant = matrix[0] * (matrix[5] * matrix[10] - matrix[6] * matrix[9])
        - matrix[1] * (matrix[4] * matrix[10] - matrix[6] * matrix[8])
        + matrix[2] * (matrix[4] * matrix[9] - matrix[5] * matrix[8]);
    (determinant - 1.0).abs() <= epsilon
}

fn identifier<'a>(value: &'a str, kind: &str) -> Result<&'a str, Error> {
    let parts: Vec<_> = value.split(':').collect();
    check(parts.len() == 5 && parts[0] == "hw" && parts[1] == "v2" && parts[2] == kind)?;
    check(parts[3..].iter().all(|part| {
        part.len() == 32
            && part
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            && part.bytes().any(|byte| byte != b'0')
    }))?;
    Ok(parts[3])
}
fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
fn text(value: &str, maximum: usize) -> bool {
    (1..=maximum).contains(&value.chars().count())
}
fn check(value: bool) -> Result<(), Error> {
    if value {
        Ok(())
    } else {
        Err(Error::InvalidShape)
    }
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut result, byte| {
        write!(result, "{byte:02x}").expect("String write");
        result
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnchorDocument {
    schema_version: String,
    artifact_type: String,
    artifact_id: String,
    source_artifact_id: String,
    session_id: String,
    #[serde(deserialize_with = "native_integer")]
    captured_at_session_ns: u64,
    transform_graph: GraphReference,
    source_content_sha256: String,
    artifact_sha256: String,
    parent_lineage_sha256: Vec<String>,
    privacy_label: String,
    applicability: String,
    degraded_state: serde_json::Value,
    limits: AnchorLimits,
    #[serde(deserialize_with = "anchor_records")]
    anchors: Vec<NativeAnchor>,
}

fn anchor_records<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<Vec<NativeAnchor>, D::Error> {
    Vec::<AnchorRecord>::deserialize(decoder).map(|records| {
        records
            .into_iter()
            .map(|record| NativeAnchor { record })
            .collect()
    })
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnchorLimits {
    #[serde(deserialize_with = "native_integer")]
    max_anchors: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GraphReference {
    artifact_id: String,
    graph_id: String,
    #[serde(deserialize_with = "native_integer")]
    graph_revision: u64,
    content_sha256: String,
    canonical_frame_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TransformReference {
    graph_id: String,
    #[serde(deserialize_with = "native_integer")]
    graph_revision: u64,
    source_frame_id: String,
    target_frame_id: String,
    #[serde(deserialize_with = "native_integer")]
    session_time_ns: u64,
}

// JSON Schema integers include integral float encodings. Preserve the original
// numeric kind separately in the raw Value used for Python-native self hashing.
fn native_integer<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<u64, D::Error> {
    let number = serde_json::Number::deserialize(decoder)?;
    if let Some(value) = number.as_u64() {
        return Ok(value);
    }
    let value = number
        .as_f64()
        .filter(|value| value.is_finite() && *value >= 0.0 && value.fract() == 0.0)
        .ok_or_else(|| serde::de::Error::custom("expected native unsigned integer"))?;
    if value == 0.0 {
        return Ok(0);
    }
    format!("{value:.0}")
        .parse()
        .map_err(|_| serde::de::Error::custom("native integer overflow"))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Classification {
    source: String,
    label: String,
    confidence: f64,
    semantic_role: String,
}
