//! Owned-database authority qualification; synthetic cut is not native evidence.
#[path = "../../../tests/swarm/restart_full/resting_corruption.rs"]
mod corruption;
#[path = "../../../tests/swarm/execution_owner/fixture.rs"]
#[allow(dead_code, reason = "shared owned database fixture")]
mod fixture;
use engram_core::demo::{self, ProcessRole};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::mission::{
    execution_schema_registrations, mission_schema_registration, AuthenticatedActor,
    GatewaySession, MissionCheckpointWatermark, MissionStore,
};
use engram_mission::MissionError;
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn actor_at(f: &fixture::Fixture, role: ProcessRole, generation: u64) -> AuthenticatedActor {
    let s = &f.definition.scope;
    AuthenticatedActor::from_authenticated_session(
        s.tenant_id,
        s.site_id,
        s.purpose.clone(),
        match role {
            ProcessRole::Operator => f.definition.operator_actor_id,
            ProcessRole::Supervisor => f.definition.supervisor_actor_id,
            ProcessRole::Driver => f.driver,
            ProcessRole::Verifier => f.verifier,
            _ => f.worker,
        },
        role,
        generation,
    )
    .unwrap()
}

struct RestoreCase {
    f: fixture::Fixture,
    profile: demo::SimulationExecutionProfile,
    binding: demo::SimulationRestoreBinding,
}
impl RestoreCase {
    fn operator(&self) -> AuthenticatedActor {
        actor_at(&self.f, ProcessRole::Operator, 2)
    }
    fn mission(&self) -> Uuid {
        self.f.definition.scope.mission_id
    }
    fn gateway(&self) -> GatewaySession {
        GatewaySession::from_authenticated_driver(
            Uuid::from_slice(&self.binding.replacement_boot_id).unwrap(),
            1,
            100,
            50,
            false,
        )
        .unwrap()
    }
}
fn binding(
    f: &fixture::Fixture,
    profile: &demo::SimulationExecutionProfile,
    policy: &demo::SimulationCedarPolicy,
    cut: &MissionCheckpointWatermark,
    source_policy_sha256: Vec<u8>,
    replacement_boot: Uuid,
) -> demo::SimulationRestoreBinding {
    let s = &f.definition.scope;
    demo::SimulationRestoreBinding {
        schema_version: "engram.swarm-demo/resting-restore.v1".into(),
        transition_id: Uuid::now_v7().as_bytes().to_vec(),
        scope: Some(demo::Scope {
            tenant_id: s.tenant_id.as_bytes().to_vec(),
            site_id: s.site_id.as_bytes().to_vec(),
            mission_id: s.mission_id.as_bytes().to_vec(),
            run_id: s.run_id.as_bytes().to_vec(),
            purpose: s.purpose.clone(),
        }),
        frozen_cut: Some(demo::GatewayFrozenCut {
            checkpoint_id: Uuid::now_v7().as_bytes().to_vec(),
            cut_sha256: vec![12; 32],
            original_boot_id: f.boot.as_bytes().to_vec(),
            configuration_sha256: vec![13; 32],
            time: Some(demo::SimulationTime {
                run_id: s.run_id.as_bytes().to_vec(),
                epoch: profile.run_epoch,
                tick: 50,
                dt_numerator: 1,
                dt_denominator: 500,
            }),
            reports: vec![],
            report_cursor: 0,
        }),
        seal_sha256: vec![14; 32],
        canonical_mission_sequence: cut.mission_sequence,
        canonical_watermark_sha256: cut.sha256.to_vec(),
        expected_generation: 1,
        next_generation: 2,
        replacement_boot_id: replacement_boot.as_bytes().to_vec(),
        execution_profile_sha256: Sha256::digest(profile.encode_to_vec()).to_vec(),
        expected_policy_epoch: 1,
        next_policy_epoch: 2,
        replacement_policy_sha256: Sha256::digest(policy.encode_to_vec()).to_vec(),
        source_policy_sha256,
        authority_epoch: profile.authority_epoch,
    }
}
#[tokio::test]
#[ignore = "requires owned PostgreSQL through resting_owner_run.py"]
async fn resting_transition_fences_authority_and_preserves_unknown_evidence() {
    Box::pin(exercise(false)).await;
}

