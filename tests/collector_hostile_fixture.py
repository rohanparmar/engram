#!/usr/bin/env python3
"""Send hostile OTLP protobufs to the localhost collector redaction boundary."""

from __future__ import annotations

import argparse
import re
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Mapping, Sequence
from typing import TypeAlias

from google.protobuf.message import DecodeError, Message
from opentelemetry.proto.collector.logs.v1.logs_service_pb2 import (
    ExportLogsServiceRequest,
    ExportLogsServiceResponse,
)
from opentelemetry.proto.collector.metrics.v1.metrics_service_pb2 import (
    ExportMetricsServiceRequest,
    ExportMetricsServiceResponse,
)
from opentelemetry.proto.collector.trace.v1.trace_service_pb2 import (
    ExportTraceServiceRequest,
    ExportTraceServiceResponse,
)
from opentelemetry.proto.common.v1.common_pb2 import (
    AnyValue,
    ArrayValue,
    EntityRef,
    InstrumentationScope,
    KeyValue,
    KeyValueList,
)
from opentelemetry.proto.logs.v1.logs_pb2 import LogRecord, ResourceLogs, ScopeLogs
from opentelemetry.proto.metrics.v1.metrics_pb2 import (
    Exemplar,
    Gauge,
    Metric,
    NumberDataPoint,
    ResourceMetrics,
    ScopeMetrics,
    Sum,
)
from opentelemetry.proto.resource.v1.resource_pb2 import Resource
from opentelemetry.proto.trace.v1.trace_pb2 import ResourceSpans, ScopeSpans, Span, Status

Scalar: TypeAlias = str | bool | int | float
Value: TypeAlias = Scalar | Mapping[str, "Value"] | Sequence["Value"]
ResponseType: TypeAlias = type[Message]


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """Keep the hostile proof on its validated numeric loopback origin."""

    def redirect_request(  # type: ignore[override]
        self,
        request: urllib.request.Request,
        file_pointer: object,
        code: int,
        message: str,
        headers: object,
        new_url: str,
    ) -> None:
        return None


LOOPBACK_OPENER = urllib.request.build_opener(
    urllib.request.ProxyHandler({}),
    NoRedirect(),
)


def parse_arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--endpoint", required=True)
    parser.add_argument("--sentinel", required=True)
    return parser.parse_args()


def validate_endpoint(raw: str) -> str:
    parsed = urllib.parse.urlsplit(raw)
    if (
        parsed.scheme != "http"
        or parsed.hostname != "127.0.0.1"
        or parsed.port is None
        or parsed.username is not None
        or parsed.password is not None
        or parsed.path not in ("", "/")
        or parsed.query
        or parsed.fragment
    ):
        raise ValueError("endpoint must be an explicit numeric IPv4 loopback HTTP origin")
    return f"http://127.0.0.1:{parsed.port}"


def validate_sentinel(raw: str) -> str:
    if re.fullmatch(r"HOSTILE-OTLP-[0-9a-f]{24}", raw) is None:
        raise ValueError("sentinel must use the bounded hostile-fixture format")
    return raw


def any_value(value: Value) -> AnyValue:
    if isinstance(value, str):
        return AnyValue(string_value=value)
    if isinstance(value, bool):
        return AnyValue(bool_value=value)
    if isinstance(value, int):
        return AnyValue(int_value=value)
    if isinstance(value, float):
        return AnyValue(double_value=value)
    if isinstance(value, Mapping):
        return AnyValue(
            kvlist_value=KeyValueList(
                values=[key_value(key, nested) for key, nested in value.items()]
            )
        )
    return AnyValue(array_value=ArrayValue(values=[any_value(nested) for nested in value]))


def key_value(key: str, value: Value) -> KeyValue:
    return KeyValue(key=key, value=any_value(value))


def hostile_resource(sentinel: str) -> Resource:
    return Resource(
        attributes=[
            key_value("service.name", sentinel),
            key_value("service.namespace", sentinel),
            key_value("service.version", sentinel),
            key_value(f"password.{sentinel}", {"token": [sentinel]}),
        ],
        entity_refs=[
            EntityRef(
                schema_url=sentinel,
                type=sentinel,
                id_keys=[sentinel],
                description_keys=[sentinel],
            )
        ],
    )


def hostile_scope(sentinel: str) -> InstrumentationScope:
    return InstrumentationScope(
        name=sentinel,
        version=sentinel,
        attributes=[key_value(f"credential.{sentinel}", sentinel)],
    )


