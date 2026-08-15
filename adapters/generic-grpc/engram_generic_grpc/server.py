"""One-shot generic robot records authored into exact EMP Event wires."""

from __future__ import annotations

from collections import OrderedDict
from dataclasses import dataclass
import hashlib
import ipaddress
import struct
import threading
import time
from time import perf_counter
from typing import Callable, NoReturn

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
import grpc
from google.protobuf import any_pb2
from google.protobuf.timestamp_pb2 import Timestamp
from opentelemetry import metrics, trace
from opentelemetry.context import Context
from opentelemetry.trace import Span, SpanKind, Tracer

from engram import crypto as event_integrity
from engram.crypto import KeyValidity, SigningKeyRecord
from engram.telemetry import ADAPTER_DURATION, ADAPTER_RECORDS
from engram.telemetry.propagation import (
    PropagationError,
    extract_grpc_metadata,
    inject_grpc_metadata,
)
from engram.v1 import (
    event_pb2,
    generic_robot_adapter_pb2,
    generic_robot_adapter_pb2_grpc,
    services_pb2_grpc,
    sync_pb2,
)


_BATCH_HASH_DOMAIN = b"engram.append-events.batch-hash/draft-v1\x00"
_MAX_EVENT_WIRE_BYTES = 1024 * 1024
_MAX_RECORD_BYTES = 256 * 1024
_MIN_TIMESTAMP_SECONDS = -62_135_596_800
_MAX_TIMESTAMP_SECONDS = 253_402_300_799
_GRPC_OPTIONS = (
    ("grpc.enable_http_proxy", 0),
    ("grpc.max_send_message_length", 2 * 1024 * 1024),
    ("grpc.max_receive_message_length", 2 * 1024 * 1024),
)


class AdapterConfigError(ValueError):
    """Adapter configuration does not preserve the reviewed local trust scope."""


class _RequestError(ValueError):
    def __init__(self, code: grpc.StatusCode, safe_detail: str) -> None:
        super().__init__(safe_detail)
        self.code = code
        self.safe_detail = safe_detail


class GenericRobotAdapterSignals:
    """Low-cardinality metrics and the reviewed adapter receive span."""

    def __init__(self, meter: metrics.Meter, tracer: Tracer) -> None:
        self._tracer = tracer
        self._records = meter.create_counter(
            ADAPTER_RECORDS,
            unit="{record}",
            description="Completed generic robot adapter record calls",
        )
        self._duration = meter.create_histogram(
            ADAPTER_DURATION,
            unit="s",
            description="Generic robot adapter record call duration",
        )

    def receive_span(self, parent: Context):
        """Start the reviewed adapter receive span without record identifiers."""

        return self._tracer.start_as_current_span(
            "adapter.receive",
            context=parent,
            kind=SpanKind.SERVER,
        )

    def record(self, *, result: str, started: float, span: Span) -> None:
        """Record one terminal result without identifiers or request content."""

        attributes = {
            "engram.operation": "record",
            "engram.result": result,
            "rpc.system.name": "grpc",
        }
        span.set_attributes(attributes)
        self._records.add(1, attributes)
        self._duration.record(max(0.0, perf_counter() - started), attributes)


