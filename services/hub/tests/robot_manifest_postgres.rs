use engram_core::proto::{
    CapabilityStatus, CoordinateFrameDefinition, NetworkCapability, PrivacyClass, RobotManifest,
    SafetyProfile, SkillCapability,
};
use engram_core::robot_manifest::ValidatedRobotManifest;
use engram_hub::append::TrustedEventScope;
use engram_hub::robots::{RegistrationApplication, RobotRegistry, RobotRegistryError};
use prost_types::{Struct, Timestamp};
use uuid::Uuid;

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn scope() -> TrustedEventScope {
    TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(ACTOR_ID),
        uuid(ROBOT_ID),
        "fixture",
    )
    .unwrap()
}

fn manifest(version: &str, hash_byte: u8) -> ValidatedRobotManifest {
    ValidatedRobotManifest::try_from_proto(RobotManifest {
        robot_id: uuid(ROBOT_ID).as_bytes().to_vec(),
        manifest_version: version.to_owned(),
        embodiment_family: "mobile-base".to_owned(),
        software_versions: vec![],
        sensor_capabilities: vec![],
        effector_capabilities: vec![],
        skills: vec![SkillCapability {
            skill_name: "navigate".to_owned(),
            versions: vec!["1".to_owned()],
            procedure_ids: vec![],
            adapter_id: "nav".to_owned(),
            certificate_id: vec![],
            status: CapabilityStatus::Available as i32,
        }],
        coordinate_frames: vec![CoordinateFrameDefinition {
            frame_id: "base".to_owned(),
            parent_frame_id: String::new(),
            transform_from_parent: None,
            transform_evidence_id: vec![],
        }],
        payload_and_reach_limits: Some(Struct::default()),
        supported_privacy_classes: vec![PrivacyClass::SiteInternal as i32],
        local_model_capabilities: vec![],
        network_capabilities: Some(NetworkCapability {
            public_cloud_available: false,
            site_network_available: true,
            estimated_upstream_bytes_per_second: 1,
            estimated_downstream_bytes_per_second: 1,
            supported_transports: vec!["grpc".to_owned()],
        }),
        safety_profile: Some(SafetyProfile {
            profile_id: "fixture".to_owned(),
            version: "1".to_owned(),
            protected_effect_classes: vec![],
            hard_stop_conditions: vec!["estop".to_owned()],
            content_hash: vec![2; 32],
        }),
        issued_at: Some(Timestamp {
            seconds: 1_700_000_000,
            nanos: 0,
        }),
        signature: None,
        content_hash: vec![hash_byte; 32],
    })
    .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn registration_is_idempotent_and_versions_activate_monotonically() {
    let database_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let registry = RobotRegistry::open_local_candidate(&database_url, scope()).unwrap();

    let first = registry.register_manifest(&manifest("1", 1)).await.unwrap();
    assert_eq!(first.application, RegistrationApplication::Inserted);
    assert_eq!(first.active.activation_generation, 1);

    let replay = registry.register_manifest(&manifest("1", 1)).await.unwrap();
    assert_eq!(replay.application, RegistrationApplication::Idempotent);
    assert_eq!(replay.active, first.active);

    assert_eq!(
        registry
            .register_manifest(&manifest("1", 9))
            .await
            .unwrap_err(),
        RobotRegistryError::VersionConflict
    );

    let second = registry.register_manifest(&manifest("2", 2)).await.unwrap();
    assert_eq!(second.application, RegistrationApplication::Inserted);
    assert_eq!(second.previous_version.as_deref(), Some("1"));
    assert_eq!(second.active.activation_generation, 2);
    assert!(second.compatibility.is_some());
    assert_eq!(
        registry.require_current(&first.active).await.unwrap_err(),
        RobotRegistryError::StaleToken
    );
    registry
        .require_current(&second.active)
        .await
        .expect("new compiler/planner token is current");
}
