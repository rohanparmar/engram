use std::collections::BTreeMap;
use std::fmt;

use opentelemetry::propagation::{Extractor, Injector, TextMapPropagator};
use opentelemetry::trace::TraceContextExt;
use opentelemetry::Context;
use opentelemetry_sdk::propagation::TraceContextPropagator;

const TRACEPARENT: &str = "traceparent";
const TRACESTATE: &str = "tracestate";
const MAX_FIELDS: usize = 1;
const MAX_TOTAL_BYTES: usize = 1024;

/// The only metadata that Engram propagates between services.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PropagationFields(BTreeMap<String, String>);

impl PropagationFields {
    #[must_use]
    pub fn as_pairs(&self) -> Vec<(String, String)> {
        self.0
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(&key.to_ascii_lowercase()).map(String::as_str)
    }
}

impl Injector for PropagationFields {
    fn set(&mut self, key: &str, value: String) {
        let key = key.to_ascii_lowercase();
        if key == TRACEPARENT && !value.is_empty() {
            self.0.insert(key, value);
        }
    }
}

impl Extractor for PropagationFields {
    fn get(&self, key: &str) -> Option<&str> {
        self.get(key)
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}

/// Fail-closed transport propagation errors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PropagationError {
    MissingTraceparent,
    DuplicateField(String),
    InvalidTextField(String),
    ForbiddenField(String),
    InvalidTraceContext,
    BudgetExceeded,
}

impl fmt::Display for PropagationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingTraceparent => formatter.write_str("traceparent is absent"),
            Self::DuplicateField(field) => write!(formatter, "duplicate propagation field {field}"),
            Self::InvalidTextField(field) => {
                write!(
                    formatter,
                    "propagation field {field} is not bounded visible ASCII"
                )
            }
            Self::ForbiddenField(field) => {
                write!(formatter, "propagation field {field} is forbidden")
            }
            Self::InvalidTraceContext => formatter.write_str("W3C trace context is invalid"),
            Self::BudgetExceeded => {
                formatter.write_str("trace propagation metadata exceeds its budget")
            }
        }
    }
}

impl std::error::Error for PropagationError {}

/// Create gRPC ASCII metadata containing only W3C `traceparent`.
///
/// # Errors
///
/// Returns [`PropagationError`] when `context` has no valid span or the
/// generated fields violate the fixed propagation budget.
pub fn inject_grpc_metadata(context: &Context) -> Result<PropagationFields, PropagationError> {
    inject(context)
}

/// Create NATS headers containing only W3C `traceparent`.
///
/// # Errors
///
/// Returns [`PropagationError`] when `context` has no valid span or the
/// generated fields violate the fixed propagation budget.
pub fn inject_nats_headers(context: &Context) -> Result<PropagationFields, PropagationError> {
    inject(context)
}

/// Extract W3C Trace Context from gRPC metadata pairs.
///
/// Unrelated request metadata is ignored, including baggage. Duplicate trace
/// fields and binary values fail closed.
///
/// # Errors
///
/// Returns [`PropagationError`] for missing, duplicate, malformed, binary, or
/// oversized trace fields.
pub fn extract_grpc_metadata<'a, I>(pairs: I) -> Result<Context, PropagationError>
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    extract(pairs)
}

/// Extract W3C Trace Context from NATS header pairs.
///
/// # Errors
///
/// Returns [`PropagationError`] for missing, duplicate, malformed, or
/// oversized trace fields.
pub fn extract_nats_headers<'a, I>(pairs: I) -> Result<Context, PropagationError>
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    extract(pairs)
}

fn inject(context: &Context) -> Result<PropagationFields, PropagationError> {
    let mut fields = PropagationFields::default();
    TraceContextPropagator::new().inject_context(context, &mut fields);
    validate_fields(&fields)?;
    if fields.get(TRACEPARENT).is_none() {
        return Err(PropagationError::InvalidTraceContext);
    }
    Ok(fields)
}

