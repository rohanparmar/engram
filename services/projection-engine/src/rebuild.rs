//! Pure, bounded verification and signing for full Belief rebuilds.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use engram_core::claim::ExactTimestamp;
use engram_core::signature::key_id;
use engram_hub::claims::ClaimStoreContext;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const MAX_STABLE_KEY_BYTES: usize = 1_024;
const MAX_CANONICAL_BYTES: usize = 4 * 1_024 * 1_024;
const MAX_REPORT_PAYLOAD_BYTES: usize = 16 * 1_024;
const MAX_SIGNED_REPORT_BYTES: usize = MAX_REPORT_PAYLOAD_BYTES + 256;
const REPORT_PAYLOAD_DOMAIN: &[u8] = b"ENGRAM\0BELIEF_REBUILD_REPORT_PAYLOAD\0V1\0";
const REPORT_SIGNATURE_DOMAIN: &[u8] = b"ENGRAM\0BELIEF_REBUILD_REPORT_SIGNATURE\0V1\0";
const REPORT_WIRE_DOMAIN: &[u8] = b"ENGRAM\0BELIEF_REBUILD_REPORT_WIRE\0V1\0";
const SET_ROOT_DOMAIN: &[u8] = b"ENGRAM\0BELIEF_REBUILD_SET_ROOT\0V1\0";

/// Which immutable record-time state a rebuild verifies.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum RebuildPoint {
    /// Verify the projection visible at the frozen transaction head.
    Current,
    /// Verify the last immutable revision recorded no later than this time.
    RecordedThrough(ExactTimestamp),
}

impl Debug for RebuildPoint {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Current => formatter.write_str("Current"),
            Self::RecordedThrough(_) => formatter.write_str("RecordedThrough([REDACTED])"),
        }
    }
}

/// Authenticated scope and record-time point for one full rebuild.
#[derive(Clone)]
pub struct RebuildRequest {
    context: ClaimStoreContext,
    point: RebuildPoint,
}

impl RebuildRequest {
    /// Retains an already validated authenticated context and exact rebuild point.
    #[must_use]
    pub const fn new(context: ClaimStoreContext, point: RebuildPoint) -> Self {
        Self { context, point }
    }

    /// Authenticated scope that the storage adapter must install before I/O.
    #[must_use]
    pub const fn context(&self) -> &ClaimStoreContext {
        &self.context
    }

    /// Exact record-time selection. This never changes world-valid time.
    #[must_use]
    pub const fn point(&self) -> RebuildPoint {
        self.point
    }
}

impl Debug for RebuildRequest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RebuildRequest")
            .field("context", &"[REDACTED]")
            .field("point", &self.point)
            .finish()
    }
}

/// Whether a complete, signed rebuild may gate downstream promotion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RebuildDisposition {
    /// Current state reconstructed exactly and is promotion-eligible.
    VerifiedCurrent,
    /// Historical state reconstructed exactly but cannot replace current state.
    VerifiedHistorical,
    /// At least one Belief differed; promotion is forbidden.
    Diverged,
}

/// Stable reason attached to the first deterministically ordered divergence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DivergenceKind {
    ImmutableInputMismatch,
    ProjectionOutputMismatch,
    MissingCurrentBelief,
    UnexpectedCurrentBelief,
    CurrentProjectionMismatch,
    StoredStateMismatch,
}

/// Redacted locator and hash receipt for the first divergent Belief.
#[derive(Clone, Eq, PartialEq)]
pub struct DivergentBelief {
    belief_id: Uuid,
    stable_key_sha256: [u8; 32],
    kind: DivergenceKind,
    expected_projection_sha256: Option<[u8; 32]>,
    rebuilt_projection_sha256: Option<[u8; 32]>,
}

impl DivergentBelief {
    #[must_use]
    pub const fn belief_id(&self) -> Uuid {
        self.belief_id
    }

    #[must_use]
    pub const fn stable_key_sha256(&self) -> &[u8; 32] {
        &self.stable_key_sha256
    }

    #[must_use]
    pub const fn kind(&self) -> DivergenceKind {
        self.kind
    }

    #[must_use]
    pub const fn expected_projection_sha256(&self) -> Option<&[u8; 32]> {
        self.expected_projection_sha256.as_ref()
    }

    #[must_use]
    pub const fn rebuilt_projection_sha256(&self) -> Option<&[u8; 32]> {
        self.rebuilt_projection_sha256.as_ref()
    }
}

impl Debug for DivergentBelief {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DivergentBelief")
            .field("belief_id", &"[REDACTED]")
            .field("stable_key_sha256", &"[REDACTED]")
            .field("kind", &self.kind)
            .field("expected_projection_sha256", &"[REDACTED]")
            .field("rebuilt_projection_sha256", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, Eq, PartialEq)]
struct ReportContext {
    tenant_id: Uuid,
    site_id: Uuid,
    actor_id: Uuid,
    purpose: String,
    point: RebuildPoint,
    signed_at: ExactTimestamp,
}

impl ReportContext {
    fn new(request: &RebuildRequest, signed_at: ExactTimestamp) -> Self {
        Self {
            tenant_id: request.context().tenant_id(),
            site_id: request.context().site_id(),
            actor_id: request.context().actor_id(),
            purpose: request.context().purpose().to_owned(),
            point: request.point(),
            signed_at,
        }
    }
}

/// Complete successful rebuild receipt.
#[derive(Clone, Eq, PartialEq)]
pub struct VerifiedRebuildReport {
    context: ReportContext,
    disposition: RebuildDisposition,
    checked_belief_count: u64,
    expected_set_sha256: [u8; 32],
    rebuilt_set_sha256: [u8; 32],
}

impl VerifiedRebuildReport {
    #[must_use]
    pub const fn disposition(&self) -> RebuildDisposition {
        self.disposition
    }

    #[must_use]
    pub const fn checked_belief_count(&self) -> u64 {
        self.checked_belief_count
    }

    #[must_use]
    pub const fn expected_set_sha256(&self) -> &[u8; 32] {
        &self.expected_set_sha256
    }

    #[must_use]
    pub const fn rebuilt_set_sha256(&self) -> &[u8; 32] {
        &self.rebuilt_set_sha256
    }
}

impl Debug for VerifiedRebuildReport {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedRebuildReport")
            .field("context", &"[REDACTED]")
            .field("disposition", &self.disposition)
            .field("checked_belief_count", &self.checked_belief_count)
            .field("expected_set_sha256", &"[REDACTED]")
            .field("rebuilt_set_sha256", &"[REDACTED]")
            .finish()
    }
}

/// Complete failed rebuild receipt that cannot authorize promotion.
#[derive(Clone, Eq, PartialEq)]
pub struct DivergedRebuildReport {
    context: ReportContext,
    checked_belief_count: u64,
    expected_set_sha256: [u8; 32],
    rebuilt_set_sha256: [u8; 32],
    first_divergence: DivergentBelief,
}

impl DivergedRebuildReport {
    #[must_use]
    pub const fn disposition(&self) -> RebuildDisposition {
        RebuildDisposition::Diverged
    }

    #[must_use]
    pub const fn checked_belief_count(&self) -> u64 {
        self.checked_belief_count
    }

    #[must_use]
    pub const fn expected_set_sha256(&self) -> &[u8; 32] {
        &self.expected_set_sha256
    }

    #[must_use]
    pub const fn rebuilt_set_sha256(&self) -> &[u8; 32] {
        &self.rebuilt_set_sha256
    }

