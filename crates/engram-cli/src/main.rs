#![forbid(unsafe_code)]

mod commands;
mod scope;

use std::collections::BTreeMap;
use std::env;
use std::path::Path;
use std::process::ExitCode;

use chrono::{DateTime, FixedOffset};
use ed25519_dalek::SigningKey;
use engram_cli::{read as read_input, InputError, InputKind};
use engram_core::event::{
    decode_and_validate, evidence_object_schema_registration, EventSchemaRegistration,
};
use engram_core::proto::{AppendEventsRequest, Compression, EventEnvelope};
use engram_core::source_admission::{
    SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use engram_hub::append::{
    draft_batch_hash, validate_append_call, AppendCall, AppendEventResult, AppendEvents,
    AppendReply, AppendStatus, EdgeEventBatchSink,
};
use engram_ledger::{AdmissionScope, EdgeLedger, LedgerError, StoredEvent};
use engram_projection_engine::{
    rebuild_beliefs, RebuildError, RebuildPoint, RebuildReport, RebuildRequest,
};
use serde_json::{json, Value};
use tokio_postgres::NoTls;

use commands::rebuild::{
    rebuild_beliefs_verify_help, run_rebuild_beliefs_verify, RebuildCommandOperationError,
    RebuildCommandResult, RebuildOutputMode, RebuildVerification,
};
use engram_cli::correction::{
    apply_local_correction, correct_memory_help, run_correct_memory, CorrectionCommandResult,
    CorrectionOutputMode,
};
use scope::LocalScope;

const SOURCE_POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));

#[tokio::main]
async fn main() -> ExitCode {
    let Ok(raw_arguments) = env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<_>, _>>()
    else {
        return render_error(&CliError::usage("arguments must be valid UTF-8"));
    };
    if let [cmd, rest @ ..] = raw_arguments.as_slice() {
        let sibling = match cmd.as_str() {
            "edge" => Some("engramd"),
            "hub" => Some("engram-hub-local"),
            "inspect" => Some("engram-http"),
            _ => None,
        };
        if let Some(binary) = sibling {
            if matches!(rest, [flag] if is_help(flag)) {
                println!(
                    "engram {cmd} runs {binary}. Config and arguments are passed to that service."
                );
                return ExitCode::SUCCESS;
            }
            let path = env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|dir| dir.join(binary)));
            let Some(path) = path else {
                return render_error(&CliError::usage("cannot locate service binary"));
            };
            return launch(std::process::Command::new(path).args(rest));
        }
        if cmd == "demo" {
            let mut proc = std::process::Command::new(
                env::var_os("ENGRAM_PYTHON").unwrap_or_else(|| "python3".into()),
            );
            return launch(proc.args(["-m", "engram_ai.demo"]).args(rest));
        }
    }
    let (mode, arguments) = match OutputMode::extract(&raw_arguments) {
        Ok(parsed) => parsed,
        Err(error) => return render_error(&error),
    };
    if let [correct, memory, rest @ ..] = arguments.as_slice() {
        if correct == "correct" && memory == "memory" && !matches!(rest, [help] if is_help(help)) {
            return run_correction_command(rest, mode).await;
        }
    }
    if let [rebuild, beliefs, verify, rest @ ..] = arguments.as_slice() {
        if rebuild == "rebuild"
            && beliefs == "beliefs"
            && verify == "verify"
            && !matches!(rest, [help] if is_help(help))
        {
            return run_rebuild_command(rest, mode).await;
        }
    }
    match run(&arguments).await {
        Ok(output) => {
            println!("{}", output.render(mode));
            ExitCode::from(output.exit_code)
        }
        Err(error) => render_error(&error),
    }
}

fn launch(command: &mut std::process::Command) -> ExitCode {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = command.exec();
        eprintln!(
            "could not launch {}: {error}",
            command.get_program().to_string_lossy()
        );
        ExitCode::from(127)
    }
    #[cfg(not(unix))]
    {
        match command.status() {
            Ok(s) => ExitCode::from(u8::try_from(s.code().unwrap_or(1)).unwrap_or(1)),
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(127)
            }
        }
    }
}

