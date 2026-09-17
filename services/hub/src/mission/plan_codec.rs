//! Lossless bounded conversion at the construction-plan owner boundary.
//! Content digests check integrity; source authentication remains the owner’s job.

use std::collections::{BTreeMap, BTreeSet};

use engram_core::demo;
use engram_mission::plans::{
    validate_catalogue, AcceptedPlan, NominalPlanInputs, PlanAncillaryTaskDefinition,
    PlanCatalogue, PlanNode, PlanProposal, PlanTaskDefinition, WorkerBinding,
};
use engram_mission::{valid_name, MissionError, MissionSnapshot};
use prost::Message;
use sha2::{Digest, Sha256};

use super::wire::id;

pub(super) const PLAN_INTENT_VERSION: &str = "engram.swarm-demo/construction-plan-intent.v1";

fn digest(value: &[u8]) -> Result<[u8; 32], MissionError> {
    let value: [u8; 32] = value
        .try_into()
        .map_err(|_| MissionError::InvalidArgument)?;
    if value == [0; 32] {
        return Err(MissionError::InvalidArgument);
    }
    Ok(value)
}

pub(super) fn catalogue_from_proto(
    mission: &MissionSnapshot,
    raw: &demo::ConstructionPlanCatalogue,
) -> Result<PlanCatalogue, MissionError> {
    if raw.tasks.len() > 128 || raw.requirement_names.len() > 1024 || raw.encoded_len() > 1_048_576
    {
        return Err(MissionError::InvalidArgument);
    }
    let hash = digest(&raw.catalogue_sha256)?;
    let mut preimage = raw.clone();
    preimage.catalogue_sha256.clear();
    if hash != <[u8; 32]>::from(Sha256::digest(preimage.encode_to_vec())) {
        return Err(MissionError::InvalidArgument);
    }
    let catalogue = PlanCatalogue {
        ancillary_task_names: raw.ancillary_task_names.clone(),
        ancillary_tasks: raw
            .ancillary_tasks
            .iter()
            .map(|task| PlanAncillaryTaskDefinition {
                task_name: task.task_name.clone(),
                required_predecessors: task.required_predecessors.clone(),
            })
            .collect(),
        catalogue_sha256: hash,
        goal_sha256: digest(&raw.goal_sha256)?,
        design_sha256: digest(&raw.design_sha256)?,
        requirement_names: raw.requirement_names.clone(),
        tasks: raw
            .tasks
            .iter()
            .map(|task| PlanTaskDefinition {
                task_name: task.task_name.clone(),
                requirement_names: task.requirement_names.clone(),
                required_predecessors: task.required_predecessors.clone(),
                stock_part_name: (!task.stock_part_name.is_empty())
                    .then(|| task.stock_part_name.clone()),
            })
            .collect(),
    };
    validate_catalogue(mission, &catalogue)?;
    Ok(catalogue)
}

pub(super) fn catalogue_to_proto(catalogue: &PlanCatalogue) -> demo::ConstructionPlanCatalogue {
    demo::ConstructionPlanCatalogue {
        ancillary_task_names: catalogue.ancillary_task_names.clone(),
        ancillary_tasks: catalogue
            .ancillary_tasks
            .iter()
            .map(|task| demo::ConstructionPlanAncillaryTaskDefinition {
                task_name: task.task_name.clone(),
                required_predecessors: task.required_predecessors.clone(),
            })
            .collect(),
        catalogue_sha256: catalogue.catalogue_sha256.to_vec(),
        goal_sha256: catalogue.goal_sha256.to_vec(),
        design_sha256: catalogue.design_sha256.to_vec(),
        requirement_names: catalogue.requirement_names.clone(),
        tasks: catalogue
            .tasks
            .iter()
            .map(|task| demo::ConstructionPlanTaskDefinition {
                task_name: task.task_name.clone(),
                requirement_names: task.requirement_names.clone(),
                required_predecessors: task.required_predecessors.clone(),
                stock_part_name: task.stock_part_name.clone().unwrap_or_default(),
            })
            .collect(),
    }
}

fn names(values: &[String], max: usize) -> bool {
    values.len() <= max
        && values.iter().all(|value| valid_name(value))
        && values.iter().collect::<BTreeSet<_>>().len() == values.len()
}