    #[must_use]
    pub const fn first_divergence(&self) -> &DivergentBelief {
        &self.first_divergence
    }
}

impl Debug for DivergedRebuildReport {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DivergedRebuildReport")
            .field("context", &"[REDACTED]")
            .field("checked_belief_count", &self.checked_belief_count)
            .field("expected_set_sha256", &"[REDACTED]")
            .field("rebuilt_set_sha256", &"[REDACTED]")
            .field("first_divergence", &self.first_divergence)
            .finish()
    }
}

/// Typed payload covered by the report signature.
#[derive(Clone, Eq, PartialEq)]
pub enum RebuildReport {
    Verified(VerifiedRebuildReport),
    Diverged(DivergedRebuildReport),
}

impl RebuildReport {
    #[must_use]
    pub const fn disposition(&self) -> RebuildDisposition {
        match self {
            Self::Verified(report) => report.disposition(),
            Self::Diverged(report) => report.disposition(),
        }
    }

    #[must_use]
    pub const fn checked_belief_count(&self) -> u64 {
        match self {
            Self::Verified(report) => report.checked_belief_count(),
            Self::Diverged(report) => report.checked_belief_count(),
        }
    }
}

impl Debug for RebuildReport {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Verified(report) => report.fmt(formatter),
            Self::Diverged(report) => report.fmt(formatter),
        }
    }
}

/// Exact canonical payload, identity, signature and self-contained wire receipt.
pub struct SignedRebuildReport {
    report: RebuildReport,
    canonical_v1_bytes: Box<[u8]>,
    report_sha256: [u8; 32],
    key_id: [u8; 16],
    signature: [u8; 64],
    signed_wire_v1: Box<[u8]>,
}

impl SignedRebuildReport {
    #[must_use]
    pub const fn report(&self) -> &RebuildReport {
        &self.report
    }

    #[must_use]
    pub const fn disposition(&self) -> RebuildDisposition {
        self.report.disposition()
    }

    #[must_use]
    pub fn canonical_v1_bytes(&self) -> &[u8] {
        &self.canonical_v1_bytes
    }

    #[must_use]
    pub const fn report_sha256(&self) -> &[u8; 32] {
        &self.report_sha256
    }

    #[must_use]
    pub const fn key_id(&self) -> &[u8; 16] {
        &self.key_id
    }

    #[must_use]
    pub const fn signature(&self) -> &[u8; 64] {
        &self.signature
    }

    #[must_use]
    pub fn signed_wire_v1(&self) -> &[u8] {
        &self.signed_wire_v1
    }
}

impl Debug for SignedRebuildReport {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SignedRebuildReport")
            .field("report", &self.report)
            .field("canonical_v1_len", &self.canonical_v1_bytes.len())
            .field("report_sha256", &"[REDACTED]")
            .field("key_id", &"[REDACTED]")
            .field("signature", &"[REDACTED]")
            .field("signed_wire_v1_len", &self.signed_wire_v1.len())
            .finish()
    }
}

/// Minimal independently verified receipt from a persisted signed-report wire.
#[derive(Clone, Eq, PartialEq)]
pub struct VerifiedSignedRebuildReceipt {
    tenant_id: Uuid,
    site_id: Uuid,
    actor_id: Uuid,
    purpose: String,
    point: RebuildPoint,
    signed_at: ExactTimestamp,
    disposition: RebuildDisposition,
    checked_belief_count: u64,
    report_sha256: [u8; 32],
    key_id: [u8; 16],
}

impl VerifiedSignedRebuildReceipt {
    #[must_use]
    pub const fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    #[must_use]
    pub const fn site_id(&self) -> Uuid {
        self.site_id
    }

    #[must_use]
    pub const fn actor_id(&self) -> Uuid {
        self.actor_id
    }

    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.purpose
    }

    #[must_use]
    pub const fn point(&self) -> RebuildPoint {
        self.point
    }

    #[must_use]
    pub const fn signed_at(&self) -> ExactTimestamp {
        self.signed_at
    }

    #[must_use]
    pub const fn disposition(&self) -> RebuildDisposition {
        self.disposition
    }

    #[must_use]
    pub const fn checked_belief_count(&self) -> u64 {
        self.checked_belief_count
    }

    #[must_use]
    pub const fn report_sha256(&self) -> &[u8; 32] {
        &self.report_sha256
    }

    #[must_use]
    pub const fn key_id(&self) -> &[u8; 16] {
        &self.key_id
    }
}

impl Debug for VerifiedSignedRebuildReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedSignedRebuildReceipt")
            .field("tenant_id", &"[REDACTED]")
            .field("site_id", &"[REDACTED]")
            .field("actor_id", &"[REDACTED]")
            .field("purpose", &"[REDACTED]")
            .field("point", &self.point)
            .field("signed_at", &"[REDACTED]")
            .field("disposition", &self.disposition)
            .field("checked_belief_count", &self.checked_belief_count)
            .field("report_sha256", &"[REDACTED]")
            .field("key_id", &"[REDACTED]")
            .finish()
    }
}

/// Stable value-free failures at the rebuild seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RebuildError {
    InvalidRequest,
    InputLimitExceeded,
    ImmutableInputUnavailable,
    Projection,
    Database,
    InvalidStoredState,
    Signing,
    InvalidSignature,
}

impl Display for RebuildError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidRequest => "rebuild request is invalid",
            Self::InputLimitExceeded => "rebuild input exceeds its bounded limit",
            Self::ImmutableInputUnavailable => "rebuild immutable input is unavailable",
            Self::Projection => "belief reconstruction failed",
            Self::Database => "rebuild database operation failed",
            Self::InvalidStoredState => "rebuild durable state is invalid",
            Self::Signing => "rebuild report signing failed",
            Self::InvalidSignature => "rebuild report signature is invalid",
        })
    }
}

impl Error for RebuildError {}

/// One immutable revision plus the independently regenerated exact artifacts.
pub(crate) struct ImmutableRevision {
    belief_id: Uuid,
    belief_history_id: Uuid,
    projection_revision: u64,
    stable_key_bytes: Vec<u8>,
    stable_key_sha256: [u8; 32],
    expected_input_bytes: Vec<u8>,
    expected_input_sha256: [u8; 32],
    rebuilt_input_bytes: Vec<u8>,
    expected_output_bytes: Vec<u8>,
    expected_output_sha256: [u8; 32],
    rebuilt_output_bytes: Vec<u8>,
    stored_mismatch: bool,
}

