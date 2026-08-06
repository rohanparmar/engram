#![forbid(unsafe_code)]

use std::error::Error;
use std::io::{Error as IoError, ErrorKind};
use std::process::ExitCode;

use ed25519_dalek::VerifyingKey;
use engram_core::event::{
    decode_and_validate, EventSchemaRegistration, PayloadResourceLimits, PayloadValidationError,
};
use engram_core::proto::EvidenceObject;
use engram_core::signature::verify;
use engram_ledger::{AppendOutcome, EdgeLedger, LedgerEvent};
use prost::Message;

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const KEY_ID: [u8; 16] = [
    0x6c, 0x31, 0x04, 0x12, 0x68, 0xf4, 0x71, 0x60, 0x9c, 0x79, 0xf5, 0xf2, 0xdb, 0xcc, 0x38, 0xe4,
];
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

    let schemas = [EventSchemaRegistration {
        event_type: "engram.evidence.image.observed",
        payload_type_url: "type.googleapis.com/engram.v1.EvidenceObject",
        schema_version: "draft-0001",
        validator: validate_payload,
    }];
    let validated = decode_and_validate(GOLDEN_WIRE, schemas.as_slice())?;
    let verifying_key = VerifyingKey::from_bytes(&TEST_PUBLIC_KEY)?;
    verify(&validated, &KEY_ID, &verifying_key)?;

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

fn validate_payload(
    wire: &[u8],
    _limits: PayloadResourceLimits,
) -> Result<(), PayloadValidationError> {
    EvidenceObject::decode(wire)
        .map(|_| ())
        .map_err(|_| PayloadValidationError::Malformed)
}

fn invalid(message: &'static str) -> IoError {
    IoError::new(ErrorKind::InvalidInput, message)
}
