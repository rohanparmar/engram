#!/usr/bin/env python3
"""Lock tenant-safe telemetry conventions and hostile negative controls."""

from __future__ import annotations

import copy
import hashlib
import json
import re
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

from opentelemetry.proto.collector.logs.v1.logs_service_pb2 import ExportLogsServiceResponse
from opentelemetry.proto.collector.metrics.v1.metrics_service_pb2 import (
    ExportMetricsServiceResponse,
)
from opentelemetry.proto.collector.trace.v1.trace_service_pb2 import (
    ExportTraceServiceResponse,
)

from collector_hostile_fixture import (
    hostile_requests,
    validate_hostile_requests,
    validate_otlp_response,
)

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "python"))

from versions_lock import VersionsLockError, load_versions_lock  # noqa: E402

from engram.telemetry.conventions import (  # noqa: E402 - bootstrap repository package path
    ADAPTER_DURATION,
    ADAPTER_RECORDS,
    ALLOWED_ATTRIBUTE_KEYS,
    FORBIDDEN_KEY_FRAGMENTS,
    HELLO_DURATION,
    HELLO_REQUESTS,
    LOW_CARDINALITY_METRIC_KEYS,
    SERVICE_NAMESPACE,
    SPAN_NAMES,
)

CONVENTIONS = ROOT / "config/otel/conventions.json"
COLLECTOR = ROOT / "deploy/compose/otel/collector.yaml"
COLLECTOR_BUILDER = ROOT / "deploy/compose/otel/builder-config.yaml"
COLLECTOR_HOSTILE_FIXTURE = ROOT / "tests/collector_hostile_fixture.py"
RUST_HELLO = ROOT / "crates/engram-telemetry/src/hello.rs"
RUST_PROPAGATION = ROOT / "crates/engram-telemetry/src/propagation.rs"
PYTHON_PROPAGATION = ROOT / "python/engram/telemetry/propagation.py"
PYTHON_NATS_BOUNDARY = ROOT / "python/engram/telemetry/nats_boundary.py"
PYTHON_IDENTITY = ROOT / "python/engram/telemetry/identity.py"
PYTHON_REDACTION = ROOT / "python/engram/telemetry/redaction.py"
PYTHON_HELLO = ROOT / "python/engram/telemetry/hello.py"
PYTHON_RUNTIME = ROOT / "python/engram/telemetry/runtime.py"
HELLO_SERVICE = ROOT / "services/hello-telemetry/main.py"
TRANSPORT_RUNTIME = ROOT / "tests/telemetry_transport_runtime.sh"
COMPOSE_LIFECYCLE = ROOT / "tests/compose_lifecycle.sh"
LOCAL_COMPOSE_WORKFLOW = ROOT / ".github/workflows/local-compose.yml"
PYPROJECT = ROOT / "pyproject.toml"
GRAFANA_DATASOURCE = ROOT / "deploy/compose/grafana/provisioning/datasources/engram.yaml"
GRAFANA_DASHBOARD = ROOT / "deploy/compose/grafana/dashboards/engram-foundation.json"
PROMETHEUS = ROOT / "deploy/compose/prometheus/prometheus.yml"
VERSIONS = ROOT / "versions.lock"


def validate_policy(policy: dict[str, Any]) -> list[str]:
    failures: list[str] = []
    propagation = policy.get("propagation", {})
    attributes = policy.get("attributes", {})
    logs = policy.get("logs", {})
    metrics = policy.get("metrics", {})
    resource = policy.get("resource", {})

    if policy.get("schema_version") != 1 or policy.get("status") != "internal-foundation":
        failures.append("telemetry policy must have the reviewed internal schema receipt")
    if propagation.get("format") != "w3c-trace-context":
        failures.append("propagation format must be W3C Trace Context")
    if propagation.get("fields") != ["traceparent"]:
        failures.append("only traceparent may propagate")
    if propagation.get("baggage_enabled") is not False:
        failures.append("baggage must remain disabled")
    if propagation.get("maximum_fields") != 1 or propagation.get("maximum_total_bytes") != 1024:
        failures.append("trace propagation must retain exact field and byte budgets")
    if resource.get("service_namespace") != SERVICE_NAMESPACE:
        failures.append("resource namespace differs between policy and SDK")
    if resource.get("automatic_host_identity") is not False:
        failures.append("automatic host identity must remain disabled")

    if set(policy.get("spans", [])) != set(SPAN_NAMES):
        failures.append("Python span names differ from the machine-readable policy")
    if metrics.get("hello_counter") != HELLO_REQUESTS:
        failures.append("hello counter name differs between policy and SDK")
    if metrics.get("hello_duration") != HELLO_DURATION:
        failures.append("hello duration name differs between policy and SDK")
    if metrics.get("adapter_counter") != ADAPTER_RECORDS:
        failures.append("adapter counter name differs between policy and SDK")
    if metrics.get("adapter_duration") != ADAPTER_DURATION:
        failures.append("adapter duration name differs between policy and SDK")
    if set(metrics.get("low_cardinality_attributes", [])) != set(LOW_CARDINALITY_METRIC_KEYS):
        failures.append("metric attribute allowlist differs between policy and SDK")

    allowed = set(attributes.get("allowed", []))
    if allowed != set(ALLOWED_ATTRIBUTE_KEYS):
        failures.append("span/log attribute allowlist differs between policy and SDK")
    if any(key in allowed for key in ("tenant.id", "engram.tenant.id", "engram.site.id")):
        failures.append("raw tenant or site identity is allowed")
    if set(attributes.get("forbidden_key_fragments", [])) != set(FORBIDDEN_KEY_FRAGMENTS):
        failures.append("sensitive-key denylist differs between policy and SDK")
    if attributes.get("pseudonym_format") != "b3k:v1:<128-bit-lower-hex>":
        failures.append("identity pseudonym format is not the reviewed keyed form")
    if logs.get("raw_message_field") is not False:
        failures.append("default logs must not accept an arbitrary message field")
    if logs.get("identity_representation") != "pseudonymized":
        failures.append("default logs must pseudonymize identity")
    if set(logs.get("required", [])) != {
        "timestamp",
        "level",
        "service",
        "version",
        "trace_id",
        "span_id",
        "site_id",
        "object_ids",
        "reason_code",
        "event",
    }:
        failures.append("structured log required fields drifted")
    return failures