impl ImmutableRevision {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        belief_id: Uuid,
        belief_history_id: Uuid,
        projection_revision: u64,
        stable_key_bytes: Vec<u8>,
        stable_key_sha256: [u8; 32],
        expected_input_bytes: Vec<u8>,
        expected_input_sha256: [u8; 32],
        rebuilt_input_bytes: Vec<u8>,
        expected_output_bytes: Vec<u8>,
        expected_output_sha256: [u8; 32],
        rebuilt_output_bytes: Vec<u8>,
    ) -> Result<Self, RebuildError> {
        if !is_uuid_v7(belief_id)
            || !is_uuid_v7(belief_history_id)
            || projection_revision == 0
            || projection_revision > i64::MAX as u64
            || stable_key_bytes.is_empty()
            || stable_key_bytes.len() > MAX_STABLE_KEY_BYTES
            || !valid_canonical(&expected_input_bytes)
            || !valid_canonical(&rebuilt_input_bytes)
            || !valid_canonical(&expected_output_bytes)
            || !valid_canonical(&rebuilt_output_bytes)
        {
            return Err(RebuildError::InvalidStoredState);
        }
        Ok(Self {
            belief_id,
            belief_history_id,
            projection_revision,
            stable_key_bytes,
            stable_key_sha256,
            expected_input_bytes,
            expected_input_sha256,
            rebuilt_input_bytes,
            expected_output_bytes,
            expected_output_sha256,
            rebuilt_output_bytes,
            stored_mismatch: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stored_mismatch(
        belief_id: Uuid,
        belief_history_id: Uuid,
        projection_revision: u64,
        stable_key_bytes: Vec<u8>,
        stable_key_sha256: [u8; 32],
        expected_input_bytes: Vec<u8>,
        expected_input_sha256: [u8; 32],
        expected_output_bytes: Vec<u8>,
        expected_output_sha256: [u8; 32],
    ) -> Result<Self, RebuildError> {
        let mut revision = Self::new(
            belief_id,
            belief_history_id,
            projection_revision,
            stable_key_bytes,
            stable_key_sha256,
            expected_input_bytes.clone(),
            expected_input_sha256,
            expected_input_bytes,
            expected_output_bytes.clone(),
            expected_output_sha256,
            expected_output_bytes,
        )?;
        revision.stored_mismatch = true;
        Ok(revision)
    }
}

/// Materialized current receipt compared only for [`RebuildPoint::Current`].
pub(crate) struct CurrentProjection {
    belief_id: Uuid,
    belief_history_id: Uuid,
    projection_revision: u64,
    stable_key_bytes: Vec<u8>,
    stable_key_sha256: [u8; 32],
    output_bytes: Vec<u8>,
    output_sha256: [u8; 32],
}

impl CurrentProjection {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        belief_id: Uuid,
        belief_history_id: Uuid,
        projection_revision: u64,
        stable_key_bytes: Vec<u8>,
        stable_key_sha256: [u8; 32],
        output_bytes: Vec<u8>,
        output_sha256: [u8; 32],
    ) -> Result<Self, RebuildError> {
        if !is_uuid_v7(belief_id)
            || !is_uuid_v7(belief_history_id)
            || projection_revision == 0
            || projection_revision > i64::MAX as u64
            || stable_key_bytes.is_empty()
            || stable_key_bytes.len() > MAX_STABLE_KEY_BYTES
            || !valid_canonical(&output_bytes)
        {
            return Err(RebuildError::InvalidStoredState);
        }
        Ok(Self {
            belief_id,
            belief_history_id,
            projection_revision,
            stable_key_bytes,
            stable_key_sha256,
            output_bytes,
            output_sha256,
        })
    }
}

/// Frozen, already scoped rows loaded by the concrete storage adapter.
pub(crate) struct LoadedRebuildState {
    expected: Vec<ImmutableRevision>,
    current: Vec<CurrentProjection>,
}

impl LoadedRebuildState {
    #[must_use]
    pub(crate) const fn new(
        expected: Vec<ImmutableRevision>,
        current: Vec<CurrentProjection>,
    ) -> Self {
        Self { expected, current }
    }
}

/// Verifies frozen immutable inputs and returns a signed promotion-gating report.
pub(crate) fn rebuild_and_sign(
    request: &RebuildRequest,
    mut loaded: LoadedRebuildState,
    signing_key: &SigningKey,
    signed_at: ExactTimestamp,
) -> Result<SignedRebuildReport, RebuildError> {
    loaded.expected.sort_by(expected_order);
    loaded.current.sort_by(current_order);
    reject_duplicate_keys(&loaded.expected, &loaded.current)?;
    let orphaned_current = loaded.expected.is_empty()
        && request.point() == RebuildPoint::Current
        && !loaded.current.is_empty();
    if loaded.expected.is_empty() && !orphaned_current {
        return Err(RebuildError::ImmutableInputUnavailable);
    }

    let checked_belief_count = u64::try_from(loaded.expected.len().max(1))
        .map_err(|_| RebuildError::InputLimitExceeded)?;
    let (expected_set_sha256, rebuilt_set_sha256, pure_first) =
        compare_immutable_revisions(&loaded.expected);
    let current_first = if request.point() == RebuildPoint::Current {
        compare_current(&loaded.expected, &loaded.current)
    } else {
        None
    };
    let first_divergence = first_by_key(pure_first, current_first);
    let context = ReportContext::new(request, signed_at);
    let report = match first_divergence {
        Some(first_divergence) => RebuildReport::Diverged(DivergedRebuildReport {
            context,
            checked_belief_count,
            expected_set_sha256,
            rebuilt_set_sha256,
            first_divergence,
        }),
        None => RebuildReport::Verified(VerifiedRebuildReport {
            context,
            disposition: match request.point() {
                RebuildPoint::Current => RebuildDisposition::VerifiedCurrent,
                RebuildPoint::RecordedThrough(_) => RebuildDisposition::VerifiedHistorical,
            },
            checked_belief_count,
            expected_set_sha256,
            rebuilt_set_sha256,
        }),
    };
    sign_report(report, signing_key)
}

/// Verifies the exact canonical payload, key identity and strict Ed25519 signature.
///
/// # Errors
///
/// Returns [`RebuildError::InvalidSignature`] when the payload, digest, key
/// identity, signature, or self-contained signed wire differs.
pub fn verify_signed_report<'a>(
    signed: &'a SignedRebuildReport,
    verifying_key: &VerifyingKey,
) -> Result<&'a RebuildReport, RebuildError> {
    if verifying_key.is_weak()
        || key_id(verifying_key) != signed.key_id
        || digest(&signed.canonical_v1_bytes) != signed.report_sha256
        || canonical_report_bytes(&signed.report)? != signed.canonical_v1_bytes.as_ref()
    {
        return Err(RebuildError::InvalidSignature);
    }
    verifying_key
        .verify_strict(
            &signature_preimage(&signed.report_sha256, &signed.key_id),
            &Signature::from_bytes(&signed.signature),
        )
        .map_err(|_| RebuildError::InvalidSignature)?;
    if signed_report_wire(
        &signed.canonical_v1_bytes,
        &signed.report_sha256,
        &signed.key_id,
        &signed.signature,
    )? != signed.signed_wire_v1.as_ref()
    {
        return Err(RebuildError::InvalidSignature);
    }
    Ok(&signed.report)
}

/// Verifies and parses one bounded, self-contained persisted report wire.
///
/// # Errors
///
/// Returns [`RebuildError::InvalidSignature`] for a malformed, noncanonical,
/// truncated, extended, tampered, weak-key, wrong-key, or incoherent report.
pub fn verify_signed_report_wire(
    wire: &[u8],
    verifying_key: &VerifyingKey,
) -> Result<VerifiedSignedRebuildReceipt, RebuildError> {
    if wire.is_empty() || wire.len() > MAX_SIGNED_REPORT_BYTES || verifying_key.is_weak() {
        return Err(RebuildError::InvalidSignature);
    }
    let mut reader = CanonicalReader::new(wire);
    reader.exact_field(REPORT_WIRE_DOMAIN)?;
    let payload = reader.field(MAX_REPORT_PAYLOAD_BYTES)?;
    let report_sha256 = reader.digest_field()?;
    let stored_key_id = reader.fixed_field::<16>()?;
    let signature = reader.fixed_field::<64>()?;
    reader.finish()?;
    if digest(payload) != report_sha256 || key_id(verifying_key) != stored_key_id {
        return Err(RebuildError::InvalidSignature);
    }
    verifying_key
        .verify_strict(
            &signature_preimage(&report_sha256, &stored_key_id),
            &Signature::from_bytes(&signature),
        )
        .map_err(|_| RebuildError::InvalidSignature)?;
    let parsed = parse_report_payload(payload)?;
    Ok(VerifiedSignedRebuildReceipt {
        tenant_id: parsed.tenant_id,
        site_id: parsed.site_id,
        actor_id: parsed.actor_id,
        purpose: parsed.purpose,
        point: parsed.point,
        signed_at: parsed.signed_at,
        disposition: parsed.disposition,
        checked_belief_count: parsed.checked_belief_count,
        report_sha256,
        key_id: stored_key_id,
    })
}

