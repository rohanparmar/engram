use ed25519_dalek::SigningKey;
use engram_core::demo::{self, ProcessRole};
use engram_core::event::EventSchemaRegistration;
use engram_core::signature::KeyValidity;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::mission::{AuthenticatedActor, MissionStore, OwnerConfiguration};
use engram_mission::{MissionDefinition, Scope, TaskDefinition};
use prost::Message;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut value, byte| {
        write!(value, "{byte:02x}").unwrap();
        value
    })
}
pub async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}
pub async fn require_execution(admin: &Client, tenant: Uuid, receipt: &demo::IntentReceipt) {
    if receipt.execution_id.is_empty() {
        let decision = Uuid::from_slice(&receipt.decision_id).unwrap();
        let row = admin.query_one("SELECT a.protobuf FROM engram.swarm_execution_requests r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE r.tenant_id=$1 AND r.decision_id=$2", &[&tenant,&decision]).await.unwrap();
        let bytes: Vec<u8> = row.get(0);
        let event = engram_core::proto::EventEnvelope::decode(bytes.as_slice()).unwrap();
        let history =
            demo::MissionExecutionEvent::decode(event.payload.unwrap().value.as_slice()).unwrap();
        let Some(demo::mission_execution_event::Operation::Requested(record)) = history.operation
        else {
            panic!("expected request history");
        };
        let decision = record.decision.unwrap();
        panic!(
            "expected executable synthetic fixture; policy={} reasons={:?}",
            decision.policy_result, decision.reason_codes
        );
    }
}
pub struct Fixture {
    pub definition: MissionDefinition,
    pub source: Uuid,
    pub worker: Uuid,
    pub sensor: Uuid,
    pub driver: Uuid,
    pub verifier: Uuid,
    pub boot: Uuid,
}
impl Fixture {
    /// Concrete synthetic-site candidate only; this helper supplies no human
    /// policy approval and is never called by an operative runtime launcher.
    pub fn cedar_policy(
        &self,
        profile: &demo::SimulationExecutionProfile,
    ) -> demo::SimulationCedarPolicy {
        let full_profile = profile.schema_version == "engram.swarm-demo/execution-profile.v6";
        let lift_profile = profile.schema_version == "engram.swarm-demo/execution-profile.v2";
        let manipulation_profile =
            profile.schema_version == "engram.swarm-demo/execution-profile.v3";
        let construction_profile =
            profile.schema_version == "engram.swarm-demo/execution-profile.v5";
        let mixed_profile = profile.schema_version == "engram.swarm-demo/execution-profile.v4";
        let mut schema: serde_json::Value = serde_json::from_str(if full_profile {
            include_str!("../../../services/hub/src/mission/execution_policy_service_schema.json")
        } else if construction_profile {
            include_str!(
                "../../../services/hub/src/mission/execution_policy_construction_schema.json"
            )
        } else if mixed_profile {
            include_str!("../../../services/hub/src/mission/execution_policy_mixed_schema.json")
        } else if manipulation_profile {
            include_str!(
                "../../../services/hub/src/mission/execution_policy_manipulation_schema.json"
            )
        } else if lift_profile {
            include_str!("../../../services/hub/src/mission/execution_policy_lift_schema.json")
        } else {
            include_str!("../../../services/hub/src/mission/execution_policy_schema.json")
        })
        .unwrap();
        schema.sort_all_objects();
        let s = &self.definition.scope;
        let clauses = profile.skills.iter().map(|binding| {
            let (skill, zone) = match binding.request.as_ref().unwrap().operation.as_ref().unwrap() {
                demo::skill_request::Operation::Park(p) => ("park", &p.parking_zone),
                demo::skill_request::Operation::Navigate(n) => ("navigate", &n.destination_zone),
                demo::skill_request::Operation::Lift(l) => ("lift", &l.target_name),
                demo::skill_request::Operation::Pickup(p) => ("pickup",&p.part_name),
                demo::skill_request::Operation::Place(p) => ("place",&p.destination_name),
                demo::skill_request::Operation::CooperativePickup(p) => ("cooperative_pickup", &p.part_name),
                demo::skill_request::Operation::CooperativePlace(p) => ("cooperative_place", &p.destination_name),
                demo::skill_request::Operation::LoadedTransport(p) => ("loaded_transport", &p.destination_zone),
                demo::skill_request::Operation::BatteryExchange(p) => ("battery_exchange", &p.replacement_pack_name),
                demo::skill_request::Operation::Inspect(p) => ("inspect", &p.assembly_name),
            };
            let procedure = binding.procedure.as_ref().unwrap();
            let robot = Uuid::from_slice(&binding.robot_id).unwrap();
            let mut resources = self.definition.tasks.iter().find(|t| t.task_name == binding.task_name).unwrap().resources.clone();
            resources.extend([format!("robot.{robot}"), format!("task.{}",binding.task_name)]); resources.sort();
            let mut fixed = json!({
                "tenant_id":s.tenant_id.to_string(),"site_id":s.site_id.to_string(),"purpose":s.purpose,
                "mission_id":s.mission_id.to_string(),"run_id":s.run_id.to_string(),"task_name":binding.task_name,"zone":zone,
                "profile_sha256":hex(&Sha256::digest(profile.encode_to_vec())),"binding_sha256":hex(&binding.binding_sha256),
                "procedure_id":Uuid::from_slice(&procedure.procedure_id).unwrap().to_string(),"procedure_version":procedure.version,
                "procedure_sha256":hex(&binding.procedure_sha256),"manifest_version":binding.manifest_version,
                "manifest_sha256":hex(&binding.manifest_sha256),"manifest_activation_generation":binding.manifest_activation_generation.to_string(),
                "coordinator_generation":"1","authority_grant_id":Uuid::from_slice(&profile.authority_grant_id).unwrap().to_string(),
                "authority_epoch":profile.authority_epoch.to_string(),"gateway_boot_id":Uuid::from_slice(&profile.gateway_boot_id).unwrap().to_string(),
                "run_epoch":profile.run_epoch.to_string(),"resources":resources,"evidence_class":"SIMULATED","safety_clear":true,
                "max_duration_ticks":binding.max_duration_ticks,"max_speed_bits":format!("{:016x}",binding.max_speed_m_s.to_bits())
            });
            if let Some(stage)=&binding.stage { fixed["stage_name"]=json!(stage.stage_name); }
            if let Some(q)=&binding.manipulation {
                let context=fixed.as_object_mut().unwrap();context.remove("zone");
                context.insert("part_name".into(),json!(q.part_name));context.insert("grasp_name".into(),json!(q.grasp_name));context.insert("destination_name".into(),json!(q.destination_name));context.insert("sensor_name".into(),json!(q.sensor_name));context.insert("sensor_profile_sha256".into(),json!(hex(&q.sensor_profile_sha256)));
            }
            if let Some(lift)=&binding.lift {
                let context=fixed.as_object_mut().unwrap();context.remove("zone");
                context.insert("target_name".into(),json!(zone));
                context.insert("joint_name".into(),json!(lift.joint_name));
                context.insert("target_position_bits".into(),json!(format!("{:016x}",lift.target_position_m.to_bits())));
                context.insert("sensor_name".into(),json!(lift.sensor_name));
                context.insert("sensor_profile_sha256".into(),json!(hex(&lift.sensor_profile_sha256)));
            }
            // Flat record equality preserves every exact field while avoiding a
            // deeply left-nested conjunction on large native test futures.
            let actual = fixed.as_object().unwrap().keys().map(|name|format!("{name}:context.{name}")).collect::<Vec<_>>().join(",");
            let conditions = format!("{{{actual}}} == {fixed}");
            format!("permit (principal == EngramSwarm::Worker::\"{}\", action == EngramSwarm::Action::\"{skill}\", resource == EngramSwarm::Robot::\"{robot}\") when {{\n  {conditions} &&\n  context.assignment_fence != \"0\"\n}};",self.worker)
        }).collect::<Vec<_>>().join("\n");
        demo::SimulationCedarPolicy {
            schema_version: "engram.swarm-demo/cedar-policy.v1".into(),
            policy_epoch: 1,
            execution_profile_sha256: Sha256::digest(profile.encode_to_vec()).to_vec(),
            cedar_schema_json: serde_json::to_vec(&schema).unwrap(),
            cedar_policy_text: clauses,
            engine_version: "cedar-policy/4.12.0".into(),
            context_mapping_version: if full_profile {
                "engram-simulation-cedar-context-v6"
            } else if construction_profile {
                "engram-simulation-cedar-context-v5"
            } else if mixed_profile {
                "engram-simulation-cedar-context-v4"
            } else if manipulation_profile {
                "engram-simulation-cedar-context-v3"
            } else if lift_profile {
                "engram-simulation-cedar-context-v2"
            } else {
                "engram-simulation-cedar-context-v1"
            }
            .into(),
            policy_name: "synthetic-execution-fixture".into(),
            policy_version: "1".into(),
        }
    }
    pub async fn configure_cedar(
        &self,
        store: &mut MissionStore<'_>,
        profile: &demo::SimulationExecutionProfile,
    ) {
        let policy = self.cedar_policy(profile);
        store
            .configure_execution_policy(
                &self.actor(ProcessRole::Operator),
                self.definition.scope.mission_id,
                &policy,
                0,
                "cedar-policy",
            )
            .await
            .unwrap();
    }
    pub fn new() -> Self {
        Self {
            definition: MissionDefinition {
                scope: Scope {
                    tenant_id: Uuid::now_v7(),
                    site_id: Uuid::now_v7(),
                    mission_id: Uuid::now_v7(),
                    run_id: Uuid::now_v7(),
                    purpose: "swarm-execution-test".into(),
                },
                goal_sha256: [1; 32],
                design_sha256: [2; 32],
                scene_sha256: [3; 32],
                profile_sha256: [4; 32],
                operator_actor_id: Uuid::now_v7(),
                supervisor_actor_id: Uuid::now_v7(),
                tasks: vec![TaskDefinition {
                    task_name: "park-first".into(),
                    resources: vec!["corridor.alpha".into(), "zone.work-c1".into()],
                }],
                robot_ids: vec![Uuid::now_v7()],
            },
            source: Uuid::now_v7(),
            worker: Uuid::now_v7(),
            sensor: Uuid::now_v7(),
            driver: Uuid::now_v7(),
            verifier: Uuid::now_v7(),
            boot: Uuid::now_v7(),
        }
    }
    pub fn actor(&self, role: ProcessRole) -> AuthenticatedActor {
        let actor = match role {
            ProcessRole::Operator => self.definition.operator_actor_id,
            ProcessRole::Supervisor => self.definition.supervisor_actor_id,
            ProcessRole::Worker => self.worker,
            ProcessRole::Driver => self.driver,
            ProcessRole::Verifier => self.verifier,
            _ => panic!("unsupported fixture role"),
        };
        let s = &self.definition.scope;
        AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            actor,
            role,
            1,
        )
        .unwrap()
    }
    pub fn policy(&self) -> SourceAdmissionPolicySnapshot {
        let s = &self.definition.scope;
        let mut sources=[(self.source,1_u8,vec!["engram.action.outcome.recorded","engram.swarm.execution.changed","engram.swarm.mission.changed"]),(self.driver,2,vec!["engram.swarm.adapter.reported"]),(self.sensor,3,vec!["engram.swarm.robot.observed"]),(self.verifier,4,vec!["engram.swarm.verification.recorded"])].into_iter().map(|(actor,seed,types)|json!({"tenant_id":hex(s.tenant_id.as_bytes()),"site_id":hex(s.site_id.as_bytes()),"source_actor_id":hex(actor.as_bytes()),"allowed_event_types":types,"keys":[{"public_key":hex(&SigningKey::from_bytes(&[seed;32]).verifying_key().to_bytes()),"not_before":{"seconds":1_700_000_000,"nanos":0},"not_after":{"seconds":2_100_000_000,"nanos":0},"lifecycle":"ACTIVE"}]})).collect::<Vec<_>>();
        for source in &mut sources {
            if source["source_actor_id"] == hex(self.sensor.as_bytes()) {
                source["robot_id"] = json!(hex(self.definition.robot_ids[0].as_bytes()));
            }
        }
        sources.sort_by(|left, right| {
            left["source_actor_id"]
                .as_str()
                .cmp(&right["source_actor_id"].as_str())
        });
        SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&json!({"profile":"engram.event-source-admission/draft-m1-002-v1","status":"draft-candidate-not-approved","policy_epoch":1,"integrity_profile":"engram.event-integrity/draft-m1-002-v1","integrity_profile_sha256":"b69f10334dea3e9535108e45cce48ba57d35a1e9a0588039f05eb6ec374e066d","effective_at":{"seconds":1_700_000_000,"nanos":0},"sources":sources})).unwrap().into_boxed_slice()).unwrap()
    }
    pub async fn setup(&self, admin: &Client) {
        let s = &self.definition.scope;
        admin.execute("INSERT INTO engram.tenants(tenant_id,display_name) VALUES($1,'Synthetic execution test')",&[&s.tenant_id]).await.unwrap();
        admin.execute("INSERT INTO engram.sites(tenant_id,site_id,display_name,purpose_scope) VALUES($1,$2,'Synthetic execution site',ARRAY[$3])",&[&s.tenant_id,&s.site_id,&s.purpose]).await.unwrap();
        for actor in [
            self.source,
            self.worker,
            self.sensor,
            self.driver,
            self.verifier,
            self.definition.operator_actor_id,
            self.definition.supervisor_actor_id,
            self.definition.robot_ids[0],
        ] {
            let kind = if actor == self.definition.robot_ids[0] {
                "ROBOT"
            } else {
                "ADAPTER"
            };
            admin.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5])",&[&s.tenant_id,&s.site_id,&actor,&kind,&s.purpose]).await.unwrap();
        }
    }
    pub async fn open<'a>(
        &self,
        url: &str,
        registry: &'a [EventSchemaRegistration<'a>],
    ) -> MissionStore<'a> {
        self.open_with_policy(url, registry, self.policy()).await
    }
    pub async fn open_with_policy<'a>(
        &self,
        url: &str,
        registry: &'a [EventSchemaRegistration<'a>],
        candidate: SourceAdmissionPolicySnapshot,
    ) -> MissionStore<'a> {
        let s = &self.definition.scope;
        MissionStore::open_local_candidate(
            url,
            OwnerConfiguration {
                tenant_id: s.tenant_id,
                site_id: s.site_id,
                purpose: s.purpose.clone(),
                source_actor_id: self.source,
                operator_actor_id: self.definition.operator_actor_id,
            },
            registry,
            candidate,
            SigningKey::from_bytes(&[1; 32]),
            KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap(),
        )
        .await
        .unwrap()
    }
    pub fn intent(&self, key: &str, assignment: bool) -> demo::WorkerIntent {
        demo::WorkerIntent {
            schema_version: "engram.swarm-demo/intent.v1".into(),
            mission_id: self.definition.scope.mission_id.as_bytes().to_vec(),
            idempotency_key: key.into(),
            expected_revisions: vec![
                demo::AggregateRevision {
                    aggregate: "task.park-first".into(),
                    revision: if assignment { 1 } else { 2 },
                },
                demo::AggregateRevision {
                    aggregate: format!("robot.{}", self.definition.robot_ids[0]),
                    revision: if assignment { 1 } else { 2 },
                },
            ],
            operation: Some(if assignment {
                demo::worker_intent::Operation::Assignment(demo::AssignmentIntent {
                    task_name: "park-first".into(),
                    robot_id: self.definition.robot_ids[0].as_bytes().to_vec(),
                })
            } else {
                demo::worker_intent::Operation::Skill(demo::SkillIntent {
                    stage_name: String::new(),
                    task_name: "park-first".into(),
                    robot_id: self.definition.robot_ids[0].as_bytes().to_vec(),
                    request: Some(demo::SkillRequest {
                        operation: Some(demo::skill_request::Operation::Park(demo::Park {
                            parking_zone: "work-c1".into(),
                        })),
                    }),
                })
            }),
        }
    }
}

