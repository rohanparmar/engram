//! Configuration failures must not become a bundled fixture fallback.

#[cfg(unix)]
#[test]
fn explicitly_configured_non_unicode_policy_variables_are_not_absent() {
    use std::os::unix::ffi::OsStringExt;
    for variable in [
        "ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE",
        "ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256",
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_engram-hub-local"))
            .env_clear()
            .env(variable, std::ffi::OsString::from_vec(vec![0xff]))
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8(output.stderr)
            .unwrap()
            .contains("source-policy configuration must be UTF-8"));
    }
}
