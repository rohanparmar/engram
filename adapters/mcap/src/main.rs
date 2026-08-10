#![forbid(unsafe_code)]

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::process::ExitCode;

use engram_mcap_adapter::{index_file, AdapterByteSha256, IndexLimits};

const USAGE: &str =
    "usage: engram-mcap lookup <allowlist-root> <relative-path> <exact-log-time-ns>";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut arguments = std::env::args_os();
    let _program = arguments.next();
    if arguments.next().as_deref() != Some(OsStr::new("lookup")) {
        return Err(USAGE.to_owned());
    }

    let allowlist_root = arguments.next().ok_or_else(|| USAGE.to_owned())?;
    let relative_path = arguments.next().ok_or_else(|| USAGE.to_owned())?;
    let exact_log_time_ns = arguments
        .next()
        .and_then(|value| value.into_string().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| "exact log time must be an unsigned 64-bit integer".to_owned())?;
    if arguments.next().is_some() {
        return Err(USAGE.to_owned());
    }

    let index = index_file(
        allowlist_root.as_ref(),
        relative_path.as_ref(),
        None,
        &prototype_limits(),
    )
    .map_err(|error| error.to_string())?;

    println!(
        "file file_bytes={} byte_integrity_sha256={}",
        index.file_bytes,
        receipt_hex(index.byte_integrity_sha256)
    );
    for message in index
        .messages
        .iter()
        .filter(|message| message.log_time_ns == exact_log_time_ns)
    {
        println!(
            "message message_ordinal={} channel_message_ordinal={} channel_id={} sequence={} log_time_ns={} publish_time_ns={} data_bytes={} data_byte_sha256={}",
            message.message_ordinal,
            message.channel_message_ordinal,
            message.channel_id,
            message.sequence,
            message.log_time_ns,
            message.publish_time_ns,
            message.data_bytes,
            receipt_hex(message.data_byte_sha256)
        );
    }

    Ok(())
}

fn receipt_hex(receipt: AdapterByteSha256) -> String {
    let mut encoded = String::with_capacity(64);
    for byte in receipt.as_bytes() {
        write!(&mut encoded, "{byte:02x}").expect("writing to a String cannot fail");
    }
    encoded
}

// Deliberately local prototype budgets, not M1 production defaults. The M1
// resource-policy decision remains open, so every budget stays explicit here.
fn prototype_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 64 * 1024 * 1024,
        max_record_bytes: 16 * 1024 * 1024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1024 * 1024,
        max_total_decoded_chunk_bytes: 256 * 1024 * 1024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1024 * 1024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1024 * 1024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1024 * 1024,
        max_string_bytes: 64 * 1024,
        max_attachment_records: 1_024,
    }
}
