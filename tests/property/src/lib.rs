//! High-volume public-seam properties for immutable Claims and projected Beliefs.

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    fmt::Write as _,
    fs,
    path::{Component, Path, PathBuf},
};

use engram_core::{
    claim::{
        Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
        ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, RecordedTime,
        ScalarValue, ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
    },
    claim_edge::{
        ClaimEvidenceRelation, ClaimRelation, ClaimRelationKind, EdgeId, EdgeProvenance, EdgeScope,
        EventEvidenceReferenceKey, EvidenceRelationKind, NewClaimEvidenceRelation,
        NewClaimRelation,
    },
    entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId},
};
use engram_state::{
    belief::{BeliefInterval, StarterBeliefSnapshot},
    starter::{
        project_owned_by, BoundValidatorResult, StarterProfile, StarterProjection,
        StarterProjectionError, StarterProjectionRequest, StarterProjectionTarget,
        ValidationTarget,
    },
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const GENERATOR_SCHEMA_VERSION: u64 = 1;
pub const SHRINKER_SCHEMA_VERSION: u64 = 1;
pub const FIXTURE_SCHEMA_VERSION: u64 = 1;
pub const REPORT_SCHEMA_VERSION: u64 = 1;
pub const ARRIVAL_REPLAYS_PER_HISTORY: u64 = 4;

const SMOKE_SEED: [u8; 32] = [
    0xa7, 0x82, 0xd0, 0x5f, 0xac, 0xbf, 0x84, 0x2a, 0xfb, 0xbf, 0xb1, 0x60, 0xaf, 0x1c, 0x6a, 0x8c,
    0xd1, 0x9b, 0x4d, 0x4d, 0x64, 0x14, 0x37, 0x14, 0xa4, 0x5f, 0xf5, 0x21, 0x3d, 0xfd, 0x3b, 0xc3,
];

const INVARIANTS: [&str; 4] = [
    "no_destructive_mutation",
    "deterministic_replay",
    "temporal_consistency",
    "lineage_completeness",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RunStatus {
    Pass,
    PropertyFailure,
    InfraFailure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Profile {
    Smoke,
    Nightly,
}

impl Profile {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Smoke => "smoke",
            Self::Nightly => "nightly",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RunConfig {
    pub profile: Profile,
    pub cases: u64,
    pub seed: [u8; 32],
    pub report_dir: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShrinkProbe {
    pub original_complexity: usize,
    pub minimized_complexity: usize,
    pub minimized_fixture_json: Vec<u8>,
    pub minimized_counterexample_json: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegressionReplay {
    name: String,
    sha256: String,
}

impl RegressionReplay {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RunReceipt {
    schema_version: u64,
    generator_schema_version: u64,
    shrinker_schema_version: u64,
    fixture_schema_version: u64,
    profile: String,
    seed: String,
    requested_histories: u64,
    status: RunStatus,
    histories_generated: u64,
    arrival_replays: u64,
    regression_fixtures_replayed: u64,
    invariant_checks: BTreeMap<String, u64>,
    #[serde(skip)]
    regression_replays: Vec<RegressionReplay>,
}

impl RunReceipt {
    #[must_use]
    pub const fn status(&self) -> RunStatus {
        self.status
    }

    #[must_use]
    pub fn regression_replays(&self) -> &[RegressionReplay] {
        &self.regression_replays
    }
}

#[derive(Debug)]
pub struct HarnessError(pub String);

impl fmt::Display for HarnessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for HarnessError {}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    schema_version: u64,
    name: String,
    history: SemanticHistory,
}

struct TrackedFixture {
    fixture: Fixture,
    sha256: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CounterexampleFixture {
    schema_version: u64,
    name: String,
    generator_schema_version: u64,
    shrinker_schema_version: u64,
    minimized: bool,
    profile: String,
    seed: String,
    case_index: u64,
    invariant: String,
    reason: String,
    reproduction_command: String,
    promotion_path: String,
    history: SemanticHistory,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum FixtureDocument {
    Counterexample(CounterexampleFixture),
    Regression(Fixture),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SemanticHistory {
    evaluated_at: i64,
    subject: u64,
    claims: Vec<SemanticClaim>,
    relations: Vec<SemanticRelation>,
    #[serde(default)]
    pair_validations: Vec<SemanticPairValidation>,
    arrival_seed: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SemanticClaim {
    id: u64,
    owner: u64,
    valid_start: i64,
    valid_end: Option<i64>,
    recorded_at: i64,
    status: String,
    confidence_basis_points: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SemanticRelation {
    id: u64,
    source: u64,
    target: u64,
    kind: String,
    recorded_at: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SemanticPairValidation {
    first: u64,
    second: u64,
    verdict: String,
}

#[derive(Clone)]
struct MaterializedHistory {
    semantic: SemanticHistory,
    claims: Vec<Claim>,
    relations: Vec<ClaimRelation>,
    evidence: Vec<ClaimEvidenceRelation>,
    validations: Vec<BoundValidatorResult>,
    subject: EntityId,
    evaluated_at: ExactTimestamp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Invariant {
    NoDestructiveMutation,
    DeterministicReplay,
    TemporalConsistency,
    LineageCompleteness,
    ReplacementCycleRejection,
}

impl Invariant {
    const fn fixture_name(self) -> &'static str {
        match self {
            Self::NoDestructiveMutation => "NO_DESTRUCTIVE_MUTATION",
            Self::DeterministicReplay => "DETERMINISTIC_REPLAY",
            Self::TemporalConsistency => "TEMPORAL_CONSISTENCY",
            Self::LineageCompleteness => "LINEAGE_COMPLETENESS",
            Self::ReplacementCycleRejection => "REPLACEMENT_CYCLE_REJECTION",
        }
    }
}

#[derive(Debug)]
struct PropertyFailure {
    invariant: Invariant,
    reason: String,
    history: SemanticHistory,
    case_index: u64,
    root_seed: String,
}

/// Runs one complete generated-history profile and stages a bounded receipt.
///
/// # Errors
///
/// Returns an error when configuration, a tracked fixture, materialization, or
/// report I/O fails. Semantic property failures are staged and returned as a
/// successful [`RunReceipt`] with [`RunStatus::PropertyFailure`].
#[allow(
    clippy::needless_pass_by_value,
    reason = "the runner owns its path and seed configuration"
)]
pub fn run(config: RunConfig) -> Result<RunReceipt, HarnessError> {
    let report_dir = validate_config(&config)?;
    prepare_report_dir(&report_dir)?;
    let root_seed = hex(&config.seed);
    let fixtures = regression_fixtures()?;
    let mut regression_replays = Vec::with_capacity(fixtures.len());
    for tracked in &fixtures {
        let fixture = &tracked.fixture;
        let materialized = materialize(&fixture.history)?;
        check_history(&materialized, fixture.history.arrival_seed.as_bytes()).map_err(
            |failure| {
                HarnessError(format!(
                    "tracked regression {} failed: {}",
                    fixture.name, failure.reason
                ))
            },
        )?;
        regression_replays.push(RegressionReplay {
            name: fixture.name.clone(),
            sha256: tracked.sha256.clone(),
        });
    }

    let mut receipt = RunReceipt {
        schema_version: REPORT_SCHEMA_VERSION,
        generator_schema_version: GENERATOR_SCHEMA_VERSION,
        shrinker_schema_version: SHRINKER_SCHEMA_VERSION,
        fixture_schema_version: FIXTURE_SCHEMA_VERSION,
        profile: config.profile.as_str().to_owned(),
        seed: root_seed.clone(),
        requested_histories: config.cases,
        status: RunStatus::Pass,
        histories_generated: 0,
        arrival_replays: 0,
        regression_fixtures_replayed: u64::try_from(regression_replays.len()).unwrap_or(u64::MAX),
        invariant_checks: INVARIANTS
            .into_iter()
            .map(|name| (name.to_owned(), 0))
            .collect(),
        regression_replays,
    };

    for case_index in 0..config.cases {
        let case_seed = derive_seed(config.seed, case_index);
        let semantic = generate_history(case_seed, case_index);
        let materialized = materialize(&semantic)?;
        match check_history(&materialized, semantic.arrival_seed.as_bytes()) {
            Ok(()) => {
                receipt.histories_generated += 1;
                receipt.arrival_replays += ARRIVAL_REPLAYS_PER_HISTORY;
                for count in receipt.invariant_checks.values_mut() {
                    *count += 1;
                }
            }
            Err(mut failure) => {
                receipt.histories_generated += 1;
                failure.case_index = case_index;
                failure.root_seed.clone_from(&root_seed);
                let minimized = shrink_failure(failure)?;
                receipt.status = RunStatus::PropertyFailure;
                stage_failure(&report_dir, &receipt, &minimized)?;
                return Ok(receipt);
            }
        }
    }
    write_reports(&report_dir, &receipt, None)?;
    Ok(receipt)
}

/// Proves the deterministic shrinker reduces a synthetic failing history and
/// emits one stable semantic fixture candidate.
///
/// # Errors
///
/// Returns an error when the synthetic history cannot be materialized or the
/// fixture cannot be serialized.
pub fn shrinker_probe() -> Result<ShrinkProbe, HarnessError> {
    let root_seed = SMOKE_SEED;
    let case_index = 99;
    let semantic = generate_history(derive_seed(root_seed, case_index), case_index);
    let original_complexity = complexity(&semantic);
    let failure = PropertyFailure {
        invariant: Invariant::DeterministicReplay,
        reason: "controlled arrival-sensitive first-owner replay negative control".to_owned(),
        history: semantic,
        case_index,
        root_seed: hex(&root_seed),
    };
    let minimized = shrink_failure_matching(failure, |candidate| {
        let Some(first) = candidate.claims.first() else {
            return false;
        };
        candidate
            .claims
            .iter()
            .any(|claim| claim.owner != first.owner)
    })?;
    let minimized_complexity = complexity(&minimized.history);
    let minimized_fixture_json = serde_json::to_vec(&minimized.history).map_err(json_error)?;
    let minimized_counterexample_json = json_bytes(&counterexample_value("smoke", &minimized))?;
    Ok(ShrinkProbe {
        original_complexity,
        minimized_complexity,
        minimized_fixture_json,
        minimized_counterexample_json,
    })
}

fn validate_config(config: &RunConfig) -> Result<PathBuf, HarnessError> {
    if config.cases == 0 {
        return Err(HarnessError("cases must be positive".to_owned()));
    }
    let components = config.report_dir.components().collect::<Vec<_>>();
    let allowed_prefix = [
        Component::Normal(".cache".as_ref()),
        Component::Normal("ci".as_ref()),
        Component::Normal("property".as_ref()),
    ];
    if components.len() <= allowed_prefix.len()
        || components[..allowed_prefix.len()] != allowed_prefix
        || components
            .iter()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(HarnessError(
            "report directory must be below .cache/ci/property".to_owned(),
        ));
    }
    let repository_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| HarnessError("property crate is outside a repository".to_owned()))?;
    Ok(repository_root.join(&config.report_dir))
}

fn prepare_report_dir(path: &Path) -> Result<(), HarnessError> {
    reject_symlink_components(path)?;
    fs::create_dir_all(path).map_err(io_error)?;
    reject_symlink_components(path)?;
    if path.exists() {
        for name in [
            "result.json",
            "test.log",
            "manifest.json",
            "counterexample.json",
        ] {
            let candidate = path.join(name);
            if candidate.exists() {
                fs::remove_file(&candidate).map_err(io_error)?;
            }
        }
    }
    Ok(())
}

fn reject_symlink_components(path: &Path) -> Result<(), HarnessError> {
    let mut candidate = PathBuf::new();
    for component in path.components() {
        candidate.push(component);
        match fs::symlink_metadata(&candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(HarnessError(
                    "property report path contains a symbolic link".to_owned(),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(error)),
        }
    }
    Ok(())
}

fn regression_fixtures() -> Result<Vec<TrackedFixture>, HarnessError> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    for class in ["claims", "beliefs"] {
        let directory = root.join(class).join("fixtures/regressions");
        let mut class_paths = fs::read_dir(&directory)
            .map_err(io_error)?
            .map(|entry| entry.map_err(io_error).map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()?;
        class_paths.retain(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        });
        class_paths.sort();
        if class_paths.is_empty() {
            return Err(HarnessError(format!(
                "property regression class {class} has no JSON fixture"
            )));
        }
        paths.extend(class_paths);
    }
    let mut names = BTreeSet::new();
    paths
        .into_iter()
        .map(|path| {
            if path.is_symlink() || !path.is_file() {
                return Err(HarnessError(
                    "property regression fixture is not a regular file".to_owned(),
                ));
            }
            let bytes = fs::read(&path).map_err(io_error)?;
            let fixture = decode_fixture(&bytes)?;
            if fixture.schema_version != FIXTURE_SCHEMA_VERSION
                || !names.insert(fixture.name.clone())
            {
                return Err(HarnessError(
                    "property regression fixture schema or name is invalid".to_owned(),
                ));
            }
            Ok(TrackedFixture {
                fixture,
                sha256: sha256_hex(&bytes),
            })
        })
        .collect()
}

fn decode_fixture(bytes: &[u8]) -> Result<Fixture, HarnessError> {
    match serde_json::from_slice::<FixtureDocument>(bytes).map_err(json_error)? {
        FixtureDocument::Regression(fixture) => Ok(fixture),
        FixtureDocument::Counterexample(counterexample) => {
            let invariant_valid = [
                "NO_DESTRUCTIVE_MUTATION",
                "DETERMINISTIC_REPLAY",
                "TEMPORAL_CONSISTENCY",
                "LINEAGE_COMPLETENESS",
                "REPLACEMENT_CYCLE_REJECTION",
            ]
            .contains(&counterexample.invariant.as_str());
            let promotion_valid = [
                "tests/property/claims/fixtures/regressions/",
                "tests/property/beliefs/fixtures/regressions/",
            ]
            .iter()
            .any(|prefix| counterexample.promotion_path.starts_with(prefix))
                && Path::new(&counterexample.promotion_path)
                    .extension()
                    .is_some_and(|extension| extension == "json")
                && !counterexample.promotion_path.contains("..");
            let reproduction_case_count = counterexample.case_index.saturating_add(1).to_string();
            if counterexample.schema_version != FIXTURE_SCHEMA_VERSION
                || counterexample.generator_schema_version != GENERATOR_SCHEMA_VERSION
                || counterexample.shrinker_schema_version != SHRINKER_SCHEMA_VERSION
                || !counterexample.minimized
                || !matches!(counterexample.profile.as_str(), "smoke" | "nightly")
                || !is_lowercase_sha256(&counterexample.seed)
                || !invariant_valid
                || counterexample.reason.is_empty()
                || !counterexample
                    .reproduction_command
                    .contains("engram-property-tests")
                || !counterexample
                    .reproduction_command
                    .contains(&counterexample.seed)
                || !counterexample
                    .reproduction_command
                    .contains(&format!("--cases {reproduction_case_count}"))
                || !promotion_valid
            {
                return Err(HarnessError(
                    "promoted property counterexample metadata is invalid".to_owned(),
                ));
            }
            Ok(Fixture {
                schema_version: counterexample.schema_version,
                name: counterexample.name,
                history: counterexample.history,
            })
        }
    }
}

fn is_lowercase_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn generate_history(seed: [u8; 32], case_index: u64) -> SemanticHistory {
    let mut rng = Generator::new(seed);
    let count = usize::try_from(2 + rng.bounded(5)).unwrap_or(2);
    let subject = 10_000 + case_index;
    let evaluated_at = 40 + i64::try_from(rng.bounded(30)).unwrap_or(0);
    let mut claims = Vec::with_capacity(count);
    for index in 0..count {
        let start = if index == 0 {
            1 + i64::try_from(rng.bounded(u64::try_from(evaluated_at - 1).unwrap_or(1)))
                .unwrap_or(0)
        } else {
            1 + i64::try_from(rng.bounded(50)).unwrap_or(0)
        };
        let open = rng.bounded(4) == 0;
        let end = (!open).then(|| start + 1 + i64::try_from(rng.bounded(30)).unwrap_or(0));
        let status = match (case_index + u64::try_from(index).unwrap_or(0)) % 8 {
            0 => "PROPOSED",
            1 => "PROVISIONAL",
            2 => "CORROBORATED",
            3 => "DISPUTED",
            4 => "REJECTED",
            5 => "STALE",
            6 => "SUPERSEDED",
            _ => "RAW",
        };
        claims.push(SemanticClaim {
            id: case_index.saturating_mul(32) + u64::try_from(index).unwrap_or(0) + 1,
            owner: 20_000 + rng.bounded(4),
            valid_start: start,
            valid_end: end,
            recorded_at: 100 + i64::try_from(rng.bounded(100)).unwrap_or(0),
            status: status.to_owned(),
            confidence_basis_points: u16::try_from(1_000 + rng.bounded(9_001)).unwrap_or(1_000),
        });
    }
    let mut relations = Vec::new();
    for source_index in 1..count {
        if rng.bounded(2) == 0 {
            let target_index =
                usize::try_from(rng.bounded(u64::try_from(source_index).unwrap_or(1))).unwrap_or(0);
            let kind = match (case_index + u64::try_from(source_index).unwrap_or(0)) % 6 {
                0 => "CORRECTS",
                1 => "SUPERSEDES",
                2 => "DERIVED_FROM",
                3 => "DEPENDS_ON",
                4 => "SUPPORTS",
                _ => "CONTRADICTS",
            };
            relations.push(SemanticRelation {
                id: 1_000_000
                    + case_index.saturating_mul(16)
                    + u64::try_from(source_index).unwrap_or(0),
                source: claims[source_index].id,
                target: claims[target_index].id,
                kind: kind.to_owned(),
                recorded_at: 300 + i64::try_from(rng.bounded(100)).unwrap_or(0),
            });
        }
    }
    SemanticHistory {
        evaluated_at,
        subject,
        claims,
        relations,
        pair_validations: Vec::new(),
        arrival_seed: hex(&seed),
    }
    .with_generated_pair_validation(case_index)
}

impl SemanticHistory {
    fn with_generated_pair_validation(mut self, case_index: u64) -> Self {
        if self.claims.len() >= 2 {
            self.pair_validations.push(SemanticPairValidation {
                first: self.claims[0].id,
                second: self.claims[1].id,
                verdict: match case_index % 2 {
                    0 => "SUPPORT",
                    _ => "UNKNOWN",
                }
                .to_owned(),
            });
        }
        self
    }
}

fn materialize(history: &SemanticHistory) -> Result<MaterializedHistory, HarnessError> {
    let subject = entity_id(history.subject);
    let evaluated_at = timestamp(history.evaluated_at);
    let claims = history
        .claims
        .iter()
        .map(|claim| materialize_claim(history.subject, claim))
        .collect::<Result<Vec<_>, _>>()?;
    let claim_ids = claims
        .iter()
        .map(|claim| (numeric_id(claim.claim_id()), claim.claim_id()))
        .collect::<BTreeMap<_, _>>();
    let relations = history
        .relations
        .iter()
        .map(|relation| {
            let source = *claim_ids
                .get(&relation.source)
                .ok_or_else(|| HarnessError("fixture relation source is absent".to_owned()))?;
            let target = *claim_ids
                .get(&relation.target)
                .ok_or_else(|| HarnessError("fixture relation target is absent".to_owned()))?;
            materialize_relation(relation, source, target)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let evidence = claims
        .iter()
        .enumerate()
        .map(|(index, claim)| materialize_evidence(index, claim))
        .collect::<Result<Vec<_>, _>>()?;
    let mut validations = claims
        .iter()
        .flat_map(|claim| supported_validations(claim, evaluated_at))
        .collect::<Vec<_>>();
    for pair in &history.pair_validations {
        let first = *claim_ids
            .get(&pair.first)
            .ok_or_else(|| HarnessError("pair validation first Claim is absent".to_owned()))?;
        let second = *claim_ids
            .get(&pair.second)
            .ok_or_else(|| HarnessError("pair validation second Claim is absent".to_owned()))?;
        let (verdict, reason) = match pair.verdict.as_str() {
            "SUPPORT" => (ValidatorVerdict::Support, ReasonCode::ExactPropositionMatch),
            "UNKNOWN" => (
                ValidatorVerdict::Unknown,
                ReasonCode::TemporalOverlapUnresolved,
            ),
            _ => {
                return Err(HarnessError(
                    "pair validation verdict is unknown".to_owned(),
                ))
            }
        };
        validations.push(BoundValidatorResult::new(
            ValidationTarget::claim_pair(first, second, None)
                .map_err(|_| HarnessError("pair validation target is invalid".to_owned()))?,
            evaluated_at,
            ValidatorResult::new(ValidatorKind::SimpleTemporal, verdict, [reason])
                .map_err(|_| HarnessError("pair validation result is invalid".to_owned()))?,
        ));
    }
    Ok(MaterializedHistory {
        semantic: history.clone(),
        claims,
        relations,
        evidence,
        validations,
        subject,
        evaluated_at,
    })
}

fn request(
    history: &MaterializedHistory,
    order_seed: Option<[u8; 32]>,
) -> StarterProjectionRequest {
    let mut claims = history.claims.clone();
    let mut relations = history.relations.clone();
    let mut evidence = history.evidence.clone();
    let mut validations = history.validations.clone();
    if let Some(order_seed) = order_seed {
        shuffle(&mut claims, derive_stream(order_seed, 1));
        shuffle(&mut relations, derive_stream(order_seed, 2));
        shuffle(&mut evidence, derive_stream(order_seed, 3));
        shuffle(&mut validations, derive_stream(order_seed, 4));
    }
    StarterProjectionRequest::new(
        StarterProjectionTarget::new(
            history.subject,
            Predicate::new("owned_by").expect("static predicate"),
            scope(),
            StarterProfile::OwnedByV1,
            history.evaluated_at,
        ),
        claims,
        relations,
        evidence,
        validations,
    )
}

#[allow(
    clippy::result_large_err,
    reason = "failures retain a complete shrinkable semantic history"
)]
fn check_history(
    history: &MaterializedHistory,
    seed_material: &[u8],
) -> Result<(), PropertyFailure> {
    check_non_destructive(history)?;
    let seed = seed_from_material(seed_material);
    let canonical = project_owned_by(&request(history, None)).map_err(|_| {
        failure(
            Invariant::DeterministicReplay,
            "canonical projection rejected a generated acyclic history",
            history,
        )
    })?;
    for replay_index in 0..ARRIVAL_REPLAYS_PER_HISTORY {
        let replay_seed = derive_seed(seed, replay_index);
        let mut replay_request = request(history, Some(replay_seed));
        if replay_index == 0 {
            replay_request = reverse_request(history);
        }
        let replay = project_owned_by(&replay_request).map_err(|_| {
            failure(
                Invariant::DeterministicReplay,
                "arrival replay rejected a generated acyclic history",
                history,
            )
        })?;
        if replay != canonical
            || replay.canonical_input_v1_bytes() != canonical.canonical_input_v1_bytes()
            || replay.input_hash() != canonical.input_hash()
            || replay.canonical_v1_bytes() != canonical.canonical_v1_bytes()
            || replay.projection_hash() != canonical.projection_hash()
        {
            return Err(failure(
                Invariant::DeterministicReplay,
                "projection content or hashes changed with arrival order",
                history,
            ));
        }
        if replay.input_hash()
            != engram_core::claim::Sha256Digest::digest(replay.canonical_input_v1_bytes())
            || replay.projection_hash()
                != engram_core::claim::Sha256Digest::digest(replay.canonical_v1_bytes())
        {
            return Err(failure(
                Invariant::DeterministicReplay,
                "projection hashes do not authenticate the exposed canonical bytes",
                history,
            ));
        }
    }
    check_temporal(history, &canonical)?;
    check_lineage(history, &canonical)?;
    check_cycle_rejection(history)?;
    Ok(())
}

#[allow(
    clippy::result_large_err,
    clippy::too_many_lines,
    reason = "the complete immutable extension oracle stays visible together"
)]
fn check_non_destructive(history: &MaterializedHistory) -> Result<(), PropertyFailure> {
    let prior_claims = history
        .claims
        .iter()
        .map(|claim| {
            (
                claim.claim_id(),
                claim.append_fingerprint(),
                claim.recorded_at(),
            )
        })
        .collect::<Vec<_>>();
    let prior_relations = history
        .relations
        .iter()
        .filter(|relation| {
            prior_claims
                .iter()
                .any(|(id, _, _)| *id == relation.source_claim_id())
                && prior_claims
                    .iter()
                    .any(|(id, _, _)| *id == relation.target_claim_id())
        })
        .map(|relation| {
            (
                relation.edge_id(),
                relation.append_fingerprint(),
                relation.recorded_at(),
            )
        })
        .collect::<Vec<_>>();
    let target = history
        .semantic
        .claims
        .iter()
        .find(|claim| claim.valid_start <= history.semantic.evaluated_at)
        .ok_or_else(|| {
            failure(
                Invariant::NoDestructiveMutation,
                "generated history has no visible Claim to correct",
                history,
            )
        })?;
    let next_id = history
        .semantic
        .claims
        .iter()
        .map(|claim| claim.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut extended_semantic = history.semantic.clone();
    extended_semantic.claims.push(SemanticClaim {
        id: next_id,
        owner: target.owner.saturating_add(10_000),
        valid_start: target.valid_start,
        valid_end: target.valid_end,
        recorded_at: history
            .semantic
            .claims
            .iter()
            .map(|claim| claim.recorded_at)
            .chain(
                history
                    .semantic
                    .relations
                    .iter()
                    .map(|edge| edge.recorded_at),
            )
            .max()
            .unwrap_or(0)
            .saturating_add(1),
        status: "CORROBORATED".to_owned(),
        confidence_basis_points: 9_500,
    });
    extended_semantic.relations.push(SemanticRelation {
        id: history
            .semantic
            .relations
            .iter()
            .map(|edge| edge.id)
            .max()
            .unwrap_or(0)
            .saturating_add(8_000_000),
        source: next_id,
        target: target.id,
        kind: "CORRECTS".to_owned(),
        recorded_at: extended_semantic
            .claims
            .last()
            .map_or(1, |claim| claim.recorded_at.saturating_add(1)),
    });
    let extended = materialize(&extended_semantic).map_err(|_| {
        failure(
            Invariant::NoDestructiveMutation,
            "correction extension could not be materialized",
            history,
        )
    })?;
    for (id, fingerprint, recorded_at) in prior_claims {
        let Some(retained) = extended.claims.iter().find(|claim| claim.claim_id() == id) else {
            return Err(failure(
                Invariant::NoDestructiveMutation,
                "prior Claim disappeared",
                history,
            ));
        };
        if retained.append_fingerprint() != fingerprint || retained.recorded_at() != recorded_at {
            return Err(failure(
                Invariant::NoDestructiveMutation,
                "prior Claim identity or record time changed",
                history,
            ));
        }
    }
    for (id, fingerprint, recorded_at) in prior_relations {
        let Some(retained) = extended.relations.iter().find(|edge| edge.edge_id() == id) else {
            return Err(failure(
                Invariant::NoDestructiveMutation,
                "prior edge disappeared",
                history,
            ));
        };
        if retained.append_fingerprint() != fingerprint || retained.recorded_at() != recorded_at {
            return Err(failure(
                Invariant::NoDestructiveMutation,
                "prior edge identity or record time changed",
                history,
            ));
        }
    }
    let original = project_owned_by(&request(history, None)).map_err(|_| {
        failure(
            Invariant::NoDestructiveMutation,
            "original immutable history did not project",
            history,
        )
    })?;
    let corrected = project_owned_by(&request(&extended, None)).map_err(|_| {
        failure(
            Invariant::NoDestructiveMutation,
            "appended correction did not project",
            history,
        )
    })?;
    let old_id = claim_id(target.id);
    let correction_id = claim_id(next_id);
    let retained_lineage =
        corrected
            .history()
            .iter()
            .chain([corrected.current()])
            .any(|snapshot| {
                snapshot
                    .lineage()
                    .supporting_claim_ids()
                    .iter()
                    .chain(snapshot.lineage().contradicting_claim_ids())
                    .chain(snapshot.lineage().unresolved_claim_ids())
                    .any(|id| *id == old_id)
            });
    let correction_lineage = corrected
        .history()
        .iter()
        .chain([corrected.current()])
        .flat_map(|snapshot| snapshot.lineage().claim_relations())
        .any(|edge| {
            edge.kind() == ClaimRelationKind::Corrects
                && edge.source_claim_id() == correction_id
                && edge.target_claim_id() == old_id
        });
    if original.input_hash() == corrected.input_hash() || !retained_lineage || !correction_lineage {
        return Err(failure(
            Invariant::NoDestructiveMutation,
            "correction did not retain old Claim lineage and add exact CORRECTS lineage",
            history,
        ));
    }
    Ok(())
}

#[allow(
    clippy::result_large_err,
    reason = "failures retain a complete shrinkable semantic history"
)]
fn check_temporal(
    history: &MaterializedHistory,
    projection: &StarterProjection,
) -> Result<(), PropertyFailure> {
    let expected = expected_intervals(history);
    let actual = projection
        .history()
        .iter()
        .map(|snapshot| (snapshot.valid_time().start(), snapshot.valid_time().end()))
        .collect::<Vec<_>>();
    let current_interval = (
        projection.current().valid_time().start(),
        projection.current().valid_time().end(),
    );
    if actual != expected.0 || current_interval != expected.1 {
        return Err(failure(
            Invariant::TemporalConsistency,
            "projected intervals differ from independently derived Claim boundaries",
            history,
        ));
    }
    let mut previous_end = None;
    for snapshot in projection.history() {
        let interval = snapshot.valid_time();
        let Some(end) = interval.end() else {
            return Err(failure(
                Invariant::TemporalConsistency,
                "historical interval is open",
                history,
            ));
        };
        if interval.start() >= end || end > history.evaluated_at {
            return Err(failure(
                Invariant::TemporalConsistency,
                "historical interval is empty or extends beyond evaluation",
                history,
            ));
        }
        if previous_end.is_some_and(|previous| previous > interval.start()) {
            return Err(failure(
                Invariant::TemporalConsistency,
                "history overlaps",
                history,
            ));
        }
        previous_end = Some(end);
        check_snapshot_claim_activity(history, snapshot)?;
    }
    let current = projection.current().valid_time();
    if current.start() > history.evaluated_at
        || current.end().is_some_and(|end| history.evaluated_at >= end)
    {
        return Err(failure(
            Invariant::TemporalConsistency,
            "current interval does not contain evaluated_at",
            history,
        ));
    }
    check_snapshot_claim_activity(history, projection.current())
}

#[allow(
    clippy::result_large_err,
    reason = "failures retain a complete shrinkable semantic history"
)]
fn check_snapshot_claim_activity(
    history: &MaterializedHistory,
    snapshot: &StarterBeliefSnapshot,
) -> Result<(), PropertyFailure> {
    let active = active_ids(history, snapshot.valid_time().start());
    for id in snapshot
        .lineage()
        .supporting_claim_ids()
        .iter()
        .chain(snapshot.lineage().contradicting_claim_ids())
        .chain(snapshot.lineage().unresolved_claim_ids())
    {
        if !active.contains(id) {
            return Err(failure(
                Invariant::TemporalConsistency,
                "snapshot classifies a Claim outside its world-valid interval",
                history,
            ));
        }
    }
    Ok(())
}

#[allow(
    clippy::result_large_err,
    reason = "failures retain a complete shrinkable semantic history"
)]
fn check_lineage(
    history: &MaterializedHistory,
    projection: &StarterProjection,
) -> Result<(), PropertyFailure> {
    for snapshot in projection.history().iter().chain([projection.current()]) {
        let participating = active_ids(history, snapshot.valid_time().start());
        let classified = snapshot
            .lineage()
            .supporting_claim_ids()
            .iter()
            .chain(snapshot.lineage().contradicting_claim_ids())
            .chain(snapshot.lineage().unresolved_claim_ids())
            .copied()
            .collect::<BTreeSet<_>>();
        if classified != participating {
            return Err(failure(
                Invariant::LineageCompleteness,
                "participating Claims are missing from classification lineage",
                history,
            ));
        }
        let expected_relations = history
            .relations
            .iter()
            .filter(|edge| {
                participating.contains(&edge.source_claim_id())
                    || participating.contains(&edge.target_claim_id())
            })
            .map(ClaimRelation::edge_id)
            .collect::<BTreeSet<_>>();
        let actual_relations = snapshot
            .lineage()
            .claim_relations()
            .iter()
            .map(engram_state::belief::ClaimRelationLineage::edge_id)
            .collect::<BTreeSet<_>>();
        if actual_relations != expected_relations {
            return Err(failure(
                Invariant::LineageCompleteness,
                "Claim-edge lineage differs",
                history,
            ));
        }
        let expected_evidence = history
            .evidence
            .iter()
            .filter(|edge| participating.contains(&edge.claim_id()))
            .map(ClaimEvidenceRelation::edge_id)
            .collect::<BTreeSet<_>>();
        let actual_evidence = snapshot
            .lineage()
            .evidence_relations()
            .iter()
            .map(engram_state::belief::EvidenceLineage::edge_id)
            .collect::<BTreeSet<_>>();
        if actual_evidence != expected_evidence {
            return Err(failure(
                Invariant::LineageCompleteness,
                "Evidence lineage differs",
                history,
            ));
        }
        let current = contains(snapshot.valid_time(), history.evaluated_at);
        let expected_validations = history
            .validations
            .iter()
            .filter(|validation| match validation.target() {
                ValidationTarget::Claim(id) => {
                    participating.contains(&id)
                        && (current
                            || validation.result().validator_kind() != ValidatorKind::Expiry)
                }
                target @ ValidationTarget::ClaimPair { .. } => {
                    target.claim_pair_ids().is_some_and(|(first, second)| {
                        participating.contains(&first) && participating.contains(&second)
                    })
                }
            })
            .map(BoundValidatorResult::canonical_binding)
            .collect::<BTreeSet<_>>();
        let actual_validations = snapshot
            .lineage()
            .validations()
            .iter()
            .map(|validation| validation.canonical_binding().to_vec())
            .collect::<BTreeSet<_>>();
        if actual_validations != expected_validations {
            return Err(failure(
                Invariant::LineageCompleteness,
                "validation lineage differs",
                history,
            ));
        }
    }
    Ok(())
}

#[allow(
    clippy::result_large_err,
    reason = "failures retain a complete shrinkable semantic history"
)]
fn check_cycle_rejection(history: &MaterializedHistory) -> Result<(), PropertyFailure> {
    if history.claims.len() < 2 {
        return Ok(());
    }
    let first = history.claims[0].claim_id();
    let second = history.claims[1].claim_id();
    let mut cyclic = history.clone();
    cyclic.relations.push(
        relation(9_000_000, first, second, ClaimRelationKind::Corrects, 900).map_err(|_| {
            failure(
                Invariant::ReplacementCycleRejection,
                "cycle edge construction failed",
                history,
            )
        })?,
    );
    cyclic.relations.push(
        relation(9_000_001, second, first, ClaimRelationKind::Corrects, 901).map_err(|_| {
            failure(
                Invariant::ReplacementCycleRejection,
                "cycle edge construction failed",
                history,
            )
        })?,
    );
    if project_owned_by(&request(&cyclic, None)) != Err(StarterProjectionError::ReplacementCycle) {
        return Err(failure(
            Invariant::ReplacementCycleRejection,
            "replacement cycle was not rejected exactly",
            history,
        ));
    }
    Ok(())
}

