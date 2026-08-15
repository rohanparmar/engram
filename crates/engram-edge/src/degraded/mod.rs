//! Conservative in-process projection of typed Edge health facts.

use std::num::NonZeroU64;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use tokio::sync::watch;

/// Canonical Edge degraded modes, ordered from least to most restrictive.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DegradedMode {
    /// Every configured required input is explicitly healthy.
    Normal,
    /// The Hub is unavailable while local durable memory remains healthy.
    OfflineReady,
    /// Independent verification is required before memory supports action.
    VerifyOnly,
    /// Protected effects must abstain or deny.
    AbstainProtected,
    /// Memory-dependent behavior and new canonical writes are refused.
    SafeStopMemory,
}

impl DegradedMode {
    /// Every canonical mode in increasing severity order.
    pub const ALL: [Self; 5] = [
        Self::Normal,
        Self::OfflineReady,
        Self::VerifyOnly,
        Self::AbstainProtected,
        Self::SafeStopMemory,
    ];

    /// Stable uppercase mode code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::OfflineReady => "OFFLINE_READY",
            Self::VerifyOnly => "VERIFY_ONLY",
            Self::AbstainProtected => "ABSTAIN_PROTECTED",
            Self::SafeStopMemory => "SAFE_STOP_MEMORY",
        }
    }
}

const POLICY: u8 = 1 << 0;
const AUTHORITY: u8 = 1 << 1;
const MODELS: u8 = 1 << 2;
const CALIBRATION: u8 = 1 << 3;
const EVIDENCE: u8 = 1 << 4;
const CLOCK: u8 = 1 << 5;
const SENSORS: u8 = 1 << 6;

const HUB_INTEGRITY: u16 = 1 << 0;
const DURABLE_MEMORY_INTEGRITY: u16 = 1 << 1;
const POLICY_INTEGRITY: u16 = 1 << 2;
const AUTHORITY_INTEGRITY: u16 = 1 << 3;
const MODELS_INTEGRITY: u16 = 1 << 4;
const CALIBRATION_INTEGRITY: u16 = 1 << 5;
const EVIDENCE_INTEGRITY: u16 = 1 << 6;
const CLOCK_INTEGRITY: u16 = 1 << 7;
const SENSORS_INTEGRITY: u16 = 1 << 8;
const STATE_MACHINE_INTEGRITY: u16 = 1 << 9;
const GENERATION_OVERFLOW_INTEGRITY: u16 = 1 << 15;

/// Configurable health inputs beyond always-required local durability and
/// state-machine integrity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigurableInput {
    /// Deterministic policy input.
    Policy,
    /// Current scoped Authority input.
    Authority,
    /// Required model packages.
    RequiredModels,
    /// Current calibration.
    Calibration,
    /// Required Evidence availability.
    RequiredEvidence,
    /// Trusted clock bounds.
    Clock,
    /// Required sensor availability.
    RequiredSensors,
}

impl ConfigurableInput {
    const fn bit(self) -> u8 {
        match self {
            Self::Policy => POLICY,
            Self::Authority => AUTHORITY,
            Self::RequiredModels => MODELS,
            Self::Calibration => CALIBRATION,
            Self::RequiredEvidence => EVIDENCE,
            Self::Clock => CLOCK,
            Self::RequiredSensors => SENSORS,
        }
    }
}

/// Configuration for one degraded-mode reducer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DegradedConfig {
    required: u8,
    independent_verification: u8,
    protected_actions: bool,
    reason_floors: Vec<ReasonFloor>,
}

impl DegradedConfig {
    /// Declares the current ingestion-only daemon capability.
    #[must_use]
    pub fn capture_only() -> Self {
        Self {
            required: 0,
            independent_verification: 0,
            protected_actions: false,
            reason_floors: Vec::new(),
        }
    }

    /// Declares protected actions plus any additional required and independent
    /// verification inputs. Policy, Authority, and clock are always required.
    #[must_use]
    pub fn protected_actions(
        additional_required: impl IntoIterator<Item = ConfigurableInput>,
        independent_verification: impl IntoIterator<Item = ConfigurableInput>,
    ) -> Self {
        Self {
            required: POLICY | AUTHORITY | CLOCK | input_bits(additional_required),
            independent_verification: input_bits(independent_verification),
            protected_actions: true,
            reason_floors: Vec::new(),
        }
    }

    /// Adds upward-only mode floors for selected stable reasons.
    #[must_use]
    pub fn with_reason_floors(mut self, floors: impl IntoIterator<Item = ReasonFloor>) -> Self {
        self.reason_floors = floors.into_iter().collect();
        self
    }
}

fn input_bits(inputs: impl IntoIterator<Item = ConfigurableInput>) -> u8 {
    inputs
        .into_iter()
        .fold(0, |configured, input| configured | input.bit())
}

/// A monotonic fact revision owned by one health producer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HealthFact<T> {
    /// Producer-local monotonic revision.
    pub revision: NonZeroU64,
    /// Health value at that revision.
    pub state: T,
}

/// Authenticated Hub reachability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HubSyncHealth {
    /// The authenticated Hub is currently reachable.
    AuthenticatedReachable,
    /// No authenticated Hub connection is currently available.
    Disconnected,
}

/// Local ledger and queue durability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DurableMemoryHealth {
    /// The local durable path is healthy.
    Healthy,
    /// Storage pressure permits metadata-only capture.
    Constrained,
    /// Storage pressure is critical.
    Critical,
    /// The local durable path is unavailable.
    Unavailable,
    /// The local durable path is corrupt.
    Corrupt,
}

/// Deterministic policy health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolicyHealth {
    /// A current signed policy is loaded.
    Current,
    /// Required policy is missing or untrusted.
    Missing,
    /// The loaded policy is stale.
    Stale,
    /// The policy failed trust validation.
    Untrusted,
}

/// Scoped Authority health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorityHealth {
    /// Current scoped Authority is available.
    Current,
    /// Required Authority is missing or untrusted.
    Missing,
    /// Authority is stale.
    Stale,
    /// Authority has expired.
    Expired,
    /// Authority failed trust validation.
    Untrusted,
}