pub(super) fn nominal_from_proto(
    raw: &demo::ConstructionPlanNominalInputs,
) -> Result<NominalPlanInputs, MissionError> {
    if raw.encoded_len() > 1_048_576
        || raw.workers.is_empty()
        || raw.workers.len() > 128
        || raw.task_qualifications.is_empty()
        || raw.task_qualifications.len() > 128
        || !names(&raw.stock_part_names, 128)
        || !raw
            .workers
            .windows(2)
            .all(|pair| pair[0].worker_name < pair[1].worker_name)
        || !raw
            .task_qualifications
            .windows(2)
            .all(|pair| pair[0].task_name < pair[1].task_name)
    {
        return Err(MissionError::InvalidArgument);
    }
    let hash = digest(&raw.inputs_sha256)?;
    let mut preimage = raw.clone();
    preimage.inputs_sha256.clear();
    if hash != <[u8; 32]>::from(Sha256::digest(preimage.encode_to_vec())) {
        return Err(MissionError::InvalidArgument);
    }
    let mut workers = BTreeMap::new();
    let mut robot_ids = BTreeSet::new();
    for worker in &raw.workers {
        let robot_id = id(&worker.robot_id)?;
        if !valid_name(&worker.worker_name) || !robot_ids.insert(robot_id) {
            return Err(MissionError::InvalidArgument);
        }
        workers.insert(
            worker.worker_name.clone(),
            WorkerBinding {
                robot_id,
                manifest_sha256: digest(&worker.manifest_sha256)?,
            },
        );
    }
    let mut qualified_worker_combinations = BTreeMap::new();
    let mut total = 0;
    for qualification in &raw.task_qualifications {
        let combinations: Vec<_> = qualification
            .allowed_combinations
            .iter()
            .map(|combo| combo.worker_names.clone())
            .collect();
        total += combinations.len();
        if !valid_name(&qualification.task_name)
            || combinations.is_empty()
            || combinations.len() > 128
            || total > 1024
            || combinations.iter().collect::<BTreeSet<_>>().len() != combinations.len()
            || combinations.iter().any(|combo| {
                combo.is_empty()
                    || !names(combo, 128)
                    || combo.iter().any(|name| !workers.contains_key(name))
            })
        {
            return Err(MissionError::InvalidArgument);
        }
        qualified_worker_combinations.insert(qualification.task_name.clone(), combinations);
    }
    Ok(NominalPlanInputs {
        inputs_sha256: hash,
        workers,
        stock_part_names: raw.stock_part_names.clone(),
        qualified_worker_combinations,
    })
}

pub(super) fn nominal_to_proto(nominal: &NominalPlanInputs) -> demo::ConstructionPlanNominalInputs {
    demo::ConstructionPlanNominalInputs {
        inputs_sha256: nominal.inputs_sha256.to_vec(),
        stock_part_names: nominal.stock_part_names.clone(),
        workers: nominal
            .workers
            .iter()
            .map(|(name, binding)| demo::ConstructionPlanWorkerBinding {
                worker_name: name.clone(),
                robot_id: binding.robot_id.as_bytes().to_vec(),
                manifest_sha256: binding.manifest_sha256.to_vec(),
            })
            .collect(),
        task_qualifications: nominal
            .qualified_worker_combinations
            .iter()
            .map(
                |(name, combinations)| demo::ConstructionPlanTaskQualification {
                    task_name: name.clone(),
                    allowed_combinations: combinations
                        .iter()
                        .map(|names| demo::ConstructionPlanWorkerCombination {
                            worker_names: names.clone(),
                        })
                        .collect(),
                },
            )
            .collect(),
    }
}

fn nodes_from_proto(raw: &[demo::ConstructionPlanNode]) -> Result<Vec<PlanNode>, MissionError> {
    if raw.is_empty() || raw.len() > 128 {
        return Err(MissionError::InvalidArgument);
    }
    let mut seen = BTreeSet::new();
    raw.iter()
        .map(|node| {
            if !valid_name(&node.task_name)
                || !seen.insert(&node.task_name)
                || !names(&node.depends_on, 127)
                || node.preferred_worker_names.is_empty()
                || !names(&node.preferred_worker_names, 128)
            {
                return Err(MissionError::InvalidArgument);
            }
            Ok(PlanNode {
                task_name: node.task_name.clone(),
                depends_on: node.depends_on.clone(),
                preferred_worker_names: node.preferred_worker_names.clone(),
            })
        })
        .collect()
}

