use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[test]
fn signed_fixture_verifies_and_appends_idempotently() {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let database = std::env::temp_dir().join(format!(
        "engram-signed-ledger-demo-{}-{id}.sqlite",
        std::process::id()
    ));

    let run = || {
        Command::new(env!("CARGO_BIN_EXE_engram-ledger-demo"))
            .arg(&database)
            .output()
            .expect("run signed event ledger demo")
    };

    let accepted = run();
    assert!(accepted.status.success());
    assert!(accepted.stderr.is_empty());
    assert_eq!(
        String::from_utf8(accepted.stdout).unwrap(),
        "append=ACCEPTED scope=LOCAL_DEVELOPMENT_ONLY stored=1 source_sequence=9007199254740993\n"
    );

    let duplicate = run();
    assert!(duplicate.status.success());
    assert!(duplicate.stderr.is_empty());
    assert_eq!(
        String::from_utf8(duplicate.stdout).unwrap(),
        "append=DUPLICATE scope=LOCAL_DEVELOPMENT_ONLY stored=1 source_sequence=9007199254740993\n"
    );

    remove_database(&database);
}

fn remove_database(path: &Path) {
    for suffix in ["", "-shm", "-wal"] {
        let candidate = PathBuf::from(format!("{}{suffix}", path.display()));
        let _ = std::fs::remove_file(candidate);
    }
}