@dataclass(frozen=True, slots=True)
class AdapterConfig:
    """Trusted process configuration for one robot adapter identity."""

    engramd_endpoint: str
    tenant_id: bytes
    site_id: bytes
    source_actor_id: bytes
    robot_id: bytes
    hlc_node_id: bytes
    signing_key: Ed25519PrivateKey
    signing_key_validity: KeyValidity
    append_timeout_seconds: float = 2.0
    maximum_pending_records: int = 64
    maximum_completed_records: int = 1024

    def __post_init__(self) -> None:
        if not _is_numeric_loopback_endpoint(self.engramd_endpoint):
            raise AdapterConfigError("engramd_endpoint must be a numeric loopback endpoint")
        if not all(
            _is_uuid_v7(value)
            for value in (self.tenant_id, self.site_id, self.source_actor_id, self.robot_id)
        ):
            raise AdapterConfigError("configured identities must be UUIDv7 wire values")
        if not self.hlc_node_id or len(self.hlc_node_id) > 128:
            raise AdapterConfigError("hlc_node_id must contain 1 to 128 bytes")
        if not isinstance(self.signing_key, Ed25519PrivateKey):
            raise AdapterConfigError("signing_key must be Ed25519")
        if not isinstance(self.signing_key_validity, KeyValidity):
            raise AdapterConfigError("signing_key_validity is required")
        if (
            isinstance(self.append_timeout_seconds, bool)
            or not isinstance(self.append_timeout_seconds, (int, float))
            or not 0 < self.append_timeout_seconds <= 30
        ):
            raise AdapterConfigError("append_timeout_seconds must be greater than 0 and at most 30")
        if not 1 <= self.maximum_pending_records <= 4096:
            raise AdapterConfigError("maximum_pending_records must be between 1 and 4096")
        if not 1 <= self.maximum_completed_records <= 65_536:
            raise AdapterConfigError("maximum_completed_records must be between 1 and 65536")


@dataclass(frozen=True, slots=True)
class _PendingRecord:
    request_wire: bytes
    event_wire: bytes
    event_id: bytes
    content_hash: bytes
    source_sequence: int


