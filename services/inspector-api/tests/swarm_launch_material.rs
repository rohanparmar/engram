//! Trusted launcher input, independent of any model or operative policy.
use engram_inspector_api::swarm::launch::PreparedRun;
use prost::Message;
use serde_json::{json, Value};
use uuid::Uuid;

fn identity() -> Value {
    let signer = |seed: u8| json!({"actor_id": Uuid::now_v7(), "seed": vec![seed; 32]});
    let robots = ["C1", "C2", "C3", "A1", "L1", "I1", "S1"].iter().enumerate().map(|(i,name)| {
        json!({"name":name,"robot_id":Uuid::now_v7(),"worker_actor_id":Uuid::now_v7(),"sensor":signer(u8::try_from(i+4).unwrap())})
    }).collect::<Vec<_>>();
    json!({
        "schema_version": "engram.swarm-demo/private-run.v1",
        "tenant_id": Uuid::now_v7(), "site_id": Uuid::now_v7(),
        "mission_id": Uuid::now_v7(), "run_id": Uuid::now_v7(),
        "purpose": "swarm-g1-launch-qualification",
        "operator_actor_id": Uuid::now_v7(), "supervisor_actor_id": Uuid::now_v7(),
        "source": signer(1), "driver": signer(2), "verifier": signer(3),
        "procedure_id": Uuid::now_v7(), "authority_grant_id": Uuid::now_v7(),
        "not_before": chrono::Utc::now().timestamp() - 60,
        "not_after": chrono::Utc::now().timestamp() + 3600,
        "robots": robots
    })
}

#[test]
fn retained_private_identity_prepares_identical_authored_native_bytes_without_a_boot() {
    let input = identity();
    let first = PreparedRun::decode(&serde_json::to_vec(&input).unwrap()).unwrap();
    let retry = PreparedRun::decode(&serde_json::to_vec(&input).unwrap()).unwrap();
    let native = first.native_initialize();
    assert_eq!(
        native.encode_to_vec(),
        retry.native_initialize().encode_to_vec()
    );
    assert_eq!(native.robots.len(), 7);
    assert_eq!(native.skills.len(), 1);
    let skill = native.skills[0].binding.as_ref().unwrap();
    assert_eq!(skill.max_duration_ticks, 5000);
    assert_eq!(
        skill.target_pose.as_ref().unwrap().x_m.to_bits(),
        1.0_f64.to_bits()
    );
    assert_eq!(
        skill.target_pose.as_ref().unwrap().y_m.to_bits(),
        (-2.0_f64).to_bits()
    );
    assert_eq!(
        native.scope.as_ref().unwrap().run_id,
        Uuid::parse_str(input["run_id"].as_str().unwrap())
            .unwrap()
            .as_bytes()
    );
}

#[test]
fn malformed_duplicate_and_changed_identity_inputs_refuse_before_native_start() {
    let input = identity();
    for field in ["tenant_id", "source", "robots", "not_after"] {
        let mut changed = input.clone();
        changed.as_object_mut().unwrap().remove(field);
        assert!(PreparedRun::decode(&serde_json::to_vec(&changed).unwrap()).is_err());
    }
    let mut changed = input.clone();
    changed["robots"][1]["robot_id"] = changed["robots"][0]["robot_id"].clone();
    assert!(PreparedRun::decode(&serde_json::to_vec(&changed).unwrap()).is_err());
    changed = input.clone();
    changed["not_after"] = changed["not_before"].clone();
    assert!(PreparedRun::decode(&serde_json::to_vec(&changed).unwrap()).is_err());
    changed = input.clone();
    changed["boot_id"] = json!(Uuid::now_v7());
    assert!(PreparedRun::decode(&serde_json::to_vec(&changed).unwrap()).is_err());
    let raw = serde_json::to_string(&input).unwrap();
    let duplicate = raw.replacen('{', "{\"schema_version\":\"duplicate\",", 1);
    assert!(PreparedRun::decode(duplicate.as_bytes()).is_err());
}

#[test]
fn explicit_construction_variant_binds_its_native_tuple_without_changing_default() {
    let mut input = identity();
    let original = PreparedRun::decode(&serde_json::to_vec(&input).unwrap()).unwrap();
    input["native_variant"] = json!("construction-v1");
    let construction = PreparedRun::decode(&serde_json::to_vec(&input).unwrap()).unwrap();
    let native = construction.native_initialize();
    assert_ne!(
        native.source_profile_sha256,
        original.native_initialize().source_profile_sha256
    );
    assert_ne!(
        native.model_sha256,
        original.native_initialize().model_sha256
    );
    assert_ne!(
        native.scene_sha256,
        original.native_initialize().scene_sha256
    );
    assert_eq!(
        native.static_scene_sha256,
        original.native_initialize().static_scene_sha256
    );
    assert_eq!(native.max_lease_duration_ns, 10_000_000_000);
    assert_eq!(
        native.skills[0]
            .binding
            .as_ref()
            .unwrap()
            .max_duration_ticks,
        5000
    );
    let retry = PreparedRun::decode(&serde_json::to_vec(&input).unwrap()).unwrap();
    assert_eq!(
        native.encode_to_vec(),
        retry.native_initialize().encode_to_vec()
    );
    input["native_variant"] = json!("unregistered");
    assert!(PreparedRun::decode(&serde_json::to_vec(&input).unwrap()).is_err());
}