fn active_ids(history: &MaterializedHistory, at: ExactTimestamp) -> BTreeSet<ClaimId> {
    history
        .claims
        .iter()
        .filter(|claim| claim.valid_time().contains(at))
        .map(Claim::claim_id)
        .collect()
}

type IntervalTuple = (ExactTimestamp, Option<ExactTimestamp>);

fn expected_intervals(history: &MaterializedHistory) -> (Vec<IntervalTuple>, IntervalTuple) {
    let mut boundaries = history
        .claims
        .iter()
        .flat_map(|claim| [Some(claim.valid_time().start()), claim.valid_time().end()])
        .flatten()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    boundaries.sort_unstable();
    if boundaries
        .first()
        .is_none_or(|start| history.evaluated_at < *start)
    {
        return (
            Vec::new(),
            (history.evaluated_at, boundaries.first().copied()),
        );
    }
    let mut historical = Vec::new();
    let mut current = None;
    for (index, start) in boundaries.iter().copied().enumerate() {
        let end = boundaries.get(index + 1).copied();
        if start <= history.evaluated_at && end.is_none_or(|end| history.evaluated_at < end) {
            current = Some((start, end));
        } else if end.is_some_and(|end| end <= history.evaluated_at) {
            historical.push((start, end));
        }
    }
    let (start, end) = current.unwrap_or((history.evaluated_at, None));
    (historical, (start, end))
}

