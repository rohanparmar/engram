#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::env;
use std::fs::File;
use std::io::Read;
use std::process::ExitCode;

use ed25519_dalek::VerifyingKey;
use engram_core::event::{
    decode_and_validate, evidence_object_schema_registration, EventSchemaRegistration,
    MAX_EVENT_ENVELOPE_BYTES,
};
use engram_core::signature::{
    verify, IntegrityVerifiedEventEnvelope, KeyValidity, VerificationKeyRecord,
};
use engram_core::source_admission::{
    SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use engram_ledger::{AdmissionScope, EdgeLedger, LocalCandidateAppendOutcome, StoredEvent};
use serde_json::{json, Value};

const FIXTURE_PUBLIC_KEY: [u8; 32] = [
    0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
    0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
];
const SOURCE_POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));

fn main() -> ExitCode {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match run(&arguments) {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "{}",
                json!({"error": {"code": error.code, "message": error.message}})
            );
            ExitCode::from(error.exit_code)
        }
    }
}

fn run(arguments: &[String]) -> Result<Value, CliError> {
    match arguments {
        [command, rest @ ..] if command == "ingest" => ingest(rest),
        [event, command, rest @ ..] if event == "event" && command == "verify" => {
            verify_event(rest)
        }
        [event, command, rest @ ..] if event == "event" && command == "get" => get_event(rest),
        [command, rest @ ..] if command == "replay" => replay(rest),
        _ => Err(CliError::usage(
            "expected ingest, event verify, event get, or replay",
        )),
    }
}

fn verify_event(arguments: &[String]) -> Result<Value, CliError> {
    let options = parse_options(arguments, &["--event"])?;
    let event = read_verified(required(&options, "--event")?)?;
    Ok(json!({
        "command": "event.verify",
        "content_hash": hex(&event.event().content_hash),
        "event_id": uuid(&event.event().event_id)?,
        "status": "VERIFIED",
    }))
}

fn ingest(arguments: &[String]) -> Result<Value, CliError> {
    let options = parse_options(arguments, &["--db", "--event"])?;
    let policy = SourceAdmissionPolicySnapshot::compile(SOURCE_POLICY.into()).map_err(|_| {
        CliError::operation(
            "SOURCE_POLICY_INVALID",
            "local source-policy candidate is invalid",
        )
    })?;
    let event = read_matched(required(&options, "--event")?, &policy)?;
    let envelope = event.event();
    let _source_sequence = robot_sequence(envelope.source_sequence)?;
    let event_id = envelope.event_id.clone();
    let mut ledger = EdgeLedger::open_local_candidate(required(&options, "--db")?, &policy)
        .map_err(|_| CliError::operation("LEDGER_OPEN_FAILED", "could not open edge ledger"))?;
    let outcome = ledger
        .append_local_candidate(event)
        .map_err(|_| CliError::operation("LEDGER_APPEND_FAILED", "could not append event"))?;
    let (status, accepted, duplicate) = match outcome {
        LocalCandidateAppendOutcome::Accepted(_) => ("ACCEPTED", "1", "0"),
        LocalCandidateAppendOutcome::Duplicate(_) => ("DUPLICATE", "0", "1"),
    };

    Ok(json!({
        "accepted": accepted,
        "admission_scope": AdmissionScope::LocalDevelopmentOnly.as_str(),
        "command": "ingest",
        "duplicate": duplicate,
        "event_id": uuid(&event_id)?,
        "rejected": "0",
        "status": status,
    }))
}

fn get_event(arguments: &[String]) -> Result<Value, CliError> {
    let options = parse_options(
        arguments,
        &["--db", "--robot-id", "--boot-id", "--sequence"],
    )?;
    let robot_id = parse_uuid(required(&options, "--robot-id")?)?;
    let robot_boot_id = parse_uuid(required(&options, "--boot-id")?)?;
    let sequence = parse_sequence(required(&options, "--sequence")?)?;
    let ledger = EdgeLedger::open(required(&options, "--db")?)
        .map_err(|_| CliError::operation("LEDGER_OPEN_FAILED", "could not open edge ledger"))?;

    // ponytail: scan one boot until the ledger exposes an exact indexed read seam.
    let stored = ledger
        .read_boot(&robot_id, &robot_boot_id, None)
        .map_err(|_| CliError::operation("LEDGER_READ_FAILED", "could not read edge ledger"))?
        .events
        .into_iter()
        .find(|event| event.source_sequence == sequence)
        .ok_or_else(|| CliError::operation("EVENT_NOT_FOUND", "event was not found"))?;
    let event = verified_stored(&stored)?;

    Ok(json!({
        "command": "event.get",
        "event": event_json(&event, stored.admission_scope)?,
        "status": "FOUND",
    }))
}