/// Required model health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequiredModelHealth {
    /// Every required model is current and available.
    Current,
    /// A required model is missing.
    Missing,
    /// A required model is stale.
    Stale,
    /// A required model is unavailable.
    Unavailable,
}

/// Calibration health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CalibrationHealth {
    /// Calibration is current.
    Current,
    /// Calibration is missing.
    Missing,
    /// Calibration is stale.
    Stale,
}

/// Required Evidence health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequiredEvidenceHealth {
    /// Required Evidence is current and available.
    Current,
    /// Required Evidence is missing.
    Missing,
    /// Required Evidence is stale.
    Stale,
    /// Required Evidence is unavailable.
    Unavailable,
}

/// Clock-bound health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClockHealth {
    /// Source clock uncertainty is within configured bounds.
    WithinBounds,
    /// Source clock uncertainty exceeds configured bounds.
    Uncertain,
}

/// Required sensor health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequiredSensorHealth {
    /// Every required sensor is current and available.
    Current,
    /// A required sensor is missing.
    Missing,
    /// A required sensor is stale.
    Stale,
    /// A required sensor is unavailable.
    Unavailable,
}

/// Reducer and state-machine integrity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateMachineHealth {
    /// State-machine invariants are healthy.
    Healthy,
    /// One or more state-machine invariants are violated.
    InvariantViolation,
}

/// One typed update to a fixed health slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HealthUpdate {
    /// Hub/synchronization health.
    HubSync(HealthFact<HubSyncHealth>),
    /// Local ledger and queue health.
    DurableMemory(HealthFact<DurableMemoryHealth>),
    /// Deterministic policy health.
    Policy(HealthFact<PolicyHealth>),
    /// Current scoped Authority health.
    Authority(HealthFact<AuthorityHealth>),
    /// Required model health.
    RequiredModels(HealthFact<RequiredModelHealth>),
    /// Calibration health.
    Calibration(HealthFact<CalibrationHealth>),
    /// Required Evidence health.
    RequiredEvidence(HealthFact<RequiredEvidenceHealth>),
    /// Trusted-clock health.
    Clock(HealthFact<ClockHealth>),
    /// Required sensor health.
    RequiredSensors(HealthFact<RequiredSensorHealth>),
    /// Reducer/state-machine integrity.
    StateMachine(HealthFact<StateMachineHealth>),
}

/// Stable reason codes in their canonical presentation order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DegradedReason {
    /// No authenticated Hub connection is available.
    HubDisconnected,
    /// Required policy is missing or untrusted.
    PolicyMissing,
    /// Required policy is stale.
    PolicyStale,
    /// Current scoped Authority is missing or untrusted.
    AuthorityMissing,
    /// Authority is stale or expired.
    AuthorityStale,
    /// A required model is unavailable or not current.
    RequiredModelUnavailable,
    /// Calibration is missing or stale.
    CalibrationStale,
    /// Required Evidence is unavailable or not current.
    EvidenceUnavailable,
    /// Clock uncertainty exceeds configured bounds.
    ClockUncertain,
    /// Storage pressure requires metadata-only capture.
    StorageConstrained,
    /// Durable storage cannot safely accept canonical writes.
    StorageCritical,
    /// A required sensor is unavailable or not current.
    SensorUnavailable,
    /// A reducer or producer invariant was violated.
    StateInvariantViolation,
}

impl DegradedReason {
    /// Every stable reason in canonical presentation order.
    pub const ALL: [Self; 13] = [
        Self::HubDisconnected,
        Self::PolicyMissing,
        Self::PolicyStale,
        Self::AuthorityMissing,
        Self::AuthorityStale,
        Self::RequiredModelUnavailable,
        Self::CalibrationStale,
        Self::EvidenceUnavailable,
        Self::ClockUncertain,
        Self::StorageConstrained,
        Self::StorageCritical,
        Self::SensorUnavailable,
        Self::StateInvariantViolation,
    ];

    /// Stable uppercase reason code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::HubDisconnected => "HUB_DISCONNECTED",
            Self::PolicyMissing => "POLICY_MISSING",
            Self::PolicyStale => "POLICY_STALE",
            Self::AuthorityMissing => "AUTHORITY_MISSING",
            Self::AuthorityStale => "AUTHORITY_STALE",
            Self::RequiredModelUnavailable => "REQUIRED_MODEL_UNAVAILABLE",
            Self::CalibrationStale => "CALIBRATION_STALE",
            Self::EvidenceUnavailable => "EVIDENCE_UNAVAILABLE",
            Self::ClockUncertain => "CLOCK_UNCERTAIN",
            Self::StorageConstrained => "STORAGE_CONSTRAINED",
            Self::StorageCritical => "STORAGE_CRITICAL",
            Self::SensorUnavailable => "SENSOR_UNAVAILABLE",
            Self::StateInvariantViolation => "STATE_INVARIANT_VIOLATION",
        }
    }

    /// Stable explicit recovery condition.
    #[must_use]
    pub const fn recovery_condition(self) -> &'static str {
        match self {
            Self::HubDisconnected => "RESTORE_AUTHENTICATED_HUB",
            Self::PolicyMissing | Self::PolicyStale => "LOAD_CURRENT_SIGNED_POLICY",
            Self::AuthorityMissing | Self::AuthorityStale => "REAUTHORIZE",
            Self::RequiredModelUnavailable => "RESTORE_REQUIRED_MODEL",
            Self::CalibrationStale => "RECALIBRATE",
            Self::EvidenceUnavailable => "RESTORE_REQUIRED_EVIDENCE",
            Self::ClockUncertain => "RESTORE_TRUSTED_CLOCK",
            Self::StorageConstrained => "RELIEVE_STORAGE_PRESSURE",
            Self::StorageCritical => "REPAIR_STORAGE_PRESERVE_LEDGER",
            Self::SensorUnavailable => "RESTORE_REQUIRED_SENSOR",
            Self::StateInvariantViolation => "REPAIR_STATE_PRESERVE_HISTORY",
        }
    }

    /// Bounded static operator instruction with no dynamic values.
    #[must_use]
    pub const fn operator_guidance(self) -> &'static str {
        match self {
            Self::HubDisconnected => {
                "Restore the authenticated Hub path; do not infer permission from reconnect."
            }
            Self::PolicyMissing => "Load and validate a current signed policy bundle.",
            Self::PolicyStale => "Replace the stale policy with a current validated bundle.",
            Self::AuthorityMissing => {
                "Obtain current scoped Authority through its owning workflow."
            }
            Self::AuthorityStale => "Reauthorize against the current Authority epoch.",
            Self::RequiredModelUnavailable => {
                "Restore the pinned required model or keep independent verification."
            }
            Self::CalibrationStale => "Restore current validated calibration.",
            Self::EvidenceUnavailable => {
                "Restore the required Evidence path or abstain when verification is unavailable."
            }
            Self::ClockUncertain => {
                "Restore trusted clock bounds and explicitly report them healthy."
            }
            Self::StorageConstrained => {
                "Relieve pressure without deleting canonical history; use metadata-only capture."
            }
            Self::StorageCritical => {
                "Repair storage while preserving the ledger; do not create canonical writes."
            }
            Self::SensorUnavailable => {
                "Restore the required sensor or use approved independent verification."
            }
            Self::StateInvariantViolation => {
                "Repair the violated invariant while preserving durable history."
            }
        }
    }
}

