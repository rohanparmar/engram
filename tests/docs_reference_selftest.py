#!/usr/bin/env python3
"""Exercise the generated contract inventory against representative sources."""

from __future__ import annotations

import importlib.util
import tempfile
from pathlib import Path

REPOSITORY_ROOT = Path(__file__).resolve().parents[1]
MODULE_PATH = REPOSITORY_ROOT / "scripts" / "generate_docs_reference.py"
SPEC = importlib.util.spec_from_file_location("engram_docs_reference", MODULE_PATH)
if SPEC is None or SPEC.loader is None:
    raise SystemExit("could not load generated-reference hook")
MODULE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(MODULE)

with tempfile.TemporaryDirectory(prefix="engram-doc-reference-") as temporary:
    fixture_root = Path(temporary)
    proto = fixture_root / "proto" / "engram" / "v1" / "service.proto"
    api = fixture_root / "api" / "openapi.yaml"
    proto.parent.mkdir(parents=True)
    api.parent.mkdir(parents=True)
    proto.write_text(
        """\
syntax = "proto3";
package engram.v1;
message PingRequest {}
message PingResponse {}
service FixtureService {
  rpc Ping(PingRequest) returns (PingResponse);
}
""",
        encoding="utf-8",
    )
    api.write_text("openapi: 3.1.0\n", encoding="utf-8")

    MODULE.REPOSITORY_ROOT = fixture_root
    protocol_reference = MODULE.protocol_reference()
    api_reference = MODULE.api_reference()

    for expected in (
        "package engram.v1;",
        "message PingRequest",
        "service FixtureService",
        "rpc Ping",
    ):
        if expected not in protocol_reference:
            raise SystemExit(f"generated protocol reference omitted {expected!r}")
    for expected in ("api/openapi.yaml", "proto/engram/v1/service.proto"):
        if expected not in api_reference:
            raise SystemExit(f"generated API reference omitted {expected!r}")

print("Generated protocol and API reference self-test passed.")
