use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use opentelemetry::trace::TraceContextExt;
use opentelemetry::Context;
use serde_json::{json, Value};

use crate::{SafeIdentity, MAX_ATTRIBUTE_BYTES};

const REDACTED: &str = "[REDACTED]";
const FORBIDDEN_KEY_FRAGMENTS: &[&str] = &[
    "authorization",
    "cookie",
    "credential",
    "evidence",
    "image",
    "password",
    "payload",
    "prompt",
    "secret",
    "token",
    "video",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// Fixed default log events. Arbitrary raw messages are intentionally absent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LogEvent {
    HelloStarted,
    HelloCompleted,
    PropagationRejected,
    OperationFailed,
}

impl LogEvent {
    const fn as_str(self) -> &'static str {
        match self {
            Self::HelloStarted => "hello.started",
            Self::HelloCompleted => "hello.completed",
            Self::PropagationRejected => "propagation.rejected",
            Self::OperationFailed => "operation.failed",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SafeLogError {
    InvalidService,
    InvalidVersion,
    InvalidReasonCode,
    MissingTraceContext,
    ClockBeforeEpoch,
    Serialization,
}

impl fmt::Display for SafeLogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "safe log rejected: {self:?}")
    }
}

impl std::error::Error for SafeLogError {}

/// A default structured log record with no arbitrary message/body field.
#[derive(Clone, Debug)]
pub struct SafeLogRecord<'a> {
    pub level: LogLevel,
    pub service: &'a str,
    pub version: &'a str,
    pub identity: &'a SafeIdentity,
    pub reason_code: &'a str,
    pub event: LogEvent,
}

impl SafeLogRecord<'_> {
    /// Render one correlated JSON line.
    ///
    /// # Errors
    ///
    /// Returns [`SafeLogError`] when identifiers are malformed, the context has
    /// no valid span, the clock is invalid, or serialization fails.
    pub fn to_json_line(&self, context: &Context) -> Result<String, SafeLogError> {
        validate_identifier(self.service).map_err(|()| SafeLogError::InvalidService)?;
        validate_identifier(self.version).map_err(|()| SafeLogError::InvalidVersion)?;
        validate_reason_code(self.reason_code)?;

        let span = context.span();
        let span_context = span.span_context();
        if !span_context.is_valid() {
            return Err(SafeLogError::MissingTraceContext);
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| SafeLogError::ClockBeforeEpoch)?
            .as_nanos()
            .to_string();
        let mut record = json!({
            "timestamp": timestamp,
            "level": self.level.as_str(),
            "service": self.service,
            "version": self.version,
            "trace_id": span_context.trace_id().to_string(),
            "span_id": span_context.span_id().to_string(),
            "site_id": self.identity.site_id(),
            "object_ids": self.identity.object_ids(),
            "reason_code": self.reason_code,
            "event": self.event.as_str(),
        });
        if let Some(robot_id) = self.identity.robot_id() {
            record["robot_id"] = Value::String(robot_id.to_owned());
        }
        serde_json::to_string(&record).map_err(|_| SafeLogError::Serialization)
    }
}

/// Defense-in-depth recursive redaction for explicitly non-default diagnostics.
#[derive(Clone, Copy, Debug, Default)]
pub struct Redactor;

impl Redactor {
    #[must_use]
    pub fn redact(value: &Value) -> Value {
        redact_at(value, None, 0)
    }
}

fn redact_at(value: &Value, key: Option<&str>, depth: usize) -> Value {
    if key.is_some_and(is_forbidden_key) || depth > 8 {
        return Value::String(REDACTED.to_owned());
    }
    match value {
        Value::Object(mapping) => Value::Object(
            mapping
                .iter()
                .take(32)
                .map(|(child_key, child)| {
                    (
                        child_key.clone(),
                        redact_at(child, Some(child_key.as_str()), depth + 1),
                    )
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .take(32)
                .map(|item| redact_at(item, key, depth + 1))
                .collect(),
        ),
        Value::String(text) if looks_secret_bearing(text) => Value::String(REDACTED.to_owned()),
        Value::String(text) if text.len() > MAX_ATTRIBUTE_BYTES => Value::String(format!(
            "{}...",
            &text[..safe_utf8_boundary(text, MAX_ATTRIBUTE_BYTES)]
        )),
        other => other.clone(),
    }
}

fn is_forbidden_key(key: &str) -> bool {
    let normalized = key.to_ascii_lowercase();
    FORBIDDEN_KEY_FRAGMENTS
        .iter()
        .any(|fragment| normalized.contains(fragment))
}

fn looks_secret_bearing(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("bearer ")
        || lower.contains("password=")
        || lower.contains("token=")
        || lower.contains("-----begin ")
}

fn safe_utf8_boundary(value: &str, maximum: usize) -> usize {
    let mut boundary = maximum.min(value.len());
    while !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    boundary
}

fn validate_identifier(value: &str) -> Result<(), ()> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(());
    }
    Ok(())
}

fn validate_reason_code(value: &str) -> Result<(), SafeLogError> {
    if value.is_empty()
        || value.len() > 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return Err(SafeLogError::InvalidReasonCode);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use opentelemetry::testing::trace::TestSpan;
    use opentelemetry::trace::{
        SpanContext, SpanId, TraceContextExt, TraceFlags, TraceId, TraceState,
    };

    use super::*;

    fn context() -> Context {
        Context::new().with_span(TestSpan(SpanContext::new(
            TraceId::from(42_u128),
            SpanId::from(7_u64),
            TraceFlags::SAMPLED,
            false,
            TraceState::default(),
        )))
    }

    #[test]
    fn default_log_never_contains_raw_identity_or_message() {
        let identity = SafeIdentity::new(
            &[3_u8; 32],
            "tenant-sensitive-site",
            Some("robot-sensitive"),
            &["object-sensitive"],
        )
        .unwrap();
        let line = SafeLogRecord {
            level: LogLevel::Info,
            service: "engram-hello",
            version: "0.0.0",
            identity: &identity,
            reason_code: "HELLO_OK",
            event: LogEvent::HelloCompleted,
        }
        .to_json_line(&context())
        .unwrap();
        assert!(!line.contains("tenant-sensitive"));
        assert!(!line.contains("robot-sensitive"));
        assert!(!line.contains("object-sensitive"));
        assert!(!line.contains("message"));
        assert!(line.contains("0000000000000000000000000000002a"));
    }

    #[test]
    fn recursive_redactor_drops_sensitive_keys_and_values() {
        let original = json!({
            "safe": "ok",
            "nested": {"Authorization": "Bearer abc", "payload": "private"},
            "diagnostic": "token=private",
        });
        let rendered = Redactor::redact(&original).to_string();
        assert!(rendered.contains("ok"));
        assert!(!rendered.contains("abc"));
        assert!(!rendered.contains("private"));
        assert!(rendered.matches(REDACTED).count() >= 3);
    }
}
