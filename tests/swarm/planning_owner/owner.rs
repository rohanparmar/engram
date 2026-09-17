use engram_core::demo::{self, ProcessRole};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::mission::{mission_schema_registration, plan_schema_registration};
use engram_mission::MissionError;
use prost::Message;
use sha2::{Digest, Sha256};

use crate::fixture;

pub(super) fn catalogue(f: &fixture::Fixture) -> demo::ConstructionPlanCatalogue {
        ancillary_task_names: Vec::new(),
    let mut value = demo::ConstructionPlanCatalogue {
        ancillary_task_names: Vec::new(),
        goal_sha256: f.definition.goal_sha256.to_vec(),
        design_sha256: f.definition.design_sha256.to_vec(),
        requirement_names: vec!["required-park".into()],
        tasks: vec![demo::ConstructionPlanTaskDefinition {
            task_name: "park-first".into(),
            requirement_names: vec!["required-park".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    value.catalogue_sha256 = Sha256::digest(value.encode_to_vec()).to_vec();
    value
}
pub(super) fn policy(f: &fixture::Fixture) -> SourceAdmissionPolicySnapshot {
    let mut value: serde_json::Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    for source in value["sources"].as_array_mut().unwrap() {
        if source["source_actor_id"] == fixture::hex(f.source.as_bytes()) {
            source["allowed_event_types"]
                .as_array_mut()
                .unwrap()
                .push("engram.swarm.plan.changed".into());
        }
    }
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&value).unwrap().into_boxed_slice())
        .unwrap()
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL planning harness"]
async fn catalogue_freeze_is_operator_only_immutable_atomic_and_replayable() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    f.setup(&admin).await;
    let registry = [mission_schema_registration(), plan_schema_registration()];
    let mut store = f.open_with_policy(&url, &registry, policy(&f)).await;
    let operator = f.actor(ProcessRole::Operator);
    let supervisor = f.actor(ProcessRole::Supervisor);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    let catalogue = catalogue(&f);
    assert_eq!(
        store
            .freeze_catalogue(&supervisor, mission, &catalogue, "freeze")
            .await,
        Err(MissionError::ScopeDenied)
    );
    let original = store
        .freeze_catalogue(&operator, mission, &catalogue, "freeze")
        .await
        .unwrap();
    assert_eq!(original.event_cursor, 2);
    assert_eq!(
        store
            .freeze_catalogue(&operator, mission, &catalogue, "freeze")
            .await
            .unwrap(),
        original
    );
    let mut different = catalogue.clone();
    different.requirement_names.push("omitted".into());
    assert!(store
        .freeze_catalogue(&operator, mission, &different, "changed")
        .await
        .is_err());
    assert_eq!(
        store
            .read(&operator, mission)
            .await
            .unwrap()
            .mission_sequence,
        2
    );
    assert_eq!(
        store.assign(&supervisor, &f.intent("no-plan", true)).await,
        Err(MissionError::ResourceBusy)
    );
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), before);
    drop(store);
    let mut reopened = f.open_with_policy(&url, &registry, policy(&f)).await;
    assert_eq!(
        reopened.read_plan(&supervisor, mission).await.unwrap().1,
        Some(catalogue)
    );
}

