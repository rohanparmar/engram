//! Real `PostgreSQL` and independent-process acceptance for the first mission slice.
use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ed25519_dalek::SigningKey;
use engram_core::demo::{self, ProcessRole};
use engram_core::event::DEFAULT_PAYLOAD_RESOURCE_LIMITS;
use engram_core::signature::KeyValidity;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::mission::{
    mission_schema_registration, AuthenticatedActor, MissionStore, OwnerConfiguration,
};
use engram_mission::{MissionDefinition, MissionError, Scope, TaskDefinition};
use prost::Message;
use serde_json::{json, Value};
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

#[test]
fn registered_history_requires_bounded_known_only_payload() {
    let registration = mission_schema_registration();
    assert_eq!(registration.event_type, "engram.swarm.mission.changed");
    assert!((registration.validator)(&[], DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
    assert!(
        (registration.validator)(&vec![0; 1_048_577], DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err()
    );
    for payload in [
        include_bytes!("../../../services/hub/fixtures/swarm/contracts/goldens/mission-created.pb")
            .as_slice(),
        include_bytes!("../../../services/hub/fixtures/swarm/contracts/goldens/task-assigned.pb")
            .as_slice(),
        include_bytes!(
            "../../../services/hub/fixtures/swarm/contracts/goldens/supervisor-replaced.pb"
        )
        .as_slice(),
    ] {
        (registration.validator)(payload, DEFAULT_PAYLOAD_RESOURCE_LIMITS).unwrap();
        let mut unknown = payload.to_vec();
        unknown.extend([0xf8, 0x07, 1]);
        assert!((registration.validator)(&unknown, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
        let mut duplicate = payload.to_vec();
        duplicate.extend([0x50, 1]);
        assert!((registration.validator)(&duplicate, DEFAULT_PAYLOAD_RESOURCE_LIMITS).is_err());
        let mut bounded = DEFAULT_PAYLOAD_RESOURCE_LIMITS;
        bounded.max_collection_items = 0;
        assert!((registration.validator)(payload, bounded).is_err());
    }
}

struct Fixture {
    definition: MissionDefinition,
    source: Uuid,
    replacement: Uuid,
}
impl Fixture {
    fn new() -> Self {
        Self {
            definition: MissionDefinition {
                scope: Scope {
                    tenant_id: Uuid::now_v7(),
                    site_id: Uuid::now_v7(),
                    mission_id: Uuid::now_v7(),
                    run_id: Uuid::now_v7(),
                    purpose: "swarm-test".into(),
                },
                goal_sha256: [1; 32],
                design_sha256: [2; 32],
                scene_sha256: [3; 32],
                profile_sha256: [4; 32],
                operator_actor_id: Uuid::now_v7(),
                supervisor_actor_id: Uuid::now_v7(),
                tasks: vec![
                    TaskDefinition {
                        task_name: "first".into(),
                        resources: vec!["pad.shared".into()],
                    },
                    TaskDefinition {
                        task_name: "second".into(),
                        resources: vec!["pad.shared".into(), "pad.free".into()],
                    },
                    TaskDefinition {
                        task_name: "third".into(),
                        resources: vec!["pad.third".into()],
                    },
                ],
                robot_ids: vec![Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7()],
            },
            source: Uuid::now_v7(),
            replacement: Uuid::now_v7(),
        }
    }
    fn configuration(&self) -> OwnerConfiguration {
        let s = &self.definition.scope;
        OwnerConfiguration {
            tenant_id: s.tenant_id,
            site_id: s.site_id,
            purpose: s.purpose.clone(),
            source_actor_id: self.source,
            operator_actor_id: self.definition.operator_actor_id,
        }
    }
    fn actor(&self, role: ProcessRole, generation: u64) -> AuthenticatedActor {
        let s = &self.definition.scope;
        let actor = if role == ProcessRole::Operator {
            self.definition.operator_actor_id
        } else if generation == 1 {
            self.definition.supervisor_actor_id
        } else {
            self.replacement
        };
        AuthenticatedActor::from_authenticated_session(
            s.tenant_id,
            s.site_id,
            s.purpose.clone(),
            actor,
            role,
            generation,
        )
        .unwrap()
    }
    fn policy(&self, allowed: bool) -> SourceAdmissionPolicySnapshot {
        let key = SigningKey::from_bytes(&[0x5a; 32]);
        let hex = |bytes: &[u8]| {
            bytes.iter().fold(
                String::with_capacity(bytes.len() * 2),
                |mut output, byte| {
                    write!(output, "{byte:02x}").unwrap();
                    output
                },
            )
        };
        let s = &self.definition.scope;
        let bytes=serde_json::to_vec(&json!({
            "profile":"engram.event-source-admission/draft-m1-002-v1","status":"draft-candidate-not-approved","policy_epoch":1,
            "integrity_profile":"engram.event-integrity/draft-m1-002-v1","integrity_profile_sha256":"b69f10334dea3e9535108e45cce48ba57d35a1e9a0588039f05eb6ec374e066d",
            "effective_at":{"seconds":1_700_000_000,"nanos":0},
            "sources":[{"tenant_id":hex(s.tenant_id.as_bytes()),"site_id":hex(s.site_id.as_bytes()),"source_actor_id":hex(self.source.as_bytes()),
            "allowed_event_types":[if allowed {"engram.swarm.mission.changed"} else {"engram.swarm.mission.not-allowed"}],
            "keys":[{"public_key":hex(&key.verifying_key().to_bytes()),"not_before":{"seconds":1_700_000_000,"nanos":0},"not_after":{"seconds":2_100_000_000,"nanos":0},"lifecycle":"ACTIVE"}]}]
        })).unwrap();
        SourceAdmissionPolicySnapshot::compile(bytes.into_boxed_slice()).unwrap()
    }
    async fn open<'a>(
        &self,
        url: &str,
        registry: &'a [engram_core::event::EventSchemaRegistration<'a>],
    ) -> MissionStore<'a> {
        MissionStore::open_local_candidate(
            url,
            self.configuration(),
            registry,
            self.policy(true),
            SigningKey::from_bytes(&[0x5a; 32]),
            KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap(),
        )
        .await
        .unwrap()
    }
    fn intent(&self, task: &str, robot: Uuid, key: &str) -> demo::WorkerIntent {
        demo::WorkerIntent {
            schema_version: "engram.swarm-demo/intent.v1".into(),
            mission_id: self.definition.scope.mission_id.as_bytes().to_vec(),
            idempotency_key: key.into(),
            expected_revisions: vec![
                demo::AggregateRevision {
                    aggregate: format!("task.{task}"),
                    revision: 1,
                },
                demo::AggregateRevision {
                    aggregate: format!("robot.{robot}"),
                    revision: 1,
                },
            ],
            operation: Some(demo::worker_intent::Operation::Assignment(
                demo::AssignmentIntent {
                    task_name: task.into(),
                    robot_id: robot.as_bytes().to_vec(),
                },
            )),
        }
    }
    fn json(&self) -> Value {
        let s = &self.definition.scope;
        json!({"tenant":s.tenant_id.to_string(),"site":s.site_id.to_string(),"mission":s.mission_id.to_string(),"run":s.run_id.to_string(),
            "operator":self.definition.operator_actor_id.to_string(),"supervisor":self.definition.supervisor_actor_id.to_string(),"source":self.source.to_string(),"replacement":self.replacement.to_string(),
            "robots":self.definition.robot_ids.iter().map(Uuid::to_string).collect::<Vec<_>>()})
    }
    fn from_json(v: &Value) -> Self {
        let mut f = Self::new();
        let id = |key: &str| Uuid::parse_str(v[key].as_str().unwrap()).unwrap();
        f.definition.scope.tenant_id = id("tenant");
        f.definition.scope.site_id = id("site");
        f.definition.scope.mission_id = id("mission");
        f.definition.scope.run_id = id("run");
        f.definition.operator_actor_id = id("operator");
        f.definition.supervisor_actor_id = id("supervisor");
        f.source = id("source");
        f.replacement = id("replacement");
        f.definition.robot_ids = v["robots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| Uuid::parse_str(value.as_str().unwrap()).unwrap())
            .collect();
        f
    }
}
async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move {
        let _ = connection.await;
    });
    client
}
async fn setup(admin: &Client, f: &Fixture) {
    let s = &f.definition.scope;
    admin
        .execute(
            "INSERT INTO engram.tenants(tenant_id,display_name) VALUES($1,'Synthetic swarm test')",
            &[&s.tenant_id],
        )
        .await
        .unwrap();
    admin.execute("INSERT INTO engram.sites(tenant_id,site_id,display_name,purpose_scope) VALUES($1,$2,'Synthetic swarm site',ARRAY[$3])",&[&s.tenant_id,&s.site_id,&s.purpose]).await.unwrap();
    for actor in [
        f.source,
        f.definition.operator_actor_id,
        f.definition.supervisor_actor_id,
        f.replacement,
    ]
    .into_iter()
    .chain(f.definition.robot_ids.iter().copied())
    {
        let kind = if f.definition.robot_ids.contains(&actor) {
            "ROBOT"
        } else {
            "ADAPTER"
        };
        admin.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5])",&[&s.tenant_id,&s.site_id,&actor,&kind,&s.purpose]).await.unwrap();
    }
}
async fn counts(admin: &Client, f: &Fixture) -> Vec<i64> {
    let s = &f.definition.scope;
    let mut values = vec![];
    for table in [
        "events",
        "event_admission_records",
        "event_projection_outbox",
        "swarm_mission_history",
        "swarm_operations",
    ] {
        values.push(
            admin
                .query_one(
                    &format!(
                        "SELECT count(*) FROM engram.{table} WHERE tenant_id=$1 AND site_id=$2"
                    ),
                    &[&s.tenant_id, &s.site_id],
                )
                .await
                .unwrap()
                .get(0),
        );
    }
    values
}