def trace_request(sentinel: str) -> ExportTraceServiceRequest:
    linked_span = Span(
        trace_id=b"\x11" * 16,
        span_id=b"\x22" * 8,
        trace_state=f"vendor={sentinel}",
        name="hello.request",
        start_time_unix_nano=1,
        end_time_unix_nano=2,
        attributes=[
            key_value("engram.operation", sentinel),
            key_value(f"payload.{sentinel}", {"secret": sentinel}),
        ],
        status=Status(message=sentinel),
    )
    linked_span.events.add(
        name=sentinel,
        time_unix_nano=1,
        attributes=[key_value(f"evidence.{sentinel}", sentinel)],
    )
    linked_span.links.add(
        trace_id=b"\x33" * 16,
        span_id=b"\x44" * 8,
        trace_state=f"vendor={sentinel}",
        attributes=[key_value(f"authorization.{sentinel}", sentinel)],
    )
    unlinked_span = Span(
        trace_id=b"\x11" * 16,
        span_id=b"\x55" * 8,
        trace_state=f"vendor={sentinel}",
        name="hello.grpc.client",
        start_time_unix_nano=1,
        end_time_unix_nano=2,
        attributes=[
            key_value("engram.operation", sentinel),
            key_value(f"payload.{sentinel}", {"secret": sentinel}),
        ],
        status=Status(message=sentinel),
    )
    unlinked_span.events.add(
        name=sentinel,
        time_unix_nano=1,
        attributes=[key_value(f"evidence.{sentinel}", sentinel)],
    )
    unknown_span = Span(
        trace_id=b"\x11" * 16,
        span_id=b"\x66" * 8,
        name=sentinel,
        start_time_unix_nano=1,
        end_time_unix_nano=2,
        attributes=[key_value("engram.operation", sentinel)],
    )
    return ExportTraceServiceRequest(
        resource_spans=[
            ResourceSpans(
                resource=hostile_resource(sentinel),
                schema_url=f"https://invalid.example/{sentinel}",
                scope_spans=[
                    ScopeSpans(
                        scope=hostile_scope(sentinel),
                        schema_url=f"https://invalid.example/{sentinel}",
                        spans=[linked_span, unlinked_span, unknown_span],
                    )
                ],
            )
        ]
    )


def log_request(sentinel: str) -> ExportLogsServiceRequest:
    record = LogRecord(
        time_unix_nano=1,
        observed_time_unix_nano=2,
        severity_text=sentinel,
        body=any_value({"password": sentinel, "nested": {"token": [sentinel]}}),
        attributes=[
            key_value("engram.operation", sentinel),
            key_value(f"cookie.{sentinel}", sentinel),
        ],
        event_name=sentinel,
        trace_id=b"\x11" * 16,
        span_id=b"\x22" * 8,
    )
    return ExportLogsServiceRequest(
        resource_logs=[
            ResourceLogs(
                resource=hostile_resource(sentinel),
                schema_url=f"https://invalid.example/{sentinel}",
                scope_logs=[
                    ScopeLogs(
                        scope=hostile_scope(sentinel),
                        schema_url=f"https://invalid.example/{sentinel}",
                        log_records=[record],
                    )
                ],
            )
        ]
    )


def metric_request(sentinel: str) -> ExportMetricsServiceRequest:
    exemplar = Exemplar(
        time_unix_nano=1,
        as_int=1,
        trace_id=b"\x11" * 16,
        span_id=b"\x22" * 8,
        filtered_attributes=[key_value(f"video.{sentinel}", sentinel)],
    )
    datapoint = NumberDataPoint(
        time_unix_nano=1,
        as_int=1,
        attributes=[
            key_value("engram.operation", sentinel),
            key_value(f"image.{sentinel}", {"prompt": sentinel}),
        ],
        exemplars=[exemplar],
    )
    allowed = [
        Metric(
            name=name,
            description=sentinel,
            unit=sentinel,
            sum=Sum(data_points=[datapoint], aggregation_temporality=2, is_monotonic=True),
            metadata=[key_value(f"secret.{sentinel}", sentinel)],
        )
        for name in (
            "engram.hello.requests",
            "engram.hello.duration",
            "engram.adapter.records",
            "engram.adapter.duration",
        )
    ]
    unknown = Metric(
        name=sentinel,
        description=sentinel,
        unit=sentinel,
        gauge=Gauge(data_points=[datapoint]),
        metadata=[key_value(f"credential.{sentinel}", sentinel)],
    )
    return ExportMetricsServiceRequest(
        resource_metrics=[
            ResourceMetrics(
                resource=hostile_resource(sentinel),
                schema_url=f"https://invalid.example/{sentinel}",
                scope_metrics=[
                    ScopeMetrics(
                        scope=hostile_scope(sentinel),
                        schema_url=f"https://invalid.example/{sentinel}",
                        metrics=[*allowed, unknown],
                    )
                ],
            )
        ]
    )


