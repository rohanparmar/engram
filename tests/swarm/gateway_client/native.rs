//! Actual native gateway process, provisioned by the bounded Python test runner.

use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use engram_inspector_api::swarm::gateway::{
    GatewayBinding, GatewayClient, GatewayCredentials, GatewayError, NativeGatewayClockSource,
};
use engram_inspector_api::swarm::mission::GatewayClockSource;
use prost::Message;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn fixture() -> Option<(GatewayCredentials, uuid::Uuid)> {
    let Some(path) = std::env::var_os("ENGRAM_SWARM_GATEWAY_CLIENT_FIXTURE") else {
        eprintln!(
            "NOT_RUN: actual native gateway client fixture is not configured; run tests/swarm/gateway_client/run.py"
        );
        return None;
    };
    let value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let raw = value["secret_hex"].as_str().unwrap();
    let mut secret = [0_u8; 32];
    for (index, byte) in secret.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&raw[index * 2..index * 2 + 2], 16).unwrap();
    }
    let credentials = GatewayCredentials {
        socket_path: PathBuf::from(value["socket_path"].as_str().unwrap()),
        credential_name: "driver".into(),
        secret,
        peer_uid: value["peer_uid"].as_u64().unwrap().try_into().unwrap(),
    };
    Some((
        credentials,
        uuid::Uuid::parse_str(value["robot_id"].as_str().unwrap()).unwrap(),
    ))
}

fn check_public_observations(
    observations: &[demo::RobotObservation],
    binding: &GatewayBinding,
    robot: uuid::Uuid,
    directory: &Path,
) {
    assert_eq!(observations.len(), 4);
    let names: Vec<_> = observations
        .iter()
        .map(|o| o.sensor_name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "C1.odometry",
            "C1.proximity.front-left",
            "C1.proximity.front",
            "C1.proximity.front-right",
        ]
    );
    let time = observations[0].sample_time.as_ref().unwrap();
    assert_eq!(time.run_id, binding.scope.run_id);
    assert_eq!(
        (time.epoch, time.dt_numerator, time.dt_denominator),
        (1, 1, 500)
    );
    for observation in observations {
        assert_eq!(observation.scope.as_ref(), Some(&binding.scope));
        assert_eq!(observation.robot_id, robot.as_bytes());
        assert_eq!(observation.sample_time.as_ref(), Some(time));
        assert_eq!(observation.evidence_class, "SIMULATED");
        assert!(observation.available);
        assert!(
            observation.execution_id.is_empty(),
            "ambient reading has no execution"
        );
        assert_eq!(observation.valid_for_ticks, 50);
        assert_eq!(observation.source_profile_sha256.len(), 32);
        let mut preimage = observation.clone();
        preimage.evidence_sha256.clear();
        let encoded = preimage.encode_to_vec();
        let digest = Sha256::digest(&encoded);
        assert_eq!(observation.evidence_sha256, digest.as_slice());
        let path = directory.join("evidence").join(format!("{digest:x}.pb"));
        assert_eq!(std::fs::read(path).unwrap(), encoded);
    }
    // Retain exactly the public values returned at this seam, including their
    // native observation IDs and evidence hashes, for independent inspection.
    std::fs::write(
        directory.join("sample-observations.pb"),
        demo::GatewayObservations {
            observations: observations.to_vec(),
        }
        .encode_to_vec(),
    )
    .unwrap();
}

#[tokio::test]
async fn connects_to_the_authenticated_native_host() {
    let Some((credentials, robot)) = fixture() else {
        return;
    };
    let result = GatewayClient::connect(&credentials).await;
    assert!(
        result.is_ok(),
        "native authenticated handshake must succeed"
    );
    let (mut client, hello) = result.unwrap();
    assert_eq!(hello.adapter_id, "engram-sim/mujoco-swarm-v1");
    assert!(hello.initialized);
    assert_eq!(hello.configuration_sha256.len(), 32);
    assert_eq!(client.boot_id().len(), 16);
    assert!(matches!(
        client
            .request(Payload::Hello(demo::GatewayHello::default()))
            .await,
        Err(GatewayError::InvalidArgument)
    ));
    let reply = client
        .request(Payload::Observe(demo::GatewayObserve {
            robot_ids: vec![robot.as_bytes().to_vec()],
        }))
        .await
        .unwrap();
    let Some(Reply::Observations(observations)) = reply.result else {
        panic!("native observations required");
    };
    assert!(!observations.observations.is_empty());
    assert!(observations
        .observations
        .iter()
        .all(|o| o.robot_id == robot.as_bytes()));
}

#[tokio::test]
async fn wrong_secret_or_kernel_peer_identity_cannot_authenticate() {
    let Some((mut credentials, _)) = fixture() else {
        return;
    };
    credentials.peer_uid += 1;
    assert!(matches!(
        GatewayClient::connect(&credentials).await,
        Err(GatewayError::Authentication)
    ));
    credentials.peer_uid -= 1;
    credentials.secret[0] ^= 1;
    assert!(GatewayClient::connect(&credentials).await.is_err());
}

#[tokio::test]
async fn hostile_socket_replies_cannot_create_an_authenticated_connection() {
    let Some((mut credentials, _)) = fixture() else {
        return;
    };
    let path = std::env::var_os("ENGRAM_SWARM_GATEWAY_CLIENT_FIXTURE").unwrap();
    let value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = value["adversaries"].as_object().unwrap();
    assert_eq!(cases.len(), 9);
    for (name, path) in cases {
        credentials.socket_path = PathBuf::from(path.as_str().unwrap());
        assert!(
            GatewayClient::connect(&credentials).await.is_err(),
            "hostile {name} accepted"
        );
    }
}

