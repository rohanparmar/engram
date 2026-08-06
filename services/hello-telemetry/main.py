#!/usr/bin/env python3
"""Emit the private M0-009 hello over loopback gRPC, NATS, and OTLP."""

from __future__ import annotations

import asyncio
import os
import sys

from engram import collect_build_info
from engram.telemetry import HelloSignals, OtlpHttpRuntime, SafeIdentity, run_hello_chain


async def run() -> int:
    key_hex = os.environ.get("ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX", "")
    try:
        key = bytes.fromhex(key_hex)
    except ValueError:
        key = b""
    if len(key) != 32:
        print(
            "ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX must be exactly 64 hexadecimal characters",
            file=sys.stderr,
        )
        return 2

    release_version = collect_build_info().release_version
    runtime = OtlpHttpRuntime.create(
        service_name="engram-hello",
        service_version=release_version,
        collector_base_url=os.environ.get("ENGRAM_OTEL_HTTP_BASE_URL", "http://127.0.0.1:4318"),
    )
    receipt = None
    primary_error: BaseException | None = None
    try:
        receipt = await run_hello_chain(
            tracer=runtime.tracer_provider.get_tracer("engram.telemetry.hello"),
            signals=HelloSignals(runtime.meter_provider.get_meter("engram.telemetry.hello")),
            identity=SafeIdentity.from_raw(
                key=key,
                site_id=os.environ.get("ENGRAM_HELLO_SITE_ID", "local-development"),
            ),
            version=release_version,
            nats_url=os.environ.get("ENGRAM_NATS_URL", "nats://127.0.0.1:4222"),
            log_emitter=runtime.emit_log,
        )
    except BaseException as error:
        primary_error = error
    try:
        runtime.shutdown()
    except BaseException:
        if primary_error is None:
            raise
    if primary_error is not None:
        raise primary_error
    if receipt is None:
        raise RuntimeError("private telemetry hello returned no receipt")
    print(receipt.render_transport_receipt())
    return 0


def main() -> int:
    return asyncio.run(run())


if __name__ == "__main__":
    raise SystemExit(main())
