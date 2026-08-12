use std::{fs, path::PathBuf};

use engram_property_tests::{run, shrinker_probe, Profile, RunConfig, RunStatus};

#[test]
fn public_runner_stages_a_complete_pass_receipt() {
    let report_dir = unique_report_dir("pass-receipt");
    let staged_report_dir = repository_root().join(&report_dir);
    let receipt = run(RunConfig {
        profile: Profile::Smoke,
        cases: 4,
        seed: [7; 32],
        report_dir: report_dir.clone(),
    })
    .unwrap();

    assert_eq!(receipt.status(), RunStatus::Pass);
    for file in ["result.json", "test.log", "manifest.json"] {
        assert!(staged_report_dir.join(file).is_file(), "missing {file}");
    }
    assert!(!staged_report_dir.join("counterexample.json").exists());

    let result: serde_json::Value =
        serde_json::from_slice(&fs::read(staged_report_dir.join("result.json")).unwrap()).unwrap();
    assert_eq!(result["status"], "PASS");
    assert_eq!(result["histories_generated"], 4);
    assert!(result["arrival_replays"].as_u64().unwrap() >= 8);
    for invariant in [
        "no_destructive_mutation",
        "deterministic_replay",
        "temporal_consistency",
        "lineage_completeness",
    ] {
        assert_eq!(result["invariant_checks"][invariant], 4);
    }
}

#[test]
fn shrinker_is_deterministic_and_strictly_decreases_complexity() {
    let first = shrinker_probe().unwrap();
    let second = shrinker_probe().unwrap();
    assert!(first.minimized_complexity < first.original_complexity);
    assert_eq!(first, second);
    let fixture: serde_json::Value = serde_json::from_slice(&first.minimized_fixture_json).unwrap();
    assert_eq!(fixture["claims"].as_array().unwrap().len(), 1);
}

#[test]
fn public_runner_rejects_paths_outside_the_report_boundary() {
    let outside =
        std::env::temp_dir().join(format!("engram-property-outside-{}", std::process::id()));
    let result = run(RunConfig {
        profile: Profile::Smoke,
        cases: 1,
        seed: [7; 32],
        report_dir: outside.clone(),
    });
    assert!(result.is_err());
    assert!(!outside.exists());
}

fn unique_report_dir(label: &str) -> PathBuf {
    PathBuf::from(format!(
        ".cache/ci/property/test/engram-property-{label}-{}-{}",
        std::process::id(),
        std::thread::current().name().unwrap_or("unnamed")
    ))
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .unwrap()
        .to_path_buf()
}
