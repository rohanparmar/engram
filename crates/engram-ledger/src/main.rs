#![forbid(unsafe_code)]

use std::error::Error;
use std::io::{Error as IoError, ErrorKind};
use std::process::ExitCode;

use ed25519_dalek::VerifyingKey;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::signature::{verify, KeyValidity, VerificationKeyRecord};
use engram_ledger::{AppendOutcome, EdgeLedger, LedgerEvent};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const TEST_PUBLIC_KEY: [u8; 32] = [
    0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
    0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
];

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
    let verifying_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY)?;
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)?;
    let validated = verify(
        validated,
        &VerificationKeyRecord::new(&verifying_key, validity),
    )?;

    let event = validated.event();
    let source_sequence = event
        .source_sequence
        .ok_or_else(|| invalid("fixture lacks source_sequence"))?;
    let mut ledger = EdgeLedger::open(database)?;
    let outcome = ledger.append(LedgerEvent {
        event_id: &event.event_id,
        robot_id: &event.robot_id,
        robot_boot_id: &event.robot_boot_id,
        source_sequence,
        protobuf: validated.original_wire(),
    })?;
    let replay = ledger.read_boot(&event.robot_id, &event.robot_boot_id, None)?;
    let outcome = match outcome {
        AppendOutcome::Accepted => "ACCEPTED",
        AppendOutcome::Duplicate => "DUPLICATE",
    };
    Ok(format!(
        "append={outcome} stored={} source_sequence={source_sequence}",
        replay.events.len()
    ))
}

fn invalid(message: &'static str) -> IoError {
    IoError::new(ErrorKind::InvalidInput, message)
}
