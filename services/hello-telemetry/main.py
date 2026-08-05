#!/usr/bin/env python3
"""Emit the private M0-009 hello trace, metrics, and safe logs."""

from __future__ import annotations

import os
import sys

from engram import collect_build_info
from engram.telemetry import HelloSignals, OtlpHttpRuntime, SafeIdentity, run_hello_chain


def main() -> int:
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
    try:
        run_hello_chain(
            tracer=runtime.tracer_provider.get_tracer("engram.telemetry.hello"),
            signals=HelloSignals(runtime.meter_provider.get_meter("engram.telemetry.hello")),
            identity=SafeIdentity.from_raw(
                key=key,
                site_id=os.environ.get("ENGRAM_HELLO_SITE_ID", "local-development"),
            ),
            version=release_version,
            log_emitter=runtime.emit_log,
        )
    finally:
        runtime.shutdown()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
