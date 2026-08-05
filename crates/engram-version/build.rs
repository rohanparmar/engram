use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use semver::Version;

const MAX_SOURCE_DATE_EPOCH: u64 = 253_402_300_799;
const MAX_SEMVER_BYTES: usize = 128;
const MAX_GIT_WATCH_PATHS: usize = 50_000;
const MAX_GIT_WATCH_BYTES: usize = 8 * 1024 * 1024;

fn fail(message: impl AsRef<str>) -> ! {
    panic!("Engram version build metadata error: {}", message.as_ref());
}

fn git_command(root: &Path) -> Command {
    let mut command = Command::new("git");
    // Read-only Git queries must not refresh the watched index and make the
    // build script trigger itself on the following Cargo invocation.
    command.env("GIT_OPTIONAL_LOCKS", "0").arg("-C").arg(root);
    command
}

fn command_output(root: &Path, arguments: &[&str]) -> String {
    let output = git_command(root)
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
            &["status", "--porcelain=v1", "--untracked-files=no", "--"],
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

fn emit_watch_path(path: &Path) {
    let path = path
        .to_str()
        .unwrap_or_else(|| fail("Cargo rerun path is not UTF-8"));
    if path.contains(['\n', '\r']) {
        fail("Cargo rerun path contains a line break");
    }
    println!("cargo:rerun-if-changed={path}");
}

fn watch_git_path(root: &Path, name: &str) -> bool {
    // Source archives can still produce an identified build when the validated
    // ENGRAM_BUILD_GIT_* overrides are present, so Git-path watches are best
    // effort rather than an unconditional build prerequisite.
    let Ok(output) = git_command(root)
        .args(["rev-parse", "--path-format=absolute", "--git-path", name])
        .output()
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let Ok(path) = String::from_utf8(output.stdout) else {
        return false;
    };
    let path = path.trim();
    if Path::new(&path).exists() {
        emit_watch_path(Path::new(path));
        true
    } else {
        false
    }
}

fn optional_git_output(root: &Path, arguments: &[&str]) -> Option<String> {
    let output = git_command(root).args(arguments).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?;
    Some(value.trim().to_owned())
}

fn validate_directory_watch(root: &Path, directory: &Path) {
    // A directory watch is needed only while a tracked path is deleted. Cargo
    // scans it recursively, so refuse any ancestor of known mutable generated
    // trees and cap the remaining scan before emitting the instruction.
    let mut generated_paths: Vec<PathBuf> = [
        "target",
        ".cache",
        ".venv",
        "node_modules",
        ".next",
        "coverage",
        "build",
        "install",
        "log",
    ]
    .into_iter()
    .map(|generated| root.join(generated))
    .collect();
    if let Some(out_dir) = env::var_os("OUT_DIR") {
        generated_paths.push(PathBuf::from(out_dir));
    }
    for generated in generated_paths {
        if generated.exists() && generated.starts_with(directory) {
            fail(format!(
                "cannot safely watch deleted tracked path parent {} because it contains generated tree {}",
                directory.display(),
                generated.display()
            ));
        }
    }

    let mut pending = vec![directory.to_owned()];
    let mut entries = 0usize;
    let mut bytes = 0usize;
    while let Some(current) = pending.pop() {
        let children = fs::read_dir(&current).unwrap_or_else(|error| {
            fail(format!(
                "cannot scan Cargo rerun directory {}: {error}",
                current.display()
            ))
        });
        for child in children {
            let child = child.unwrap_or_else(|error| {
                fail(format!(
                    "cannot scan Cargo rerun directory {}: {error}",
                    current.display()
                ))
            });
            entries += 1;
            bytes = bytes.saturating_add(child.path().as_os_str().len());
            if entries > MAX_GIT_WATCH_PATHS || bytes > MAX_GIT_WATCH_BYTES {
                fail(format!(
                    "Cargo rerun directory {} exceeds bounded Git watch inventory",
                    directory.display()
                ));
            }
            let file_type = child.file_type().unwrap_or_else(|error| {
                fail(format!(
                    "cannot inspect Cargo rerun path {}: {error}",
                    child.path().display()
                ))
            });
            if file_type.is_dir() {
                pending.push(child.path());
            }
        }
    }
}

fn watch_git_worktree_paths(root: &Path) {
    // Cargo stops its package-wide default scan once build.rs emits explicit
    // rerun paths. Enumerate only Git-tracked files so changes that affect the
    // dirty bit remain inputs without recursively watching target or cache
    // trees. The hard bounds fail closed instead of producing unbounded build
    // instructions in an unexpectedly large or hostile checkout.
    let output = git_command(root)
        .args(["ls-files", "--cached", "-z", "--"])
        .output()
        .unwrap_or_else(|error| fail(format!("cannot enumerate Git worktree paths: {error}")));
    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        fail(format!(
            "git ls-files failed: {}",
            if diagnostic.is_empty() {
                "no diagnostic"
            } else {
                &diagnostic
            }
        ));
    }
    if output.stdout.len() > MAX_GIT_WATCH_BYTES {
        fail(format!(
            "Git worktree path inventory exceeds {MAX_GIT_WATCH_BYTES} bytes"
        ));
    }
    if !output.stdout.is_empty() && !output.stdout.ends_with(&[0]) {
        fail("Git worktree path inventory is not NUL-terminated");
    }
    let paths = String::from_utf8(output.stdout)
        .unwrap_or_else(|_| fail("Git worktree path inventory is not UTF-8"));
    let mut count = 0usize;
    let mut missing_parents = BTreeSet::new();
    for relative in paths.split_terminator('\0') {
        count += 1;
        if count > MAX_GIT_WATCH_PATHS {
            fail(format!(
                "Git worktree path inventory exceeds {MAX_GIT_WATCH_PATHS} entries"
            ));
        }
        if relative.is_empty()
            || relative.contains(['\n', '\r'])
            || Path::new(relative).is_absolute()
            || Path::new(relative)
                .components()
                .any(|component| !matches!(component, std::path::Component::Normal(_)))
        {
            fail("Git worktree path is not a safe relative Cargo rerun path");
        }
        let path = root.join(relative);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() || metadata.file_type().is_symlink() => {
                emit_watch_path(&path);
            }
            Ok(_) => fail(format!(
                "Git worktree path is not a file or symlink: {relative}"
            )),
            // Cargo treats a missing watched file as perpetually stale. Watch
            // its bounded parent instead so restoration is observable without
            // rebuilding every unchanged invocation while it remains deleted.
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let parent = path
                    .parent()
                    .unwrap_or_else(|| fail("tracked path has no parent"));
                missing_parents.insert(parent.to_owned());
            }
            Err(error) => fail(format!(
                "cannot inspect Git worktree path {relative}: {error}"
            )),
        }
    }
    for parent in missing_parents {
        validate_directory_watch(root, &parent);
        emit_watch_path(&parent);
    }
}

