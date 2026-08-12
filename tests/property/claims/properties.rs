use engram_property_tests::{run, Profile, RunConfig, RunStatus};

#[test]
fn claims_smoke_exercises_immutable_histories() {
    let report_dir = std::path::PathBuf::from(format!(
        ".cache/ci/property/test/engram-claims-property-{}",
        std::process::id()
    ));
    let receipt = run(RunConfig {
        profile: Profile::Smoke,
        cases: 16,
        seed: [0x31; 32],
        report_dir,
    })
    .unwrap();
    assert_eq!(receipt.status(), RunStatus::Pass);
}