/// Verifies a persisted report and binds it to an exact authenticated request.
///
/// # Errors
///
/// Returns [`RebuildError::InvalidSignature`] when signature verification
/// fails or the signed tenant, Site, actor, purpose, or rebuild point differs
/// from `expected`.
pub fn verify_signed_report_wire_for(
    wire: &[u8],
    verifying_key: &VerifyingKey,
    expected: &RebuildRequest,
) -> Result<VerifiedSignedRebuildReceipt, RebuildError> {
    let receipt = verify_signed_report_wire(wire, verifying_key)?;
    if receipt.tenant_id != expected.context().tenant_id()
        || receipt.site_id != expected.context().site_id()
        || receipt.actor_id != expected.context().actor_id()
        || receipt.purpose != expected.context().purpose()
        || receipt.point != expected.point()
    {
        return Err(RebuildError::InvalidSignature);
    }
    Ok(receipt)
}

fn compare_immutable_revisions(
    expected: &[ImmutableRevision],
) -> ([u8; 32], [u8; 32], Option<KeyedDivergence>) {
    let mut expected_root = Sha256::new();
    expected_root.update(SET_ROOT_DOMAIN);
    expected_root.update((expected.len() as u64).to_be_bytes());
    let mut rebuilt_root = Sha256::new();
    rebuilt_root.update(SET_ROOT_DOMAIN);
    rebuilt_root.update((expected.len() as u64).to_be_bytes());
    let mut first = None;

    for revision in expected {
        let rebuilt_input_sha256 = digest(&revision.rebuilt_input_bytes);
        let rebuilt_output_sha256 = digest(&revision.rebuilt_output_bytes);
        update_set_root(
            &mut expected_root,
            revision,
            &revision.expected_input_sha256,
            &revision.expected_output_sha256,
        );
        update_set_root(
            &mut rebuilt_root,
            revision,
            &rebuilt_input_sha256,
            &rebuilt_output_sha256,
        );
        let kind = if revision.stored_mismatch {
            Some(DivergenceKind::StoredStateMismatch)
        } else if digest(&revision.stable_key_bytes) != revision.stable_key_sha256
            || digest(&revision.expected_input_bytes) != revision.expected_input_sha256
            || rebuilt_input_sha256 != revision.expected_input_sha256
            || revision.rebuilt_input_bytes != revision.expected_input_bytes
        {
            Some(DivergenceKind::ImmutableInputMismatch)
        } else if digest(&revision.expected_output_bytes) != revision.expected_output_sha256
            || rebuilt_output_sha256 != revision.expected_output_sha256
            || revision.rebuilt_output_bytes != revision.expected_output_bytes
        {
            Some(DivergenceKind::ProjectionOutputMismatch)
        } else {
            None
        };
        if first.is_none() {
            if let Some(kind) = kind {
                first = Some(keyed_divergence(
                    revision,
                    kind,
                    Some(revision.expected_output_sha256),
                    Some(rebuilt_output_sha256),
                ));
            }
        }
    }
    (
        expected_root.finalize().into(),
        rebuilt_root.finalize().into(),
        first,
    )
}

fn compare_current(
    expected: &[ImmutableRevision],
    current: &[CurrentProjection],
) -> Option<KeyedDivergence> {
    let (mut expected_index, mut current_index) = (0, 0);
    while expected_index < expected.len() || current_index < current.len() {
        match (expected.get(expected_index), current.get(current_index)) {
            (Some(revision), Some(materialized)) => {
                match projection_identity(revision.stable_key_sha256, &revision.stable_key_bytes)
                    .cmp(&projection_identity(
                        materialized.stable_key_sha256,
                        &materialized.stable_key_bytes,
                    )) {
                    std::cmp::Ordering::Less => {
                        return Some(keyed_divergence(
                            revision,
                            DivergenceKind::MissingCurrentBelief,
                            Some(revision.expected_output_sha256),
                            None,
                        ));
                    }
                    std::cmp::Ordering::Greater => {
                        return Some(current_divergence(
                            materialized,
                            DivergenceKind::UnexpectedCurrentBelief,
                            None,
                            Some(materialized.output_sha256),
                        ));
                    }
                    std::cmp::Ordering::Equal => {
                        let current_valid = digest(&materialized.stable_key_bytes)
                            == materialized.stable_key_sha256
                            && digest(&materialized.output_bytes) == materialized.output_sha256;
                        if !current_valid
                            || revision.belief_id != materialized.belief_id
                            || revision.belief_history_id != materialized.belief_history_id
                            || revision.projection_revision != materialized.projection_revision
                            || revision.stable_key_sha256 != materialized.stable_key_sha256
                            || revision.expected_output_bytes != materialized.output_bytes
                            || revision.expected_output_sha256 != materialized.output_sha256
                        {
                            return Some(keyed_divergence(
                                revision,
                                DivergenceKind::CurrentProjectionMismatch,
                                Some(revision.expected_output_sha256),
                                Some(materialized.output_sha256),
                            ));
                        }
                        expected_index += 1;
                        current_index += 1;
                    }
                }
            }
            (Some(revision), None) => {
                return Some(keyed_divergence(
                    revision,
                    DivergenceKind::MissingCurrentBelief,
                    Some(revision.expected_output_sha256),
                    None,
                ));
            }
            (None, Some(materialized)) => {
                return Some(current_divergence(
                    materialized,
                    DivergenceKind::UnexpectedCurrentBelief,
                    None,
                    Some(materialized.output_sha256),
                ));
            }
            (None, None) => break,
        }
    }
    None
}

