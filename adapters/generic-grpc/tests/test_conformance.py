from __future__ import annotations

from concurrent import futures
import hashlib
from pathlib import Path
import struct
import sys
import unittest


ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "adapters/generic-grpc"))
sys.path.insert(0, str(ROOT / "gen/python"))
sys.path.insert(0, str(ROOT / "python"))

import grpc  # noqa: E402 - bootstrap repository package paths above
from blake3 import blake3  # noqa: E402
from cryptography.hazmat.primitives.asymmetric.ed25519 import (  # noqa: E402
    Ed25519PrivateKey,
)
from google.protobuf import timestamp_pb2  # noqa: E402
from opentelemetry.sdk.metrics import MeterProvider  # noqa: E402
from opentelemetry.sdk.metrics.export import InMemoryMetricReader  # noqa: E402
from opentelemetry.sdk.trace import TracerProvider  # noqa: E402
from opentelemetry.sdk.trace.export import SimpleSpanProcessor  # noqa: E402
from opentelemetry.sdk.trace.export.in_memory_span_exporter import (  # noqa: E402
    InMemorySpanExporter,
)

from engram.crypto import KeyValidity  # noqa: E402
from engram.v1 import (  # noqa: E402
    authorization_pb2,
    event_pb2,
    generic_robot_adapter_pb2,
    generic_robot_adapter_pb2_grpc,
    robot_pb2,
    services_pb2_grpc,
    sync_pb2,
)
from engram_generic_grpc.server import (  # noqa: E402
    AdapterConfig,
    GenericRobotAdapter,
    GenericRobotAdapterSignals,
)


TENANT_ID = bytes.fromhex("018f0000000070008000000000000001")
SITE_ID = bytes.fromhex("018f0000000070008000000000000002")
SOURCE_ACTOR_ID = bytes.fromhex("018f0000000070008000000000000003")
ROBOT_ID = bytes.fromhex("018f0000000070008000000000000004")
ROBOT_BOOT_ID = bytes.fromhex("018f0000000070008000000000000005")
EVENT_ID = bytes.fromhex("018f0000000070008000000000000006")
OUTCOME_EVENT_ID = bytes.fromhex("018f000000007000800000000000000a")
TRACE_ID = bytes.fromhex("101112131415161718191a1b1c1d1e1f")
SPAN_ID = bytes.fromhex("2021222324252627")
ACTION_OUTCOME_ID = bytes.fromhex("018f0000000070008000000000000007")
ACTION_PROPOSAL_ID = bytes.fromhex("018f0000000070008000000000000008")
AUTHORIZATION_DECISION_ID = bytes.fromhex("018f0000000070008000000000000009")
TEST_SEED = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
RECORDED_NS = 1_785_853_802_223_456_789
CONTENT_HASH_DOMAIN = b"ENGRAM\x00GOLDEN_EVENT_HASH\x00V1\x00"
SIGNATURE_DOMAIN = b"ENGRAM\x00GOLDEN_EVENT_SIGNATURE\x00V1\x00"
BATCH_HASH_DOMAIN = b"engram.append-events.batch-hash/draft-v1\x00"
TRACEPARENT = f"00-{TRACE_ID.hex()}-{SPAN_ID.hex()}-01"


class RecordingEngramd(services_pb2_grpc.EngramMemoryServiceServicer):
    def __init__(self, *, retry_first: bool = False) -> None:
        self.retry_first = retry_first
        self.requests: list[sync_pb2.AppendEventsRequest] = []
        self.metadata: list[tuple[tuple[str, str | bytes], ...]] = []

    def AppendEvents(self, request, context):  # noqa: N802 - generated gRPC interface
        copied = sync_pb2.AppendEventsRequest()
        copied.CopyFrom(request)
        self.requests.append(copied)
        self.metadata.append(
            tuple((item.key, item.value) for item in context.invocation_metadata())
        )
        event = event_pb2.EventEnvelope.FromString(request.event_wires[0])
        retry = self.retry_first and len(self.requests) == 1
        return sync_pb2.AppendEventsResponse(
            results=[
                sync_pb2.EventAppendResult(
                    event_id=event.event_id,
                    status=(
                        sync_pb2.EVENT_APPEND_STATUS_RETRYABLE_ERROR
                        if retry
                        else sync_pb2.EVENT_APPEND_STATUS_ACCEPTED
                    ),
                    reason_code=(
                        sync_pb2.EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE
                        if retry
                        else sync_pb2.EVENT_APPEND_REASON_CODE_UNSPECIFIED
                    ),
                    admission_scope=sync_pb2.EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY,
                )
            ],
            highest_durable_source_sequence=event.source_sequence,
        )


