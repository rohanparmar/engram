//! Constructor boundaries; these identities are explicitly synthetic fixtures.

use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::PathBuf;

use engram_core::{demo, signature::KeyValidity};
use engram_hub::mission::AuthenticatedActor;
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeOdometryCollector, OdometrySource},
    gateway::{GatewayBinding, GatewayCredentials},
};
use engram_mission::MissionError;
use uuid::Uuid;

struct Fixture {
    directory: PathBuf,
    scope: demo::Scope,
    boot: Uuid,
    robot: Uuid,
    actor: Uuid,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("engram-odometry-{}", Uuid::now_v7()));
        std::fs::create_dir(&directory).unwrap();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
        Self {
            directory,
            scope: demo::Scope {
                tenant_id: Uuid::now_v7().as_bytes().to_vec(),
                site_id: Uuid::now_v7().as_bytes().to_vec(),
                mission_id: Uuid::now_v7().as_bytes().to_vec(),
                run_id: Uuid::now_v7().as_bytes().to_vec(),
                purpose: "swarm-demo".into(),
            },
            boot: Uuid::now_v7(),
            robot: Uuid::now_v7(),
            actor: Uuid::now_v7(),
        }
    }

    fn source(&self) -> OdometrySource {
        OdometrySource {
            robot_id: self.robot,
            sensor_name: "C1.odometry".into(),
            actor: AuthenticatedActor::from_authenticated_session(
                Uuid::from_slice(&self.scope.tenant_id).unwrap(),
                Uuid::from_slice(&self.scope.site_id).unwrap(),
                self.scope.purpose.clone(),
                self.actor,
                demo::ProcessRole::Driver,
                1,
            )
            .unwrap(),
            source: DriverReportSource {
                actor_id: self.actor,
                signing_key: ed25519_dalek::SigningKey::from_bytes(&[4; 32]),
                key_validity: KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap(),
            },
        }
    }

    fn open(
        &self,
        sources: Vec<OdometrySource>,
        epoch: u64,
    ) -> Result<NativeOdometryCollector, MissionError> {
        NativeOdometryCollector::open(
            GatewayBinding {
                boot_id: self.boot,
                scope: self.scope.clone(),
                run_epoch: epoch,
                configuration_sha256: [5; 32],
                dt_numerator: 1,
                dt_denominator: 500,
            },
            GatewayCredentials {
                socket_path: self.directory.join("unused.sock"),
                credential_name: "driver".into(),
                secret: [3; 32],
                peer_uid: std::fs::metadata(&self.directory).unwrap().uid(),
            },
            sources,
            &self.directory,
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.directory).unwrap();
    }
}

#[test]
fn declared_roster_has_at_most_seven_distinct_robot_sensor_sources() {
    let f = Fixture::new();
    assert!(matches!(
        f.open(vec![], 1),
        Err(MissionError::InvalidArgument)
    ));
    assert!(matches!(
        f.open(vec![f.source(), f.source()], 1),
        Err(MissionError::InvalidArgument)
    ));
    assert!(matches!(
        f.open((0..8).map(|_| f.source()).collect(), 1),
        Err(MissionError::InvalidArgument)
    ));
    let mut invalid = f.source();
    invalid.sensor_name = "C1.proximity.front".into();
    assert!(matches!(
        f.open(vec![invalid], 1),
        Err(MissionError::InvalidArgument)
    ));
    for kind in ["robot", "source", "sensor"] {
        let mut other = f.source();
        if kind != "robot" {
            other.robot_id = Uuid::now_v7();
        }
        if kind != "source" {
            other.source.actor_id = Uuid::now_v7();
        }
        if kind != "sensor" {
            other.sensor_name = "A1.odometry".into();
        }
        assert!(
            matches!(
                f.open(vec![f.source(), other], 1),
                Err(MissionError::InvalidArgument)
            ),
            "{kind}"
        );
    }
    assert_eq!(
        std::fs::read_dir(&f.directory).unwrap().count(),
        0,
        "invalid selection is write-free"
    );
}

#[test]
fn reopen_requires_the_same_retained_binding_and_exclusive_private_directory() {
    let f = Fixture::new();
    let active = f.open(vec![f.source()], 1).unwrap();
    assert!(f.open(vec![f.source()], 1).is_err());
    drop(active);
    assert!(matches!(
        f.open(vec![f.source()], 2),
        Err(MissionError::ScopeDenied)
    ));
    let mut changed = f.source();
    changed.sensor_name = "C2.odometry".into();
    assert!(matches!(
        f.open(vec![changed], 1),
        Err(MissionError::ScopeDenied)
    ));
    drop(f.open(vec![f.source()], 1).unwrap());
    std::fs::set_permissions(&f.directory, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        f.open(vec![f.source()], 1),
        Err(MissionError::AdmissionDenied)
    ));
}