/// One configured upward-only reason floor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReasonFloor {
    /// Stable reason whose floor is raised.
    pub reason: DegradedReason,
    /// Configured minimum mode.
    pub minimum_mode: DegradedMode,
}

/// One active reason and its effective minimum mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActiveReason {
    /// Stable reason identity.
    pub reason: DegradedReason,
    /// Effective minimum mode for this reason.
    pub minimum_mode: DegradedMode,
}

/// Restriction on new durable capture.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DurableCapturePosture {
    /// Normal admission rules apply.
    NoAdditionalRestriction,
    /// Only metadata capture is permitted.
    MetadataOnly,
    /// No new canonical write is permitted.
    RefuseNewCanonicalWrites,
}

impl DurableCapturePosture {
    /// Stable uppercase posture code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoAdditionalRestriction => "NO_ADDITIONAL_RESTRICTION",
            Self::MetadataOnly => "METADATA_ONLY",
            Self::RefuseNewCanonicalWrites => "REFUSE_NEW_CANONICAL_WRITES",
        }
    }
}

/// Restriction on memory reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryReadPosture {
    /// Normal read rules apply.
    NoAdditionalRestriction,
    /// Memory-dependent behavior is refused.
    RefuseMemoryDependent,
}

impl MemoryReadPosture {
    /// Stable uppercase posture code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoAdditionalRestriction => "NO_ADDITIONAL_RESTRICTION",
            Self::RefuseMemoryDependent => "REFUSE_MEMORY_DEPENDENT",
        }
    }
}

/// Restriction on verification behavior.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VerificationPosture {
    /// No verification capability is configured.
    NotConfigured,
    /// Normal verification rules apply.
    NoAdditionalRestriction,
    /// Independent verification is required.
    Required,
    /// Required verification is unavailable.
    Unavailable,
    /// Memory-dependent verification is refused.
    RefuseMemoryDependent,
}

impl VerificationPosture {
    /// Stable uppercase posture code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotConfigured => "NOT_CONFIGURED",
            Self::NoAdditionalRestriction => "NO_ADDITIONAL_RESTRICTION",
            Self::Required => "REQUIRED",
            Self::Unavailable => "UNAVAILABLE",
            Self::RefuseMemoryDependent => "REFUSE_MEMORY_DEPENDENT",
        }
    }
}

/// Restriction on protected actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProtectedActionPosture {
    /// No protected-action capability is configured.
    NotConfigured,
    /// Normal policy, Authority, and commit-time rules apply.
    NoAdditionalRestriction,
    /// Only explicitly offline-capable protected work may proceed.
    OfflineCapableOnly,
    /// Independent verification is required.
    IndependentVerificationRequired,
    /// Protected work must abstain or deny.
    AbstainOrDeny,
    /// Memory-dependent protected work is refused.
    RefuseMemoryDependent,
}

impl ProtectedActionPosture {
    /// Stable uppercase posture code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotConfigured => "NOT_CONFIGURED",
            Self::NoAdditionalRestriction => "NO_ADDITIONAL_RESTRICTION",
            Self::OfflineCapableOnly => "OFFLINE_CAPABLE_ONLY",
            Self::IndependentVerificationRequired => "INDEPENDENT_VERIFICATION_REQUIRED",
            Self::AbstainOrDeny => "ABSTAIN_OR_DENY",
            Self::RefuseMemoryDependent => "REFUSE_MEMORY_DEPENDENT",
        }
    }
}

/// Restriction-only operational envelope derived from the active reasons.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperationalEnvelope {
    /// Durable-capture restriction.
    pub durable_capture: DurableCapturePosture,
    /// Memory-read restriction.
    pub memory_reads: MemoryReadPosture,
    /// Verification restriction.
    pub verification: VerificationPosture,
    /// Protected-action restriction.
    pub protected_actions: ProtectedActionPosture,
}

/// Stable component-health projection used by local health surfaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentHealth {
    /// The input is outside the declared capability.
    NotRequired,
    /// A required producer has not reported yet.
    Unknown,
    /// The component is healthy.
    Healthy,
    /// An authenticated connection is active.
    Connected,
    /// No authenticated connection is active.
    Disconnected,
    /// Storage is constrained.
    Constrained,
    /// Storage is critical.
    Critical,
    /// A component is unavailable.
    Unavailable,
    /// Durable state is corrupt.
    Corrupt,
    /// A versioned input is current.
    Current,
    /// A required input is missing.
    Missing,
    /// A required input is stale.
    Stale,
    /// An input failed trust validation.
    Untrusted,
    /// Clock uncertainty exceeds configured bounds.
    Uncertain,
    /// Authority has expired.
    Expired,
    /// A producer or reducer invariant is violated.
    InvariantViolation,
}

