//! Real `MuJoCo` observation, canonical Outcome, then dependent admission.
use crate::{fixture, gateway, owner};
use engram_core::demo::ProcessRole;
use engram_hub::mission::{mission_schema_registration, GatewaySession};
#[tokio::test]
#[ignore = "requires owned PostgreSQL and installed native MuJoCo"]
#[allow(
    clippy::too_many_lines,
    reason = "one native observation to canonical Outcome and dependent admission scenario"
)]
async fn canonical_verified_native_outcome_unlocks_plan_dependency() {
    use engram_core::demo;
    use prost::Message;
    use sha2::{Digest, Sha256};
    use uuid::Uuid;
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let metadata = std::process::Command::new(workspace.join("scripts/mise.sh"))
        .args(["exec", "--"])
        .arg(workspace.join(".venv/bin/python"))
        .arg(workspace.join("tests/swarm/execution_owner/native_capture.py"))
        .arg("metadata")
        .output()
        .unwrap();
    assert!(
        metadata.status.success(),
        "{}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&metadata.stdout).unwrap();
    let unhex = |h: &str| -> Vec<u8> {
        (0..h.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
            .collect()
    };
    let mut f = fixture::Fixture::new();
    f.definition.scene_sha256 = unhex(metadata["scene_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    f.definition.profile_sha256 = unhex(metadata["profile_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    f.definition.tasks[0].resources[1] = "zone.park-c1".into();
    f.definition.tasks.push(engram_mission::TaskDefinition {
        task_name: "park-next".into(),
        resources: f.definition.tasks[0].resources.clone(),
    });
    let identifier = Uuid::now_v7().simple().to_string();
    let directory = workspace.join(".cache/gw").join(&identifier[16..]);
    std::fs::create_dir_all(workspace.join(".cache/swarm-evidence/execution-owner")).unwrap();
    std::fs::write(
        workspace
            .join(".cache/swarm-evidence/execution-owner")
            .join(format!("gateway-{identifier}.root")),
        directory.to_str().unwrap(),
    )
    .unwrap();
    let mut native = gateway::Capture::start(
        &workspace,
        &directory,
        &serde_json::json!({"operator":f.definition.operator_actor_id.to_string(),"driver":f.driver.to_string()}),
    );
    f.boot = Uuid::from_slice(&unhex(native.hello["boot_id"].as_str().unwrap())).unwrap();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut profile = f.execution_profile(&url).await;
    let binding = &mut profile.skills[0];
    binding.request = Some(demo::SkillRequest {
        operation: Some(demo::skill_request::Operation::Park(demo::Park {
            parking_zone: "park-c1".into(),
        })),
    });
    binding.target_pose = Some(demo::Pose {
        x_m: -3.0,
        y_m: -2.0,
        qw: 1.0,
        ..Default::default()
    });
    binding.binding_sha256.clear();
    binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
    let mut next = profile.skills[0].clone();
    next.task_name = "park-next".into();
    next.binding_sha256.clear();
    next.binding_sha256 = Sha256::digest(next.encode_to_vec()).to_vec();
    profile.skills.push(next);
    let s = &f.definition.scope;
    let scope = demo::Scope {
        tenant_id: s.tenant_id.as_bytes().to_vec(),
        site_id: s.site_id.as_bytes().to_vec(),
        mission_id: s.mission_id.as_bytes().to_vec(),
        run_id: s.run_id.as_bytes().to_vec(),
        purpose: s.purpose.clone(),
    };
    let robot = f.definition.robot_ids[0];
    let mut resources = vec![
        "corridor.alpha".into(),
        "zone.park-c1".into(),
        "task.park-first".into(),
        format!("robot.{robot}"),
    ];
    resources.sort();
    let config = demo::GatewayInitialize {
        execution_profile_version: String::new(),
        mechanisms_profile_sha256: vec![],
        scope: Some(scope),
        run_epoch: 1,
        scene_sha256: profile.scene_sha256.clone(),
        source_profile_sha256: profile.physics_profile_sha256.clone(),
        model_sha256: unhex(metadata["model_sha256"].as_str().unwrap()),
        static_scene_sha256: profile.scene_sha256.clone(),
        static_scene_mjcf: metadata["scene"].as_str().unwrap().as_bytes().to_vec(),
        coordinator_generation: 1,
        policy_epoch: 1,
        robots: ["C1", "C2", "C3", "A1", "L1", "I1", "S1"]
            .into_iter()
            .map(|name| demo::GatewayRobotBinding {
                robot_id: if name == "C1" { robot } else { Uuid::now_v7() }
                    .as_bytes()
                    .to_vec(),
                robot_name: name.into(),
                assignment_fence: 1,
            })
            .collect(),
        skills: vec![demo::GatewaySkillBinding {
            binding: Some(profile.skills[0].clone()),
            resources,
        }],
        max_lease_duration_ns: profile.max_lease_duration_ns,
    };
    let config_path = directory.join("configuration.pb");
    std::fs::write(&config_path, config.encode_to_vec()).unwrap();
    assert_eq!(
        native.request("initialize", Some(&config_path))["ready"],
        true
    );
    let mut registry = vec![
        mission_schema_registration(),
        engram_hub::mission::plan_schema_registration(),
        engram_core::event::action_outcome_schema_registration(),
    ];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let mut store = f.open_with_policy(&url, &registry, owner::policy(&f)).await;
    let operator = f.actor(ProcessRole::Operator);
    let verifier = f.actor(ProcessRole::Verifier);
    let mission = s.mission_id;
    store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    let mut catalogue = owner::catalogue(&f);
    catalogue.requirement_names.push("required-next".into());
    catalogue.tasks.push(demo::ConstructionPlanTaskDefinition {
        task_name: "park-next".into(),
        requirement_names: vec!["required-next".into()],
        required_predecessors: vec!["park-first".into()],
        ..Default::default()
    });
    catalogue.catalogue_sha256.clear();
    catalogue.catalogue_sha256 = Sha256::digest(catalogue.encode_to_vec()).to_vec();
    store
        .freeze_catalogue(&operator, mission, &catalogue, "freeze")
        .await
        .unwrap();
    let mut proposal = owner::intent(&f, 0, "plan");
    proposal.nodes[1].depends_on.push("park-first".into());
    store
        .accept_plan(
            &f.actor(ProcessRole::Supervisor),
            &proposal,
            &owner::nominal(&f, profile.skills[0].manifest_sha256.clone()),
        )
        .await
        .unwrap();
    store
        .configure_execution(&operator, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut store, &profile).await;
    store
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let clock = native.request("clock", None);
    let gateway = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        clock["monotonic_ns"].as_u64().unwrap(),
        clock["tick"].as_u64().unwrap(),
        false,
    )
    .unwrap();
    let mut intent = f.intent("skill", false);
    if let Some(demo::worker_intent::Operation::Skill(skill)) = &mut intent.operation {
        skill.request = profile.skills[0].request.clone();
    }
    let request = store
        .request_skill(&f.actor(ProcessRole::Worker), &intent, &gateway)
        .await
        .unwrap();
    fixture::require_execution(&admin, f.definition.scope.tenant_id, &request).await;
    let execution = Uuid::from_slice(&request.execution_id).unwrap();
    let command = store
        .dispatch_command(&f.actor(ProcessRole::Driver), mission, execution, &gateway)
        .await
        .unwrap();
    let command_path = directory.join("command.pb");
    std::fs::write(&command_path, command.encode_to_vec()).unwrap();
    let captured = native.request("execute", Some(&command_path));
    assert_eq!(captured["phase"], "ADAPTER_PHASE_COMPLETED");
    assert_eq!(captured["checkpoint_sha256"].as_str().unwrap().len(), 64);
    let mut observations = Vec::new();
    for path in captured["observations"].as_array().unwrap() {
        let value = demo::RobotObservation::decode(
            std::fs::read(directory.join(path.as_str().unwrap()))
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        store
            .admit_observation(
                &f.sensor_actor(),
                mission,
                &f.signed_observation(&value, &registry),
                &directory,
            )
            .await
            .unwrap();
        observations.push(Uuid::from_slice(&value.observation_id).unwrap());
    }
    for item in captured["reports"].as_array().unwrap() {
        let report = demo::AdapterReport::decode(
            std::fs::read(directory.join(item["path"].as_str().unwrap()))
                .unwrap()
                .as_slice(),
        )
        .unwrap();
        let signed = f.signed_report_at(
            &report,
            &registry,
            item["observed_unix_ns"].as_i64().unwrap(),
        );
        store
            .record_adapter_report(&f.actor(ProcessRole::Driver), mission, &signed)
            .await
            .unwrap();
    }
    let now = GatewaySession::from_authenticated_driver(
        f.boot,
        1,
        captured["monotonic_ns"].as_u64().unwrap(),
        captured["tick"].as_u64().unwrap(),
        false,
    )
    .unwrap();
    let mut next_assignment = f.intent("next-assignment", true);
    next_assignment.expected_revisions[0].aggregate = "task.park-next".into();
    if let Some(demo::worker_intent::Operation::Assignment(value)) = &mut next_assignment.operation
    {
        value.task_name = "park-next".into();
    }
    assert_eq!(
        store
            .assign(&f.actor(ProcessRole::Supervisor), &next_assignment)
            .await,
        Err(engram_mission::MissionError::ResourceBusy)
    );
    let unknown = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &[],
            &now,
            &directory,
            "unknown",
        )
        .await
        .unwrap();
    assert_eq!(unknown.verdict, demo::EffectVerdict::Unknown as i32);
    assert_eq!(
        store
            .assign(&f.actor(ProcessRole::Supervisor), &next_assignment)
            .await,
        Err(engram_mission::MissionError::ResourceBusy)
    );
    let mut changed_plan = proposal.clone();
    changed_plan.expected_revision = 1;
    changed_plan.idempotency_key = "change-unknown-binding".into();
    for node in &mut changed_plan.nodes {
        node.preferred_worker_names = vec!["Alias".into()];
    }
    let mut changed_nominal = owner::nominal(&f, profile.skills[0].manifest_sha256.clone());
    changed_nominal.workers[0].worker_name = "Alias".into();
    for qualification in &mut changed_nominal.task_qualifications {
        qualification.allowed_combinations[0].worker_names = vec!["Alias".into()];
    }
    changed_nominal.inputs_sha256.clear();
    changed_nominal.inputs_sha256 = Sha256::digest(changed_nominal.encode_to_vec()).to_vec();
    assert_eq!(
        store
            .accept_plan(
                &f.actor(ProcessRole::Supervisor),
                &changed_plan,
                &changed_nominal
            )
            .await,
        Err(engram_mission::MissionError::ResourceBusy)
    );
    let outcome = store
        .verify_execution(
            &verifier,
            mission,
            execution,
            &observations,
            &now,
            &directory,
            "verified",
        )
        .await
        .unwrap();
    assert_eq!(outcome.verdict, demo::EffectVerdict::Verified as i32);
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        before.tasks["park-first"].status,
        engram_mission::TaskStatus::Verified
    );
    next_assignment.expected_revisions[1].revision = before.robots[&robot];
    store
        .assign(&f.actor(ProcessRole::Supervisor), &next_assignment)
        .await
        .unwrap();
    let assigned = store.read(&operator, mission).await.unwrap();
    let mut next_skill = f.intent("next-skill", false);
    next_skill.expected_revisions[0].aggregate = "task.park-next".into();
    next_skill.expected_revisions[0].revision = assigned.tasks["park-next"].revision;
    next_skill.expected_revisions[1].revision = assigned.robots[&robot];
    if let Some(demo::worker_intent::Operation::Skill(value)) = &mut next_skill.operation {
        value.task_name = "park-next".into();
        value.request = profile.skills[1].request.clone();
    }
    let next_request = store
        .request_skill(&f.actor(ProcessRole::Worker), &next_skill, &now)
        .await
        .unwrap();
    fixture::require_execution(&admin, s.tenant_id, &next_request).await;
    let current = store.read(&operator, mission).await.unwrap();
    assert_eq!(
        current.tasks["park-next"].status,
        engram_mission::TaskStatus::Running
    );
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), current);
    let evidence = std::path::PathBuf::from(std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap());
    std::fs::write(
        evidence.join("planning-native-verification.pb"),
        outcome.encode_to_vec(),
    )
    .unwrap();
    // Export canonical admitted Event bytes as evidence, never as a state input.
    let rows = admin.query("SELECT a.protobuf FROM engram.event_admission_records a JOIN engram.events e USING(tenant_id,site_id,event_id) WHERE e.tenant_id=$1 AND e.event_type='engram.action.outcome.recorded' ORDER BY e.recorded_at,e.event_id", &[&s.tenant_id]).await.unwrap();
    let mut succeeded = 0;
    for (index, row) in rows.iter().enumerate() {
        let bytes: Vec<u8> = row.get(0);
        let event = engram_core::proto::EventEnvelope::decode(bytes.as_slice()).unwrap();
        let value =
            engram_core::proto::ActionOutcome::decode(event.payload.unwrap().value.as_slice())
                .unwrap();
        if value.status == engram_core::proto::ActionOutcomeStatus::Succeeded as i32 {
            succeeded += 1;
        }
        std::fs::write(
            evidence.join(format!("planning-native-outcome-event-{index}.pb")),
            bytes,
        )
        .unwrap();
    }
    assert_eq!(succeeded, 1);
    std::fs::write(
        evidence.join("planning-native-summary.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "scope":"synthetic native PostgreSQL qualification; no LIVE",
            "observation_count": observations.len(),
            "predecessor_state": "VERIFIED", "dependent_state":"RUNNING",
            "mission_sequence":current.mission_sequence,
            "checkpoint_sha256":captured["checkpoint_sha256"],
            "scene_sha256":fixture::hex(&f.definition.scene_sha256),
            "physics_profile_sha256":fixture::hex(&f.definition.profile_sha256),
            "outcome_verdict":outcome.verdict,
        }))
        .unwrap(),
    )
    .unwrap();
    drop(store);
    let mut reopened = f.open_with_policy(&url, &registry, owner::policy(&f)).await;
    assert_eq!(reopened.rebuild(&operator, mission).await.unwrap(), current);
}