def require(condition: bool, message: str) -> None:
    if not condition:
        raise RuntimeError(f"invalid hostile fixture: {message}")


def any_value_content(value: AnyValue) -> tuple[list[str], list[str]]:
    """Return nested KeyValue keys and string values in deterministic order."""
    selected = value.WhichOneof("value")
    if selected == "string_value":
        return [], [value.string_value]
    if selected == "array_value":
        keys: list[str] = []
        strings: list[str] = []
        for nested in value.array_value.values:
            nested_keys, nested_strings = any_value_content(nested)
            keys.extend(nested_keys)
            strings.extend(nested_strings)
        return keys, strings
    if selected == "kvlist_value":
        keys = []
        strings = []
        for item in value.kvlist_value.values:
            keys.append(item.key)
            nested_keys, nested_strings = any_value_content(item.value)
            keys.extend(nested_keys)
            strings.extend(nested_strings)
        return keys, strings
    return [], []


def require_string_attribute(item: KeyValue, key: str, sentinel: str, label: str) -> None:
    require(item.key == key, f"{label} key drifted")
    require(
        item.value.WhichOneof("value") == "string_value" and item.value.string_value == sentinel,
        f"{label} string value drifted",
    )


def validate_resource(resource: Resource, sentinel: str, label: str) -> None:
    attributes = list(resource.attributes)
    require(len(attributes) == 4, f"{label} must carry exactly four resource attributes")
    for index, key in enumerate(("service.name", "service.namespace", "service.version")):
        require_string_attribute(attributes[index], key, sentinel, f"{label} {key}")
    require(
        attributes[3].key == f"password.{sentinel}",
        f"{label} hostile resource key drifted",
    )
    require(
        any_value_content(attributes[3].value) == (["token"], [sentinel]),
        f"{label} nested resource payload drifted",
    )

    refs = list(resource.entity_refs)
    require(len(refs) == 1, f"{label} must carry exactly one entity reference")
    require(
        refs[0].schema_url == sentinel
        and refs[0].type == sentinel
        and list(refs[0].id_keys) == [sentinel]
        and list(refs[0].description_keys) == [sentinel],
        f"{label} entity-reference strings drifted",
    )


def validate_scope(scope: InstrumentationScope, sentinel: str, label: str) -> None:
    require(scope.name == sentinel and scope.version == sentinel, f"{label} scope drifted")
    attributes = list(scope.attributes)
    require(len(attributes) == 1, f"{label} must carry one scope attribute")
    require_string_attribute(
        attributes[0],
        f"credential.{sentinel}",
        sentinel,
        f"{label} scope attribute",
    )


def validate_span_payload(span: Span, sentinel: str, label: str) -> None:
    require(span.trace_state == f"vendor={sentinel}", f"{label} tracestate drifted")
    require(span.status.message == sentinel, f"{label} status message drifted")
    attributes = list(span.attributes)
    require(len(attributes) == 2, f"{label} must carry exactly two attributes")
    require_string_attribute(attributes[0], "engram.operation", sentinel, f"{label} operation")
    require(attributes[1].key == f"payload.{sentinel}", f"{label} payload key drifted")
    require(
        any_value_content(attributes[1].value) == (["secret"], [sentinel]),
        f"{label} nested payload drifted",
    )
    events = list(span.events)
    require(len(events) == 1, f"{label} must carry exactly one event")
    require(events[0].name == sentinel, f"{label} event name drifted")
    event_attributes = list(events[0].attributes)
    require(len(event_attributes) == 1, f"{label} must carry one event attribute")
    require_string_attribute(
        event_attributes[0],
        f"evidence.{sentinel}",
        sentinel,
        f"{label} event attribute",
    )


