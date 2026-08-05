"""Private hello path over real loopback gRPC and a real local NATS broker."""

from __future__ import annotations

import asyncio
import json
from collections.abc import Awaitable, Callable, Mapping, Sequence
from dataclasses import dataclass
from time import perf_counter
from urllib.parse import urlparse

import grpc
from nats.aio.client import Client as NatsClient
from nats.aio.subscription import Subscription
from opentelemetry import metrics, trace
from opentelemetry.context import Context
from opentelemetry.trace import Span, SpanContext, SpanKind, Tracer

from .conventions import FORBIDDEN_KEY_FRAGMENTS, HELLO_DURATION, HELLO_REQUESTS
from .identity import SafeIdentity
from .nats_boundary import RawValidatedNatsHeaders, StrictNatsClient
from .propagation import (
    PROPAGATION_FIELDS,
    TRACEPARENT,
    extract_grpc_metadata,
    extract_nats_headers,
    inject_grpc_metadata,
    inject_nats_headers,
)
from .redaction import LogEvent, LogLevel, SafeJsonLog

PRIVATE_GRPC_SERVICE = "engram.telemetry.internal.Hello"
PRIVATE_GRPC_METHOD = f"/{PRIVATE_GRPC_SERVICE}/Relay"
PRIVATE_NATS_SUBJECT = "engram.hello"
SPAN_CHAIN = (
    "hello.request",
    "hello.grpc.client",
    "hello.grpc.server",
    "hello.nats.publish",
    "hello.nats.consume",
)
_GRPC_MESSAGE_OPTIONS = (
    ("grpc.max_receive_message_length", 1),
    ("grpc.max_send_message_length", 1),
)
_GRPC_CHANNEL_OPTIONS = (("grpc.enable_http_proxy", 0), *_GRPC_MESSAGE_OPTIONS)


class TransportConfigurationError(ValueError):
    """A private transport endpoint is not bounded to the reviewed local scope."""


class TransportIntegrityError(RuntimeError):
    """A real transport hop violated the private hello contract."""


@dataclass(frozen=True, slots=True)
class SpanHop:
    name: str
    trace_id: str
    span_id: str
    parent_span_id: str | None


@dataclass(frozen=True, slots=True)
class HelloReceipt:
    grpc_metadata: tuple[tuple[str, str], ...]
    grpc_observed_fields: tuple[str, ...]
    grpc_socket: str
    nats_headers: dict[str, str]
    nats_observed_fields: tuple[str, ...]
    nats_socket: str
    spans: tuple[SpanHop, ...]
    log_lines: tuple[str, ...]

    def __post_init__(self) -> None:
        _validate_receipt(self)

    def render_transport_receipt(self) -> str:
        """Render a value-free carrier receipt for the destructive lifecycle test."""

        return json.dumps(
            {
                "kind": "engram.private_transport_receipt",
                "schema_version": 1,
                "grpc": {
                    "method": PRIVATE_GRPC_METHOD,
                    "socket": self.grpc_socket,
                    "transport": "loopback-http2",
                    "injected_fields": sorted(key.lower() for key, _ in self.grpc_metadata),
                    "observed_fields": list(self.grpc_observed_fields),
                },
                "nats": {
                    "subject": PRIVATE_NATS_SUBJECT,
                    "socket": self.nats_socket,
                    "transport": "loopback-broker",
                    "published_fields": sorted(key.lower() for key in self.nats_headers),
                    "observed_fields": list(self.nats_observed_fields),
                },
                "spans": [
                    {
                        "name": hop.name,
                        "trace_id": hop.trace_id,
                        "span_id": hop.span_id,
                        "parent_span_id": hop.parent_span_id,
                    }
                    for hop in self.spans
                ],
            },
            sort_keys=True,
            separators=(",", ":"),
        )


class HelloSignals:
    """Reusable low-cardinality instruments for the private hello path."""

    def __init__(self, meter: metrics.Meter) -> None:
        self._requests = meter.create_counter(
            HELLO_REQUESTS,
            unit="{request}",
            description="Completed private hello operations",
        )
        self._duration = meter.create_histogram(
            HELLO_DURATION,
            unit="s",
            description="Private hello operation duration",
        )

    def record(self, *, operation: str, transport: str, started: float) -> None:
        attributes = {
            "engram.operation": operation,
            "engram.result": "ok",
        }
        if transport == "grpc":
            attributes["rpc.system.name"] = "grpc"
        elif transport == "nats":
            attributes["messaging.system"] = "nats"
        self._requests.add(1, attributes)
        self._duration.record(max(0.0, perf_counter() - started), attributes)


