"""W3C Trace Context carriers for gRPC metadata and NATS headers."""

from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from enum import StrEnum

from opentelemetry import trace
from opentelemetry.context import Context
from opentelemetry.trace.propagation.tracecontext import TraceContextTextMapPropagator

from .conventions import MAX_PROPAGATION_BYTES

TRACEPARENT = "traceparent"
TRACESTATE = "tracestate"
PROPAGATION_FIELDS = frozenset({TRACEPARENT})

type GrpcMetadata = Sequence[tuple[str, str | bytes]]
type NatsHeaders = Mapping[str, str | Sequence[str]]


class PropagationReason(StrEnum):
    MISSING_TRACEPARENT = "MISSING_TRACEPARENT"
    DUPLICATE_FIELD = "DUPLICATE_FIELD"
    BINARY_FIELD = "BINARY_FIELD"
    INVALID_TEXT = "INVALID_TEXT"
    INVALID_TRACE_CONTEXT = "INVALID_TRACE_CONTEXT"
    BUDGET_EXCEEDED = "BUDGET_EXCEEDED"
    FORBIDDEN_FIELD = "FORBIDDEN_FIELD"


class PropagationError(ValueError):
    """A trace carrier was rejected without inheriting ambient context."""

    def __init__(self, reason: PropagationReason, field: str = "") -> None:
        self.reason = reason
        self.field = field
        detail = reason.value if not field else f"{reason.value}:{field}"
        super().__init__(detail)


def inject_grpc_metadata(context: Context | None = None) -> tuple[tuple[str, str], ...]:
    return tuple(_inject(context).items())


def inject_nats_headers(context: Context | None = None) -> dict[str, str]:
    return _inject(context)


def extract_grpc_metadata(metadata: GrpcMetadata) -> Context:
    pairs: list[tuple[str, str | bytes]] = list(metadata)
    return _extract(pairs)


def extract_nats_headers(headers: NatsHeaders) -> Context:
    pairs: list[tuple[str, str | bytes]] = []
    for key, value in headers.items():
        if isinstance(value, str):
            pairs.append((key, value))
        else:
            pairs.extend((key, item) for item in value)
    return _extract(pairs)


def _inject(context: Context | None) -> dict[str, str]:
    carrier: dict[str, str] = {}
    TraceContextTextMapPropagator().inject(carrier, context=context)
    traceparent = carrier.get(TRACEPARENT)
    fields = {TRACEPARENT: traceparent} if traceparent else {}
    _validate_budget(fields)
    if TRACEPARENT not in fields:
        raise PropagationError(PropagationReason.INVALID_TRACE_CONTEXT, TRACEPARENT)
    return fields


def _extract(pairs: Iterable[tuple[str, str | bytes]]) -> Context:
    fields: dict[str, str] = {}
    for raw_key, raw_value in pairs:
        key = raw_key.lower()
        if key == TRACESTATE:
            # Reject before OpenTelemetry can parse or report the caller value.
            raise PropagationError(PropagationReason.FORBIDDEN_FIELD, TRACESTATE)
        if key not in PROPAGATION_FIELDS:
            continue
        if key in fields:
            raise PropagationError(PropagationReason.DUPLICATE_FIELD, key)
        if isinstance(raw_value, bytes):
            raise PropagationError(PropagationReason.BINARY_FIELD, key)
        if not raw_value or any(
            ord(character) < 0x20 or ord(character) > 0x7E for character in raw_value
        ):
            raise PropagationError(PropagationReason.INVALID_TEXT, key)
        fields[key] = raw_value
    if TRACEPARENT not in fields:
        raise PropagationError(PropagationReason.MISSING_TRACEPARENT, TRACEPARENT)
    _validate_budget(fields)

    extracted = TraceContextTextMapPropagator().extract(fields, context=Context())
    span_context = trace.get_current_span(extracted).get_span_context()
    if not span_context.is_valid or not span_context.is_remote:
        raise PropagationError(PropagationReason.INVALID_TRACE_CONTEXT, TRACEPARENT)
    return extracted


def _validate_budget(fields: Mapping[str, str]) -> None:
    if len(fields) > len(PROPAGATION_FIELDS):
        raise PropagationError(PropagationReason.BUDGET_EXCEEDED)
    total = sum(
        len(key.encode("ascii")) + len(value.encode("ascii")) for key, value in fields.items()
    )
    if total > MAX_PROPAGATION_BYTES:
        raise PropagationError(PropagationReason.BUDGET_EXCEEDED)
