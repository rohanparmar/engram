//! Separate-process recovery with the existing guarded private test input.

#[path = "../bootstrap/cold_process.rs"]
mod child;

use std::path::Path;
use std::time::{Duration, Instant};

use engram_core::{demo, signature::KeyValidity};
use engram_hub::mission::{AuthenticatedActor, MissionStore, OwnerConfiguration};
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeOdometryCollector, OdometrySource},
    gateway::{GatewayBinding, GatewayCredentials},
};
use prost::Message as _;
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

pub fn recover(evidence: &Path, value: &Value) {
    let executable = std::env::current_exe().unwrap();
    let arguments = [
        "--exact",
        "cold::collector_process",
        "--ignored",
        "--nocapture",
    ];
    let started = Instant::now();
    let output = child::run(
        &child::directory(),
        &serde_json::to_vec(value).unwrap(),
        std::process::Command::new(&executable).args(arguments),
        Duration::from_secs(10),
    )
    .unwrap();
    std::fs::write(evidence.join("cold.stdout"), &output.stdout).unwrap();
    std::fs::write(evidence.join("cold.stderr"), &output.stderr).unwrap();
    std::fs::write(evidence.join("cold-receipt.json"), serde_json::to_vec_pretty(&json!({
        "executable":executable, "argv":arguments, "exit_code":output.status.code(), "elapsed_seconds":started.elapsed().as_secs_f64(),
        "stdout_sha256":format!("{:x}", Sha256::digest(&output.stdout)), "stderr_sha256":format!("{:x}", Sha256::digest(&output.stderr)),
        "private_input":"guarded owned file, removed and child reaped on success/failure/10s deadline"
    })).unwrap()).unwrap();
    assert!(
        output.status.success(),
        "cold collector failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("cold collector recovered original observation"));
}

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

#[tokio::test]
#[ignore = "invoked only by the explicit bounded parent-process recovery fixture"]
async fn collector_process() {
    let path = std::env::var("ENGRAM_BOOTSTRAP_PRIVATE_INPUT").unwrap();
    let value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let id = |name: &str| Uuid::parse_str(value[name].as_str().unwrap()).unwrap();
    let config =
        demo::GatewayInitialize::decode(unhex(value["configuration"].as_str().unwrap()).as_slice())
            .unwrap();
    let scope = config.scope.as_ref().unwrap();
    let tenant = Uuid::from_slice(&scope.tenant_id).unwrap();
    let site = Uuid::from_slice(&scope.site_id).unwrap();
    let directory = Path::new(value["directory"].as_str().unwrap());
    let native: Value = serde_json::from_slice(
        &std::fs::read(directory.join("native-client.private.json")).unwrap(),
    )
    .unwrap();
    let policy = engram_core::source_admission::SourceAdmissionPolicySnapshot::compile(
        unhex(value["source_policy"].as_str().unwrap()).into_boxed_slice(),
    )
    .unwrap();
    let mut registry = vec![
        engram_hub::mission::mission_schema_registration(),
        engram_core::event::action_outcome_schema_registration(),
    ];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    let validity = KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap();
    let mut owner = MissionStore::open_local_candidate(
        &std::env::var("ENGRAM_SWARM_TEST_URL").unwrap(),
        OwnerConfiguration {
            tenant_id: tenant,
            site_id: site,
            purpose: scope.purpose.clone(),
            source_actor_id: id("source"),
            operator_actor_id: id("operator"),
        },
        &registry,
        policy,
        ed25519_dalek::SigningKey::from_bytes(&[1; 32]),
        validity,
    )
    .await
    .unwrap();
    let mut collector = NativeOdometryCollector::open(
        GatewayBinding {
            boot_id: id("boot"),
            scope: scope.clone(),
            run_epoch: config.run_epoch,
            configuration_sha256: Sha256::digest(config.encode_to_vec()).into(),
            dt_numerator: 1,
            dt_denominator: 500,
        },
        GatewayCredentials {
            socket_path: directory.join("gateway.sock"),
            credential_name: "driver".into(),
            secret: unhex(native["keys"]["driver"].as_str().unwrap())
                .try_into()
                .unwrap(),
            peer_uid: native["peer_uid"].as_u64().unwrap().try_into().unwrap(),
        },
        vec![OdometrySource {
            robot_id: id("robot"),
            sensor_name: "C1.odometry".into(),
            actor: AuthenticatedActor::from_authenticated_session(
                tenant,
                site,
                scope.purpose.clone(),
                id("sensor"),
                demo::ProcessRole::Driver,
                1,
            )
            .unwrap(),
            source: DriverReportSource {
                actor_id: id("sensor"),
                signing_key: ed25519_dalek::SigningKey::from_bytes(&[3; 32]),
                key_validity: validity,
            },
        }],
        &directory.join("odometry"),
    )
    .unwrap();
    let window = collector
        .poll(&mut owner, id("robot"), id("execution"), directory)
        .await
        .unwrap();
    assert!(window.observation_ids.contains(&id("required_observation")));
    println!(
        "cold collector recovered original observation {}",
        id("required_observation")
    );
}