async def run_hello_chain(
    *,
    tracer: Tracer,
    signals: HelloSignals,
    identity: SafeIdentity,
    version: str,
    nats_url: str = "nats://127.0.0.1:4222",
    service: str = "engram-hello",
    timeout_seconds: float = 10.0,
    cleanup_timeout_seconds: float = 1.0,
    log_emitter: Callable[[SafeJsonLog], None] | None = None,
) -> HelloReceipt:
    """Cross a real loopback HTTP/2 gRPC hop and a real loopback NATS broker."""

    reviewed_nats_url = _validate_loopback_nats_url(nats_url)
    if (
        isinstance(timeout_seconds, bool)
        or not isinstance(timeout_seconds, (int, float))
        or not 0 < timeout_seconds <= 30
    ):
        raise TransportConfigurationError("timeout_seconds must be greater than 0 and at most 30")
    if (
        isinstance(cleanup_timeout_seconds, bool)
        or not isinstance(cleanup_timeout_seconds, (int, float))
        or not 0 < cleanup_timeout_seconds <= 5
    ):
        raise TransportConfigurationError(
            "cleanup_timeout_seconds must be greater than 0 and at most 5"
        )

    try:
        async with asyncio.timeout(timeout_seconds):
            return await _run_network_chain(
                tracer=tracer,
                signals=signals,
                identity=identity,
                version=version,
                nats_url=reviewed_nats_url,
                service=service,
                timeout_seconds=float(timeout_seconds),
                cleanup_timeout_seconds=float(cleanup_timeout_seconds),
                log_emitter=log_emitter,
            )
    except TimeoutError as error:
        raise TransportIntegrityError(
            "private transport chain exceeded its bounded timeout"
        ) from error


