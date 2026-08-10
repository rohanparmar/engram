"""Explicit OTLP/HTTP runtime with no host/cloud auto-detection."""

from __future__ import annotations

import logging
import os
import sys
import threading
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass, field
from urllib.parse import urlparse

import requests
from opentelemetry.exporter.otlp.proto.http import Compression
from opentelemetry.exporter.otlp.proto.http._log_exporter import OTLPLogExporter
from opentelemetry.exporter.otlp.proto.http.metric_exporter import OTLPMetricExporter
from opentelemetry.exporter.otlp.proto.http.trace_exporter import OTLPSpanExporter
from opentelemetry.sdk._logs import LoggerProvider, LoggingHandler
from opentelemetry.sdk._logs.export import BatchLogRecordProcessor
from opentelemetry.sdk.metrics import MeterProvider
from opentelemetry.sdk.metrics.export import PeriodicExportingMetricReader
from opentelemetry.sdk.resources import Resource
from opentelemetry.sdk.trace import TracerProvider
from opentelemetry.sdk.trace.export import BatchSpanProcessor

from .conventions import SERVICE_NAMESPACE
from .redaction import SafeJsonLog


class RuntimeConfigurationError(ValueError):
    """An exporter setting would weaken local or secret-free defaults."""


class RuntimeShutdownError(RuntimeError):
    """One or more telemetry components did not stop inside their deadline."""


_EXPORTER_TIMEOUT_SECONDS = 2.0
_PROCESSOR_EXPORT_TIMEOUT_MILLIS = 2_000.0
_PROCESSOR_SCHEDULE_DELAY_MILLIS = 1_000.0
_PROCESSOR_MAX_QUEUE_SIZE = 512
_PROCESSOR_MAX_EXPORT_BATCH_SIZE = 128
_METRIC_EXPORT_INTERVAL_MILLIS = 5_000.0
_OTLP_HEADERS = {"Content-Type": "application/x-protobuf"}
_OTEL_ENVIRONMENT_LOCK = threading.Lock()