def validate_trace_request(request: ExportTraceServiceRequest, sentinel: str) -> None:
    resource_spans = list(request.resource_spans)
    require(len(resource_spans) == 1, "trace request must carry one resource wrapper")
    resource = resource_spans[0]
    require(
        resource.schema_url == f"https://invalid.example/{sentinel}",
        "trace resource schema URL drifted",
    )
    validate_resource(resource.resource, sentinel, "trace")
    scopes = list(resource.scope_spans)
    require(len(scopes) == 1, "trace request must carry one scope wrapper")
    scope = scopes[0]
    require(
        scope.schema_url == f"https://invalid.example/{sentinel}",
        "trace scope schema URL drifted",
    )
    validate_scope(scope.scope, sentinel, "trace")

    spans = list(scope.spans)
    require(len(spans) == 3, "trace request must carry exactly three spans")
    require(
        [span.trace_id for span in spans] == [b"\x11" * 16] * 3,
        "trace fixture IDs drifted",
    )
    require(
        [span.span_id for span in spans] == [b"\x22" * 8, b"\x55" * 8, b"\x66" * 8],
        "trace fixture span IDs drifted",
    )
    require(
        [span.name for span in spans] == ["hello.request", "hello.grpc.client", sentinel],
        "trace fixture names no longer isolate link and name rejection",
    )
    require(
        [len(span.links) for span in spans] == [1, 0, 0],
        "trace fixture must isolate exactly one linked span",
    )
    validate_span_payload(spans[0], sentinel, "linked span")
    validate_span_payload(spans[1], sentinel, "surviving span")
    link = spans[0].links[0]
    require(
        link.trace_id == b"\x33" * 16
        and link.span_id == b"\x44" * 8
        and link.trace_state == f"vendor={sentinel}",
        "linked-span identity or tracestate drifted",
    )
    link_attributes = list(link.attributes)
    require(len(link_attributes) == 1, "linked span must carry one hostile link attribute")
    require_string_attribute(
        link_attributes[0],
        f"authorization.{sentinel}",
        sentinel,
        "linked span attribute",
    )
    require(
        list(spans[2].attributes)[0].key == "engram.operation"
        and list(spans[2].attributes)[0].value.string_value == sentinel,
        "unreviewed-name span payload drifted",
    )


def validate_log_request(request: ExportLogsServiceRequest, sentinel: str) -> None:
    resource_logs = list(request.resource_logs)
    require(len(resource_logs) == 1, "log request must carry one resource wrapper")
    resource = resource_logs[0]
    require(
        resource.schema_url == f"https://invalid.example/{sentinel}",
        "log resource schema URL drifted",
    )
    validate_resource(resource.resource, sentinel, "log")
    scopes = list(resource.scope_logs)
    require(len(scopes) == 1, "log request must carry one scope wrapper")
    scope = scopes[0]
    require(
        scope.schema_url == f"https://invalid.example/{sentinel}",
        "log scope schema URL drifted",
    )
    validate_scope(scope.scope, sentinel, "log")
    records = list(scope.log_records)
    require(len(records) == 1, "log request must carry exactly one record")
    record = records[0]
    require(
        record.severity_text == sentinel and record.event_name == sentinel,
        "log direct strings drifted",
    )
    require(
        any_value_content(record.body) == (["password", "nested", "token"], [sentinel, sentinel]),
        "nested log body drifted",
    )
    attributes = list(record.attributes)
    require(len(attributes) == 2, "log record must carry exactly two attributes")
    require_string_attribute(attributes[0], "engram.operation", sentinel, "log operation")
    require_string_attribute(attributes[1], f"cookie.{sentinel}", sentinel, "hostile log attribute")


def validate_metric_payload(metric: Metric, sentinel: str, label: str) -> None:
    require(
        metric.description == sentinel and metric.unit == sentinel, f"{label} descriptor drifted"
    )
    metadata = list(metric.metadata)
    require(len(metadata) == 1, f"{label} must carry one metadata entry")
    expected_prefix = "secret" if label == "allowed metric" else "credential"
    require_string_attribute(
        metadata[0], f"{expected_prefix}.{sentinel}", sentinel, f"{label} metadata"
    )
    selected = metric.WhichOneof("data")
    require(selected in {"sum", "gauge"}, f"{label} data type drifted")
    data_points = list(metric.sum.data_points if selected == "sum" else metric.gauge.data_points)
    require(len(data_points) == 1, f"{label} must carry exactly one data point")
    data_point = data_points[0]
    attributes = list(data_point.attributes)
    require(len(attributes) == 2, f"{label} data point must carry two attributes")
    require_string_attribute(attributes[0], "engram.operation", sentinel, f"{label} operation")
    require(attributes[1].key == f"image.{sentinel}", f"{label} image key drifted")
    require(
        any_value_content(attributes[1].value) == (["prompt"], [sentinel]),
        f"{label} nested image payload drifted",
    )
    exemplars = list(data_point.exemplars)
    require(len(exemplars) == 1, f"{label} must carry one exemplar")
    require(
        exemplars[0].trace_id == b"\x11" * 16 and exemplars[0].span_id == b"\x22" * 8,
        f"{label} exemplar identity drifted",
    )
    exemplar_attributes = list(exemplars[0].filtered_attributes)
    require(len(exemplar_attributes) == 1, f"{label} exemplar attribute drifted")
    require_string_attribute(
        exemplar_attributes[0],
        f"video.{sentinel}",
        sentinel,
        f"{label} exemplar attribute",
    )