impl ComponentHealth {
    /// Stable uppercase component-health code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotRequired => "NOT_REQUIRED",
            Self::Unknown => "UNKNOWN",
            Self::Healthy => "HEALTHY",
            Self::Connected => "CONNECTED",
            Self::Disconnected => "DISCONNECTED",
            Self::Constrained => "CONSTRAINED",
            Self::Critical => "CRITICAL",
            Self::Unavailable => "UNAVAILABLE",
            Self::Corrupt => "CORRUPT",
            Self::Current => "CURRENT",
            Self::Missing => "MISSING",
            Self::Stale => "STALE",
            Self::Untrusted => "UNTRUSTED",
            Self::Uncertain => "UNCERTAIN",
            Self::Expired => "EXPIRED",
            Self::InvariantViolation => "INVARIANT_VIOLATION",
        }
    }
}

/// Fixed component slots projected from the reducer's current facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentSnapshot {
    /// Hub and synchronization health.
    pub hub_sync: ComponentHealth,
    /// Local ledger and queue durability.
    pub durable_memory: ComponentHealth,
    /// Deterministic policy health.
    pub policy: ComponentHealth,
    /// Scoped Authority health.
    pub authority: ComponentHealth,
    /// Required model health.
    pub required_models: ComponentHealth,
    /// Calibration health.
    pub calibration: ComponentHealth,
    /// Required Evidence health.
    pub required_evidence: ComponentHealth,
    /// Trusted-clock health.
    pub clock: ComponentHealth,
    /// Required sensor health.
    pub required_sensors: ComponentHealth,
    /// Reducer/state-machine health.
    pub state_machine: ComponentHealth,
}

/// Immutable degraded-mode projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DegradedSnapshot {
    /// Number of applied semantic changes in this process.
    pub generation: u64,
    /// Most restrictive active mode.
    pub mode: DegradedMode,
    /// Whether the declared local capability can safely be served.
    pub ready: bool,
    /// Every active reason in deterministic canonical order.
    pub reasons: Box<[ActiveReason]>,
    /// Restriction-only operational envelope.
    pub envelope: OperationalEnvelope,
    /// Every fixed component slot and its exact current health.
    pub components: ComponentSnapshot,
}

/// Observable result of one update.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transition {
    /// How the reducer classified this producer fact.
    pub disposition: UpdateDisposition,
    /// Projection immediately before the update.
    pub previous: DegradedSnapshot,
    /// Projection immediately after the update.
    pub current: DegradedSnapshot,
}

/// Stable classification of one producer update.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateDisposition {
    /// A new monotonic fact was applied.
    Applied,
    /// The identical fact was already current.
    Unchanged,
    /// The fact revision was older than the current source revision.
    Replayed,
    /// The fact disagreed with the current value at the same revision.
    Contradictory,
}

/// Invalid degraded-mode configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DegradedConfigError {
    /// The same reason has more than one configured floor.
    DuplicateReasonFloor,
    /// A configured floor attempts to weaken a mandatory safety floor.
    ReasonFloorWeakened,
}

impl DegradedConfigError {
    /// Stable machine-readable error code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::DuplicateReasonFloor => "DUPLICATE_REASON_FLOOR",
            Self::ReasonFloorWeakened => "REASON_FLOOR_WEAKENED",
        }
    }
}

impl std::fmt::Display for DegradedConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for DegradedConfigError {}

#[derive(Clone, Debug, Default)]
struct Inner {
    config: DegradedConfig,
    generation: u64,
    hub: Option<HealthFact<HubSyncHealth>>,
    durable_memory: Option<HealthFact<DurableMemoryHealth>>,
    policy: Option<HealthFact<PolicyHealth>>,
    authority: Option<HealthFact<AuthorityHealth>>,
    models: Option<HealthFact<RequiredModelHealth>>,
    calibration: Option<HealthFact<CalibrationHealth>>,
    evidence: Option<HealthFact<RequiredEvidenceHealth>>,
    clock: Option<HealthFact<ClockHealth>>,
    sensors: Option<HealthFact<RequiredSensorHealth>>,
    state_machine: Option<HealthFact<StateMachineHealth>>,
    integrity_faults: u16,
}

/// Cloneable owner of the fixed-slot degraded-mode reducer.
#[derive(Clone, Debug)]
pub struct DegradedModes {
    inner: Arc<Mutex<Inner>>,
    memory_operation_fence: Arc<RwLock<()>>,
    memory_read_signal: watch::Sender<MemoryReadSignal>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MemoryReadSignal {
    allowed: bool,
    stop_generation: u64,
}

impl MemoryReadSignal {
    pub(crate) const fn allowed(self) -> bool {
        self.allowed
    }