#[tokio::test]
#[ignore = "requires owned PostgreSQL through resting_owner_run.py"]
async fn signed_interleaved_history_refuses_pending_restore_replay() {
    Box::pin(exercise(true)).await;
}

async fn exercise(interleave: bool) {
    let f = fixture::Fixture::new();
    let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    f.setup(&admin).await;
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let profile = f.execution_profile(&url).await;
    let mut document: serde_json::Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    for source in document["sources"].as_array_mut().unwrap() {
        if source["source_actor_id"] == fixture::hex(f.source.as_bytes()) {
            source["allowed_event_types"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!("engram.swarm.restore.changed"));
        }
    }
    let source_bytes = serde_json::to_vec(&document).unwrap();
    let candidate =
        SourceAdmissionPolicySnapshot::compile(source_bytes.clone().into_boxed_slice()).unwrap();
    let mut registry = vec![
        mission_schema_registration(),
        engram_core::event::action_outcome_schema_registration(),
    ];
    registry.extend(execution_schema_registrations());
    registry.push(engram_hub::mission::resting_restore_schema_registration());
    let source_policy_sha256 = candidate.sha256().to_vec();
    let mut owner = f.open_with_policy(&url, &registry, candidate).await;
    let op = f.actor(ProcessRole::Operator);
    let mission = f.definition.scope.mission_id;
    owner.create(&op, &f.definition, "create").await.unwrap();
    owner
        .configure_execution(&op, mission, &profile, "profile")
        .await
        .unwrap();
    f.configure_cedar(&mut owner, &profile).await;
    owner
        .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
        .await
        .unwrap();
    let cut = owner
        .checkpoint_watermark(&op, mission, None)
        .await
        .unwrap();
    let replacement_boot = Uuid::now_v7();
    let mut policy = f.cedar_policy(&profile);
    policy.cedar_policy_text = policy
        .cedar_policy_text
        .replace(&f.boot.to_string(), &replacement_boot.to_string())
        .replace(
            "\"coordinator_generation\":\"1\"",
            "\"coordinator_generation\":\"2\"",
        );
    policy.policy_epoch = 2;
    let binding = binding(
        &f,
        &profile,
        &policy,
        &cut,
        source_policy_sha256,
        replacement_boot,
    );
    let mut case = RestoreCase {
        f,
        profile,
        binding,
    };
    case.reject_invalid_begin(&mut owner).await;
    Box::pin(case.begin(&mut owner)).await;
    if interleave {
        corruption::interleave(
            &mut owner,
            &case.f,
            &registry,
            SourceAdmissionPolicySnapshot::compile(source_bytes.into_boxed_slice()).unwrap(),
        )
        .await;
        return;
    }
    let (committed, activated) = Box::pin(case.activate(&mut owner, policy)).await;
    Box::pin(case.new_effect(&mut owner, &registry)).await;
    case.retry_after_generation(&mut owner, &committed, &activated)
        .await;
}

