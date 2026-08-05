//! Deterministic, consumer-bounded views over one canonical memory bundle.

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
};

use engram_query::{QueryScope, TimestampMicros};
use serde::Serialize;
use uuid::Uuid;

pub const COMPILER_VERSION: &str = "engram-compiler/prototype-v0";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ViewFormat {
    Structured,
    PlannerText,
    BehaviorTreeBlackboard,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BeliefStatus {
    Unknown,
    Provisional,
    Corroborated,
    Disputed,
    Stale,
    Superseded,
    Redacted,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UncertaintyMask {
    Unknown,
    Provisional,
    Corroborated,
    Disputed,
    Stale,
    Superseded,
    Redacted,
}

impl From<BeliefStatus> for UncertaintyMask {
    fn from(status: BeliefStatus) -> Self {
        match status {
            BeliefStatus::Unknown => Self::Unknown,
            BeliefStatus::Provisional => Self::Provisional,
            BeliefStatus::Corroborated => Self::Corroborated,
            BeliefStatus::Disputed => Self::Disputed,
            BeliefStatus::Stale => Self::Stale,
            BeliefStatus::Superseded => Self::Superseded,
            BeliefStatus::Redacted => Self::Redacted,
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MemoryValue {
    Entity(Uuid),
    Text(String),
    Integer(i64),
    Boolean(bool),
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct EvidenceCitation {
    pub claim_id: Uuid,
    pub evidence_id: Uuid,
    pub source: String,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct MemoryEntity {
    pub entity_id: Uuid,
    pub entity_type: String,
    pub display_name: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct MemoryActionability {
    pub memory_actionable: bool,
    pub reason: String,
    pub recommended_verification: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CurrentBelief {
    pub belief_id: Uuid,
    pub subject_entity_id: Uuid,
    pub predicate: String,
    pub selected_value: Option<MemoryValue>,
    pub alternative_values: Vec<MemoryValue>,
    pub probability_ppm: u32,
    pub status: BeliefStatus,
    pub actionability: MemoryActionability,
    pub supporting_claim_ids: Vec<Uuid>,
    pub contradicting_claim_ids: Vec<Uuid>,
    pub citations: Vec<EvidenceCitation>,
    pub projection_version: String,
    pub adjudicator_version: String,
    pub decision_critical: bool,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct MemoryConflict {
    pub conflict_id: Uuid,
    pub belief_ids: Vec<Uuid>,
    pub claim_ids: Vec<Uuid>,
    pub summary: String,
    pub recommended_verification: String,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct MemoryUnknown {
    pub subject_entity_id: Uuid,
    pub predicate: String,
    pub reason: String,
    pub recommended_verification: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryBundle {
    pub query_id: Uuid,
    pub scope: QueryScope,
    pub snapshot_version: String,
    pub expires_at: TimestampMicros,
    pub entities: Vec<MemoryEntity>,
    pub beliefs: Vec<CurrentBelief>,
    pub conflicts: Vec<MemoryConflict>,
    pub unknowns: Vec<MemoryUnknown>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaskContext {
    pub task_id: Uuid,
    pub description: String,
    pub focus_entity_ids: Vec<Uuid>,
    pub required_predicates: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsumerManifest {
    pub consumer_id: String,
    pub version: String,
    pub manifest_hash: String,
    pub accepted_formats: Vec<ViewFormat>,
    pub allowed_predicates: Vec<String>,
    pub max_items: usize,
    pub max_text_bytes: usize,
    pub supports_uncertainty: bool,
    pub supports_citations: bool,
    pub requires_current_authority: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompileBudget {
    pub max_items: usize,
    pub max_text_bytes: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompileRequest {
    pub bundle: MemoryBundle,
    pub task: TaskContext,
    pub consumer: ConsumerManifest,
    pub budget: CompileBudget,
    pub now: TimestampMicros,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ValidityMask {
    pub current: bool,
    pub uncertainty: UncertaintyMask,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ActionabilityMask {
    pub memory_actionable: bool,
    pub verification_required: bool,
    pub reason: String,
    pub recommended_verification: String,
    pub current_authority_still_required: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CompiledBelief {
    pub belief_id: Uuid,
    pub subject_entity_id: Uuid,
    pub predicate: String,
    pub candidate_value: Option<MemoryValue>,
    pub alternative_values: Vec<MemoryValue>,
    pub probability_ppm: u32,
    pub status: BeliefStatus,
    pub validity: ValidityMask,
    pub actionability: ActionabilityMask,
    pub supporting_claim_ids: Vec<Uuid>,
    pub contradicting_claim_ids: Vec<Uuid>,
    pub citations: Vec<EvidenceCitation>,
    pub projection_version: String,
    pub adjudicator_version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StructuredView {
    pub entities: Vec<MemoryEntity>,
    pub beliefs: Vec<CompiledBelief>,
    pub conflicts: Vec<MemoryConflict>,
    pub unknowns: Vec<MemoryUnknown>,
    pub citations: Vec<EvidenceCitation>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BlackboardEntry {
    pub candidate_value: Option<MemoryValue>,
    pub alternative_values: Vec<MemoryValue>,
    pub probability_ppm: u32,
    pub status: BeliefStatus,
    pub validity: ValidityMask,
    pub actionability: ActionabilityMask,
    pub belief_id: Uuid,
    pub claim_ids: Vec<Uuid>,
    pub evidence_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BlackboardView {
    pub entries: BTreeMap<String, BlackboardEntry>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OmissionReason {
    PredicateNotAllowed,
    BudgetExceeded,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Omission {
    pub belief_id: Uuid,
    pub predicate: String,
    pub reason: OmissionReason,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CompiledMemory {
    pub query_id: Uuid,
    pub snapshot_version: String,
    pub expires_at: TimestampMicros,
    pub compiler_version: &'static str,
    pub consumer_id: String,
    pub consumer_version: String,
    pub consumer_manifest_hash: String,
    pub task_id: Uuid,
    pub task_description: String,
    pub structured: StructuredView,
    pub planner_text: String,
    pub blackboard: BlackboardView,
    pub omissions: Vec<Omission>,
    pub recommended_verification: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompilerError {
    MissingField(&'static str),
    NilId(&'static str),
    InvalidProbability {
        belief_id: Uuid,
        probability_ppm: u32,
    },
    InvalidBudget,
    TaskScopeMismatch,
    ConsumerScopeMismatch,
    BundleExpired,
    UnsupportedFormat(ViewFormat),
    UncertaintyUnsupported,
    CitationsUnsupported,
    RequiredPredicateNotAllowed(String),
    UnknownPredicateNotAllowed(String),
    MissingEntity(Uuid),
    DuplicateEntity(Uuid),
    DuplicateBelief(Uuid),
    DuplicateSubjectPredicate {
        subject_entity_id: Uuid,
        predicate: String,
    },
    MissingSelectedValue(Uuid),
    UnexpectedUnknownValue(Uuid),
    MissingVerification(Uuid),
    MissingConflictBelief(Uuid),
    BudgetCannotPreserveRequired {
        required: usize,
        available: usize,
    },
    TextBudgetCannotPreserveRequired {
        required: usize,
        available: usize,
    },
}

impl fmt::Display for CompilerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl Error for CompilerError {}

/// Compiles one canonical snapshot into three consumer-bounded views.
///
/// # Errors
///
/// Returns [`CompilerError`] when scope, manifest, bundle, expiry, uncertainty,
/// citations, or budget cannot be preserved without weakening the input.
pub fn compile(request: CompileRequest) -> Result<CompiledMemory, CompilerError> {
    let PreparedInput {
        bundle,
        task,
        consumer,
        limits,
        allowed_predicates,
        required_predicates,
        entity_map,
    } = prepare(request)?;
    let ItemSelection {
        mut beliefs,
        mut omissions,
        required_belief_ids,
    } = select_items(
        bundle.beliefs,
        &bundle.conflicts,
        &bundle.unknowns,
        &task,
        &allowed_predicates,
        &required_predicates,
        limits.max_items,
    )?;
    let planner_text = fit_text_budget(
        &mut beliefs,
        &mut omissions,
        &required_belief_ids,
        &bundle.conflicts,
        &bundle.unknowns,
        &entity_map,
        limits.max_text_bytes,
    )?;

    let recommendations = collect_recommendations(&beliefs, &bundle.conflicts, &bundle.unknowns);
    let structured_beliefs = beliefs
        .iter()
        .map(|belief| compiled_belief(belief, consumer.requires_current_authority))
        .collect::<Vec<_>>();
    let citations = beliefs
        .iter()
        .flat_map(|belief| belief.citations.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let entities = selected_entities(&beliefs, &bundle.unknowns, &entity_map);
    let blackboard = blackboard(&structured_beliefs);

    Ok(CompiledMemory {
        query_id: bundle.query_id,
        snapshot_version: bundle.snapshot_version,
        expires_at: bundle.expires_at,
        compiler_version: COMPILER_VERSION,
        consumer_id: consumer.consumer_id,
        consumer_version: consumer.version,
        consumer_manifest_hash: consumer.manifest_hash,
        task_id: task.task_id,
        task_description: task.description,
        structured: StructuredView {
            entities,
            beliefs: structured_beliefs,
            conflicts: bundle.conflicts,
            unknowns: bundle.unknowns,
            citations,
        },
        planner_text,
        blackboard,
        omissions,
        recommended_verification: recommendations,
    })
}

struct ItemSelection {
    beliefs: Vec<CurrentBelief>,
    omissions: Vec<Omission>,
    required_belief_ids: BTreeSet<Uuid>,
}

fn select_items(
    beliefs: Vec<CurrentBelief>,
    conflicts: &[MemoryConflict],
    unknowns: &[MemoryUnknown],
    task: &TaskContext,
    allowed_predicates: &BTreeSet<String>,
    required_predicates: &BTreeSet<String>,
    max_items: usize,
) -> Result<ItemSelection, CompilerError> {
    let conflict_belief_ids = conflicts
        .iter()
        .flat_map(|conflict| conflict.belief_ids.iter().copied())
        .collect::<BTreeSet<_>>();
    let mut omissions = Vec::new();
    let mut required = Vec::new();
    let mut optional = Vec::new();
    for belief in beliefs {
        let is_required = belief_required(&belief, task, required_predicates, &conflict_belief_ids);
        if !allowed_predicates.contains(&belief.predicate) {
            if is_required {
                return Err(CompilerError::RequiredPredicateNotAllowed(belief.predicate));
            }
            omissions.push(Omission {
                belief_id: belief.belief_id,
                predicate: belief.predicate,
                reason: OmissionReason::PredicateNotAllowed,
            });
        } else if is_required {
            required.push(belief);
        } else {
            optional.push(belief);
        }
    }
    sort_beliefs(&mut required);
    optional.sort_by(|left, right| {
        task_priority(left, task)
            .cmp(&task_priority(right, task))
            .then_with(|| belief_key(left).cmp(&belief_key(right)))
    });
    let required_items = required.len() + conflicts.len() + unknowns.len();
    if required_items > max_items {
        return Err(CompilerError::BudgetCannotPreserveRequired {
            required: required_items,
            available: max_items,
        });
    }
    let required_ids = required
        .iter()
        .map(|belief| belief.belief_id)
        .collect::<BTreeSet<_>>();
    let mut selected = required;
    for belief in optional {
        if selected.len() + conflicts.len() + unknowns.len() < max_items {
            selected.push(belief);
        } else {
            omissions.push(Omission {
                belief_id: belief.belief_id,
                predicate: belief.predicate,
                reason: OmissionReason::BudgetExceeded,
            });
        }
    }
    sort_beliefs(&mut selected);
    omissions.sort();
    Ok(ItemSelection {
        beliefs: selected,
        omissions,
        required_belief_ids: required_ids,
    })
}

fn fit_text_budget(
    selected: &mut Vec<CurrentBelief>,
    omissions: &mut Vec<Omission>,
    required_belief_ids: &BTreeSet<Uuid>,
    conflicts: &[MemoryConflict],
    unknowns: &[MemoryUnknown],
    entities: &BTreeMap<Uuid, MemoryEntity>,
    max_text_bytes: usize,
) -> Result<String, CompilerError> {
    loop {
        let recommendations = collect_recommendations(selected, conflicts, unknowns);
        let text = render_planner_text(selected, conflicts, unknowns, &recommendations, entities);
        if text.len() <= max_text_bytes {
            return Ok(text);
        }
        let Some(index) = selected
            .iter()
            .rposition(|belief| !required_belief_ids.contains(&belief.belief_id))
        else {
            return Err(CompilerError::TextBudgetCannotPreserveRequired {
                required: text.len(),
                available: max_text_bytes,
            });
        };
        let belief = selected.remove(index);
        omissions.push(Omission {
            belief_id: belief.belief_id,
            predicate: belief.predicate,
            reason: OmissionReason::BudgetExceeded,
        });
        omissions.sort();
    }
}

#[derive(Debug)]
struct PreparedInput {
    bundle: MemoryBundle,
    task: TaskContext,
    consumer: ConsumerManifest,
    limits: CompileBudget,
    allowed_predicates: BTreeSet<String>,
    required_predicates: BTreeSet<String>,
    entity_map: BTreeMap<Uuid, MemoryEntity>,
}

fn prepare(mut request: CompileRequest) -> Result<PreparedInput, CompilerError> {
    validate_scope(&request.bundle.scope)?;
    validate_id(request.bundle.query_id, "query_id")?;
    validate_id(request.task.task_id, "task_id")?;
    if request.bundle.scope.task_id != request.task.task_id {
        return Err(CompilerError::TaskScopeMismatch);
    }
    if request.now >= request.bundle.expires_at {
        return Err(CompilerError::BundleExpired);
    }
    request.bundle.snapshot_version =
        required_text(&request.bundle.snapshot_version, "snapshot_version")?;
    request.task.description = required_text(&request.task.description, "task_description")?;
    validate_manifest(&mut request.consumer)?;
    if request.bundle.scope.consumer.trim() != request.consumer.consumer_id {
        return Err(CompilerError::ConsumerScopeMismatch);
    }
    if request.budget.max_items == 0
        || request.budget.max_text_bytes == 0
        || request.consumer.max_items == 0
        || request.consumer.max_text_bytes == 0
    {
        return Err(CompilerError::InvalidBudget);
    }
    let limits = CompileBudget {
        max_items: request.budget.max_items.min(request.consumer.max_items),
        max_text_bytes: request
            .budget
            .max_text_bytes
            .min(request.consumer.max_text_bytes),
    };
    let allowed_predicates =
        normalized_text_set(&request.consumer.allowed_predicates, "allowed_predicate")?;
    let required_predicates =
        normalized_text_set(&request.task.required_predicates, "required_predicate")?;
    if let Some(predicate) = required_predicates
        .iter()
        .find(|predicate| !allowed_predicates.contains(*predicate))
    {
        return Err(CompilerError::RequiredPredicateNotAllowed(
            predicate.clone(),
        ));
    }
    request.task.focus_entity_ids.sort_unstable();
    request.task.focus_entity_ids.dedup();
    for entity_id in &request.task.focus_entity_ids {
        validate_id(*entity_id, "focus_entity_id")?;
    }
    let entity_map = validate_entities(&mut request.bundle.entities)?;
    validate_beliefs(
        &mut request.bundle.beliefs,
        &entity_map,
        request.consumer.supports_uncertainty,
        request.consumer.supports_citations,
    )?;
    let belief_ids = request
        .bundle
        .beliefs
        .iter()
        .map(|belief| belief.belief_id)
        .collect::<BTreeSet<_>>();
    validate_conflicts(&mut request.bundle.conflicts, &belief_ids)?;
    validate_unknowns(
        &mut request.bundle.unknowns,
        &entity_map,
        &allowed_predicates,
    )?;
    Ok(PreparedInput {
        bundle: request.bundle,
        task: request.task,
        consumer: request.consumer,
        limits,
        allowed_predicates,
        required_predicates,
        entity_map,
    })
}

fn validate_scope(scope: &QueryScope) -> Result<(), CompilerError> {
    validate_id(scope.tenant_id, "tenant_id")?;
    validate_id(scope.site_id, "site_id")?;
    validate_id(scope.principal_id, "principal_id")?;
    validate_id(scope.on_behalf_of_id, "on_behalf_of_id")?;
    validate_id(scope.task_id, "scope.task_id")?;
    required_text(&scope.purpose, "purpose")?;
    required_text(&scope.consumer, "scope.consumer")?;
    if scope.allowed_privacy_classes.is_empty() {
        return Err(CompilerError::MissingField("allowed_privacy_classes"));
    }
    Ok(())
}

fn validate_manifest(manifest: &mut ConsumerManifest) -> Result<(), CompilerError> {
    manifest.consumer_id = required_text(&manifest.consumer_id, "consumer_id")?;
    manifest.version = required_text(&manifest.version, "consumer_version")?;
    manifest.manifest_hash = required_text(&manifest.manifest_hash, "consumer_manifest_hash")?;
    let accepted = manifest
        .accepted_formats
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    for format in [
        ViewFormat::Structured,
        ViewFormat::PlannerText,
        ViewFormat::BehaviorTreeBlackboard,
    ] {
        if !accepted.contains(&format) {
            return Err(CompilerError::UnsupportedFormat(format));
        }
    }
    Ok(())
}

fn validate_entities(
    entities: &mut [MemoryEntity],
) -> Result<BTreeMap<Uuid, MemoryEntity>, CompilerError> {
    let mut result = BTreeMap::new();
    for entity in entities {
        validate_id(entity.entity_id, "entity_id")?;
        entity.entity_type = required_text(&entity.entity_type, "entity_type")?;
        entity.display_name = required_text(&entity.display_name, "entity_display_name")?;
        if result.insert(entity.entity_id, entity.clone()).is_some() {
            return Err(CompilerError::DuplicateEntity(entity.entity_id));
        }
    }
    Ok(result)
}

fn validate_beliefs(
    beliefs: &mut [CurrentBelief],
    entities: &BTreeMap<Uuid, MemoryEntity>,
    supports_uncertainty: bool,
    supports_citations: bool,
) -> Result<(), CompilerError> {
    let mut ids = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for belief in beliefs {
        validate_id(belief.belief_id, "belief_id")?;
        if !ids.insert(belief.belief_id) {
            return Err(CompilerError::DuplicateBelief(belief.belief_id));
        }
        if !entities.contains_key(&belief.subject_entity_id) {
            return Err(CompilerError::MissingEntity(belief.subject_entity_id));
        }
        belief.predicate = required_text(&belief.predicate, "predicate")?;
        if !keys.insert((belief.subject_entity_id, belief.predicate.clone())) {
            return Err(CompilerError::DuplicateSubjectPredicate {
                subject_entity_id: belief.subject_entity_id,
                predicate: belief.predicate.clone(),
            });
        }
        if belief.probability_ppm > 1_000_000 {
            return Err(CompilerError::InvalidProbability {
                belief_id: belief.belief_id,
                probability_ppm: belief.probability_ppm,
            });
        }
        if belief.status == BeliefStatus::Unknown && belief.selected_value.is_some() {
            return Err(CompilerError::UnexpectedUnknownValue(belief.belief_id));
        }
        if belief.status != BeliefStatus::Unknown && belief.selected_value.is_none() {
            return Err(CompilerError::MissingSelectedValue(belief.belief_id));
        }
        for value in belief
            .selected_value
            .iter()
            .chain(&belief.alternative_values)
        {
            if let MemoryValue::Entity(entity_id) = value {
                if !entities.contains_key(entity_id) {
                    return Err(CompilerError::MissingEntity(*entity_id));
                }
            }
        }
        if uncertain(belief.status) && !supports_uncertainty {
            return Err(CompilerError::UncertaintyUnsupported);
        }
        if !belief.citations.is_empty() && !supports_citations {
            return Err(CompilerError::CitationsUnsupported);
        }
        normalize_belief(belief)?;
        if verification_required(belief.status, belief.actionability.memory_actionable)
            && belief.actionability.recommended_verification.is_empty()
        {
            return Err(CompilerError::MissingVerification(belief.belief_id));
        }
    }
    Ok(())
}

fn normalize_belief(belief: &mut CurrentBelief) -> Result<(), CompilerError> {
    belief.actionability.reason =
        required_text(&belief.actionability.reason, "actionability.reason")?;
    belief.actionability.recommended_verification = belief
        .actionability
        .recommended_verification
        .trim()
        .to_owned();
    belief.projection_version = required_text(&belief.projection_version, "projection_version")?;
    belief.adjudicator_version = required_text(&belief.adjudicator_version, "adjudicator_version")?;
    belief.alternative_values.sort();
    belief.alternative_values.dedup();
    belief.supporting_claim_ids.sort_unstable();
    belief.supporting_claim_ids.dedup();
    belief.contradicting_claim_ids.sort_unstable();
    belief.contradicting_claim_ids.dedup();
    belief.citations.sort();
    belief.citations.dedup();
    for citation in &mut belief.citations {
        validate_id(citation.claim_id, "citation.claim_id")?;
        validate_id(citation.evidence_id, "citation.evidence_id")?;
        citation.source = required_text(&citation.source, "citation.source")?;
    }
    Ok(())
}

fn validate_conflicts(
    conflicts: &mut [MemoryConflict],
    belief_ids: &BTreeSet<Uuid>,
) -> Result<(), CompilerError> {
    for conflict in conflicts.iter_mut() {
        validate_id(conflict.conflict_id, "conflict_id")?;
        conflict.summary = required_text(&conflict.summary, "conflict.summary")?;
        conflict.recommended_verification = required_text(
            &conflict.recommended_verification,
            "conflict.recommended_verification",
        )?;
        conflict.belief_ids.sort_unstable();
        conflict.belief_ids.dedup();
        for belief_id in &conflict.belief_ids {
            if !belief_ids.contains(belief_id) {
                return Err(CompilerError::MissingConflictBelief(*belief_id));
            }
        }
        conflict.claim_ids.sort_unstable();
        conflict.claim_ids.dedup();
    }
    conflicts.sort();
    Ok(())
}

fn validate_unknowns(
    unknowns: &mut [MemoryUnknown],
    entities: &BTreeMap<Uuid, MemoryEntity>,
    allowed_predicates: &BTreeSet<String>,
) -> Result<(), CompilerError> {
    for unknown in unknowns.iter_mut() {
        if !entities.contains_key(&unknown.subject_entity_id) {
            return Err(CompilerError::MissingEntity(unknown.subject_entity_id));
        }
        unknown.predicate = required_text(&unknown.predicate, "unknown.predicate")?;
        if !allowed_predicates.contains(&unknown.predicate) {
            return Err(CompilerError::UnknownPredicateNotAllowed(
                unknown.predicate.clone(),
            ));
        }
        unknown.reason = required_text(&unknown.reason, "unknown.reason")?;
        unknown.recommended_verification = required_text(
            &unknown.recommended_verification,
            "unknown.recommended_verification",
        )?;
    }
    unknowns.sort();
    Ok(())
}

fn belief_required(
    belief: &CurrentBelief,
    task: &TaskContext,
    required_predicates: &BTreeSet<String>,
    conflict_belief_ids: &BTreeSet<Uuid>,
) -> bool {
    belief.decision_critical
        || matches!(
            belief.status,
            BeliefStatus::Disputed | BeliefStatus::Unknown
        )
        || !belief.contradicting_claim_ids.is_empty()
        || conflict_belief_ids.contains(&belief.belief_id)
        || (required_predicates.contains(&belief.predicate)
            && (task.focus_entity_ids.is_empty()
                || task.focus_entity_ids.contains(&belief.subject_entity_id)))
}

const fn uncertain(status: BeliefStatus) -> bool {
    !matches!(status, BeliefStatus::Corroborated)
}

const fn verification_required(status: BeliefStatus, requested_actionable: bool) -> bool {
    !requested_actionable
        || !matches!(
            status,
            BeliefStatus::Provisional | BeliefStatus::Corroborated
        )
}

fn task_priority(belief: &CurrentBelief, task: &TaskContext) -> u8 {
    if task.focus_entity_ids.contains(&belief.subject_entity_id)
        && task.required_predicates.contains(&belief.predicate)
    {
        0
    } else if task.focus_entity_ids.contains(&belief.subject_entity_id)
        || task.required_predicates.contains(&belief.predicate)
    {
        1
    } else {
        2
    }
}

fn belief_key(belief: &CurrentBelief) -> (Uuid, &str, Uuid) {
    (
        belief.subject_entity_id,
        belief.predicate.as_str(),
        belief.belief_id,
    )
}

fn sort_beliefs(beliefs: &mut [CurrentBelief]) {
    beliefs.sort_by(|left, right| belief_key(left).cmp(&belief_key(right)));
}

fn compiled_belief(belief: &CurrentBelief, authority_required: bool) -> CompiledBelief {
    let current = !matches!(
        belief.status,
        BeliefStatus::Stale | BeliefStatus::Superseded | BeliefStatus::Redacted
    );
    let memory_actionable = belief.actionability.memory_actionable
        && matches!(
            belief.status,
            BeliefStatus::Provisional | BeliefStatus::Corroborated
        );
    let verification_required = !memory_actionable;
    CompiledBelief {
        belief_id: belief.belief_id,
        subject_entity_id: belief.subject_entity_id,
        predicate: belief.predicate.clone(),
        candidate_value: if belief.status == BeliefStatus::Unknown {
            None
        } else {
            belief.selected_value.clone()
        },
        alternative_values: belief.alternative_values.clone(),
        probability_ppm: belief.probability_ppm,
        status: belief.status,
        validity: ValidityMask {
            current,
            uncertainty: belief.status.into(),
        },
        actionability: ActionabilityMask {
            memory_actionable,
            verification_required,
            reason: belief.actionability.reason.clone(),
            recommended_verification: belief.actionability.recommended_verification.clone(),
            current_authority_still_required: authority_required,
        },
        supporting_claim_ids: belief.supporting_claim_ids.clone(),
        contradicting_claim_ids: belief.contradicting_claim_ids.clone(),
        citations: belief.citations.clone(),
        projection_version: belief.projection_version.clone(),
        adjudicator_version: belief.adjudicator_version.clone(),
    }
}

fn collect_recommendations(
    beliefs: &[CurrentBelief],
    conflicts: &[MemoryConflict],
    unknowns: &[MemoryUnknown],
) -> Vec<String> {
    beliefs
        .iter()
        .filter_map(|belief| {
            let value = belief.actionability.recommended_verification.trim();
            (!value.is_empty()).then(|| value.to_owned())
        })
        .chain(
            conflicts
                .iter()
                .map(|conflict| conflict.recommended_verification.clone()),
        )
        .chain(
            unknowns
                .iter()
                .map(|unknown| unknown.recommended_verification.clone()),
        )
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn render_planner_text(
    beliefs: &[CurrentBelief],
    conflicts: &[MemoryConflict],
    unknowns: &[MemoryUnknown],
    recommendations: &[String],
    entities: &BTreeMap<Uuid, MemoryEntity>,
) -> String {
    let mut lines = beliefs
        .iter()
        .map(|belief| belief_text(belief, entities))
        .collect::<Vec<_>>();
    lines.extend(conflicts.iter().map(|conflict| {
        format!(
            "CONFLICT: {} Verify via {}. [conflict={}; claims={}]",
            conflict.summary,
            conflict.recommended_verification,
            conflict.conflict_id,
            ids_text(&conflict.claim_ids)
        )
    }));
    lines.extend(unknowns.iter().map(|unknown| {
        format!(
            "UNKNOWN: {} {} has no asserted value: {} Verify via {}. [unknown={}:{}]",
            entity_text(unknown.subject_entity_id, entities),
            unknown.predicate,
            unknown.reason,
            unknown.recommended_verification,
            unknown.subject_entity_id,
            unknown.predicate
        )
    }));
    if !recommendations.is_empty() {
        lines.push(format!(
            "Recommended verification: {}.",
            recommendations.join(", ")
        ));
    }
    lines.join("\n")
}

fn belief_text(belief: &CurrentBelief, entities: &BTreeMap<Uuid, MemoryEntity>) -> String {
    let subject = entity_text(belief.subject_entity_id, entities);
    let candidate = belief
        .selected_value
        .as_ref()
        .map_or_else(|| "<none>".to_owned(), |value| value_text(value, entities));
    let citations = format!(
        "[belief={}; claims={}; evidence={}]",
        belief.belief_id,
        ids_text(
            &belief
                .supporting_claim_ids
                .iter()
                .chain(&belief.contradicting_claim_ids)
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        ),
        ids_text(
            &belief
                .citations
                .iter()
                .map(|citation| citation.evidence_id)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        )
    );
    match belief.status {
        BeliefStatus::Disputed => format!(
            "DISPUTED: {subject} {} has candidate {candidate}; do not treat as fact or act on it. Verify via {}. {citations}",
            belief.predicate, belief.actionability.recommended_verification
        ),
        BeliefStatus::Unknown => format!(
            "UNKNOWN: {subject} {} has no asserted value; do not act on it. Verify via {}. {citations}",
            belief.predicate, belief.actionability.recommended_verification
        ),
        BeliefStatus::Provisional => format!(
            "PROVISIONAL: {subject} may satisfy {} = {candidate}; memory_actionable={}. {citations}",
            belief.predicate, belief.actionability.memory_actionable
        ),
        BeliefStatus::Corroborated => format!(
            "Memory reports {subject} {} = {candidate}; status=CORROBORATED; confidence_ppm={}; memory_actionable={}. {citations}",
            belief.predicate, belief.probability_ppm, belief.actionability.memory_actionable
        ),
        BeliefStatus::Stale | BeliefStatus::Superseded | BeliefStatus::Redacted => format!(
            "{}: {subject} {} has non-current candidate {candidate}; do not act on it. Verify via {}. {citations}",
            status_text(belief.status),
            belief.predicate,
            belief.actionability.recommended_verification
        ),
    }
}

fn blackboard(beliefs: &[CompiledBelief]) -> BlackboardView {
    let entries = beliefs
        .iter()
        .map(|belief| {
            let key = format!("memory.{}.{}", belief.subject_entity_id, belief.predicate);
            let claim_ids = belief
                .supporting_claim_ids
                .iter()
                .chain(&belief.contradicting_claim_ids)
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let evidence_ids = belief
                .citations
                .iter()
                .map(|citation| citation.evidence_id)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            (
                key,
                BlackboardEntry {
                    candidate_value: belief.candidate_value.clone(),
                    alternative_values: belief.alternative_values.clone(),
                    probability_ppm: belief.probability_ppm,
                    status: belief.status,
                    validity: belief.validity.clone(),
                    actionability: belief.actionability.clone(),
                    belief_id: belief.belief_id,
                    claim_ids,
                    evidence_ids,
                },
            )
        })
        .collect();
    BlackboardView { entries }
}

fn selected_entities(
    beliefs: &[CurrentBelief],
    unknowns: &[MemoryUnknown],
    entities: &BTreeMap<Uuid, MemoryEntity>,
) -> Vec<MemoryEntity> {
    let mut selected = beliefs
        .iter()
        .map(|belief| belief.subject_entity_id)
        .chain(unknowns.iter().map(|unknown| unknown.subject_entity_id))
        .collect::<BTreeSet<_>>();
    for value in beliefs.iter().flat_map(|belief| {
        belief
            .selected_value
            .iter()
            .chain(&belief.alternative_values)
    }) {
        if let MemoryValue::Entity(entity_id) = value {
            selected.insert(*entity_id);
        }
    }
    selected
        .into_iter()
        .filter_map(|entity_id| entities.get(&entity_id).cloned())
        .collect()
}

fn entity_text(entity_id: Uuid, entities: &BTreeMap<Uuid, MemoryEntity>) -> String {
    entities.get(&entity_id).map_or_else(
        || entity_id.to_string(),
        |entity| format!("{} ({})", entity.display_name, entity.entity_id),
    )
}

fn value_text(value: &MemoryValue, entities: &BTreeMap<Uuid, MemoryEntity>) -> String {
    match value {
        MemoryValue::Entity(entity_id) => entity_text(*entity_id, entities),
        MemoryValue::Text(value) => {
            serde_json::to_string(value).expect("serializing a String cannot fail")
        }
        MemoryValue::Integer(value) => value.to_string(),
        MemoryValue::Boolean(value) => value.to_string(),
    }
}

fn ids_text(values: &[Uuid]) -> String {
    values
        .iter()
        .map(Uuid::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

const fn status_text(status: BeliefStatus) -> &'static str {
    match status {
        BeliefStatus::Unknown => "UNKNOWN",
        BeliefStatus::Provisional => "PROVISIONAL",
        BeliefStatus::Corroborated => "CORROBORATED",
        BeliefStatus::Disputed => "DISPUTED",
        BeliefStatus::Stale => "STALE",
        BeliefStatus::Superseded => "SUPERSEDED",
        BeliefStatus::Redacted => "REDACTED",
    }
}

fn normalized_text_set(
    values: &[String],
    field: &'static str,
) -> Result<BTreeSet<String>, CompilerError> {
    values
        .iter()
        .map(|value| required_text(value, field))
        .collect()
}

fn required_text(value: &str, field: &'static str) -> Result<String, CompilerError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(CompilerError::MissingField(field));
    }
    Ok(value.to_owned())
}

fn validate_id(value: Uuid, field: &'static str) -> Result<(), CompilerError> {
    if value.is_nil() {
        return Err(CompilerError::NilId(field));
    }
    Ok(())
}