struct KeyedDivergence {
    order: RebuildOrder,
    divergence: DivergentBelief,
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct RebuildOrder {
    stable_key_sha256: [u8; 32],
    stable_key_bytes: Vec<u8>,
    projection_revision: u64,
    belief_history_id: Uuid,
    belief_id: Uuid,
}

fn first_by_key(
    left: Option<KeyedDivergence>,
    right: Option<KeyedDivergence>,
) -> Option<DivergentBelief> {
    match (left, right) {
        (Some(left), Some(right)) => {
            if left.order <= right.order {
                Some(left.divergence)
            } else {
                Some(right.divergence)
            }
        }
        (Some(value), None) | (None, Some(value)) => Some(value.divergence),
        (None, None) => None,
    }
}

fn keyed_divergence(
    revision: &ImmutableRevision,
    kind: DivergenceKind,
    expected_projection_sha256: Option<[u8; 32]>,
    rebuilt_projection_sha256: Option<[u8; 32]>,
) -> KeyedDivergence {
    KeyedDivergence {
        order: expected_rebuild_order(revision),
        divergence: DivergentBelief {
            belief_id: revision.belief_id,
            stable_key_sha256: revision.stable_key_sha256,
            kind,
            expected_projection_sha256,
            rebuilt_projection_sha256,
        },
    }
}

fn current_divergence(
    current: &CurrentProjection,
    kind: DivergenceKind,
    expected_projection_sha256: Option<[u8; 32]>,
    rebuilt_projection_sha256: Option<[u8; 32]>,
) -> KeyedDivergence {
    KeyedDivergence {
        order: current_rebuild_order(current),
        divergence: DivergentBelief {
            belief_id: current.belief_id,
            stable_key_sha256: current.stable_key_sha256,
            kind,
            expected_projection_sha256,
            rebuilt_projection_sha256,
        },
    }
}

fn update_set_root(
    root: &mut Sha256,
    revision: &ImmutableRevision,
    input_sha256: &[u8; 32],
    output_sha256: &[u8; 32],
) {
    root.update((revision.stable_key_bytes.len() as u64).to_be_bytes());
    root.update(&revision.stable_key_bytes);
    root.update(revision.belief_id.as_bytes());
    root.update(revision.belief_history_id.as_bytes());
    root.update(revision.projection_revision.to_be_bytes());
    root.update(input_sha256);
    root.update(output_sha256);
}

fn reject_duplicate_keys(
    expected: &[ImmutableRevision],
    current: &[CurrentProjection],
) -> Result<(), RebuildError> {
    let expected_unique = expected
        .iter()
        .map(|revision| revision.stable_key_bytes.as_slice())
        .collect::<BTreeSet<_>>()
        .len();
    let current_unique = current
        .iter()
        .map(|projection| projection.stable_key_bytes.as_slice())
        .collect::<BTreeSet<_>>()
        .len();
    if expected_unique != expected.len() || current_unique != current.len() {
        Err(RebuildError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn expected_order(left: &ImmutableRevision, right: &ImmutableRevision) -> std::cmp::Ordering {
    expected_rebuild_order(left).cmp(&expected_rebuild_order(right))
}

fn current_order(left: &CurrentProjection, right: &CurrentProjection) -> std::cmp::Ordering {
    current_rebuild_order(left).cmp(&current_rebuild_order(right))
}

fn expected_rebuild_order(revision: &ImmutableRevision) -> RebuildOrder {
    RebuildOrder {
        stable_key_sha256: revision.stable_key_sha256,
        stable_key_bytes: revision.stable_key_bytes.clone(),
        projection_revision: revision.projection_revision,
        belief_history_id: revision.belief_history_id,
        belief_id: revision.belief_id,
    }
}

fn current_rebuild_order(current: &CurrentProjection) -> RebuildOrder {
    RebuildOrder {
        stable_key_sha256: current.stable_key_sha256,
        stable_key_bytes: current.stable_key_bytes.clone(),
        projection_revision: current.projection_revision,
        belief_history_id: current.belief_history_id,
        belief_id: current.belief_id,
    }
}

fn projection_identity(stable_key_sha256: [u8; 32], stable_key_bytes: &[u8]) -> ([u8; 32], &[u8]) {
    (stable_key_sha256, stable_key_bytes)
}

fn sign_report(
    report: RebuildReport,
    signing_key: &SigningKey,
) -> Result<SignedRebuildReport, RebuildError> {
    let verifying_key = signing_key.verifying_key();
    if verifying_key.is_weak() {
        return Err(RebuildError::Signing);
    }
    let canonical_v1_bytes = canonical_report_bytes(&report)?.into_boxed_slice();
    let report_sha256 = digest(&canonical_v1_bytes);
    let key_id = key_id(&verifying_key);
    let signature = signing_key
        .sign(&signature_preimage(&report_sha256, &key_id))
        .to_bytes();
    let signed_wire_v1 =
        signed_report_wire(&canonical_v1_bytes, &report_sha256, &key_id, &signature)?
            .into_boxed_slice();
    Ok(SignedRebuildReport {
        report,
        canonical_v1_bytes,
        report_sha256,
        key_id,
        signature,
        signed_wire_v1,
    })
}

fn canonical_report_bytes(report: &RebuildReport) -> Result<Vec<u8>, RebuildError> {
    let mut bytes = CanonicalBytes::new(MAX_REPORT_PAYLOAD_BYTES);
    bytes.field(REPORT_PAYLOAD_DOMAIN)?;
    let (context, count, expected_root, rebuilt_root, divergence) = match report {
        RebuildReport::Verified(report) => (
            &report.context,
            report.checked_belief_count,
            report.expected_set_sha256,
            report.rebuilt_set_sha256,
            None,
        ),
        RebuildReport::Diverged(report) => (
            &report.context,
            report.checked_belief_count,
            report.expected_set_sha256,
            report.rebuilt_set_sha256,
            Some(&report.first_divergence),
        ),
    };
    bytes.byte(match report.disposition() {
        RebuildDisposition::VerifiedCurrent => 1,
        RebuildDisposition::VerifiedHistorical => 2,
        RebuildDisposition::Diverged => 3,
    })?;
    bytes.field(context.tenant_id.as_bytes())?;
    bytes.field(context.site_id.as_bytes())?;
    bytes.field(context.actor_id.as_bytes())?;
    bytes.field(context.purpose.as_bytes())?;
    match context.point {
        RebuildPoint::Current => bytes.byte(1)?,
        RebuildPoint::RecordedThrough(timestamp) => {
            bytes.byte(2)?;
            bytes.timestamp(timestamp)?;
        }
    }
    bytes.timestamp(context.signed_at)?;
    bytes.u64(count)?;
    bytes.field(&expected_root)?;
    bytes.field(&rebuilt_root)?;
    match divergence {
        None => bytes.byte(0)?,
        Some(divergence) => {
            bytes.byte(1)?;
            bytes.field(divergence.belief_id.as_bytes())?;
            bytes.field(&divergence.stable_key_sha256)?;
            bytes.byte(match divergence.kind {
                DivergenceKind::ImmutableInputMismatch => 1,
                DivergenceKind::ProjectionOutputMismatch => 2,
                DivergenceKind::MissingCurrentBelief => 3,
                DivergenceKind::UnexpectedCurrentBelief => 4,
                DivergenceKind::CurrentProjectionMismatch => 5,
                DivergenceKind::StoredStateMismatch => 6,
            })?;
            bytes.optional_digest(divergence.expected_projection_sha256.as_ref())?;
            bytes.optional_digest(divergence.rebuilt_projection_sha256.as_ref())?;
        }
    }
    Ok(bytes.finish())
}

fn signature_preimage(report_sha256: &[u8; 32], key_id: &[u8; 16]) -> Vec<u8> {
    let mut output = Vec::with_capacity(REPORT_SIGNATURE_DOMAIN.len() + 48);
    output.extend_from_slice(REPORT_SIGNATURE_DOMAIN);
    output.extend_from_slice(report_sha256);
    output.extend_from_slice(key_id);
    output
}

fn signed_report_wire(
    payload: &[u8],
    report_sha256: &[u8; 32],
    key_id: &[u8; 16],
    signature: &[u8; 64],
) -> Result<Vec<u8>, RebuildError> {
    let mut bytes = CanonicalBytes::new(MAX_SIGNED_REPORT_BYTES);
    bytes.field(REPORT_WIRE_DOMAIN)?;
    bytes.field(payload)?;
    bytes.field(report_sha256)?;
    bytes.field(key_id)?;
    bytes.field(signature)?;
    Ok(bytes.finish())
}

struct ParsedReportPayload {
    tenant_id: Uuid,
    site_id: Uuid,
    actor_id: Uuid,
    purpose: String,
    point: RebuildPoint,
    signed_at: ExactTimestamp,
    disposition: RebuildDisposition,
    checked_belief_count: u64,
}

fn parse_report_payload(payload: &[u8]) -> Result<ParsedReportPayload, RebuildError> {
    let mut reader = CanonicalReader::new(payload);
    reader.exact_field(REPORT_PAYLOAD_DOMAIN)?;
    let disposition = match reader.byte()? {
        1 => RebuildDisposition::VerifiedCurrent,
        2 => RebuildDisposition::VerifiedHistorical,
        3 => RebuildDisposition::Diverged,
        _ => return Err(RebuildError::InvalidSignature),
    };
    let tenant_id = Uuid::from_bytes(reader.fixed_field::<16>()?);
    let site_id = Uuid::from_bytes(reader.fixed_field::<16>()?);
    let actor_id = Uuid::from_bytes(reader.fixed_field::<16>()?);
    if !is_uuid_v7(tenant_id) || !is_uuid_v7(site_id) || !is_uuid_v7(actor_id) {
        return Err(RebuildError::InvalidSignature);
    }
    let purpose_bytes = reader.field(256)?;
    if purpose_bytes.is_empty() || !purpose_bytes.iter().all(u8::is_ascii_graphic) {
        return Err(RebuildError::InvalidSignature);
    }
    let purpose = std::str::from_utf8(purpose_bytes)
        .map_err(|_| RebuildError::InvalidSignature)?
        .to_owned();
    let point = match reader.byte()? {
        1 => RebuildPoint::Current,
        2 => RebuildPoint::RecordedThrough(reader.timestamp()?),
        _ => return Err(RebuildError::InvalidSignature),
    };
    let signed_at = reader.timestamp()?;
    let checked_belief_count = reader.u64()?;
    if checked_belief_count == 0 {
        return Err(RebuildError::InvalidSignature);
    }
    let expected_root = reader.digest_field()?;
    let rebuilt_root = reader.digest_field()?;
    let has_divergence = match reader.byte()? {
        0 => false,
        1 => {
            let belief_id = Uuid::from_bytes(reader.fixed_field::<16>()?);
            if !is_uuid_v7(belief_id) {
                return Err(RebuildError::InvalidSignature);
            }
            let _stable_key_sha256 = reader.digest_field()?;
            if !(1..=6).contains(&reader.byte()?) {
                return Err(RebuildError::InvalidSignature);
            }
            reader.optional_digest()?;
            reader.optional_digest()?;
            true
        }
        _ => return Err(RebuildError::InvalidSignature),
    };
    reader.finish()?;
    let coherent = matches!(
        (disposition, point, has_divergence),
        (
            RebuildDisposition::VerifiedCurrent,
            RebuildPoint::Current,
            false
        ) | (
            RebuildDisposition::VerifiedHistorical,
            RebuildPoint::RecordedThrough(_),
            false
        ) | (RebuildDisposition::Diverged, _, true)
    );
    let verified_roots_match =
        disposition == RebuildDisposition::Diverged || expected_root == rebuilt_root;
    if !coherent || !verified_roots_match {
        return Err(RebuildError::InvalidSignature);
    }
    Ok(ParsedReportPayload {
        tenant_id,
        site_id,
        actor_id,
        purpose,
        point,
        signed_at,
        disposition,
        checked_belief_count,
    })
}

struct CanonicalReader<'a> {
    input: &'a [u8],
    cursor: usize,
}

impl<'a> CanonicalReader<'a> {
    const fn new(input: &'a [u8]) -> Self {
        Self { input, cursor: 0 }
    }

    fn exact_field(&mut self, expected: &[u8]) -> Result<(), RebuildError> {
        if self.field(expected.len())? == expected {
            Ok(())
        } else {
            Err(RebuildError::InvalidSignature)
        }
    }

    fn field(&mut self, maximum: usize) -> Result<&'a [u8], RebuildError> {
        let length = usize::try_from(u32::from_be_bytes(self.take::<4>()?))
            .map_err(|_| RebuildError::InvalidSignature)?;
        if length > maximum {
            return Err(RebuildError::InvalidSignature);
        }
        self.slice(length)
    }

    fn fixed_field<const N: usize>(&mut self) -> Result<[u8; N], RebuildError> {
        if self.field(N)?.len() != N {
            return Err(RebuildError::InvalidSignature);
        }
        let start = self.cursor - N;
        self.input[start..self.cursor]
            .try_into()
            .map_err(|_| RebuildError::InvalidSignature)
    }

    fn digest_field(&mut self) -> Result<[u8; 32], RebuildError> {
        self.fixed_field::<32>()
    }

    fn optional_digest(&mut self) -> Result<(), RebuildError> {
        match self.byte()? {
            0 => Ok(()),
            1 => self.digest_field().map(|_| ()),
            _ => Err(RebuildError::InvalidSignature),
        }
    }

    fn timestamp(&mut self) -> Result<ExactTimestamp, RebuildError> {
        let seconds = i64::from_be_bytes(self.take::<8>()?);
        let nanos = u32::from_be_bytes(self.take::<4>()?);
        ExactTimestamp::new(seconds, nanos).map_err(|_| RebuildError::InvalidSignature)
    }

    fn u64(&mut self) -> Result<u64, RebuildError> {
        Ok(u64::from_be_bytes(self.take::<8>()?))
    }

    fn byte(&mut self) -> Result<u8, RebuildError> {
        Ok(self.take::<1>()?[0])
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], RebuildError> {
        self.slice(N)?
            .try_into()
            .map_err(|_| RebuildError::InvalidSignature)
    }

    fn slice(&mut self, length: usize) -> Result<&'a [u8], RebuildError> {
        let end = self
            .cursor
            .checked_add(length)
            .ok_or(RebuildError::InvalidSignature)?;
        let value = self
            .input
            .get(self.cursor..end)
            .ok_or(RebuildError::InvalidSignature)?;
        self.cursor = end;
        Ok(value)
    }

    fn finish(self) -> Result<(), RebuildError> {
        if self.cursor == self.input.len() {
            Ok(())
        } else {
            Err(RebuildError::InvalidSignature)
        }
    }
}

struct CanonicalBytes {
    output: Vec<u8>,
    maximum: usize,
}

impl CanonicalBytes {
    fn new(maximum: usize) -> Self {
        Self {
            output: Vec::new(),
            maximum,
        }
    }

