use std::collections::BTreeMap;

use engram_mission::plans::{
    accept_plan, NominalPlanInputs, PlanAncillaryTaskDefinition, PlanCatalogue, PlanNode,
    PlanProposal, PlanTaskDefinition, WorkerBinding,
};
use engram_mission::{MissionDefinition, MissionError, MissionSnapshot, Scope, TaskDefinition};
use uuid::Uuid;

fn id(suffix: u128) -> Uuid {
    Uuid::from_u128(0x019abcde_0000_7000_8000_000000000000 + suffix)
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
}

#[test]
fn ancillary_service_has_its_own_node_without_goal_requirement_credit() {
    let (original, mut catalogue, mut proposal, mut nominal) = fixture();
    let mut definition = original.definition.clone();
    definition.tasks.push(TaskDefinition {
        task_name: "service-battery".into(),
        resources: vec![],
    });
    let mission = MissionSnapshot::create(definition).unwrap();
    assert!(accept_plan(&mission, &catalogue, None, &proposal, &nominal).is_err());
    catalogue
        .ancillary_task_names
        .push("service-battery".into());
    catalogue.ancillary_tasks.push(PlanAncillaryTaskDefinition {
        task_name: "service-battery".into(),
        required_predecessors: vec![],
    });
    proposal.nodes.push(PlanNode {
        task_name: "service-battery".into(),
        depends_on: vec![],
        preferred_worker_names: strings(&["C1"]),
    });
    nominal
        .qualified_worker_combinations
        .insert("service-battery".into(), vec![strings(&["C1"])]);
    let accepted = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
    assert_eq!(accepted.catalogue.requirement_names.len(), 4);
    assert_eq!(accepted.catalogue.tasks.len(), 3);
    assert_eq!(accepted.nodes.len(), 4);
    catalogue.ancillary_tasks[0].required_predecessors = strings(&["place-base"]);
    assert!(accept_plan(&mission, &catalogue, None, &proposal, &nominal).is_err());
    proposal.nodes.last_mut().unwrap().depends_on = strings(&["place-base"]);
    catalogue.tasks[1]
        .required_predecessors
        .push("service-battery".into());
    assert!(accept_plan(&mission, &catalogue, None, &proposal, &nominal).is_err());
    proposal
        .nodes
        .iter_mut()
        .find(|node| node.task_name == "place-panel")
        .unwrap()
        .depends_on
        .push("service-battery".into());
    assert!(accept_plan(&mission, &catalogue, None, &proposal, &nominal).is_ok());
    catalogue.ancillary_tasks[0]
        .required_predecessors
        .push("place-panel".into());
    assert!(accept_plan(&mission, &catalogue, None, &proposal, &nominal).is_err());
    catalogue.ancillary_tasks[0].required_predecessors.pop();
    let mut missing_goal = catalogue.clone();
    missing_goal.tasks.pop();
    missing_goal.ancillary_task_names.push("inspect".into());
    assert!(accept_plan(&mission, &missing_goal, None, &proposal, &nominal).is_err());
    catalogue.ancillary_task_names.push("place-base".into());
    assert!(accept_plan(&mission, &catalogue, None, &proposal, &nominal).is_err());
}