pub(super) fn nominal(
    f: &fixture::Fixture,
    manifest: Vec<u8>,
) -> demo::ConstructionPlanNominalInputs {
    let mut value = demo::ConstructionPlanNominalInputs {
        workers: vec![demo::ConstructionPlanWorkerBinding {
            worker_name: "C1".into(),
            robot_id: f.definition.robot_ids[0].as_bytes().to_vec(),
            manifest_sha256: manifest,
        }],
        task_qualifications: f
            .definition
            .tasks
            .iter()
            .map(|task| demo::ConstructionPlanTaskQualification {
                task_name: task.task_name.clone(),
                allowed_combinations: vec![demo::ConstructionPlanWorkerCombination {
                    worker_names: vec!["C1".into()],
                }],
            })
            .collect(),
        ..Default::default()
    };
    value
        .task_qualifications
        .sort_by(|a, b| a.task_name.cmp(&b.task_name));
    value.inputs_sha256 = Sha256::digest(value.encode_to_vec()).to_vec();
    value
}
pub(super) fn intent(
    f: &fixture::Fixture,
    revision: u64,
    key: &str,
) -> demo::ConstructionPlanIntent {
    demo::ConstructionPlanIntent {
        schema_version: "engram.swarm-demo/construction-plan-intent.v1".into(),
        mission_id: f.definition.scope.mission_id.as_bytes().to_vec(),
        idempotency_key: key.into(),
        expected_revision: revision,
        nodes: f
            .definition
            .tasks
            .iter()
            .map(|task| demo::ConstructionPlanNode {
                task_name: task.task_name.clone(),
                preferred_worker_names: vec!["C1".into()],
                depends_on: vec![],
            })
            .collect(),
    }
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL planning harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one sequential revision, retry and fresh supervisor replay scenario"
)]
async fn accepted_plan_revisions_retry_manifest_identity_freeze_and_fresh_supervisor_replay() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    f.setup(&admin).await;
    let profile = f.execution_profile(&url).await;
    let registry = [mission_schema_registration(), plan_schema_registration()];
    let mut store = f.open_with_policy(&url, &registry, policy(&f)).await;
    let operator = f.actor(ProcessRole::Operator);
    let supervisor = f.actor(ProcessRole::Supervisor);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .freeze_catalogue(&operator, mission, &catalogue(&f), "freeze")
        .await
        .unwrap();
    let nominal = nominal(&f, profile.skills[0].manifest_sha256.clone());
    let proposal = intent(&f, 0, "accept");
    assert_eq!(
        store.accept_plan(&operator, &proposal, &nominal).await,
        Err(MissionError::ScopeDenied)
    );
    let mut wrong = nominal.clone();
    wrong.workers[0].manifest_sha256 = vec![99; 32];
    wrong.inputs_sha256.clear();
    wrong.inputs_sha256 = Sha256::digest(wrong.encode_to_vec()).to_vec();
    assert_eq!(
        store.accept_plan(&supervisor, &proposal, &wrong).await,
        Err(MissionError::ScopeDenied)
    );
    let preview = store
        .preview_plan(&supervisor, &proposal, &nominal)
        .await
        .unwrap();
    assert_eq!(preview.revision, 1);
    assert_eq!(
        store
            .read(&operator, mission)
            .await
            .unwrap()
            .mission_sequence,
        2
    );
    assert!(store
        .read_plan(&operator, mission)
        .await
        .unwrap()
        .2
        .is_none());
    assert_eq!(
        store.preview_plan(&operator, &proposal, &nominal).await,
        Err(MissionError::ScopeDenied)
    );
    let mut competitor = f.open_with_policy(&url, &registry, policy(&f)).await;
    let (first, retry) = tokio::join!(
        store.accept_plan(&supervisor, &proposal, &nominal),
        competitor.accept_plan(&supervisor, &proposal, &nominal),
    );
    let accepted = first.unwrap();
    assert_eq!(retry.unwrap(), accepted);
    drop(competitor);
    assert_eq!(accepted.event_cursor, 3);
    assert_eq!(accepted.revisions[0].revision, 1);
    let result = store
        .read_result(
            &supervisor,
            &demo::MissionResultRequest {
                mission_id: mission.as_bytes().to_vec(),
                selector: Some(demo::mission_result_request::Selector::IdempotencyKey(
                    "accept".into(),
                )),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(result.found);
    assert_eq!(result.original_receipt, Some(accepted.clone()));
    assert!(result.original_intent.is_none());

    assert_eq!(
        store
            .accept_plan(&supervisor, &proposal, &nominal)
            .await
            .unwrap(),
        accepted
    );
    let mut conflicting = proposal.clone();
    conflicting.expected_revision = 1;
    assert_eq!(
        store.accept_plan(&supervisor, &conflicting, &nominal).await,
        Err(MissionError::IdempotencyConflict)
    );
    assert_eq!(
        store
            .accept_plan(&supervisor, &intent(&f, 0, "stale"), &nominal)
            .await,
        Err(MissionError::StaleRevision)
    );
    store
        .assign(&supervisor, &f.intent("assign", true))
        .await
        .unwrap();
    let revised = store
        .accept_plan(&supervisor, &intent(&f, 1, "revision"), &nominal)
        .await
        .unwrap();
    assert_eq!(revised.revisions[0].revision, 2);
    let mut changed = intent(&f, 2, "worker-change");
    changed.nodes[0].preferred_worker_names = vec!["C2".into()];
    assert!(store
        .accept_plan(&supervisor, &changed, &nominal)
        .await
        .is_err());
    store
        .replace_supervisor(&operator, mission, f.driver, "replace")
        .await
        .unwrap();
    assert_eq!(
        store
            .accept_plan(&supervisor, &intent(&f, 2, "old-session"), &nominal)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let scope = &f.definition.scope;
    let fresh = engram_hub::mission::AuthenticatedActor::from_authenticated_session(
        scope.tenant_id,
        scope.site_id,
        scope.purpose.clone(),
        f.driver,
        ProcessRole::Supervisor,
        2,
    )
    .unwrap();
    store
        .accept_plan(&fresh, &intent(&f, 2, "fresh-session"), &nominal)
        .await
        .unwrap();
    let fresh_operator = engram_hub::mission::AuthenticatedActor::from_authenticated_session(
        scope.tenant_id,
        scope.site_id,
        scope.purpose.clone(),
        f.definition.operator_actor_id,
        ProcessRole::Operator,
        2,
    )
    .unwrap();
    let before = store.read(&fresh_operator, mission).await.unwrap();
    assert_eq!(
        store.rebuild(&fresh_operator, mission).await.unwrap(),
        before
    );
    let accepted_before = store.read_plan(&fresh, mission).await.unwrap();
    assert_eq!(accepted_before.2.as_ref().unwrap().revision, 3);
    drop(store);
    let mut reopened = f.open_with_policy(&url, &registry, policy(&f)).await;
    assert_eq!(
        reopened.read_plan(&fresh, mission).await.unwrap(),
        accepted_before
    );
    assert_eq!(
        reopened.rebuild(&fresh_operator, mission).await.unwrap(),
        before
    );
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL planning harness"]
async fn unverified_dependency_blocks_assignment_and_skill_admission_without_history_mutation() {
    let mut f = fixture::Fixture::new();
    f.definition.tasks.push(engram_mission::TaskDefinition {
        task_name: "prerequisite".into(),
        resources: vec!["zone.work-c1".into()],
    });
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    f.setup(&admin).await;
    let mut profile = f.execution_profile(&url).await;
    let mut second = profile.skills[0].clone();
    second.task_name = "prerequisite".into();
    second.binding_sha256.clear();
    second.binding_sha256 = Sha256::digest(second.encode_to_vec()).to_vec();
    profile.skills.push(second);
    let mut registry = vec![mission_schema_registration(), plan_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open_with_policy(&url, &registry, policy(&f)).await;
    let operator = f.actor(ProcessRole::Operator);
    let supervisor = f.actor(ProcessRole::Supervisor);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    let mut catalogue = catalogue(&f);
    catalogue
        .requirement_names
        .push("required-prerequisite".into());
    catalogue.tasks[0]
        .required_predecessors
        .push("prerequisite".into());
    catalogue.tasks.push(demo::ConstructionPlanTaskDefinition {
        task_name: "prerequisite".into(),
        requirement_names: vec!["required-prerequisite".into()],
        ..Default::default()
    });
    catalogue.catalogue_sha256.clear();
    catalogue.catalogue_sha256 = Sha256::digest(catalogue.encode_to_vec()).to_vec();
    store
        .freeze_catalogue(&operator, mission, &catalogue, "freeze")
        .await
        .unwrap();
    let mut proposal = intent(&f, 0, "accept");
    proposal.nodes[0].depends_on.push("prerequisite".into());
    let nominal = nominal(&f, profile.skills[0].manifest_sha256.clone());
    store
        .accept_plan(&supervisor, &proposal, &nominal)
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        store
            .assign(&supervisor, &f.intent("blocked-assignment", true))
            .await,
        Err(MissionError::ResourceBusy)
    );
    let gateway =
        engram_hub::mission::GatewaySession::from_authenticated_driver(f.boot, 1, 1000, 0, false)
            .unwrap();
    assert_eq!(
        store
            .request_skill(
                &f.actor(ProcessRole::Worker),
                &f.intent("blocked-skill", false),
                &gateway
            )
            .await,
        Err(MissionError::ResourceBusy)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), before);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL planning harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one manifest rotation proves retained receipt and unchanged new-action authority"
)]
async fn source_denial_rolls_back_freeze_and_manifest_rotation_preserves_authorized_receipt() {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    f.setup(&admin).await;
    let mut registry = vec![mission_schema_registration(), plan_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let operator = f.actor(ProcessRole::Operator);
    let mission = f.definition.scope.mission_id;
    let mut denied = f.open(&url, &registry).await;
    denied
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    assert!(denied
        .freeze_catalogue(&operator, mission, &catalogue(&f), "freeze")
        .await
        .is_err());
    assert_eq!(
        denied
            .read(&operator, mission)
            .await
            .unwrap()
            .mission_sequence,
        1
    );
    assert_eq!(
        denied.read_plan(&operator, mission).await.unwrap(),
        (1, None, None)
    );
    drop(denied);

    let f = fixture::Fixture::new();
    f.setup(&admin).await;
    let profile = f.execution_profile(&url).await;
    let mut store = f.open_with_policy(&url, &registry, policy(&f)).await;
    let operator = f.actor(ProcessRole::Operator);
    let supervisor = f.actor(ProcessRole::Supervisor);
    let mission = f.definition.scope.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    store
        .freeze_catalogue(&operator, mission, &catalogue(&f), "freeze")
        .await
        .unwrap();
    let original = nominal(&f, profile.skills[0].manifest_sha256.clone());
    let proposal = intent(&f, 0, "accept");
    let receipt = store
        .accept_plan(&supervisor, &proposal, &original)
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    let s = &f.definition.scope;
    let row = admin.query_one("SELECT manifest_wire FROM engram.robot_manifest_versions WHERE tenant_id=$1 AND site_id=$2 AND robot_id=$3",&[&s.tenant_id,&s.site_id,&f.definition.robot_ids[0]]).await.unwrap();
    let bytes: Vec<u8> = row.get(0);
    let mut manifest = engram_core::proto::RobotManifest::decode(bytes.as_slice()).unwrap();
    manifest.manifest_version = "simulation-2".into();
    let validated =
        engram_core::robot_manifest::ValidatedRobotManifest::try_from_proto(manifest).unwrap();
    let scope = engram_hub::append::TrustedEventScope::new(
        s.tenant_id,
        s.site_id,
        f.source,
        f.definition.robot_ids[0],
        &s.purpose,
    )
    .unwrap();
    engram_hub::robots::RobotRegistry::open_local_candidate(&url, scope)
        .unwrap()
        .register_manifest(&validated)
        .await
        .unwrap();
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        store.accept_plan(&supervisor, &proposal, &original).await,
        Ok(receipt)
    );
    assert_eq!(
        store.accept_plan(&operator, &proposal, &original).await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .accept_plan(&supervisor, &intent(&f, 1, "new-after-rotation"), &original)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let gateway =
        engram_hub::mission::GatewaySession::from_authenticated_driver(f.boot, 1, 1000, 0, false)
            .unwrap();
    assert_eq!(
        store
            .request_skill(
                &f.actor(ProcessRole::Worker),
                &f.intent("stale-skill", false),
                &gateway
            )
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .assign(&supervisor, &f.intent("stale-manifest", true))
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), before);
}