fn contains(interval: BeliefInterval, at: ExactTimestamp) -> bool {
    interval.start() <= at && interval.end().is_none_or(|end| at < end)
}

fn failure(invariant: Invariant, reason: &str, history: &MaterializedHistory) -> PropertyFailure {
    PropertyFailure {
        invariant,
        reason: reason.to_owned(),
        history: history.semantic.clone(),
        case_index: 0,
        root_seed: String::new(),
    }
}

fn shrink_failure(failure: PropertyFailure) -> Result<PropertyFailure, HarnessError> {
    let invariant = failure.invariant;
    let still_fails = |candidate: &SemanticHistory| {
        let Ok(materialized) = materialize(candidate) else {
            return false;
        };
        check_history_without_shrink(&materialized, invariant).is_err()
    };
    shrink_failure_matching(failure, still_fails)
}

fn shrink_failure_matching(
    failure: PropertyFailure,
    mut still_fails: impl FnMut(&SemanticHistory) -> bool,
) -> Result<PropertyFailure, HarnessError> {
    if !still_fails(&failure.history) {
        return Err(HarnessError(
            "property failure did not reproduce before shrinking".to_owned(),
        ));
    }
    let minimized = shrink_matching(failure, &mut still_fails)?;
    if structural_reductions(&minimized.history)
        .iter()
        .any(&mut still_fails)
    {
        return Err(HarnessError(
            "property counterexample is not structurally minimized".to_owned(),
        ));
    }
    Ok(minimized)
}

