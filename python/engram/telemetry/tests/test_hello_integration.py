from __future__ import annotations

import asyncio
import json
import os
import time
import unittest
from dataclasses import replace
from unittest import mock

import grpc
from opentelemetry.sdk.metrics import MeterProvider
from opentelemetry.sdk.metrics.export import InMemoryMetricReader

from engram.telemetry.conventions import HELLO_DURATION, HELLO_REQUESTS
from engram.telemetry.hello import (
    HelloReceipt,
    HelloSignals,
    SpanHop,
    TransportConfigurationError,
    TransportIntegrityError,
    _GRPC_CHANNEL_OPTIONS,
    _run_bounded_cleanup_steps,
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


class NetworkHelloRuntimeHostileTest(unittest.IsolatedAsyncioTestCase):
    async def test_grpc_channel_ignores_all_ambient_proxy_routes(self) -> None:
        proxy_connections: list[bytes] = []

        async def trap_proxy(
            reader: asyncio.StreamReader, writer: asyncio.StreamWriter
        ) -> None:
            proxy_connections.append(await reader.read(4096))
            writer.close()
            await writer.wait_closed()

        proxy = await asyncio.start_server(trap_proxy, "127.0.0.1", 0)
        proxy_port = proxy.sockets[0].getsockname()[1]
        proxy_url = f"http://127.0.0.1:{proxy_port}"
        server = grpc.aio.server()
        grpc_port = server.add_insecure_port("127.0.0.1:0")
        await server.start()
        channel: grpc.aio.Channel | None = None
        hostile = {
            "grpc_proxy": proxy_url,
            "GRPC_PROXY": proxy_url,
            "http_proxy": proxy_url,
            "HTTP_PROXY": proxy_url,
            "https_proxy": proxy_url,
            "HTTPS_PROXY": proxy_url,
            "all_proxy": proxy_url,
            "ALL_PROXY": proxy_url,
            "no_proxy": "",
            "NO_PROXY": "",
        }
        try:
            with mock.patch.dict(os.environ, hostile, clear=False):
                channel = grpc.aio.insecure_channel(
                    f"127.0.0.1:{grpc_port}", options=_GRPC_CHANNEL_OPTIONS
                )
                await asyncio.wait_for(channel.channel_ready(), timeout=2)
            await asyncio.sleep(0.05)
            self.assertEqual(proxy_connections, [])
        finally:
            if channel is not None:
                await channel.close()
            await server.stop(0)
            proxy.close()
            await proxy.wait_closed()

    async def test_each_cleanup_is_bounded_and_primary_error_wins(self) -> None:
        calls: list[str] = []

        async def never() -> None:
            calls.append("never")
            await asyncio.Event().wait()

        async def fail() -> None:
            calls.append("fail")
            raise RuntimeError("raw-cleanup-sentinel")

        async def succeed() -> None:
            calls.append("succeed")

        steps = (("never", never), ("fail", fail), ("succeed", succeed))
        started = time.monotonic()
        with self.assertRaises(TransportIntegrityError) as raised:
            await _run_bounded_cleanup_steps(
                steps, timeout_seconds=0.02, primary_failure=False
            )
        self.assertLess(time.monotonic() - started, 0.2)
        self.assertEqual(calls, ["never", "fail", "succeed"])
        self.assertNotIn("raw-cleanup-sentinel", str(raised.exception))

        calls.clear()
        await _run_bounded_cleanup_steps(steps, timeout_seconds=0.02, primary_failure=True)
        self.assertEqual(calls, ["never", "fail", "succeed"])

        async def cancel() -> None:
            calls.append("cancel")
            raise asyncio.CancelledError

        calls.clear()
        with self.assertRaises(asyncio.CancelledError):
            await _run_bounded_cleanup_steps(
                (("cancel", cancel), ("succeed", succeed)),
                timeout_seconds=0.02,
                primary_failure=False,
            )
        self.assertEqual(calls, ["cancel", "succeed"])


if __name__ == "__main__":
    unittest.main()