impl RestoreCase {
    async fn assert_presentation(&self, owner: &mut MissionStore<'_>, summary: &str) {
        let before = owner.read(&self.operator(), self.mission()).await.unwrap();
        let presentation = owner
            .read_presentation(&self.operator(), self.mission())
            .await
            .unwrap();
        assert_eq!(presentation.state, before);
        let entry = presentation.events.last().unwrap();
        assert_eq!(entry.cursor, before.mission_sequence);
        assert_eq!(entry.kind, "restore");
        assert_eq!(entry.summary, summary);
        assert!(entry.subject_name.is_empty());
        assert_eq!(
            owner.read(&self.operator(), self.mission()).await.unwrap(),
            before
        );
    }
    async fn reject_invalid_begin(&self, owner: &mut MissionStore<'_>) {
        let op = self.f.actor(ProcessRole::Operator);
        let before = owner.read(&op, self.mission()).await.unwrap();
        assert_eq!(
            owner
                .begin_resting_restore(
                    &self.f.actor(ProcessRole::Worker),
                    &self.binding,
                    "wrong-role"
                )
                .await,
            Err(MissionError::ScopeDenied)
        );
        let edits: [fn(&mut demo::SimulationRestoreBinding); 8] = [
            |b| b.canonical_mission_sequence -= 1,
            |b| b.canonical_watermark_sha256[0] ^= 1,
            |b| b.execution_profile_sha256[0] ^= 1,
            |b| b.source_policy_sha256[0] ^= 1,
            |b| b.authority_epoch += 1,
            |b| {
                b.expected_policy_epoch += 1;
                b.next_policy_epoch += 1;
            },
            |b| {
                b.frozen_cut.as_mut().unwrap().original_boot_id =
                    Uuid::now_v7().as_bytes().to_vec();
            },
            |b| {
                b.replacement_boot_id
                    .clone_from(&b.frozen_cut.as_ref().unwrap().original_boot_id);
            },
        ];
        for (i, edit) in edits.into_iter().enumerate() {
            let mut bad = self.binding.clone();
            edit(&mut bad);
            assert!(owner
                .begin_resting_restore(&op, &bad, &format!("bad-begin-{i}"))
                .await
                .is_err());
            assert_eq!(owner.read(&op, self.mission()).await.unwrap(), before);
        }
    }
    async fn begin(&self, owner: &mut MissionStore<'_>) {
        let mission = self.mission();
        let current = self.operator();
        let before = owner
            .read(&self.f.actor(ProcessRole::Operator), mission)
            .await
            .unwrap();
        let begun = owner
            .begin_resting_restore(
                &self.f.actor(ProcessRole::Operator),
                &self.binding,
                "restore-begin",
            )
            .await
            .unwrap();
        let after = owner.read(&current, mission).await.unwrap();
        assert_eq!(after.coordinator_generation, 2);
        assert_eq!(after.tasks, before.tasks);
        assert_eq!(after.resources, before.resources);
        self.assert_presentation(owner, "Resting restore begun; dispatch blocked")
            .await;
        assert_eq!(
            owner
                .begin_resting_restore(&current, &self.binding, "restore-begin")
                .await
                .unwrap(),
            begun
        );
        assert_eq!(owner.read(&current, mission).await.unwrap(), after);
        assert_eq!(
            owner
                .request_skill(
                    &actor_at(&self.f, ProcessRole::Worker, 2),
                    &self.f.intent("blocked", false),
                    &self.gateway()
                )
                .await,
            Err(MissionError::ResourceBusy)
        );
        let mut changed = self.binding.clone();
        changed.seal_sha256[0] ^= 1;
        assert_eq!(
            owner
                .begin_resting_restore(&current, &changed, "restore-begin")
                .await,
            Err(MissionError::IdempotencyConflict)
        );
        assert_eq!(
            owner
                .replace_supervisor_at(
                    &current,
                    mission,
                    self.f.definition.supervisor_actor_id,
                    2,
                    "pending-generation-change"
                )
                .await,
            Err(MissionError::ResourceBusy)
        );
        assert_eq!(owner.read(&current, mission).await.unwrap(), after);
    }
    async fn activate(
        &self,
        owner: &mut MissionStore<'_>,
        policy: demo::SimulationCedarPolicy,
    ) -> (
        demo::SimulationRestoreCommitted,
        demo::SimulationRestoreActivated,
    ) {
        let current = self.operator();
        let mission = self.mission();
        let committed = demo::SimulationRestoreCommitted {
            binding: Some(self.binding.clone()),
            replacement_policy: Some(policy),
            prepared: Some(demo::GatewayRestoreState {
                transition_id: self.binding.transition_id.clone(),
                binding_sha256: Sha256::digest(self.binding.encode_to_vec()).to_vec(),
                phase: demo::GatewayRestorePhase::Prepare as i32,
                dispatch_blocked: true,
                ..Default::default()
            }),
        };
        self.reject_invalid_commit(owner, &committed).await;
        let commit = owner
            .commit_resting_restore(&current, &committed, "restore-commit")
            .await
            .unwrap();
        assert_eq!(
            owner
                .commit_resting_restore(&current, &committed, "restore-commit")
                .await
                .unwrap(),
            commit
        );
        assert_eq!(
            owner
                .request_skill(
                    &actor_at(&self.f, ProcessRole::Worker, 2),
                    &self.f.intent("blocked-after-commit", false),
                    &self.gateway()
                )
                .await,
            Err(MissionError::ResourceBusy)
        );
        let status = owner
            .resting_restore_status(&current, mission)
            .await
            .unwrap();
        assert_eq!(
            status.phase,
            engram_hub::mission::RestingRestorePhase::Committed
        );
        self.assert_presentation(owner, "Resting restore committed; activation pending")
            .await;
        let activated = demo::SimulationRestoreActivated {
            transition_id: self.binding.transition_id.clone(),
            activated: Some(demo::GatewayRestoreState {
                transition_id: self.binding.transition_id.clone(),
                binding_sha256: Sha256::digest(self.binding.encode_to_vec()).to_vec(),
                phase: demo::GatewayRestorePhase::Activate as i32,
                dispatch_blocked: false,
                canonical_commit_event_id: status.commit_event_id.unwrap().as_bytes().to_vec(),
                canonical_commit_event_sha256: status.commit_event_sha256.unwrap().to_vec(),
            }),
        };
        self.reject_invalid_ack(owner, &activated).await;
        let ack = owner
            .acknowledge_resting_restore(&current, mission, &activated, "restore-activated")
            .await
            .unwrap();
        assert_eq!(
            owner
                .acknowledge_resting_restore(&current, mission, &activated, "restore-activated")
                .await
                .unwrap(),
            ack
        );
        self.assert_presentation(owner, "Resting restore activation acknowledged")
            .await;
        assert_eq!(
            owner
                .begin_resting_restore(&current, &self.binding, "restore-begin")
                .await
                .unwrap()
                .event_cursor,
            self.binding.canonical_mission_sequence + 1
        );
        (committed, activated)
    }
    async fn reject_invalid_commit(
        &self,
        owner: &mut MissionStore<'_>,
        committed: &demo::SimulationRestoreCommitted,
    ) {
        let current = self.operator();
        let before = owner.read(&current, self.mission()).await.unwrap();
        assert_eq!(
            owner
                .commit_resting_restore(
                    &self.f.actor(ProcessRole::Operator),
                    committed,
                    "stale-commit"
                )
                .await,
            Err(MissionError::StaleGeneration)
        );
        let edits: [fn(&mut demo::SimulationRestoreCommitted); 5] = [
            |c| c.prepared.as_mut().unwrap().dispatch_blocked = false,
            |c| c.prepared.as_mut().unwrap().binding_sha256[0] ^= 1,
            |c| c.prepared.as_mut().unwrap().phase = demo::GatewayRestorePhase::Activate as i32,
            |c| c.replacement_policy.as_mut().unwrap().policy_epoch += 1,
            |c| {
                c.binding.as_mut().unwrap().replacement_boot_id =
                    Uuid::now_v7().as_bytes().to_vec();
            },
        ];
        for (i, edit) in edits.into_iter().enumerate() {
            let mut bad = committed.clone();
            edit(&mut bad);
            assert!(owner
                .commit_resting_restore(&current, &bad, &format!("bad-commit-{i}"))
                .await
                .is_err());
            assert_eq!(owner.read(&current, self.mission()).await.unwrap(), before);
        }
    }
    async fn reject_invalid_ack(
        &self,
        owner: &mut MissionStore<'_>,
        activated: &demo::SimulationRestoreActivated,
    ) {
        let current = self.operator();
        let before = owner.read(&current, self.mission()).await.unwrap();
        assert_eq!(
            owner
                .acknowledge_resting_restore(
                    &self.f.actor(ProcessRole::Operator),
                    self.mission(),
                    activated,
                    "stale-ack"
                )
                .await,
            Err(MissionError::StaleGeneration)
        );
        let edits: [fn(&mut demo::SimulationRestoreActivated); 5] = [
            |a| a.activated.as_mut().unwrap().dispatch_blocked = true,
            |a| {
                a.activated.as_mut().unwrap().canonical_commit_event_id =
                    Uuid::now_v7().as_bytes().to_vec();
            },
            |a| a.activated.as_mut().unwrap().canonical_commit_event_sha256[0] ^= 1,
            |a| a.activated.as_mut().unwrap().binding_sha256[0] ^= 1,
            |a| a.transition_id = Uuid::now_v7().as_bytes().to_vec(),
        ];
        for (i, edit) in edits.into_iter().enumerate() {
            let mut bad = activated.clone();
            edit(&mut bad);
            assert!(owner
                .acknowledge_resting_restore(
                    &current,
                    self.mission(),
                    &bad,
                    &format!("bad-ack-{i}")
                )
                .await
                .is_err());
            assert_eq!(owner.read(&current, self.mission()).await.unwrap(), before);
        }
    }
    async fn new_effect(
        &mut self,
        owner: &mut MissionStore<'_>,
        registry: &[engram_core::event::EventSchemaRegistration<'_>],
    ) {
        let gateway = self.gateway();
        let mission = self.mission();
        let driver = actor_at(&self.f, ProcessRole::Driver, 2);
        assert_eq!(
            owner
                .request_skill(
                    &self.f.actor(ProcessRole::Worker),
                    &self.f.intent("stale-worker", false),
                    &gateway
                )
                .await,
            Err(MissionError::StaleGeneration)
        );
        let old_gateway =
            GatewaySession::from_authenticated_driver(self.f.boot, 1, 100, 50, false).unwrap();
        let denied = owner
            .request_skill(
                &actor_at(&self.f, ProcessRole::Worker, 2),
                &self.f.intent("old-boot", false),
                &old_gateway,
            )
            .await
            .unwrap();
        assert!(denied.execution_id.is_empty());
        let fresh = owner
            .request_skill(
                &actor_at(&self.f, ProcessRole::Worker, 2),
                &self.f.intent("new-boot-effect", false),
                &gateway,
            )
            .await
            .unwrap();
        assert_eq!(fresh.execution_id.len(), 16);
        let execution = Uuid::from_slice(&fresh.execution_id).unwrap();
        let command = owner
            .dispatch_command(&driver, mission, execution, &gateway)
            .await
            .unwrap();
        assert_eq!(
            command.lease.as_ref().unwrap().gateway_boot_id,
            self.binding.replacement_boot_id
        );
        let mut report = demo::AdapterReport {
            schema_version: "engram.swarm-demo/adapter-report.v1".into(),
            execution_id: fresh.execution_id.clone(),
            gateway_boot_id: self.binding.replacement_boot_id.clone(),
            time: self.binding.frozen_cut.as_ref().unwrap().time.clone(),
            report_cursor: 1,
            phase: demo::AdapterPhase::Accepted as i32,
            produced_at: Some(prost_types::Timestamp {
                seconds: chrono::Utc::now().timestamp(),
                nanos: 0,
            }),
            produced_monotonic_ns: 100,
            ..Default::default()
        };
        let mut wrong = report.clone();
        wrong.gateway_boot_id = self.f.boot.as_bytes().to_vec();
        assert_eq!(
            owner
                .record_adapter_report(&driver, mission, &self.f.signed_report(&wrong, registry))
                .await,
            Err(MissionError::ScopeDenied)
        );
        let signed = self.f.signed_report(&report, registry);
        let admitted = owner
            .record_adapter_report(&driver, mission, &signed)
            .await
            .unwrap();
        assert_eq!(
            owner
                .record_adapter_report(&driver, mission, &signed)
                .await
                .unwrap(),
            admitted
        );
        owner.rebuild(&self.operator(), mission).await.unwrap();
        self.f.boot = Uuid::from_slice(&self.binding.replacement_boot_id).unwrap();
        report.report_cursor = 2;
        report.produced_monotonic_ns = 101;
        report.phase = demo::AdapterPhase::Started as i32;
        owner
            .record_adapter_report(&driver, mission, &self.f.signed_report(&report, registry))
            .await
            .unwrap();
        Box::pin(self.unavailable_evidence(owner, registry, execution)).await;
        self.unresolved_checkpoint(owner, &report).await;
    }
    async fn unresolved_checkpoint(
        &self,
        owner: &mut MissionStore<'_>,
        report: &demo::AdapterReport,
    ) {
        let mission = self.mission();
        let refs = [demo::GatewayExecutionReconciliation {
            execution_id: report.execution_id.clone(),
            report_cursor: 2,
            report_sha256: Sha256::digest(report.encode_to_vec()).to_vec(),
        }];
        let cut = owner
            .checkpoint_watermark_for_native(&self.operator(), mission, self.f.boot, &refs, None)
            .await
            .unwrap();
        assert!(owner
            .checkpoint_watermark_for_native(
                &self.operator(),
                mission,
                Uuid::from_slice(&self.binding.frozen_cut.as_ref().unwrap().original_boot_id)
                    .unwrap(),
                &refs,
                None
            )
            .await
            .is_err());
        let mut next = self.binding.clone();
        next.transition_id = Uuid::now_v7().as_bytes().to_vec();
        next.expected_generation = 2;
        next.next_generation = 3;
        next.expected_policy_epoch = 2;
        next.next_policy_epoch = 3;
        next.replacement_boot_id = Uuid::now_v7().as_bytes().to_vec();
        next.canonical_mission_sequence = cut.mission_sequence;
        next.canonical_watermark_sha256 = cut.sha256.to_vec();
        let native = next.frozen_cut.as_mut().unwrap();
        native.original_boot_id = self.f.boot.as_bytes().to_vec();
        native.reports = refs.to_vec();
        native.report_cursor = 2;
        assert_eq!(
            owner
                .begin_resting_restore(&self.operator(), &next, "unresolved-refuses")
                .await,
            Err(MissionError::ResourceBusy)
        );
    }
    async fn unavailable_evidence(
        &self,
        owner: &mut MissionStore<'_>,
        registry: &[engram_core::event::EventSchemaRegistration<'_>],
        execution: Uuid,
    ) {
        // Synthetic unavailable input qualifies admission and UNKNOWN only.
        let mut sample = demo::RobotObservation {
            schema_version: "engram.swarm-demo/observation.v1".into(),
            scope: self.binding.scope.clone(),
            observation_id: Uuid::now_v7().as_bytes().to_vec(),
            robot_id: self.f.definition.robot_ids[0].as_bytes().to_vec(),
            execution_id: execution.as_bytes().to_vec(),
            sensor_name: "C1.odometry".into(),
            sample_time: self.binding.frozen_cut.as_ref().unwrap().time.clone(),
            valid_for_ticks: 50,
            source_profile_sha256: self.profile.physics_profile_sha256.clone(),
            evidence_class: "SIMULATED".into(),
            ..Default::default()
        };
        let bytes = sample.encode_to_vec();
        sample.evidence_sha256 = Sha256::digest(&bytes).to_vec();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.cache")
            .join(format!("restore-observations-{}", Uuid::now_v7()));
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(root.join("evidence")).unwrap();
        std::fs::write(
            root.join("evidence")
                .join(format!("{}.pb", fixture::hex(&sample.evidence_sha256))),
            bytes,
        )
        .unwrap();
        let root = root.canonicalize().unwrap();
        let signed = self.f.signed_observation(&sample, registry);
        let s = &self.f.definition.scope;
        let sensor = AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            self.f.sensor,
            ProcessRole::Driver,
            2,
        )
        .unwrap();
        let wrong = observation_boot(
            &signed,
            registry,
            &self.binding.frozen_cut.as_ref().unwrap().original_boot_id,
        );
        assert_eq!(
            owner
                .admit_observation(&sensor, self.mission(), &wrong, &root)
                .await,
            Err(MissionError::ScopeDenied)
        );
        let admitted = owner
            .admit_observation(&sensor, self.mission(), &signed, &root)
            .await
            .unwrap();
        assert_eq!(
            owner
                .admit_observation(&sensor, self.mission(), &signed, &root)
                .await
                .unwrap(),
            admitted
        );
        let gateway =
            GatewaySession::from_authenticated_driver(self.f.boot, 1, 102, 51, false).unwrap();
        let result = owner
            .verify_execution(
                &actor_at(&self.f, ProcessRole::Verifier, 2),
                self.mission(),
                execution,
                &[Uuid::from_slice(&sample.observation_id).unwrap()],
                &gateway,
                &root,
                "new-boot-unknown",
            )
            .await
            .unwrap();
        assert_eq!(
            result.verdict,
            demo::EffectVerdict::Unknown as i32,
            "unavailable sensor cannot prove any effect"
        );
    }
}

impl RestoreCase {
    async fn retry_after_generation(
        &self,
        owner: &mut MissionStore<'_>,
        committed: &demo::SimulationRestoreCommitted,
        activated: &demo::SimulationRestoreActivated,
    ) {
        owner
            .replace_supervisor_at(
                &self.operator(),
                self.mission(),
                self.f.definition.supervisor_actor_id,
                2,
                "later-generation",
            )
            .await
            .unwrap();
        let current = actor_at(&self.f, ProcessRole::Operator, 3);
        let before = owner.read(&current, self.mission()).await.unwrap();
        assert_eq!(
            owner
                .begin_resting_restore(&current, &self.binding, "restore-begin")
                .await
                .unwrap()
                .event_cursor,
            self.binding.canonical_mission_sequence + 1
        );
        assert_eq!(
            owner
                .commit_resting_restore(&current, committed, "restore-commit")
                .await
                .unwrap()
                .event_cursor,
            self.binding.canonical_mission_sequence + 2
        );
        assert_eq!(
            owner
                .acknowledge_resting_restore(
                    &current,
                    self.mission(),
                    activated,
                    "restore-activated"
                )
                .await
                .unwrap()
                .event_cursor,
            self.binding.canonical_mission_sequence + 3
        );
        assert_eq!(owner.read(&current, self.mission()).await.unwrap(), before);
        assert_eq!(
            owner
                .acknowledge_resting_restore(
                    &self.operator(),
                    self.mission(),
                    activated,
                    "restore-activated"
                )
                .await,
            Err(MissionError::StaleGeneration)
        );
    }
}
fn observation_boot(
    bytes: &[u8],
    registry: &[engram_core::event::EventSchemaRegistration<'_>],
    boot: &[u8],
) -> Vec<u8> {
    use engram_core::{
        event::SchemaAdmission,
        signature::{self, KeyValidity, SigningKeyRecord},
    };
    let mut envelope = engram_core::proto::EventEnvelope::decode(bytes).unwrap();
    envelope.robot_boot_id = boot.to_vec();
    envelope.content_hash.clear();
    envelope.signature = None;
    let admission = SchemaAdmission::new(registry).unwrap();
    let valid = admission.validate(envelope).unwrap();
    let key = ed25519_dalek::SigningKey::from_bytes(&[3; 32]);
    let validity = KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap();
    signature::sign(&valid, &SigningKeyRecord::new(&key, validity))
        .unwrap()
        .wire()
        .to_vec()
}