def validate_metric_request(request: ExportMetricsServiceRequest, sentinel: str) -> None:
    resource_metrics = list(request.resource_metrics)
    require(len(resource_metrics) == 1, "metric request must carry one resource wrapper")
    resource = resource_metrics[0]
    require(
        resource.schema_url == f"https://invalid.example/{sentinel}",
        "metric resource schema URL drifted",
    )
    validate_resource(resource.resource, sentinel, "metric")
    scopes = list(resource.scope_metrics)
    require(len(scopes) == 1, "metric request must carry one scope wrapper")
    scope = scopes[0]
    require(
        scope.schema_url == f"https://invalid.example/{sentinel}",
        "metric scope schema URL drifted",
    )
    validate_scope(scope.scope, sentinel, "metric")
    metrics = list(scope.metrics)
    require(len(metrics) == 5, "metric request must carry four allowed and one unknown metric")
    require(
        [metric.name for metric in metrics]
        == [
            "engram.hello.requests",
            "engram.hello.duration",
            "engram.adapter.records",
            "engram.adapter.duration",
            sentinel,
        ],
        "metric fixture names no longer isolate name rejection",
    )
    require(
        all(metric.WhichOneof("data") == "sum" for metric in metrics[:4])
        and metrics[4].WhichOneof("data") == "gauge",
        "metric fixture types drifted",
    )
    for metric in metrics[:4]:
        validate_metric_payload(metric, sentinel, "allowed metric")
    validate_metric_payload(metrics[4], sentinel, "unreviewed metric")


def hostile_requests(
    sentinel: str,
) -> tuple[ExportTraceServiceRequest, ExportLogsServiceRequest, ExportMetricsServiceRequest]:
    requests = (trace_request(sentinel), log_request(sentinel), metric_request(sentinel))
    validate_hostile_requests(sentinel, *requests)
    return requests


def validate_hostile_requests(
    sentinel: str,
    traces: ExportTraceServiceRequest,
    logs: ExportLogsServiceRequest,
    metrics: ExportMetricsServiceRequest,
) -> None:
    validate_trace_request(traces, sentinel)
    validate_log_request(logs, sentinel)
    validate_metric_request(metrics, sentinel)


def validate_otlp_response(
    payload: bytes,
    response_type: ResponseType,
    rejected_field: str,
    path: str,
) -> None:
    response = response_type()
    try:
        response.ParseFromString(payload)
    except DecodeError as error:
        raise RuntimeError(f"collector returned malformed protobuf for {path}: {error}") from None
    partial_success = getattr(response, "partial_success")
    rejected = getattr(partial_success, rejected_field)
    if rejected != 0 or partial_success.error_message:
        raise RuntimeError(
            f"collector partially rejected {path}: {rejected_field}={rejected}, "
            f"error_message={partial_success.error_message!r}"
        )


def post(
    origin: str,
    path: str,
    payload: bytes,
    response_type: ResponseType,
    rejected_field: str,
) -> None:
    request = urllib.request.Request(
        f"{origin}{path}",
        data=payload,
        headers={"Content-Type": "application/x-protobuf"},
        method="POST",
    )
    try:
        with LOOPBACK_OPENER.open(request, timeout=10) as response:
            if response.status != 200:
                raise RuntimeError(f"collector returned HTTP {response.status} for {path}")
            validate_otlp_response(response.read(), response_type, rejected_field, path)
    except urllib.error.HTTPError as error:
        raise RuntimeError(f"collector rejected {path} with HTTP {error.code}") from None
    except urllib.error.URLError as error:
        raise RuntimeError(f"collector request failed for {path}: {error.reason}") from None


def main() -> int:
    arguments = parse_arguments()
    origin = validate_endpoint(arguments.endpoint)
    sentinel = validate_sentinel(arguments.sentinel)
    traces, logs, metrics = hostile_requests(sentinel)
    for path, message, response_type, rejected_field in (
        ("/v1/traces", traces, ExportTraceServiceResponse, "rejected_spans"),
        ("/v1/logs", logs, ExportLogsServiceResponse, "rejected_log_records"),
        ("/v1/metrics", metrics, ExportMetricsServiceResponse, "rejected_data_points"),
    ):
        post(origin, path, message.SerializeToString(), response_type, rejected_field)
    print("Hostile collector fixture accepted all three OTLP signals.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
