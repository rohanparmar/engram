//! Actual executable opt-in must fail closed before exposing a listener.
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const IDENTITY_ENV: &[&str] = &[
    "ENGRAM_INSPECTOR_NATIVE_READ_SUBJECT",
    "ENGRAM_INSPECTOR_NATIVE_READ_SECRET",
    "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE",
    "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256",
];
const MEASUREMENT_ENV: &[&str] = &[
    "ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_FILE",
    "ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_SHA256",
];

#[test]
fn native_evidence_partial_configuration_refuses_startup_without_disclosing_values() {
    startup_refuses_partial(false, &["ENGRAM_LOCAL_NATIVE_EVIDENCE_CAPABILITY"]);
}

#[cfg(unix)]
#[test]
fn native_evidence_non_utf8_configuration_refuses_configured_inspector_startup() {
    startup_refuses_partial(true, &["ENGRAM_LOCAL_NATIVE_EVIDENCE_CAPABILITY"]);
}

#[test]
fn native_identity_partial_configuration_refuses_startup_without_disclosing_values() {
    startup_refuses_partial(false, IDENTITY_ENV);
}

#[cfg(unix)]
#[test]
fn native_identity_non_utf8_configuration_refuses_configured_inspector_startup() {
    startup_refuses_partial(true, IDENTITY_ENV);
}

#[test]
fn native_measurement_partial_configuration_refuses_startup_without_disclosing_values() {
    startup_refuses_partial(false, MEASUREMENT_ENV);
}

#[cfg(unix)]
#[test]
fn native_measurement_non_utf8_configuration_refuses_configured_inspector_startup() {
    startup_refuses_partial(true, MEASUREMENT_ENV);
}

fn startup_refuses_partial(non_utf8: bool, variables: &[&str]) {
    for variable in variables {
        let temporary = std::env::temp_dir().join(format!(
            "engram-native-startup-{}-{}",
            std::process::id(),
            uuid::Uuid::now_v7()
        ));
        std::fs::create_dir(&temporary).unwrap();
        let sentinel = "private-native-reader-subject-sentinel";
        let mut command = Command::new(env!("CARGO_BIN_EXE_engram-http"));
        command.env_clear().env(variable, sentinel);
        if non_utf8 {
            #[cfg(unix)]
            {
                use std::os::unix::ffi::OsStringExt;
                command.env(variable, std::ffi::OsString::from_vec(vec![0xff]));
            }
            command
                .env(
                    "ENGRAM_LOCAL_MEMORY_CAPABILITY",
                    "native-reader-test-capability-0123456789",
                )
                .env(
                    "ENGRAM_DATABASE_URL",
                    "postgresql://reader@127.0.0.1:1/unused",
                )
                .env("ENGRAM_TENANT_ID", "01950000-0000-7000-8000-000000000001")
                .env("ENGRAM_SITE_ID", "01950000-0000-7000-8000-000000000002")
                .env("ENGRAM_ACTOR_ID", "01950000-0000-7000-8000-000000000003")
                .env("ENGRAM_PURPOSE", "fixture");
        }
        let mut child = command
            .args(["--listen", "127.0.0.1:0", "--database"])
            .arg(temporary.join("ledger.sqlite"))
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let exited = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break Some(status);
            }
            if Instant::now() >= deadline {
                child.kill().unwrap();
                break None;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let output = child.wait_with_output().unwrap();
        std::fs::remove_dir_all(&temporary).unwrap();
        assert!(
            exited.is_some(),
            "partial native read configuration started a server"
        );
        assert!(!output.status.success());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("native identity read configuration is unavailable or invalid"));
        assert!(!error.contains(sentinel));
    }
}
