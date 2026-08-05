#!/usr/bin/env python3
"""Isolated real-NATS proof for the private raw HMSG boundary."""

from __future__ import annotations

import asyncio
import json
import sys

from opentelemetry import trace

from engram.telemetry.nats_boundary import (
    NatsHeaderRejection,
    RawValidatedNatsHeaders,
    StrictNatsClient,
)
from engram.telemetry.propagation import extract_nats_headers

SUBJECT = "engram.hello"
TRACEPARENT = b"00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"


def header_block(*lines: bytes) -> bytes:
    return b"NATS/1.0\r\n" + b"\r\n".join(lines) + b"\r\n\r\n"


async def connect_subscriber(port: int) -> StrictNatsClient:
    url = f"nats://127.0.0.1:{port}"
    for _attempt in range(50):
        client = StrictNatsClient()
        try:
            await client.connect(
                servers=[url],
                name="engram-raw-boundary-proof",
                allow_reconnect=False,
                max_reconnect_attempts=0,
                connect_timeout=0.2,
            )
            return client
        except BaseException:
            if not client.is_closed:
                await client.close()
            await asyncio.sleep(0.1)
    raise RuntimeError("NATS did not become ready inside the isolated deadline")


async def open_raw_publisher(
    port: int,
) -> tuple[asyncio.StreamReader, asyncio.StreamWriter]:
    reader, writer = await asyncio.open_connection("127.0.0.1", port)
    info = await asyncio.wait_for(reader.readline(), timeout=2)
    if not info.startswith(b"INFO "):
        raise RuntimeError("NATS publisher did not receive an INFO line")
    writer.write(
        b'CONNECT {"verbose":false,"pedantic":true,"headers":true}\r\nPING\r\n'
    )
    await writer.drain()
    while True:
        line = await asyncio.wait_for(reader.readline(), timeout=2)
        if line == b"PONG\r\n":
            return reader, writer
        if not line:
            raise RuntimeError("NATS publisher closed during handshake")


async def publish_raw(writer: asyncio.StreamWriter, headers: bytes) -> None:
    size = len(headers)
    writer.write(f"HPUB {SUBJECT} {size} {size}\r\n".encode("ascii"))
    writer.write(headers)
    writer.write(b"\r\n")
    await writer.drain()


async def run(port: int) -> dict[str, object]:
    client = await connect_subscriber(port)
    subscription = await client.subscribe(SUBJECT)
    await client.flush(timeout=2)
    reader: asyncio.StreamReader | None = None
    writer: asyncio.StreamWriter | None = None
    try:
        reader, writer = await open_raw_publisher(port)
        sentinel = b"raw-real-nats-sentinel"
        hostile = (
            (
                header_block(
                    b"traceparent: " + TRACEPARENT,
                    b"traceparent: " + TRACEPARENT,
                ),
                NatsHeaderRejection.DUPLICATE,
            ),
            (
                header_block(
                    b"TraceParent: " + TRACEPARENT,
                    b"traceparent: " + TRACEPARENT,
                ),
                NatsHeaderRejection.DUPLICATE,
            ),
            (header_block(b"traceparent " + TRACEPARENT), NatsHeaderRejection.MALFORMED),
            (
                header_block(
                    b"traceparent: " + TRACEPARENT,
                    b"authorization: " + sentinel,
                ),
                NatsHeaderRejection.NON_CANONICAL,
            ),
            (
                header_block(b"traceparent: " + TRACEPARENT, b"baggage: " + sentinel),
                NatsHeaderRejection.NON_CANONICAL,
            ),
            (
                header_block(b"tracepar\xffent: " + TRACEPARENT),
                NatsHeaderRejection.INVALID_TEXT,
            ),
            (
                header_block(b"traceparent: " + TRACEPARENT + b"\xff"),
                NatsHeaderRejection.INVALID_TEXT,
            ),
        )
        reasons: list[str] = []
        for raw_headers, expected in hostile:
            await publish_raw(writer, raw_headers)
            message = await subscription.next_msg(timeout=2)
            if not isinstance(message.headers, RawValidatedNatsHeaders):
                raise RuntimeError("real NATS message bypassed the raw boundary")
            if message.headers.rejection != expected or message.headers:
                raise RuntimeError("real NATS hostile header was not rejected safely")
            if sentinel.decode("ascii") in repr(message.headers):
                raise RuntimeError("rejected NATS bytes survived in the verdict")
            reasons.append(expected.value)

        await publish_raw(writer, header_block(b"traceparent: " + TRACEPARENT))
        valid = await subscription.next_msg(timeout=2)
        if not isinstance(valid.headers, RawValidatedNatsHeaders):
            raise RuntimeError("valid real NATS message bypassed the raw boundary")
        if valid.headers.rejection is not None or set(valid.headers) != {"traceparent"}:
            raise RuntimeError("valid real NATS traceparent was not preserved")
        context = extract_nats_headers(valid.headers)
        span_context = trace.get_current_span(context).get_span_context()
        if not span_context.is_valid or not span_context.is_remote:
            raise RuntimeError("valid real NATS traceparent did not create a remote context")

        writer.write(b"PING\r\n")
        await writer.drain()
        while True:
            line = await asyncio.wait_for(reader.readline(), timeout=2)
            if line == b"PONG\r\n":
                break
            if not line:
                raise RuntimeError("NATS publisher did not remain live after hostile messages")
        return {
            "kind": "engram.nats_raw_boundary_receipt",
            "schema_version": 1,
            "broker": "nats-2.14.4-loopback",
            "client": "nats-py-2.15.0",
            "hostile_messages": len(hostile),
            "rejection_reasons": sorted(set(reasons)),
            "valid_followup_remote_context": True,
        }
    finally:
        if writer is not None:
            writer.close()
            await writer.wait_closed()
        await asyncio.wait_for(subscription.unsubscribe(), timeout=1)
        if not client.is_closed:
            await asyncio.wait_for(client.close(), timeout=1)


def main() -> int:
    if len(sys.argv) != 2 or not sys.argv[1].isdigit():
        print("usage: telemetry_transport_runtime.py <loopback-nats-port>", file=sys.stderr)
        return 2
    port = int(sys.argv[1])
    if not 1 <= port <= 65535:
        print("loopback NATS port is outside the valid range", file=sys.stderr)
        return 2
    receipt = asyncio.run(run(port))
    print(json.dumps(receipt, sort_keys=True, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