async fn run(arguments: &[String]) -> Result<CommandOutput, CliError> {
    match arguments {
        [] => Ok(CommandOutput::help(root_help())),
        [help] if is_help(help) => Ok(CommandOutput::help(root_help())),
        [command, help] if command == "ingest" && is_help(help) => {
            Ok(CommandOutput::help(ingest_help()))
        }
        [event, command, help] if event == "event" && command == "verify" && is_help(help) => {
            Ok(CommandOutput::help(verify_help()))
        }
        [event, command, help] if event == "event" && command == "get" && is_help(help) => {
            Ok(CommandOutput::help(get_help()))
        }
        [command, help] if command == "replay" && is_help(help) => {
            Ok(CommandOutput::help(replay_help()))
        }
        [rebuild, beliefs, verify, help]
            if rebuild == "rebuild"
                && beliefs == "beliefs"
                && verify == "verify"
                && is_help(help) =>
        {
            Ok(CommandOutput::help(rebuild_beliefs_verify_help()))
        }
        [correct, memory, help]
            if correct == "correct" && memory == "memory" && is_help(help) =>
        {
            Ok(CommandOutput::help(correct_memory_help()))
        }
        [cmd] if cmd == "version" || cmd == "--version" => {
            let info = engram_version::BuildInfo::current();
            let value = serde_json::from_str(&info.to_json())
                .map_err(|_| CliError::operation("VERSION_INVALID", "build metadata invalid"))?;
            Ok(CommandOutput::new(value, format!("Engram {}", info.build_version)))
        }
        [cmd, flag, peer] if cmd == "version" && flag == "--check-protocol" => {
            let version = engram_version::ensure_protocol_compatible(peer)
                .map_err(|_| CliError { code: "INCOMPATIBLE_PROTOCOL", message: "incompatible protocol version".into(), exit_code: 3 })?;
            Ok(CommandOutput::new(json!({"compatible":true,"protocol":peer}),format!("compatible protocol version: {version}")))
        }
        [cmd, help] if cmd == "init" && is_help(help) => Ok(CommandOutput::help(
            "Usage: engram init --db <sqlite> [--robot-id <uuidv7-or-alias>] [--robot-uuid <existing-wire-id>]"
        )),
        [cmd, rest @ ..] if cmd == "init" => init_local(rest),
        [cmd, help] if cmd == "verify" && is_help(help) => Ok(CommandOutput::help(verify_help())),
        [cmd, rest @ ..] if cmd == "verify" => verify_event(rest),
        [command, rest @ ..] if command == "ingest" => ingest(rest).await,
        [event, command, rest @ ..] if event == "event" && command == "verify" => {
            verify_event(rest)
        }
        [event, command, rest @ ..] if event == "event" && command == "get" => get_event(rest),
        [command, rest @ ..] if command == "replay" => replay(rest),
        _ => Err(CliError::usage(
            "expected ingest, event verify, event get, replay, rebuild beliefs verify, correct memory, or --help",
        )),
    }
}

fn init_local(args: &[String]) -> Result<CommandOutput, CliError> {
    use engram_ledger::embedded::{alias_key, open, resolve_robot};

    let options = parse_options(args, &["--db", "--robot-id", "--robot-uuid"])?;
    let path = required(&options, "--db")?;
    let name = options
        .get("--robot-id")
        .map_or("robot-default", String::as_str);
    let alias = alias_key(name);
    if alias.is_none() || uuid::Uuid::parse_str(name).is_ok() {
        parse_uuid(name)?;
    }
    let binding = if let Some(wire) = options.get("--robot-uuid") {
        parse_uuid(wire)?;
        Some((
            alias.ok_or_else(|| CliError::usage("invalid robot alias"))?,
            wire,
        ))
    } else {
        None
    };
    EdgeLedger::open(path).map_err(|_| {
        CliError::operation("LEDGER_OPEN_FAILED", "could not initialize edge ledger")
    })?;
    let db = open(Some(&scope::alias_path(Path::new(path)))).map_err(|_| {
        CliError::operation("LEDGER_OPEN_FAILED", "could not initialize robot aliases")
    })?;
    if let Some((alias, wire)) = binding {
        db.execute(
            "INSERT INTO kernel_alias(alias,robot) VALUES (?1,?2) ON CONFLICT(alias) DO NOTHING",
            rusqlite::params![alias, wire],
        )
        .map_err(|_| CliError::usage("conflicting robot alias"))?;
    }
    let id =
        resolve_robot(&db, name, true).map_err(|_| CliError::usage("invalid robot identity"))?;
    if options
        .get("--robot-uuid")
        .is_some_and(|wire| *wire != id.to_string())
    {
        return Err(CliError::usage("conflicting robot alias"));
    }
    Ok(CommandOutput::new(
        json!({"database":path,"robot_id":name,"robot_uuid":id.to_string()}),
        format!("Initialized {path} for {name} ({id})"),
    ))
}

