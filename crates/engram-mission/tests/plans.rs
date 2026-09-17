use std::collections::BTreeMap;

use engram_mission::plans::{
    accept_plan, NominalPlanInputs, PlanCatalogue, PlanNode, PlanProposal, PlanTaskDefinition,
    WorkerBinding,
};
use engram_mission::{MissionDefinition, MissionError, MissionSnapshot, Scope, TaskDefinition};
use uuid::Uuid;

fn id(suffix: u128) -> Uuid {
    Uuid::from_u128(0x019abcde_0000_7000_8000_000000000000 + suffix)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
}

fn fixture() -> (MissionSnapshot, PlanCatalogue, PlanProposal, NominalPlanInputs) {
    let mission = MissionSnapshot::create(MissionDefinition {
        scope: Scope {
            tenant_id: id(1), site_id: id(2), mission_id: id(3), run_id: id(4),
            purpose: "swarm-demo".into(),
        },
        goal_sha256: [1; 32], design_sha256: [2; 32], scene_sha256: [3; 32],
        profile_sha256: [4; 32], operator_actor_id: id(5), supervisor_actor_id: id(6),
        tasks: ["place-base", "place-panel", "inspect"].map(|name| TaskDefinition {
            task_name: name.into(), resources: Vec::new(),
        }).into(),
        robot_ids: vec![id(101), id(102), id(103)],
    }).unwrap();
    let catalogue = PlanCatalogue {
        catalogue_sha256: [5; 32], goal_sha256: [1; 32], design_sha256: [2; 32],
        requirement_names: strings(&["part-present:base", "part-present:panel", "mate:base-panel", "assembly-inspected:solar"]),
        tasks: vec![
            PlanTaskDefinition { task_name: "place-base".into(), requirement_names: strings(&["part-present:base"]), required_predecessors: vec![], stock_part_name: Some("base".into()) },
            PlanTaskDefinition { task_name: "place-panel".into(), requirement_names: strings(&["part-present:panel", "mate:base-panel"]), required_predecessors: strings(&["place-base"]), stock_part_name: Some("panel".into()) },
            PlanTaskDefinition { task_name: "inspect".into(), requirement_names: strings(&["assembly-inspected:solar"]), required_predecessors: strings(&["place-base", "place-panel"]), stock_part_name: None },
        ],
    };
    let proposal = PlanProposal { expected_revision: 0, nodes: vec![
        PlanNode { task_name: "inspect".into(), depends_on: strings(&["place-panel"]), preferred_worker_names: strings(&["I1"]) },
        PlanNode { task_name: "place-panel".into(), depends_on: strings(&["place-base"]), preferred_worker_names: strings(&["C1", "C2"]) },
        PlanNode { task_name: "place-base".into(), depends_on: vec![], preferred_worker_names: strings(&["C1"]) },
    ]};
    let nominal = NominalPlanInputs {
        inputs_sha256: [6; 32],
        workers: [("C1", 101, [7; 32]), ("C2", 102, [8; 32]), ("I1", 103, [9; 32])].map(|(name, suffix, digest)| (name.into(), WorkerBinding { robot_id: id(suffix), manifest_sha256: digest })).into(),
        stock_part_names: strings(&["base", "panel"]),
        qualified_worker_combinations: BTreeMap::from([
            ("place-base".into(), vec![strings(&["C1"]), strings(&["C2"])]),
            ("place-panel".into(), vec![strings(&["C1", "C2"]), strings(&["C2", "C1"])]),
            ("inspect".into(), vec![strings(&["I1"])]),
        ]),
    };
    (mission, catalogue, proposal, nominal)
}

#[test]
fn accepts_complete_same_goal_plan_without_changing_mission_or_claiming_effects() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let before = mission.clone();
    let plan = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
    assert_eq!(plan.revision, 1);
    assert_eq!(plan.scope, mission.definition.scope);
    assert_eq!(plan.catalogue, catalogue);
    assert_eq!(plan.nominal, nominal);
    assert_eq!(plan.nodes.keys().map(String::as_str).collect::<Vec<_>>(), ["inspect", "place-base", "place-panel"]);
    assert_eq!(plan.nodes["place-panel"].preferred_worker_names, ["C1", "C2"]);
    assert_eq!(mission, before);
}