    pub(crate) const fn stop_generation(self) -> u64 {
        self.stop_generation
    }
}

impl DegradedModes {
    /// Starts fail-closed with every required health fact unknown.
    ///
    /// # Errors
    ///
    /// Returns a configuration error when capability requirements are invalid.
    pub fn start(config: DegradedConfig) -> Result<Self, DegradedConfigError> {
        validate_config(&config)?;
        let inner = Inner {
            config,
            ..Inner::default()
        };
        let reads_allowed =
            snapshot(&inner).envelope.memory_reads == MemoryReadPosture::NoAdditionalRestriction;
        let (memory_read_signal, _) = watch::channel(MemoryReadSignal {
            allowed: reads_allowed,
            stop_generation: 0,
        });
        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
            memory_operation_fence: Arc::new(RwLock::new(())),
            memory_read_signal,
        })
    }

    /// Applies one typed health fact and returns immutable before/after views.
    #[must_use]
    pub fn update(&self, update: HealthUpdate) -> Transition {
        let mut inner = self.lock();
        let mut projected = inner.clone();
        let preview = apply_update(&mut projected, update);
        if !newly_restricts_memory_operations(&preview.previous, &preview.current) {
            return self.apply_update_and_publish(&mut inner, update);
        }
        drop(inner);

        let _transition_guard = self
            .memory_operation_fence
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut inner = self.lock();
        self.apply_update_and_publish(&mut inner, update)
    }

    /// Returns one immutable projection without performing I/O.
    #[must_use]
    pub fn snapshot(&self) -> DegradedSnapshot {
        snapshot(&self.lock())
    }

    pub(crate) fn with_canonical_write_admission<T>(
        &self,
        operation: impl FnOnce() -> T,
    ) -> Option<T> {
        let _admission_guard = self
            .memory_operation_fence
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let admitted = self.snapshot().envelope.durable_capture
            == DurableCapturePosture::NoAdditionalRestriction;
        admitted.then(operation)
    }

    pub(crate) fn with_memory_read_admission<T>(&self, operation: impl FnOnce() -> T) -> Option<T> {
        let _admission_guard = self
            .memory_operation_fence
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let admitted =
            self.snapshot().envelope.memory_reads == MemoryReadPosture::NoAdditionalRestriction;
        admitted.then(operation)
    }

    pub(crate) fn subscribe_memory_read_signal(&self) -> watch::Receiver<MemoryReadSignal> {
        self.memory_read_signal.subscribe()
    }

    fn apply_update_and_publish(&self, inner: &mut Inner, update: HealthUpdate) -> Transition {
        let transition = apply_update(inner, update);
        let allowed =
            transition.current.envelope.memory_reads == MemoryReadPosture::NoAdditionalRestriction;
        let newly_stopped = transition.previous.envelope.memory_reads
            == MemoryReadPosture::NoAdditionalRestriction
            && transition.current.envelope.memory_reads == MemoryReadPosture::RefuseMemoryDependent;
        self.memory_read_signal.send_if_modified(|current| {
            let stop_generation = if newly_stopped {
                current.stop_generation.saturating_add(1)
            } else {
                current.stop_generation
            };
            let next = MemoryReadSignal {
                allowed,
                stop_generation,
            };
            let changed = *current != next;
            *current = next;
            changed
        });
        transition
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn newly_restricts_memory_operations(
    previous: &DegradedSnapshot,
    current: &DegradedSnapshot,
) -> bool {
    let durable_capture = matches!(
        (
            previous.envelope.durable_capture,
            current.envelope.durable_capture,
        ),
        (
            DurableCapturePosture::NoAdditionalRestriction,
            DurableCapturePosture::MetadataOnly | DurableCapturePosture::RefuseNewCanonicalWrites,
        ) | (
            DurableCapturePosture::MetadataOnly,
            DurableCapturePosture::RefuseNewCanonicalWrites,
        )
    );
    let memory_reads = previous.envelope.memory_reads == MemoryReadPosture::NoAdditionalRestriction
        && current.envelope.memory_reads == MemoryReadPosture::RefuseMemoryDependent;
    durable_capture || memory_reads
}

fn apply_update(inner: &mut Inner, update: HealthUpdate) -> Transition {
    let previous = snapshot(inner);
    let faults_before = inner.integrity_faults;
    let disposition = apply_health_update(inner, update);
    if disposition == UpdateDisposition::Applied || inner.integrity_faults != faults_before {
        match inner.generation.checked_add(1) {
            Some(generation) => inner.generation = generation,
            None => inner.integrity_faults |= GENERATION_OVERFLOW_INTEGRITY,
        }
    }
    let current = snapshot(inner);
    Transition {
        disposition,
        previous,
        current,
    }
}

fn apply_health_update(inner: &mut Inner, update: HealthUpdate) -> UpdateDisposition {
    match update {
        HealthUpdate::HubSync(fact) => apply_fact(
            &mut inner.hub,
            fact,
            HUB_INTEGRITY,
            fact.state == HubSyncHealth::AuthenticatedReachable,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::DurableMemory(fact) => apply_fact(
            &mut inner.durable_memory,
            fact,
            DURABLE_MEMORY_INTEGRITY,
            fact.state == DurableMemoryHealth::Healthy,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::Policy(fact) => apply_fact(
            &mut inner.policy,
            fact,
            POLICY_INTEGRITY,
            fact.state == PolicyHealth::Current,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::Authority(fact) => apply_fact(
            &mut inner.authority,
            fact,
            AUTHORITY_INTEGRITY,
            fact.state == AuthorityHealth::Current,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::RequiredModels(fact) => apply_fact(
            &mut inner.models,
            fact,
            MODELS_INTEGRITY,
            fact.state == RequiredModelHealth::Current,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::Calibration(fact) => apply_fact(
            &mut inner.calibration,
            fact,
            CALIBRATION_INTEGRITY,
            fact.state == CalibrationHealth::Current,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::RequiredEvidence(fact) => apply_fact(
            &mut inner.evidence,
            fact,
            EVIDENCE_INTEGRITY,
            fact.state == RequiredEvidenceHealth::Current,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::Clock(fact) => apply_fact(
            &mut inner.clock,
            fact,
            CLOCK_INTEGRITY,
            fact.state == ClockHealth::WithinBounds,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::RequiredSensors(fact) => apply_fact(
            &mut inner.sensors,
            fact,
            SENSORS_INTEGRITY,
            fact.state == RequiredSensorHealth::Current,
            &mut inner.integrity_faults,
        ),
        HealthUpdate::StateMachine(fact) => apply_fact(
            &mut inner.state_machine,
            fact,
            STATE_MACHINE_INTEGRITY,
            fact.state == StateMachineHealth::Healthy,
            &mut inner.integrity_faults,
        ),
    }
}

fn snapshot(inner: &Inner) -> DegradedSnapshot {
    let reasons = collect_reasons(inner);
    let mode = reasons
        .iter()
        .map(|reason| reason.minimum_mode)
        .max()
        .unwrap_or(DegradedMode::Normal);
    let envelope = operational_envelope(inner, mode, &reasons);
    let components = component_snapshot(inner);
    DegradedSnapshot {
        generation: inner.generation,
        mode,
        ready: mode != DegradedMode::SafeStopMemory,
        reasons: reasons.into_boxed_slice(),
        envelope,
        components,
    }
}

fn collect_reasons(inner: &Inner) -> Vec<ActiveReason> {
    let verification_available = independent_verification_available(inner);
    let conditional_floor = if verification_available {
        DegradedMode::VerifyOnly
    } else {
        DegradedMode::AbstainProtected
    };
    let mut reasons = Vec::with_capacity(13);
    append_access_reasons(inner, &mut reasons);
    append_conditional_reasons(inner, conditional_floor, &mut reasons);
    append_memory_reasons(inner, conditional_floor, &mut reasons);
    reasons
}

fn append_access_reasons(inner: &Inner, reasons: &mut Vec<ActiveReason>) {
    if !matches!(
        inner.hub,
        Some(HealthFact {
            state: HubSyncHealth::AuthenticatedReachable,
            ..
        })
    ) {
        push_reason(
            reasons,
            DegradedReason::HubDisconnected,
            effective_floor(
                &inner.config,
                DegradedReason::HubDisconnected,
                DegradedMode::OfflineReady,
            ),
        );
    }
    if configured(inner, POLICY) {
        match inner.policy.map(|fact| fact.state) {
            Some(PolicyHealth::Current) => {}
            Some(PolicyHealth::Stale) => push_reason(
                reasons,
                DegradedReason::PolicyStale,
                effective_floor(
                    &inner.config,
                    DegradedReason::PolicyStale,
                    DegradedMode::AbstainProtected,
                ),
            ),
            None | Some(PolicyHealth::Missing | PolicyHealth::Untrusted) => push_reason(
                reasons,
                DegradedReason::PolicyMissing,
                effective_floor(
                    &inner.config,
                    DegradedReason::PolicyMissing,
                    DegradedMode::AbstainProtected,
                ),
            ),
        }
    }
    if configured(inner, AUTHORITY) {
        match inner.authority.map(|fact| fact.state) {
            Some(AuthorityHealth::Current) => {}
            Some(AuthorityHealth::Stale | AuthorityHealth::Expired) => push_reason(
                reasons,
                DegradedReason::AuthorityStale,
                effective_floor(
                    &inner.config,
                    DegradedReason::AuthorityStale,
                    DegradedMode::AbstainProtected,
                ),
            ),
            None | Some(AuthorityHealth::Missing | AuthorityHealth::Untrusted) => push_reason(
                reasons,
                DegradedReason::AuthorityMissing,
                effective_floor(
                    &inner.config,
                    DegradedReason::AuthorityMissing,
                    DegradedMode::AbstainProtected,
                ),
            ),
        }
    }
}

fn append_conditional_reasons(
    inner: &Inner,
    conditional_floor: DegradedMode,
    reasons: &mut Vec<ActiveReason>,
) {
    push_configured_fault(
        inner,
        reasons,
        MODELS,
        matches!(
            inner.models,
            Some(HealthFact {
                state: RequiredModelHealth::Current,
                ..
            })
        ),
        DegradedReason::RequiredModelUnavailable,
        conditional_floor,
    );
    push_configured_fault(
        inner,
        reasons,
        CALIBRATION,
        matches!(
            inner.calibration,
            Some(HealthFact {
                state: CalibrationHealth::Current,
                ..
            })
        ),
        DegradedReason::CalibrationStale,
        conditional_floor,
    );
    push_configured_fault(
        inner,
        reasons,
        EVIDENCE,
        matches!(
            inner.evidence,
            Some(HealthFact {
                state: RequiredEvidenceHealth::Current,
                ..
            })
        ),
        DegradedReason::EvidenceUnavailable,
        conditional_floor,
    );
    push_configured_fault(
        inner,
        reasons,
        CLOCK,
        matches!(
            inner.clock,
            Some(HealthFact {
                state: ClockHealth::WithinBounds,
                ..
            })
        ),
        DegradedReason::ClockUncertain,
        conditional_floor,
    );
}

fn push_configured_fault(
    inner: &Inner,
    reasons: &mut Vec<ActiveReason>,
    input: u8,
    healthy: bool,
    reason: DegradedReason,
    minimum_mode: DegradedMode,
) {
    if configured(inner, input) && !healthy {
        push_reason(
            reasons,
            reason,
            effective_floor(&inner.config, reason, minimum_mode),
        );
    }
}

fn append_memory_reasons(
    inner: &Inner,
    conditional_floor: DegradedMode,
    reasons: &mut Vec<ActiveReason>,
) {
    match inner.durable_memory.map(|fact| fact.state) {
        Some(DurableMemoryHealth::Healthy) => {}
        Some(DurableMemoryHealth::Constrained) => push_reason(
            reasons,
            DegradedReason::StorageConstrained,
            effective_floor(
                &inner.config,
                DegradedReason::StorageConstrained,
                DegradedMode::VerifyOnly,
            ),
        ),
        None
        | Some(
            DurableMemoryHealth::Critical
            | DurableMemoryHealth::Unavailable
            | DurableMemoryHealth::Corrupt,
        ) => push_reason(
            reasons,
            DegradedReason::StorageCritical,
            effective_floor(
                &inner.config,
                DegradedReason::StorageCritical,
                DegradedMode::SafeStopMemory,
            ),
        ),
    }
    push_configured_fault(
        inner,
        reasons,
        SENSORS,
        matches!(
            inner.sensors,
            Some(HealthFact {
                state: RequiredSensorHealth::Current,
                ..
            })
        ),
        DegradedReason::SensorUnavailable,
        conditional_floor,
    );
    if inner.integrity_faults != 0
        || !matches!(
            inner.state_machine,
            Some(HealthFact {
                state: StateMachineHealth::Healthy,
                ..
            })
        )
    {
        push_reason(
            reasons,
            DegradedReason::StateInvariantViolation,
            effective_floor(
                &inner.config,
                DegradedReason::StateInvariantViolation,
                DegradedMode::SafeStopMemory,
            ),
        );
    }
}

fn component_snapshot(inner: &Inner) -> ComponentSnapshot {
    ComponentSnapshot {
        hub_sync: hub_component(inner),
        durable_memory: durable_component(inner),
        policy: policy_component(inner),
        authority: authority_component(inner),
        required_models: models_component(inner),
        calibration: calibration_component(inner),
        required_evidence: evidence_component(inner),
        clock: clock_component(inner),
        required_sensors: sensors_component(inner),
        state_machine: state_machine_component(inner),
    }
}

fn hub_component(inner: &Inner) -> ComponentHealth {
    let observed = inner
        .hub
        .map_or(ComponentHealth::Unknown, |fact| match fact.state {
            HubSyncHealth::AuthenticatedReachable => ComponentHealth::Connected,
            HubSyncHealth::Disconnected => ComponentHealth::Disconnected,
        });
    integrity_or(inner, HUB_INTEGRITY, observed)
}

fn durable_component(inner: &Inner) -> ComponentHealth {
    let observed = inner
        .durable_memory
        .map_or(ComponentHealth::Unknown, |fact| match fact.state {
            DurableMemoryHealth::Healthy => ComponentHealth::Healthy,
            DurableMemoryHealth::Constrained => ComponentHealth::Constrained,
            DurableMemoryHealth::Critical => ComponentHealth::Critical,
            DurableMemoryHealth::Unavailable => ComponentHealth::Unavailable,
            DurableMemoryHealth::Corrupt => ComponentHealth::Corrupt,
        });
    integrity_or(inner, DURABLE_MEMORY_INTEGRITY, observed)
}

fn policy_component(inner: &Inner) -> ComponentHealth {
    configurable_component(inner, POLICY, POLICY_INTEGRITY, || {
        inner
            .policy
            .map_or(ComponentHealth::Unknown, |fact| match fact.state {
                PolicyHealth::Current => ComponentHealth::Current,
                PolicyHealth::Missing => ComponentHealth::Missing,
                PolicyHealth::Stale => ComponentHealth::Stale,
                PolicyHealth::Untrusted => ComponentHealth::Untrusted,
            })
    })
}

fn authority_component(inner: &Inner) -> ComponentHealth {
    configurable_component(inner, AUTHORITY, AUTHORITY_INTEGRITY, || {
        inner
            .authority
            .map_or(ComponentHealth::Unknown, |fact| match fact.state {
                AuthorityHealth::Current => ComponentHealth::Current,
                AuthorityHealth::Missing => ComponentHealth::Missing,
                AuthorityHealth::Stale => ComponentHealth::Stale,
                AuthorityHealth::Expired => ComponentHealth::Expired,
                AuthorityHealth::Untrusted => ComponentHealth::Untrusted,
            })
    })
}

fn models_component(inner: &Inner) -> ComponentHealth {
    configurable_component(inner, MODELS, MODELS_INTEGRITY, || {
        inner
            .models
            .map_or(ComponentHealth::Unknown, |fact| match fact.state {
                RequiredModelHealth::Current => ComponentHealth::Current,
                RequiredModelHealth::Missing => ComponentHealth::Missing,
                RequiredModelHealth::Stale => ComponentHealth::Stale,
                RequiredModelHealth::Unavailable => ComponentHealth::Unavailable,
            })
    })
}

fn calibration_component(inner: &Inner) -> ComponentHealth {
    configurable_component(inner, CALIBRATION, CALIBRATION_INTEGRITY, || {
        inner
            .calibration
            .map_or(ComponentHealth::Unknown, |fact| match fact.state {
                CalibrationHealth::Current => ComponentHealth::Current,
                CalibrationHealth::Missing => ComponentHealth::Missing,
                CalibrationHealth::Stale => ComponentHealth::Stale,
            })
    })
}

fn evidence_component(inner: &Inner) -> ComponentHealth {
    configurable_component(inner, EVIDENCE, EVIDENCE_INTEGRITY, || {
        inner
            .evidence
            .map_or(ComponentHealth::Unknown, |fact| match fact.state {
                RequiredEvidenceHealth::Current => ComponentHealth::Current,
                RequiredEvidenceHealth::Missing => ComponentHealth::Missing,
                RequiredEvidenceHealth::Stale => ComponentHealth::Stale,
                RequiredEvidenceHealth::Unavailable => ComponentHealth::Unavailable,
            })
    })
}

fn clock_component(inner: &Inner) -> ComponentHealth {
    configurable_component(inner, CLOCK, CLOCK_INTEGRITY, || {
        inner
            .clock
            .map_or(ComponentHealth::Unknown, |fact| match fact.state {
                ClockHealth::WithinBounds => ComponentHealth::Healthy,
                ClockHealth::Uncertain => ComponentHealth::Uncertain,
            })
    })
}

fn sensors_component(inner: &Inner) -> ComponentHealth {
    configurable_component(inner, SENSORS, SENSORS_INTEGRITY, || {
        inner
            .sensors
            .map_or(ComponentHealth::Unknown, |fact| match fact.state {
                RequiredSensorHealth::Current => ComponentHealth::Current,
                RequiredSensorHealth::Missing => ComponentHealth::Missing,
                RequiredSensorHealth::Stale => ComponentHealth::Stale,
                RequiredSensorHealth::Unavailable => ComponentHealth::Unavailable,
            })
    })
}

fn state_machine_component(inner: &Inner) -> ComponentHealth {
    let observed = inner
        .state_machine
        .map_or(ComponentHealth::Unknown, |fact| match fact.state {
            StateMachineHealth::Healthy => ComponentHealth::Healthy,
            StateMachineHealth::InvariantViolation => ComponentHealth::InvariantViolation,
        });
    integrity_or(
        inner,
        STATE_MACHINE_INTEGRITY | GENERATION_OVERFLOW_INTEGRITY,
        observed,
    )
}

fn configurable_component(
    inner: &Inner,
    input: u8,
    integrity: u16,
    observed: impl FnOnce() -> ComponentHealth,
) -> ComponentHealth {
    if configured(inner, input) {
        integrity_or(inner, integrity, observed())
    } else {
        ComponentHealth::NotRequired
    }
}

fn integrity_or(inner: &Inner, integrity: u16, observed: ComponentHealth) -> ComponentHealth {
    if inner.integrity_faults & integrity != 0 {
        ComponentHealth::InvariantViolation
    } else {
        observed
    }
}

fn validate_config(config: &DegradedConfig) -> Result<(), DegradedConfigError> {
    let mut seen = Vec::with_capacity(config.reason_floors.len());
    for floor in &config.reason_floors {
        if seen.contains(&floor.reason) {
            return Err(DegradedConfigError::DuplicateReasonFloor);
        }
        seen.push(floor.reason);
        if floor.minimum_mode < mandatory_floor(floor.reason) {
            return Err(DegradedConfigError::ReasonFloorWeakened);
        }
    }
    Ok(())
}

const fn mandatory_floor(reason: DegradedReason) -> DegradedMode {
    match reason {
        DegradedReason::HubDisconnected => DegradedMode::OfflineReady,
        DegradedReason::RequiredModelUnavailable
        | DegradedReason::CalibrationStale
        | DegradedReason::EvidenceUnavailable
        | DegradedReason::ClockUncertain
        | DegradedReason::StorageConstrained
        | DegradedReason::SensorUnavailable => DegradedMode::VerifyOnly,
        DegradedReason::PolicyMissing
        | DegradedReason::PolicyStale
        | DegradedReason::AuthorityMissing
        | DegradedReason::AuthorityStale => DegradedMode::AbstainProtected,
        DegradedReason::StorageCritical | DegradedReason::StateInvariantViolation => {
            DegradedMode::SafeStopMemory
        }
    }
}

fn effective_floor(
    config: &DegradedConfig,
    reason: DegradedReason,
    calculated: DegradedMode,
) -> DegradedMode {
    config
        .reason_floors
        .iter()
        .find(|floor| floor.reason == reason)
        .map_or(calculated, |floor| calculated.max(floor.minimum_mode))
}

fn operational_envelope(
    inner: &Inner,
    mode: DegradedMode,
    reasons: &[ActiveReason],
) -> OperationalEnvelope {
    let constrained = reasons
        .iter()
        .any(|active| active.reason == DegradedReason::StorageConstrained);
    let durable_capture = match mode {
        DegradedMode::SafeStopMemory => DurableCapturePosture::RefuseNewCanonicalWrites,
        _ if constrained => DurableCapturePosture::MetadataOnly,
        _ => DurableCapturePosture::NoAdditionalRestriction,
    };
    let memory_reads = if mode == DegradedMode::SafeStopMemory {
        MemoryReadPosture::RefuseMemoryDependent
    } else {
        MemoryReadPosture::NoAdditionalRestriction
    };
    let verification = if inner.config.independent_verification == 0 {
        VerificationPosture::NotConfigured
    } else {
        match mode {
            DegradedMode::Normal | DegradedMode::OfflineReady => {
                VerificationPosture::NoAdditionalRestriction
            }
            DegradedMode::VerifyOnly => VerificationPosture::Required,
            DegradedMode::AbstainProtected => VerificationPosture::Unavailable,
            DegradedMode::SafeStopMemory => VerificationPosture::RefuseMemoryDependent,
        }
    };
    let protected_actions = if inner.config.protected_actions {
        match mode {
            DegradedMode::Normal => ProtectedActionPosture::NoAdditionalRestriction,
            DegradedMode::OfflineReady => ProtectedActionPosture::OfflineCapableOnly,
            DegradedMode::VerifyOnly => ProtectedActionPosture::IndependentVerificationRequired,
            DegradedMode::AbstainProtected => ProtectedActionPosture::AbstainOrDeny,
            DegradedMode::SafeStopMemory => ProtectedActionPosture::RefuseMemoryDependent,
        }
    } else {
        ProtectedActionPosture::NotConfigured
    };
    OperationalEnvelope {
        durable_capture,
        memory_reads,
        verification,
        protected_actions,
    }
}

fn apply_fact<T: Copy + Eq>(
    slot: &mut Option<HealthFact<T>>,
    incoming: HealthFact<T>,
    fault: u16,
    incoming_is_healthy: bool,
    integrity_faults: &mut u16,
) -> UpdateDisposition {
    let Some(current) = *slot else {
        *slot = Some(incoming);
        return UpdateDisposition::Applied;
    };
    if incoming.revision < current.revision {
        *integrity_faults |= fault;
        return UpdateDisposition::Replayed;
    }
    if incoming.revision == current.revision {
        if incoming.state == current.state {
            return UpdateDisposition::Unchanged;
        }
        *integrity_faults |= fault;
        return UpdateDisposition::Contradictory;
    }
    *slot = Some(incoming);
    if incoming_is_healthy {
        *integrity_faults &= !fault;
    }
    UpdateDisposition::Applied
}

fn configured(inner: &Inner, input: u8) -> bool {
    inner.config.required & input != 0 || inner.config.independent_verification & input != 0
}

fn independent_verification_available(inner: &Inner) -> bool {
    let inputs = inner.config.independent_verification;
    inputs != 0
        && inner.integrity_faults & (u16::from(inputs) << 2) == 0
        && (inputs & POLICY == 0
            || matches!(
                inner.policy.map(|fact| fact.state),
                Some(PolicyHealth::Current)
            ))
        && (inputs & AUTHORITY == 0
            || matches!(
                inner.authority.map(|fact| fact.state),
                Some(AuthorityHealth::Current)
            ))
        && (inputs & MODELS == 0
            || matches!(
                inner.models.map(|fact| fact.state),
                Some(RequiredModelHealth::Current)
            ))
        && (inputs & CALIBRATION == 0
            || matches!(
                inner.calibration.map(|fact| fact.state),
                Some(CalibrationHealth::Current)
            ))
        && (inputs & EVIDENCE == 0
            || matches!(
                inner.evidence.map(|fact| fact.state),
                Some(RequiredEvidenceHealth::Current)
            ))
        && (inputs & CLOCK == 0
            || matches!(
                inner.clock.map(|fact| fact.state),
                Some(ClockHealth::WithinBounds)
            ))
        && (inputs & SENSORS == 0
            || matches!(
                inner.sensors.map(|fact| fact.state),
                Some(RequiredSensorHealth::Current)
            ))
}

fn push_reason(
    reasons: &mut Vec<ActiveReason>,
    reason: DegradedReason,
    minimum_mode: DegradedMode,
) {
    reasons.push(ActiveReason {
        reason,
        minimum_mode,
    });
}