async fn run_correction_command(arguments: &[String], mode: OutputMode) -> ExitCode {
    let result = run_correct_memory(
        arguments,
        match mode {
            OutputMode::Human => CorrectionOutputMode::Human,
            OutputMode::Json => CorrectionOutputMode::Json,
        },
        |name| env::var_os(name),
        apply_local_correction,
    )
    .await;
    render_correction_result(&result)
}

fn render_correction_result(result: &CorrectionCommandResult) -> ExitCode {
    if let Some(output) = result.stdout() {
        println!("{output}");
    }
    if let Some(error) = result.stderr() {
        eprintln!("{error}");
    }
    ExitCode::from(result.exit_code())
}

async fn run_rebuild_command(arguments: &[String], mode: OutputMode) -> ExitCode {
    let result = run_rebuild_beliefs_verify(
        arguments,
        match mode {
            OutputMode::Human => RebuildOutputMode::Human,
            OutputMode::Json => RebuildOutputMode::Json,
        },
        |name| env::var_os(name),
        |request| async move {
            let (mut client, connection) = tokio_postgres::connect(request.database_url(), NoTls)
                .await
                .map_err(|_| RebuildCommandOperationError::Database)?;
            tokio::spawn(async move {
                let _ = connection.await;
            });
            let point = request
                .recorded_through()
                .map_or(RebuildPoint::Current, RebuildPoint::RecordedThrough);
            let rebuild_request = RebuildRequest::new(request.context().clone(), point);
            let signing_key = SigningKey::from_bytes(request.signing_seed());
            let report = rebuild_beliefs(&mut client, &rebuild_request, &signing_key)
                .await
                .map_err(rebuild_command_error)?;
            match report.report() {
                RebuildReport::Verified(verified) => match verified.disposition() {
                    engram_projection_engine::RebuildDisposition::VerifiedCurrent => {
                        RebuildVerification::verified_current(
                            report.signed_wire_v1().to_vec(),
                            verified.checked_belief_count(),
                        )
                    }
                    engram_projection_engine::RebuildDisposition::VerifiedHistorical => {
                        RebuildVerification::verified_historical(
                            report.signed_wire_v1().to_vec(),
                            verified.checked_belief_count(),
                        )
                    }
                    engram_projection_engine::RebuildDisposition::Diverged => {
                        Err(RebuildCommandOperationError::InvalidResult)
                    }
                },
                RebuildReport::Diverged(diverged) => RebuildVerification::diverged(
                    report.signed_wire_v1().to_vec(),
                    diverged.checked_belief_count(),
                    diverged.first_divergence().belief_id(),
                ),
            }
        },
    )
    .await;
    render_rebuild_result(&result)
}

const fn rebuild_command_error(error: RebuildError) -> RebuildCommandOperationError {
    match error {
        RebuildError::InvalidRequest => RebuildCommandOperationError::InvalidRequest,
        RebuildError::InputLimitExceeded => RebuildCommandOperationError::InputLimitExceeded,
        RebuildError::ImmutableInputUnavailable => RebuildCommandOperationError::NotFound,
        RebuildError::Projection => RebuildCommandOperationError::Projection,
        RebuildError::Database => RebuildCommandOperationError::Database,
        RebuildError::InvalidStoredState => RebuildCommandOperationError::InvalidStoredState,
        RebuildError::Signing => RebuildCommandOperationError::Signing,
        RebuildError::InvalidSignature => RebuildCommandOperationError::InvalidResult,
    }
}