class RunningServers:
    def __init__(self, *, retry_first: bool = False) -> None:
        self.engramd = RecordingEngramd(retry_first=retry_first)
        self.engramd_server = grpc.server(futures.ThreadPoolExecutor(max_workers=2))
        services_pb2_grpc.add_EngramMemoryServiceServicer_to_server(
            self.engramd, self.engramd_server
        )
        engramd_port = self.engramd_server.add_insecure_port("127.0.0.1:0")
        self.engramd_server.start()

        signing_key = Ed25519PrivateKey.from_private_bytes(TEST_SEED)
        config = AdapterConfig(
            engramd_endpoint=f"127.0.0.1:{engramd_port}",
            tenant_id=TENANT_ID,
            site_id=SITE_ID,
            source_actor_id=SOURCE_ACTOR_ID,
            robot_id=ROBOT_ID,
            hlc_node_id=b"generic-adapter-test",
            signing_key=signing_key,
            signing_key_validity=KeyValidity(1_700_000_000, 0, 1_900_000_000, 0),
            append_timeout_seconds=1.0,
        )
        self.metric_reader = InMemoryMetricReader()
        meter_provider = MeterProvider(metric_readers=[self.metric_reader])
        self.span_exporter = InMemorySpanExporter()
        tracer_provider = TracerProvider()
        tracer_provider.add_span_processor(SimpleSpanProcessor(self.span_exporter))
        signals = GenericRobotAdapterSignals(
            meter_provider.get_meter("generic-adapter-test"),
            tracer_provider.get_tracer("generic-adapter-test"),
        )
        self.adapter = GenericRobotAdapter(
            config,
            now_ns=lambda: RECORDED_NS,
            signals=signals,
        )
        self.adapter_server = grpc.server(futures.ThreadPoolExecutor(max_workers=2))
        generic_robot_adapter_pb2_grpc.add_GenericRobotAdapterServiceServicer_to_server(
            self.adapter, self.adapter_server
        )
        adapter_port = self.adapter_server.add_insecure_port("127.0.0.1:0")
        self.adapter_server.start()
        self.channel = grpc.insecure_channel(
            f"127.0.0.1:{adapter_port}", options=(("grpc.enable_http_proxy", 0),)
        )
        self.stub = generic_robot_adapter_pb2_grpc.GenericRobotAdapterServiceStub(self.channel)
        self.verifying_key = signing_key.public_key()

    def close(self) -> None:
        self.channel.close()
        self.adapter_server.stop(0).wait()
        self.adapter.close()
        self.engramd_server.stop(0).wait()


def request_context(*, event_id: bytes = EVENT_ID) -> object:
    return generic_robot_adapter_pb2.GenericRobotAdapterServiceRecordRequest().context.__class__(
        request_id=event_id,
        trace_id=TRACE_ID,
        span_id=SPAN_ID,
        principal_id=SOURCE_ACTOR_ID,
        tenant_id=TENANT_ID,
        site_id=SITE_ID,
        robot_id=ROBOT_ID,
        purpose="robot-record",
    )


def observation_request(*, value: bytes = b"open") -> object:
    return generic_robot_adapter_pb2.GenericRobotAdapterServiceRecordRequest(
        context=request_context(),
        robot_boot_id=ROBOT_BOOT_ID,
        source_sequence=17,
        observed_at=timestamp_pb2.Timestamp(seconds=1_785_853_801, nanos=123_456_789),
        clock_uncertainty_ms=7,
        privacy_class=1,
        retention_class=2,
        observation=robot_pb2.RobotObservation(
            observation_type="gripper.state",
            encoding="application/octet-stream",
            value=value,
            value_sha256=hashlib.sha256(value).digest(),
        ),
    )