fn shrink_matching(
    mut failure: PropertyFailure,
    mut still_fails: impl FnMut(&SemanticHistory) -> bool,
) -> Result<PropertyFailure, HarnessError> {
    loop {
        let Some(candidate) = structural_reductions(&failure.history)
            .into_iter()
            .find(|candidate| still_fails(candidate))
        else {
            return Ok(failure);
        };
        failure.history = candidate;
    }
}

fn structural_reductions(history: &SemanticHistory) -> Vec<SemanticHistory> {
    let mut candidates = Vec::new();
    for index in (0..history.relations.len()).rev() {
        let mut candidate = history.clone();
        candidate.relations.remove(index);
        candidates.push(candidate);
    }
    for index in (0..history.pair_validations.len()).rev() {
        let mut candidate = history.clone();
        candidate.pair_validations.remove(index);
        candidates.push(candidate);
    }
    if history.claims.len() > 1 {
        for index in (0..history.claims.len()).rev() {
            let removed_id = history.claims[index].id;
            let mut candidate = history.clone();
            candidate.claims.remove(index);
            candidate
                .relations
                .retain(|edge| edge.source != removed_id && edge.target != removed_id);
            candidate
                .pair_validations
                .retain(|pair| pair.first != removed_id && pair.second != removed_id);
            candidates.push(candidate);
        }
    }
    candidates
}