fn fixture() -> (
    MissionSnapshot,
    PlanCatalogue,
    PlanProposal,
    NominalPlanInputs,
) {
    let mission = MissionSnapshot::create(MissionDefinition {
        scope: Scope {
            tenant_id: id(1),
            site_id: id(2),
            mission_id: id(3),
            run_id: id(4),
            purpose: "swarm-demo".into(),
        },
        goal_sha256: [1; 32],
        design_sha256: [2; 32],
        scene_sha256: [3; 32],
        profile_sha256: [4; 32],
        operator_actor_id: id(5),
        supervisor_actor_id: id(6),
        tasks: ["place-base", "place-panel", "inspect"]
            .map(|name| TaskDefinition {
                task_name: name.into(),
                resources: Vec::new(),
            })
            .into(),
        robot_ids: vec![id(101), id(102), id(103)],
    })
    .unwrap();
    let catalogue = PlanCatalogue {
        ancillary_task_names: vec![],
        ancillary_tasks: Vec::new(),
        catalogue_sha256: [5; 32],
        goal_sha256: [1; 32],
        design_sha256: [2; 32],
        requirement_names: strings(&[
            "part-present:base",
            "part-present:panel",
            "mate:base-panel",
            "assembly-inspected:solar",
        ]),
        tasks: vec![
            PlanTaskDefinition {
                task_name: "place-base".into(),
                requirement_names: strings(&["part-present:base"]),
                required_predecessors: vec![],
                stock_part_name: Some("base".into()),
            },
            PlanTaskDefinition {
                task_name: "place-panel".into(),
                requirement_names: strings(&["part-present:panel", "mate:base-panel"]),
                required_predecessors: strings(&["place-base"]),
                stock_part_name: Some("panel".into()),
            },
            PlanTaskDefinition {
                task_name: "inspect".into(),
                requirement_names: strings(&["assembly-inspected:solar"]),
                required_predecessors: strings(&["place-base", "place-panel"]),
                stock_part_name: None,
            },
        ],
    };
    let proposal = PlanProposal {
        expected_revision: 0,
        nodes: vec![
            PlanNode {
                task_name: "inspect".into(),
                depends_on: strings(&["place-panel"]),
                preferred_worker_names: strings(&["I1"]),
            },
            PlanNode {
                task_name: "place-panel".into(),
                depends_on: strings(&["place-base"]),
                preferred_worker_names: strings(&["C1", "C2"]),
            },
            PlanNode {
                task_name: "place-base".into(),
                depends_on: vec![],
                preferred_worker_names: strings(&["C1"]),
            },
        ],
    };
    (mission, catalogue, proposal, nominal_fixture())
}

fn nominal_fixture() -> NominalPlanInputs {
    NominalPlanInputs {
        inputs_sha256: [6; 32],
        workers: [
            ("C1", 101, [7; 32]),
            ("C2", 102, [8; 32]),
            ("I1", 103, [9; 32]),
        ]
        .map(|(name, suffix, digest)| {
            (
                name.into(),
                WorkerBinding {
                    robot_id: id(suffix),
                    manifest_sha256: digest,
                },
            )
        })
        .into(),
        stock_part_names: strings(&["base", "panel"]),
        qualified_worker_combinations: BTreeMap::from([
            (
                "place-base".into(),
                vec![strings(&["C1"]), strings(&["C2"])],
            ),
            (
                "place-panel".into(),
                vec![strings(&["C1", "C2"]), strings(&["C2", "C1"])],
            ),
            ("inspect".into(), vec![strings(&["I1"])]),
        ]),
    }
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
    assert_eq!(
        plan.nodes.keys().map(String::as_str).collect::<Vec<_>>(),
        ["inspect", "place-base", "place-panel"]
    );
    assert_eq!(
        plan.nodes["place-panel"].preferred_worker_names,
        ["C1", "C2"]
    );
    assert_eq!(mission, before);
}

#[test]
fn catalogue_cannot_change_goal_task_roster_or_drop_duplicate_and_invent_requirements() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let mut cases = Vec::new();
    let mut changed = catalogue.clone();
    changed.goal_sha256 = [11; 32];
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.design_sha256 = [11; 32];
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.catalogue_sha256 = [0; 32];
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks.pop();
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[0].task_name = "invented".into();
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[0].task_name = "inspect".into();
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[1].requirement_names.pop();
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[1]
        .requirement_names
        .push("part-present:base".into());
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[1].requirement_names[0] = "invented:panel".into();
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.requirement_names.push("part-present:base".into());
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[0].requirement_names.clear();
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[1]
        .required_predecessors
        .push("not-a-task".into());
    cases.push(changed);
    let mut changed = catalogue.clone();
    changed.tasks[1]
        .required_predecessors
        .push("place-base".into());
    cases.push(changed);
    for invalid in cases {
        assert!(
            accept_plan(&mission, &invalid, None, &proposal, &nominal).is_err(),
            "accepted {invalid:?}"
        );
    }
    let mut wrong_goal = catalogue;
    wrong_goal.goal_sha256 = [12; 32];
    assert_eq!(
        accept_plan(&mission, &wrong_goal, None, &proposal, &nominal),
        Err(MissionError::ScopeDenied)
    );
}