def outcome_request() -> object:
    return generic_robot_adapter_pb2.GenericRobotAdapterServiceRecordRequest(
        context=request_context(event_id=OUTCOME_EVENT_ID),
        robot_boot_id=ROBOT_BOOT_ID,
        source_sequence=18,
        observed_at=timestamp_pb2.Timestamp(seconds=1_785_853_801, nanos=223_456_789),
        clock_uncertainty_ms=8,
        privacy_class=1,
        retention_class=5,
        outcome=authorization_pb2.ActionOutcome(
            action_outcome_id=ACTION_OUTCOME_ID,
            action_proposal_id=ACTION_PROPOSAL_ID,
            authorization_decision_id=AUTHORIZATION_DECISION_ID,
            started_at=timestamp_pb2.Timestamp(seconds=1_785_853_800),
            ended_at=timestamp_pb2.Timestamp(seconds=1_785_853_801),
            status=authorization_pb2.ACTION_OUTCOME_STATUS_SUCCEEDED,
        ),
    )


def expected_batch_hash(wire: bytes) -> bytes:
    return hashlib.sha256(
        BATCH_HASH_DOMAIN + struct.pack(">Q", 1) + struct.pack(">Q", len(wire)) + wire
    ).digest()


def record(stub, request, *, metadata=(("traceparent", TRACEPARENT),)):
    return stub.Record(request, timeout=2, metadata=metadata)