fn spawn_process(directory: &Path, spec: &Value, name: &str) -> std::process::Child {
    let path = directory.join(format!("{name}.json"));
    std::fs::write(&path, serde_json::to_vec(spec).unwrap()).unwrap();
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "mission_process", "--nocapture"])
        .env("SWARM_PROCESS_SPEC", &path)
        .env(
            "SWARM_PROCESS_OUTPUT",
            directory.join(format!("{name}.result.json")),
        )
        .stdout(Stdio::from(
            std::fs::File::create(directory.join(format!("{name}.stdout"))).unwrap(),
        ))
        .stderr(Stdio::from(
            std::fs::File::create(directory.join(format!("{name}.stderr"))).unwrap(),
        ))
        .spawn()
        .unwrap()
}
fn process_result(directory: &Path, name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(directory.join(format!("{name}.result.json"))).unwrap())
        .unwrap()
}

async fn parallel_processes(directory: &Path, label: &str, requests: [Value; 2]) -> [Value; 2] {
    let barrier = directory.join(format!("{label}-start"));
    let mut children = vec![];
    for (index, mut request) in requests.into_iter().enumerate() {
        request["barrier"] = json!(barrier);
        request["ready"] = json!(directory.join(format!("{label}-ready-{index}")));
        children.push(spawn_process(
            directory,
            &request,
            &format!("{label}-{index}"),
        ));
    }
    let started = Instant::now();
    while !(directory.join(format!("{label}-ready-0")).exists()
        && directory.join(format!("{label}-ready-1")).exists())
    {
        assert!(started.elapsed() < Duration::from_secs(30));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    std::fs::write(&barrier, b"go").unwrap();
    for child in &mut children {
        assert!(child.wait().unwrap().success());
    }
    [
        process_result(directory, &format!("{label}-0")),
        process_result(directory, &format!("{label}-1")),
    ]
}

#[tokio::test]
#[ignore = "child process for the explicit owned PostgreSQL harness"]
async fn mission_process() {
    let spec: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("SWARM_PROCESS_SPEC").unwrap()).unwrap(),
    )
    .unwrap();
    let f = Fixture::from_json(&spec["fixture"]);
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let registry = [mission_schema_registration()];
    let mut store = f.open(&url, &registry).await;
    if let Some(barrier) = spec["barrier"].as_str() {
        std::fs::write(spec["ready"].as_str().unwrap(), b"ready").unwrap();
        let started = Instant::now();
        while !Path::new(barrier).exists() {
            assert!(started.elapsed() < Duration::from_secs(30));
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    let generation = spec["generation"].as_u64().unwrap_or(1);
    let result = if spec["operation"] == "assign" {
        let robot = Uuid::parse_str(spec["robot"].as_str().unwrap()).unwrap();
        let intent = f.intent(
            spec["task"].as_str().unwrap_or("first"),
            robot,
            spec["key"].as_str().unwrap(),
        );
        match store
            .assign(&f.actor(ProcessRole::Supervisor, generation), &intent)
            .await
        {
            Ok(receipt) => json!({"cursor":receipt.event_cursor,"wire":receipt.encode_to_vec()}),
            Err(error) => json!({"error":error.to_string()}),
        }
    } else {
        match store
            .read(
                &f.actor(ProcessRole::Operator, generation),
                f.definition.scope.mission_id,
            )
            .await
        {
            Ok(snapshot) => json!({"snapshot":format!("{snapshot:?}")}),
            Err(error) => json!({"error":error.to_string()}),
        }
    };
    std::fs::write(
        std::env::var("SWARM_PROCESS_OUTPUT").unwrap(),
        serde_json::to_vec_pretty(&result).unwrap(),
    )
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "run via tests/swarm/mission/run.py against its owned PostgreSQL instance"]
#[allow(
    clippy::too_many_lines,
    reason = "one real database lifecycle proves transaction rollback, competing processes, history and restart"
)]
async fn mission_transaction_roundtrip() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap();
    let admin = connect(&admin_url).await;
    let f = Fixture::new();
    setup(&admin, &f).await;
    let registry = [mission_schema_registration()];
    let mut store = f.open(&url, &registry).await;
    let operator = f.actor(ProcessRole::Operator, 1);
    let supervisor = f.actor(ProcessRole::Supervisor, 1);
    let mission = f.definition.scope.mission_id;
    let first = store
        .create(&operator, &f.definition, "create")
        .await
        .unwrap();
    assert_eq!(first.event_cursor, 1);
    let first_cut = store
        .checkpoint_watermark(&operator, mission, None)
        .await
        .unwrap();
    assert_eq!(first_cut.mission_sequence, 1);
    assert_eq!(first_cut.run_id, f.definition.scope.run_id);
    assert_eq!(
        store
            .checkpoint_watermark(&operator, mission, Some(&first_cut))
            .await
            .unwrap(),
        first_cut
    );
    let mut altered_cut = first_cut.clone();
    altered_cut.sha256[0] ^= 1;
    assert_eq!(
        store
            .checkpoint_watermark(&operator, mission, Some(&altered_cut))
            .await,
        Err(MissionError::StaleRevision)
    );
    for role in [ProcessRole::Supervisor, ProcessRole::Worker] {
        assert_eq!(
            store
                .checkpoint_watermark(&f.actor(role, 1), mission, None)
                .await,
            Err(MissionError::ScopeDenied)
        );
    }
    assert_eq!(
        store
            .checkpoint_watermark(&operator, Uuid::now_v7(), Some(&first_cut))
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .create(&operator, &f.definition, "create")
            .await
            .unwrap(),
        first
    );
    let mut changed = f.definition.clone();
    changed.goal_sha256 = [9; 32];
    assert_eq!(
        store.create(&operator, &changed, "create").await,
        Err(MissionError::IdempotencyConflict)
    );
    assert_eq!(counts(&admin, &f).await, vec![1; 5]);
    // One immutable goal owns one run; a second mission cannot create a
    // parallel reservation namespace for the same simulated bodies/resources.
    let mut parallel_goal = f.definition.clone();
    parallel_goal.scope.mission_id = Uuid::now_v7();
    assert_eq!(
        store
            .create(&operator, &parallel_goal, "parallel-goal")
            .await,
        Err(MissionError::Database)
    );
    assert_eq!(counts(&admin, &f).await, vec![1; 5]);
    let mut early_denied = f.intent("second", f.definition.robot_ids[2], "early-denied");
    early_denied.expected_revisions[1].revision = 2;
    assert_eq!(
        store.assign(&supervisor, &early_denied).await,
        Err(MissionError::StaleRevision)
    );
    assert_eq!(
        store.assign(&supervisor, &early_denied).await,
        Err(MissionError::StaleRevision)
    );
    let mut changed_denied = early_denied.clone();
    changed_denied.expected_revisions[1].revision = 1;
    assert_eq!(
        store.assign(&supervisor, &changed_denied).await,
        Err(MissionError::IdempotencyConflict)
    );
    let intent = f.intent("first", f.definition.robot_ids[0], "first-op");
    assert_eq!(
        store.assign(&operator, &intent).await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .assign(&f.actor(ProcessRole::Worker, 1), &intent)
            .await,
        Err(MissionError::ScopeDenied)
    );
    let wrong = AuthenticatedActor::from_authenticated_session(
        Uuid::now_v7(),
        f.definition.scope.site_id,
        "swarm-test".into(),
        f.definition.supervisor_actor_id,
        ProcessRole::Supervisor,
        1,
    )
    .unwrap();
    assert_eq!(
        store.assign(&wrong, &intent).await,
        Err(MissionError::ScopeDenied)
    );
    let stale = AuthenticatedActor::from_authenticated_session(
        f.definition.scope.tenant_id,
        f.definition.scope.site_id,
        "swarm-test".into(),
        f.definition.supervisor_actor_id,
        ProcessRole::Supervisor,
        2,
    )
    .unwrap();
    assert_eq!(
        store.assign(&stale, &intent).await,
        Err(MissionError::StaleGeneration)
    );
    assert_eq!(counts(&admin, &f).await, vec![1, 1, 1, 1, 2]);

    let directory = std::env::current_dir()
        .unwrap()
        .join(".cache/swarm-evidence/mission")
        .join(Uuid::now_v7().to_string());
    std::fs::create_dir_all(&directory).unwrap();
    let results = parallel_processes(&directory, "race", [
        json!({"fixture":f.json(),"operation":"assign","robot":f.definition.robot_ids[0].to_string(),"key":"race-0"}),
        json!({"fixture":f.json(),"operation":"assign","robot":f.definition.robot_ids[1].to_string(),"key":"race-1"}),
    ]).await;
    assert_eq!(
        results
            .iter()
            .filter(|result| result["cursor"] == 2)
            .count(),
        1
    );
    assert_eq!(
        results
            .iter()
            .filter(|result| result["error"] == "StaleRevision")
            .count(),
        1
    );
    let winner = usize::from(results[1]["cursor"] == 2);
    let retained = f.intent(
        "first",
        f.definition.robot_ids[winner],
        &format!("race-{winner}"),
    );
    let retry = store.assign(&supervisor, &retained).await.unwrap();
    assert_eq!(
        serde_json::to_value(retry.encode_to_vec()).unwrap(),
        results[winner]["wire"]
    );
    let mut different = retained.clone();
    different.expected_revisions[0].revision = 2;
    assert_eq!(
        store.assign(&supervisor, &different).await,
        Err(MissionError::IdempotencyConflict)
    );
    let before = store.read(&operator, mission).await.unwrap();
    assert_eq!(before.mission_sequence, 2);
    assert_eq!(
        store
            .checkpoint_watermark(&operator, mission, Some(&first_cut))
            .await,
        Err(MissionError::StaleRevision)
    );
    let engram_hub::mission::MissionPresentation {
        state: presented,
        events,
    } = store.read_presentation(&operator, mission).await.unwrap();
    assert_eq!(presented, before);
    assert_eq!(
        events.iter().map(|e| e.cursor).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(events[0].kind, "mission");
    assert_eq!(events[1].kind, "assignment");
    assert_eq!(events[1].subject_name, "first");
    assert_eq!(
        store.read_presentation(&operator, Uuid::now_v7()).await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .read_presentation(&f.actor(ProcessRole::Worker, 1), mission)
            .await,
        Err(MissionError::ScopeDenied)
    );
    assert_eq!(
        store
            .assign(
                &supervisor,
                &f.intent("second", f.definition.robot_ids[2], "busy")
            )
            .await,
        Err(MissionError::ResourceBusy)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    assert_eq!(counts(&admin, &f).await, vec![2, 2, 2, 2, 5]);

    // Signed but unregistered key: append returns a rejected disposition, not
    // a transport/database error, and must not commit dependent projections.
    let mut rejected = MissionStore::open_local_candidate(
        &url,
        f.configuration(),
        &registry,
        f.policy(true),
        SigningKey::from_bytes(&[0x6b; 32]),
        KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        rejected
            .assign(
                &supervisor,
                &f.intent("third", f.definition.robot_ids[2], "rejected-source")
            )
            .await,
        Err(MissionError::AdmissionDenied)
    );
    assert_eq!(counts(&admin, &f).await, vec![2, 2, 2, 2, 5]);
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    assert!(MissionStore::open_local_candidate(
        &url,
        f.configuration(),
        &registry,
        f.policy(false),
        SigningKey::from_bytes(&[0x5a; 32]),
        KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap()
    )
    .await
    .is_err());

    // Exercise actual forced RLS using the non-owner, NOBYPASSRLS login.
    let mut app = connect(&url).await;
    let s = &f.definition.scope;
    for (tenant, site, purpose) in [
        (Uuid::now_v7(), s.site_id, s.purpose.clone()),
        (s.tenant_id, Uuid::now_v7(), s.purpose.clone()),
        (s.tenant_id, s.site_id, "wrong-purpose".into()),
    ] {
        let tx = app.transaction().await.unwrap();
        tx.batch_execute("SET LOCAL ROLE engram_app").await.unwrap();
        tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose',$4,true)",&[&tenant.to_string(),&site.to_string(),&f.definition.operator_actor_id.to_string(),&purpose]).await.unwrap();
        assert_eq!(
            tx.query_one(
                "SELECT count(*) FROM engram.swarm_missions WHERE mission_id=$1",
                &[&mission]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
            0
        );
        assert_eq!(
            tx.execute(
                "UPDATE engram.swarm_missions SET mission_sequence=99 WHERE mission_id=$1",
                &[&mission]
            )
            .await
            .unwrap(),
            0
        );
        tx.rollback().await.unwrap();
    }
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);

    // Fail after admitted Event and projection changes, at retained receipt insertion.
    admin.batch_execute("CREATE FUNCTION engram.swarm_test_fail() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected transaction failure'; END $$; CREATE TRIGGER swarm_test_fail BEFORE INSERT ON engram.swarm_operations FOR EACH ROW EXECUTE FUNCTION engram.swarm_test_fail();").await.unwrap();
    let third = f.intent("third", f.definition.robot_ids[2], "third-op");
    assert_eq!(
        store.assign(&supervisor, &third).await,
        Err(MissionError::Database)
    );
    admin.batch_execute("DROP TRIGGER swarm_test_fail ON engram.swarm_operations; DROP FUNCTION engram.swarm_test_fail();").await.unwrap();
    assert_eq!(counts(&admin, &f).await, vec![2, 2, 2, 2, 5]);
    assert_eq!(store.read(&operator, mission).await.unwrap(), before);
    let same = json!({"fixture":f.json(),"operation":"assign","task":"third","robot":f.definition.robot_ids[2].to_string(),"key":"third-op"});
    let identical = parallel_processes(&directory, "same-key", [same.clone(), same]).await;
    assert_eq!(identical[0]["cursor"], 3);
    assert_eq!(identical[0], identical[1]);
    assert_eq!(counts(&admin, &f).await, vec![3, 3, 3, 3, 6]);
    // The same robot is now reserved/revised, but the original denial stays exact.
    assert_eq!(
        store.assign(&supervisor, &early_denied).await,
        Err(MissionError::StaleRevision)
    );
    let mut fresh = early_denied.clone();
    fresh.idempotency_key = "after-state-change".into();
    assert_eq!(
        store.assign(&supervisor, &fresh).await,
        Err(MissionError::ResourceBusy)
    );

    let expected = store.read(&operator, mission).await.unwrap();
    let s = &f.definition.scope;
    admin
        .execute(
            "DELETE FROM engram.swarm_resources WHERE tenant_id=$1 AND site_id=$2",
            &[&s.tenant_id, &s.site_id],
        )
        .await
        .unwrap();
    admin
        .execute(
            "DELETE FROM engram.swarm_tasks WHERE tenant_id=$1 AND site_id=$2",
            &[&s.tenant_id, &s.site_id],
        )
        .await
        .unwrap();
    admin
        .execute(
            "DELETE FROM engram.swarm_robots WHERE tenant_id=$1 AND site_id=$2",
            &[&s.tenant_id, &s.site_id],
        )
        .await
        .unwrap();
    assert_eq!(
        store.read(&operator, mission).await,
        Err(MissionError::InvalidStoredState)
    );
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), expected);
    assert_eq!(counts(&admin, &f).await, vec![3, 3, 3, 3, 7]);

    store
        .replace_supervisor(&operator, mission, f.replacement, "replace")
        .await
        .unwrap();
    assert!(matches!(
        store.assign(&supervisor, &retained).await,
        Err(MissionError::ScopeDenied)
    ));
    assert_eq!(
        store.read(&operator, mission).await,
        Err(MissionError::StaleGeneration)
    );
    assert_eq!(
        store.read_presentation(&operator, mission).await,
        Err(MissionError::StaleGeneration)
    );
    assert_eq!(
        store.checkpoint_watermark(&operator, mission, None).await,
        Err(MissionError::StaleGeneration)
    );
    assert_eq!(
        store
            .checkpoint_watermark(
                &f.actor(ProcessRole::Operator, 2),
                mission,
                Some(&first_cut)
            )
            .await,
        Err(MissionError::StaleRevision)
    );
    let current = store
        .read(&f.actor(ProcessRole::Operator, 2), mission)
        .await
        .unwrap();
    assert_eq!(
        store
            .create(&f.actor(ProcessRole::Operator, 2), &f.definition, "create")
            .await
            .unwrap(),
        first
    );
    assert_eq!(current.tasks, expected.tasks);
    assert_eq!(current.resources, expected.resources);
    assert_eq!(
        store
            .rebuild(&f.actor(ProcessRole::Operator, 2), mission)
            .await
            .unwrap(),
        current
    );
    assert_eq!(counts(&admin, &f).await, vec![4, 4, 4, 4, 8]);
    drop(store);
    let mut child = spawn_process(
        &directory,
        &json!({"fixture":f.json(),"operation":"read","generation":2}),
        "cold-before",
    );
    assert!(child.wait().unwrap().success());
    assert_eq!(
        process_result(&directory, "cold-before")["snapshot"],
        format!("{current:?}")
    );

    // The harness pins this exact isolated container; never discover or restart an ambient DB.
    let container = std::env::var("ENGRAM_SWARM_TEST_CONTAINER").unwrap();
    let owner = std::env::var("ENGRAM_SWARM_TEST_OWNER").unwrap();
    let observed = Command::new("docker")
        .args([
            "inspect",
            "--format",
            "{{index .Config.Labels \"org.engram.swarm-mission\"}}",
            &container,
        ])
        .output()
        .unwrap();
    assert!(observed.status.success());
    assert_eq!(String::from_utf8(observed.stdout).unwrap().trim(), owner);
    assert!(Command::new("docker")
        .args(["restart", "--time", "0", &container])
        .status()
        .unwrap()
        .success());
    let started = Instant::now();
    while !Command::new("docker")
        .args([
            "exec",
            &container,
            "pg_isready",
            "--host",
            "127.0.0.1",
            "--username",
            "postgres",
        ])
        .stdout(Stdio::null())
        .status()
        .unwrap()
        .success()
    {
        assert!(started.elapsed() < Duration::from_mins(1));
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let mut child = spawn_process(
        &directory,
        &json!({"fixture":f.json(),"operation":"read","generation":2}),
        "cold-after",
    );
    assert!(child.wait().unwrap().success());
    assert_eq!(
        process_result(&directory, "cold-after")["snapshot"],
        format!("{current:?}")
    );
    let admin = connect(&admin_url).await;
    assert_eq!(counts(&admin, &f).await, vec![4, 4, 4, 4, 8]);
}

