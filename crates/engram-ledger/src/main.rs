#![forbid(unsafe_code)]

use std::error::Error;
use std::io::{Error as IoError, ErrorKind};
use std::process::ExitCode;

use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_ledger::{EdgeLedger, LocalCandidateAppendOutcome};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));

fn main() -> ExitCode {
    match run() {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<String, Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let database = arguments
        .next()
        .ok_or_else(|| invalid("missing SQLite path"))?;
    if arguments.next().is_some() {
        return Err(invalid("usage: engram-ledger-demo <sqlite-path>").into());
    }

    let schemas = [evidence_object_schema_registration()];
    let validated = decode_and_validate(GOLDEN_WIRE, schemas.as_slice())?;
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into())?;
    let matched = policy.evaluate(validated)?;

    let event = matched.event();
    let source_sequence = event
        .source_sequence
        .ok_or_else(|| invalid("fixture lacks source_sequence"))?;
    let robot_id = event.robot_id.clone();
    let robot_boot_id = event.robot_boot_id.clone();
    let mut ledger = EdgeLedger::open_local_candidate(database, &policy)?;
    let outcome = ledger.append_local_candidate(matched)?;
    let replay = ledger.read_boot(&robot_id, &robot_boot_id, None)?;
    let outcome = match outcome {
        LocalCandidateAppendOutcome::Accepted(_) => "ACCEPTED",
        LocalCandidateAppendOutcome::Duplicate(_) => "DUPLICATE",
    };
    Ok(format!(
        "append={outcome} scope=LOCAL_DEVELOPMENT_ONLY stored={} source_sequence={source_sequence}",
        replay.events.len()
    ))
}

fn invalid(message: &'static str) -> IoError {
    IoError::new(ErrorKind::InvalidInput, message)
}
