//! The registered plan Event seam rejects malformed history before admission.
use engram_core::demo::{self, mission_plan_history_event::Operation};
use engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS;
use engram_hub::mission::plan_schema_registration;
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn catalogue() -> demo::ConstructionPlanCatalogue {
        ancillary_task_names: Vec::new(),
    let mut value = demo::ConstructionPlanCatalogue {
        ancillary_task_names: Vec::new(),
        catalogue_sha256: vec![],
        goal_sha256: vec![1; 32],
        design_sha256: vec![2; 32],
        requirement_names: vec!["part:base".into()],
        tasks: vec![demo::ConstructionPlanTaskDefinition {
            task_name: "install.base".into(),
            requirement_names: vec!["part:base".into()],
            required_predecessors: vec![],
            stock_part_name: "base".into(),
        }],
    };
    value.catalogue_sha256 = Sha256::digest(value.encode_to_vec()).to_vec();
    value
}

fn event() -> demo::MissionPlanHistoryEvent {
    demo::MissionPlanHistoryEvent {
        schema_version: "swarm-plan-history-v1".into(),
        scope: Some(demo::Scope {
            tenant_id: Uuid::now_v7().as_bytes().to_vec(),
            site_id: Uuid::now_v7().as_bytes().to_vec(),
            purpose: "swarm-test".into(),
            mission_id: Uuid::now_v7().as_bytes().to_vec(),
            run_id: Uuid::now_v7().as_bytes().to_vec(),
        }),
        mission_sequence: 2,
        coordinator_generation: 1,
        actor_id: Uuid::now_v7().as_bytes().to_vec(),
        idempotency_key: "catalogue.freeze".into(),
        request_sha256: vec![3; 32],
        operation: Some(Operation::CatalogueFrozen(catalogue())),
    }
}

