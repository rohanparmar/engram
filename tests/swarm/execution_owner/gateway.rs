use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

pub struct Capture {
    child: Child,
    output: BufReader<ChildStdout>,
    pub hello: Value,
}
impl Capture {
    pub fn start(root: &Path, directory: &Path, identities: &Value) -> Self {
        Self::start_script(
            root,
            directory,
            identities,
            "tests/swarm/execution_owner/gateway_capture.py",
        )
    }
    pub fn start_script(root: &Path, directory: &Path, identities: &Value, script: &str) -> Self {
        std::fs::create_dir_all(directory).unwrap();
        let mut child = Command::new(root.join("scripts/mise.sh"))
            .args(["exec", "--"])
            .arg(root.join(".venv/bin/python"))
            .arg("-B")
            .arg(root.join(script))
            .arg(directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(
                std::fs::File::create(directory.join("capture.stderr")).unwrap(),
            ))
            .spawn()
            .unwrap();
        writeln!(child.stdin.as_mut().unwrap(), "{identities}").unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut result = Self {
            child,
            output,
            hello: Value::Null,
        };
        result.hello = result.read();
        result
    }
    fn read(&mut self) -> Value {
        let mut line = String::new();
        assert!(
            self.output.read_line(&mut line).unwrap() > 0,
            "native capture process exited; inspect capture.stderr"
        );
        serde_json::from_str(&line).unwrap()
    }
    pub fn request(&mut self, operation: &str, path: Option<&Path>) -> Value {
        writeln!(
            self.child.stdin.as_mut().unwrap(),
            "{}",
            json!({"operation":operation,"path":path})
        )
        .unwrap();
        self.read()
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        if let Some(mut input) = self.child.stdin.take() {
            let _ = writeln!(input, "{}", json!({"operation":"stop"}));
        }
        let _ = self.child.wait();
    }
}