def validate_sources(policy: dict[str, Any], sources: dict[str, str]) -> list[str]:
    failures: list[str] = []
    collector = sources["collector"]
    collector_hostile_fixture = sources["collector_hostile_fixture"]
    rust_hello = sources["rust_hello"]
    rust_propagation = sources["rust_propagation"]
    python_propagation = sources["python_propagation"]
    python_nats_boundary = sources["python_nats_boundary"]
    python_identity = sources["python_identity"]
    python_redaction = sources["python_redaction"]
    python_hello = sources["python_hello"]
    python_runtime = sources["python_runtime"]
    hello_service = sources["hello_service"]
    compose_lifecycle = sources["compose_lifecycle"]
    local_compose_workflow = sources["local_compose_workflow"]
    datasource = sources["datasource"]
    prometheus = sources["prometheus"]

    rust_spans = set(re.findall(r'=> "([a-z]+(?:\.[a-z]+)+)"', rust_hello))
    if rust_spans != set(policy["spans"]):
        failures.append("Rust span names differ from the machine-readable policy")
    if f'pub const HELLO_REQUESTS: &str = "{HELLO_REQUESTS}"' not in rust_hello:
        failures.append("Rust hello counter differs from the machine-readable policy")
    if f'pub const HELLO_DURATION: &str = "{HELLO_DURATION}"' not in rust_hello:
        failures.append("Rust hello duration differs from the machine-readable policy")

    for source_name, source in (
        ("Rust", rust_propagation),
        ("Python", python_propagation),
    ):
        if "traceparent" not in source or "tracestate" not in source:
            failures.append(f"{source_name} propagation lacks the traceparent-only boundary")
        if re.search(r"inject.*baggage|BaggagePropagator", source, flags=re.IGNORECASE):
            failures.append(f"{source_name} propagation enables baggage")
    if "PropagationReason.FORBIDDEN_FIELD, TRACESTATE" not in python_propagation:
        failures.append("Python propagation does not reject tracestate before extraction")
    if "PropagationError::ForbiddenField(TRACESTATE.to_owned())" not in rust_propagation:
        failures.append("Rust propagation does not reject tracestate before extraction")

    identity_seal_fragments = (
        "_CONSTRUCTION_SEAL: Final = object()",
        "_construction_seal: object = field(init=False, repr=False)",
        'object.__setattr__(identity, "_construction_seal", _CONSTRUCTION_SEAL)',
        "if construction_seal is not _CONSTRUCTION_SEAL:",
    )
    if any(fragment not in python_identity for fragment in identity_seal_fragments):
        failures.append("Python SafeIdentity lacks its factory-only construction seal")
    if "if type(self.identity) is not SafeIdentity:" not in python_redaction:
        failures.append("Python safe log lacks its exact SafeIdentity type boundary")

    real_transport_fragments = (
        'PRIVATE_GRPC_METHOD = f"/{PRIVATE_GRPC_SERVICE}/Relay"',
        "grpc.aio.server(",
        "grpc.method_handlers_generic_handler(",
        'server.add_insecure_port("127.0.0.1:0")',
        "grpc.aio.insecure_channel(",
        "nats_client = StrictNatsClient()",
        "await nats_client.connect(",
        "await nats_client.publish(",
        "await subscription.next_msg(",
        "context.invocation_metadata()",
        "message.headers",
    )
    if any(fragment not in python_hello for fragment in real_transport_fragments):
        failures.append("Python hello lacks the reviewed real gRPC and NATS transport wiring")
    runtime_fragments = (
        "session.trust_env = False",
        "headers=dict(_OTLP_HEADERS)",
        "timeout=_EXPORTER_TIMEOUT_SECONDS",
        "compression=Compression.NoCompression",
        "export_timeout_millis=_PROCESSOR_EXPORT_TIMEOUT_MILLIS",
        "_run_bounded_call(callback",
    )
    if any(fragment not in python_runtime for fragment in runtime_fragments):
        failures.append("Python OTLP runtime lacks explicit proxy/env/timeout shutdown bounds")
    if '("grpc.enable_http_proxy", 0)' not in python_hello:
        failures.append("private gRPC client does not disable ambient HTTP proxies")
    if "await asyncio.wait_for(cleanup(), timeout=timeout_seconds)" not in python_hello:
        failures.append("private transport cleanup steps are not independently bounded")
    nats_boundary_fragments = (
        "class StrictNatsClient(NatsClient)",
        "async def _process_headers",
        "len(set(lowered_names)) != len(lowered_names)",
        "extract_nats_headers(normalized)",
        "RawValidatedNatsHeaders",
    )
    if any(fragment not in python_nats_boundary for fragment in nats_boundary_fragments):
        failures.append("private NATS client lacks pre-collapse raw HMSG validation")
    shutdown_position = hello_service.find("runtime.shutdown()")
    receipt_position = hello_service.find("print(receipt.render_transport_receipt())")
    if shutdown_position < 0 or receipt_position < shutdown_position:
        failures.append("private hello can claim success before bounded telemetry shutdown")
    runtime_proof = sources["transport_runtime"]
    if (
        "nats:2.14.4-alpine@sha256:f2123f533c2b0cada" not in runtime_proof
        or "127.0.0.1::4222/tcp" not in runtime_proof
    ):
        failures.append("isolated raw NATS proof lacks the exact loopback 2.14.4 broker")
    if 'add_insecure_port("0.0.0.0' in python_hello or 'add_insecure_port("[::]' in python_hello:
        failures.append("private gRPC server must bind an ephemeral IPv4 loopback socket")
    if "in-process representation" in python_hello:
        failures.append("Python hello still claims an in-process transport substitute")
    if "ENGRAM_NATS_URL" not in hello_service or "await run_hello_chain(" not in hello_service:
        failures.append(
            "private hello service does not invoke the real asynchronous transport path"
        )
    if (
        'ENGRAM_NATS_URL="nats://127.0.0.1:$ENGRAM_NATS_PORT"' not in compose_lifecycle
        or "engram.private_transport_receipt" not in compose_lifecycle
        or "validate_private_transport_receipt" not in compose_lifecycle
    ):
        failures.append("Compose lifecycle does not prove the real loopback gRPC and NATS path")
    if "./tests/compose_lifecycle.sh" not in local_compose_workflow:
        failures.append("local-compose workflow no longer executes the real transport lifecycle")

    processor = "transform/engram_redact"
    for pipeline in ("logs", "metrics", "traces"):
        pattern = (
            rf"{pipeline}:\n(?:.*\n){{0,3}}\s+processors:\s*"
            rf"\[[^\]]*{re.escape(processor)}"
        )
        if re.search(pattern, collector) is None:
            failures.append(f"collector {pipeline} pipeline bypasses redaction")
    for processor_name, label in (
        ("filter/engram_reject", "filter"),
        ("transform/engram_redact", "transform"),
    ):
        pattern = rf"{re.escape(processor_name)}:\n\s+error_mode: propagate(?:\n|$)"
        if re.search(pattern, collector) is None:
            failures.append(f"collector {label} errors must propagate fail closed")
    trace_rejection_pattern = (
        r"traces:\n(?:.*\n){0,3}\s+processors:\s*"
        r"\[[^\]]*filter/engram_reject, transform/engram_redact"
    )
    if re.search(trace_rejection_pattern, collector) is None:
        failures.append("collector traces pipeline bypasses linked-span rejection")
    metric_rejection_pattern = (
        r"metrics:\n(?:.*\n){0,3}\s+processors:\s*"
        r"\[[^\]]*filter/engram_reject, transform/engram_redact"
    )
    if re.search(metric_rejection_pattern, collector) is None:
        failures.append("collector metrics pipeline bypasses unreviewed-name rejection")
    if "exporters: [debug, prometheus]" not in collector:
        failures.append("collector metrics pipeline must feed the local Prometheus endpoint")
    if "endpoint: 0.0.0.0:8889" not in collector:
        failures.append("collector lacks its network-internal Prometheus endpoint")
    prometheus_scope_pattern = r"prometheus:\n(?:\s+.*\n){0,4}\s+without_scope_info: true(?:\n|$)"
    if re.search(prometheus_scope_pattern, collector) is None:
        failures.append("collector Prometheus exporter must suppress OTLP scope metadata")
    collector_boundary_fragments = (
        r"engram\\.adapter\\.(records|duration)",
        r"engram\\.hello\\.(requests|duration)",
        "Len(span.links) > 0",
        "not IsMatch(span.name,",
        "keep_keys(resource.attributes, [])",
        'set(resource.attributes["service.name"], "engram.telemetry")',
        "keep_keys(scope.attributes, [])",
        'set(scope.name, "engram.telemetry")',
        'set(span.name, "engram.redacted")',
        "keep_keys(span.attributes,",
        'set(span.attributes["engram.operation"], "redacted")',
        'set(span.trace_state, "")',
        'set(span.status.message, "")',
        "keep_keys(spanevent.attributes, [])",
        'set(spanevent.name, "engram.telemetry")',
        'set(metric.name, "engram.redacted")',
        'set(metric.description, "")',
        'set(metric.unit, "")',
        "keep_keys(metric.metadata, [])",
        "keep_keys(datapoint.attributes,",
        "keep_keys(exemplar.filtered_attributes, [])",
        "keep_keys(log.attributes, [])",
        'set(log.event_name, "engram.telemetry")',
        'set(log.severity_text, "")',
        'set(log.body, "engram.telemetry.redacted")',
        "verbosity: basic",
        "without_scope_info: true",
    )
    if any(fragment not in collector for fragment in collector_boundary_fragments):
        failures.append("collector lacks the strict all-surface normalization boundary")

    fixture_fragments = (
        "ExportTraceServiceRequest",
        "ExportLogsServiceRequest",
        "ExportMetricsServiceRequest",
        'parsed.scheme != "http"',
        'parsed.hostname != "127.0.0.1"',
        "parsed.username is not None",
        "urllib.request.ProxyHandler({})",
        "NoRedirect()",
        "LOOPBACK_OPENER.open(request, timeout=10)",
        "EntityRef(",
        "id_keys=[sentinel]",
        "description_keys=[sentinel]",
        'schema_url=f"https://invalid.example/{sentinel}"',
        'trace_state=f"vendor={sentinel}"',
        "status=Status(message=sentinel)",
        "linked_span.links.add(",
        "unlinked_span.events.add(",
        'body=any_value({"password": sentinel, "nested": {"token": [sentinel]}})',
        'filtered_attributes=[key_value(f"video.{sentinel}", sentinel)]',
        '"engram.hello.requests"',
        '"engram.adapter.records"',
        '"engram.adapter.duration"',
        "name=sentinel",
        "spans=[linked_span, unlinked_span, unknown_span]",
        "metrics=[*allowed, unknown]",
        "validate_hostile_requests(sentinel, *requests)",
        "validate_otlp_response(response.read(), response_type, rejected_field, path)",
    )
    if any(fragment not in collector_hostile_fixture for fragment in fixture_fragments):
        failures.append("collector hostile fixture no longer covers every OTLP string surface")
    lifecycle_boundary_fragments = (
        "tests/collector_hostile_fixture.py",
        'collector_sentinel="HOSTILE-OTLP-$run_id"',
        "[[ \"$collector_logs\" == *'Traces'*",
        "*'\"spans\": 1'*",
        '*\'"metrics": 4, "data points": 4\'*',
        '"$collector_logs" != *"$collector_sentinel"*',
        'engram_hello_requests_total{engram_result=""}',
        'engram_adapter_records_total{engram_result=""}',
        '"$prometheus_query" != *"$collector_sentinel"*',
        "assert_project_namespace_empty",
    )
    if any(fragment not in compose_lifecycle for fragment in lifecycle_boundary_fragments):
        failures.append("Compose lifecycle lacks the hostile collector or zero-resource proof")

    if "url: http://prometheus:9090" not in datasource:
        failures.append("Grafana datasource must use the internal Prometheus query endpoint")
    if "editable: false" not in datasource or "access: proxy" not in datasource:
        failures.append("Grafana datasource must be immutable and server-proxied")
    if "basicAuth" in datasource or "secureJsonData" in datasource:
        failures.append("Grafana datasource must not carry credentials")
    try:
        versions = load_versions_lock(VERSIONS, required_tables=("compose",))
    except VersionsLockError as error:
        failures.append(str(error))
        return failures
    prometheus_release = versions["compose"].get("prometheus")
    datasource_release = re.search(r"^\s*prometheusVersion:\s*(\S+)\s*$", datasource, re.MULTILINE)
    if datasource_release is None or datasource_release.group(1) != prometheus_release:
        failures.append("Grafana datasource Prometheus compatibility metadata is not release-bound")
    if "otel-collector:8889" not in prometheus or "scrape_interval: 2s" not in prometheus:
        failures.append(
            "Prometheus must scrape the internal collector endpoint on a bounded interval"
        )
    if re.search(r"authorization|basic_auth|bearer_token|password", prometheus, re.IGNORECASE):
        failures.append("Prometheus local scrape configuration must not carry credentials")

    dashboard = json.loads(sources["dashboard"])
    if dashboard.get("editable") is not False:
        failures.append("Grafana foundation dashboard must be immutable")
    serialized_dashboard = json.dumps(dashboard, sort_keys=True)
    if "engram_hello_requests_total" not in serialized_dashboard:
        failures.append("Grafana dashboard does not query the hello metric")
    if "HOSTILE" in serialized_dashboard or "tenant" in serialized_dashboard.lower():
        failures.append("Grafana dashboard embeds tenant or hostile fixture data")
    return failures


