"""Restart only the inspected fixture-owned database and retain its volume identity."""

import json
import subprocess
import time


def restart_owned_database(evidence):
    record = json.loads((evidence / "database.json").read_text())
    commands = []

    def run(*arguments):
        started = time.monotonic()
        result = subprocess.run(arguments, capture_output=True, text=True, timeout=20)
        commands.append(
            {
                "argv": list(arguments),
                "exit_code": result.returncode,
                "elapsed_seconds": time.monotonic() - started,
                "stdout": result.stdout,
                "stderr": result.stderr,
            }
        )
        (evidence / "database-restart.json").write_text(
            json.dumps({"commands": commands}, indent=2) + "\n"
        )
        result.check_returncode()
        return result.stdout.strip()

    def identity(container):
        return run(
            "docker",
            "inspect",
            "--format",
            '{{.Id}} {{index .Config.Labels "org.engram.swarm-mission"}} '
            "{{.Image}} {{range .Mounts}}{{.Type}}:{{.Name}}:{{.Destination}}|{{end}}",
            container,
        )

    before = identity(record["container"])
    fields = before.split()
    if len(fields) != 4 or fields[1:3] != [record["owner"], record["image_id"]]:
        raise RuntimeError("owned database identity or durable volume unavailable")
    immutable_id = fields[0]
    # The name may be replaced later; mutation targets only the inspected ID.
    run("docker", "restart", "--time", "5", immutable_id)
    if identity(immutable_id) != before:
        raise RuntimeError("database restart changed original identity or volume")
    for _ in range(40):
        try:
            run(
                "docker",
                "exec",
                immutable_id,
                "pg_isready",
                "--host",
                "127.0.0.1",
                "--username",
                "postgres",
                "--dbname",
                "engram",
                "--timeout",
                "1",
            )
            return
        except subprocess.CalledProcessError:
            time.sleep(0.25)
    raise RuntimeError("restarted owned database did not become ready")