@dataclass(slots=True)
class OtlpHttpRuntime:
    """Trace, metric, and log providers exporting to one reviewed collector."""

    tracer_provider: TracerProvider
    meter_provider: MeterProvider
    logger_provider: LoggerProvider
    _logger: logging.Logger
    _sessions: tuple[requests.Session, requests.Session, requests.Session] = field(repr=False)
    _exporters: tuple[object, object, object] = field(repr=False)
    _shutdown_timeout_seconds: float = field(repr=False)

    @classmethod
    def create(
        cls,
        *,
        service_name: str,
        service_version: str,
        collector_base_url: str = "http://127.0.0.1:4318",
        shutdown_timeout_seconds: float = 3.0,
    ) -> OtlpHttpRuntime:
        base_url = _validate_local_collector(collector_base_url)
        if (
            isinstance(shutdown_timeout_seconds, bool)
            or not isinstance(shutdown_timeout_seconds, (int, float))
            or not 0 < shutdown_timeout_seconds <= 10
        ):
            raise RuntimeConfigurationError(
                "shutdown_timeout_seconds must be greater than 0 and at most 10"
            )
        resource = Resource(
            attributes={
                "service.name": service_name,
                "service.namespace": SERVICE_NAMESPACE,
                "service.version": service_version,
            }
        )

        sessions = (_new_export_session(), _new_export_session(), _new_export_session())
        try:
            with _without_ambient_otel_configuration():
                span_exporter = OTLPSpanExporter(
                    endpoint=f"{base_url}/v1/traces",
                    headers=dict(_OTLP_HEADERS),
                    timeout=_EXPORTER_TIMEOUT_SECONDS,
                    compression=Compression.NoCompression,
                    session=sessions[0],
                )
                metric_exporter = OTLPMetricExporter(
                    endpoint=f"{base_url}/v1/metrics",
                    headers=dict(_OTLP_HEADERS),
                    timeout=_EXPORTER_TIMEOUT_SECONDS,
                    compression=Compression.NoCompression,
                    session=sessions[1],
                )
                log_exporter = OTLPLogExporter(
                    endpoint=f"{base_url}/v1/logs",
                    headers=dict(_OTLP_HEADERS),
                    timeout=_EXPORTER_TIMEOUT_SECONDS,
                    compression=Compression.NoCompression,
                    session=sessions[2],
                )

                tracer_provider = TracerProvider(resource=resource)
                tracer_provider.add_span_processor(
                    BatchSpanProcessor(
                        span_exporter,
                        max_queue_size=_PROCESSOR_MAX_QUEUE_SIZE,
                        schedule_delay_millis=_PROCESSOR_SCHEDULE_DELAY_MILLIS,
                        max_export_batch_size=_PROCESSOR_MAX_EXPORT_BATCH_SIZE,
                        export_timeout_millis=_PROCESSOR_EXPORT_TIMEOUT_MILLIS,
                    )
                )

                metric_reader = PeriodicExportingMetricReader(
                    metric_exporter,
                    export_interval_millis=_METRIC_EXPORT_INTERVAL_MILLIS,
                    export_timeout_millis=_PROCESSOR_EXPORT_TIMEOUT_MILLIS,
                )
                meter_provider = MeterProvider(resource=resource, metric_readers=[metric_reader])

                logger_provider = LoggerProvider(resource=resource)
                logger_provider.add_log_record_processor(
                    BatchLogRecordProcessor(
                        log_exporter,
                        max_queue_size=_PROCESSOR_MAX_QUEUE_SIZE,
                        schedule_delay_millis=_PROCESSOR_SCHEDULE_DELAY_MILLIS,
                        max_export_batch_size=_PROCESSOR_MAX_EXPORT_BATCH_SIZE,
                        export_timeout_millis=_PROCESSOR_EXPORT_TIMEOUT_MILLIS,
                    )
                )
        except BaseException:
            for session in sessions:
                session.close()
            raise
        logger = logging.getLogger(f"engram.telemetry.{service_name}")
        logger.setLevel(logging.INFO)
        logger.handlers.clear()
        logger.propagate = False
        console = logging.StreamHandler(sys.stdout)
        console.setFormatter(logging.Formatter("%(message)s"))
        logger.addHandler(console)
        logger.addHandler(LoggingHandler(logger_provider=logger_provider))

        return cls(
            tracer_provider=tracer_provider,
            meter_provider=meter_provider,
            logger_provider=logger_provider,
            _logger=logger,
            _sessions=sessions,
            _exporters=(span_exporter, metric_exporter, log_exporter),
            _shutdown_timeout_seconds=float(shutdown_timeout_seconds),
        )

    def emit_log(self, record: SafeJsonLog) -> None:
        self._logger.info(record.render())

    def shutdown(self) -> None:
        self._logger.handlers.clear()
        failed = False
        for callback in (
            self.logger_provider.shutdown,
            self.meter_provider.shutdown,
            self.tracer_provider.shutdown,
        ):
            if not _run_bounded_call(callback, timeout_seconds=self._shutdown_timeout_seconds):
                failed = True
        if failed:
            raise RuntimeShutdownError("telemetry runtime shutdown failed") from None


def _new_export_session() -> requests.Session:
    session = requests.Session()
    session.trust_env = False
    session.auth = None
    session.headers.clear()
    session.proxies.clear()
    return session


@contextmanager
def _without_ambient_otel_configuration() -> Iterator[None]:
    """Keep pinned exporter construction independent of ambient OTEL_* input."""

    with _OTEL_ENVIRONMENT_LOCK:
        removed = {key: value for key, value in os.environ.items() if key.startswith("OTEL_")}
        for key in removed:
            del os.environ[key]
        try:
            yield
        finally:
            os.environ.update(removed)


def _run_bounded_call(callback: Callable[[], object], *, timeout_seconds: float) -> bool:
    """Run one synchronous shutdown on a daemon thread under a hard caller bound."""

    completed = threading.Event()
    failed = False

    def invoke() -> None:
        nonlocal failed
        try:
            callback()
        except BaseException:
            failed = True
        finally:
            completed.set()

    threading.Thread(target=invoke, name="engram-otel-shutdown", daemon=True).start()
    return completed.wait(timeout_seconds) and not failed


def _validate_local_collector(value: str) -> str:
    parsed = urlparse(value)
    try:
        port = parsed.port
    except ValueError as error:
        raise RuntimeConfigurationError("collector_base_url has an invalid port") from error
    if (
        parsed.scheme != "http"
        or parsed.hostname not in {"127.0.0.1", "localhost", "otel-collector"}
        or port is None
        or not 1 <= port <= 65535
        or (parsed.hostname == "otel-collector" and port != 4318)
        or parsed.username is not None
        or parsed.password is not None
        or parsed.params
        or parsed.query
        or parsed.fragment
        or parsed.path not in {"", "/"}
    ):
        raise RuntimeConfigurationError(
            "collector_base_url must be a reviewed loopback OTLP/HTTP endpoint or "
            "otel-collector:4318"
        )
    return value.rstrip("/")
