#!/usr/bin/env python3
"""Deterministic owner/native composition in a newly owned PostgreSQL instance."""

from __future__ import annotations

import os
import hashlib
import json
from pathlib import Path
import platform
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
if sys.argv[1:] not in ([], ["--http"], ["--http-quota"]):
    raise SystemExit("usage: run.py [--http | --http-quota]")
HTTP = bool(sys.argv[1:])
QUOTA = sys.argv[1:] == ["--http-quota"]
if QUOTA and (platform.system(), platform.machine()) != ("Darwin", "arm64"):
    raise SystemExit("--http-quota requires arm64 macOS")
os.environ.setdefault(
    "ENGRAM_SWARM_EVIDENCE_DIR",
    str(ROOT / ".cache/swarm-evidence/g1-composition" / f"run-{time.time_ns()}"),
)
sys.path.insert(0, str(ROOT / "tests/swarm/mission"))
from harness import EVIDENCE, cleanup, run, setup  # noqa: E402

source_files = [
    *sorted((ROOT / "tests/swarm/g1").glob("*.py")),
    ROOT / "tests/swarm/g1/owner_navigation.rs",
    ROOT / "services/hub/tests/swarm_g1.rs",
    ROOT / "tests/swarm/execution_owner/fixture.rs",
    ROOT / "tests/swarm/execution_owner/gateway.rs",
]
if HTTP:
    source_files.extend(
        ROOT / path
        for path in (
            "tests/swarm/g1/http_native.rs",
            "tests/swarm/g1/driver_private.rs",
            "tests/swarm/g1/driver_quota.rs",
            "tests/swarm/g1/native_sync_fault.c",
            "tests/swarm/g1/native_sync_fault_preflight.c",
            "services/inspector-api/tests/swarm_native_http.rs",
            "services/inspector-api/src/swarm/gateway.rs",
            "services/inspector-api/src/swarm/mission.rs",
            "services/inspector-api/src/swarm/mission_codec.rs",
            "services/inspector-api/src/swarm/driver.rs",
            "services/inspector-api/src/swarm/driver_journal.rs",
        )
    )
source_hashes = {}
for path in source_files:
    relative = path.relative_to(ROOT)
    destination = EVIDENCE / "sources" / relative
    destination.parent.mkdir(parents=True, exist_ok=True)
    content = path.read_bytes()
    destination.write_bytes(content)
    source_hashes[str(relative)] = hashlib.sha256(content).hexdigest()
(EVIDENCE / "source-hashes.json").write_text(json.dumps(source_hashes, indent=2) + "\n")
run("source-head", ["git", "rev-parse", "HEAD"])
run("source-diff", ["git", "diff", "--binary", "HEAD"])

if QUOTA:
    injection = EVIDENCE.resolve() / "sync-fault"
    injection.mkdir(mode=0o700)
    library = injection / "native-sync-fault.dylib"
    run(
        "build-sync-fault",
        [
            "xcrun",
            "clang",
            "-arch",
            "arm64",
            "-O1",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-dynamiclib",
            str(ROOT / "tests/swarm/g1/native_sync_fault.c"),
            "-o",
            str(library),
        ],
    )
    os.environ.update(
        {
            "ENGRAM_SWARM_SYNC_FAULT_LIBRARY": str(library),
            "ENGRAM_SWARM_SYNC_FAULT_MARKER": str(injection / "arm"),
            "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER": f"{sys.executable} {ROOT / 'tests/swarm/g1/native_sync_fault_runner.py'}",
        }
    )
elif os.environ.get("ENGRAM_SWARM_SYNC_FAULT_MARKER"):
    raise SystemExit("controlled sync injection requires --http-quota")

record = setup()
try:
    run(
        "native-http" if HTTP else "native-owner",
        [
            str(ROOT / "scripts/mise.sh"),
            "exec",
            "--",
            "cargo",
            "test",
            "--offline",
            "--locked",
            "-p",
            "engram-inspector-api" if HTTP else "engram-hub",
            "--test",
            "swarm_native_http" if HTTP else "swarm_g1",
            "--",
            "--include-ignored" if HTTP else "--ignored",
            "--nocapture",
        ],
        env={
            **os.environ,
            "CARGO_NET_OFFLINE": "true",
            "UV_OFFLINE": "1",
            "COREPACK_ENABLE_NETWORK": "0",
            "ENGRAM_MISE_NO_DOWNLOAD": "1",
            "ENGRAM_CONFORMANCE_OFFLINE": "1",
            "PYTHONDONTWRITEBYTECODE": "1",
            "CARGO_TARGET_DIR": str(ROOT / ".cache/swarm-cargo-target"),
            "CARGO_BUILD_JOBS": "2",
            "ENGRAM_SWARM_TEST_URL": f"postgresql://swarm_test:synthetic-swarm-only@127.0.0.1:{record['port']}/engram",
            "ENGRAM_SWARM_TEST_ADMIN_URL": f"postgresql://postgres:postgres@127.0.0.1:{record['port']}/engram",
        },
    )
    runtime = Path((EVIDENCE / "private-runtime.root").read_text().strip())
    assert runtime.parent == ROOT / ".cache/gw"
    assert json.loads((runtime / "gateway-process.json").read_text())["exit_code"] == 0
    assert not (runtime / "capture.stderr").read_bytes(), "native bridge teardown failed"
    assert not (runtime / "gateway.sock").exists(), "owned native socket remained"
finally:
    cleanup(record)