async def _run_network_chain(
    *,
    tracer: Tracer,
    signals: HelloSignals,
    identity: SafeIdentity,
    version: str,
    nats_url: str,
    service: str,
    timeout_seconds: float,
    cleanup_timeout_seconds: float,
    log_emitter: Callable[[SafeJsonLog], None] | None,
) -> HelloReceipt:
    log_lines: list[str] = []
    base_attributes = identity.span_attributes()
    grpc_metadata: tuple[tuple[str, str], ...] | None = None
    grpc_observed_fields: tuple[str, ...] = ()
    grpc_socket = ""
    nats_headers: dict[str, str] | None = None
    nats_socket = ""
    server_hop: SpanHop | None = None
    publish_hop: SpanHop | None = None
    nats_client: NatsClient | None = None
    subscription: Subscription | None = None
    server: grpc.aio.Server | None = None
    channel: grpc.aio.Channel | None = None
    primary_failure = False

    async def relay(request: bytes, context: grpc.aio.ServicerContext) -> bytes:
        nonlocal grpc_observed_fields, grpc_socket, nats_headers, publish_hop, server_hop
        if request != b"":
            await context.abort(grpc.StatusCode.INVALID_ARGUMENT, "private hello requires no body")
        if nats_client is None:
            await context.abort(grpc.StatusCode.UNAVAILABLE, "private NATS client is unavailable")

        observed_metadata = tuple((item.key, item.value) for item in context.invocation_metadata())
        peer = context.peer()
        peer_port = peer.rpartition(":")[2]
        if not peer.startswith("ipv4:127.0.0.1:") or not peer_port.isdigit():
            await context.abort(
                grpc.StatusCode.PERMISSION_DENIED, "private gRPC peer is not loopback"
            )
        grpc_socket = "ipv4-loopback-ephemeral"
        grpc_observed_fields = _validate_grpc_observed_fields(observed_metadata)
        grpc_parent = extract_grpc_metadata(observed_metadata)
        server_started = perf_counter()
        with tracer.start_as_current_span(
            "hello.grpc.server",
            context=grpc_parent,
            kind=SpanKind.SERVER,
            attributes={
                **base_attributes,
                "rpc.system.name": "grpc",
                "rpc.method": PRIVATE_GRPC_METHOD.removeprefix("/"),
            },
        ) as server_span:
            server_hop = _span_hop("hello.grpc.server", server_span, grpc_parent)
            signals.record(operation="hello.grpc.server", transport="grpc", started=server_started)
            publish_started = perf_counter()
            with tracer.start_as_current_span(
                "hello.nats.publish",
                kind=SpanKind.PRODUCER,
                attributes={
                    **base_attributes,
                    "messaging.system": "nats",
                    "messaging.destination.template": PRIVATE_NATS_SUBJECT,
                    "messaging.operation.name": "publish",
                    "messaging.operation.type": "send",
                },
            ) as publish_span:
                publish_hop = _span_hop(
                    "hello.nats.publish", publish_span, trace.set_span_in_context(server_span)
                )
                nats_headers = inject_nats_headers()
                _validate_trace_fields(nats_headers)
                await nats_client.publish(PRIVATE_NATS_SUBJECT, b"", headers=nats_headers)
                await nats_client.flush(timeout=timeout_seconds)
                signals.record(
                    operation="hello.nats.publish", transport="nats", started=publish_started
                )
        return b""

    try:
        nats_client = StrictNatsClient()
        await nats_client.connect(
            servers=[nats_url],
            name="engram-private-hello",
            allow_reconnect=False,
            max_reconnect_attempts=0,
            connect_timeout=min(2.0, timeout_seconds),
        )
        connected_url = nats_client.connected_url
        if (
            connected_url is None
            or connected_url.hostname != "127.0.0.1"
            or connected_url.port != urlparse(nats_url).port
        ):
            raise TransportIntegrityError(
                "NATS client did not connect to the reviewed loopback socket"
            )
        nats_socket = "loopback-tcp"
        subscription = await nats_client.subscribe(PRIVATE_NATS_SUBJECT)
        await nats_client.flush(timeout=timeout_seconds)

        server = grpc.aio.server(options=_GRPC_MESSAGE_OPTIONS)
        method_handler = grpc.unary_unary_rpc_method_handler(
            relay,
            request_deserializer=lambda payload: payload,
            response_serializer=lambda payload: payload,
        )
        server.add_generic_rpc_handlers(
            (grpc.method_handlers_generic_handler(PRIVATE_GRPC_SERVICE, {"Relay": method_handler}),)
        )
        grpc_port = server.add_insecure_port("127.0.0.1:0")
        if grpc_port <= 0:
            raise TransportIntegrityError("private gRPC server could not bind loopback")
        await server.start()

        channel = grpc.aio.insecure_channel(
            f"127.0.0.1:{grpc_port}",
            options=_GRPC_CHANNEL_OPTIONS,
        )
        relay_call = channel.unary_unary(
            PRIVATE_GRPC_METHOD,
            request_serializer=lambda payload: payload,
            response_deserializer=lambda payload: payload,
        )

        root_started = perf_counter()
        with tracer.start_as_current_span(
            "hello.request",
            context=Context(),
            kind=SpanKind.SERVER,
            attributes=base_attributes,
        ) as root_span:
            root_hop = _span_hop("hello.request", root_span, Context())
            started_log = SafeJsonLog(
                level=LogLevel.INFO,
                service=service,
                version=version,
                identity=identity,
                reason_code="HELLO_STARTED",
                event=LogEvent.HELLO_STARTED,
            )
            log_lines.append(started_log.render())
            if log_emitter is not None:
                log_emitter(started_log)
            signals.record(operation="hello.request", transport="internal", started=root_started)

            client_started = perf_counter()
            with tracer.start_as_current_span(
                "hello.grpc.client",
                kind=SpanKind.CLIENT,
                attributes={
                    **base_attributes,
                    "rpc.system.name": "grpc",
                    "rpc.method": PRIVATE_GRPC_METHOD.removeprefix("/"),
                },
            ) as client_span:
                client_hop = _span_hop(
                    "hello.grpc.client", client_span, trace.set_span_in_context(root_span)
                )
                grpc_metadata = inject_grpc_metadata()
                _validate_trace_fields(dict(grpc_metadata))
                response = await relay_call(b"", metadata=grpc_metadata, timeout=timeout_seconds)
                if response != b"":
                    raise TransportIntegrityError(
                        "private gRPC response unexpectedly carried a body"
                    )
                signals.record(
                    operation="hello.grpc.client", transport="grpc", started=client_started
                )

            message = await subscription.next_msg(timeout=timeout_seconds)
            if message.subject != PRIVATE_NATS_SUBJECT or message.data != b"" or message.reply:
                raise TransportIntegrityError("private NATS message shape drifted")
            if not isinstance(message.headers, RawValidatedNatsHeaders):
                raise TransportIntegrityError(
                    "private NATS headers bypassed raw boundary validation"
                )
            if message.headers.rejection is not None:
                raise TransportIntegrityError(
                    "private NATS headers failed raw boundary validation"
                )
            observed_headers: Mapping[str, str | Sequence[str]] = message.headers
            nats_observed_fields = _validate_nats_observed_fields(observed_headers)
            nats_parent = extract_nats_headers(observed_headers)
            consume_started = perf_counter()
            with tracer.start_as_current_span(
                "hello.nats.consume",
                context=nats_parent,
                kind=SpanKind.CONSUMER,
                attributes={
                    **base_attributes,
                    "messaging.system": "nats",
                    "messaging.destination.template": PRIVATE_NATS_SUBJECT,
                    "messaging.operation.name": "process",
                    "messaging.operation.type": "process",
                },
            ) as consume_span:
                consume_hop = _span_hop("hello.nats.consume", consume_span, nats_parent)
                signals.record(
                    operation="hello.nats.consume", transport="nats", started=consume_started
                )
                completed_log = SafeJsonLog(
                    level=LogLevel.INFO,
                    service=service,
                    version=version,
                    identity=identity,
                    reason_code="HELLO_OK",
                    event=LogEvent.HELLO_COMPLETED,
                )
                log_lines.append(completed_log.render())
                if log_emitter is not None:
                    log_emitter(completed_log)

        if (
            grpc_metadata is None
            or nats_headers is None
            or server_hop is None
            or publish_hop is None
        ):
            raise TransportIntegrityError("private transport chain did not complete every hop")
        return HelloReceipt(
            grpc_metadata=grpc_metadata,
            grpc_observed_fields=grpc_observed_fields,
            grpc_socket=grpc_socket,
            nats_headers=nats_headers,
            nats_observed_fields=nats_observed_fields,
            nats_socket=nats_socket,
            spans=(root_hop, client_hop, server_hop, publish_hop, consume_hop),
            log_lines=tuple(log_lines),
        )
    except BaseException:
        primary_failure = True
        raise
    finally:
        cleanup_steps = (
            ("grpc-channel", None if channel is None else channel.close),
            ("grpc-server", None if server is None else lambda: server.stop(0)),
            ("nats-subscription", None if subscription is None else subscription.unsubscribe),
            (
                "nats-client",
                None if nats_client is None or nats_client.is_closed else nats_client.close,
            ),
        )
        await _run_bounded_cleanup_steps(
            cleanup_steps,
            timeout_seconds=cleanup_timeout_seconds,
            primary_failure=primary_failure,
        )