impl Fixture {
    pub async fn execution_profile(&self, url: &str) -> demo::SimulationExecutionProfile {
        self.execution_profile_for_skill(
            url,
            demo::SkillRequest {
                operation: Some(demo::skill_request::Operation::Park(demo::Park {
                    parking_zone: "work-c1".into(),
                })),
            },
        )
        .await
    }
    #[allow(
        clippy::too_many_lines,
        reason = "this fixture registers a real immutable manifest and exact canonical Procedure/profile tuple"
    )]
    pub async fn execution_profile_for_skill(
        &self,
        url: &str,
        request: demo::SkillRequest,
    ) -> demo::SimulationExecutionProfile {
        use engram_core::proto::{
            self, CapabilityStatus, CoordinateFrameDefinition, NetworkCapability, PrivacyClass,
            RobotManifest, SafetyProfile, SkillCapability,
        };
        use engram_core::robot_manifest::ValidatedRobotManifest;
        use engram_hub::append::TrustedEventScope;
        use engram_hub::robots::RobotRegistry;
        let s = &self.definition.scope;
        let skill_name = match request
            .operation
            .as_ref()
            .expect("fixture requires a typed skill")
        {
            demo::skill_request::Operation::Park(_) => "park",
            demo::skill_request::Operation::Navigate(_) => "navigate",
            demo::skill_request::Operation::Lift(_) => "lift",
            demo::skill_request::Operation::Pickup(_)
            | demo::skill_request::Operation::Place(_)
            | demo::skill_request::Operation::CooperativePickup(_)
            | demo::skill_request::Operation::CooperativePlace(_)
            | demo::skill_request::Operation::LoadedTransport(_)
            | demo::skill_request::Operation::BatteryExchange(_)
            | demo::skill_request::Operation::Inspect(_) => {
                panic!("use dedicated manipulation owner fixture")
            }
        };
        let robot = self.definition.robot_ids[0];
        let procedure_id = Uuid::now_v7();
        let manifest = ValidatedRobotManifest::try_from_proto(RobotManifest {
            robot_id: robot.as_bytes().to_vec(),
            manifest_version: "simulation-1".into(),
            embodiment_family: "swarm-courier".into(),
            sensor_capabilities: [
                ("C1.odometry", "odometry"),
                ("C1.proximity.front-left", "proximity"),
                ("C1.proximity.front", "proximity"),
                ("C1.proximity.front-right", "proximity"),
            ]
            .into_iter()
            .chain((skill_name == "lift").then_some(("C1.lift.joints", "joints")))
            .map(|(name, modality)| proto::SensorCapability {
                capability_id: name.into(),
                modality: modality.into(),
                coordinate_frames: vec!["world".into()],
                maximum_privacy_class: PrivacyClass::SiteInternal as i32,
                status: CapabilityStatus::Available as i32,
                limits: None,
            })
            .collect(),
            skills: vec![SkillCapability {
                skill_name: skill_name.into(),
                versions: vec!["1".into()],
                procedure_ids: vec![procedure_id.as_bytes().to_vec()],
                adapter_id: engram_decision::swarm::ADAPTER_ID.into(),
                status: CapabilityStatus::Available as i32,
                ..Default::default()
            }],
            coordinate_frames: vec![
                CoordinateFrameDefinition {
                    frame_id: "base".into(),
                    ..Default::default()
                },
                CoordinateFrameDefinition {
                    frame_id: "world".into(),
                    ..Default::default()
                },
            ],
            payload_and_reach_limits: Some(prost_types::Struct::default()),
            supported_privacy_classes: vec![PrivacyClass::SiteInternal as i32],
            network_capabilities: Some(NetworkCapability {
                site_network_available: true,
                estimated_upstream_bytes_per_second: 1,
                estimated_downstream_bytes_per_second: 1,
                supported_transports: vec!["uds".into()],
                ..Default::default()
            }),
            safety_profile: Some(SafetyProfile {
                profile_id: "simulation-only".into(),
                version: "1".into(),
                hard_stop_conditions: vec!["estop".into()],
                content_hash: vec![2; 32],
                ..Default::default()
            }),
            issued_at: Some(prost_types::Timestamp {
                seconds: 1_700_000_000,
                nanos: 0,
            }),
            content_hash: vec![1; 32],
            ..Default::default()
        })
        .unwrap();
        let scope =
            TrustedEventScope::new(s.tenant_id, s.site_id, self.source, robot, &s.purpose).unwrap();
        let registration = RobotRegistry::open_local_candidate(url, scope)
            .unwrap()
            .register_manifest(&manifest)
            .await
            .unwrap();
        let procedure = proto::ProcedureVersion {
            procedure_id: procedure_id.as_bytes().to_vec(),
            version: "1".into(),
            goal: if skill_name == "lift" {
                "Reach the approved named lift detent and stop the linear joint"
            } else {
                "Reach the approved parking zone and remain stopped"
            }
            .into(),
            skill_slots: vec![proto::SkillSlot {
                slot_name: "move".into(),
                kind: proto::SkillSlotKind::Effector as i32,
                compatible_skill_names: vec![skill_name.into()],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut binding = demo::SimulationSkillBinding {
            carrier: None,
            stage: None,
            cooperative: None,
            service: None,
            inspection: None,
            manipulation: None,
            lift: None,
            task_name: "park-first".into(),
            robot_id: robot.as_bytes().to_vec(),
            request: Some(request),
            procedure_sha256: Sha256::digest(procedure.encode_to_vec()).to_vec(),
            procedure: Some(procedure),
            binding_sha256: vec![],
            manifest_version: registration.active.manifest_version,
            manifest_activation_generation: registration.active.activation_generation,
            manifest_sha256: registration.active.manifest_storage_sha256.to_vec(),
            max_duration_ticks: 4000,
            max_speed_m_s: 0.3,
            target_pose: Some(demo::Pose {
                x_m: 1.0,
                y_m: 1.0,
                z_m: 0.16,
                qw: 1.0,
                ..Default::default()
            }),
        };
        if skill_name == "lift" {
            let Some(demo::skill_request::Operation::Lift(target)) =
                binding.request.as_ref().unwrap().operation.as_ref()
            else {
                unreachable!()
            };
            binding.target_pose = None;
            binding.max_speed_m_s = 0.1;
            binding.lift = Some(demo::SimulationLiftQualification {
                joint_name: "C1.lift.z".into(),
                target_position_m: if target.target_name == "travel" {
                    0.25
                } else {
                    0.0
                },
                position_tolerance_m: 0.003,
                stopped_velocity_m_s: 0.02,
                max_effort_n: 600.0,
                sensor_name: "C1.lift.joints".into(),
                sensor_profile_sha256: Sha256::digest(include_bytes!(
                    "../../../demo/swarm/robots/mechanisms-v1.json"
                ))
                .to_vec(),
            });
        }
        binding.binding_sha256 = Sha256::digest(binding.encode_to_vec()).to_vec();
        demo::SimulationExecutionProfile {
            schema_version: if skill_name == "lift" {
                "engram.swarm-demo/execution-profile.v2"
            } else {
                "engram.swarm-demo/execution-profile.v1"
            }
            .into(),
            scene_sha256: self.definition.scene_sha256.to_vec(),
            physics_profile_sha256: self.definition.profile_sha256.to_vec(),
            driver_actor_id: self.driver.as_bytes().to_vec(),
            verifier_actor_id: self.verifier.as_bytes().to_vec(),
            gateway_boot_id: self.boot.as_bytes().to_vec(),
            run_epoch: 1,
            authority_grant_id: Uuid::now_v7().as_bytes().to_vec(),
            authority_epoch: 1,
            max_lease_duration_ns: 8_000_000_000,
            workers: vec![demo::SimulationWorkerBinding {
                actor_id: self.worker.as_bytes().to_vec(),
                robot_id: robot.as_bytes().to_vec(),
                sensor_actor_id: self.sensor.as_bytes().to_vec(),
            }],
            skills: vec![binding],
            verification: Some(demo::SimulationVerificationProfile {
                verifier_profile_sha256: vec![6; 32],
                position_tolerance_m: 0.06,
                heading_tolerance_rad: 0.06,
                stopped_speed_m_s: 0.025,
                stopped_yaw_rate_rad_s: 0.06,
                stopped_duration_ticks: 100,
                max_observation_age_ticks: 250,
                max_position_uncertainty_m: 0.02,
            }),
        }
    }
}

impl Fixture {
    pub fn json(&self) -> serde_json::Value {
        let s = &self.definition.scope;
        json!({"tenant":s.tenant_id.to_string(),"site":s.site_id.to_string(),"mission":s.mission_id.to_string(),"run":s.run_id.to_string(),"operator":self.definition.operator_actor_id.to_string(),"supervisor":self.definition.supervisor_actor_id.to_string(),"robot":self.definition.robot_ids[0].to_string(),"source":self.source.to_string(),"worker":self.worker.to_string(),"sensor":self.sensor.to_string(),"driver":self.driver.to_string(),"verifier":self.verifier.to_string(),"boot":self.boot.to_string()})
    }
    pub fn from_json(value: &serde_json::Value) -> Self {
        let id = |key: &str| Uuid::parse_str(value[key].as_str().unwrap()).unwrap();
        let mut f = Self::new();
        f.definition.scope.tenant_id = id("tenant");
        f.definition.scope.site_id = id("site");
        f.definition.scope.mission_id = id("mission");
        f.definition.scope.run_id = id("run");
        f.definition.operator_actor_id = id("operator");
        f.definition.supervisor_actor_id = id("supervisor");
        f.definition.robot_ids = vec![id("robot")];
        f.source = id("source");
        f.worker = id("worker");
        f.sensor = id("sensor");
        f.driver = id("driver");
        f.verifier = id("verifier");
        f.boot = id("boot");
        f
    }
}

impl Fixture {
    pub fn signed_report(
        &self,
        report: &demo::AdapterReport,
        registry: &[EventSchemaRegistration<'_>],
    ) -> Vec<u8> {
        self.signed_report_at(
            report,
            registry,
            chrono::Utc::now().timestamp_nanos_opt().unwrap(),
        )
    }
    pub fn signed_report_at(
        &self,
        report: &demo::AdapterReport,
        registry: &[EventSchemaRegistration<'_>],
        observed_unix_ns: i64,
    ) -> Vec<u8> {
        use engram_core::event::SchemaAdmission;
        use engram_core::proto::{EventEnvelope, HybridLogicalClock, PrivacyClass, RetentionClass};
        use engram_core::signature::{self, SigningKeyRecord};
        use prost_types::{Any, Timestamp};
        let s = &self.definition.scope;
        let now = chrono::Utc::now();
        let timestamp = Timestamp {
            seconds: now.timestamp(),
            nanos: i32::try_from(now.timestamp_subsec_nanos()).unwrap(),
        };
        let observed_at = Timestamp {
            seconds: observed_unix_ns / 1_000_000_000,
            nanos: i32::try_from(observed_unix_ns % 1_000_000_000).unwrap(),
        };
        let envelope = EventEnvelope {
            event_id: Uuid::now_v7().as_bytes().to_vec(),
            tenant_id: s.tenant_id.as_bytes().to_vec(),
            site_id: s.site_id.as_bytes().to_vec(),
            source_actor_id: self.driver.as_bytes().to_vec(),
            observed_at: Some(observed_at),
            recorded_at: Some(timestamp),
            hlc: Some(HybridLogicalClock {
                physical_time_ms: now.timestamp_millis(),
                node_id: self.driver.as_bytes().to_vec(),
                ..Default::default()
            }),
            event_type: "engram.swarm.adapter.reported".into(),
            schema_version: "swarm-adapter-report-v1".into(),
            payload: Some(Any {
                type_url: "type.googleapis.com/engram.demo.v1.AdapterReport".into(),
                value: report.encode_to_vec(),
            }),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            privacy_class: PrivacyClass::SiteInternal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..Default::default()
        };
        let admission = SchemaAdmission::new(registry).unwrap();
        let validated = admission.validate(envelope).unwrap();
        let key = SigningKey::from_bytes(&[2; 32]);
        let validity = KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap();
        signature::sign(&validated, &SigningKeyRecord::new(&key, validity))
            .unwrap()
            .wire()
            .to_vec()
    }
    pub fn sensor_actor(&self) -> AuthenticatedActor {
        let s = &self.definition.scope;
        AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            self.sensor,
            ProcessRole::Driver,
            1,
        )
        .unwrap()
    }
    pub fn signed_observation(
        &self,
        observed: &demo::RobotObservation,
        registry: &[EventSchemaRegistration<'_>],
    ) -> Vec<u8> {
        use engram_core::event::SchemaAdmission;
        use engram_core::proto::{EventEnvelope, HybridLogicalClock, PrivacyClass, RetentionClass};
        use engram_core::signature::{self, SigningKeyRecord};
        use prost_types::{Any, Timestamp};
        let s = &self.definition.scope;
        let now = chrono::Utc::now();
        let timestamp = Timestamp {
            seconds: now.timestamp(),
            nanos: i32::try_from(now.timestamp_subsec_nanos()).unwrap(),
        };
        let envelope = EventEnvelope {
            event_id: Uuid::now_v7().as_bytes().to_vec(),
            tenant_id: s.tenant_id.as_bytes().to_vec(),
            site_id: s.site_id.as_bytes().to_vec(),
            source_actor_id: self.sensor.as_bytes().to_vec(),
            robot_id: observed.robot_id.clone(),
            robot_boot_id: self.boot.as_bytes().to_vec(),
            source_sequence: Some(observed.sample_time.as_ref().unwrap().tick),
            observed_at: Some(timestamp),
            recorded_at: Some(timestamp),
            hlc: Some(HybridLogicalClock {
                physical_time_ms: now.timestamp_millis(),
                node_id: self.sensor.as_bytes().to_vec(),
                ..Default::default()
            }),
            event_type: "engram.swarm.robot.observed".into(),
            schema_version: if observed.schema_version == "engram.swarm-demo/observation.v3" {
                "swarm-robot-observation-v3"
            } else if observed.schema_version == "engram.swarm-demo/observation.v2" {
                "swarm-robot-observation-v2"
            } else {
                "swarm-robot-observation-v1"
            }
            .into(),
            payload: Some(Any {
                type_url: "type.googleapis.com/engram.demo.v1.RobotObservation".into(),
                value: observed.encode_to_vec(),
            }),
            trace_id: Uuid::now_v7().as_bytes().to_vec(),
            privacy_class: PrivacyClass::SiteInternal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..Default::default()
        };
        let admission = SchemaAdmission::new(registry).unwrap();
        let validated = admission.validate(envelope).unwrap();
        let key = SigningKey::from_bytes(&[3; 32]);
        let validity = KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap();
        signature::sign(&validated, &SigningKeyRecord::new(&key, validity))
            .unwrap()
            .wire()
            .to_vec()
    }
}