fn replay(arguments: &[String]) -> Result<Value, CliError> {
    let options = parse_options(
        arguments,
        &["--db", "--robot-id", "--boot-id", "--after-sequence"],
    )?;
    let robot_id = parse_uuid(required(&options, "--robot-id")?)?;
    let robot_boot_id = parse_uuid(required(&options, "--boot-id")?)?;
    let after_sequence = options
        .get("--after-sequence")
        .map(|value| parse_sequence(value))
        .transpose()?;
    let ledger = EdgeLedger::open(required(&options, "--db")?)
        .map_err(|_| CliError::operation("LEDGER_OPEN_FAILED", "could not open edge ledger"))?;
    let replay = ledger
        .read_boot(&robot_id, &robot_boot_id, after_sequence)
        .map_err(|_| CliError::operation("LEDGER_READ_FAILED", "could not read edge ledger"))?;
    let events = replay
        .events
        .iter()
        .map(|stored| {
            verified_stored(stored).and_then(|event| event_json(&event, stored.admission_scope))
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(json!({
        "checkpoint": replay.checkpoint.map(|value| value.to_string()),
        "command": "replay",
        "count": events.len().to_string(),
        "events": events,
        "robot_boot_id": uuid(&robot_boot_id)?,
        "robot_id": uuid(&robot_id)?,
        "status": "OK",
    }))
}

fn read_verified(path: &str) -> Result<IntegrityVerifiedEventEnvelope, CliError> {
    let wire = read_wire(path)?;
    verified_wire(&wire)
}

fn read_matched(
    path: &str,
    policy: &SourceAdmissionPolicySnapshot,
) -> Result<SourcePolicyMatchedEventEnvelope, CliError> {
    let wire = read_wire(path)?;
    let validated = decode_and_validate(&wire, registry().as_slice()).map_err(|_| {
        CliError::operation("EVENT_SCHEMA_INVALID", "event failed schema validation")
    })?;
    policy.evaluate(validated).map_err(|_| {
        CliError::operation(
            "EVENT_SOURCE_POLICY_REJECTED",
            "event failed source-policy admission",
        )
    })
}

fn read_wire(path: &str) -> Result<Vec<u8>, CliError> {
    let file = File::open(path)
        .map_err(|_| CliError::operation("EVENT_READ_FAILED", "could not read event file"))?;
    let limit = u64::try_from(MAX_EVENT_ENVELOPE_BYTES).expect("the envelope limit fits u64") + 1;
    let mut wire = Vec::new();
    file.take(limit)
        .read_to_end(&mut wire)
        .map_err(|_| CliError::operation("EVENT_READ_FAILED", "could not read event file"))?;
    if wire.len() > MAX_EVENT_ENVELOPE_BYTES {
        return Err(CliError::operation(
            "EVENT_TOO_LARGE",
            "event exceeds maximum size",
        ));
    }
    Ok(wire)
}

fn verified_stored(stored: &StoredEvent) -> Result<IntegrityVerifiedEventEnvelope, CliError> {
    let event = verified_wire(&stored.protobuf)?;
    let envelope = event.event();
    if envelope.event_id != stored.event_id
        || envelope.robot_id != stored.robot_id
        || envelope.robot_boot_id != stored.robot_boot_id
        || envelope.source_sequence != Some(stored.source_sequence)
    {
        return Err(CliError::operation(
            "LEDGER_IDENTITY_MISMATCH",
            "stored index does not match event envelope",
        ));
    }
    Ok(event)
}

fn verified_wire(wire: &[u8]) -> Result<IntegrityVerifiedEventEnvelope, CliError> {
    let event = decode_and_validate(wire, registry().as_slice()).map_err(|_| {
        CliError::operation("EVENT_SCHEMA_INVALID", "event failed schema validation")
    })?;
    let verifying_key = VerifyingKey::from_bytes(&FIXTURE_PUBLIC_KEY)
        .expect("the embedded prototype fixture key is valid");
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)
        .expect("the embedded fixture key interval is valid");
    let event =
        verify(event, &VerificationKeyRecord::new(&verifying_key, validity)).map_err(|_| {
            CliError::operation(
                "EVENT_INTEGRITY_INVALID",
                "event failed integrity verification",
            )
        })?;
    Ok(event)
}

fn event_json(
    event: &IntegrityVerifiedEventEnvelope,
    admission_scope: AdmissionScope,
) -> Result<Value, CliError> {
    let envelope = event.event();
    Ok(json!({
        "admission_scope": admission_scope.as_str(),
        "content_hash": hex(&envelope.content_hash),
        "event_id": uuid(&envelope.event_id)?,
        "event_type": envelope.event_type,
        "observed_at": timestamp_json(envelope.observed_at.as_ref())?,
        "recorded_at": timestamp_json(envelope.recorded_at.as_ref())?,
        "robot_boot_id": uuid(&envelope.robot_boot_id)?,
        "robot_id": uuid(&envelope.robot_id)?,
        "schema_version": envelope.schema_version,
        "source_sequence": robot_sequence(envelope.source_sequence)?.to_string(),
    }))
}

fn timestamp_json(timestamp: Option<&prost_types::Timestamp>) -> Result<Value, CliError> {
    let timestamp = timestamp
        .ok_or_else(|| CliError::operation("EVENT_SCHEMA_INVALID", "event timestamp is missing"))?;
    Ok(json!({
        "nanos": timestamp.nanos.to_string(),
        "seconds": timestamp.seconds.to_string(),
    }))
}

fn registry() -> [EventSchemaRegistration<'static>; 1] {
    [evidence_object_schema_registration()]
}

fn parse_options(
    arguments: &[String],
    allowed: &[&str],
) -> Result<BTreeMap<String, String>, CliError> {
    if !arguments.len().is_multiple_of(2) {
        return Err(CliError::usage("every option requires a value"));
    }
    let mut options = BTreeMap::new();
    for pair in arguments.chunks_exact(2) {
        if !allowed.contains(&pair[0].as_str()) {
            return Err(CliError::usage("unknown option"));
        }
        if options.insert(pair[0].clone(), pair[1].clone()).is_some() {
            return Err(CliError::usage("duplicate option"));
        }
    }
    Ok(options)
}

fn required<'a>(options: &'a BTreeMap<String, String>, name: &str) -> Result<&'a str, CliError> {
    options
        .get(name)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| CliError::usage("required option is missing"))
}