#[tokio::test]
async fn cancelling_an_inflight_request_prevents_writing_a_second_request() {
    let Some((mut credentials, robot)) = fixture() else {
        return;
    };
    let path = std::env::var_os("ENGRAM_SWARM_GATEWAY_CLIENT_FIXTURE").unwrap();
    let value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    credentials.socket_path = PathBuf::from(value["cancellation_socket"].as_str().unwrap());
    let (mut client, _) = GatewayClient::connect(&credentials).await.unwrap();
    let observe = || {
        Payload::Observe(demo::GatewayObserve {
            robot_ids: vec![robot.as_bytes().to_vec()],
        })
    };
    assert!(tokio::time::timeout(
        std::time::Duration::from_millis(100),
        client.request(observe())
    )
    .await
    .is_err());
    let requests = PathBuf::from(path).with_file_name("cancellation-requests.json");
    let received: Value = serde_json::from_slice(&std::fs::read(&requests).unwrap()).unwrap();
    assert_eq!(received["requests"], 1);
    assert!(matches!(
        tokio::time::timeout(
            std::time::Duration::from_millis(30),
            client.request(observe())
        )
        .await,
        Ok(Err(GatewayError::Unavailable))
    ));
    drop(client);
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    let received: Value = serde_json::from_slice(&std::fs::read(requests).unwrap()).unwrap();
    assert_eq!(received["requests"], 1);
}

#[tokio::test]
async fn native_status_binds_session_to_the_current_initialized_world() {
    let Some((credentials, robot)) = fixture() else {
        return;
    };
    let path = std::env::var_os("ENGRAM_SWARM_GATEWAY_CLIENT_FIXTURE").unwrap();
    let value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let (mut client, _hello) = GatewayClient::connect(&credentials).await.unwrap();
    let id = |name: &str| {
        uuid::Uuid::parse_str(value["scope"][name].as_str().unwrap())
            .unwrap()
            .as_bytes()
            .to_vec()
    };
    let mut binding = GatewayBinding {
        boot_id: uuid::Uuid::from_slice(client.boot_id()).unwrap(),
        scope: demo::Scope {
            tenant_id: id("tenant_id"),
            site_id: id("site_id"),
            mission_id: id("mission_id"),
            run_id: id("run_id"),
            purpose: value["purpose"].as_str().unwrap().into(),
        },
        run_epoch: 1,
        configuration_sha256: [0; 32],
        dt_numerator: 1,
        dt_denominator: 500,
    };
    let raw = value["configuration_hex"].as_str().unwrap();
    for (index, byte) in binding.configuration_sha256.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&raw[index * 2..index * 2 + 2], 16).unwrap();
    }
    assert!(client.sample_session(&binding, robot).await.is_ok());
    let (_session, observations) = client.sample_observations(&binding, robot).await.unwrap();
    let directory = Path::new(&path).parent().unwrap();
    check_public_observations(&observations, &binding, robot, directory);
    binding.configuration_sha256[0] ^= 1;
    assert!(matches!(
        client.sample_observations(&binding, robot).await,
        Err(GatewayError::ScopeDenied)
    ));
    binding.configuration_sha256[0] ^= 1;
    binding.run_epoch += 1;
    assert!(matches!(
        client.sample_observations(&binding, robot).await,
        Err(GatewayError::ScopeDenied)
    ));
    binding.run_epoch -= 1;
    binding.scope.run_id[0] ^= 1;
    assert!(matches!(
        client.sample_observations(&binding, robot).await,
        Err(GatewayError::ScopeDenied)
    ));
    binding.scope.run_id[0] ^= 1;
    binding.dt_denominator += 1;
    assert!(matches!(
        client.sample_observations(&binding, robot).await,
        Err(GatewayError::ScopeDenied)
    ));
    binding.dt_denominator -= 1;
    let boot = binding.boot_id;
    binding.boot_id = uuid::Uuid::now_v7();
    assert!(matches!(
        client.sample_observations(&binding, robot).await,
        Err(GatewayError::ScopeDenied)
    ));
    binding.boot_id = boot;
    assert!(client.sample_session(&binding, robot).await.is_ok());

    let mut missing = GatewayCredentials {
        socket_path: PathBuf::from(value["missing_status_socket"].as_str().unwrap()),
        credential_name: credentials.credential_name.clone(),
        secret: credentials.secret,
        peer_uid: credentials.peer_uid,
    };
    let (mut without_status, _) = GatewayClient::connect(&missing).await.unwrap();
    binding.boot_id = uuid::Uuid::from_slice(without_status.boot_id()).unwrap();
    assert!(matches!(
        without_status.sample_observations(&binding, robot).await,
        Err(GatewayError::Unavailable)
    ));

    missing.socket_path = PathBuf::from(value["uninitialized_socket"].as_str().unwrap());
    let raw = value["uninitialized_secret_hex"].as_str().unwrap();
    for (index, byte) in missing.secret.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&raw[index * 2..index * 2 + 2], 16).unwrap();
    }
    let (mut empty, hello) = GatewayClient::connect(&missing).await.unwrap();
    assert!(!hello.initialized);
    binding.boot_id = uuid::Uuid::from_slice(empty.boot_id()).unwrap();
    assert!(matches!(
        empty.sample_observations(&binding, robot).await,
        Err(GatewayError::Unavailable)
    ));

    binding.boot_id = boot;
    let source = NativeGatewayClockSource::new(credentials, binding, robot);
    for _ in 0..2 {
        let started = std::time::Instant::now();
        let sample = source.sample().await.unwrap();
        assert!(sample.sampled_at >= started);
        assert!(sample.sampled_at <= std::time::Instant::now());
    }
}
