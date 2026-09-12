#![forbid(unsafe_code)]
//! Explicit local administration; no listener or automatic trust bootstrap.
use engram_hub::homewalk::startup::operator::{
    initialize_scope, install_source_policy, issue_capability, revoke_capability, OperatorError,
};
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let Ok(arguments) = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<_>, _>>()
    else {
        return failure(OperatorError::InvalidConfiguration);
    };
    if matches!(arguments.as_slice(), [help] if help=="--help") {
        return write_output("engram-homewalk-operator initialize-scope|install-source-policy|issue-capability|revoke-capability --file ABSOLUTE_PRIVATE_JSON --sha256 LOWERCASE_SHA256");
    }
    let [operation, file_flag, file, hash_flag, hash] = arguments.as_slice() else {
        return failure(OperatorError::InvalidConfiguration);
    };
    if file_flag != "--file" || hash_flag != "--sha256" {
        return failure(OperatorError::InvalidConfiguration);
    }
    match operation.as_str() {
        "initialize-scope" => output(initialize_scope(Path::new(file), hash).await),
        "install-source-policy" => output(install_source_policy(Path::new(file), hash).await),
        "issue-capability" => output(issue_capability(Path::new(file), hash).await),
        "revoke-capability" => output(revoke_capability(Path::new(file), hash).await),
        _ => failure(OperatorError::InvalidConfiguration),
    }
}
fn output<T: serde::Serialize>(result: Result<T, OperatorError>) -> ExitCode {
    match result {
        Ok(receipt) => match serde_json::to_string(&receipt) {
            Ok(json) => write_output(&json),
            Err(_) => failure(OperatorError::Database),
        },
        Err(error) => failure(error),
    }
}
fn write_output(value: &str) -> ExitCode {
    match writeln!(std::io::stdout().lock(), "{value}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => failure_code("OUTPUT_UNAVAILABLE", false),
    }
}
fn failure(error: OperatorError) -> ExitCode {
    let (code, retryable) = match error {
        OperatorError::InvalidConfiguration => ("INVALID_CONFIGURATION", false),
        OperatorError::AccessDenied => ("ACCESS_DENIED", false),
        OperatorError::Conflict => ("CONFLICT", false),
        OperatorError::Database => ("STORAGE_UNAVAILABLE", true),
    };
    failure_code(code, retryable)
}
fn failure_code(code: &str, retryable: bool) -> ExitCode {
    // Diagnostic transport can itself be unavailable; never panic or include
    // the underlying I/O error, path, receipt or command contents.
    let _ = writeln!(
        std::io::stderr().lock(),
        "{}",
        serde_json::json!({"error":{"code":code,"retryable":retryable}})
    );
    ExitCode::FAILURE
}