    fn field(&mut self, value: &[u8]) -> Result<(), RebuildError> {
        let length = u32::try_from(value.len()).map_err(|_| RebuildError::InputLimitExceeded)?;
        self.extend(&length.to_be_bytes())?;
        self.extend(value)
    }

    fn byte(&mut self, value: u8) -> Result<(), RebuildError> {
        self.extend(&[value])
    }

    fn u64(&mut self, value: u64) -> Result<(), RebuildError> {
        self.extend(&value.to_be_bytes())
    }

    fn timestamp(&mut self, value: ExactTimestamp) -> Result<(), RebuildError> {
        self.extend(&value.seconds().to_be_bytes())?;
        self.extend(&value.nanos().to_be_bytes())
    }

    fn optional_digest(&mut self, value: Option<&[u8; 32]>) -> Result<(), RebuildError> {
        match value {
            None => self.byte(0),
            Some(value) => {
                self.byte(1)?;
                self.field(value)
            }
        }
    }

    fn extend(&mut self, value: &[u8]) -> Result<(), RebuildError> {
        let next = self
            .output
            .len()
            .checked_add(value.len())
            .ok_or(RebuildError::InputLimitExceeded)?;
        if next > self.maximum {
            return Err(RebuildError::InputLimitExceeded);
        }
        self.output.extend_from_slice(value);
        Ok(())
    }

