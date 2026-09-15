//! Explicit per-run barrier for an external empty-conversation consumer.
//! A completed barrier is not proof that a model ran; retain its tool transcript.
use engram_core::{homewalk_source_import::SourceImportContract, proto::Scope};
use prost::Message;
use rustix::fs::{Mode, OFlags};
use serde_json::json;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

pub(super) const PHASE_TIMEOUT: Duration = Duration::from_mins(3);

pub(super) struct Consumer {
    directory: PathBuf,
    python: PathBuf,
    run_id: Uuid,
}

#[derive(Clone, Copy)]
pub(super) struct ReadContracts {
    pub source: SourceImportContract,
    pub history: bool,
    pub bounded_evidence: bool,
}

fn write_new(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(bytes).unwrap();
    file.sync_all().unwrap();
}

fn completed(path: &Path, nonce: &str) -> bool {
    let descriptor = match rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(descriptor) => descriptor,
        Err(rustix::io::Errno::NOENT) => return false,
        Err(error) => panic!("consumer completion unavailable: {error}"),
    };
    let file = fs::File::from(descriptor);
    assert!(
        file.metadata().unwrap().is_file(),
        "completion must be a regular file"
    );
    let mut bytes = Vec::new();
    file.take(u64::try_from(nonce.len()).unwrap() + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(
        nonce.as_bytes().starts_with(&bytes),
        "exact per-phase completion nonce"
    );
    bytes.len() == nonce.len()
}

impl Consumer {
    pub(super) fn prepare(
        directory: PathBuf,
        installation: &Path,
        address: std::net::SocketAddr,
        scope: &Scope,
        credentials: [&str; 2],
        contracts: ReadContracts,
    ) -> Self {
        assert!(
            !(contracts.history || contracts.bounded_evidence)
                || contracts.source == SourceImportContract::Personal
        );
        assert!(directory.is_absolute());
        let metadata = fs::symlink_metadata(&directory).unwrap();
        assert!(metadata.is_dir());
        assert_eq!(metadata.permissions().mode() & 0o777, 0o700);
        assert_eq!(metadata.uid(), fs::metadata(installation).unwrap().uid());
        assert!(fs::read_dir(&directory).unwrap().next().is_none());
        let consumer = Self {
            directory,
            python: installation.join("venv/bin/python"),
            run_id: Uuid::now_v7(),
        };
        let directory = &consumer.directory;
        let scope_path = directory.join("scope.pb");
        write_new(&scope_path, &scope.encode_to_vec());
        let context_path = directory.join("context.json");
        let mut context = json!({
            "program": [installation.join("venv/bin/engram-memory")],
            "api": format!("http://{address}"),
            "scope": scope_path,
            "memory_capability": credentials[0],
            "evidence_capability": credentials[1],
            "source_contract": match contracts.source {
                SourceImportContract::Participant => "PARTICIPANT",
                SourceImportContract::Personal => "PERSONAL",
            },
        });
        if contracts.history {
            context["memory_contract"] = "IMAGE_HISTORY".into();
        }
        if contracts.bounded_evidence {
            context["evidence_contract"] = "PERSONAL_BOUNDED".into();
        }
        write_new(&context_path, &serde_json::to_vec(&context).unwrap());
        let host = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/homewalk_demo/fresh_memory_tool.py");
        let host = serde_json::to_string(&host).unwrap();
        let context_literal = serde_json::to_string(&context_path).unwrap();
        let launcher = format!(
            "import runpy,sys\nfrom pathlib import Path\nraise SystemExit(runpy.run_path({host})['run_tool'](Path({context_literal}),sys.argv[1:]))\n"
        );
        write_new(&directory.join("tool.py"), launcher.as_bytes());
        consumer
    }

    pub(super) async fn checkpoint(&self, phase: &str) {
        let nonce = Uuid::now_v7().to_string();
        let ready = json!({
            "run_id": self.run_id,
            "phase": phase,
            "completion_nonce": nonce,
            "python": self.python,
            "launcher": self.directory.join("tool.py"),
        });
        let staged = self.directory.join(format!("{phase}-ready.partial"));
        write_new(&staged, &serde_json::to_vec(&ready).unwrap());
        fs::hard_link(&staged, self.directory.join(format!("{phase}-ready.json"))).unwrap();
        fs::remove_file(staged).unwrap();
        println!("External consumer checkpoint ready: {phase}");
        tokio::time::timeout(PHASE_TIMEOUT, async {
            loop {
                if completed(&self.directory.join(format!("{phase}-done")), &nonce) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        })
        .await
        .expect("external consumer must finish within its three-minute phase");
    }
}

#[test]
fn consumer_completion_tolerates_partial_publication_without_accepting_other_bytes() {
    let directory =
        std::env::temp_dir().join(format!("engram-consumer-publish-{}", Uuid::now_v7()));
    fs::create_dir(&directory).unwrap();
    let owned = super::fixture::Directory(directory);
    let path = owned.0.join("done");
    let nonce = "00000000-0000-7000-8000-000000000001";
    assert!(!completed(&path, nonce));
    write_new(&path, &nonce.as_bytes()[..8]);
    assert!(!completed(&path, nonce));
    fs::write(&path, nonce).unwrap();
    assert!(completed(&path, nonce));
    fs::write(&path, format!("{nonce}x")).unwrap();
    assert!(std::panic::catch_unwind(|| completed(&path, nonce)).is_err());
}

#[test]
fn consumer_completion_refuses_fifo_and_symlink_without_waiting_for_a_writer() {
    let directory =
        std::env::temp_dir().join(format!("engram-consumer-special-{}", Uuid::now_v7()));
    fs::create_dir(&directory).unwrap();
    let owned = super::fixture::Directory(directory);
    let path = owned.0.join("fifo");
    assert!(std::process::Command::new("mkfifo")
        .arg(&path)
        .status()
        .unwrap()
        .success());
    assert!(std::panic::catch_unwind(|| completed(&path, "nonce")).is_err());
    let target = owned.0.join("target");
    write_new(&target, b"nonce");
    let link = owned.0.join("link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    assert!(std::panic::catch_unwind(|| completed(&link, "nonce")).is_err());
}

impl Drop for Consumer {
    fn drop(&mut self) {
        for name in ["context.json", "scope.pb", "tool.py"] {
            let _ = fs::remove_file(self.directory.join(name));
        }
    }
}
