use engram_compiler::{
    compile, BeliefStatus, CompileBudget, CompileRequest, CompilerError, ConsumerManifest,
    CurrentBelief, EvidenceCitation, MemoryActionability, MemoryBundle, MemoryConflict,
    MemoryEntity, MemoryUnknown, MemoryValue, OmissionReason, TaskContext, UncertaintyMask,
    ViewFormat,
};
use engram_query::{PrivacyClass, QueryScope, TimestampMicros};
use uuid::Uuid;

#[test]
fn one_scoped_bundle_compiles_to_three_grounded_uncertainty_preserving_views() {
    let output = compile(request()).expect("fixture compiles");

    assert_eq!(output.query_id, id(100));
    assert_eq!(output.snapshot_version, "snapshot-v1");
    assert_eq!(output.expires_at, TimestampMicros::new(2_000_000));
    assert_eq!(output.consumer_id, "planner-laundry-v2");
    assert_eq!(output.structured.beliefs.len(), 2);
    assert_eq!(output.structured.beliefs[0].predicate, "located_in");
    assert_eq!(output.structured.beliefs[1].predicate, "owned_by");

    let ownership = &output.structured.beliefs[1];
    assert_eq!(ownership.status, BeliefStatus::Disputed);
    assert_eq!(ownership.validity.uncertainty, UncertaintyMask::Disputed);
    assert!(!ownership.actionability.memory_actionable);
    assert!(ownership.actionability.verification_required);
    assert_eq!(
        ownership.actionability.recommended_verification,
        "ASK_OWNER"
    );

    let ownership_key = format!("memory.{}.owned_by", id(701));
    let ownership_blackboard = output
        .blackboard
        .entries
        .get(&ownership_key)
        .expect("ownership blackboard entry exists");
    assert_eq!(ownership_blackboard.status, BeliefStatus::Disputed);
    assert!(!ownership_blackboard.actionability.memory_actionable);
    assert!(ownership_blackboard.candidate_value.is_some());

    let location_key = format!("memory.{}.located_in", id(701));
    assert!(
        output.blackboard.entries[&location_key]
            .actionability
            .memory_actionable
    );

    assert!(output.planner_text.contains("DISPUTED"));
    assert!(output.planner_text.contains("do not treat as fact"));
    assert!(output.planner_text.contains("[belief="));
    assert!(!output
        .planner_text
        .contains("hoodie_17 owned_by bob. Put it away"));
    assert!(output.planner_text.len() <= 4_096);

    assert_eq!(output.structured.conflicts.len(), 1);
    assert_eq!(output.structured.unknowns.len(), 1);
    assert_eq!(output.structured.citations.len(), 3);
    assert_eq!(
        output.recommended_verification,
        ["ASK_OWNER", "REAUTHORIZE"]
    );
    assert_eq!(output.omissions.len(), 1);
    assert_eq!(output.omissions[0].belief_id, id(503));
    assert_eq!(
        output.omissions[0].reason,
        OmissionReason::PredicateNotAllowed
    );
}

#[test]
fn a_material_conflict_cannot_hide_behind_a_forbidden_predicate() {
    let mut request = request();
    request.task.required_predicates = vec!["located_in".to_owned()];
    let ownership = &mut request.bundle.beliefs[0];
    ownership.status = BeliefStatus::Corroborated;
    ownership.decision_critical = false;
    ownership.contradicting_claim_ids.clear();
    ownership.actionability.memory_actionable = true;
    request
        .consumer
        .allowed_predicates
        .retain(|predicate| predicate != "owned_by");

    assert_eq!(
        compile(request),
        Err(CompilerError::RequiredPredicateNotAllowed(
            "owned_by".to_owned()
        ))
    );
}

#[test]
fn a_manifest_cannot_compile_a_bundle_scoped_to_another_consumer() {
    let mut request = request();
    request.consumer.consumer_id = "different-planner".to_owned();

    assert_eq!(compile(request), Err(CompilerError::ConsumerScopeMismatch));
}

#[test]
fn entity_valued_memory_must_resolve_inside_the_same_bundle() {
    let mut request = request();
    request.bundle.beliefs[1].selected_value = Some(MemoryValue::Entity(id(999)));

    assert_eq!(compile(request), Err(CompilerError::MissingEntity(id(999))));
}

#[test]
fn disputed_unknown_and_conflict_memory_cannot_be_compressed_out() {
    let mut item_limited = request();
    item_limited.budget.max_items = 3;
    assert_eq!(
        compile(item_limited),
        Err(CompilerError::BudgetCannotPreserveRequired {
            required: 4,
            available: 3,
        })
    );

    let mut text_limited = request();
    text_limited.budget.max_text_bytes = 1;
    assert!(matches!(
        compile(text_limited),
        Err(CompilerError::TextBudgetCannotPreserveRequired { available: 1, .. })
    ));
}