fn render_rebuild_result(result: &RebuildCommandResult) -> ExitCode {
    if let Some(output) = result.stdout() {
        println!("{output}");
    }
    if let Some(error) = result.stderr() {
        eprintln!("{error}");
    }
    ExitCode::from(result.exit_code())
}

async fn ingest(arguments: &[String]) -> Result<CommandOutput, CliError> {
    let options = parse_options(
        arguments,
        &[
            "--db",
            "--scope",
            "--event",
            "--protobuf-batch",
            "--jsonl",
            "--mcap",
        ],
    )?;
    let database = required(&options, "--db")?;
    let scope = LocalScope::load(
        Path::new(required(&options, "--scope")?),
        Path::new(required(&options, "--db")?),
    )
    .map_err(|error| CliError::operation("LOCAL_SCOPE_INVALID", error.to_string()))?;
    let (kind, input_path) = exactly_one_input(&options)?;
    let parsed = read_input(kind, Path::new(input_path))
        .map_err(|error| CliError::operation("INGEST_INPUT_INVALID", error.to_string()))?;
    let call = append_call(parsed.request, parsed.event_wires, &scope)?;
    validate_append_call(scope.trusted(), &call)
        .map_err(|error| CliError::operation("APPEND_INPUT_INVALID", error.to_string()))?;

    let policy = local_policy()?;
    let ledger = EdgeLedger::open_local_candidate(database, &policy)
        .map_err(|_| CliError::operation("LEDGER_OPEN_FAILED", "could not open edge ledger"))?;
    let sink = EdgeEventBatchSink::new(ledger, registry().into(), policy).map_err(|_| {
        CliError::operation(
            "APPEND_CONFIGURATION_INVALID",
            "append configuration is invalid",
        )
    })?;
    let append = AppendEvents::new(sink);
    let reply = append
        .append(scope.trusted(), call)
        .await
        .map_err(|error| CliError::operation("APPEND_FAILED", error.to_string()))?;
    Ok(ingest_output(&reply))
}

fn append_call(
    request: Option<AppendEventsRequest>,
    event_wires: Vec<Vec<u8>>,
    scope: &LocalScope,
) -> Result<AppendCall, CliError> {
    if let Some(request) = request {
        if request.robot_boot_id.as_slice() != scope.robot_boot_id().as_bytes() {
            return Err(CliError::operation(
                "BATCH_SCOPE_MISMATCH",
                "Protobuf batch does not match local scope",
            ));
        }
        return Ok(AppendCall {
            request_context: request.context,
            robot_boot_id: request.robot_boot_id,
            event_wires: request.event_wires,
            compression: request.compression,
            batch_hash: request.batch_hash,
        });
    }
    if event_wires.is_empty() {
        return Err(CliError::operation(
            "INGEST_INPUT_INVALID",
            "event input is empty",
        ));
    }
    Ok(AppendCall {
        request_context: Some(scope.request_context()),
        robot_boot_id: scope.robot_boot_id().as_bytes().to_vec(),
        batch_hash: draft_batch_hash(&event_wires).to_vec(),
        event_wires,
        compression: Compression::None as i32,
    })
}

