from __future__ import annotations

import json
import unittest

from opentelemetry.sdk.metrics import MeterProvider
from opentelemetry.sdk.metrics.export import InMemoryMetricReader
from opentelemetry.sdk.resources import Resource
from opentelemetry.sdk.trace import TracerProvider
from opentelemetry.sdk.trace.export import SimpleSpanProcessor
from opentelemetry.sdk.trace.export.in_memory_span_exporter import InMemorySpanExporter

from engram import collect_build_info
from engram.telemetry import HelloSignals, SafeIdentity, run_hello_chain
from engram.telemetry.conventions import HELLO_DURATION, HELLO_REQUESTS


class HostileHelloIntegrationTest(unittest.TestCase):
    def setUp(self) -> None:
        self.release_version = collect_build_info().release_version
        resource = Resource(
            attributes={
                "service.name": "engram-hello",
                "service.namespace": "engram",
                "service.version": self.release_version,
            }
        )
        self.span_exporter = InMemorySpanExporter()
        self.tracer_provider = TracerProvider(resource=resource)
        self.tracer_provider.add_span_processor(SimpleSpanProcessor(self.span_exporter))
        self.metric_reader = InMemoryMetricReader()
        self.meter_provider = MeterProvider(resource=resource, metric_readers=[self.metric_reader])
        self.identity = SafeIdentity.from_raw(
            key=b"t" * 32,
            site_id="site-HOSTILE-SENTINEL",
            robot_id="robot-HOSTILE-SENTINEL",
            object_ids=("object-HOSTILE-SENTINEL",),
        )

    def tearDown(self) -> None:
        self.tracer_provider.shutdown()
        self.meter_provider.shutdown()

    def test_grpc_nats_chain_emits_one_trace_metrics_and_safe_logs(self) -> None:
        receipt = run_hello_chain(
            tracer=self.tracer_provider.get_tracer("engram.telemetry.hello"),
            signals=HelloSignals(self.meter_provider.get_meter("engram.telemetry.hello")),
            identity=self.identity,
            version=self.release_version,
        )
        spans = self.span_exporter.get_finished_spans()
        self.assertEqual(
            {span.name for span in spans},
            {
                "hello.request",
                "hello.grpc.client",
                "hello.grpc.server",
                "hello.nats.publish",
                "hello.nats.consume",
            },
        )
        trace_ids = {span.context.trace_id for span in spans}
        self.assertEqual(len(trace_ids), 1)
        self.assertEqual(len({span.context.span_id for span in spans}), 5)

        by_name = {span.name: span for span in spans}
        self.assertEqual(
            by_name["hello.grpc.client"].parent.span_id, by_name["hello.request"].context.span_id
        )
        self.assertEqual(
            by_name["hello.grpc.server"].parent.span_id,
            by_name["hello.grpc.client"].context.span_id,
        )
        self.assertEqual(
            by_name["hello.nats.publish"].parent.span_id,
            by_name["hello.grpc.server"].context.span_id,
        )
        self.assertEqual(
            by_name["hello.nats.consume"].parent.span_id,
            by_name["hello.nats.publish"].context.span_id,
        )

        serialized_spans = repr(spans)
        self.assertNotIn("HOSTILE-SENTINEL", serialized_spans)
        self.assertEqual({key for key, _ in receipt.grpc_metadata}, {"traceparent"})
        self.assertEqual(set(receipt.nats_headers), {"traceparent"})
        self.assertNotIn("HOSTILE-SENTINEL", repr(receipt))

        logs = [json.loads(line) for line in receipt.log_lines]
        self.assertEqual({record["event"] for record in logs}, {"hello.started", "hello.completed"})
        self.assertEqual({record["version"] for record in logs}, {self.release_version})
        self.assertEqual({record["trace_id"] for record in logs}, {f"{next(iter(trace_ids)):032x}"})
        self.assertTrue(all("message" not in record for record in logs))

        metrics_data = self.metric_reader.get_metrics_data()
        metric_names: set[str] = set()
        metric_attribute_keys: set[str] = set()
        for resource_metric in metrics_data.resource_metrics:
            for scope_metric in resource_metric.scope_metrics:
                for metric in scope_metric.metrics:
                    metric_names.add(metric.name)
                    for point in metric.data.data_points:
                        metric_attribute_keys.update(point.attributes)
        self.assertEqual(metric_names, {HELLO_REQUESTS, HELLO_DURATION})
        self.assertLessEqual(
            metric_attribute_keys,
            {"engram.operation", "engram.result", "rpc.system.name", "messaging.system"},
        )
        self.assertNotIn("HOSTILE-SENTINEL", repr(metrics_data))


if __name__ == "__main__":
    unittest.main()