fn complexity(history: &SemanticHistory) -> usize {
    history
        .claims
        .len()
        .saturating_mul(4)
        .saturating_add(history.relations.len().saturating_mul(2))
        .saturating_add(history.pair_validations.len())
}

#[allow(
    clippy::result_large_err,
    reason = "failures retain a complete shrinkable semantic history"
)]
fn check_history_without_shrink(
    history: &MaterializedHistory,
    expected: Invariant,
) -> Result<(), PropertyFailure> {
    match check_history(history, history.semantic.arrival_seed.as_bytes()) {
        Err(failure) if failure.invariant == expected => Err(failure),
        Err(_) | Ok(()) => Ok(()),
    }
}

fn stage_failure(
    report_dir: &Path,
    receipt: &RunReceipt,
    failure: &PropertyFailure,
) -> Result<(), HarnessError> {
    write_reports(report_dir, receipt, Some(failure))
}

fn write_reports(
    report_dir: &Path,
    receipt: &RunReceipt,
    failure: Option<&PropertyFailure>,
) -> Result<(), HarnessError> {
    write_json(
        report_dir.join("result.json"),
        &result_value(receipt, failure),
    )?;
    fs::write(
        report_dir.join("test.log"),
        format!(
            "profile={} seed={} histories_generated={} arrival_replays={} status={:?}\n",
            receipt.profile,
            receipt.seed,
            receipt.histories_generated,
            receipt.arrival_replays,
            receipt.status
        ),
    )
    .map_err(io_error)?;
    if let Some(failure) = failure {
        write_json(
            report_dir.join("counterexample.json"),
            &counterexample_value(&receipt.profile, failure),
        )?;
    }
    let mut paths = vec!["result.json", "test.log"];
    if failure.is_some() {
        paths.push("counterexample.json");
    }
    let files = paths
        .into_iter()
        .map(|name| {
            let path = report_dir.join(name);
            let bytes = fs::read(&path).map_err(io_error)?;
            Ok(json!({
                "path": name,
                "bytes": bytes.len(),
                "sha256": sha256_hex(&bytes),
            }))
        })
        .collect::<Result<Vec<_>, HarnessError>>()?;
    write_json(
        report_dir.join("manifest.json"),
        &json!({
            "schema_version": 1,
            "profile": receipt.profile,
            "seed": receipt.seed,
            "requested_histories": receipt.requested_histories,
            "files": files,
        }),
    )
}

