"""Names locked by ``config/otel/conventions.json``."""

from __future__ import annotations

SERVICE_NAMESPACE = "engram"
HELLO_REQUESTS = "engram.hello.requests"
HELLO_DURATION = "engram.hello.duration"
ADAPTER_RECORDS = "engram.adapter.records"
ADAPTER_DURATION = "engram.adapter.duration"

SPAN_NAMES = frozenset(
    {
        "adapter.receive",
        "edge.append",
        "sync.upload",
        "hub.persist",
        "claim.propose",
        "validator.run",
        "belief.materialize",
        "memory.query",
        "memory.compile",
        "policy.evaluate",
        "memtrust.evaluate",
        "action.execute",
        "outcome.commit",
        "hello.request",
        "hello.grpc.client",
        "hello.grpc.server",
        "hello.nats.publish",
        "hello.nats.consume",
    }
)

ALLOWED_ATTRIBUTE_KEYS = frozenset(
    {
        "engram.operation",
        "engram.result",
        "engram.reason_code",
        "engram.site.id_hash",
        "engram.robot.id_hash",
        "engram.object.id_hashes",
        "error.type",
        "retry.safe",
        "rpc.method",
        "rpc.system.name",
        "messaging.destination.template",
        "messaging.operation.name",
        "messaging.operation.type",
        "messaging.system",
    }
)

LOW_CARDINALITY_METRIC_KEYS = frozenset(
    {
        "engram.operation",
        "engram.result",
        "rpc.system.name",
        "messaging.system",
    }
)

FORBIDDEN_KEY_FRAGMENTS = (
    "authorization",
    "cookie",
    "credential",
    "evidence",
    "image",
    "password",
    "payload",
    "prompt",
    "secret",
    "token",
    "video",
)

MAX_ATTRIBUTE_BYTES = 256
MAX_OBJECT_IDS = 16
MAX_PROPAGATION_BYTES = 1024