class GenericRobotAdapter(generic_robot_adapter_pb2_grpc.GenericRobotAdapterServiceServicer):
    """Construct, sign, and append one canonical observation or Outcome."""

    def __init__(
        self,
        config: AdapterConfig,
        *,
        now_ns: Callable[[], int] = time.time_ns,
        signals: GenericRobotAdapterSignals | None = None,
    ) -> None:
        self._config = config
        self._now_ns = now_ns
        self._lock = threading.Lock()
        self._pending: dict[tuple[bytes, int], _PendingRecord] = {}
        self._completed: OrderedDict[tuple[bytes, int], _PendingRecord] = OrderedDict()
        self._last_hlc_physical_ms: int | None = None
        self._last_hlc_logical = 0
        self._channel = grpc.insecure_channel(config.engramd_endpoint, options=_GRPC_OPTIONS)
        self._engramd = services_pb2_grpc.EngramMemoryServiceStub(self._channel)
        self._signals = signals or GenericRobotAdapterSignals(
            metrics.get_meter("engram.adapter.generic-grpc"),
            trace.get_tracer("engram.adapter.generic-grpc"),
        )

    def close(self) -> None:
        """Close the owned loopback engramd channel."""

        self._channel.close()

    def Record(self, request, context):  # noqa: N802 - generated gRPC interface
        """Author and append one observation or Outcome."""

        metadata = tuple((item.key, item.value) for item in context.invocation_metadata())
        try:
            parent = extract_grpc_metadata(metadata)
        except PropagationError:
            return _abort(context, grpc.StatusCode.INVALID_ARGUMENT, "trace context is invalid")
        parent_span = trace.get_current_span(parent).get_span_context()
        if (
            not request.HasField("context")
            or request.context.trace_id != parent_span.trace_id.to_bytes(16, "big")
            or request.context.span_id != parent_span.span_id.to_bytes(8, "big")
        ):
            return _abort(context, grpc.StatusCode.INVALID_ARGUMENT, "trace context does not match")

        started = perf_counter()
        result = "error"
        with self._signals.receive_span(parent) as span:
            try:
                response = self._record(request, context)
                result = _telemetry_result(response.status)
                return response
            finally:
                self._signals.record(result=result, started=started, span=span)

    def _record(self, request, context):
        """Execute the record operation inside its telemetry boundary."""

        try:
            request_wire, source_sequence = self._validate_request(request)
            key = (bytes(request.robot_boot_id), source_sequence)
            with self._lock:
                pending = self._pending.get(key)
                if pending is None:
                    pending = self._completed.get(key)
                    if pending is not None:
                        self._completed.move_to_end(key)
                if pending is not None and pending.request_wire != request_wire:
                    raise _RequestError(
                        grpc.StatusCode.ALREADY_EXISTS,
                        "robot boot and source sequence already identify different record content",
                    )
                if pending is None:
                    if len(self._pending) >= self._config.maximum_pending_records:
                        raise _RequestError(
                            grpc.StatusCode.RESOURCE_EXHAUSTED,
                            "generic adapter pending-record limit reached",
                        )
                    pending = self._author(request, request_wire, source_sequence)
                    self._pending[key] = pending
        except _RequestError as error:
            return _abort(context, error.code, error.safe_detail)

        append_request = self._append_request(request, pending)
        try:
            append_response = self._engramd.AppendEvents(
                append_request,
                timeout=self._config.append_timeout_seconds,
                metadata=inject_grpc_metadata(),
            )
        except grpc.RpcError as error:
            if error.code() in (grpc.StatusCode.UNAVAILABLE, grpc.StatusCode.DEADLINE_EXCEEDED):
                return _record_response(
                    pending,
                    sync_pb2.EVENT_APPEND_STATUS_RETRYABLE_ERROR,
                    sync_pb2.EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE,
                    sync_pb2.EVENT_ADMISSION_SCOPE_UNSPECIFIED,
                )
            return _abort(context, grpc.StatusCode.UNAVAILABLE, "engramd append failed")

        try:
            result, terminal = _validate_append_response(append_response, pending)
        except _RequestError as error:
            return _abort(context, error.code, error.safe_detail)
        if terminal:
            with self._lock:
                self._pending.pop(key, None)
                self._completed[key] = pending
                self._completed.move_to_end(key)
                while len(self._completed) > self._config.maximum_completed_records:
                    self._completed.popitem(last=False)
        return _record_response(
            pending,
            result.status,
            result.reason_code,
            result.admission_scope,
        )

    def _validate_request(self, request) -> tuple[bytes, int]:
        request_wire = request.SerializeToString(deterministic=True)
        if len(request_wire) > _MAX_RECORD_BYTES:
            raise _RequestError(grpc.StatusCode.RESOURCE_EXHAUSTED, "record request is oversized")
        known = generic_robot_adapter_pb2.GenericRobotAdapterServiceRecordRequest()
        known.CopyFrom(request)
        known.DiscardUnknownFields()
        if known.SerializeToString(deterministic=True) != request_wire:
            raise _RequestError(
                grpc.StatusCode.INVALID_ARGUMENT, "record request has unknown fields"
            )
        if not request.HasField("context"):
            raise _RequestError(grpc.StatusCode.INVALID_ARGUMENT, "request context is required")
        call = request.context
        if (
            call.tenant_id != self._config.tenant_id
            or call.site_id != self._config.site_id
            or call.robot_id != self._config.robot_id
            or call.principal_id != self._config.source_actor_id
        ):
            raise _RequestError(grpc.StatusCode.PERMISSION_DENIED, "request scope does not match")
        if (
            not _is_uuid_v7(call.request_id)
            or len(call.trace_id) != 16
            or not any(call.trace_id)
            or len(call.span_id) != 8
            or not any(call.span_id)
            or not _required_text(call.purpose, 256)
        ):
            raise _RequestError(grpc.StatusCode.INVALID_ARGUMENT, "request context is invalid")
        if not _is_uuid_v7(request.robot_boot_id) or not request.HasField("source_sequence"):
            raise _RequestError(
                grpc.StatusCode.INVALID_ARGUMENT, "robot record identity is invalid"
            )
        if not request.HasField("observed_at") or not _valid_timestamp(request.observed_at):
            raise _RequestError(grpc.StatusCode.INVALID_ARGUMENT, "observed_at is invalid")
        record = request.WhichOneof("record")
        if record not in ("observation", "outcome"):
            raise _RequestError(grpc.StatusCode.INVALID_ARGUMENT, "record payload is required")
        return request_wire, request.source_sequence

    def _author(self, request, request_wire: bytes, source_sequence: int) -> _PendingRecord:
        recorded_at, physical_ms, logical_counter = self._recorded_time_and_hlc()
        if not self._config.signing_key_validity.contains(recorded_at.seconds, recorded_at.nanos):
            raise _RequestError(grpc.StatusCode.FAILED_PRECONDITION, "signing key is not valid")
        if request.WhichOneof("record") == "observation":
            payload = request.observation
            event_type = event_integrity.ROBOT_OBSERVATION_EVENT_TYPE
            type_url = event_integrity.ROBOT_OBSERVATION_TYPE_URL
            schema_version = event_integrity.ROBOT_OBSERVATION_SCHEMA_VERSION
        else:
            payload = request.outcome
            event_type = event_integrity.ACTION_OUTCOME_EVENT_TYPE
            type_url = event_integrity.ACTION_OUTCOME_TYPE_URL
            schema_version = event_integrity.ACTION_OUTCOME_SCHEMA_VERSION

        event = event_pb2.EventEnvelope(
            event_id=request.context.request_id,
            tenant_id=self._config.tenant_id,
            site_id=self._config.site_id,
            source_actor_id=self._config.source_actor_id,
            robot_id=self._config.robot_id,
            robot_boot_id=request.robot_boot_id,
            source_sequence=source_sequence,
            clock_uncertainty_ms=request.clock_uncertainty_ms,
            event_type=event_type,
            schema_version=schema_version,
            payload=any_pb2.Any(
                type_url=type_url,
                value=payload.SerializeToString(deterministic=True),
            ),
            causal_parent_ids=request.causal_parent_ids,
            evidence_refs=request.evidence_refs,
            trace_id=request.context.trace_id,
            privacy_class=request.privacy_class,
            retention_class=request.retention_class,
        )
        event.observed_at.CopyFrom(request.observed_at)
        event.recorded_at.CopyFrom(recorded_at)
        event.hlc.physical_time_ms = physical_ms
        event.hlc.logical_counter = logical_counter
        event.hlc.node_id = self._config.hlc_node_id
        event.hlc.source_clock_uncertainty_ms = request.clock_uncertainty_ms

        try:
            admitted = event_integrity.admit_event_wire(event.SerializeToString(deterministic=True))
            signed = event_integrity.sign(
                admitted,
                SigningKeyRecord(self._config.signing_key, self._config.signing_key_validity),
            )
        except event_integrity.IntegrityError as error:
            raise _RequestError(
                grpc.StatusCode.INVALID_ARGUMENT, "record cannot form a canonical Event"
            ) from error
        event_wire = signed.wire
        if len(event_wire) > _MAX_EVENT_WIRE_BYTES:
            raise _RequestError(grpc.StatusCode.RESOURCE_EXHAUSTED, "signed event is oversized")
        signed_event = event_pb2.EventEnvelope.FromString(event_wire)
        return _PendingRecord(
            request_wire=request_wire,
            event_wire=event_wire,
            event_id=bytes(signed_event.event_id),
            content_hash=bytes(signed_event.content_hash),
            source_sequence=source_sequence,
        )

    def _recorded_time_and_hlc(self) -> tuple[Timestamp, int, int]:
        recorded_ns = self._now_ns()
        if isinstance(recorded_ns, bool) or not isinstance(recorded_ns, int):
            raise _RequestError(grpc.StatusCode.INTERNAL, "recording clock is invalid")
        seconds, nanos = divmod(recorded_ns, 1_000_000_000)
        recorded_at = Timestamp(seconds=seconds, nanos=nanos)
        if not _valid_timestamp(recorded_at):
            raise _RequestError(grpc.StatusCode.INTERNAL, "recording clock is invalid")
        candidate_ms = recorded_ns // 1_000_000
        if self._last_hlc_physical_ms is None or candidate_ms > self._last_hlc_physical_ms:
            self._last_hlc_physical_ms = candidate_ms
            self._last_hlc_logical = 0
        else:
            if self._last_hlc_logical == 0xFFFF_FFFF:
                raise _RequestError(grpc.StatusCode.RESOURCE_EXHAUSTED, "HLC logical limit reached")
            self._last_hlc_logical += 1
        return recorded_at, self._last_hlc_physical_ms, self._last_hlc_logical

    @staticmethod
    def _append_request(request, pending: _PendingRecord):
        return sync_pb2.AppendEventsRequest(
            context=request.context,
            robot_boot_id=request.robot_boot_id,
            compression=sync_pb2.COMPRESSION_NONE,
            batch_hash=_batch_hash(pending.event_wire),
            event_wires=[pending.event_wire],
        )


