//! Exact retained journal bytes; no native recovery or path-scope attestation.

use engram_core::homewalk_app_inventory::verify_app_checkpoint_journal;
use engram_core::homewalk_native_archive::{decode_native_archive, NativeArchiveLimits};
use sha2::{Digest, Sha256};

const ORIGINAL: &[u8] = include_bytes!(
    "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/app-source-8f16d1b/capture.homewalk"
);
fn head() -> [u8; 32] {
    let hex = "7fd4bb7c464eb169320c199de0f80d88869d34ebf4068ee5c73d08b969bf9dfe";
    std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
}

#[test]
fn retained_checkpoint_chain_covers_exact_mcap_bytes_through_the_sealed_record() {
    let archive = decode_native_archive(
        ORIGINAL,
        NativeArchiveLimits {
            max_archive_bytes: 2_097_152,
            max_decoded_bytes: 2_097_152,
            max_members: 128,
        },
    )
    .unwrap();
    let journal = archive
        .member_by_path(
            "artifacts/sha256/e7/e71d019efce61ca33d9335edaac8dfac0f4ce2f07b7a2958de29d5582344e4e6",
        )
        .unwrap()
        .decoded_bytes();
    let mcap = archive.member_by_path("evidence/streams/fd19269eb698bc6df47447069efdde1f555de1e79634962c9bc738a492000655.mcap").unwrap().decoded_bytes();
    let result = verify_app_checkpoint_journal(journal, mcap, &head(), 1024, 4).unwrap();
    assert_eq!(result.record_count(), 4);
    assert_eq!(result.mcap_bytes(), 1_463_185);
    assert_eq!(result.final_checkpoint_sha256(), &head());
    assert_eq!(format!("{result:?}"), "AppCheckpointJournal([REDACTED])");
    assert!(verify_app_checkpoint_journal(journal, mcap, &head(), 1024, 3).is_err());
    assert!(verify_app_checkpoint_journal(journal, mcap, &head(), 907, 4).is_err());
    assert!(
        verify_app_checkpoint_journal(journal, &mcap[..mcap.len() - 1], &head(), 1024, 4).is_err()
    );
    assert!(verify_app_checkpoint_journal(journal, mcap, &[0; 32], 1024, 4).is_err());
    for offset in [0, 8, 12, 36, 37, 69, 101, 133, 165, 197, 229, 907] {
        let mut corrupt = journal.to_vec();
        corrupt[offset] ^= 1;
        assert!(
            verify_app_checkpoint_journal(&corrupt, mcap, &head(), 1024, 4).is_err(),
            "offset {offset}"
        );
    }
    // Repaired checksums and a newly declared head cannot hide invalid native
    // sequence, contiguous ranges, transaction bytes, scope or seal placement.
    // These are synthetic adversarial journals, never producer publications.
    for (record, field, byte) in [
        (0, 0, 2),   // first sequence must be one
        (1, 8, 0),   // second range no longer starts at the prior end
        (3, 16, 0),  // final range no longer covers the complete MCAP
        (0, 24, 1),  // early seal
        (3, 24, 0),  // missing final seal
        (1, 25, 0),  // changed recorded scope
        (0, 121, 0), // transaction hash differs from original bytes
    ] {
        let mut altered = journal.to_vec();
        let offset = 8 + 225 * record + 4 + field;
        assert_ne!(altered[offset], byte);
        altered[offset] = byte;
        let declared_head = rechain(&mut altered);
        assert!(
            verify_app_checkpoint_journal(&altered, mcap, &declared_head, 1024, 4).is_err(),
            "record {record}, field {field}"
        );
    }
}

fn rechain(journal: &mut [u8]) -> [u8; 32] {
    let mut previous = [0; 32];
    for record in journal[8..].chunks_exact_mut(225) {
        let body = &mut record[4..221];
        body[153..185].copy_from_slice(&previous);
        let mut hash = Sha256::new();
        hash.update(b"homewalk-mcap-checkpoint-v1\0");
        hash.update(&body[..185]);
        previous = hash.finalize().into();
        body[185..217].copy_from_slice(&previous);
        let crc = crc32fast::hash(body);
        record[221..].copy_from_slice(&crc.to_le_bytes());
    }
    previous
}
