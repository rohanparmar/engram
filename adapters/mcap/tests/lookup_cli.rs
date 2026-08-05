#![cfg(unix)]

use std::path::Path;
use std::process::Command;

const EXACT_LOG_TIME_NS: &str = "1700000000000000101";

#[test]
fn lookup_prints_the_file_receipt_and_every_exact_log_time_match() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");

    let lookup = || {
        Command::new(env!("CARGO_BIN_EXE_engram-mcap"))
            .arg("lookup")
            .arg(&fixture_root)
            .arg("synthetic-two-channel.mcap")
            .arg(EXACT_LOG_TIME_NS)
            .output()
            .expect("run exact MCAP lookup")
    };

    let first = lookup();
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(first.stderr.is_empty());

    let expected = concat!(
        "file file_bytes=857 byte_integrity_sha256=24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187\n",
        "message message_ordinal=0 channel_message_ordinal=0 channel_id=1 sequence=10 log_time_ns=1700000000000000101 publish_time_ns=1700000000000000001 data_bytes=32 data_byte_sha256=7154ec6bd751e4235cef15e43c47a6992f59ec536fb65982a307c72fa7a55f4e\n",
        "message message_ordinal=2 channel_message_ordinal=1 channel_id=1 sequence=11 log_time_ns=1700000000000000101 publish_time_ns=1700000000000000102 data_bytes=32 data_byte_sha256=c80910684e5e9d807753fa431d389ec41b8d88e207f0e63a87b33cf14aed7c76\n",
    );
    assert_eq!(
        String::from_utf8(first.stdout).expect("UTF-8 stdout"),
        expected
    );

    let second = lookup();
    assert!(second.status.success());
    assert!(second.stderr.is_empty());
    assert_eq!(
        String::from_utf8(second.stdout).expect("UTF-8 stdout"),
        expected
    );
}
