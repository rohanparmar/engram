#!/usr/bin/env python3
"""Owned, persistent localhost composition of the existing Engram runtimes."""

import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import signal
import socket
import subprocess
import sys
import tempfile
import time
import uuid

REPO = Path(__file__).resolve().parents[1]
PROFILE = "engram.persistent-local-demo/v1"
IMAGE = "engram-db:memory-demo-local"
MIGRATOR_IMAGE = "engram-db-migrator:memory-demo-local"
LABEL = "io.engram.persistent-profile"
DIAGNOSTIC_PATH = None
REDACT_VALUES = []


class ProfileError(Exception):
    """A bounded operator error whose reason is safe to display."""


def uuid7():
    value = (time.time_ns() // 1_000_000) << 80
    value |= 7 << 76 | secrets.randbits(12) << 64
    value |= 2 << 62 | secrets.randbits(62)
    return str(uuid.UUID(int=value))


def write_json(path, value):
    with path.open("x", encoding="utf-8") as handle:
        os.chmod(path, 0o600)
        json.dump(value, handle, indent=2, sort_keys=True)
        handle.write("\n")
        handle.flush()
        os.fsync(handle.fileno())


def initialize(state):
    state.mkdir(mode=0o700)
    (state / ".gitignore").write_text("*\n", encoding="utf-8")
    config = {
        "profile": PROFILE,
        "profile_id": str(uuid.uuid4()),
        "mode": "fixture-ci",
        "repo": str(REPO),
        "tenant_id": uuid7(),
        "site_id": uuid7(),
        "actor_id": uuid7(),
        "robot_id": uuid7(),
        "robot_boot_id": uuid7(),
        "purpose": "household",
        "admin_password": secrets.token_hex(32),
        "read_capability": secrets.token_hex(32),
        "ports": {"hub_http": 18081, "hub_grpc": 15051, "api": 18082, "ui": 18080},
    }
    write_json(state / "profile.json", config)
    (state / "evidence").mkdir(mode=0o700)
    return {
        "status": "INITIALIZED",
        "mode": config["mode"],
        "profile_id": config["profile_id"],
        "state_dir": str(state),
    }


def load_profile(state):
    if state.is_symlink() or not state.is_dir():
        raise ProfileError("PROFILE_NOT_INITIALIZED")
    if state.stat().st_mode & 0o077:
        raise ProfileError("PROFILE_DIRECTORY_NOT_PRIVATE")
    path = state / "profile.json"
    if path.is_symlink() or path.stat().st_mode & 0o077:
        raise ProfileError("PROFILE_FILE_NOT_PRIVATE")
    config = json.loads(path.read_text())
    if config["profile"] != PROFILE or config["repo"] != str(REPO):
        raise ProfileError("PROFILE_CHECKOUT_MISMATCH")
    if config["mode"] != "fixture-ci":
        raise ProfileError("LIVE_PREREQUISITES_NOT_QUALIFIED")
    if str(uuid.UUID(config["profile_id"])) != config["profile_id"]:
        raise ProfileError("INVALID_PROFILE_ID")
    for field in ("tenant_id", "site_id", "actor_id", "robot_id", "robot_boot_id"):
        if uuid.UUID(config[field]).version != 7:
            raise ProfileError("INVALID_SCOPE_ID")
    for field in ("admin_password", "read_capability"):
        if not re.fullmatch(r"[0-9a-f]{64}", config[field]):
            raise ProfileError("INVALID_LOCAL_CREDENTIAL")
    ports = config["ports"]
    if set(ports) != {"hub_http", "hub_grpc", "api", "ui"} or len(set(ports.values())) != 4:
        raise ProfileError("INVALID_PORTS")
    if any(type(port) is not int or not 1024 <= port <= 65535 for port in ports.values()):
        raise ProfileError("INVALID_PORTS")
    if config["purpose"] != "household":
        raise ProfileError("UNSUPPORTED_LOCAL_PURPOSE")
    if "source_policy" in config:
        policy = config["source_policy"]
        if (
            not isinstance(policy, dict)
            or set(policy) != {"path", "sha256"}
            or not isinstance(policy["path"], str)
            or not Path(policy["path"]).is_absolute()
            or len(policy["path"]) > 4096
            or any(char in policy["path"] for char in "\x00\r\n")
            or not isinstance(policy["sha256"], str)
            or not re.fullmatch(r"[0-9a-f]{64}", policy["sha256"])
        ):
            raise ProfileError("INVALID_SOURCE_POLICY_PIN")
    return config


def replace_json(path, value):
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as handle:
        json.dump(value, handle, sort_keys=True)
        handle.flush()
        os.fsync(handle.fileno())
        temporary = handle.name
    os.replace(temporary, path)


def run(command, **kwargs):
    result = subprocess.run(command, capture_output=True, text=True, **kwargs)
    if result.returncode:
        diagnostic = result.stderr
        for value in REDACT_VALUES:
            diagnostic = diagnostic.replace(value, "[REDACTED]")
        if DIAGNOSTIC_PATH is not None:
            with DIAGNOSTIC_PATH.open("a") as log:
                log.write(diagnostic + "\n")
        raise ProfileError("COMMAND_FAILED:" + Path(command[0]).name)
    return result.stdout.strip()


def docker_command():
    endpoint = os.environ.get("DOCKER_HOST")
    if not endpoint:
        context = run(["docker", "context", "show"])
        endpoint = run(
            ["docker", "context", "inspect", context, "--format", "{{.Endpoints.docker.Host}}"]
        )
    if not endpoint.startswith("unix:///") or "\n" in endpoint:
        raise ProfileError("NONLOCAL_DOCKER_DENIED")
    command = ["docker", "--host", endpoint]
    run([*command, "info", "--format", "{{.ServerVersion}}"])
    return command


def resource_names(config):
    name = "engram-memory-" + config["profile_id"]
    return name, name + "-data"


def inspect_owned(docker, kind, name, config):
    result = subprocess.run([*docker, kind, "inspect", name], capture_output=True, text=True)
    if result.returncode:
        # Distinguish absence from a failed daemon/query before any creation.
        names = run(
            [
                *docker,
                kind,
                "ls",
                "--format",
                "{{.Names}}" if kind == "container" else "{{.Name}}",
                *(["--all"] if kind == "container" else []),
            ]
        )
        if name in names.splitlines():
            raise ProfileError("RESOURCE_INSPECTION_FAILED")
        return None
    resource = json.loads(result.stdout)[0]
    labels = resource["Config"].get("Labels") if kind == "container" else resource.get("Labels")
    if (labels or {}).get(LABEL) != config["profile_id"]:
        raise ProfileError("RESOURCE_OWNERSHIP_MISMATCH")
    return resource


def database_up(state, config, docker):
    container, volume = resource_names(config)
    existing = inspect_owned(docker, "container", container, config)
    volume_info = inspect_owned(docker, "volume", volume, config)
    if existing is not None and volume_info is None:
        raise ProfileError("OWNED_VOLUME_MISSING")
    if existing is None:
        # Always build the canonical digest-pinned Dockerfile; a mutable tag is
        # never treated as evidence that the current source produced the image.
        run([*docker, "build", "--quiet", "--tag", IMAGE, str(REPO / "db/container")])
        if volume_info is None:
            run([*docker, "volume", "create", "--label", f"{LABEL}={config['profile_id']}", volume])
        common = run(
            ["git", "-C", str(REPO), "rev-parse", "--path-format=absolute", "--git-common-dir"]
        )
        env = {**os.environ, "POSTGRES_PASSWORD": config["admin_password"]}
        run(
            [
                *docker,
                "run",
                "--detach",
                "--name",
                container,
                "--label",
                f"{LABEL}={config['profile_id']}",
                "--env",
                "POSTGRES_DB=engram",
                "--env",
                "POSTGRES_PASSWORD",
                "--publish",
                "127.0.0.1::5432",
                "--mount",
                f"type=volume,src={volume},dst=/var/lib/postgresql",
                "--mount",
                f"type=bind,src={REPO},dst=/workspace,readonly",
                "--mount",
                f"type=bind,src={common},dst=/git-common,readonly",
                IMAGE,
            ],
            env=env,
        )
    else:
        mounts = existing["Mounts"]
        if not any(
            m.get("Name") == volume and m["Destination"] == "/var/lib/postgresql" for m in mounts
        ):
            raise ProfileError("DATABASE_MOUNT_MISMATCH")
        run([*docker, "start", container])
    deadline = time.monotonic() + 60
    while True:
        ready = subprocess.run(
            [
                *docker,
                "exec",
                container,
                "pg_isready",
                "--host",
                "127.0.0.1",
                "--username",
                "postgres",
                "--dbname",
                "engram",
            ],
            capture_output=True,
        )
        if ready.returncode == 0:
            break
        if time.monotonic() > deadline:
            raise ProfileError("DATABASE_START_TIMEOUT")
        time.sleep(0.2)
    database_operation(config, docker, "up")
    # This is local installation metadata only. No Events, Entities, Claims,
    # Beliefs, policy grants or simulated outcomes are seeded.
    sql = f"""
BEGIN;
INSERT INTO engram.tenants (tenant_id, display_name) VALUES ('{config["tenant_id"]}', 'Local persistent demo') ON CONFLICT DO NOTHING;
INSERT INTO engram.sites (tenant_id, site_id, display_name, purpose_scope) VALUES ('{config["tenant_id"]}', '{config["site_id"]}', 'Local demo site', ARRAY['household']) ON CONFLICT DO NOTHING;
INSERT INTO engram.actors (tenant_id, site_id, actor_id, actor_type, purpose_scope) VALUES
('{config["tenant_id"]}', '{config["site_id"]}', '{config["actor_id"]}', 'SERVICE', ARRAY['household']),
('{config["tenant_id"]}', '{config["site_id"]}', '{config["robot_id"]}', 'ROBOT', ARRAY['household']) ON CONFLICT DO NOTHING;
COMMIT;
"""
    run(
        [
            *docker,
            "exec",
            "--interactive",
            container,
            "psql",
            "--no-psqlrc",
            "--username",
            "postgres",
            "--dbname",
            "engram",
            "--set",
            "ON_ERROR_STOP=1",
            "--file",
            "-",
        ],
        input=sql,
    )
    binding = run([*docker, "port", container, "5432/tcp"])
    if not re.fullmatch(r"127\.0\.0\.1:[0-9]+", binding):
        raise ProfileError("DATABASE_NOT_LOOPBACK")
    database_health(config, docker)
    return "postgresql://postgres:" + config["admin_password"] + "@" + binding + "/engram"


def database_operation(config, docker, operation):
    container, _ = resource_names(config)
    common = Path(
        run(["git", "-C", str(REPO), "rev-parse", "--path-format=absolute", "--git-common-dir"])
    )
    git_dir = Path(run(["git", "-C", str(REPO), "rev-parse", "--absolute-git-dir"]))
    container_git_dir = str(Path("/git-common") / git_dir.relative_to(common))
    env = {
        **os.environ,
        "ENGRAM_DATABASE_URL": "postgresql://postgres@127.0.0.1:5432/engram",
        "PGPASSWORD": config["admin_password"],
    }
    run(
        [
            *docker,
            "build",
            "--quiet",
            "--tag",
            MIGRATOR_IMAGE,
            "--file",
            str(REPO / "deploy/compose/migrator/Dockerfile"),
            str(REPO),
        ]
    )
    run(
        [
            *docker,
            "run",
            "--rm",
            "--network",
            f"container:{container}",
            "--workdir",
            "/workspace",
            "--env",
            "ENGRAM_DATABASE_URL",
            "--env",
            "PGPASSWORD",
            "--env",
            "GIT_CONFIG_COUNT=1",
            "--env",
            "GIT_CONFIG_KEY_0=safe.directory",
            "--env",
            "GIT_CONFIG_VALUE_0=/workspace",
            "--env",
            "GIT_COMMON_DIR=/git-common",
            "--env",
            f"GIT_DIR={container_git_dir}",
            "--env",
            "GIT_WORK_TREE=/workspace",
            "--mount",
            f"type=bind,src={REPO},dst=/workspace,readonly",
            "--mount",
            f"type=bind,src={common},dst=/git-common,readonly",
            "--tmpfs",
            "/var/lib/postgresql:size=65536",
            "--entrypoint",
            "bash",
            MIGRATOR_IMAGE,
            "scripts/db.sh",
            operation,
        ],
        env=env,
    )


def database_health(config, docker):
    container, _ = resource_names(config)
    resource = inspect_owned(docker, "container", container, config)
    if resource is None or not resource["State"]["Running"]:
        raise ProfileError("DATABASE_NOT_RUNNING")
    database_operation(config, docker, "health")


def require_supervisor(state):
    with (state / "runtime.lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return
    raise ProfileError("SUPERVISOR_LOST_RECONCILIATION_REQUIRED")


def service_environment(config, database_url):
    # Ambient test/demo settings must not redirect the owned runtime or widen
    # its scope. No executable or program path comes from profile input.
    env = {
        key: value
        for key, value in os.environ.items()
        if not key.startswith("ENGRAM_") and key != "DATABASE_URL"
    }
    env.update(
        {
            "ENGRAM_DATABASE_URL": database_url,
            "ENGRAM_TENANT_ID": config["tenant_id"],
            "ENGRAM_SITE_ID": config["site_id"],
            "ENGRAM_ACTOR_ID": config["actor_id"],
            "ENGRAM_PURPOSE": config["purpose"],
            "ENGRAM_LOCAL_MEMORY_CAPABILITY": config["read_capability"],
            "ENGRAM_MEMORY_PRINCIPAL_ID": config["actor_id"],
            "ENGRAM_MEMORY_ON_BEHALF_OF_ID": config["actor_id"],
            "ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES": "PERSONAL",
            "ENGRAM_HUB_LOCAL_DATABASE_URL": database_url,
            "ENGRAM_HUB_LOCAL_HTTP_BIND": f"127.0.0.1:{config['ports']['hub_http']}",
            "ENGRAM_HUB_LOCAL_GRPC_BIND": f"127.0.0.1:{config['ports']['hub_grpc']}",
            "ENGRAM_HUB_LOCAL_TENANT_ID": config["tenant_id"],
            "ENGRAM_HUB_LOCAL_SITE_ID": config["site_id"],
            "ENGRAM_HUB_LOCAL_PRINCIPAL_ID": config["actor_id"],
            "ENGRAM_HUB_LOCAL_ROBOT_ID": config["robot_id"],
            "ENGRAM_HUB_LOCAL_ROBOT_BOOT_ID": config["robot_boot_id"],
            "ENGRAM_HUB_LOCAL_PURPOSE": config["purpose"],
        }
    )
    if "source_policy" in config:
        env["ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE"] = config["source_policy"]["path"]
        env["ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256"] = config["source_policy"]["sha256"]
    return env


def read_status(state):
    path = state / "runtime.json"
    return json.loads(path.read_text()) if path.exists() else {"status": "STOPPED"}


def reachable(port):
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=0.3):
            return True
    except OSError:
        return False


def serve(state, config):
    children = []
    logs = []
    stopping = False

    def request_stop(_signum, _frame):
        nonlocal stopping
        stopping = True

    signal.signal(signal.SIGTERM, request_stop)
    signal.signal(signal.SIGINT, request_stop)
    with (state / "runtime.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        receipt = read_status(state)
        try:
            database_url = os.environ["ENGRAM_PERSISTENT_DATABASE_URL"]
            env = service_environment(config, database_url)
            binaries = REPO / "target/debug"
            commands = [
                [str(binaries / "engram-hub-local")],
                [
                    str(binaries / "engram-http"),
                    "--listen",
                    f"127.0.0.1:{config['ports']['api']}",
                    "--database",
                    str(state / "ledger.sqlite"),
                ],
                [
                    sys.executable,
                    "-m",
                    "http.server",
                    str(config["ports"]["ui"]),
                    "--bind",
                    "127.0.0.1",
                    "--directory",
                    str(REPO / "ui/inspector"),
                ],
            ]
            for name, command in zip(("hub", "api", "inspector"), commands, strict=True):
                log = (state / f"{name}.log").open("ab")
                logs.append(log)
                children.append(
                    subprocess.Popen(
                        command, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log
                    )
                )
            deadline = time.monotonic() + 30
            while not all(reachable(port) for port in config["ports"].values()):
                if any(child.poll() is not None for child in children):
                    raise ProfileError("SERVICE_EXITED_DURING_START")
                if time.monotonic() > deadline or stopping:
                    raise ProfileError("SERVICE_START_TIMEOUT")
                time.sleep(0.1)
            receipt["status"] = "RUNNING"
            replace_json(state / "runtime.json", receipt)
            while not stopping:
                stop_path = state / "stop.json"
                if (
                    stop_path.exists()
                    and json.loads(stop_path.read_text()).get("run_id") == receipt["run_id"]
                ):
                    break
                if any(child.poll() is not None for child in children):
                    raise ProfileError("SERVICE_EXITED")
                time.sleep(0.2)
            receipt["status"] = "STOPPED"
        except (OSError, KeyError, ValueError, ProfileError) as error:
            receipt.update(
                status="FAILED",
                reason=str(error) if isinstance(error, ProfileError) else type(error).__name__,
            )
        finally:
            for child in children:
                if child.poll() is None:
                    child.terminate()
            for child in children:
                try:
                    child.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
            for log in logs:
                log.close()
            replace_json(state / "runtime.json", receipt)
    return receipt


def up(state, config, docker):
    current = read_status(state)
    if current["status"] in {"RUNNING", "STARTING"}:
        require_supervisor(state)
        database_health(config, docker)
        if current["status"] == "RUNNING" and all(reachable(p) for p in config["ports"].values()):
            return current
        raise ProfileError("PREVIOUS_RUNTIME_REQUIRES_RECONCILIATION")
    for port in config["ports"].values():
        with socket.socket() as listener:
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            listener.bind(("127.0.0.1", port))
    run(
        [
            str(REPO / "scripts/mise.sh"),
            "exec",
            "--",
            "cargo",
            "build",
            "--locked",
            "--target-dir",
            str(REPO / "target"),
            "-p",
            "engram-hub",
            "--bin",
            "engram-hub-local",
            "-p",
            "engram-inspector-api",
            "--bin",
            "engram-http",
        ],
        cwd=REPO,
    )
    database_url = database_up(state, config, docker)
    _, volume = resource_names(config)
    receipt = {
        "profile": PROFILE,
        "profile_id": config["profile_id"],
        "mode": config["mode"],
        "run_id": str(uuid.uuid4()),
        "status": "STARTING",
        "source_events_seeded": 0,
        "source_policy_sha256": config.get("source_policy", {}).get("sha256"),
        "database_volume": volume,
        "ports": config["ports"],
        "repo_sha": run(["git", "-C", str(REPO), "rev-parse", "HEAD"]),
        "repo_dirty": bool(run(["git", "-C", str(REPO), "status", "--porcelain"])),
        "migration_manifest_sha256": hashlib.sha256(
            (REPO / "db/migrations/manifest.sha256").read_bytes()
        ).hexdigest(),
        "limitations": [
            "LOCAL_DEVELOPMENT_ONLY",
            "HOMEWALK_INGRESS_NOT_CONFIGURED",
            "NO_MODEL_OR_ROBOT_QUALIFICATION",
        ],
    }
    replace_json(state / "runtime.json", receipt)
    with (state / "supervisor.log").open("ab") as log:
        child = subprocess.Popen(
            [sys.executable, str(Path(__file__).resolve()), "--state-dir", str(state), "_serve"],
            env={**os.environ, "ENGRAM_PERSISTENT_DATABASE_URL": database_url},
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=log,
            start_new_session=True,
        )
    deadline = time.monotonic() + 35
    while True:
        receipt = read_status(state)
        if receipt["status"] == "RUNNING":
            return receipt
        if receipt["status"] == "FAILED" or child.poll() is not None:
            raise ProfileError(receipt.get("reason", "SUPERVISOR_EXITED"))
        if time.monotonic() > deadline:
            raise ProfileError("SUPERVISOR_START_TIMEOUT")
        time.sleep(0.1)


def down(state, config, docker):
    current = read_status(state)
    if current["status"] in {"RUNNING", "STARTING"}:
        require_supervisor(state)
        replace_json(state / "stop.json", {"run_id": current["run_id"]})
        deadline = time.monotonic() + 40
        while read_status(state)["status"] not in {"STOPPED", "FAILED"}:
            if time.monotonic() > deadline:
                raise ProfileError("STOP_TIMEOUT_REQUIRES_RECONCILIATION")
            time.sleep(0.1)
    container, _ = resource_names(config)
    if inspect_owned(docker, "container", container, config) is not None:
        run([*docker, "stop", container])
    return {**read_status(state), "status": "STOPPED", "state_retained": True}


def main():
    global DIAGNOSTIC_PATH, REDACT_VALUES
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir", type=Path, default=REPO / ".engram-demo")
    parser.add_argument(
        "--mode",
        default="fixture-ci",
        choices=["fixture-ci", "captured-replay", "captured-live-model-sim", "physical-robot"],
    )
    parser.add_argument("--confirm-profile-id")
    parser.add_argument(
        "command", choices=["init", "up", "down", "restart", "status", "reset", "_serve"]
    )
    args = parser.parse_args()
    try:
        if args.mode != "fixture-ci":
            raise ProfileError("LIVE_PREREQUISITES_NOT_QUALIFIED")
        state = args.state_dir.absolute()
        if args.command == "init":
            receipt = initialize(state)
        else:
            config = load_profile(state)
            DIAGNOSTIC_PATH = state / "operations.log"
            REDACT_VALUES = [config[key] for key in ("admin_password", "read_capability")]
            if args.command == "_serve":
                serve(state, config)
                return 0
            with (state / "command.lock").open("a") as lock:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                if args.command == "status":
                    receipt = read_status(state)
                    if receipt["status"] == "RUNNING":
                        require_supervisor(state)
                        database_health(config, docker_command())
                    if receipt["status"] == "RUNNING" and not all(
                        reachable(p) for p in config["ports"].values()
                    ):
                        receipt = {**receipt, "status": "FAILED", "reason": "SERVICE_UNREACHABLE"}
                else:
                    if args.command == "reset" and args.confirm_profile_id != config["profile_id"]:
                        raise ProfileError("RESET_REQUIRES_EXACT_PROFILE_ID")
                    docker = docker_command()
                    if args.command in {"down", "restart", "reset"}:
                        receipt = down(state, config, docker)
                    if args.command in {"up", "restart"}:
                        receipt = up(state, config, docker)
                    if args.command == "reset":
                        archive = state.with_name(state.name + ".retired-" + config["profile_id"])
                        if archive.exists():
                            raise ProfileError("RESET_ARCHIVE_EXISTS")
                        state.rename(archive)
                        receipt = {
                            **initialize(state),
                            "retained_archive": str(archive),
                            "previous_database_volume": resource_names(config)[1],
                        }
    except (OSError, ValueError, KeyError, ProfileError, subprocess.SubprocessError) as error:
        reason = str(error) if isinstance(error, ProfileError) else type(error).__name__
        print(json.dumps({"status": "BLOCKED", "reason": reason}), file=sys.stderr)
        return 1
    print(json.dumps(receipt, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
