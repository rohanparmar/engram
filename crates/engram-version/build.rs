use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use semver::Version;

const MAX_SOURCE_DATE_EPOCH: u64 = 253_402_300_799;
const MAX_SEMVER_BYTES: usize = 128;

fn fail(message: impl AsRef<str>) -> ! {
    panic!("Engram version build metadata error: {}", message.as_ref());
}

fn command_output(root: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(arguments)
        .output()
        .unwrap_or_else(|error| fail(format!("cannot execute git: {error}")));
    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        fail(format!(
            "git {} failed: {}",
            arguments.join(" "),
            if diagnostic.is_empty() {
                "no diagnostic"
            } else {
                &diagnostic
            }
        ));
    }
    String::from_utf8(output.stdout)
        .unwrap_or_else(|_| fail("git returned non-UTF-8 output"))
        .trim()
        .to_owned()
}

fn validate_git_sha(value: &str) -> String {
    if !matches!(value.len(), 40 | 64)
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        fail("Git SHA must be 40 or 64 lowercase hexadecimal characters");
    }
    value.to_owned()
}

fn git_sha(root: &Path) -> String {
    match env::var("ENGRAM_BUILD_GIT_SHA") {
        Ok(value) => validate_git_sha(&value),
        Err(env::VarError::NotPresent) => {
            validate_git_sha(&command_output(root, &["rev-parse", "--verify", "HEAD"]))
        }
        Err(env::VarError::NotUnicode(_)) => fail("ENGRAM_BUILD_GIT_SHA is not UTF-8"),
    }
}

fn git_dirty(root: &Path) -> bool {
    match env::var("ENGRAM_BUILD_GIT_DIRTY") {
        Ok(value) if value == "0" => false,
        Ok(value) if value == "1" => true,
        Ok(_) => fail("ENGRAM_BUILD_GIT_DIRTY must be exactly 0 or 1"),
        Err(env::VarError::NotPresent) => !command_output(
            root,
            &["status", "--porcelain=v1", "--untracked-files=normal", "--"],
        )
        .is_empty(),
        Err(env::VarError::NotUnicode(_)) => fail("ENGRAM_BUILD_GIT_DIRTY is not UTF-8"),
    }
}

fn build_timestamp() -> u64 {
    let value = match env::var("SOURCE_DATE_EPOCH") {
        Ok(value)
            if value == "0"
                || (!value.starts_with('0') && value.bytes().all(|byte| byte.is_ascii_digit())) =>
        {
            value.parse::<u64>().unwrap_or_else(|_| {
                fail("SOURCE_DATE_EPOCH must be a canonical non-negative integer")
            })
        }
        Ok(_) => fail("SOURCE_DATE_EPOCH must be a canonical non-negative integer"),
        Err(env::VarError::NotPresent) => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_else(|_| fail("system clock is before the Unix epoch"))
            .as_secs(),
        Err(env::VarError::NotUnicode(_)) => fail("SOURCE_DATE_EPOCH is not UTF-8"),
    };
    if value > MAX_SOURCE_DATE_EPOCH {
        fail("SOURCE_DATE_EPOCH exceeds 9999-12-31T23:59:59Z");
    }
    value
}

fn unquote(value: &str, key: &str) -> String {
    let value = value.trim();
    if value.len() < 2 || !value.starts_with('"') || !value.ends_with('"') {
        fail(format!("{key} must be a basic quoted TOML string"));
    }
    let value = &value[1..value.len() - 1];
    if value.is_empty()
        || value.bytes().any(|byte| {
            !byte.is_ascii() || byte.is_ascii_control() || matches!(byte, b'"' | b'\\' | b',')
        })
    {
        fail(format!(
            "{key} must be non-empty printable ASCII without escapes"
        ));
    }
    value.to_owned()
}

fn scalar<'a>(contents: &'a str, key: &str) -> &'a str {
    let prefix = format!("{key} = ");
    let mut values = contents
        .lines()
        .filter_map(|line| line.strip_prefix(&prefix));
    let value = values
        .next()
        .unwrap_or_else(|| fail(format!("version metadata is missing {key}")));
    if values.next().is_some() {
        fail(format!("version metadata repeats {key}"));
    }
    value
}

fn string_value(contents: &str, key: &str) -> String {
    unquote(scalar(contents, key), key)
}

fn integer_value(contents: &str, key: &str) -> u64 {
    let value = scalar(contents, key);
    if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
        fail(format!("{key} must be a canonical positive integer"));
    }
    let value = value
        .parse::<u64>()
        .unwrap_or_else(|_| fail(format!("{key} must be a canonical positive integer")));
    if value == 0 {
        fail(format!("{key} must be positive"));
    }
    value
}

fn string_array(contents: &str, key: &str) -> Vec<String> {
    let value = scalar(contents, key).trim();
    if value == "[]" {
        return Vec::new();
    }
    if !value.starts_with('[') || !value.ends_with(']') {
        fail(format!("{key} must be a single-line TOML string array"));
    }
    let values: Vec<String> = value[1..value.len() - 1]
        .split(',')
        .map(|item| unquote(item, key))
        .collect();
    let mut unique = values.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != values.len() {
        fail(format!("{key} contains duplicate versions"));
    }
    values
}