pub(super) fn proposal_from_proto(
    mission: &MissionSnapshot,
    raw: &demo::ConstructionPlanIntent,
) -> Result<PlanProposal, MissionError> {
    if raw.schema_version != PLAN_INTENT_VERSION
        || !valid_name(&raw.idempotency_key)
        || raw.encoded_len() > 1_048_576
    {
        return Err(MissionError::InvalidArgument);
    }
    if id(&raw.mission_id)? != mission.definition.scope.mission_id {
        return Err(MissionError::ScopeDenied);
    }
    Ok(PlanProposal {
        expected_revision: raw.expected_revision,
        nodes: nodes_from_proto(&raw.nodes)?,
    })
}

pub(super) fn accepted_from_proto(
    mission: &MissionSnapshot,
    catalogue: &PlanCatalogue,
    raw: &demo::ConstructionPlanAccepted,
) -> Result<AcceptedPlan, MissionError> {
    catalogue_from_proto(mission, &catalogue_to_proto(catalogue))
        .map_err(|_| MissionError::InvalidStoredState)?;
    if raw.encoded_len() > 1_048_576
        || raw.previous_revision.checked_add(1) != Some(raw.revision)
        || !raw
            .nodes
            .windows(2)
            .all(|pair| pair[0].task_name < pair[1].task_name)
        || digest(&raw.catalogue_sha256)? != catalogue.catalogue_sha256
    {
        return Err(MissionError::InvalidStoredState);
    }
    let plan = AcceptedPlan {
        scope: mission.definition.scope.clone(),
        catalogue: catalogue.clone(),
        revision: raw.revision,
        nodes: nodes_from_proto(&raw.nodes)?
            .into_iter()
            .map(|node| (node.task_name.clone(), node))
            .collect(),
        nominal: nominal_from_proto(
            raw.nominal_inputs
                .as_ref()
                .ok_or(MissionError::InvalidStoredState)?,
        )?,
    };
    plan.validate_retained(mission)?;
    Ok(plan)
}

