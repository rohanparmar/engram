//! Tenant-safe OpenTelemetry foundations for Engram.
//!
//! The crate deliberately keeps transport propagation and application data
//! separate. Only W3C Trace Context crosses process boundaries; baggage and raw
//! tenant/application values do not.

#![forbid(unsafe_code)]

mod attributes;
mod hello;
mod propagation;
mod redaction;

pub use attributes::{IdentityError, SafeIdentity};
pub use hello::{
    HelloEmission, HelloInstruments, HelloResult, SpanName, HELLO_DURATION, HELLO_REQUESTS,
};
pub use propagation::{
    extract_grpc_metadata, extract_nats_headers, inject_grpc_metadata, inject_nats_headers,
    PropagationError, PropagationFields,
};
pub use redaction::{LogEvent, LogLevel, Redactor, SafeLogError, SafeLogRecord};

/// OpenTelemetry resource namespace used by every Engram service.
pub const SERVICE_NAMESPACE: &str = "engram";

/// Maximum bytes accepted for a telemetry string attribute.
pub const MAX_ATTRIBUTE_BYTES: usize = 256;

/// Maximum object identities emitted on one span or log record.
pub const MAX_OBJECT_IDS: usize = 16;
