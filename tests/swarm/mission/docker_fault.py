"""Forward real Docker calls with declared container-start or SQL setup faults."""

import json
import os
from pathlib import Path
import subprocess
import sys

docker = os.environ["ENGRAM_CLEANUP_REAL_DOCKER"]
evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
arguments = sys.argv[1:]
fault = os.environ.get("ENGRAM_CLEANUP_FAULT", "meta")
if arguments[0] == "run":
    container = arguments[arguments.index("--name") + 1]
    owner = arguments[arguments.index("--label") + 1].split("=", 1)[1]
    (evidence / "creation-intent.json").write_text(
        json.dumps({"container": container, "owner": owner}) + "\n"
    )
    if fault == "start":
        arguments[-1:-1] = ["--entrypoint", "/engram-cleanup-missing-entrypoint"]
input_bytes = sys.stdin.buffer.read() if arguments[:2] == ["exec", "--interactive"] else None
if fault == "meta" and input_bytes and input_bytes.startswith(b"CREATE SCHEMA engram_meta;"):
    input_bytes += b"\nSELECT 1 / 0;\n"
result = subprocess.run([docker, *arguments], input=input_bytes, capture_output=True, check=False)
if arguments[0] == "run":
    inspection = subprocess.run([docker, "inspect", container], capture_output=True, check=False)
    if inspection.returncode == 0:
        (evidence / "created-container.json").write_bytes(inspection.stdout)
sys.stdout.buffer.write(result.stdout)
sys.stderr.buffer.write(result.stderr)
raise SystemExit(result.returncode)
