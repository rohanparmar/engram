use engram_property_tests::{run, Profile, RunConfig, RunStatus};

#[test]
fn beliefs_smoke_exercises_replay_time_and_lineage() {
    let report_dir = std::path::PathBuf::from(format!(
        ".cache/ci/property/test/engram-beliefs-property-{}",
        std::process::id()
    ));
    let receipt = run(RunConfig {
        profile: Profile::Smoke,
        cases: 16,
        seed: [0x42; 32],
        report_dir,
    })
    .unwrap();
    assert_eq!(receipt.status(), RunStatus::Pass);
}