fn ingest_output(reply: &AppendReply) -> CommandOutput {
    let mut accepted = 0_u64;
    let mut duplicate = 0_u64;
    let mut rejected = 0_u64;
    let mut quarantined = 0_u64;
    let mut retryable_error = 0_u64;
    for result in &reply.results {
        match result.status {
            AppendStatus::Accepted => accepted += 1,
            AppendStatus::Duplicate => duplicate += 1,
            AppendStatus::Rejected => rejected += 1,
            AppendStatus::Quarantined => quarantined += 1,
            AppendStatus::RetryableError => retryable_error += 1,
        }
    }
    let results = reply
        .results
        .iter()
        .map(append_result_json)
        .collect::<Vec<_>>();
    let highest = reply
        .highest_durable_source_sequence
        .map(|value| value.to_string());
    let status = if retryable_error == 0 {
        "OK"
    } else {
        "RETRYABLE_ERROR"
    };
    let value = json!({
        "accepted": accepted.to_string(),
        "command": "ingest",
        "duplicate": duplicate.to_string(),
        "highest_durable_source_sequence": highest,
        "quarantined": quarantined.to_string(),
        "rejected": rejected.to_string(),
        "results": results,
        "retryable_error": retryable_error.to_string(),
        "status": status,
    });
    let human = format!(
        "ingest complete: accepted={accepted} duplicate={duplicate} rejected={rejected} quarantined={quarantined} retryable_error={retryable_error}"
    );
    CommandOutput::with_exit_code(value, human, u8::from(retryable_error > 0))
}

fn append_result_json(result: &AppendEventResult) -> Value {
    json!({
        "admission_scope": result.admission_scope.as_str(),
        "event_id": result.event_id.map(|value| value.to_string()),
        "reason": result.reason.map(engram_hub::append::AppendReason::as_str),
        "status": result.status.as_str(),
    })
}

fn verify_event(arguments: &[String]) -> Result<CommandOutput, CliError> {
    let options = parse_options(arguments, &["--event"])?;
    let parsed = read_input(InputKind::Event, Path::new(required(&options, "--event")?))
        .map_err(event_input_error)?;
    let wire = parsed
        .event_wires
        .into_iter()
        .next()
        .ok_or_else(|| CliError::operation("EVENT_READ_FAILED", "event input is empty"))?;
    let event = match_policy(&wire, &local_policy()?)?;
    let envelope = event.event();
    let event_id = uuid(&envelope.event_id)?;
    let content_hash = hex(&envelope.content_hash);
    let human = format!("event {event_id} VERIFIED content_hash={content_hash}");
    Ok(CommandOutput::new(
        json!({
            "command": "event.verify",
            "content_hash": content_hash,
            "event_id": event_id,
            "status": "VERIFIED",
        }),
        human,
    ))
}

fn event_input_error(error: InputError) -> CliError {
    match error {
        InputError::InputTooLarge | InputError::EventTooLarge => {
            CliError::operation("EVENT_TOO_LARGE", "event exceeds maximum size")
        }
        InputError::ReadFailed => {
            CliError::operation("EVENT_READ_FAILED", "could not read event file")
        }
        _ => CliError::operation("EVENT_INPUT_INVALID", error.to_string()),
    }
}

fn get_event(arguments: &[String]) -> Result<CommandOutput, CliError> {
    let options = parse_options(arguments, &["--db", "--event-id"])?;
    let event_id = parse_uuid(required(&options, "--event-id")?)?;
    let ledger = EdgeLedger::open(required(&options, "--db")?)
        .map_err(|_| CliError::operation("LEDGER_OPEN_FAILED", "could not open edge ledger"))?;
    let stored = ledger
        .read_event(&event_id)
        .map_err(|_| CliError::operation("LEDGER_READ_FAILED", "could not read edge ledger"))?
        .ok_or_else(|| CliError::operation("EVENT_NOT_FOUND", "event was not found"))?;
    let event = verified_stored(&stored, &local_policy()?)?;
    let rendered = event_json(event.event(), stored.admission_scope)?;
    let sequence = event
        .event()
        .source_sequence
        .map_or_else(|| "none".to_owned(), |value| value.to_string());
    Ok(CommandOutput::new(
        json!({
            "command": "event.get",
            "event": rendered,
            "status": "FOUND",
        }),
        format!(
            "event {} FOUND source_sequence={sequence}",
            uuid(&stored.event_id)?
        ),
    ))
}