fn result_value(receipt: &RunReceipt, failure: Option<&PropertyFailure>) -> Value {
    let mut value = serde_json::to_value(receipt).expect("serializable receipt");
    if let Some(object) = value.as_object_mut() {
        object.insert(
            "status".to_owned(),
            Value::String(
                match receipt.status {
                    RunStatus::Pass => "PASS",
                    RunStatus::PropertyFailure => "PROPERTY_FAILURE",
                    RunStatus::InfraFailure => "INFRA_FAILURE",
                }
                .to_owned(),
            ),
        );
        if failure.is_some() {
            object.insert(
                "counterexample_file".to_owned(),
                Value::String("counterexample.json".to_owned()),
            );
        }
    }
    value
}

fn invariant_slug(invariant: Invariant) -> &'static str {
    match invariant {
        Invariant::NoDestructiveMutation => "no-destructive-mutation",
        Invariant::DeterministicReplay => "deterministic-replay",
        Invariant::TemporalConsistency => "temporal-consistency",
        Invariant::LineageCompleteness => "lineage-completeness",
        Invariant::ReplacementCycleRejection => "replacement-cycle-rejection",
    }
}

fn counterexample_value(profile: &str, failure: &PropertyFailure) -> Value {
    let invariant_slug = invariant_slug(failure.invariant);
    json!({
        "schema_version": FIXTURE_SCHEMA_VERSION,
        "name": format!("generated-{profile}-{}-{invariant_slug}", failure.case_index),
        "generator_schema_version": GENERATOR_SCHEMA_VERSION,
        "shrinker_schema_version": SHRINKER_SCHEMA_VERSION,
        "minimized": true,
        "profile": profile,
        "seed": failure.root_seed,
        "case_index": failure.case_index,
        "invariant": failure.invariant.fixture_name(),
        "reason": failure.reason,
        "reproduction_command": format!(
            "cargo run --locked -p engram-property-tests -- --profile {profile} --cases {} --seed {} --report-dir .cache/ci/property/reproduction",
            failure.case_index.saturating_add(1),
            failure.root_seed
        ),
        "promotion_path": format!(
            "tests/property/{}/fixtures/regressions/generated-{profile}-{}-{invariant_slug}.json",
            if failure.invariant == Invariant::NoDestructiveMutation { "claims" } else { "beliefs" },
            failure.case_index
        ),
        "history": failure.history,
    })
}