#[test]
fn unknown_belief_stays_explicit_and_non_actionable_in_every_view() {
    let mut request = request();
    request.bundle.conflicts.clear();
    request.bundle.unknowns.clear();
    request.bundle.beliefs.truncate(1);
    let unknown = &mut request.bundle.beliefs[0];
    unknown.status = BeliefStatus::Unknown;
    unknown.selected_value = None;
    unknown.alternative_values.clear();
    unknown.probability_ppm = 0;
    unknown.actionability.memory_actionable = true;
    unknown.actionability.recommended_verification = "ASK_OWNER".to_owned();
    request.task.required_predicates = vec!["owned_by".to_owned()];

    let output = compile(request).expect("UNKNOWN compiles without resolution");
    assert_eq!(output.structured.beliefs[0].status, BeliefStatus::Unknown);
    assert!(output.structured.beliefs[0].candidate_value.is_none());
    assert!(!output.structured.beliefs[0].actionability.memory_actionable);
    assert!(output.planner_text.contains("UNKNOWN"));
    assert!(output.planner_text.contains("no asserted value"));
    assert!(
        !output
            .blackboard
            .entries
            .values()
            .next()
            .expect("entry")
            .actionability
            .memory_actionable
    );
}

#[test]
fn expiry_and_consumer_capabilities_fail_closed() {
    let mut expired = request();
    expired.now = expired.bundle.expires_at;
    assert_eq!(compile(expired), Err(CompilerError::BundleExpired));

    let mut no_uncertainty = request();
    no_uncertainty.consumer.supports_uncertainty = false;
    assert_eq!(
        compile(no_uncertainty),
        Err(CompilerError::UncertaintyUnsupported)
    );

    let mut no_citations = request();
    no_citations.consumer.supports_citations = false;
    assert_eq!(
        compile(no_citations),
        Err(CompilerError::CitationsUnsupported)
    );

    let mut no_blackboard = request();
    no_blackboard
        .consumer
        .accepted_formats
        .retain(|format| *format != ViewFormat::BehaviorTreeBlackboard);
    assert_eq!(
        compile(no_blackboard),
        Err(CompilerError::UnsupportedFormat(
            ViewFormat::BehaviorTreeBlackboard
        ))
    );
}

#[test]
fn canonical_output_is_identical_for_equivalent_arrival_order() {
    let first = compile(request()).expect("fixture compiles");
    let mut reordered = request();
    reordered.bundle.entities.reverse();
    reordered.bundle.beliefs.reverse();
    reordered.bundle.beliefs[1].citations.reverse();
    reordered.consumer.allowed_predicates.reverse();
    reordered.consumer.accepted_formats.reverse();
    reordered.task.required_predicates.reverse();
    let second = compile(reordered).expect("equivalent reordered fixture compiles");

    assert_eq!(
        serde_json::to_vec(&first).expect("output serializes"),
        serde_json::to_vec(&second).expect("output serializes")
    );
}

fn request() -> CompileRequest {
    CompileRequest {
        bundle: MemoryBundle {
            query_id: id(100),
            scope: QueryScope {
                tenant_id: id(101),
                site_id: id(102),
                principal_id: id(201),
                on_behalf_of_id: id(202),
                task_id: id(301),
                purpose: "household".to_owned(),
                consumer: "planner-laundry-v2".to_owned(),
                allowed_privacy_classes: vec![PrivacyClass::SiteInternal, PrivacyClass::Personal],
            },
            snapshot_version: "snapshot-v1".to_owned(),
            expires_at: TimestampMicros::new(2_000_000),
            entities: vec![
                entity(701, "OBJECT", "hoodie_17"),
                entity(702, "PERSON", "bob"),
                entity(703, "PERSON", "alice"),
                entity(704, "CONTAINER", "basket_4"),
            ],
            beliefs: vec![ownership_belief(), location_belief(), color_belief()],
            conflicts: vec![MemoryConflict {
                conflict_id: id(801),
                belief_ids: vec![id(501)],
                claim_ids: vec![id(601), id(602)],
                summary: "Bob ownership conflicts with the prior Alice claim".to_owned(),
                recommended_verification: "ASK_OWNER".to_owned(),
            }],
            unknowns: vec![MemoryUnknown {
                subject_entity_id: id(704),
                predicate: "permitted_for".to_owned(),
                reason: "room authority is not present in this bundle".to_owned(),
                recommended_verification: "REAUTHORIZE".to_owned(),
            }],
        },
        task: TaskContext {
            task_id: id(301),
            description: "sort the hoodie without entering private space".to_owned(),
            focus_entity_ids: vec![id(701)],
            required_predicates: vec!["owned_by".to_owned(), "located_in".to_owned()],
        },
        consumer: ConsumerManifest {
            consumer_id: "planner-laundry-v2".to_owned(),
            version: "2".to_owned(),
            manifest_hash: "b".repeat(64),
            accepted_formats: vec![
                ViewFormat::Structured,
                ViewFormat::PlannerText,
                ViewFormat::BehaviorTreeBlackboard,
            ],
            allowed_predicates: vec![
                "located_in".to_owned(),
                "owned_by".to_owned(),
                "permitted_for".to_owned(),
            ],
            max_items: 8,
            max_text_bytes: 8_192,
            supports_uncertainty: true,
            supports_citations: true,
            requires_current_authority: true,
        },
        budget: CompileBudget {
            max_items: 4,
            max_text_bytes: 4_096,
        },
        now: TimestampMicros::new(1_000_000),
    }
}

