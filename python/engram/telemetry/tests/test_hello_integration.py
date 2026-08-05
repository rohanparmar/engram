from __future__ import annotations

import json
import unittest
from dataclasses import replace

from opentelemetry.sdk.metrics import MeterProvider
from opentelemetry.sdk.metrics.export import InMemoryMetricReader

from engram.telemetry.conventions import HELLO_DURATION, HELLO_REQUESTS
from engram.telemetry.hello import (
    HelloReceipt,
    HelloSignals,
    SpanHop,
    TransportConfigurationError,
    TransportIntegrityError,
    _validate_loopback_nats_url,
)

TRACE_ID = "1" * 32
TRACEPARENT = f"00-{TRACE_ID}-{'2' * 16}-01"
SPAN_NAMES = (
    "hello.request",
    "hello.grpc.client",
    "hello.grpc.server",
    "hello.nats.publish",
    "hello.nats.consume",
)


def valid_receipt() -> HelloReceipt:
    span_ids = tuple(f"{index:016x}" for index in range(1, 6))
    return HelloReceipt(
        grpc_metadata=(("traceparent", TRACEPARENT),),
        grpc_observed_fields=("traceparent", "user-agent"),
        grpc_socket="ipv4-loopback-ephemeral",
        nats_headers={"traceparent": TRACEPARENT},
        nats_observed_fields=("traceparent",),
        nats_socket="loopback-tcp",
        spans=tuple(
            SpanHop(
                name=name,
                trace_id=TRACE_ID,
                span_id=span_ids[index],
                parent_span_id=None if index == 0 else span_ids[index - 1],
            )
            for index, name in enumerate(SPAN_NAMES)
        ),
        log_lines=(),
    )


class NetworkHelloContractTest(unittest.TestCase):
    def test_nats_endpoint_is_explicit_loopback_without_credentials(self) -> None:
        self.assertEqual(
            _validate_loopback_nats_url("nats://127.0.0.1:4222/"),
            "nats://127.0.0.1:4222",
        )
        for candidate in (
            "nats://127.0.0.1",
            "nats://127.0.0.1:0",
            "nats://localhost:4222",
            "nats://0.0.0.0:4222",
            "nats://broker.example:4222",
            "nats://user:password@127.0.0.1:4222",
            "tls://127.0.0.1:4222",
            "nats://127.0.0.1:4222/path",
            "nats://127.0.0.1:4222?token=raw",
        ):
            with self.subTest(candidate=candidate), self.assertRaises(TransportConfigurationError):
                _validate_loopback_nats_url(candidate)

    def test_transport_receipt_requires_one_exact_parent_chain(self) -> None:
        receipt = valid_receipt()
        serialized = receipt.render_transport_receipt()
        document = json.loads(serialized)
        self.assertEqual(document["grpc"]["transport"], "loopback-http2")
        self.assertEqual(document["nats"]["transport"], "loopback-broker")
        self.assertNotIn(TRACEPARENT, serialized)

        broken_spans = list(receipt.spans)
        broken_spans[-1] = replace(broken_spans[-1], parent_span_id="f" * 16)
        with self.assertRaises(TransportIntegrityError):
            replace(receipt, spans=tuple(broken_spans))

    def test_transport_receipt_rejects_sensitive_or_unreviewed_fields(self) -> None:
        receipt = valid_receipt()
        with self.assertRaises(TransportIntegrityError):
            replace(receipt, grpc_observed_fields=("traceparent", "authorization"))
        with self.assertRaises(TransportIntegrityError):
            replace(receipt, nats_headers={"traceparent": TRACEPARENT, "baggage": "raw"})

    def test_hello_metrics_remain_low_cardinality(self) -> None:
        reader = InMemoryMetricReader()
        provider = MeterProvider(metric_readers=[reader])
        try:
            signals = HelloSignals(provider.get_meter("engram.telemetry.hello"))
            signals.record(operation="hello.grpc.client", transport="grpc", started=0.0)
            signals.record(operation="hello.nats.consume", transport="nats", started=0.0)
            data = reader.get_metrics_data()
            names: set[str] = set()
            keys: set[str] = set()
            for resource_metric in data.resource_metrics:
                for scope_metric in resource_metric.scope_metrics:
                    for metric in scope_metric.metrics:
                        names.add(metric.name)
                        for point in metric.data.data_points:
                            keys.update(point.attributes)
            self.assertEqual(names, {HELLO_REQUESTS, HELLO_DURATION})
            self.assertLessEqual(
                keys,
                {"engram.operation", "engram.result", "rpc.system.name", "messaging.system"},
            )
        finally:
            provider.shutdown()


if __name__ == "__main__":
    unittest.main()
