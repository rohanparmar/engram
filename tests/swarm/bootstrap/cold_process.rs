//! Lifecycle of the single cold-read test child and its exact private input.

use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug)]
pub enum Failure {
    Io(io::Error),
    TimedOut { pid: u32 },
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.cache")
        .join(format!("bootstrap-private-{}", Uuid::now_v7()))
}

pub fn run(
    directory: &Path,
    material: &[u8],
    command: &mut Command,
    timeout: Duration,
) -> Result<Output, Failure> {
    std::fs::DirBuilder::new().mode(0o700).create(directory)?;
    // Ownership starts immediately after create, before any fallible private
    // write or spawn. This guard removes only its exact two newly owned paths.
    let mut fixture = Fixture {
        directory,
        child: None,
    };
    let path = directory.join("retained-test-material.json");
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&path)?;
    file.write_all(material)?;
    file.sync_all()?;
    drop(file);
    fixture.child = Some(
        command
            .env("ENGRAM_BOOTSTRAP_PRIVATE_INPUT", &path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?,
    );
    let deadline = Instant::now() + timeout;
    let child = fixture.child.as_mut().expect("just spawned owned child");
    loop {
        if child.try_wait()?.is_some() {
            return Ok(fixture
                .child
                .take()
                .expect("owned child")
                .wait_with_output()?);
        }
        if Instant::now() >= deadline {
            return Err(Failure::TimedOut { pid: child.id() });
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

struct Fixture<'a> {
    directory: &'a Path,
    child: Option<Child>,
}

impl Drop for Fixture<'_> {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(self.directory.join("retained-test-material.json"));
        let _ = std::fs::remove_dir(self.directory);
    }
}

#[test]
fn missing_child_executable_cleans_exact_private_input() {
    let directory = directory();
    let result = run(
        &directory,
        b"synthetic private fixture",
        &mut Command::new(directory.join("missing-executable")),
        Duration::from_secs(1),
    );
    let removed = !directory.exists();
    // Red-stage cleanup owns only this invocation's exact fixture paths.
    if !removed {
        let _ = std::fs::remove_file(directory.join("retained-test-material.json"));
        let _ = std::fs::remove_dir(&directory);
    }
    assert!(matches!(result, Err(Failure::Io(error)) if error.kind() == io::ErrorKind::NotFound));
    assert!(removed, "spawn failure retained the private fixture");
}

#[test]
fn delayed_child_is_deadline_bounded_reaped_and_private_input_removed() {
    let directory = directory();
    let started = Instant::now();
    let result = run(
        &directory,
        b"synthetic private fixture",
        Command::new("/bin/sleep").arg("1"),
        Duration::from_millis(100),
    );
    let elapsed = started.elapsed();
    let removed = !directory.exists();
    if !removed {
        let _ = std::fs::remove_file(directory.join("retained-test-material.json"));
        let _ = std::fs::remove_dir(&directory);
    }
    let Err(Failure::TimedOut { pid }) = result else {
        panic!("blocked child did not time out after 100ms: {result:?}, elapsed={elapsed:?}");
    };
    assert!(elapsed < Duration::from_millis(700), "elapsed={elapsed:?}");
    assert!(removed, "timeout retained the private fixture");
    assert!(
        !Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .output()
            .unwrap()
            .status
            .success(),
        "owned timed-out child still exists"
    );
    println!("cold child timed out and reaped in {elapsed:?}; exact private paths removed");
}