fn replay(arguments: &[String]) -> Result<CommandOutput, CliError> {
    let options = parse_options(
        arguments,
        &[
            "--db",
            "--robot-id",
            "--boot-id",
            "--after-sequence",
            "--through-sequence",
            "--at",
        ],
    )?;
    let robot_id = scope::resolve_robot(
        Path::new(required(&options, "--db")?),
        required(&options, "--robot-id")?,
    )
    .map_err(|_| CliError::usage("ID must be a canonical UUIDv7"))?
    .into_bytes();
    let robot_boot_id = parse_uuid(required(&options, "--boot-id")?)?;
    let after_sequence = optional_sequence(&options, "--after-sequence")?;
    let through_sequence = optional_sequence(&options, "--through-sequence")?;
    if after_sequence
        .zip(through_sequence)
        .is_some_and(|(after, through)| after >= through)
    {
        return Err(CliError::usage(
            "through-sequence must be greater than after-sequence",
        ));
    }
    let at = options
        .get("--at")
        .map(|value| parse_rfc3339(value))
        .transpose()?;
    let ledger = EdgeLedger::open(required(&options, "--db")?)
        .map_err(|_| CliError::operation("LEDGER_OPEN_FAILED", "could not open edge ledger"))?;
    let replay = ledger
        .read_boot_bounded(
            &robot_id,
            &robot_boot_id,
            after_sequence,
            through_sequence,
            at,
        )
        .map_err(|error| replay_error(&error))?;
    let policy = local_policy()?;
    let events = replay
        .events
        .iter()
        .map(|stored| {
            verified_stored(stored, &policy)
                .and_then(|event| event_json(event.event(), stored.admission_scope))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let event_count = events.len();
    let checkpoint = if at.is_some() {
        None
    } else {
        replay.checkpoint.map(|value| value.to_string())
    };
    let value = json!({
        "checkpoint": checkpoint,
        "command": "replay",
        "count": event_count.to_string(),
        "events": events,
        "ordering": "SOURCE_SEQUENCE",
        "robot_boot_id": uuid(&robot_boot_id)?,
        "robot_id": uuid(&robot_id)?,
        "status": "OK",
        "time_mode": "RECORD_TIME",
    });
    Ok(CommandOutput::new(
        value,
        format!(
            "replay complete: count={event_count} ordering=SOURCE_SEQUENCE time_mode=RECORD_TIME"
        ),
    ))
}

fn replay_error(error: &LedgerError) -> CliError {
    match error {
        LedgerError::ReplayLimitExceeded => CliError::operation(
            "REPLAY_LIMIT_EXCEEDED",
            "replay exceeds the maximum event count",
        ),
        _ => CliError::operation("LEDGER_READ_FAILED", "could not read edge ledger"),
    }
}

fn parse_rfc3339(value: &str) -> Result<(i64, u32), CliError> {
    let parsed: DateTime<FixedOffset> = DateTime::parse_from_rfc3339(value)
        .map_err(|_| CliError::usage("at must be an RFC3339 timestamp"))?;
    Ok((parsed.timestamp(), parsed.timestamp_subsec_nanos()))
}

fn exactly_one_input(options: &BTreeMap<String, String>) -> Result<(InputKind, &str), CliError> {
    let selected = [
        ("--event", InputKind::Event),
        ("--protobuf-batch", InputKind::ProtobufBatch),
        ("--jsonl", InputKind::JsonLines),
        ("--mcap", InputKind::Mcap),
    ]
    .into_iter()
    .filter_map(|(name, kind)| options.get(name).map(|path| (kind, path.as_str())))
    .collect::<Vec<_>>();
    match selected.as_slice() {
        [(kind, path)] if !path.is_empty() => Ok((*kind, path)),
        _ => Err(CliError::usage(
            "exactly one of --event, --protobuf-batch, --jsonl, or --mcap is required",
        )),
    }
}

fn local_policy() -> Result<SourceAdmissionPolicySnapshot, CliError> {
    SourceAdmissionPolicySnapshot::compile(SOURCE_POLICY.into()).map_err(|_| {
        CliError::operation(
            "SOURCE_POLICY_INVALID",
            "local source-policy candidate is invalid",
        )
    })
}

fn match_policy(
    wire: &[u8],
    policy: &SourceAdmissionPolicySnapshot,
) -> Result<SourcePolicyMatchedEventEnvelope, CliError> {
    let validated = decode_and_validate(wire, registry().as_slice()).map_err(|_| {
        CliError::operation("EVENT_SCHEMA_INVALID", "event failed schema validation")
    })?;
    policy.evaluate(validated).map_err(|_| {
        CliError::operation(
            "EVENT_SOURCE_POLICY_REJECTED",
            "event failed integrity or source-policy admission",
        )
    })
}

fn verified_stored(
    stored: &StoredEvent,
    policy: &SourceAdmissionPolicySnapshot,
) -> Result<SourcePolicyMatchedEventEnvelope, CliError> {
    if stored.policy_snapshot_sha256 != *policy.sha256()
        || stored.policy_epoch != policy.policy_epoch()
    {
        return Err(CliError::operation(
            "LEDGER_POLICY_MISMATCH",
            "stored admission policy does not match the local replay policy",
        ));
    }
    let event = match_policy(&stored.protobuf, policy)?;
    let envelope = event.event();
    let recorded_at_matches = envelope.recorded_at.as_ref().is_some_and(|recorded_at| {
        recorded_at.seconds == stored.recorded_at_seconds
            && u32::try_from(recorded_at.nanos).is_ok_and(|nanos| nanos == stored.recorded_at_nanos)
    });
    if envelope.event_id != stored.event_id
        || envelope.robot_id != stored.robot_id
        || envelope.robot_boot_id != stored.robot_boot_id
        || envelope.source_sequence != Some(stored.source_sequence)
        || envelope.content_hash != stored.content_hash
        || !recorded_at_matches
    {
        return Err(CliError::operation(
            "LEDGER_IDENTITY_MISMATCH",
            "stored index does not match event envelope",
        ));
    }
    Ok(event)
}

fn event_json(event: &EventEnvelope, admission_scope: AdmissionScope) -> Result<Value, CliError> {
    Ok(json!({
        "admission_scope": admission_scope.as_str(),
        "content_hash": hex(&event.content_hash),
        "event_id": uuid(&event.event_id)?,
        "event_type": event.event_type,
        "observed_at": timestamp_json(event.observed_at.as_ref())?,
        "recorded_at": timestamp_json(event.recorded_at.as_ref())?,
        "robot_boot_id": uuid(&event.robot_boot_id)?,
        "robot_id": uuid(&event.robot_id)?,
        "schema_version": event.schema_version,
        "source_sequence": robot_sequence(event.source_sequence)?.to_string(),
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

fn optional_sequence(
    options: &BTreeMap<String, String>,
    name: &str,
) -> Result<Option<u64>, CliError> {
    options
        .get(name)
        .map(|value| parse_sequence(value))
        .transpose()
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
    let parsed = uuid::Uuid::parse_str(value)
        .map_err(|_| CliError::usage("ID must be a canonical UUIDv7"))?;
    if parsed.to_string() != value
        || parsed.get_version_num() != 7
        || parsed.get_variant() != uuid::Variant::RFC4122
    {
        return Err(CliError::usage("ID must be a canonical UUIDv7"));
    }
    Ok(*parsed.as_bytes())
}

fn uuid(value: &[u8]) -> Result<String, CliError> {
    let value: [u8; 16] = value
        .try_into()
        .map_err(|_| CliError::operation("EVENT_SCHEMA_INVALID", "event ID is not a UUID"))?;
    Ok(uuid::Uuid::from_bytes(value).to_string())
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

fn is_help(value: &str) -> bool {
    value == "--help" || value == "-h"
}

fn root_help() -> &'static str {
    "Engram CLI\n\nCommands:\n  version        show build and protocol versions\n  init           initialize a local database and robot alias\n  demo           run the local Python demo\n  edge           run the edge service\n  hub            run the hub service\n  inspect        run the inspector API\n  verify         verify a signed EMP event\n  ingest         append exact event wires from Event, JSONL, Protobuf batch, or MCAP\n  event verify   verify one exact signed EventEnvelope\n  event get      get one immutable event by event ID\n  replay         replay one robot boot in source-sequence order\n  rebuild beliefs verify materialize and compare scoped Beliefs\n  correct memory append a signed non-destructive Claim correction\n\nUse '<command> --help' for command options. Add --json anywhere for stable JSON output."
}

fn ingest_help() -> &'static str {
    "Usage: engram ingest --db <sqlite> --scope <local-scope.json> (--event <pb> | --protobuf-batch <pb> | --jsonl <jsonl> | --mcap <mcap>) [--json]"
}

fn verify_help() -> &'static str {
    "Usage: engram event verify --event <event.pb> [--json]"
}

fn get_help() -> &'static str {
    "Usage: engram event get --db <sqlite> --event-id <uuid> [--json]"
}

fn replay_help() -> &'static str {
    "Usage: engram replay --db <sqlite> --robot-id <uuid> --boot-id <uuid> [--after-sequence <u64>] [--through-sequence <u64>] [--at <RFC3339>] [--json]"
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum OutputMode {
    Human,
    Json,
}

impl OutputMode {
    fn extract(arguments: &[String]) -> Result<(Self, Vec<String>), CliError> {
        let mut mode = Self::Human;
        let mut retained = Vec::with_capacity(arguments.len());
        for argument in arguments {
            if argument == "--json" {
                if mode == Self::Json {
                    return Err(CliError::usage("duplicate --json option"));
                }
                mode = Self::Json;
            } else {
                retained.push(argument.clone());
            }
        }
        Ok((mode, retained))
    }
}

struct CommandOutput {
    json: Value,
    human: String,
    exit_code: u8,
}

impl CommandOutput {
    fn new(json: Value, human: String) -> Self {
        Self::with_exit_code(json, human, 0)
    }

    fn with_exit_code(json: Value, human: String, exit_code: u8) -> Self {
        Self {
            json,
            human,
            exit_code,
        }
    }

    fn help(human: &'static str) -> Self {
        Self::new(json!({"command": "help", "text": human}), human.to_owned())
    }

    fn render(&self, mode: OutputMode) -> String {
        match mode {
            OutputMode::Human => self.human.clone(),
            OutputMode::Json => self.json.to_string(),
        }
    }
}

#[derive(Debug)]
struct CliError {
    code: &'static str,
    message: String,
    exit_code: u8,
}

impl CliError {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            code: "INVALID_ARGUMENT",
            message: message.into(),
            exit_code: 2,
        }
    }

    fn operation(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            exit_code: 1,
        }
    }
}