def validate_versions() -> list[str]:
    failures: list[str] = []
    try:
        versions = load_versions_lock(
            VERSIONS,
            required_tables=("containers", "grafana", "otel", "telemetry"),
            mapping_entry_tables=("containers",),
            mapping_entry_string_fields=("reference", "index_digest"),
            mapping_entry_platform_digest_fields=("platform_digests",),
        )
    except VersionsLockError as error:
        return [str(error)]
    telemetry = versions.get("telemetry", {})
    if telemetry != {
        "grpc_python": "1.82.1",
        "nats_python": "2.15.0",
        "opentelemetry_rust": "0.32.0",
        "opentelemetry_rust_sdk": "0.32.1",
        "opentelemetry_python": "1.44.0",
        "opentelemetry_proto": "1.44.0",
        "requests_python": "2.34.2",
        "w3c_trace_context": "2",
    }:
        failures.append("telemetry dependency/protocol version receipt drifted")
    try:
        dependencies_lock = load_versions_lock(PYPROJECT, required_tables=("project",))
    except VersionsLockError as error:
        return [f"pyproject.toml is unreadable or malformed: {error}"]
    dependencies = set(dependencies_lock["project"].get("dependencies", []))
    if (
        not {
            "grpcio==1.82.1",
            "nats-py==2.15.0",
            "opentelemetry-proto==1.44.0",
            "requests==2.34.2",
        }
        <= dependencies
    ):
        failures.append("real telemetry transport dependencies are not exact product pins")
    otel = versions.get("containers", {}).get("otel_collector_contrib_0_159_0", {})
    if otel.get("reference") != (
        "docker.io/otel/opentelemetry-collector-contrib:0.159.0@sha256:"
        "1f2c54a30e713fac6b3ae77a1ec84010c2007e29ced8ec666214fc2f6739c1cc"
    ):
        failures.append("OpenTelemetry Collector image differs from its exact receipt")
    otel_platforms = otel.get("platform_digests", {})
    if otel_platforms != {
        "linux_amd64": "4f4276c07cee9055f2ab630a86330243f85e208c388ee697bea2a44dab896c3f",
        "linux_arm64": "64c13b48dd3c4bab8b54b0acf8af0d92b5d80a3b4558b8aeb1d1f11f7fdc9970",
    }:
        failures.append("OpenTelemetry Collector lacks exact amd64 and arm64 receipts")
    otel_builder = versions.get("containers", {}).get("otel_collector_builder_0_159_0", {})
    if otel_builder.get("reference") != (
        "docker.io/otel/opentelemetry-collector-builder:0.159.0@sha256:"
        "9a6e1bab23e0e57cd29d344d01ec4ebbb7bb79d3ad34b8040265a38a291eb0ca"
    ):
        failures.append("OpenTelemetry Collector Builder differs from its exact receipt")
    if otel_builder.get("platform_digests", {}) != {
        "linux_amd64": "a60dee61ea035dd769e82a710703bc425c080aa5905a22c78c5937bc7f3162cb",
        "linux_arm64": "7a1cbd88fdb22b6616cd92a07717ec5201bf0662e8bc8401c3d6ae931b1f1345",
    }:
        failures.append("OpenTelemetry Collector Builder lacks exact platform receipts")
    otel_source = versions.get("otel", {})
    expected_otel_source = {
        "version": "0.159.0",
        "release_tag": "v0.159.0",
        "builder_source_revision": "f817832365a9a2b829bc7c25feffcf8834585dea",
        "builder_source_tree": "4dc89b1ff09a50c4c4529444f42981d604454909",
        "builder_tag_object": "27fae3a95fdb5e52f2bebb512fbf92e4964f6521",
        "collector_source_revision": "69c0873044e80fe1f0647a0bc5afec6244bcad76",
        "collector_source_tree": "cc4a7307e91c80494dc1efa1f787eafa8e9078c0",
        "collector_tag_object": "b3663442020694ba79ddaade3c70a50117b1903d",
        "collector_source_license_sha256": (
            "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"
        ),
        "contrib_source_revision": "1120cc0714bf4d14600105e5673c3b00fe87467a",
        "contrib_source_tree": "048889fe99177f7f8aa3cce131d0a44f6cdd4352",
        "contrib_tag_object": "c47e1537b827d77dc86120010ec4226d4ce4b798",
        "contrib_source_license_sha256": (
            "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4"
        ),
        "contrib_source_notice_sha256": (
            "6d7a5113049e69b6068c8304f4b2b67be17ae4a4679e1534539481cdcfda3dd9"
        ),
        "builder_version": "0.159.0",
        "builder_manifest_sha256": (
            "bb69be7dec2eadf31244368ce6e260588f7f67ceacf227100fd40665af7cd493"
        ),
        "go_version": "1.26.7",
        "x_mod_version": "0.40.0",
        "build_max_procs": 1,
        "target_os": "linux",
        "target_arches": ["amd64", "arm64"],
        "module_download_mode": "noarg-plus-grpcnotrace-closure",
        "offline_module_proxy": "file:///go/pkg/mod/cache/download",
        "resolved_module_count": 485,
        "downloaded_dependency_count": 399,
        "resolved_only_dependency_count": 85,
        "source_module_list_sha256": (
            "1d66cc758aa65b64fc533d039d41720dfe178005f9bcfdf5a9c0387b2c7ecc7e"
        ),
        "amd64_compiled_package_count": 1256,
        "amd64_compiled_package_list_sha256": (
            "cf315aa604c159a1714af04a036a9e7c61846e971669034e16eb2e4ceda89b24"
        ),
        "amd64_compiled_dependency_count": 240,
        "amd64_compiled_module_list_sha256": (
            "5ac146f44e13775da263ffddff63cd2ca97c41de2f00559947b1662506bf53de"
        ),
        "arm64_compiled_package_count": 1252,
        "arm64_compiled_package_list_sha256": (
            "ac1f864cf4619daa52622dc7eabfbe09ac40b6b118b111be0be9010ecb59ed88"
        ),
        "arm64_compiled_dependency_count": 239,
        "arm64_compiled_module_list_sha256": (
            "637f1f34470c4c28f0a408e248f024110f0250c02fc41cb9380792522011bba7"
        ),
        "module_list_sha256": ("24a068571094139a140308dc8e212963b4f6826b48e540c713998c32a8f3c649"),
        "module_graph_edge_count": 5067,
        "module_graph_sha256": ("311e578b7de7530e8c6477b2bf412e326c804c44081ef612ae1f0460eb7772f5"),
        "generated_components_go_sha256": (
            "b40cd0711447a68e7dce6c187dc921030d10d56cd473dd334646a6de4ad6d55f"
        ),
        "generated_main_go_sha256": (
            "dcfbef3ceb01337b591c2eb5e557487f835fea78eb60db0f2b618a768e56aace"
        ),
        "generated_main_others_go_sha256": (
            "0cd81e903710b93f8d16d205678aaeed914f334aaf63a2fda77eae845c7e5bd7"
        ),
        "generated_main_windows_go_sha256": (
            "1e941b0fb681f58969660b0fc85d905f3c15a735e1212a25c76c336b604ade2c"
        ),
        "generated_go_mod_sha256": (
            "2d0c87f62bf33853db61ecbb83b0665d6e4c00458d21bf73fb809b46682d279f"
        ),
        "generated_go_sum_sha256": (
            "30c8da80c3723ced928d5085ece8e28ea110d83cb199767f9427852456698f2b"
        ),
        "module_license_collector_sha256": (
            "77ddfc97b303ef6479b6f8cd00e5d09d7986a9916c1819fa0d0b5667aa897298"
        ),
        "non_legal_name_collision_count": 25,
        "non_legal_name_collision_sha256": (
            "caa52a5947c08d62f2b5b3ca898476f5cd25fd6686fee832cc8e72226474ce13"
        ),
        "engram_config_sha256": (
            "1619f66a683091b94846ad904b5ce88fcff81dfc0f9b16133456446d5ea0cd88"
        ),
    }
    if otel_source != expected_otel_source:
        failures.append("OpenTelemetry source-build provenance receipt drifted")
    for label, path, expected_hash in (
        ("runtime config", COLLECTOR, otel_source.get("engram_config_sha256")),
        ("builder manifest", COLLECTOR_BUILDER, otel_source.get("builder_manifest_sha256")),
    ):
        if (
            not isinstance(expected_hash, str)
            or hashlib.sha256(path.read_bytes()).hexdigest() != expected_hash
        ):
            failures.append(f"OpenTelemetry {label} differs from its source-build receipt")
    node_builder = versions.get("containers", {}).get("node_24_19_0_alpine_3_23", {})
    if node_builder != {
        "reference": (
            "docker.io/library/node:24.19.0-alpine3.23@sha256:"
            "244cc2b53f46f9e876304391d17682b0ddae9ac33491f4857e25e35a36ba7995"
        ),
        "index_digest": "244cc2b53f46f9e876304391d17682b0ddae9ac33491f4857e25e35a36ba7995",
        "platform_digests": {
            "linux_amd64": "5098ee4035c58ce842bf97c2f55222ed9cb6c5b293cfaf0d4d27dbfa74d968a7",
            "linux_arm64": "0bec8ae3de29fa4871b6795ee7810f712997aa1102684791ae00bb786f64efdf",
        },
    }:
        failures.append("Grafana Node builder differs from its exact multiarch receipt")
    grafana = versions.get("grafana", {})
    expected_grafana = {
        "version": "13.1.4",
        "source_revision": "afdab62868c728d60df3f87657e68c8ed6dbb926",
        "source_tree": "2a0b816441eae02442b35d6f00d0f8edfcef01ce",
        "release_tag": "v13.1.4",
        "release_tag_object": "39ca15a5540498652803c9bb3c4e76b87f931040",
        "source_archive_url": (
            "https://codeload.github.com/grafana/grafana/tar.gz/"
            "afdab62868c728d60df3f87657e68c8ed6dbb926"
        ),
        "source_archive_sha256": (
            "59b0200efb84a58af857aa252cebeb696ca725c503bae0384c20759cb951035e"
        ),
        "source_archive_members": 26405,
        "source_archive_regular_bytes": 192229208,
        "source_archive_symlinks": 7,
        "source_license_sha256": (
            "0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0"
        ),
        "source_licensing_sha256": (
            "26c2be4f150d276dd179fc2b67d936409868795924b81df39c45b8dd89ec43a1"
        ),
        "source_notice_sha256": (
            "78cf8b70fbfde43dbc26e91f9b9039b52afcbc5ca0b5b3dcdfb226d275849ee4"
        ),
        "source_go_mod_sha256": (
            "b669e1d9117852ee7326a58efd1b374008611ab2bb5dca44f647e13926cf0053"
        ),
        "source_go_sum_sha256": (
            "6b0ccec1509f39bff8ed87b7e3a8189f195a33e1bab9732fdb85d9216b788c13"
        ),
        "source_go_work_sha256": (
            "9866e69a60551cafd0815b4cdbeffde88f5c0b4dfe944ad54b29c695a2f65146"
        ),
        "source_go_work_sum_sha256": (
            "0519186c572010eae745d062ec1a00fb993bd8ac6108e4053c647cbe0bfb640b"
        ),
        "source_package_json_sha256": (
            "b0add0dfe62158b7ed39ce8584c98de0f75fae299668fe3dc4b4c095fb4ec5ef"
        ),
        "source_yarn_lock_sha256": (
            "13cf30424845e28122d4eca6315f87fcc2d307dbc0e182a44ee628b3f51fcb19"
        ),
        "source_yarnrc_sha256": (
            "d7e9bb2f44b949ffdd9a26ba1e828cfcd6b11693fa721f9c831eb546b3821606"
        ),
        "source_yarn_cjs_sha256": (
            "31cb07af197fac43b14bf97a8a03a7010dda364ec8d8b78b0d3d437fdf41a072"
        ),
        "source_sample_ini_sha256": (
            "561c88cf127457a9a8c8a7d0fa8c30b9950c703e1ff63e75247b5cd7126fc93f"
        ),
        "source_webpack_config_sha256": (
            "87ff9943d0bcfd691b29783a5f8263f8833b612ff77664539f269f1719875aed"
        ),
        "patched_webpack_config_sha256": (
            "7c59bf6d10c5ddf3888bfb18fbeab7f9c800d52d85b8b150302c5476f6f39313"
        ),
        "dockerfile_instructions_sha256": (
            "cda81fc05f17f3d4001f6e5e2d6dbe8ea4f8d988e2426391e3ab5366ebd2de92"
        ),
        "source_go_graph_sha256": (
            "54ac7bfaf8c5ed7d05cb6008b0d440c3160d05d0907b644478dc16c8c10cdd03"
        ),
        "source_go_graph_module_count": 1467,
        "source_go_workspace_module_count": 35,
        "source_go_graph_edge_count": 38589,
        "source_yarn_descriptor_count": 3127,
        "source_yarn_checksum_count": 2891,
        "tempo_module_version": "v1.5.1-0.20260427112133-525d1bab07e0",
        "tempo_source_revision": "525d1bab07e0257b7b9dc73189eaa6b9d32059e8",
        "tempo_query_limit_fix_revision": "650eb1985a0776789c8564122990f588a742356f",
        "tempo_ssec_fix_revision": "bb8ca663db34a0980c9758b40d918fda3b4dbec3",
        "tempo_vex_document": "config/grafana-tempo.openvex.json",
        "tempo_vex_sha256": ("b6a9192867713b6e740f2d1d1176e45188ad839e1ec97ce9f8d23d37bf26a12b"),
        "tempo_vex_issued_at": "2026-08-21T02:01:30Z",
        "go_version": "1.26.7",
        "node_version": "24.19.0",
        "yarn_version": "4.15.0",
        "source_date_epoch": 1786721587,
        "build_branch": "v13.1.x",
        "build_packages": {
            "build_base": "0.5-r3",
            "make": "4.4.1-r3",
            "python": "3.12.14-r0",
        },
        "runtime_packages": {
            "ca_certificates": "20260611-r0",
            "tzdata": "2026c-r0",
        },
    }
    if grafana != expected_grafana:
        failures.append("Grafana source-build provenance receipt drifted")
    prometheus = versions.get("containers", {}).get("prometheus_3_14_0_distroless", {})
    if prometheus.get("reference") != (
        "docker.io/prom/prometheus:v3.14.0-distroless@sha256:"
        "50c707e96da5ade383cb1707790576480485e93de06aa60ad8802cb5f744bd0a"
    ):
        failures.append("Prometheus image differs from its exact immutable receipt")
    prometheus_platforms = prometheus.get("platform_digests", {})
    if prometheus_platforms != {
        "linux_amd64": "934c331c7aa29ffdb23b4befec6f34321c518453e63713d741d8ac1737c8e049",
        "linux_arm64": "c76c6c64aa1028b0bfc1e5f542a2705e2bdab37b6167d3f630a3a080d1ca8fe2",
    }:
        failures.append("Prometheus image lacks exact amd64 and arm64 child receipts")
    return failures