#[test]
fn catalogue_history_requires_exact_bounded_authenticated_preimage() {
    let registration = plan_schema_registration();
    assert_eq!(registration.event_type, "engram.swarm.plan.changed");
    let valid = event();
    (registration.validator)(&valid.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS).unwrap();
    let mut changed = valid.clone();
    let Some(Operation::CatalogueFrozen(value)) = &mut changed.operation else {
        unreachable!()
    };
    value.tasks[0].stock_part_name = "different".into();
    assert!(
        (registration.validator)(&changed.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS)
            .is_err()
    );
    let mut unknown = valid.encode_to_vec();
    unknown.extend([0xf8, 0x07, 1]);
    assert!((registration.validator)(&unknown, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
    let mut limits = DEFAULT_PAYLOAD_RESOURCE_LIMITS;
    limits.max_collection_items = 1;
    assert!((registration.validator)(&valid.encode_to_vec(), limits).is_err());
    limits = DEFAULT_PAYLOAD_RESOURCE_LIMITS;
    limits.max_nesting_depth = 2;
    assert!((registration.validator)(&valid.encode_to_vec(), limits).is_err());
    assert!((registration.validator)(&[], DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
}

#[test]
fn accepted_plan_history_rejects_stale_or_forged_qualification() {
    let mut nominal = demo::ConstructionPlanNominalInputs {
        inputs_sha256: vec![],
        workers: vec![demo::ConstructionPlanWorkerBinding {
            worker_name: "C1".into(),
            robot_id: Uuid::now_v7().as_bytes().to_vec(),
            manifest_sha256: vec![4; 32],
        }],
        stock_part_names: vec!["base".into()],
        task_qualifications: vec![demo::ConstructionPlanTaskQualification {
            task_name: "install.base".into(),
            allowed_combinations: vec![demo::ConstructionPlanWorkerCombination {
                worker_names: vec!["C1".into()],
            }],
        }],
    };
    nominal.inputs_sha256 = Sha256::digest(nominal.encode_to_vec()).to_vec();
    let accepted = demo::ConstructionPlanAccepted {
        catalogue_sha256: catalogue().catalogue_sha256,
        previous_revision: 0,
        revision: 1,
        nodes: vec![demo::ConstructionPlanNode {
            task_name: "install.base".into(),
            depends_on: vec![],
            preferred_worker_names: vec!["C1".into()],
        }],
        nominal_inputs: Some(nominal),
    };
    let mut valid = event();
    valid.operation = Some(Operation::PlanAccepted(accepted.clone()));
    let registration = plan_schema_registration();
    (registration.validator)(&valid.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS).unwrap();
    for kind in 0..7 {
        let mut broken = accepted.clone();
        match kind {
            0 => broken.previous_revision = 1,
            1 => {
                broken.previous_revision = u64::MAX;
                broken.revision = 0;
            }
            2 => broken.nodes[0].depends_on.push("install.base".into()),
            3 => broken.nodes[0].preferred_worker_names = vec!["C2".into()],
            4 => broken
                .nominal_inputs
                .as_mut()
                .unwrap()
                .stock_part_names
                .push("invented".into()),
            5 => broken.nominal_inputs.as_mut().unwrap().workers[0].robot_id = vec![0; 16],
            _ => broken.nodes.push(broken.nodes[0].clone()),
        }
        let mut event = valid.clone();
        event.operation = Some(Operation::PlanAccepted(broken));
        assert!(
            (registration.validator)(&event.encode_to_vec(), DEFAULT_PAYLOAD_RESOURCE_LIMITS)
                .is_err(),
            "mutation {kind}"
        );
    }
    // Registering plans does not widen the legacy MissionHistoryEvent validator.
    assert!(
        (engram_hub::mission::mission_schema_registration().validator)(
            &valid.encode_to_vec(),
            DEFAULT_PAYLOAD_RESOURCE_LIMITS
        )
        .is_err()
    );
}

#[test]
fn registered_catalogue_rejects_rehashed_multi_node_cycle() {
    let mut value = catalogue();
    value.requirement_names.push("part:rail".into());
    value.tasks[0]
        .required_predecessors
        .push("install.rail".into());
    value.tasks.push(demo::ConstructionPlanTaskDefinition {
        task_name: "install.rail".into(),
        requirement_names: vec!["part:rail".into()],
        required_predecessors: vec!["install.base".into()],
        stock_part_name: "rail".into(),
    });
    value.catalogue_sha256.clear();
    value.catalogue_sha256 = Sha256::digest(value.encode_to_vec()).to_vec();
    let mut invalid = event();
    invalid.operation = Some(Operation::CatalogueFrozen(value));
    assert!((plan_schema_registration().validator)(
        &invalid.encode_to_vec(),
        DEFAULT_PAYLOAD_RESOURCE_LIMITS
    )
    .is_err());
}

#[test]
fn accepted_history_requires_lossless_map_and_dependency_order() {
    let mut nominal = demo::ConstructionPlanNominalInputs::default();
    for worker in ["A1", "L1"] {
        nominal.workers.push(demo::ConstructionPlanWorkerBinding {
            worker_name: worker.into(),
            robot_id: Uuid::now_v7().as_bytes().to_vec(),
            manifest_sha256: vec![7; 32],
        });
    }
    let mut nodes = Vec::new();
    for task in ["a", "b", "c"] {
        nominal
            .task_qualifications
            .push(demo::ConstructionPlanTaskQualification {
                task_name: task.into(),
                allowed_combinations: vec![demo::ConstructionPlanWorkerCombination {
                    worker_names: vec!["A1".into()],
                }],
            });
        nodes.push(demo::ConstructionPlanNode {
            task_name: task.into(),
            depends_on: if task == "c" {
                vec!["a".into(), "b".into()]
            } else {
                vec![]
            },
            preferred_worker_names: vec!["A1".into()],
        });
    }
    nominal.inputs_sha256 = Sha256::digest(nominal.encode_to_vec()).to_vec();
    let accepted = demo::ConstructionPlanAccepted {
        catalogue_sha256: vec![1; 32],
        previous_revision: 0,
        revision: 1,
        nodes,
        nominal_inputs: Some(nominal),
    };
    for case in 0..5 {
        let mut value = accepted.clone();
        match case {
            1 => value.nodes.swap(0, 1),
            2 => value.nodes[2].depends_on.reverse(),
            3 => value.nominal_inputs.as_mut().unwrap().workers.reverse(),
            4 => value
                .nominal_inputs
                .as_mut()
                .unwrap()
                .task_qualifications
                .reverse(),
            _ => (),
        }
        let nominal = value.nominal_inputs.as_mut().unwrap();
        nominal.inputs_sha256.clear();
        nominal.inputs_sha256 = Sha256::digest(nominal.encode_to_vec()).to_vec();
        let mut history = event();
        history.operation = Some(Operation::PlanAccepted(value));
        assert_eq!(
            (plan_schema_registration().validator)(
                &history.encode_to_vec(),
                DEFAULT_PAYLOAD_RESOURCE_LIMITS
            )
            .is_ok(),
            case == 0,
            "case {case}"
        );
    }
}