pub(super) fn accepted_to_proto(
    mission: &MissionSnapshot,
    plan: &AcceptedPlan,
) -> Result<demo::ConstructionPlanAccepted, MissionError> {
    plan.validate_retained(mission)?;
    let raw = demo::ConstructionPlanAccepted {
        catalogue_sha256: plan.catalogue.catalogue_sha256.to_vec(),
        previous_revision: plan.revision - 1,
        revision: plan.revision,
        nodes: plan
            .nodes
            .values()
            .map(|node| demo::ConstructionPlanNode {
                task_name: node.task_name.clone(),
                depends_on: node.depends_on.clone(),
                preferred_worker_names: node.preferred_worker_names.clone(),
            })
            .collect(),
        nominal_inputs: Some(nominal_to_proto(&plan.nominal)),
    };
    accepted_from_proto(mission, &plan.catalogue, &raw)?;
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use engram_mission::plans::accept_plan;
    use engram_mission::{MissionDefinition, Scope, TaskDefinition, TaskStatus};
    use uuid::Uuid;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(0x019abcde_0000_7000_8000_000000000000 + n)
    }
    fn fixture() -> (
        MissionSnapshot,
        demo::ConstructionPlanCatalogue,
        demo::ConstructionPlanNominalInputs,
        demo::ConstructionPlanIntent,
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
            tasks: vec![TaskDefinition {
                task_name: "place".into(),
                resources: vec![],
            }],
            robot_ids: vec![id(7), id(8)],
        })
        .unwrap();
        let mut catalogue = demo::ConstructionPlanCatalogue {
            ancillary_task_names: Vec::new(),
            ancillary_tasks: Vec::new(),
            goal_sha256: vec![1; 32],
            design_sha256: vec![2; 32],
            requirement_names: vec!["part-present:base".into()],
            tasks: vec![demo::ConstructionPlanTaskDefinition {
                task_name: "place".into(),
                requirement_names: vec!["part-present:base".into()],
                required_predecessors: vec![],
                stock_part_name: "base".into(),
            }],
            ..Default::default()
        };
        catalogue.catalogue_sha256 = Sha256::digest(catalogue.encode_to_vec()).to_vec();
        let mut nominal = demo::ConstructionPlanNominalInputs {
            workers: vec![demo::ConstructionPlanWorkerBinding {
                worker_name: "C1".into(),
                robot_id: id(7).as_bytes().to_vec(),
                manifest_sha256: vec![8; 32],
            }],
            stock_part_names: vec!["base".into()],
            task_qualifications: vec![demo::ConstructionPlanTaskQualification {
                task_name: "place".into(),
                allowed_combinations: vec![demo::ConstructionPlanWorkerCombination {
                    worker_names: vec!["C1".into()],
                }],
            }],
            ..Default::default()
        };
        nominal.inputs_sha256 = Sha256::digest(nominal.encode_to_vec()).to_vec();
        let intent = demo::ConstructionPlanIntent {
            schema_version: PLAN_INTENT_VERSION.into(),
            mission_id: id(3).as_bytes().to_vec(),
            idempotency_key: "plan-1".into(),
            expected_revision: 0,
            nodes: vec![demo::ConstructionPlanNode {
                task_name: "place".into(),
                depends_on: vec![],
                preferred_worker_names: vec!["C1".into()],
            }],
        };
        (mission, catalogue, nominal, intent)
    }

    #[test]
    fn round_trip_retained_plan_with_nonidle_tasks_preserves_every_binding() {
        let (mut mission, raw_catalogue, raw_nominal, intent) = fixture();
        let catalogue = catalogue_from_proto(&mission, &raw_catalogue).unwrap();
        let nominal = nominal_from_proto(&raw_nominal).unwrap();
        let proposal = proposal_from_proto(&mission, &intent).unwrap();
        let plan = accept_plan(&mission, &catalogue, None, &proposal, &nominal).unwrap();
        let raw = accepted_to_proto(&mission, &plan).unwrap();
        mission.tasks.get_mut("place").unwrap().status = TaskStatus::OutcomeUnknown;
        assert_eq!(
            accepted_from_proto(&mission, &catalogue, &raw).unwrap(),
            plan
        );
        assert_eq!(catalogue_to_proto(&catalogue), raw_catalogue);
        assert_eq!(nominal_to_proto(&nominal), raw_nominal);
    }
    fn rehash_nominal(raw: &mut demo::ConstructionPlanNominalInputs) {
        raw.inputs_sha256.clear();
        raw.inputs_sha256 = Sha256::digest(raw.encode_to_vec()).to_vec();
    }

    #[test]
    fn digest_preimages_and_immutable_catalogue_are_checked() {
        let (mission, mut catalogue, mut nominal, intent) = fixture();
        let accepted_catalogue = catalogue_from_proto(&mission, &catalogue).unwrap();
        catalogue.tasks[0].stock_part_name = "replacement".into();
        assert!(catalogue_from_proto(&mission, &catalogue).is_err());
        nominal.workers[0].manifest_sha256 = vec![99; 32];
        assert!(nominal_from_proto(&nominal).is_err());
        let (_, _, nominal, _) = fixture();
        let plan = accept_plan(
            &mission,
            &accepted_catalogue,
            None,
            &proposal_from_proto(&mission, &intent).unwrap(),
            &nominal_from_proto(&nominal).unwrap(),
        )
        .unwrap();
        let raw = accepted_to_proto(&mission, &plan).unwrap();
        let mut forged = accepted_catalogue;
        forged.requirement_names[0] = "other".into();
        forged.tasks[0].requirement_names[0] = "other".into();
        assert!(accepted_from_proto(&mission, &forged, &raw).is_err());
    }

    #[test]
    fn duplicate_unsorted_and_malformed_nominal_entries_never_collapse_into_maps() {
        let (_, _, nominal, _) = fixture();
        let mut cases = vec![];
        let mut bad = nominal.clone();
        bad.workers.push(bad.workers[0].clone());
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.task_qualifications
            .push(bad.task_qualifications[0].clone());
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.workers[0].robot_id = vec![1; 15];
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.workers[0].manifest_sha256 = vec![0; 32];
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.stock_part_names.push("base".into());
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.task_qualifications[0].allowed_combinations[0].worker_names = vec!["missing".into()];
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.task_qualifications[0].allowed_combinations = vec![];
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.workers = vec![bad.workers[0].clone(); 129];
        cases.push(bad);
        let mut bad = nominal.clone();
        bad.workers.push(demo::ConstructionPlanWorkerBinding {
            worker_name: "A1".into(),
            robot_id: id(8).as_bytes().to_vec(),
            manifest_sha256: vec![9; 32],
        });
        cases.push(bad);
        for mut bad in cases {
            rehash_nominal(&mut bad);
            assert!(nominal_from_proto(&bad).is_err());
        }
    }

    #[test]
    fn intent_scope_and_duplicate_nodes_and_retained_revision_are_checked() {
        let (mission, catalogue, nominal, intent) = fixture();
        let mut bad = intent.clone();
        bad.mission_id = id(99).as_bytes().to_vec();
        assert_eq!(
            proposal_from_proto(&mission, &bad),
            Err(MissionError::ScopeDenied)
        );
        let mut bad = intent.clone();
        bad.nodes.push(bad.nodes[0].clone());
        assert!(proposal_from_proto(&mission, &bad).is_err());
        let mut bad = intent.clone();
        bad.schema_version = "future".into();
        assert!(proposal_from_proto(&mission, &bad).is_err());
        let catalogue = catalogue_from_proto(&mission, &catalogue).unwrap();
        let plan = accept_plan(
            &mission,
            &catalogue,
            None,
            &proposal_from_proto(&mission, &intent).unwrap(),
            &nominal_from_proto(&nominal).unwrap(),
        )
        .unwrap();
        let raw = accepted_to_proto(&mission, &plan).unwrap();
        let mut cases = vec![];
        let mut bad = raw.clone();
        bad.previous_revision = 1;
        cases.push(bad);
        let mut bad = raw.clone();
        bad.previous_revision = u64::MAX;
        bad.revision = 0;
        cases.push(bad);
        let mut bad = raw.clone();
        bad.nodes.push(bad.nodes[0].clone());
        cases.push(bad);
        let mut bad = raw.clone();
        bad.nominal_inputs = None;
        cases.push(bad);
        let mut bad = raw.clone();
        bad.catalogue_sha256 = vec![0; 32];
        cases.push(bad);
        for bad in cases {
            assert!(accepted_from_proto(&mission, &catalogue, &bad).is_err());
        }
    }
    #[test]
    fn cooperative_worker_role_order_survives_the_wire_round_trip() {
        let (mission, catalogue, mut nominal, mut intent) = fixture();
        nominal.workers.push(demo::ConstructionPlanWorkerBinding {
            worker_name: "C2".into(),
            robot_id: id(8).as_bytes().to_vec(),
            manifest_sha256: vec![9; 32],
        });
        nominal.task_qualifications[0].allowed_combinations = vec![
            demo::ConstructionPlanWorkerCombination {
                worker_names: vec!["C1".into(), "C2".into()],
            },
            demo::ConstructionPlanWorkerCombination {
                worker_names: vec!["C2".into(), "C1".into()],
            },
        ];
        rehash_nominal(&mut nominal);
        intent.nodes[0].preferred_worker_names = vec!["C2".into(), "C1".into()];
        let catalogue = catalogue_from_proto(&mission, &catalogue).unwrap();
        let plan = accept_plan(
            &mission,
            &catalogue,
            None,
            &proposal_from_proto(&mission, &intent).unwrap(),
            &nominal_from_proto(&nominal).unwrap(),
        )
        .unwrap();
        let raw = accepted_to_proto(&mission, &plan).unwrap();
        assert_eq!(raw.nodes[0].preferred_worker_names, vec!["C2", "C1"]);
        assert_eq!(raw.nominal_inputs.as_ref(), Some(&nominal));
        assert_eq!(
            accepted_from_proto(&mission, &catalogue, &raw).unwrap(),
            plan
        );
    }
}