def expect_policy_failure(
    baseline: dict[str, Any],
    label: str,
    mutate: Callable[[dict[str, Any]], None],
    expected: str,
) -> None:
    candidate = copy.deepcopy(baseline)
    mutate(candidate)
    if candidate == baseline:
        raise AssertionError(f"{label} mutation was a no-op")
    failures = validate_policy(candidate)
    if not any(expected in failure for failure in failures):
        raise AssertionError(f"{label} did not fail with {expected!r}: {failures}")


def run_negative_controls(policy: dict[str, Any], sources: dict[str, str]) -> None:
    cases: list[tuple[str, Callable[[dict[str, Any]], None], str]] = [
        (
            "baggage enabled",
            lambda item: item["propagation"].update({"baggage_enabled": True}),
            "baggage must remain disabled",
        ),
        (
            "tracestate enabled",
            lambda item: item["propagation"].update(
                {"fields": ["traceparent", "tracestate"], "maximum_fields": 2}
            ),
            "only traceparent may propagate",
        ),
        (
            "raw tenant attribute",
            lambda item: item["attributes"]["allowed"].append("engram.tenant.id"),
            "raw tenant or site identity",
        ),
        (
            "unkeyed pseudonym",
            lambda item: item["attributes"].update({"pseudonym_format": "sha256:<lower-hex>"}),
            "reviewed keyed form",
        ),
        (
            "host auto detection",
            lambda item: item["resource"].update({"automatic_host_identity": True}),
            "automatic host identity",
        ),
        (
            "raw log message",
            lambda item: item["logs"].update({"raw_message_field": True}),
            "arbitrary message",
        ),
        (
            "missing secret deny fragment",
            lambda item: item["attributes"]["forbidden_key_fragments"].remove("secret"),
            "denylist differs",
        ),
    ]
    for label, mutate, expected in cases:
        expect_policy_failure(policy, label, mutate, expected)

    source_cases = [
        (
            "collector filter ignores errors",
            {
                **sources,
                "collector": sources["collector"].replace(
                    "filter/engram_reject:\n    error_mode: propagate",
                    "filter/engram_reject:\n    error_mode: ignore",
                    1,
                ),
            },
            "filter errors must propagate fail closed",
        ),
        (
            "collector transform ignores errors",
            {
                **sources,
                "collector": sources["collector"].replace(
                    "transform/engram_redact:\n    error_mode: propagate",
                    "transform/engram_redact:\n    error_mode: ignore",
                    1,
                ),
            },
            "transform errors must propagate fail closed",
        ),
        (
            "collector Prometheus exports scope metadata",
            {
                **sources,
                "collector": sources["collector"].replace(
                    "without_scope_info: true", "without_scope_info: false", 1
                ),
            },
            "suppress OTLP scope metadata",
        ),
        (
            "trace redaction bypass",
            {
                **sources,
                "collector": sources["collector"].replace(
                    "[memory_limiter, transform/engram_redact, batch]",
                    "[memory_limiter, batch]",
                    1,
                ),
            },
            "bypasses redaction",
        ),
        (
            "trace linked-span rejection bypass",
            {
                **sources,
                "collector": sources["collector"].replace(
                    """    traces:
      receivers: [otlp]
      processors:
        [memory_limiter, filter/engram_reject, transform/engram_redact, batch]""",
                    """    traces:
      receivers: [otlp]
      processors: [memory_limiter, transform/engram_redact, batch]""",
                    1,
                ),
            },
            "bypasses linked-span rejection",
        ),
        (
            "metric unreviewed-name rejection bypass",
            {
                **sources,
                "collector": sources["collector"].replace(
                    """    metrics:
      receivers: [otlp]
      processors:
        [memory_limiter, filter/engram_reject, transform/engram_redact, batch]""",
                    """    metrics:
      receivers: [otlp]
      processors: [memory_limiter, transform/engram_redact, batch]""",
                    1,
                ),
            },
            "bypasses unreviewed-name rejection",
        ),
        (
            "collector raw JSON body",
            {
                **sources,
                "collector": sources["collector"].replace(
                    'set(log.body, "engram.telemetry.redacted")',
                    "set(log.body, log.body)",
                    1,
                ),
            },
            "all-surface normalization boundary",
        ),
        (
            "collector tracestate leak",
            {
                **sources,
                "collector": sources["collector"].replace(
                    'set(span.trace_state, "")',
                    "set(span.trace_state, span.trace_state)",
                    1,
                ),
            },
            "all-surface normalization boundary",
        ),
        (
            "collector linked-span leak",
            {
                **sources,
                "collector": sources["collector"].replace(
                    "Len(span.links) > 0",
                    "Len(span.links) < 0",
                    1,
                ),
            },
            "all-surface normalization boundary",
        ),
        (
            "collector fixture bypass",
            {
                **sources,
                "compose_lifecycle": sources["compose_lifecycle"].replace(
                    "tests/collector_hostile_fixture.py",
                    "tests/collector_fixture_bypassed.py",
                    1,
                ),
            },
            "hostile collector or zero-resource proof",
        ),
        (
            "editable datasource",
            {
                **sources,
                "datasource": sources["datasource"].replace("editable: false", "editable: true"),
            },
            "immutable and server-proxied",
        ),
        (
            "external datasource",
            {
                **sources,
                "datasource": sources["datasource"].replace(
                    "http://prometheus:9090", "https://metrics.example"
                ),
            },
            "internal Prometheus query endpoint",
        ),
        (
            "stale datasource compatibility version",
            {
                **sources,
                "datasource": sources["datasource"].replace(
                    "prometheusVersion: 3.14.0", "prometheusVersion: 0.0.0", 1
                ),
            },
            "compatibility metadata is not release-bound",
        ),
        (
            "prometheus scrape credential",
            {
                **sources,
                "prometheus": sources["prometheus"] + "\n    basic_auth:\n      password: raw\n",
            },
            "must not carry credentials",
        ),
        (
            "identity construction seal bypass",
            {
                **sources,
                "python_identity": sources["python_identity"].replace(
                    "if construction_seal is not _CONSTRUCTION_SEAL:",
                    "if False:",
                    1,
                ),
            },
            "factory-only construction seal",
        ),
        (
            "duck-typed safe log identity",
            {
                **sources,
                "python_redaction": sources["python_redaction"].replace(
                    "if type(self.identity) is not SafeIdentity:",
                    "if False:",
                    1,
                ),
            },
            "exact SafeIdentity type boundary",
        ),
        (
            "fake gRPC server",
            {
                **sources,
                "python_hello": sources["python_hello"].replace(
                    "grpc.aio.server(", "grpc.fake.server(", 1
                ),
            },
            "real gRPC and NATS transport wiring",
        ),
        (
            "non-loopback gRPC bind",
            {
                **sources,
                "python_hello": sources["python_hello"].replace(
                    'server.add_insecure_port("127.0.0.1:0")',
                    'server.add_insecure_port("0.0.0.0:0")',
                    1,
                ),
            },
            "ephemeral IPv4 loopback socket",
        ),
        (
            "fake NATS client",
            {
                **sources,
                "python_hello": sources["python_hello"].replace(
                    "nats_client = StrictNatsClient()", "nats_client = NatsClient()", 1
                ),
            },
            "real gRPC and NATS transport wiring",
        ),
        (
            "gRPC proxy escape",
            {
                **sources,
                "python_hello": sources["python_hello"].replace(
                    '("grpc.enable_http_proxy", 0)', '("grpc.enable_http_proxy", 1)', 1
                ),
            },
            "disable ambient HTTP proxies",
        ),
        (
            "OTLP ambient proxy trust",
            {
                **sources,
                "python_runtime": sources["python_runtime"].replace(
                    "session.trust_env = False", "session.trust_env = True", 1
                ),
            },
            "explicit proxy/env/timeout shutdown bounds",
        ),
        (
            "NATS duplicate collapse",
            {
                **sources,
                "python_nats_boundary": sources["python_nats_boundary"].replace(
                    "len(set(lowered_names)) != len(lowered_names)", "False", 1
                ),
            },
            "pre-collapse raw HMSG validation",
        ),
        (
            "unbounded async cleanup",
            {
                **sources,
                "python_hello": sources["python_hello"].replace(
                    "await asyncio.wait_for(cleanup(), timeout=timeout_seconds)",
                    "await cleanup()",
                    1,
                ),
            },
            "cleanup steps are not independently bounded",
        ),
        (
            "success before shutdown",
            {
                **sources,
                "hello_service": sources["hello_service"].replace(
                    "runtime.shutdown()", "runtime.unbounded_shutdown()", 1
                ),
            },
            "claim success before bounded telemetry shutdown",
        ),
        (
            "external lifecycle NATS",
            {
                **sources,
                "compose_lifecycle": sources["compose_lifecycle"].replace(
                    'ENGRAM_NATS_URL="nats://127.0.0.1:$ENGRAM_NATS_PORT"',
                    'ENGRAM_NATS_URL="nats://broker.example:4222"',
                    1,
                ),
            },
            "real loopback gRPC and NATS path",
        ),
        (
            "missing runtime receipt",
            {
                **sources,
                "compose_lifecycle": sources["compose_lifecycle"].replace(
                    "engram.private_transport_receipt", "engram.unreviewed_receipt", 1
                ),
            },
            "real loopback gRPC and NATS path",
        ),
    ]
    for label, candidate_sources, expected in source_cases:
        if candidate_sources == sources:
            raise AssertionError(f"{label} mutation was a no-op")
        failures = validate_sources(policy, candidate_sources)
        if not any(expected in failure for failure in failures):
            raise AssertionError(f"{label} did not fail with {expected!r}: {failures}")
    print(f"Telemetry hostile negative controls passed ({len(cases) + len(source_cases)} cases).")


