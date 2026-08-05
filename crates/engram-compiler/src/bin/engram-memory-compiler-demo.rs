use std::{error::Error, process::ExitCode};

use engram_compiler::{
    compile, BeliefStatus, CompileBudget, CompileRequest, ConsumerManifest, CurrentBelief,
    EvidenceCitation, MemoryActionability, MemoryBundle, MemoryConflict, MemoryEntity, MemoryValue,
    TaskContext, ViewFormat,
};
use engram_query::{PrivacyClass, QueryScope, TimestampMicros};
use uuid::Uuid;

fn main() -> ExitCode {
    match run() {
        Ok(receipt) => {
            println!("{receipt}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("memory-compiler demo failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<String, Box<dyn Error>> {
    let compiled = compile(CompileRequest {
        bundle: MemoryBundle {
            query_id: id(100)?,
            scope: QueryScope {
                tenant_id: id(101)?,
                site_id: id(102)?,
                principal_id: id(201)?,
                on_behalf_of_id: id(202)?,
                task_id: id(301)?,
                purpose: "household".to_owned(),
                consumer: "planner-laundry-v2".to_owned(),
                allowed_privacy_classes: vec![PrivacyClass::Personal],
            },
            snapshot_version: "snapshot-v1".to_owned(),
            expires_at: TimestampMicros::new(2_000_000),
            entities: vec![
                entity(701, "OBJECT", "hoodie_17")?,
                entity(702, "PERSON", "bob")?,
                entity(704, "CONTAINER", "basket_4")?,
            ],
            beliefs: vec![ownership()?, location()?],
            conflicts: vec![MemoryConflict {
                conflict_id: id(801)?,
                belief_ids: vec![id(501)?],
                claim_ids: vec![id(601)?, id(602)?],
                summary: "candidate ownership conflicts with prior evidence".to_owned(),
                recommended_verification: "ASK_OWNER".to_owned(),
            }],
            unknowns: vec![],
        },
        task: TaskContext {
            task_id: id(301)?,
            description: "sort the hoodie safely".to_owned(),
            focus_entity_ids: vec![id(701)?],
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
            allowed_predicates: vec!["owned_by".to_owned(), "located_in".to_owned()],
            max_items: 3,
            max_text_bytes: 4_096,
            supports_uncertainty: true,
            supports_citations: true,
            requires_current_authority: true,
        },
        budget: CompileBudget {
            max_items: 3,
            max_text_bytes: 4_096,
        },
        now: TimestampMicros::new(1_000_000),
    })?;
    Ok(serde_json::to_string(&compiled)?)
}

fn ownership() -> Result<CurrentBelief, uuid::Error> {
    Ok(CurrentBelief {
        belief_id: id(501)?,
        subject_entity_id: id(701)?,
        predicate: "owned_by".to_owned(),
        selected_value: Some(MemoryValue::Entity(id(702)?)),
        alternative_values: vec![],
        probability_ppm: 620_000,
        status: BeliefStatus::Disputed,
        actionability: MemoryActionability {
            memory_actionable: true,
            reason: "conflicting ownership evidence".to_owned(),
            recommended_verification: "ASK_OWNER".to_owned(),
        },
        supporting_claim_ids: vec![id(601)?],
        contradicting_claim_ids: vec![id(602)?],
        citations: vec![citation(601, 901, "transfer report")?],
        projection_version: "ownership-projector-v0".to_owned(),
        adjudicator_version: "owned-by-starter-v0".to_owned(),
        decision_critical: true,
    })
}

fn location() -> Result<CurrentBelief, uuid::Error> {
    Ok(CurrentBelief {
        belief_id: id(502)?,
        subject_entity_id: id(701)?,
        predicate: "located_in".to_owned(),
        selected_value: Some(MemoryValue::Entity(id(704)?)),
        alternative_values: vec![],
        probability_ppm: 930_000,
        status: BeliefStatus::Corroborated,
        actionability: MemoryActionability {
            memory_actionable: true,
            reason: "current corroborated location".to_owned(),
            recommended_verification: String::new(),
        },
        supporting_claim_ids: vec![id(603)?],
        contradicting_claim_ids: vec![],
        citations: vec![citation(603, 903, "basket camera")?],
        projection_version: "location-projector-v0".to_owned(),
        adjudicator_version: "located-in-starter-v0".to_owned(),
        decision_critical: false,
    })
}

fn entity(suffix: u128, entity_type: &str, name: &str) -> Result<MemoryEntity, uuid::Error> {
    Ok(MemoryEntity {
        entity_id: id(suffix)?,
        entity_type: entity_type.to_owned(),
        display_name: name.to_owned(),
    })
}

fn citation(
    claim_suffix: u128,
    evidence_suffix: u128,
    source: &str,
) -> Result<EvidenceCitation, uuid::Error> {
    Ok(EvidenceCitation {
        claim_id: id(claim_suffix)?,
        evidence_id: id(evidence_suffix)?,
        source: source.to_owned(),
    })
}

fn id(suffix: u128) -> Result<Uuid, uuid::Error> {
    Uuid::parse_str(&format!("01920000-0000-7000-8000-{suffix:012}"))
}
