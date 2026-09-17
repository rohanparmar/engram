"""Restart only this fixture's verified, immutable owned PostgreSQL container."""

import asyncio
import json
import os
from pathlib import Path
import re
import time
from uuid import UUID


async def restart_owned_database():
    deadline = time.monotonic() + 30
    evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
    record = json.loads((evidence / "database.json").read_text())
    owner = str(UUID(record["owner"]))
    if record["container"] != "engram-swarm-mission-" + owner:
        raise ValueError("OWNED_DATABASE_NAME_MISMATCH")
    commands = []

    async def invoke(*command, check=True):
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("OWNED_DATABASE_RESTART_DEADLINE")
        started = time.monotonic()
        process = await asyncio.create_subprocess_exec(
            *command, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE
        )
        try:
            stdout, stderr = await asyncio.wait_for(process.communicate(), timeout=remaining)
        except BaseException:
            if process.returncode is None:
                process.kill()
                await process.wait()
            raise
        commands.append(
            {
                "argv": command,
                "exit_code": process.returncode,
                "elapsed_seconds": time.monotonic() - started,
                "stdout": stdout.decode(),
                "stderr": stderr.decode(),
            }
        )
        (evidence / "database-restart-commands.json").write_text(
            json.dumps(commands, indent=2) + "\n"
        )
        if check and process.returncode:
            raise RuntimeError("OWNED_DATABASE_RESTART_COMMAND_FAILED")
        return process.returncode, stdout.decode().strip()

    template = '{{.Id}} {{index .Config.Labels "org.engram.swarm-mission"}} {{.State.StartedAt}}'
    _, before = await invoke("docker", "inspect", "--format", template, record["container"])
    fields = before.split()
    if len(fields) != 3 or fields[1] != owner or not re.fullmatch(r"[0-9a-f]{64}", fields[0]):
        raise ValueError("OWNED_DATABASE_IDENTITY_MISMATCH")
    container_id = fields[0]
    # The immutable inspected ID prevents a replacement under the name being restarted.
    await invoke("docker", "restart", "--timeout", "1", container_id)
    for _ in range(60):
        code, _ = await invoke(
            "docker",
            "exec",
            container_id,
            "pg_isready",
            "-U",
            "postgres",
            "-d",
            "engram",
            check=False,
        )
        if code == 0:
            break
        await asyncio.sleep(0.5)
    else:
        raise RuntimeError("OWNED_DATABASE_RESTART_NOT_READY")
    _, after = await invoke("docker", "inspect", "--format", template, container_id)
    retained = after.split()
    if len(retained) != 3 or retained[:2] != fields[:2] or retained[2] == fields[2]:
        raise ValueError("OWNED_DATABASE_RESTART_NOT_OBSERVED")
    return {
        "container_id": container_id,
        "before_started_at": fields[2],
        "after_started_at": retained[2],
    }