fn ownership_belief() -> CurrentBelief {
    CurrentBelief {
        belief_id: id(501),
        subject_entity_id: id(701),
        predicate: "owned_by".to_owned(),
        selected_value: Some(MemoryValue::Entity(id(702))),
        alternative_values: vec![MemoryValue::Entity(id(703))],
        probability_ppm: 620_000,
        status: BeliefStatus::Disputed,
        actionability: MemoryActionability {
            memory_actionable: true,
            reason: "candidate owner conflicts with prior evidence".to_owned(),
            recommended_verification: "ASK_OWNER".to_owned(),
        },
        supporting_claim_ids: vec![id(601)],
        contradicting_claim_ids: vec![id(602)],
        citations: vec![
            citation(601, 901, "bob transfer report"),
            citation(602, 902, "alice observation"),
        ],
        projection_version: "ownership-projector-v0".to_owned(),
        adjudicator_version: "owned-by-starter-v0".to_owned(),
        decision_critical: true,
    }
}

fn location_belief() -> CurrentBelief {
    CurrentBelief {
        belief_id: id(502),
        subject_entity_id: id(701),
        predicate: "located_in".to_owned(),
        selected_value: Some(MemoryValue::Entity(id(704))),
        alternative_values: vec![],
        probability_ppm: 930_000,
        status: BeliefStatus::Corroborated,
        actionability: MemoryActionability {
            memory_actionable: true,
            reason: "current corroborated location".to_owned(),
            recommended_verification: String::new(),
        },
        supporting_claim_ids: vec![id(603)],
        contradicting_claim_ids: vec![],
        citations: vec![citation(603, 903, "basket camera")],
        projection_version: "location-projector-v0".to_owned(),
        adjudicator_version: "located-in-starter-v0".to_owned(),
        decision_critical: false,
    }
}

fn color_belief() -> CurrentBelief {
    CurrentBelief {
        belief_id: id(503),
        subject_entity_id: id(701),
        predicate: "favorite_color".to_owned(),
        selected_value: Some(MemoryValue::Text("blue".to_owned())),
        alternative_values: vec![],
        probability_ppm: 700_000,
        status: BeliefStatus::Provisional,
        actionability: MemoryActionability {
            memory_actionable: false,
            reason: "not relevant to the task".to_owned(),
            recommended_verification: "REVIEW_IF_USED".to_owned(),
        },
        supporting_claim_ids: vec![],
        contradicting_claim_ids: vec![],
        citations: vec![],
        projection_version: "preference-projector-v0".to_owned(),
        adjudicator_version: "preference-starter-v0".to_owned(),
        decision_critical: false,
    }
}

fn entity(suffix: u128, entity_type: &str, display_name: &str) -> MemoryEntity {
    MemoryEntity {
        entity_id: id(suffix),
        entity_type: entity_type.to_owned(),
        display_name: display_name.to_owned(),
    }
}

fn citation(claim_suffix: u128, evidence_suffix: u128, source: &str) -> EvidenceCitation {
    EvidenceCitation {
        claim_id: id(claim_suffix),
        evidence_id: id(evidence_suffix),
        source: source.to_owned(),
    }
}

fn id(suffix: u128) -> Uuid {
    let value = format!("01920000-0000-7000-8000-{suffix:012}");
    Uuid::parse_str(&value).expect("fixture UUID is valid")
}