fn parse_sequence(value: &str) -> Result<u64, CliError> {
    value
        .parse()
        .map_err(|_| CliError::usage("sequence must be an unsigned decimal integer"))
}

fn robot_sequence(value: Option<u64>) -> Result<u64, CliError> {
    value.ok_or_else(|| {
        CliError::operation("EVENT_SCHEMA_INVALID", "event is not from a robot boot")
    })
}

fn parse_uuid(value: &str) -> Result<[u8; 16], CliError> {
    let bytes = value.as_bytes();
    if !value.is_ascii()
        || bytes.len() != 36
        || [8, 13, 18, 23].iter().any(|&index| bytes[index] != b'-')
    {
        return Err(CliError::usage("ID must be a canonical UUID"));
    }
    let compact = value.replace('-', "");
    if compact.len() != 32 || !compact.as_bytes().iter().all(u8::is_ascii_hexdigit) {
        return Err(CliError::usage("ID must be a canonical UUID"));
    }
    let mut output = [0_u8; 16];
    for (index, byte) in output.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&compact[index * 2..index * 2 + 2], 16)
            .map_err(|_| CliError::usage("ID must be a canonical UUID"))?;
    }
    Ok(output)
}

fn uuid(value: &[u8]) -> Result<String, CliError> {
    let value: &[u8; 16] = value
        .try_into()
        .map_err(|_| CliError::operation("EVENT_SCHEMA_INVALID", "event ID is not a UUID"))?;
    Ok(format!(
        "{}-{}-{}-{}-{}",
        hex(&value[..4]),
        hex(&value[4..6]),
        hex(&value[6..8]),
        hex(&value[8..10]),
        hex(&value[10..])
    ))
}

fn hex(value: &[u8]) -> String {
    use std::fmt::Write;

    value.iter().fold(
        String::with_capacity(value.len() * 2),
        |mut output, byte| {
            write!(output, "{byte:02x}").expect("writing to a String cannot fail");
            output
        },
    )
}

#[derive(Debug)]
struct CliError {
    code: &'static str,
    message: &'static str,
    exit_code: u8,
}

impl CliError {
    const fn usage(message: &'static str) -> Self {
        Self {
            code: "INVALID_ARGUMENT",
            message,
            exit_code: 2,
        }
    }

    const fn operation(code: &'static str, message: &'static str) -> Self {
        Self {
            code,
            message,
            exit_code: 1,
        }
    }
}