fn semver_value(value: &str, key: &str) -> Version {
    if value.is_empty() || value.len() > MAX_SEMVER_BYTES || !value.is_ascii() {
        fail(format!("{key} must be a bounded canonical SemVer value"));
    }
    Version::parse(value)
        .unwrap_or_else(|_| fail(format!("{key} must be a canonical SemVer 2.0.0 value")))
}

fn emit(name: &str, value: impl std::fmt::Display) {
    println!("cargo:rustc-env={name}={value}");
}

fn watch_git_path(root: &Path, name: &str) {
    // Source archives can still produce an identified build when the validated
    // ENGRAM_BUILD_GIT_* overrides are present, so Git-path watches are best
    // effort rather than an unconditional build prerequisite.
    let Ok(output) = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--path-format=absolute", "--git-path", name])
        .output()
    else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let Ok(path) = String::from_utf8(output.stdout) else {
        return;
    };
    let path = path.trim();
    if Path::new(&path).exists() {
        println!("cargo:rerun-if-changed={path}");
    }
}

fn main() {
    let crate_root = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| fail("CARGO_MANIFEST_DIR is absent")),
    );
    let root = crate_root
        .parent()
        .and_then(Path::parent)
        .unwrap_or_else(|| fail("crate is not beneath the repository root"));
    let version_path = root.join("VERSION");
    let metadata_path = root.join("config/version-metadata.toml");
    let version = fs::read_to_string(&version_path)
        .unwrap_or_else(|error| fail(format!("cannot read VERSION: {error}")))
        .trim()
        .to_owned();
    let metadata = fs::read_to_string(&metadata_path)
        .unwrap_or_else(|error| fail(format!("cannot read version metadata: {error}")));
    let configured_version = string_value(&metadata, "release_version");
    if version != configured_version {
        fail("VERSION and config/version-metadata.toml disagree");
    }
    let parsed_release = semver_value(&version, "release_version");
    if !parsed_release.build.is_empty() {
        fail("release version must not contain build metadata");
    }
    let cargo_version = env::var("CARGO_PKG_VERSION")
        .unwrap_or_else(|_| fail("Cargo did not expose CARGO_PKG_VERSION"));
    if cargo_version != version {
        fail("Cargo package version and VERSION disagree");
    }
    let metadata_schema_version = integer_value(&metadata, "schema_version");
    if metadata_schema_version != 1 {
        fail("unsupported version metadata schema");
    }
    let emp_version = string_value(&metadata, "current");
    let parsed_emp = semver_value(&emp_version, "emp.current");
    let emp_supported = string_array(&metadata, "supported");
    let emp_compatible_major = integer_value(&metadata, "compatible_major");
    if parsed_emp.major != emp_compatible_major {
        fail("EMP current and compatible major disagree");
    }
    if !emp_supported.iter().any(|value| value == &emp_version) {
        fail("EMP current version is absent from supported versions");
    }
    for supported in &emp_supported {
        if semver_value(supported, "emp.supported").major != emp_compatible_major {
            fail("EMP supported versions cross a compatibility major");
        }
    }
    let emp_stability = string_value(&metadata, "stability");
    if emp_stability != "DRAFT_NOT_RELEASED" {
        fail("the bootstrap protocol must remain DRAFT_NOT_RELEASED");
    }
    let model_versions = string_array(&metadata, "model_versions");
    let policy_versions = string_array(&metadata, "policy_versions");
    for model_version in &model_versions {
        semver_value(model_version, "model_versions");
    }
    for policy_version in &policy_versions {
        semver_value(policy_version, "policy_versions");
    }

    println!("cargo:rerun-if-changed={}", version_path.display());
    println!("cargo:rerun-if-changed={}", metadata_path.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("db/migrations/manifest.sha256").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("proto/compatibility/draft-baselines/manifest.jsonl")
            .display()
    );
    println!("cargo:rerun-if-env-changed=ENGRAM_BUILD_GIT_SHA");
    println!("cargo:rerun-if-env-changed=ENGRAM_BUILD_GIT_DIRTY");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    watch_git_path(root, "HEAD");
    watch_git_path(root, "index");

    emit("ENGRAM_RELEASE_VERSION", version);
    emit("ENGRAM_VERSION_METADATA_SCHEMA", metadata_schema_version);
    emit("ENGRAM_GIT_SHA", git_sha(root));
    emit("ENGRAM_GIT_DIRTY", if git_dirty(root) { "1" } else { "0" });
    emit("ENGRAM_BUILD_TIMESTAMP", build_timestamp());
    emit("ENGRAM_EMP_VERSION", emp_version);
    emit("ENGRAM_EMP_SUPPORTED", emp_supported.join(","));
    emit("ENGRAM_EMP_COMPATIBLE_MAJOR", emp_compatible_major);
    emit("ENGRAM_EMP_STABILITY", emp_stability);
    emit(
        "ENGRAM_DATABASE_SCHEMA_VERSION",
        integer_value(&metadata, "database_schema_version"),
    );
    emit("ENGRAM_MODEL_VERSIONS", model_versions.join(","));
    emit("ENGRAM_POLICY_VERSIONS", policy_versions.join(","));
}