fn json_bytes(value: &impl Serialize) -> Result<Vec<u8>, HarnessError> {
    let mut value = serde_json::to_value(value).map_err(json_error)?;
    value.sort_all_objects();
    let mut bytes = serde_json::to_vec_pretty(&value).map_err(json_error)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn write_json(path: PathBuf, value: &impl Serialize) -> Result<(), HarnessError> {
    fs::write(path, json_bytes(value)?).map_err(io_error)
}

fn materialize_claim(subject: u64, claim: &SemanticClaim) -> Result<Claim, HarnessError> {
    let status = match claim.status.as_str() {
        "RAW" => ClaimStatus::Raw,
        "PROPOSED" => ClaimStatus::Proposed,
        "PROVISIONAL" => ClaimStatus::Provisional,
        "CORROBORATED" => ClaimStatus::Corroborated,
        "DISPUTED" => ClaimStatus::Disputed,
        "REJECTED" => ClaimStatus::Rejected,
        "STALE" => ClaimStatus::Stale,
        "SUPERSEDED" => ClaimStatus::Superseded,
        _ => return Err(HarnessError("fixture Claim status is unknown".to_owned())),
    };
    let append = NewClaim::new(
        claim_id(claim.id),
        ClaimProposition::new(
            entity_id(subject),
            Predicate::new("owned_by").map_err(|_| HarnessError("predicate invalid".to_owned()))?,
            ScalarValue::Entity(entity_id(claim.owner)),
            None,
        ),
        WorldValidInterval::new(timestamp(claim.valid_start), claim.valid_end.map(timestamp))
            .map_err(|_| HarnessError("fixture Claim interval is invalid".to_owned()))?,
        provenance(claim.id),
        scope(),
        EmbodimentConstraints::new(vec![])
            .map_err(|_| HarnessError("empty embodiment constraints rejected".to_owned()))?,
        None,
        Probability::new(f64::from(claim.confidence_basis_points) / 10_000.0)
            .map_err(|_| HarnessError("fixture confidence is invalid".to_owned()))?,
        status,
        StructuredValue::empty(),
    )
    .map_err(|_| HarnessError("fixture Claim is invalid".to_owned()))?;
    Ok(Claim::record(
        append,
        RecordedTime::new(timestamp(claim.recorded_at)),
    ))
}

fn materialize_relation(
    semantic_relation: &SemanticRelation,
    source: ClaimId,
    target: ClaimId,
) -> Result<ClaimRelation, HarnessError> {
    let kind = match semantic_relation.kind.as_str() {
        "CORRECTS" => ClaimRelationKind::Corrects,
        "SUPERSEDES" => ClaimRelationKind::Supersedes,
        "DERIVED_FROM" => ClaimRelationKind::DerivedFrom,
        "DEPENDS_ON" => ClaimRelationKind::DependsOn,
        "SUPPORTS" => ClaimRelationKind::Supports,
        "CONTRADICTS" => ClaimRelationKind::Contradicts,
        _ => return Err(HarnessError("fixture relation kind is unknown".to_owned())),
    };
    relation(
        semantic_relation.id,
        source,
        target,
        kind,
        semantic_relation.recorded_at,
    )
}

fn relation(
    id: u64,
    source: ClaimId,
    target: ClaimId,
    kind: ClaimRelationKind,
    recorded_at: i64,
) -> Result<ClaimRelation, HarnessError> {
    Ok(ClaimRelation::record(
        NewClaimRelation::new(
            edge_id(id),
            source,
            target,
            kind,
            EdgeProvenance::new(provenance(id), None),
            edge_scope(),
            StructuredValue::empty(),
        )
        .map_err(|_| HarnessError("fixture Claim relation is invalid".to_owned()))?,
        RecordedTime::new(timestamp(recorded_at)),
    ))
}

fn materialize_evidence(
    index: usize,
    claim: &Claim,
) -> Result<ClaimEvidenceRelation, HarnessError> {
    let suffix = 2_000_000 + u64::try_from(index).unwrap_or(0) + numeric_id(claim.claim_id());
    Ok(ClaimEvidenceRelation::record(
        NewClaimEvidenceRelation::new(
            edge_id(suffix),
            claim.claim_id(),
            EventEvidenceReferenceKey::new(event_id(suffix), 0)
                .map_err(|_| HarnessError("fixture Evidence reference is invalid".to_owned()))?,
            match numeric_id(claim.claim_id()) % 4 {
                0 => EvidenceRelationKind::Supports,
                1 => EvidenceRelationKind::Contradicts,
                2 => EvidenceRelationKind::DerivedFrom,
                _ => EvidenceRelationKind::DependsOn,
            },
            EdgeProvenance::new(provenance(suffix), None),
            edge_scope(),
            StructuredValue::empty(),
        ),
        RecordedTime::new(timestamp(500 + i64::try_from(index).unwrap_or(0))),
    ))
}

fn supported_validations(claim: &Claim, evaluated_at: ExactTimestamp) -> Vec<BoundValidatorResult> {
    let schema_reason = match numeric_id(claim.claim_id()) % 3 {
        0 => ReasonCode::ClaimSchemaValid,
        1 => ReasonCode::ClaimSchemaUnavailable,
        _ => ReasonCode::ClaimSchemaRejected,
    };
    let mut values = vec![
        bound(
            claim.claim_id(),
            evaluated_at,
            ValidatorKind::Schema,
            schema_reason,
        ),
        bound(
            claim.claim_id(),
            evaluated_at,
            ValidatorKind::Signature,
            ReasonCode::SourceSignatureValid,
        ),
        bound(
            claim.claim_id(),
            evaluated_at,
            ValidatorKind::SourceRegistration,
            ReasonCode::SourcePolicyMatchedLocalCandidate,
        ),
    ];
    values.push(if claim.valid_time().contains(evaluated_at) {
        bound(
            claim.claim_id(),
            evaluated_at,
            ValidatorKind::Expiry,
            ReasonCode::ClaimCurrent,
        )
    } else if evaluated_at < claim.valid_time().start() {
        bound(
            claim.claim_id(),
            evaluated_at,
            ValidatorKind::Expiry,
            ReasonCode::ClaimNotYetValid,
        )
    } else {
        bound(
            claim.claim_id(),
            evaluated_at,
            ValidatorKind::Expiry,
            ReasonCode::ClaimExpired,
        )
    });
    values
}

fn bound(
    claim_id: ClaimId,
    evaluated_at: ExactTimestamp,
    kind: ValidatorKind,
    reason: ReasonCode,
) -> BoundValidatorResult {
    BoundValidatorResult::new(
        ValidationTarget::claim(claim_id),
        evaluated_at,
        ValidatorResult::new(kind, reason.verdict(), [reason]).expect("matched reason"),
    )
}

fn scope() -> ClaimScope {
    ClaimScope::new(
        site_id(4),
        ScopeDimensions::new(scope_id(4), None, None, None, None, None),
        ScopeValue::new("property-test").expect("static scope"),
        None,
        vec![],
        PrivacyClass::SiteInternal,
    )
    .expect("static Claim scope")
}

fn edge_scope() -> EdgeScope {
    EdgeScope::new(
        scope_id(4),
        site_id(4),
        ScopeValue::new("property-test").expect("static scope"),
    )
}

fn provenance(value: u64) -> ClaimProvenance {
    ClaimProvenance::new(
        event_id(value),
        actor_id(3),
        Proposer::Service(ProposerVersion::new("property-harness/v1").expect("static version")),
    )
}

fn timestamp(seconds: i64) -> ExactTimestamp {
    ExactTimestamp::new(seconds, 0).expect("generated timestamp")
}

fn typed_uuid(domain: u8, value: u64) -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    bytes[0..6].copy_from_slice(&[0, 0, 0, 0, 0, domain]);
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    bytes[8..16].copy_from_slice(&(value | 0x8000_0000_0000_0000).to_be_bytes());
    bytes
}

