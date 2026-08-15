use engram_core::proto::{
    ArtifactVersion, CapabilityStatus, CoordinateFrameDefinition, EffectorCapability,
    NetworkCapability, PrivacyClass, RobotManifest, SafetyProfile, SensorCapability,
    SkillCapability,
};
use engram_core::robot_manifest::{
    CompatibilityKind, ManifestDomain, ManifestError, ValidatedRobotManifest,
};
use prost_types::{Struct, Timestamp};

fn uuid_v7(suffix: u8) -> Vec<u8> {
    let mut value = [0_u8; 16];
    value[..6].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
    value[6] = 0x70;
    value[8] = 0x80;
    value[15] = suffix;
    value.to_vec()
}

fn manifest(version: &str) -> RobotManifest {
    RobotManifest {
        robot_id: uuid_v7(1),
        manifest_version: version.to_owned(),
        embodiment_family: "mobile-manipulator".to_owned(),
        software_versions: vec![ArtifactVersion {
            name: "adapter".to_owned(),
            version: "1.2.3".to_owned(),
            content_hash: vec![1; 32],
        }],
        sensor_capabilities: vec![SensorCapability {
            capability_id: "front-camera".to_owned(),
            modality: "rgb".to_owned(),
            coordinate_frames: vec!["base".to_owned()],
            limits: Some(Struct::default()),
            maximum_privacy_class: PrivacyClass::SiteInternal as i32,
            status: CapabilityStatus::Available as i32,
        }],
        effector_capabilities: vec![EffectorCapability {
            capability_id: "arm".to_owned(),
            effector_type: "manipulator".to_owned(),
            coordinate_frames: vec!["base".to_owned()],
            limits: Some(Struct::default()),
            protected_effect_classes: vec!["contact".to_owned()],
            status: CapabilityStatus::Available as i32,
        }],
        skills: vec![SkillCapability {
            skill_name: "pick".to_owned(),
            versions: vec!["1.0.0".to_owned()],
            procedure_ids: vec![],
            adapter_id: "pick-adapter".to_owned(),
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
        local_model_capabilities: vec!["object-detection".to_owned()],
        network_capabilities: Some(NetworkCapability {
            public_cloud_available: false,
            site_network_available: true,
            estimated_upstream_bytes_per_second: 1_000_000,
            estimated_downstream_bytes_per_second: 1_000_000,
            supported_transports: vec!["grpc".to_owned()],
        }),
        safety_profile: Some(SafetyProfile {
            profile_id: "site-safe".to_owned(),
            version: "1".to_owned(),
            protected_effect_classes: vec!["contact".to_owned()],
            hard_stop_conditions: vec!["estop".to_owned()],
            content_hash: vec![2; 32],
        }),
        issued_at: Some(Timestamp {
            seconds: 1_700_000_000,
            nanos: 123,
        }),
        signature: None,
        content_hash: vec![3; 32],
    }
}

#[test]
fn validates_the_bounded_manifest_schema() {
    let validated =
        ValidatedRobotManifest::try_from_proto(manifest("1")).expect("valid manifest must pass");

    assert_eq!(validated.identity().manifest_version(), "1");
    assert_eq!(validated.capabilities().sensor_count(), 1);
    assert_eq!(validated.capabilities().effector_count(), 1);
    assert_eq!(validated.capabilities().skill_count(), 1);
    assert_eq!(validated.capabilities().frame_count(), 1);
}

#[test]
fn rejects_duplicate_capability_identity() {
    let mut candidate = manifest("1");
    candidate
        .sensor_capabilities
        .push(candidate.sensor_capabilities[0].clone());

    assert!(ValidatedRobotManifest::try_from_proto(candidate).is_err());
}

#[test]
fn reports_restrictive_changes_and_cache_invalidation() {
    let current = ValidatedRobotManifest::try_from_proto(manifest("1")).unwrap();
    let mut next = manifest("2");
    next.skills.clear();
    let next = ValidatedRobotManifest::try_from_proto(next).unwrap();

    let diff = current.diff(&next).unwrap();

    assert_eq!(diff.kind(), CompatibilityKind::Restrictive);
    assert!(diff.changed_domains().contains(&ManifestDomain::Skills));
    assert!(diff.invalidates_bindings());
    assert!(diff.invalidates_compiled_memory());
    assert!(diff.requires_immediate_activation());
}

#[test]
fn status_reduction_is_restrictive_but_opaque_limit_change_is_indeterminate() {
    let current = ValidatedRobotManifest::try_from_proto(manifest("1")).unwrap();
    let mut reduced = manifest("2");
    reduced.sensor_capabilities[0].status = CapabilityStatus::Revoked as i32;
    let reduced = ValidatedRobotManifest::try_from_proto(reduced).unwrap();
    assert_eq!(
        current.diff(&reduced).unwrap().kind(),
        CompatibilityKind::Restrictive
    );

    let mut opaque = manifest("2");
    opaque.sensor_capabilities[0].modality = "depth".to_owned();
    let opaque = ValidatedRobotManifest::try_from_proto(opaque).unwrap();
    assert_eq!(
        current.diff(&opaque).unwrap().kind(),
        CompatibilityKind::Indeterminate
    );
    let opaque = current.diff(&opaque).unwrap();
    assert!(opaque.requires_immediate_activation());
    assert!(opaque.may_require_operator_approval());
}

#[test]
fn rejects_unknown_and_cyclic_frames() {
    let mut unknown = manifest("1");
    unknown.sensor_capabilities[0].coordinate_frames = vec!["missing".to_owned()];
    assert!(ValidatedRobotManifest::try_from_proto(unknown).is_err());

    let mut cyclic = manifest("1");
    cyclic.coordinate_frames[0].parent_frame_id = "base".to_owned();
    cyclic.coordinate_frames[0].transform_from_parent = Some(engram_core::proto::SpatialPose {
        coordinate_frame: "base".to_owned(),
        position_x_m: 0.0,
        position_y_m: 0.0,
        position_z_m: 0.0,
        orientation_x: 0.0,
        orientation_y: 0.0,
        orientation_z: 0.0,
        orientation_w: 1.0,
        covariance: vec![],
        transform_version: "1".to_owned(),
    });
    cyclic.coordinate_frames[0].transform_evidence_id = vec![7];
    assert!(ValidatedRobotManifest::try_from_proto(cyclic).is_err());
}

#[test]
fn rejects_non_uuid_v7_procedure_references_without_mislabeling_the_robot() {
    let mut candidate = manifest("1");
    candidate.skills[0].procedure_ids = vec![vec![0; 16]];

    assert_eq!(
        ValidatedRobotManifest::try_from_proto(candidate).err(),
        Some(ManifestError::InvalidReferencedId)
    );
}
