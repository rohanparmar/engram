"""Owned offline PostgreSQL qualification; no shared database or target writes."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
EVIDENCE = Path(
    os.environ.get(
        "ENGRAM_SWARM_EVIDENCE_DIR",
        str(ROOT / ".cache/swarm-evidence/mission" / f"qualification-{time.time_ns()}"),
    )
)
EVIDENCE.mkdir(parents=True, exist_ok=True)
RECEIPTS = (
    json.loads((EVIDENCE / "commands.json").read_text())
    if (EVIDENCE / "commands.json").is_file()
    else []
)


def run(name, command, *, input_bytes=None, env=None, check=True):
    started = time.monotonic()
    result = subprocess.run(command, cwd=ROOT, env=env, input=input_bytes, capture_output=True)
    stdout = EVIDENCE / f"{name}.stdout"
    stderr = EVIDENCE / f"{name}.stderr"
    stdout.write_bytes(result.stdout)
    stderr.write_bytes(result.stderr)
    RECEIPTS.append(
        {
            "name": name,
            "argv": command,
            "exit_code": result.returncode,
            "elapsed_seconds": round(time.monotonic() - started, 3),
            "stdout": stdout.name,
            "stderr": stderr.name,
            "stdout_sha256": hashlib.sha256(result.stdout).hexdigest(),
            "stderr_sha256": hashlib.sha256(result.stderr).hexdigest(),
        }
    )
    (EVIDENCE / "commands.json").write_text(json.dumps(RECEIPTS, indent=2) + "\n")
    if not (name[:4].isdigit() and result.returncode == 0):
        print(f"{name}: exit {result.returncode}", flush=True)
    if check and result.returncode:
        raise RuntimeError(f"{name} failed; see {stderr}")
    return result


def cleanup(record):
    result = run(
        "cleanup-owner-check",
        [
            "docker",
            "inspect",
            "--format",
            '{{.Id}} {{index .Config.Labels "org.engram.swarm-mission"}}',
            record["container"],
        ],
        check=False,
    )
    if result.returncode:
        # A failed start may not have created anything. A daemon error alone
        # does not establish absence; confirm it through a successful listing.
        present = run(
            "cleanup-presence-check",
            ["docker", "ps", "--all", "--quiet", "--filter", f"name=^/{record['container']}$"],
        )
        if not present.stdout.strip():
            return
    identity = result.stdout.decode().split()
    if result.returncode or len(identity) != 2 or identity[1] != record["owner"]:
        raise RuntimeError("owned database cleanup identity no longer matches")
    # Remove the inspected immutable ID; a later name replacement is untouched.
    run("cleanup", ["docker", "rm", "--force", "--volumes", identity[0]])


def setup():
    owner = str(uuid.uuid4())
    container = "engram-swarm-mission-" + owner
    image_name = os.environ.get("ENGRAM_DATABASE_TEST_IMAGE", "engram-db:m0-007-test")
    image = run("image", ["docker", "image", "inspect", image_name, "--format", "{{.Id}}"])
    image_id = image.stdout.decode().strip()
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    record = {"owner": owner, "container": container, "port": port, "image_id": image_id}
    try:
        run(
            "start",
            [
                "docker",
                "run",
                "--pull=never",
                "--detach",
                "--name",
                container,
                "--label",
                "org.engram.swarm-mission=" + owner,
                "--env",
                "POSTGRES_DB=engram",
                "--env",
                "POSTGRES_PASSWORD=postgres",
                "--publish",
                f"127.0.0.1:{port}:5432",
                image_id,
            ],
        )
        (EVIDENCE / "database.json").write_text(json.dumps(record, indent=2) + "\n")
        psql = [
            "docker",
            "exec",
            "--interactive",
            container,
            "psql",
            "--no-psqlrc",
            "--host",
            "127.0.0.1",
            "--username",
            "postgres",
            "--dbname",
            "engram",
            "--set",
            "ON_ERROR_STOP=1",
        ]
        for attempt in range(60):
            if (
                subprocess.run(psql + ["--command", "SELECT 1"], capture_output=True).returncode
                == 0
            ):
                break
            time.sleep(1)
        else:
            raise RuntimeError("owned PostgreSQL unavailable")
        run(
            "meta",
            psql,
            input_bytes=b"CREATE SCHEMA engram_meta; CREATE TABLE engram_meta.schema_migrations(version integer PRIMARY KEY,name text,checksum text,applied_at timestamptz DEFAULT clock_timestamp(),applied_by name DEFAULT session_user,server_version integer DEFAULT current_setting('server_version_num')::integer);",
        )
        for migration in sorted((ROOT / "db/migrations").glob("*.sql")):
            run(migration.stem, psql + ["--single-transaction"], input_bytes=migration.read_bytes())
        run(
            "login",
            psql,
            input_bytes=b"CREATE ROLE swarm_test LOGIN PASSWORD 'synthetic-swarm-only' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS; GRANT engram_app TO swarm_test;",
        )
        return record
    except BaseException:
        # setup owns partial creation until it returns the receipt to its caller.
        cleanup(record)
        raise


if __name__ == "__main__":
    setup()
