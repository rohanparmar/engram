//! Public delivery-constructor checks using explicitly synthetic identities.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use engram_core::{demo, signature::KeyValidity};
use engram_hub::mission::AuthenticatedActor;
use engram_inspector_api::swarm::{
    driver::{DriverReportSource, NativeMissionDriver},
    gateway::{GatewayBinding, GatewayCredentials},
};
use engram_mission::MissionError;
use uuid::Uuid;

struct Fixture {
    directory: PathBuf,
    scope: demo::Scope,
    boot: Uuid,
    actor: Uuid,
}

impl Fixture {
    fn new() -> Self {
        let directory = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("engram-native-delivery-{}", Uuid::now_v7()));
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
            actor: Uuid::now_v7(),
        }
    }

    fn open(&self, directory: &Path, epoch: u64) -> Result<NativeMissionDriver, MissionError> {
        use std::os::unix::fs::MetadataExt as _;
        let credentials = |name: &str| GatewayCredentials {
            socket_path: self.directory.join("unused.sock"),
            credential_name: name.into(),
            secret: [3; 32],
            peer_uid: std::fs::metadata(&self.directory).unwrap().uid(),
        };
        NativeMissionDriver::open(
            GatewayBinding {
                boot_id: self.boot,
                scope: self.scope.clone(),
                run_epoch: epoch,
                configuration_sha256: [5; 32],
                dt_numerator: 1,
                dt_denominator: 500,
            },
            credentials("operator"),
            credentials("driver"),
            AuthenticatedActor::from_authenticated_session(
                Uuid::from_slice(&self.scope.tenant_id).unwrap(),
                Uuid::from_slice(&self.scope.site_id).unwrap(),
                self.scope.purpose.clone(),
                self.actor,
                demo::ProcessRole::Driver,
                1,
            )
            .unwrap(),
            DriverReportSource {
                actor_id: self.actor,
                signing_key: ed25519_dalek::SigningKey::from_bytes(&[4; 32]),
                key_validity: KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap(),
            },
            directory,
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.directory).unwrap();
    }
}

#[test]
fn delivery_reopen_retains_scope_and_exclusive_ownership() {
    let fixture = Fixture::new();
    let active = fixture.open(&fixture.directory, 1).unwrap();
    assert!(fixture.open(&fixture.directory, 1).is_err());
    drop(active);
    assert!(matches!(
        fixture.open(&fixture.directory, 2),
        Err(MissionError::ScopeDenied)
    ));
    drop(fixture.open(&fixture.directory, 1).unwrap());
    std::fs::set_permissions(&fixture.directory, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        fixture.open(&fixture.directory, 1),
        Err(MissionError::AdmissionDenied)
    ));
}

#[test]
fn delivery_refuses_symlinks_hardlinks_and_nonprivate_existing_files() {
    for kind in ["symlink", "hardlink", "nonprivate"] {
        let fixture = Fixture::new();
        let file = fixture.directory.join("unexpected");
        std::fs::write(&file, b"synthetic-test-bytes").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        match kind {
            "symlink" => {
                std::os::unix::fs::symlink(&file, fixture.directory.join("linked")).unwrap();
            }
            "hardlink" => std::fs::hard_link(&file, fixture.directory.join("linked")).unwrap(),
            "nonprivate" => {
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
            }
            _ => unreachable!(),
        }
        assert!(
            matches!(
                fixture.open(&fixture.directory, 1),
                Err(MissionError::InvalidStoredState)
            ),
            "{kind}"
        );
    }
}

#[test]
fn delivery_refuses_a_fifo_without_waiting_for_a_writer() {
    let fixture = Fixture::new();
    assert!(std::process::Command::new("mkfifo")
        .arg(fixture.directory.join("fifo"))
        .status()
        .unwrap()
        .success());
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    let handle = std::thread::spawn(move || {
        let refused = matches!(
            fixture.open(&fixture.directory, 1),
            Err(MissionError::InvalidStoredState)
        );
        sender.send(refused).unwrap();
    });
    assert!(receiver
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("opening the FIFO blocked"));
    handle.join().unwrap();
}
