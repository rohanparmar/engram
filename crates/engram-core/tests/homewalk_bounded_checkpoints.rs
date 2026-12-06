//! Independent journal vectors over synthetic bytes; no MCAP structure or recovery proof.
use engram_core::homewalk_app_inventory::{
    verify_app_checkpoint_journal, verify_bounded_app_checkpoint_journal, AppInventoryError,
};
use serde_json::Value;

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn bounded_checkpoint_chain_has_separate_exact_byte_ceiling_and_keeps_legacy_limit() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/bounded-checkpoint-vectors.json"
    ))
    .unwrap();
    for vector in fixture["vectors"].as_array().unwrap() {
        let count = usize::try_from(vector["byte_count"].as_u64().unwrap()).unwrap();
        let mut bytes = vec![90; count];
        let journal = unhex(vector["journal_hex"].as_str().unwrap());
        let head: [u8; 32] = unhex(vector["head_sha256"].as_str().unwrap())
            .try_into()
            .unwrap();
        let checked =
            verify_bounded_app_checkpoint_journal(&journal, &bytes, &head, 233, 1).unwrap();
        assert_eq!(checked.record_count(), 1);
        assert_eq!(checked.mcap_bytes(), count as u64);
        assert_eq!(checked.final_checkpoint_sha256(), &head);
        assert_eq!(checked.recorded_scope_sha256(), &[0x11; 32]);
        let old = verify_app_checkpoint_journal(&journal, &bytes, &head, 233, 1);
        if count == 67_108_864 {
            assert_eq!(old.unwrap().mcap_bytes(), 67_108_864);
        } else {
            assert_eq!(old.unwrap_err(), AppInventoryError::ResourceLimit);
        }
        if count == 536_870_912 {
            bytes.push(90);
            assert_eq!(
                verify_bounded_app_checkpoint_journal(&journal, &bytes, &head, 233, 1).unwrap_err(),
                AppInventoryError::ResourceLimit
            );
        }
    }
}

#[test]
fn bounded_checkpoint_chain_refuses_corrupt_bytes_head_and_caller_budgets() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/bounded-checkpoint-vectors.json"
    ))
    .unwrap();
    let vector = &fixture["vectors"][1];
    let mut bytes = vec![90; 67_108_865];
    let journal = unhex(vector["journal_hex"].as_str().unwrap());
    let head: [u8; 32] = unhex(vector["head_sha256"].as_str().unwrap())
        .try_into()
        .unwrap();
    for (budget, records) in [(232, 1), (0, 1), (233, 0)] {
        assert_eq!(
            verify_bounded_app_checkpoint_journal(&journal, &bytes, &head, budget, records)
                .unwrap_err(),
            AppInventoryError::ResourceLimit
        );
    }
    assert_eq!(
        verify_bounded_app_checkpoint_journal(&journal, &bytes, &[0; 32], 233, 1).unwrap_err(),
        AppInventoryError::InvalidJournal
    );
    bytes[67_108_864] ^= 1;
    assert_eq!(
        verify_bounded_app_checkpoint_journal(&journal, &bytes, &head, 233, 1).unwrap_err(),
        AppInventoryError::InvalidJournal
    );
    bytes[67_108_864] ^= 1;
    for offset in [0, 8, 12, 36, 37, 69, 101, 133, 165, 197, 229, 232] {
        let mut corrupted = journal.clone();
        corrupted[offset] ^= 1;
        assert_eq!(
            verify_bounded_app_checkpoint_journal(&corrupted, &bytes, &head, 233, 1).unwrap_err(),
            AppInventoryError::InvalidJournal,
            "offset {offset}"
        );
    }
}