class GenericRobotAdapterConformanceTest(unittest.TestCase):
    def assert_signed_event(
        self,
        servers: RunningServers,
        *,
        event_id: bytes,
        event_type: str,
        type_url: str,
    ) -> None:
        append = servers.engramd.requests[-1]
        self.assertEqual(append.events, [])
        self.assertEqual(append.compression, sync_pb2.COMPRESSION_NONE)
        self.assertEqual(len(append.event_wires), 1)
        wire = append.event_wires[0]
        self.assertEqual(append.batch_hash, expected_batch_hash(wire))
        event = event_pb2.EventEnvelope.FromString(wire)
        self.assertEqual(wire, event.SerializeToString(deterministic=True))
        self.assertEqual(event.event_id, event_id)
        self.assertEqual(event.event_type, event_type)
        self.assertEqual(event.payload.type_url, type_url)
        self.assertEqual(event.signature.algorithm, "Ed25519")
        self.assertEqual(event.signature.signed_at, event.recorded_at)

        unsigned = event_pb2.EventEnvelope()
        unsigned.CopyFrom(event)
        unsigned.ClearField("content_hash")
        unsigned.ClearField("signature")
        content = unsigned.SerializeToString(deterministic=True)
        expected_hash = blake3(
            CONTENT_HASH_DOMAIN + struct.pack(">Q", len(content)) + content
        ).digest(length=32)
        self.assertEqual(event.content_hash, expected_hash)
        algorithm = event.signature.algorithm.encode()
        preimage = b"".join(
            (
                SIGNATURE_DOMAIN,
                struct.pack(">I", len(event.content_hash)),
                event.content_hash,
                struct.pack(">I", len(algorithm)),
                algorithm,
                struct.pack(">I", len(event.signature.key_id)),
                event.signature.key_id,
                struct.pack(
                    ">qI", event.signature.signed_at.seconds, event.signature.signed_at.nanos
                ),
            )
        )
        servers.verifying_key.verify(event.signature.value, preimage)

    def test_observation_and_outcome_become_signed_exact_wire_appends(self) -> None:
        servers = RunningServers()
        try:
            observation = record(servers.stub, observation_request())
            self.assertEqual(observation.status, sync_pb2.EVENT_APPEND_STATUS_ACCEPTED)
            self.assert_signed_event(
                servers,
                event_id=EVENT_ID,
                event_type="engram.robot.observation.recorded",
                type_url="type.googleapis.com/engram.v1.RobotObservation",
            )
            outcome = record(servers.stub, outcome_request())
            self.assertEqual(outcome.status, sync_pb2.EVENT_APPEND_STATUS_ACCEPTED)
            self.assert_signed_event(
                servers,
                event_id=OUTCOME_EVENT_ID,
                event_type="engram.action.outcome.recorded",
                type_url="type.googleapis.com/engram.v1.ActionOutcome",
            )
        finally:
            servers.close()

    def test_telemetry_is_low_cardinality_and_contains_no_record_identity(self) -> None:
        servers = RunningServers()
        try:
            record(servers.stub, observation_request())

            metric_data = servers.metric_reader.get_metrics_data()
            metrics_by_name = {
                metric.name: metric
                for resource in metric_data.resource_metrics
                for scope in resource.scope_metrics
                for metric in scope.metrics
            }
            self.assertEqual(
                set(metrics_by_name),
                {"engram.adapter.records", "engram.adapter.duration"},
            )
            for metric in metrics_by_name.values():
                for point in metric.data.data_points:
                    self.assertEqual(
                        dict(point.attributes),
                        {
                            "engram.operation": "record",
                            "engram.result": "accepted",
                            "rpc.system.name": "grpc",
                        },
                    )

            spans = servers.span_exporter.get_finished_spans()
            self.assertEqual([span.name for span in spans], ["adapter.receive"])
            self.assertEqual(spans[0].context.trace_id, int.from_bytes(TRACE_ID, "big"))
            self.assertEqual(spans[0].parent.span_id, int.from_bytes(SPAN_ID, "big"))
            self.assertEqual(
                dict(spans[0].attributes),
                {
                    "engram.operation": "record",
                    "engram.result": "accepted",
                    "rpc.system.name": "grpc",
                },
            )
            telemetry_text = repr((metric_data, spans))
            for identity in (TENANT_ID, SITE_ID, SOURCE_ACTOR_ID, ROBOT_ID, EVENT_ID):
                self.assertNotIn(identity.hex(), telemetry_text)
            forwarded = dict(servers.engramd.metadata[0])["traceparent"].split("-")
            self.assertEqual(forwarded[1], TRACE_ID.hex())
            self.assertEqual(forwarded[2], f"{spans[0].context.span_id:016x}")
        finally:
            servers.close()

    def test_missing_forbidden_and_mismatched_trace_contexts_fail_closed(self) -> None:
        servers = RunningServers()
        try:
            hostile_metadata = (
                (),
                (("traceparent", TRACEPARENT), ("tracestate", "private=value")),
                (("traceparent", f"00-{TRACE_ID.hex()}-3031323334353637-01"),),
            )
            for metadata in hostile_metadata:
                with self.assertRaises(grpc.RpcError) as rejected:
                    record(servers.stub, observation_request(), metadata=metadata)
                self.assertEqual(rejected.exception.code(), grpc.StatusCode.INVALID_ARGUMENT)
            self.assertEqual(servers.engramd.requests, [])
        finally:
            servers.close()

    def test_accepted_identity_reuses_wire_and_rejects_changed_content(self) -> None:
        servers = RunningServers()
        try:
            first = record(servers.stub, observation_request())
            second = record(servers.stub, observation_request())
            self.assertEqual(first.status, sync_pb2.EVENT_APPEND_STATUS_ACCEPTED)
            self.assertEqual(second.status, sync_pb2.EVENT_APPEND_STATUS_ACCEPTED)
            self.assertEqual(
                servers.engramd.requests[0].event_wires,
                servers.engramd.requests[1].event_wires,
            )

            with self.assertRaises(grpc.RpcError) as changed:
                record(servers.stub, observation_request(value=b"closed"))
            self.assertEqual(changed.exception.code(), grpc.StatusCode.ALREADY_EXISTS)
            self.assertEqual(len(servers.engramd.requests), 2)
        finally:
            servers.close()

    def test_retry_reuses_wire_and_changed_payload_for_pending_sequence_fails(self) -> None:
        servers = RunningServers(retry_first=True)
        try:
            first = record(servers.stub, observation_request())
            self.assertEqual(first.status, sync_pb2.EVENT_APPEND_STATUS_RETRYABLE_ERROR)

            with self.assertRaises(grpc.RpcError) as changed:
                record(servers.stub, observation_request(value=b"closed"))
            self.assertEqual(changed.exception.code(), grpc.StatusCode.ALREADY_EXISTS)
            self.assertEqual(len(servers.engramd.requests), 1)

            second = record(servers.stub, observation_request())
            self.assertEqual(second.status, sync_pb2.EVENT_APPEND_STATUS_ACCEPTED)
            self.assertEqual(
                servers.engramd.requests[0].event_wires,
                servers.engramd.requests[1].event_wires,
            )
            self.assertEqual(first.event_id, second.event_id)
            self.assertEqual(first.content_hash, second.content_hash)
        finally:
            servers.close()


if __name__ == "__main__":
    unittest.main()