#[test]
fn graph_requires_exact_nodes_acyclic_order_and_all_frozen_support_and_inspection_edges() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let mut cases = Vec::new();
    let mut changed = proposal.clone();
    changed.nodes.pop();
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes.push(changed.nodes[0].clone());
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes[0].task_name = "invented".into();
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes[0].depends_on.clear();
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes[1].depends_on.clear();
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes[0].depends_on.push("place-panel".into());
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes[0].depends_on.push("missing".into());
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes[2].depends_on.push("place-base".into());
    cases.push(changed);
    let mut changed = proposal.clone();
    changed.nodes[2].depends_on.push("inspect".into());
    cases.push(changed);
    for invalid in cases {
        assert_eq!(
            accept_plan(&mission, &catalogue, None, &invalid, &nominal),
            Err(MissionError::InvalidArgument),
            "accepted {invalid:?}"
        );
    }
    let mut reordered = proposal;
    reordered.nodes[0].depends_on = strings(&["place-panel", "place-base"]);
    let plan = accept_plan(&mission, &catalogue, None, &reordered, &nominal).unwrap();
    assert_eq!(
        plan.nodes["inspect"].depends_on,
        ["place-base", "place-panel"]
    );
}

#[test]
fn stock_and_worker_choices_must_match_trusted_current_finite_inputs() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let mut cases = Vec::new();
    let mut changed = nominal.clone();
    changed.inputs_sha256 = [0; 32];
    cases.push(changed);
    let mut changed = nominal.clone();
    changed.stock_part_names.pop();
    cases.push(changed);
    let mut changed = nominal.clone();
    changed.stock_part_names.push("panel".into());
    cases.push(changed);
    let mut changed = nominal.clone();
    changed.stock_part_names.push("free-spare".into());
    cases.push(changed);
    let mut changed = nominal.clone();
    changed.workers.get_mut("C1").unwrap().robot_id = id(999);
    cases.push(changed);
    let mut changed = nominal.clone();
    changed.workers.get_mut("C1").unwrap().robot_id = id(102);
    cases.push(changed);
    let mut changed = nominal.clone();
    changed.workers.get_mut("C1").unwrap().manifest_sha256 = [0; 32];
    cases.push(changed);
    let mut changed = nominal.clone();
    changed.qualified_worker_combinations.remove("inspect");
    cases.push(changed);
    let mut changed = nominal.clone();
    changed
        .qualified_worker_combinations
        .get_mut("inspect")
        .unwrap()
        .push(strings(&["unknown"]));
    cases.push(changed);
    let mut changed = nominal.clone();
    changed
        .qualified_worker_combinations
        .get_mut("inspect")
        .unwrap()
        .push(strings(&["I1", "I1"]));
    cases.push(changed);
    let mut changed = nominal.clone();
    changed
        .qualified_worker_combinations
        .get_mut("inspect")
        .unwrap()
        .push(strings(&["I1"]));
    cases.push(changed);
    for invalid in cases {
        assert!(
            accept_plan(&mission, &catalogue, None, &proposal, &invalid).is_err(),
            "accepted {invalid:?}"
        );
    }
    for workers in [
        vec![],
        strings(&["unknown"]),
        strings(&["C1", "C1"]),
        strings(&["C1", "I1"]),
    ] {
        let mut invalid = proposal.clone();
        invalid.nodes[1].preferred_worker_names = workers;
        assert!(accept_plan(&mission, &catalogue, None, &invalid, &nominal).is_err());
    }
    let mut duplicate_stock = catalogue;
    duplicate_stock.tasks[1].stock_part_name = Some("base".into());
    assert!(accept_plan(&mission, &duplicate_stock, None, &proposal, &nominal).is_err());
    let mut reversed = proposal.clone();
    reversed.nodes[1].preferred_worker_names = strings(&["C2", "C1"]);
    assert!(accept_plan(&mission, &fixture().1, None, &reversed, &nominal).is_ok());
    let mut only_forward = nominal;
    only_forward
        .qualified_worker_combinations
        .get_mut("place-panel")
        .unwrap()
        .pop();
    assert_eq!(
        accept_plan(&mission, &fixture().1, None, &reversed, &only_forward),
        Err(MissionError::AdmissionDenied)
    );
}

