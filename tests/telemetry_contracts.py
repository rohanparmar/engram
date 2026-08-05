#!/usr/bin/env python3
"""Lock tenant-safe telemetry conventions and hostile negative controls."""

from __future__ import annotations

import copy
import json
import re
import sys
import tomllib
from collections.abc import Callable
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))

from engram.telemetry.conventions import (  # noqa: E402 - bootstrap repository package path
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
        pattern = rf"{pipeline}:\n(?:.*\n){{0,3}}\s+processors: \[[^\]]*{re.escape(processor)}"
        if re.search(pattern, collector) is None:
            failures.append(f"collector {pipeline} pipeline bypasses redaction")
    if "exporters: [debug, prometheus]" not in collector:
        failures.append("collector metrics pipeline must feed the local Prometheus endpoint")
    if "endpoint: 0.0.0.0:8889" not in collector:
        failures.append("collector lacks its network-internal Prometheus endpoint")
    for fragment in policy["attributes"]["forbidden_key_fragments"]:
        if fragment not in collector:
            failures.append(f"collector redaction misses sensitive fragment {fragment}")

    if "url: http://prometheus:9090" not in datasource:
        failures.append("Grafana datasource must use the internal Prometheus query endpoint")
    if "editable: false" not in datasource or "access: proxy" not in datasource:
        failures.append("Grafana datasource must be immutable and server-proxied")
    if "basicAuth" in datasource or "secureJsonData" in datasource:
        failures.append("Grafana datasource must not carry credentials")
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
    with VERSIONS.open("rb") as handle:
        versions = tomllib.load(handle)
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
    with PYPROJECT.open("rb") as handle:
        dependencies = set(tomllib.load(handle).get("project", {}).get("dependencies", []))
    if not {
        "grpcio==1.82.1",
        "nats-py==2.15.0",
        "opentelemetry-proto==1.44.0",
        "requests==2.34.2",
    } <= dependencies:
        failures.append("real telemetry transport dependencies are not exact product pins")
    grafana = versions.get("containers", {}).get("grafana_13_1_2", {})
    if grafana.get("reference") != (
        "docker.io/grafana/grafana:13.1.2@sha256:"
        "d177053ab62253815f130d81504f77063baf5fd4ca93299d6048453bd31e047a"
    ):
        failures.append("Grafana image differs from its exact immutable receipt")
    platform_digests = grafana.get("platform_digests", {})
    if set(platform_digests) != {"linux_amd64", "linux_arm64"}:
        failures.append("Grafana image lacks exact amd64 and arm64 child receipts")
    prometheus = versions.get("containers", {}).get("prometheus_3_13_1_distroless", {})
    if prometheus.get("reference") != (
        "docker.io/prom/prometheus:v3.13.1-distroless@sha256:"
        "214f8427c8fba80c327bb94a75feb802ae12f2d6ca30812aa6e7d22f09bbea80"
    ):
        failures.append("Prometheus image differs from its exact immutable receipt")
    prometheus_platforms = prometheus.get("platform_digests", {})
    if set(prometheus_platforms) != {"linux_amd64", "linux_arm64"}:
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
            "trace redaction bypass",
            {
                **sources,
                "collector": sources["collector"].replace(
                    "processors: [memory_limiter, transform/engram_redact, batch]",
                    "processors: [memory_limiter, batch]",
                    1,
                ),
            },
            "bypasses redaction",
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


def main() -> int:
    try:
        policy = json.loads(CONVENTIONS.read_text())
        sources = {
            "collector": COLLECTOR.read_text(),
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
    print("Telemetry contract checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