def run_collector_fixture_shape_controls() -> None:
    sentinel = "HOSTILE-OTLP-0123456789abcdef01234567"

    def only_surviving_span(traces: Any, _logs: Any, _metrics: Any) -> None:
        scope = traces.resource_spans[0].scope_spans[0]
        survivor = copy.deepcopy(scope.spans[1])
        scope.ClearField("spans")
        scope.spans.add().CopyFrom(survivor)

    def only_allowed_metric(_traces: Any, _logs: Any, metrics: Any) -> None:
        scope = metrics.resource_metrics[0].scope_metrics[0]
        allowed = [copy.deepcopy(metric) for metric in scope.metrics[:4]]
        scope.ClearField("metrics")
        for metric in allowed:
            scope.metrics.add().CopyFrom(metric)

    def overlapping_link_rejection(traces: Any, _logs: Any, _metrics: Any) -> None:
        traces.resource_spans[0].scope_spans[0].spans[0].name = sentinel

    def missing_link(traces: Any, _logs: Any, _metrics: Any) -> None:
        traces.resource_spans[0].scope_spans[0].spans[0].ClearField("links")

    def repeated_span_id(traces: Any, _logs: Any, _metrics: Any) -> None:
        traces.resource_spans[0].scope_spans[0].spans[2].span_id = b"\x55" * 8

    def missing_entity_reference(traces: Any, _logs: Any, _metrics: Any) -> None:
        traces.resource_spans[0].resource.ClearField("entity_refs")

    def missing_log_record(_traces: Any, logs: Any, _metrics: Any) -> None:
        logs.resource_logs[0].scope_logs[0].ClearField("log_records")

    cases: list[tuple[str, Callable[[Any, Any, Any], None], str]] = [
        ("no rejected spans", only_surviving_span, "exactly three spans"),
        (
            "no rejected metric",
            only_allowed_metric,
            "four allowed and one unknown metric",
        ),
        ("overlapping link rejection", overlapping_link_rejection, "isolate link and name"),
        ("missing linked-span control", missing_link, "exactly one linked span"),
        ("repeated hostile span identity", repeated_span_id, "span IDs drifted"),
        ("missing entity reference", missing_entity_reference, "entity reference"),
        ("missing log record", missing_log_record, "exactly one record"),
    ]
    for label, mutate, expected in cases:
        traces, logs, metrics = hostile_requests(sentinel)
        mutate(traces, logs, metrics)
        try:
            validate_hostile_requests(sentinel, traces, logs, metrics)
        except RuntimeError as error:
            if expected not in str(error):
                raise AssertionError(
                    f"{label} failed with the wrong fixture error: {error}"
                ) from error
        else:
            raise AssertionError(f"{label} did not invalidate the hostile fixture")
    print(f"Collector fixture shape negative controls passed ({len(cases)} cases).")


