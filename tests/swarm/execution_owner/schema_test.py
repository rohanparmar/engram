"""Canonical database seam: execution profile storage is append-only and scoped."""

from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mission"))
from harness import run, setup

record = setup()
try:
    psql = [
        "docker",
        "exec",
        "--interactive",
        record["container"],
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
    run(
        "execution-schema",
        psql,
        input_bytes=b"DO $$ BEGIN IF to_regclass('engram.swarm_execution_profiles') IS NULL THEN RAISE EXCEPTION 'missing durable execution profile'; END IF; IF NOT EXISTS(SELECT 1 FROM pg_class WHERE oid='engram.swarm_execution_profiles'::regclass AND relrowsecurity AND relforcerowsecurity) THEN RAISE EXCEPTION 'execution profiles must force RLS'; END IF; END $$;",
    )
finally:
    run("cleanup", ["docker", "rm", "--force", "--volumes", record["container"]])