#[test]
fn catalogue_cannot_change_goal_task_roster_or_drop_duplicate_and_invent_requirements() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let mut cases = Vec::new();
    let mut changed = catalogue.clone(); changed.goal_sha256 = [11; 32]; cases.push(changed);
    let mut changed = catalogue.clone(); changed.design_sha256 = [11; 32]; cases.push(changed);
    let mut changed = catalogue.clone(); changed.catalogue_sha256 = [0; 32]; cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks.pop(); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[0].task_name = "invented".into(); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[0].task_name = "inspect".into(); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[1].requirement_names.pop(); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[1].requirement_names.push("part-present:base".into()); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[1].requirement_names[0] = "invented:panel".into(); cases.push(changed);
    let mut changed = catalogue.clone(); changed.requirement_names.push("part-present:base".into()); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[0].requirement_names.clear(); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[1].required_predecessors.push("not-a-task".into()); cases.push(changed);
    let mut changed = catalogue.clone(); changed.tasks[1].required_predecessors.push("place-base".into()); cases.push(changed);
    for invalid in cases {
        assert!(accept_plan(&mission, &invalid, None, &proposal, &nominal).is_err(), "accepted {invalid:?}");
    }
    let mut wrong_goal = catalogue;
    wrong_goal.goal_sha256 = [12; 32];
    assert_eq!(accept_plan(&mission, &wrong_goal, None, &proposal, &nominal), Err(MissionError::ScopeDenied));
}

#[test]
fn graph_requires_exact_nodes_acyclic_order_and_all_frozen_support_and_inspection_edges() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let mut cases = Vec::new();
    let mut changed = proposal.clone(); changed.nodes.pop(); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes.push(changed.nodes[0].clone()); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes[0].task_name = "invented".into(); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes[0].depends_on.clear(); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes[1].depends_on.clear(); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes[0].depends_on.push("place-panel".into()); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes[0].depends_on.push("missing".into()); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes[2].depends_on.push("place-base".into()); cases.push(changed);
    let mut changed = proposal.clone(); changed.nodes[2].depends_on.push("inspect".into()); cases.push(changed);
    for invalid in cases {
        assert_eq!(accept_plan(&mission, &catalogue, None, &invalid, &nominal), Err(MissionError::InvalidArgument), "accepted {invalid:?}");
    }
    let mut reordered = proposal;
    reordered.nodes[0].depends_on = strings(&["place-panel", "place-base"]);
    let plan = accept_plan(&mission, &catalogue, None, &reordered, &nominal).unwrap();
    assert_eq!(plan.nodes["inspect"].depends_on, ["place-base", "place-panel"]);
}

#[test]
fn stock_and_worker_choices_must_match_trusted_current_finite_inputs() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let mut cases = Vec::new();
    let mut changed = nominal.clone(); changed.inputs_sha256 = [0; 32]; cases.push(changed);
    let mut changed = nominal.clone(); changed.stock_part_names.pop(); cases.push(changed);
    let mut changed = nominal.clone(); changed.stock_part_names.push("panel".into()); cases.push(changed);
    let mut changed = nominal.clone(); changed.stock_part_names.push("free-spare".into()); cases.push(changed);
    let mut changed = nominal.clone(); changed.workers.get_mut("C1").unwrap().robot_id = id(999); cases.push(changed);
    let mut changed = nominal.clone(); changed.workers.get_mut("C1").unwrap().robot_id = id(102); cases.push(changed);
    let mut changed = nominal.clone(); changed.workers.get_mut("C1").unwrap().manifest_sha256 = [0; 32]; cases.push(changed);
    let mut changed = nominal.clone(); changed.qualified_worker_combinations.remove("inspect"); cases.push(changed);
    let mut changed = nominal.clone(); changed.qualified_worker_combinations.get_mut("inspect").unwrap().push(strings(&["unknown"])); cases.push(changed);
    let mut changed = nominal.clone(); changed.qualified_worker_combinations.get_mut("inspect").unwrap().push(strings(&["I1", "I1"])); cases.push(changed);
    let mut changed = nominal.clone(); changed.qualified_worker_combinations.get_mut("inspect").unwrap().push(strings(&["I1"])); cases.push(changed);
    for invalid in cases {
        assert!(accept_plan(&mission, &catalogue, None, &proposal, &invalid).is_err(), "accepted {invalid:?}");
    }
    for workers in [vec![], strings(&["unknown"]), strings(&["C1", "C1"]), strings(&["C1", "I1"])] {
        let mut invalid = proposal.clone(); invalid.nodes[1].preferred_worker_names = workers;
        assert!(accept_plan(&mission, &catalogue, None, &invalid, &nominal).is_err());
    }
    let mut duplicate_stock = catalogue;
    duplicate_stock.tasks[1].stock_part_name = Some("base".into());
    assert!(accept_plan(&mission, &duplicate_stock, None, &proposal, &nominal).is_err());
    let mut reversed = proposal.clone(); reversed.nodes[1].preferred_worker_names = strings(&["C2", "C1"]);
    assert!(accept_plan(&mission, &fixture().1, None, &reversed, &nominal).is_ok());
    let mut only_forward = nominal; only_forward.qualified_worker_combinations.get_mut("place-panel").unwrap().pop();
    assert_eq!(accept_plan(&mission, &fixture().1, None, &reversed, &only_forward), Err(MissionError::AdmissionDenied));
}