async def _run_bounded_cleanup_steps(
    steps: Sequence[tuple[str, Callable[[], Awaitable[object]] | None]],
    *,
    timeout_seconds: float,
    primary_failure: bool,
) -> None:
    """Run each cooperative async cleanup under its own independent deadline."""

    cleanup_failed = False
    cancellation: asyncio.CancelledError | None = None
    for _name, cleanup in steps:
        if cleanup is None:
            continue
        try:
            await asyncio.wait_for(cleanup(), timeout=timeout_seconds)
        except asyncio.CancelledError as error:
            if cancellation is None:
                cancellation = error
            cleanup_failed = True
        except BaseException:
            cleanup_failed = True
    if primary_failure:
        return
    if cancellation is not None:
        raise cancellation
    if cleanup_failed:
        raise TransportIntegrityError("private transport cleanup failed") from None


def _validate_loopback_nats_url(value: str) -> str:
    if not isinstance(value, str):
        raise TransportConfigurationError("nats_url must be a loopback NATS URL")
    parsed = urlparse(value)
    try:
        port = parsed.port
    except ValueError as error:
        raise TransportConfigurationError("nats_url has an invalid port") from error
    if (
        parsed.scheme != "nats"
        or parsed.hostname != "127.0.0.1"
        or port is None
        or not 1 <= port <= 65535
        or parsed.username is not None
        or parsed.password is not None
        or parsed.params
        or parsed.query
        or parsed.fragment
        or parsed.path not in {"", "/"}
    ):
        raise TransportConfigurationError(
            "nats_url must be an unauthenticated numeric IPv4 loopback nats:// endpoint "
            "with an explicit port"
        )
    return value.rstrip("/")