#[tokio::test]
#[ignore = "run via tests/swarm/mission/run.py against its owned PostgreSQL instance"]
async fn mission_paged_history_refuses_gaps() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap();
    let mut admin = connect(&admin_url).await;
    let f = Fixture::new();
    setup(&admin, &f).await;
    let registry = [mission_schema_registration()];
    let mut store = f.open(&url, &registry).await;
    let mission = f.definition.scope.mission_id;
    store
        .create(&f.actor(ProcessRole::Operator, 1), &f.definition, "create")
        .await
        .unwrap();
    for generation in 1..70 {
        store
            .replace_supervisor(
                &f.actor(ProcessRole::Operator, generation),
                mission,
                f.replacement,
                &format!("replace-{generation}"),
            )
            .await
            .unwrap();
    }
    let operator = f.actor(ProcessRole::Operator, 70);
    let expected = store.read(&operator, mission).await.unwrap();
    assert_eq!(expected.mission_sequence, 70);
    let complete_cut = store
        .checkpoint_watermark(&operator, mission, None)
        .await
        .unwrap();
    assert_eq!(complete_cut.mission_sequence, 70);
    let engram_hub::mission::MissionPresentation {
        state: presented,
        events,
    } = store.read_presentation(&operator, mission).await.unwrap();
    assert_eq!(presented, expected);
    assert_eq!(
        events.iter().map(|e| e.cursor).collect::<Vec<_>>(),
        (39..=70).collect::<Vec<_>>()
    );
    assert!(events.iter().all(|e| e.kind == "supervisor"));
    assert_eq!(store.rebuild(&operator, mission).await.unwrap(), expected);
    assert_eq!(counts(&admin, &f).await, vec![70; 5]);

    // Corrupt only this disposable index; canonical Event/operation rows stay immutable.
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("SET LOCAL session_replication_role = replica")
        .await
        .unwrap();
    tx.execute("DELETE FROM engram.swarm_mission_history WHERE tenant_id=$1 AND site_id=$2 AND mission_id=$3 AND mission_sequence=2", &[&f.definition.scope.tenant_id,&f.definition.scope.site_id,&mission]).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        store.rebuild(&operator, mission).await,
        Err(MissionError::InvalidStoredState)
    );
    assert_eq!(store.read(&operator, mission).await.unwrap(), expected);
    // A bounded cockpit read makes no claim about older rows outside its window.
    assert_eq!(
        store
            .checkpoint_watermark(&operator, mission, Some(&complete_cut))
            .await,
        Err(MissionError::InvalidStoredState)
    );
    assert_eq!(
        store
            .read_presentation(&operator, mission)
            .await
            .unwrap()
            .events,
        events
    );
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("SET LOCAL session_replication_role = replica")
        .await
        .unwrap();
    tx.execute("DELETE FROM engram.swarm_mission_history WHERE tenant_id=$1 AND site_id=$2 AND mission_id=$3 AND mission_sequence=69", &[&f.definition.scope.tenant_id,&f.definition.scope.site_id,&mission]).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        store.read_presentation(&operator, mission).await,
        Err(MissionError::InvalidStoredState)
    );
}