#[test]
fn revisions_require_exact_current_revision_and_checked_increment() {
    let (mission, catalogue, mut proposal, nominal) = fixture();
    proposal.expected_revision = 1;
    assert_eq!(
        accept_plan(&mission, &catalogue, None, &proposal, &nominal),
        Err(MissionError::StaleRevision)
    );
    proposal.expected_revision = 0;
    let mut current = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
    assert_eq!(
        accept_plan(&mission, &catalogue, Some(&current), &proposal, &nominal),
        Err(MissionError::StaleRevision)
    );
    proposal.expected_revision = 1;
    proposal.nodes[2].preferred_worker_names = strings(&["C2"]);
    assert_eq!(
        accept_plan(&mission, &catalogue, Some(&current), &proposal, &nominal)
            .unwrap()
            .revision,
        2
    );
    current.revision = u64::MAX;
    proposal.expected_revision = u64::MAX;
    assert_eq!(
        accept_plan(&mission, &catalogue, Some(&current), &proposal, &nominal),
        Err(MissionError::InvalidStoredState)
    );
}

#[test]
fn damaged_retained_plans_and_catalogue_replacement_fail_closed() {
    let (mission, catalogue, mut proposal, nominal) = fixture();
    let plan = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
    proposal.expected_revision = 1;
    let mut cases = vec![];
    let mut bad = plan.clone();
    bad.scope.run_id = id(999);
    cases.push(bad);
    let mut bad = plan.clone();
    bad.catalogue.goal_sha256 = [99; 32];
    cases.push(bad);
    let mut bad = plan.clone();
    bad.nodes.remove("inspect");
    cases.push(bad);
    let mut bad = plan.clone();
    bad.nodes.get_mut("inspect").unwrap().depends_on = strings(&["place-panel", "place-base"]);
    cases.push(bad);
    let mut bad = plan.clone();
    bad.nominal.inputs_sha256 = [0; 32];
    cases.push(bad);
    let mut bad = plan.clone();
    bad.revision = 0;
    cases.push(bad);
    for bad in cases {
        assert_eq!(
            accept_plan(&mission, &catalogue, Some(&bad), &proposal, &nominal),
            Err(MissionError::InvalidStoredState)
        );
    }
    let mut changed = catalogue;
    changed.catalogue_sha256 = [99; 32];
    assert_eq!(
        accept_plan(&mission, &changed, Some(&plan), &proposal, &nominal),
        Err(MissionError::ScopeDenied)
    );
}

#[test]
fn committed_nodes_freeze_order_dependencies_and_worker_identities() {
    use engram_mission::TaskStatus;
    let (mut mission, catalogue, mut proposal, nominal) = fixture();
    let current = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
    for status in [
        TaskStatus::Reserved,
        TaskStatus::Running,
        TaskStatus::OutcomeUnknown,
        TaskStatus::Verified,
    ] {
        mission.tasks.get_mut("place-panel").unwrap().status = status;
        assert_eq!(
            accept_plan(&mission, &catalogue, None, &proposal, &nominal),
            Err(MissionError::ResourceBusy)
        );
        proposal.expected_revision = 1;
        assert!(accept_plan(&mission, &catalogue, Some(&current), &proposal, &nominal).is_ok());
        let mut changed = proposal.clone();
        changed.nodes[1].preferred_worker_names.reverse();
        assert_eq!(
            accept_plan(&mission, &catalogue, Some(&current), &changed, &nominal),
            Err(MissionError::ResourceBusy)
        );
        let mut changed = nominal.clone();
        changed.workers.get_mut("C1").unwrap().manifest_sha256 = [99; 32];
        assert_eq!(
            accept_plan(&mission, &catalogue, Some(&current), &proposal, &changed),
            Err(MissionError::ResourceBusy)
        );
        let mut changed = nominal.clone();
        changed.workers.get_mut("C1").unwrap().robot_id = id(102);
        changed.workers.get_mut("C2").unwrap().robot_id = id(101);
        assert_eq!(
            accept_plan(&mission, &catalogue, Some(&current), &proposal, &changed),
            Err(MissionError::ResourceBusy)
        );
        proposal.expected_revision = 0;
    }
    mission.tasks.get_mut("place-panel").unwrap().status = TaskStatus::Ready;
    mission.tasks.get_mut("inspect").unwrap().status = TaskStatus::Reserved;
    proposal.expected_revision = 1;
    proposal.nodes[0].depends_on.push("place-base".into());
    assert_eq!(
        accept_plan(&mission, &catalogue, Some(&current), &proposal, &nominal),
        Err(MissionError::ResourceBusy)
    );
}

