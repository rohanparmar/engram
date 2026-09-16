use serde_json::{json, Value};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub fn spawn(directory: &Path, spec: &Value, name: &str) -> Child {
    let input = directory.join(format!("{name}.input.json"));
    std::fs::write(&input, serde_json::to_vec_pretty(spec).unwrap()).unwrap();
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "execution_process", "--nocapture"])
        .env("SWARM_EXECUTION_PROCESS_SPEC", input)
        .env(
            "SWARM_EXECUTION_PROCESS_OUTPUT",
            directory.join(format!("{name}.result.json")),
        )
        .stdout(Stdio::from(
            std::fs::File::create(directory.join(format!("{name}.stdout"))).unwrap(),
        ))
        .stderr(Stdio::from(
            std::fs::File::create(directory.join(format!("{name}.stderr"))).unwrap(),
        ))
        .spawn()
        .unwrap()
}
pub fn result(directory: &Path, name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(directory.join(format!("{name}.result.json"))).unwrap())
        .unwrap()
}
pub async fn fifo_observation_refused(
    directory: &Path,
    fixture: &Value,
    signed_event: &[u8],
    artifact: &Path,
) {
    let original = artifact.with_extension("saved-regular");
    std::fs::rename(artifact, &original).unwrap();
    assert!(Command::new("mkfifo")
        .args(["-m", "600"])
        .arg(artifact)
        .status()
        .unwrap()
        .success());
    let signed_path = directory.join("fifo-observation-event.pb");
    std::fs::write(&signed_path, signed_event).unwrap();
    let mut child = spawn(
        directory,
        &json!({"fixture":fixture,"operation":"fifo-observation","signed_event":signed_path,"artifact_root":directory}),
        "fifo-observation",
    );
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if started.elapsed() >= Duration::from_secs(3) {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };
    // Restore only this test's owned artifact, including after the red timeout.
    std::fs::remove_file(artifact).unwrap();
    std::fs::rename(original, artifact).unwrap();
    std::fs::write(
        directory.join("fifo-observation.deadline.json"),
        serde_json::to_vec(
            &json!({"completed":status.is_some(),"elapsed_ms":started.elapsed().as_millis()}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        status.is_some_and(|status| status.success()),
        "FIFO must fail with AdmissionDenied before the owned child deadline"
    );
}
pub async fn concurrent(directory: &Path, specs: [Value; 2]) -> [Value; 2] {
    let barrier = directory.join("go");
    let mut children = vec![];
    for (index, mut spec) in specs.into_iter().enumerate() {
        spec["barrier"] = json!(barrier);
        spec["ready"] = json!(directory.join(format!("ready-{index}")));
        children.push(spawn(directory, &spec, &format!("worker-{index}")));
    }
    let start = Instant::now();
    while !directory.join("ready-0").exists() || !directory.join("ready-1").exists() {
        assert!(start.elapsed() < Duration::from_secs(30));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    std::fs::write(barrier, b"go").unwrap();
    for child in &mut children {
        assert!(child.wait().unwrap().success());
    }
    [result(directory, "worker-0"), result(directory, "worker-1")]
}
