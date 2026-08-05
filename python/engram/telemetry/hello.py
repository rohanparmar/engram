"""Private hello path proving traces, metrics, logs, gRPC, and NATS carriers."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from time import perf_counter

from opentelemetry import metrics
from opentelemetry.context import Context
from opentelemetry.trace import SpanKind, Tracer

from .conventions import HELLO_DURATION, HELLO_REQUESTS
from .identity import SafeIdentity
from .propagation import (
    extract_grpc_metadata,
    extract_nats_headers,
    inject_grpc_metadata,
    inject_nats_headers,
)
from .redaction import LogEvent, LogLevel, SafeJsonLog


@dataclass(frozen=True, slots=True)
class HelloReceipt:
    grpc_metadata: tuple[tuple[str, str], ...]
    nats_headers: dict[str, str]
    log_lines: tuple[str, ...]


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


def run_hello_chain(
    *,
    tracer: Tracer,
    signals: HelloSignals,
    identity: SafeIdentity,
    service: str = "engram-hello",
    version: str = "0.0.0",
    log_emitter: Callable[[SafeJsonLog], None] | None = None,
) -> HelloReceipt:
    """Run a private in-process representation of gRPC -> NATS propagation."""

    log_lines: list[str] = []
    base_attributes = identity.span_attributes()
    started = perf_counter()
    with tracer.start_as_current_span(
        "hello.request", kind=SpanKind.SERVER, attributes=base_attributes
    ):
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
        signals.record(operation="hello.request", transport="internal", started=started)

        grpc_started = perf_counter()
        with tracer.start_as_current_span(
            "hello.grpc.client",
            kind=SpanKind.CLIENT,
            attributes={
                **base_attributes,
                "rpc.system.name": "grpc",
                "rpc.method": "engram.telemetry.internal.Hello/Relay",
            },
        ):
            grpc_metadata = inject_grpc_metadata()
            signals.record(operation="hello.grpc.client", transport="grpc", started=grpc_started)

        grpc_parent: Context = extract_grpc_metadata(grpc_metadata)
        server_started = perf_counter()
        with tracer.start_as_current_span(
            "hello.grpc.server",
            context=grpc_parent,
            kind=SpanKind.SERVER,
            attributes={
                **base_attributes,
                "rpc.system.name": "grpc",
                "rpc.method": "engram.telemetry.internal.Hello/Relay",
            },
        ):
            signals.record(operation="hello.grpc.server", transport="grpc", started=server_started)
            publish_started = perf_counter()
            with tracer.start_as_current_span(
                "hello.nats.publish",
                kind=SpanKind.PRODUCER,
                attributes={
                    **base_attributes,
                    "messaging.system": "nats",
                    "messaging.destination.template": "engram.hello",
                    "messaging.operation.name": "publish",
                    "messaging.operation.type": "send",
                },
            ):
                nats_headers = inject_nats_headers()
                signals.record(
                    operation="hello.nats.publish", transport="nats", started=publish_started
                )

        nats_parent = extract_nats_headers(nats_headers)
        consume_started = perf_counter()
        with tracer.start_as_current_span(
            "hello.nats.consume",
            context=nats_parent,
            kind=SpanKind.CONSUMER,
            attributes={
                **base_attributes,
                "messaging.system": "nats",
                "messaging.destination.template": "engram.hello",
                "messaging.operation.name": "process",
                "messaging.operation.type": "process",
            },
        ):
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

    return HelloReceipt(
        grpc_metadata=grpc_metadata,
        nats_headers=nats_headers,
        log_lines=tuple(log_lines),
    )