#[test]
fn prerequisites_require_observed_verified_transitions_and_reject_unknown() {
    use engram_mission::{AssignmentRequest, TaskConclusion};
    let (mut mission, catalogue, proposal, nominal) = fixture();
    let plan = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
    assert_eq!(
        plan.prerequisites_satisfied(&mission, "place-base"),
        Ok(true)
    );
    assert_eq!(
        plan.prerequisites_satisfied(&mission, "place-panel"),
        Ok(false)
    );
    assert_eq!(
        plan.prerequisites_satisfied(&mission, "missing"),
        Err(MissionError::InvalidArgument)
    );
    let assignment = mission
        .assign(&AssignmentRequest {
            task_name: "place-base".into(),
            robot_id: id(101),
            expected_task_revision: mission.tasks["place-base"].revision,
            expected_robot_revision: mission.robots[&id(101)],
        })
        .unwrap();
    assert_eq!(
        plan.prerequisites_satisfied(&mission, "place-panel"),
        Ok(false)
    );
    mission
        .begin_execution("place-base", id(101), assignment.task_revision)
        .unwrap();
    assert_eq!(
        plan.prerequisites_satisfied(&mission, "place-panel"),
        Ok(false)
    );
    mission
        .conclude_execution(
            "place-base",
            id(101),
            mission.tasks["place-base"].revision,
            TaskConclusion::Unknown,
        )
        .unwrap();
    assert_eq!(
        plan.prerequisites_satisfied(&mission, "place-panel"),
        Ok(false)
    );
    mission
        .conclude_execution(
            "place-base",
            id(101),
            mission.tasks["place-base"].revision,
            TaskConclusion::VerifiedStopped,
        )
        .unwrap();
    assert_eq!(
        plan.prerequisites_satisfied(&mission, "place-panel"),
        Ok(true)
    );
    assert_eq!(plan.prerequisites_satisfied(&mission, "inspect"), Ok(false));
    let mut damaged = plan;
    damaged
        .nodes
        .get_mut("place-panel")
        .unwrap()
        .depends_on
        .clear();
    assert_eq!(
        damaged.prerequisites_satisfied(&mission, "place-panel"),
        Err(MissionError::InvalidStoredState)
    );
}

#[test]
fn excessive_inputs_are_rejected_and_idle_dependencies_can_be_resequenced() {
    let (mission, catalogue, proposal, nominal) = fixture();
    let mut huge = catalogue.clone();
    huge.requirement_names = (0..1025).map(|n| format!("requirement-{n}")).collect();
    assert_eq!(
        accept_plan(&mission, &huge, None, &proposal, &nominal),
        Err(MissionError::InvalidArgument)
    );
    let mut huge = nominal.clone();
    huge.stock_part_names = (0..129).map(|n| format!("part-{n}")).collect();
    assert_eq!(
        accept_plan(&mission, &catalogue, None, &proposal, &huge),
        Err(MissionError::InvalidArgument)
    );
    let mut huge = proposal.clone();
    huge.nodes[0].depends_on = vec!["place-base".into(); 128];
    assert_eq!(
        accept_plan(&mission, &catalogue, None, &huge, &nominal),
        Err(MissionError::InvalidArgument)
    );
    let mut huge = nominal.clone();
    huge.qualified_worker_combinations
        .insert("inspect".into(), vec![strings(&["I1"]); 129]);
    assert_eq!(
        accept_plan(&mission, &catalogue, None, &proposal, &huge),
        Err(MissionError::InvalidArgument)
    );
    let current = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
    let mut alternative = proposal;
    alternative.expected_revision = 1;
    alternative.nodes[0].depends_on = strings(&["place-panel", "place-base"]);
    alternative.nodes[1].preferred_worker_names.reverse();
    let revised =
        accept_plan(&mission, &catalogue, Some(&current), &alternative, &nominal).unwrap();
    assert_eq!(revised.catalogue, current.catalogue);
    assert_ne!(revised.nodes, current.nodes);
    assert_eq!(
        revised.nodes["place-panel"].preferred_worker_names,
        strings(&["C2", "C1"])
    );
}

#[test]
fn frozen_catalogue_rejects_unplannable_required_cycles() {
    let (mission, mut catalogue, _, _) = fixture();
    catalogue.tasks[0]
        .required_predecessors
        .push("inspect".into());
    assert_eq!(
        engram_mission::plans::validate_catalogue(&mission, &catalogue),
        Err(MissionError::InvalidArgument)
    );
}