fn render_error(error: &CliError) -> ExitCode {
    eprintln!(
        "{}",
        json!({"error": {"code": error.code, "message": error.message}})
    );
    ExitCode::from(error.exit_code)
}

#[cfg(test)]
mod tests {
    use super::{ingest_output, replay_error, AppendEventResult, AppendReply};
    use engram_hub::append::{AppendAdmissionScope, AppendReason, AppendStatus};
    use engram_ledger::LedgerError;

    #[test]
    fn retryable_storage_disposition_is_not_reported_as_success() {
        let reply = AppendReply {
            results: vec![AppendEventResult {
                event_id: None,
                status: AppendStatus::RetryableError,
                reason: Some(AppendReason::StorageUnavailable),
                admission_scope: AppendAdmissionScope::LocalDevelopmentOnly,
            }],
            highest_durable_source_sequence: None,
            update_hints: Vec::new(),
            server_time: None,
        };

        let output = ingest_output(&reply);

        assert_eq!(output.exit_code, 1);
        assert_eq!(output.json["status"], "RETRYABLE_ERROR");
        assert_eq!(output.json["retryable_error"], "1");
        assert_eq!(output.json["results"][0]["status"], "RETRYABLE_ERROR");
        assert_eq!(output.json["results"][0]["reason"], "STORAGE_UNAVAILABLE");
    }

    #[test]
    fn bounded_replay_limit_has_a_stable_cli_error() {
        let error = replay_error(&LedgerError::ReplayLimitExceeded);

        assert_eq!(error.code, "REPLAY_LIMIT_EXCEEDED");
        assert_eq!(error.message, "replay exceeds the maximum event count");
        assert_eq!(error.exit_code, 1);
    }
}