fn claim_id(value: u64) -> ClaimId {
    ClaimId::from_bytes(typed_uuid(1, value)).expect("generated UUIDv7")
}
fn entity_id(value: u64) -> EntityId {
    EntityId::from_bytes(typed_uuid(2, value)).expect("generated UUIDv7")
}
fn event_id(value: u64) -> EventId {
    EventId::from_bytes(typed_uuid(3, value)).expect("generated UUIDv7")
}
fn actor_id(value: u64) -> ActorId {
    ActorId::from_bytes(typed_uuid(4, value)).expect("generated UUIDv7")
}
fn site_id(value: u64) -> SiteId {
    SiteId::from_bytes(typed_uuid(5, value)).expect("generated UUIDv7")
}
fn scope_id(value: u64) -> ScopeId {
    ScopeId::from_bytes(typed_uuid(6, value)).expect("generated UUIDv7")
}
fn edge_id(value: u64) -> EdgeId {
    EdgeId::from_bytes(typed_uuid(7, value)).expect("generated UUIDv7")
}
fn numeric_id(id: ClaimId) -> u64 {
    u64::from_be_bytes(id.as_bytes()[8..16].try_into().expect("eight bytes"))
        & 0x7fff_ffff_ffff_ffff
}

fn derive_seed(seed: [u8; 32], index: u64) -> [u8; 32] {
    let mut material = b"engram.claims-beliefs-property.case-seed.v1".to_vec();
    material.extend_from_slice(&seed);
    material.extend_from_slice(&index.to_be_bytes());
    engram_core::claim::Sha256Digest::digest(&material).into_bytes()
}

fn derive_stream(seed: [u8; 32], domain: u64) -> u64 {
    let mut material = b"engram.claims-beliefs-property.stream.v1".to_vec();
    material.extend_from_slice(&seed);
    material.extend_from_slice(&domain.to_be_bytes());
    let derived = engram_core::claim::Sha256Digest::digest(&material).into_bytes();
    u64::from_be_bytes(derived[..8].try_into().expect("eight bytes"))
}

fn seed_from_material(material: &[u8]) -> [u8; 32] {
    let mut bytes = b"engram.claims-beliefs-property.material.v1".to_vec();
    bytes.extend_from_slice(material);
    engram_core::claim::Sha256Digest::digest(&bytes).into_bytes()
}

fn reverse_request(history: &MaterializedHistory) -> StarterProjectionRequest {
    let mut claims = history.claims.clone();
    let mut relations = history.relations.clone();
    let mut evidence = history.evidence.clone();
    let mut validations = history.validations.clone();
    claims.reverse();
    relations.reverse();
    evidence.reverse();
    validations.reverse();
    StarterProjectionRequest::new(
        StarterProjectionTarget::new(
            history.subject,
            Predicate::new("owned_by").expect("static predicate"),
            scope(),
            StarterProfile::OwnedByV1,
            history.evaluated_at,
        ),
        claims,
        relations,
        evidence,
        validations,
    )
}

fn shuffle<T>(values: &mut [T], mut state: u64) {
    for index in (1..values.len()).rev() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        values.swap(
            index,
            usize::try_from(state).unwrap_or(usize::MAX) % (index + 1),
        );
    }
}

struct Generator(u64);

impl Generator {
    fn new(seed: [u8; 32]) -> Self {
        Self(derive_stream(seed, 0x4745_4e45_5241_544f))
    }

    fn bounded(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(2_862_933_555_777_941_757)
            .wrapping_add(3_037_000_493);
        if bound == 0 {
            0
        } else {
            self.0 % bound
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(
        String::with_capacity(bytes.len().saturating_mul(2)),
        |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to a String cannot fail");
            output
        },
    )
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex(&engram_core::claim::Sha256Digest::digest(bytes).into_bytes())
}

#[allow(clippy::needless_pass_by_value, reason = "map_err passes owned errors")]
fn io_error(error: std::io::Error) -> HarnessError {
    HarnessError(format!("property report I/O failed: {error}"))
}

#[allow(clippy::needless_pass_by_value, reason = "map_err passes owned errors")]
fn json_error(error: serde_json::Error) -> HarnessError {
    HarnessError(format!("property fixture/report JSON failed: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_histories_are_acyclic_and_replayable() {
        for index in 0..32 {
            let seed = derive_seed([9; 32], index);
            let history = generate_history(seed, index);
            for edge in &history.relations {
                assert!(edge.source > edge.target);
            }
            let materialized = materialize(&history).unwrap();
            check_history(&materialized, history.arrival_seed.as_bytes()).unwrap();
        }
    }

    #[test]
    fn fixture_round_trip_is_byte_idempotent() {
        for tracked in regression_fixtures().unwrap() {
            let fixture = tracked.fixture;
            let mut bytes = serde_json::to_vec_pretty(&fixture).unwrap();
            bytes.push(b'\n');
            let decoded: Fixture = serde_json::from_slice(&bytes).unwrap();
            let mut replay = serde_json::to_vec_pretty(&decoded).unwrap();
            replay.push(b'\n');
            assert_eq!(bytes, replay);
        }
    }

    #[test]
    fn promoted_counterexample_envelope_replays_without_rewriting() {
        let history = generate_history([0x41; 32], 17);
        let seed = hex(&[0x41; 32]);
        let bytes = serde_json::to_vec(&json!({
            "schema_version": 1,
            "name": "generated-smoke-17-deterministic-replay",
            "generator_schema_version": 1,
            "shrinker_schema_version": 1,
            "minimized": true,
            "profile": "smoke",
            "seed": seed,
            "case_index": 17,
            "invariant": "DETERMINISTIC_REPLAY",
            "reason": "synthetic promoted fixture",
            "reproduction_command": format!(
                "cargo run --locked -p engram-property-tests -- --cases 18 --seed {seed}"
            ),
            "promotion_path": "tests/property/beliefs/fixtures/regressions/generated-smoke-17-deterministic-replay.json",
            "history": history,
        }))
        .unwrap();
        let fixture = decode_fixture(&bytes).unwrap();
        let materialized = materialize(&fixture.history).unwrap();
        check_history(&materialized, fixture.history.arrival_seed.as_bytes()).unwrap();
    }

    #[test]
    fn generated_corpus_covers_bounded_history_classes() {
        let mut statuses = BTreeSet::new();
        let mut relation_kinds = BTreeSet::new();
        let mut pair_verdicts = BTreeSet::new();
        let mut evidence_kinds = BTreeSet::new();
        let mut saw_open_interval = false;
        let mut saw_bounded_interval = false;
        let mut saw_late_record = false;

        for index in 0..512 {
            let seed = derive_seed([0x6d; 32], index);
            let history = generate_history(seed, index);
            for claim in &history.claims {
                statuses.insert(claim.status.clone());
                evidence_kinds.insert(claim.id % 4);
                saw_open_interval |= claim.valid_end.is_none();
                saw_bounded_interval |= claim.valid_end.is_some();
                saw_late_record |= claim.recorded_at > history.evaluated_at;
            }
            for relation in &history.relations {
                relation_kinds.insert(relation.kind.clone());
                assert!(relation.source > relation.target);
            }
            for pair in &history.pair_validations {
                pair_verdicts.insert(pair.verdict.clone());
            }
        }

        assert_eq!(statuses.len(), 8);
        assert_eq!(relation_kinds.len(), 6);
        assert_eq!(
            pair_verdicts,
            BTreeSet::from(["SUPPORT".to_owned(), "UNKNOWN".to_owned()])
        );
        assert_eq!(evidence_kinds, BTreeSet::from([0, 1, 2, 3]));
        assert!(saw_open_interval && saw_bounded_interval && saw_late_record);
    }
}