def _validate_trace_fields(carrier: Mapping[str, object]) -> tuple[str, ...]:
    fields = tuple(sorted(key.lower() for key in carrier))
    if TRACEPARENT not in fields or not set(fields) <= PROPAGATION_FIELDS:
        raise TransportIntegrityError("transport carrier contains non-W3C trace fields")
    return fields


def _validate_grpc_observed_fields(
    metadata: Sequence[tuple[str, str | bytes]],
) -> tuple[str, ...]:
    fields = tuple(sorted(key.lower() for key, _ in metadata))
    _reject_sensitive_fields(fields)
    trace_fields = {field for field in fields if field in PROPAGATION_FIELDS}
    if TRACEPARENT not in trace_fields or not set(fields) <= PROPAGATION_FIELDS | {"user-agent"}:
        raise TransportIntegrityError("gRPC server observed unreviewed caller metadata")
    return fields


def _validate_nats_observed_fields(
    headers: Mapping[str, str | Sequence[str]],
) -> tuple[str, ...]:
    fields = _validate_trace_fields(headers)
    _reject_sensitive_fields(fields)
    return fields


def _reject_sensitive_fields(fields: Sequence[str]) -> None:
    for field in fields:
        normalized = field.lower()
        if normalized == "baggage" or any(
            fragment in normalized for fragment in FORBIDDEN_KEY_FRAGMENTS
        ):
            raise TransportIntegrityError("transport carrier contains a sensitive field")


def _span_hop(name: str, span: Span, parent: Context) -> SpanHop:
    span_context = span.get_span_context()
    parent_context: SpanContext = trace.get_current_span(parent).get_span_context()
    return SpanHop(
        name=name,
        trace_id=f"{span_context.trace_id:032x}",
        span_id=f"{span_context.span_id:016x}",
        parent_span_id=f"{parent_context.span_id:016x}" if parent_context.is_valid else None,
    )


def _validate_receipt(receipt: HelloReceipt) -> None:
    _validate_trace_fields(dict(receipt.grpc_metadata))
    _validate_trace_fields(receipt.nats_headers)
    extract_grpc_metadata(receipt.grpc_metadata)
    extract_nats_headers(receipt.nats_headers)
    _reject_sensitive_fields(receipt.grpc_observed_fields)
    _reject_sensitive_fields(receipt.nats_observed_fields)
    if TRACEPARENT not in receipt.grpc_observed_fields or not set(
        receipt.grpc_observed_fields
    ) <= PROPAGATION_FIELDS | {"user-agent"}:
        raise TransportIntegrityError("gRPC receipt contains unreviewed observed fields")
    if (
        TRACEPARENT not in receipt.nats_observed_fields
        or not set(receipt.nats_observed_fields) <= PROPAGATION_FIELDS
    ):
        raise TransportIntegrityError("NATS receipt contains unreviewed observed fields")
    if receipt.grpc_socket != "ipv4-loopback-ephemeral":
        raise TransportIntegrityError("gRPC receipt lacks a real loopback socket proof")
    if receipt.nats_socket != "loopback-tcp":
        raise TransportIntegrityError("NATS receipt lacks a real loopback broker proof")
    if tuple(hop.name for hop in receipt.spans) != SPAN_CHAIN:
        raise TransportIntegrityError("private transport span sequence drifted")
    if len({hop.trace_id for hop in receipt.spans}) != 1:
        raise TransportIntegrityError("private transport spans do not share one trace ID")
    if len({hop.span_id for hop in receipt.spans}) != len(SPAN_CHAIN):
        raise TransportIntegrityError("private transport span IDs are not unique")
    if receipt.spans[0].parent_span_id is not None:
        raise TransportIntegrityError("private transport root inherited ambient context")
    for parent, child in zip(receipt.spans[:-1], receipt.spans[1:], strict=True):
        if child.parent_span_id != parent.span_id:
            raise TransportIntegrityError("private transport parent chain is discontinuous")
