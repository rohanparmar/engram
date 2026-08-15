"""Tenant-safe OpenTelemetry foundations for Engram services."""

from .conventions import (
    ADAPTER_DURATION,
    ADAPTER_RECORDS,
    HELLO_DURATION,
    HELLO_REQUESTS,
    SERVICE_NAMESPACE,
    SPAN_NAMES,
)
from .hello import (
    HelloReceipt,
    HelloSignals,
    TransportConfigurationError,
    TransportIntegrityError,
    run_hello_chain,
)
from .identity import IdentityError, SafeIdentity
from .propagation import (
    PropagationError,
    PropagationReason,
    extract_grpc_metadata,
    extract_nats_headers,
    inject_grpc_metadata,
    inject_nats_headers,
)
from .redaction import LogEvent, LogLevel, Redactor, SafeJsonLog, SafeLogError
from .runtime import OtlpHttpRuntime, RuntimeConfigurationError, RuntimeShutdownError

__all__ = [
    "ADAPTER_DURATION",
    "ADAPTER_RECORDS",
    "HELLO_DURATION",
    "HELLO_REQUESTS",
    "SERVICE_NAMESPACE",
    "SPAN_NAMES",
    "HelloReceipt",
    "HelloSignals",
    "IdentityError",
    "LogEvent",
    "LogLevel",
    "OtlpHttpRuntime",
    "PropagationError",
    "PropagationReason",
    "Redactor",
    "RuntimeConfigurationError",
    "RuntimeShutdownError",
    "SafeIdentity",
    "SafeJsonLog",
    "SafeLogError",
    "TransportConfigurationError",
    "TransportIntegrityError",
    "extract_grpc_metadata",
    "extract_nats_headers",
    "inject_grpc_metadata",
    "inject_nats_headers",
    "run_hello_chain",
]
