//! Explicit per-run barrier for an external empty-conversation consumer.
//! A completed barrier is not proof that a model ran; retain its tool transcript.
use engram_core::proto::Scope;
use prost::Message;
use serde_json::json;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

pub(super) struct Consumer {
    directory: PathBuf,
    python: PathBuf,
    run_id: Uuid,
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

impl Consumer {
    pub(super) fn prepare(
        directory: PathBuf,
        installation: &Path,
        address: std::net::SocketAddr,
        scope: &Scope,
        credentials: [&str; 2],
    ) -> Self {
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
        write_new(
            &context_path,
            &serde_json::to_vec(&json!({
                "program": [installation.join("venv/bin/engram-memory")],
                "api": format!("http://{address}"),
                "scope": scope_path,
                "memory_capability": credentials[0],
                "evidence_capability": credentials[1],
            }))
            .unwrap(),
        );
        let host = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/homewalk_demo/fresh_memory_tool.py");
        let launcher = format!(
            "import runpy,sys\nfrom pathlib import Path\nraise SystemExit(runpy.run_path({host:?})['run_tool'](Path({context_path:?}),sys.argv[1:]))\n"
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
        write_new(
            &self.directory.join(format!("{phase}-ready.json")),
            &serde_json::to_vec(&ready).unwrap(),
        );
        println!("External consumer checkpoint ready: {phase}");
        tokio::time::timeout(Duration::from_secs(90), async {
            loop {
                match fs::read(self.directory.join(format!("{phase}-done"))) {
                    Ok(bytes) => {
                        assert_eq!(bytes, nonce.as_bytes(), "exact per-phase completion nonce");
                        break;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }
                    Err(error) => panic!("consumer completion unavailable: {error}"),
                }
            }
        })
        .await
        .expect("external consumer must finish within its 90-second phase");
    }
}

impl Drop for Consumer {
    fn drop(&mut self) {
        for name in ["context.json", "scope.pb", "tool.py"] {
            let _ = fs::remove_file(self.directory.join(name));
        }
    }
}