def _validate_append_response(response, pending: _PendingRecord):
    if len(response.results) != 1 or response.results[0].event_id != pending.event_id:
        raise _RequestError(grpc.StatusCode.INTERNAL, "engramd append receipt is invalid")
    result = response.results[0]
    if result.admission_scope != sync_pb2.EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY:
        raise _RequestError(grpc.StatusCode.INTERNAL, "engramd append receipt scope is invalid")
    if result.status in (
        sync_pb2.EVENT_APPEND_STATUS_ACCEPTED,
        sync_pb2.EVENT_APPEND_STATUS_DUPLICATE,
    ):
        valid = (
            result.reason_code == sync_pb2.EVENT_APPEND_REASON_CODE_UNSPECIFIED
            and response.highest_durable_source_sequence == pending.source_sequence
        )
        terminal = True
    elif result.status in (
        sync_pb2.EVENT_APPEND_STATUS_REJECTED,
        sync_pb2.EVENT_APPEND_STATUS_QUARANTINED,
    ):
        valid = result.reason_code not in (
            sync_pb2.EVENT_APPEND_REASON_CODE_UNSPECIFIED,
            sync_pb2.EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE,
        )
        terminal = True
    elif result.status == sync_pb2.EVENT_APPEND_STATUS_RETRYABLE_ERROR:
        valid = result.reason_code == sync_pb2.EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE
        terminal = False
    else:
        valid = False
        terminal = False
    if not valid:
        raise _RequestError(grpc.StatusCode.INTERNAL, "engramd append receipt is invalid")
    return result, terminal


