"""Explicit OTLP/HTTP runtime with no host/cloud auto-detection."""

from __future__ import annotations

import logging
import sys
from dataclasses import dataclass
from urllib.parse import urlparse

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


@dataclass(slots=True)
class OtlpHttpRuntime:
    """Trace, metric, and log providers exporting to one reviewed collector."""

    tracer_provider: TracerProvider
    meter_provider: MeterProvider
    logger_provider: LoggerProvider
    _logger: logging.Logger

    @classmethod
    def create(
        cls,
        *,
        service_name: str,
        service_version: str,
        collector_base_url: str = "http://127.0.0.1:4318",
    ) -> OtlpHttpRuntime:
        base_url = _validate_local_collector(collector_base_url)
        resource = Resource(
            attributes={
                "service.name": service_name,
                "service.namespace": SERVICE_NAMESPACE,
                "service.version": service_version,
            }
        )

        tracer_provider = TracerProvider(resource=resource)
        tracer_provider.add_span_processor(
            BatchSpanProcessor(OTLPSpanExporter(endpoint=f"{base_url}/v1/traces"))
        )

        metric_reader = PeriodicExportingMetricReader(
            OTLPMetricExporter(endpoint=f"{base_url}/v1/metrics")
        )
        meter_provider = MeterProvider(resource=resource, metric_readers=[metric_reader])

        logger_provider = LoggerProvider(resource=resource)
        logger_provider.add_log_record_processor(
            BatchLogRecordProcessor(OTLPLogExporter(endpoint=f"{base_url}/v1/logs"))
        )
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
        )

    def emit_log(self, record: SafeJsonLog) -> None:
        self._logger.info(record.render())

    def shutdown(self) -> None:
        self.tracer_provider.shutdown()
        self.meter_provider.shutdown()
        self.logger_provider.shutdown()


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