fn extract<'a, I>(pairs: I) -> Result<Context, PropagationError>
where
    I: IntoIterator<Item = (&'a str, &'a str)>,
{
    let mut fields = PropagationFields::default();
    for (raw_key, raw_value) in pairs {
        let key = raw_key.to_ascii_lowercase();
        if key == TRACESTATE {
            // Reject before the OpenTelemetry parser can inspect the caller value.
            return Err(PropagationError::ForbiddenField(TRACESTATE.to_owned()));
        }
        if key != TRACEPARENT {
            continue;
        }
        if fields.0.contains_key(&key) {
            return Err(PropagationError::DuplicateField(key));
        }
        validate_visible_ascii(&key, raw_value)?;
        fields.0.insert(key, raw_value.to_owned());
    }
    if fields.get(TRACEPARENT).is_none() {
        return Err(PropagationError::MissingTraceparent);
    }
    validate_fields(&fields)?;

    let context = TraceContextPropagator::new().extract(&fields);
    let span_context = context.span().span_context().clone();
    if !span_context.is_valid() || !span_context.is_remote() {
        return Err(PropagationError::InvalidTraceContext);
    }
    Ok(context)
}

fn validate_fields(fields: &PropagationFields) -> Result<(), PropagationError> {
    if fields.0.len() > MAX_FIELDS {
        return Err(PropagationError::BudgetExceeded);
    }
    let mut total = 0_usize;
    for (key, value) in &fields.0 {
        validate_visible_ascii(key, value)?;
        total = total.saturating_add(key.len()).saturating_add(value.len());
    }
    if total > MAX_TOTAL_BYTES {
        return Err(PropagationError::BudgetExceeded);
    }
    Ok(())
}

fn validate_visible_ascii(field: &str, value: &str) -> Result<(), PropagationError> {
    if value.is_empty() || !value.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
        return Err(PropagationError::InvalidTextField(field.to_owned()));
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

    fn sampled_context() -> Context {
        Context::new().with_span(TestSpan(SpanContext::new(
            TraceId::from_hex("4bf92f3577b34da6a3ce929d0e0e4736").unwrap(),
            SpanId::from_hex("00f067aa0ba902b7").unwrap(),
            TraceFlags::SAMPLED,
            false,
            TraceState::default(),
        )))
    }

    #[test]
    fn grpc_to_nats_round_trip_preserves_only_trace_context() {
        let outbound = inject_grpc_metadata(&sampled_context()).unwrap();
        assert_eq!(outbound.as_pairs().len(), 1);
        let mut inbound = outbound.as_pairs();
        inbound.push(("baggage".to_owned(), "tenant=raw-secret".to_owned()));
        inbound.push(("authorization".to_owned(), "Bearer secret".to_owned()));
        let borrowed = inbound
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()));
        let extracted = extract_grpc_metadata(borrowed).unwrap();
        let nats = inject_nats_headers(&extracted).unwrap();
        assert!(nats.get("baggage").is_none());
        assert!(nats.get("authorization").is_none());
        assert_eq!(
            extracted.span().span_context().trace_id(),
            sampled_context().span().span_context().trace_id()
        );
    }

    #[test]
    fn duplicate_or_malformed_context_fails_closed() {
        let duplicate = [
            (
                "traceparent",
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            ),
            (
                "TraceParent",
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b8-01",
            ),
        ];
        assert!(matches!(
            extract_nats_headers(duplicate),
            Err(PropagationError::DuplicateField(_))
        ));
        assert!(matches!(
            extract_nats_headers([("traceparent", "not-w3c")]),
            Err(PropagationError::InvalidTraceContext)
        ));
    }

    #[test]
    fn tracestate_is_rejected_before_trace_context_extraction() {
        let fields = [
            (
                "traceparent",
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            ),
            ("TraceState", "raw-private-sentinel=value"),
        ];
        assert!(matches!(
            extract_nats_headers(fields),
            Err(PropagationError::ForbiddenField(field)) if field == "tracestate"
        ));
    }
}