def run_collector_response_controls() -> None:
    response_cases = (
        (ExportTraceServiceResponse, "rejected_spans", "/v1/traces"),
        (ExportLogsServiceResponse, "rejected_log_records", "/v1/logs"),
        (ExportMetricsServiceResponse, "rejected_data_points", "/v1/metrics"),
    )
    for response_type, rejected_field, path in response_cases:
        validate_otlp_response(b"", response_type, rejected_field, path)
        response = response_type()
        setattr(response.partial_success, rejected_field, 1)
        try:
            validate_otlp_response(
                response.SerializeToString(), response_type, rejected_field, path
            )
        except RuntimeError as error:
            if "partially rejected" not in str(error):
                raise AssertionError(
                    f"{path} partial response failed incorrectly: {error}"
                ) from error
        else:
            raise AssertionError(f"{path} accepted a partial-success response")

    warning = ExportTraceServiceResponse()
    warning.partial_success.error_message = "hostile warning"
    try:
        validate_otlp_response(
            warning.SerializeToString(),
            ExportTraceServiceResponse,
            "rejected_spans",
            "/v1/traces",
        )
    except RuntimeError as error:
        if "partially rejected" not in str(error):
            raise AssertionError(f"OTLP warning failed incorrectly: {error}") from error
    else:
        raise AssertionError("collector fixture accepted an OTLP partial-success warning")

    try:
        validate_otlp_response(
            b"\xff",
            ExportTraceServiceResponse,
            "rejected_spans",
            "/v1/traces",
        )
    except RuntimeError as error:
        if "malformed protobuf" not in str(error):
            raise AssertionError(f"malformed OTLP response failed incorrectly: {error}") from error
    else:
        raise AssertionError("collector fixture accepted a malformed OTLP response")
    print("Collector OTLP response negative controls passed (5 cases).")