def _record_response(pending: _PendingRecord, status: int, reason: int, scope: int):
    return generic_robot_adapter_pb2.GenericRobotAdapterServiceRecordResponse(
        event_id=pending.event_id,
        content_hash=pending.content_hash,
        status=status,
        reason_code=reason,
        admission_scope=scope,
    )


def _telemetry_result(status: int) -> str:
    return {
        sync_pb2.EVENT_APPEND_STATUS_ACCEPTED: "accepted",
        sync_pb2.EVENT_APPEND_STATUS_DUPLICATE: "duplicate",
        sync_pb2.EVENT_APPEND_STATUS_REJECTED: "rejected",
        sync_pb2.EVENT_APPEND_STATUS_QUARANTINED: "quarantined",
        sync_pb2.EVENT_APPEND_STATUS_RETRYABLE_ERROR: "retryable_error",
    }.get(status, "error")


def _batch_hash(event_wire: bytes) -> bytes:
    return hashlib.sha256(
        _BATCH_HASH_DOMAIN + struct.pack(">Q", 1) + struct.pack(">Q", len(event_wire)) + event_wire
    ).digest()


def _is_numeric_loopback_endpoint(endpoint: str) -> bool:
    host = ""
    port_text = ""
    if endpoint.startswith("["):
        closing = endpoint.find("]")
        if closing > 1 and endpoint[closing + 1 : closing + 2] == ":":
            host = endpoint[1:closing]
            port_text = endpoint[closing + 2 :]
    elif endpoint.count(":") == 1:
        host, port_text = endpoint.split(":", 1)
    try:
        return ipaddress.ip_address(host).is_loopback and 1 <= int(port_text) <= 65_535
    except ValueError:
        return False


def _is_uuid_v7(value: bytes) -> bool:
    return len(value) == 16 and value[6] >> 4 == 7 and value[8] & 0xC0 == 0x80


def _valid_timestamp(value: Timestamp) -> bool:
    return (
        _MIN_TIMESTAMP_SECONDS <= value.seconds <= _MAX_TIMESTAMP_SECONDS
        and 0 <= value.nanos < 1_000_000_000
    )


def _required_text(value: str, maximum_bytes: int) -> bool:
    encoded = value.encode()
    return bool(value) and value == value.strip(" \t\n\r\f\v") and len(encoded) <= maximum_bytes


def _abort(context, code: grpc.StatusCode, detail: str) -> NoReturn:
    context.abort(code, detail)
    raise AssertionError("grpc context.abort returned")