    fn finish(self) -> Vec<u8> {
        self.output
    }
}

fn valid_canonical(value: &[u8]) -> bool {
    !value.is_empty() && value.len() <= MAX_CANONICAL_BYTES
}

fn digest(value: &[u8]) -> [u8; 32] {
    Sha256::digest(value).into()
}

fn is_uuid_v7(value: Uuid) -> bool {
    value.get_version_num() == 7 && value.get_variant() == uuid::Variant::RFC4122
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIGNING_SEED: [u8; 32] = [0x42; 32];

    #[test]
    fn current_rebuild_matches_exact_artifacts_and_verifies_signature() {
        let revision = revision(2, b"key", b"input", b"output");
        let current = current(&revision);
        let report = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(vec![revision], vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("matching state rebuilds");

        assert_eq!(report.disposition(), RebuildDisposition::VerifiedCurrent);
        assert_eq!(report.report().checked_belief_count(), 1);
        assert_eq!(
            verify_signed_report(
                &report,
                &SigningKey::from_bytes(&SIGNING_SEED).verifying_key()
            )
            .expect("signature verifies"),
            report.report()
        );
        assert!(!report.signed_wire_v1().is_empty());
    }

    #[test]
    fn persisted_wire_verifies_to_a_minimal_receipt() {
        let revision = revision(2, b"key", b"input", b"output");
        let current = current(&revision);
        let report = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(vec![revision], vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("matching state rebuilds");

        let receipt = verify_signed_report_wire(
            report.signed_wire_v1(),
            &SigningKey::from_bytes(&SIGNING_SEED).verifying_key(),
        )
        .expect("persisted wire verifies independently");
        assert_eq!(receipt.disposition(), RebuildDisposition::VerifiedCurrent);
        assert_eq!(receipt.checked_belief_count(), 1);
        assert_eq!(receipt.report_sha256(), report.report_sha256());
        assert_eq!(receipt.key_id(), report.key_id());
        assert_eq!(receipt.tenant_id(), uuid(8));
        assert_eq!(receipt.site_id(), uuid(9));
        assert_eq!(receipt.actor_id(), uuid(10));
        assert_eq!(receipt.purpose(), "household");
        assert_eq!(receipt.point(), RebuildPoint::Current);
        assert_eq!(receipt.signed_at(), timestamp(20));
    }

    #[test]
    fn persisted_wire_verification_binds_exact_scope_and_rebuild_point() {
        let revision = revision(2, b"key", b"input", b"output");
        let current = current(&revision);
        let expected = request(RebuildPoint::Current);
        let report = rebuild_and_sign(
            &expected,
            LoadedRebuildState::new(vec![revision], vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("matching state rebuilds");
        let verifying_key = SigningKey::from_bytes(&SIGNING_SEED).verifying_key();

        assert!(
            verify_signed_report_wire_for(report.signed_wire_v1(), &verifying_key, &expected,)
                .is_ok()
        );
        assert!(matches!(
            verify_signed_report_wire_for(
                report.signed_wire_v1(),
                &verifying_key,
                &request(RebuildPoint::RecordedThrough(timestamp(20))),
            ),
            Err(RebuildError::InvalidSignature)
        ));
        let wrong_scope = RebuildRequest::new(
            ClaimStoreContext::new(uuid(8), uuid(9), uuid(10), "other")
                .expect("alternate bounded scope"),
            RebuildPoint::Current,
        );
        assert!(matches!(
            verify_signed_report_wire_for(report.signed_wire_v1(), &verifying_key, &wrong_scope,),
            Err(RebuildError::InvalidSignature)
        ));
    }

    #[test]
    fn persisted_wire_rejects_tampering_truncation_and_trailing_bytes() {
        let revision = revision(2, b"key", b"input", b"output");
        let report = rebuild_and_sign(
            &request(RebuildPoint::RecordedThrough(timestamp(10))),
            LoadedRebuildState::new(vec![revision], Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("historical state rebuilds");
        let key = SigningKey::from_bytes(&SIGNING_SEED).verifying_key();
        let mut tampered = report.signed_wire_v1().to_vec();
        let middle = tampered.len() / 2;
        tampered[middle] ^= 1;
        let mut truncated = report.signed_wire_v1().to_vec();
        truncated.pop();
        let mut extended = report.signed_wire_v1().to_vec();
        extended.push(0);

        for invalid in [&tampered, &truncated, &extended] {
            assert!(matches!(
                verify_signed_report_wire(invalid, &key),
                Err(RebuildError::InvalidSignature)
            ));
        }
    }

    #[test]
    fn persisted_wire_rejects_incoherent_point_and_disposition() {
        let revision = revision(2, b"key", b"input", b"output");
        let mut signed = rebuild_and_sign(
            &request(RebuildPoint::RecordedThrough(timestamp(10))),
            LoadedRebuildState::new(vec![revision], Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("historical state rebuilds");
        let RebuildReport::Verified(report) = &mut signed.report else {
            panic!("matching history verifies");
        };
        report.disposition = RebuildDisposition::VerifiedCurrent;
        let incoherent = sign_report(signed.report, &SigningKey::from_bytes(&SIGNING_SEED))
            .expect("incoherent payload can still be cryptographically signed");

        assert!(matches!(
            verify_signed_report_wire(
                incoherent.signed_wire_v1(),
                &SigningKey::from_bytes(&SIGNING_SEED).verifying_key(),
            ),
            Err(RebuildError::InvalidSignature)
        ));
    }

    #[test]
    fn persisted_wire_rejects_validly_signed_verified_report_with_unequal_roots() {
        let revision = revision(2, b"key", b"input", b"output");
        let current = current(&revision);
        let mut signed = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(vec![revision], vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("matching current state rebuilds");
        let RebuildReport::Verified(report) = &mut signed.report else {
            panic!("matching current state verifies");
        };
        report.rebuilt_set_sha256[0] ^= 1;
        let incoherent = sign_report(signed.report, &SigningKey::from_bytes(&SIGNING_SEED))
            .expect("incoherent roots can still be cryptographically signed");

        assert!(matches!(
            verify_signed_report_wire(
                incoherent.signed_wire_v1(),
                &SigningKey::from_bytes(&SIGNING_SEED).verifying_key(),
            ),
            Err(RebuildError::InvalidSignature)
        ));
    }

    #[test]
    fn exact_input_difference_blocks_promotion_and_names_the_belief() {
        let mut revision = revision(2, b"key", b"expected", b"output");
        revision.rebuilt_input_bytes = b"different".to_vec();
        let current = current(&revision);
        let report = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(vec![revision], vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("divergence is a signed outcome");

        let RebuildReport::Diverged(report) = report.report() else {
            panic!("mismatch must diverge");
        };
        assert_eq!(report.disposition(), RebuildDisposition::Diverged);
        assert_eq!(
            report.first_divergence().kind(),
            DivergenceKind::ImmutableInputMismatch
        );
        assert_eq!(report.first_divergence().belief_id(), uuid(2));
    }

    #[test]
    fn exact_output_difference_blocks_promotion() {
        let mut revision = revision(2, b"key", b"input", b"expected");
        revision.rebuilt_output_bytes = b"different".to_vec();
        let current = current(&revision);
        let report = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(vec![revision], vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("divergence is a signed outcome");

        let RebuildReport::Diverged(report) = report.report() else {
            panic!("mismatch must diverge");
        };
        assert_eq!(
            report.first_divergence().kind(),
            DivergenceKind::ProjectionOutputMismatch
        );
        assert_ne!(report.expected_set_sha256(), report.rebuilt_set_sha256());
    }

    #[test]
    fn first_divergence_orders_by_exact_key_not_stored_digest() {
        let mut later = revision(2, b"z-key", b"input", b"output");
        let mut earlier = revision(3, b"a-key", b"input", b"output");
        later.stable_key_sha256 = [7; 32];
        earlier.stable_key_sha256 = [7; 32];
        let report = rebuild_and_sign(
            &request(RebuildPoint::RecordedThrough(timestamp(10))),
            LoadedRebuildState::new(vec![later, earlier], Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("hash collision is handled by exact key bytes");

        let RebuildReport::Diverged(report) = report.report() else {
            panic!("corrupt key digests must diverge");
        };
        assert_eq!(report.first_divergence().belief_id(), uuid(3));
    }

    #[test]
    fn historical_match_is_verified_but_never_promotion_eligible() {
        let revision = revision(2, b"key", b"input", b"output");
        let report = rebuild_and_sign(
            &request(RebuildPoint::RecordedThrough(timestamp(10))),
            LoadedRebuildState::new(vec![revision], Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("historical state rebuilds");

        assert_eq!(report.disposition(), RebuildDisposition::VerifiedHistorical);
    }

    #[test]
    fn duplicate_exact_keys_are_rejected_even_when_stored_hashes_differ() {
        let first = revision(2, b"same-key", b"input", b"output");
        let mut second = revision(3, b"same-key", b"input", b"output");
        second.stable_key_sha256 = [0xff; 32];

        let result = rebuild_and_sign(
            &request(RebuildPoint::RecordedThrough(timestamp(10))),
            LoadedRebuildState::new(vec![first, second], Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        );

        assert!(matches!(result, Err(RebuildError::InvalidStoredState)));
    }

    #[test]
    fn empty_or_hidden_scope_cannot_produce_a_verified_report() {
        let result = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(Vec::new(), Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        );

        assert!(matches!(
            result,
            Err(RebuildError::ImmutableInputUnavailable)
        ));
    }

    #[test]
    fn orphaned_current_without_history_is_a_signed_divergence() {
        let revision = revision(2, b"key", b"input", b"output");
        let current = current(&revision);
        let report = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(Vec::new(), vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("orphaned current state is a reportable divergence");

        let RebuildReport::Diverged(report) = report.report() else {
            panic!("orphaned current state must diverge");
        };
        assert_eq!(report.checked_belief_count(), 1);
        assert_eq!(
            report.first_divergence().kind(),
            DivergenceKind::UnexpectedCurrentBelief
        );
    }

    #[test]
    fn safe_stored_preflight_mismatch_is_signed_and_names_the_belief() {
        let revision = ImmutableRevision::stored_mismatch(
            uuid(2),
            uuid(34),
            1,
            b"key".to_vec(),
            digest(b"key"),
            b"input".to_vec(),
            digest(b"input"),
            b"output".to_vec(),
            digest(b"output"),
        )
        .expect("bounded stored mismatch");
        let signed = rebuild_and_sign(
            &request(RebuildPoint::RecordedThrough(timestamp(10))),
            LoadedRebuildState::new(vec![revision], Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("stored mismatch is a signed outcome");

        let RebuildReport::Diverged(report) = signed.report() else {
            panic!("stored mismatch must diverge");
        };
        assert_eq!(report.first_divergence().belief_id(), uuid(2));
        assert_eq!(
            report.first_divergence().kind(),
            DivergenceKind::StoredStateMismatch
        );
        verify_signed_report_wire(
            signed.signed_wire_v1(),
            &SigningKey::from_bytes(&SIGNING_SEED).verifying_key(),
        )
        .expect("stored divergence wire verifies");
    }

    #[test]
    fn tampered_signed_payload_is_rejected() {
        let revision = revision(2, b"key", b"input", b"output");
        let mut report = rebuild_and_sign(
            &request(RebuildPoint::RecordedThrough(timestamp(10))),
            LoadedRebuildState::new(vec![revision], Vec::new()),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("historical state rebuilds");
        report.canonical_v1_bytes[0] ^= 1;

        assert!(matches!(
            verify_signed_report(
                &report,
                &SigningKey::from_bytes(&SIGNING_SEED).verifying_key()
            ),
            Err(RebuildError::InvalidSignature)
        ));
    }

    #[test]
    fn debug_never_exposes_scope_hash_or_signature_material() {
        let revision = revision(2, b"secret-key", b"secret-input", b"secret-output");
        let current = current(&revision);
        let report = rebuild_and_sign(
            &request(RebuildPoint::Current),
            LoadedRebuildState::new(vec![revision], vec![current]),
            &SigningKey::from_bytes(&SIGNING_SEED),
            timestamp(20),
        )
        .expect("matching state rebuilds");
        let debug = format!("{report:?}");

        for secret in ["household", "secret-key", "secret-input", "secret-output"] {
            assert!(!debug.contains(secret));
        }
        assert!(!debug.contains(&hex(report.signature())));
        assert!(!debug.contains(&hex(report.report_sha256())));
    }

    fn request(point: RebuildPoint) -> RebuildRequest {
        RebuildRequest::new(
            ClaimStoreContext::new(uuid(8), uuid(9), uuid(10), "household").expect("valid context"),
            point,
        )
    }

    fn revision(seed: u8, key: &[u8], input: &[u8], output: &[u8]) -> ImmutableRevision {
        ImmutableRevision::new(
            uuid(seed),
            uuid(seed + 32),
            1,
            key.to_vec(),
            digest(key),
            input.to_vec(),
            digest(input),
            input.to_vec(),
            output.to_vec(),
            digest(output),
            output.to_vec(),
        )
        .expect("valid immutable revision")
    }

    fn current(revision: &ImmutableRevision) -> CurrentProjection {
        CurrentProjection::new(
            revision.belief_id,
            revision.belief_history_id,
            revision.projection_revision,
            revision.stable_key_bytes.clone(),
            revision.stable_key_sha256,
            revision.expected_output_bytes.clone(),
            revision.expected_output_sha256,
        )
        .expect("valid current projection")
    }

    fn timestamp(seconds: i64) -> ExactTimestamp {
        ExactTimestamp::new(seconds, 123_456_789).expect("exact timestamp")
    }

    fn uuid(seed: u8) -> Uuid {
        let mut bytes = [0_u8; 16];
        bytes[0] = seed;
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        Uuid::from_bytes(bytes)
    }

    fn hex(value: &[u8]) -> String {
        use std::fmt::Write as _;
        value.iter().fold(String::new(), |mut output, byte| {
            write!(output, "{byte:02x}").expect("String write cannot fail");
            output
        })
    }
}