fn watch_git_identity(root: &Path, watch_worktree: bool) {
    // A source archive with no Git metadata is handled by validated identity
    // overrides below. Without overrides, the authoritative SHA/dirty query
    // emits the more specific fail-closed diagnostic.
    if optional_git_output(root, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true")
    {
        return;
    }
    // HEAD can contain a stable symbolic-ref name while the referenced branch
    // moves. Watch the loose ref, packed refs, and reflogs independently so a
    // same-tree update-ref still refreshes the embedded commit identity.
    watch_git_path(root, "HEAD");
    watch_git_path(root, "packed-refs");
    watch_git_path(root, "logs/HEAD");
    if let Some(reference) = optional_git_output(root, &["symbolic-ref", "--quiet", "HEAD"])
        .filter(|reference| !reference.is_empty())
    {
        let loose_ref_watched = watch_git_path(root, &reference);
        let ref_log_watched = watch_git_path(root, &format!("logs/{reference}"));
        if !loose_ref_watched && !ref_log_watched {
            fail(format!(
                "symbolic Git ref {reference} has no observable loose ref or reflog"
            ));
        }
    }
    if watch_worktree {
        watch_git_path(root, "index");
        watch_git_worktree_paths(root);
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
    let git_sha_from_checkout = env::var_os("ENGRAM_BUILD_GIT_SHA").is_none();
    let git_dirty_from_checkout = env::var_os("ENGRAM_BUILD_GIT_DIRTY").is_none();
    if git_sha_from_checkout || git_dirty_from_checkout {
        watch_git_identity(root, git_dirty_from_checkout);
    }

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