def main() -> int:
    try:
        policy = json.loads(CONVENTIONS.read_text())
        sources = {
            "collector": COLLECTOR.read_text(),
            "collector_hostile_fixture": COLLECTOR_HOSTILE_FIXTURE.read_text(),
            "rust_hello": RUST_HELLO.read_text(),
            "rust_propagation": RUST_PROPAGATION.read_text(),
            "python_propagation": PYTHON_PROPAGATION.read_text(),
            "python_nats_boundary": PYTHON_NATS_BOUNDARY.read_text(),
            "python_identity": PYTHON_IDENTITY.read_text(),
            "python_redaction": PYTHON_REDACTION.read_text(),
            "python_hello": PYTHON_HELLO.read_text(),
            "python_runtime": PYTHON_RUNTIME.read_text(),
            "hello_service": HELLO_SERVICE.read_text(),
            "transport_runtime": TRANSPORT_RUNTIME.read_text(),
            "compose_lifecycle": COMPOSE_LIFECYCLE.read_text(),
            "local_compose_workflow": LOCAL_COMPOSE_WORKFLOW.read_text(),
            "datasource": GRAFANA_DATASOURCE.read_text(),
            "dashboard": GRAFANA_DASHBOARD.read_text(),
            "prometheus": PROMETHEUS.read_text(),
        }
    except (OSError, json.JSONDecodeError) as error:
        print(f"FAIL: unable to load telemetry contract: {error}", file=sys.stderr)
        return 1

    failures = validate_policy(policy)
    failures.extend(validate_sources(policy, sources))
    failures.extend(validate_versions())
    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        return 1
    run_negative_controls(policy, sources)
    run_collector_fixture_shape_controls()
    run_collector_response_controls()
    print("Telemetry contract checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
