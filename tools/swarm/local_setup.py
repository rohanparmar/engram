"""Explicit offline persistent database setup and foreground swarm startup."""

from __future__ import annotations

import asyncio
import contextlib
import fcntl
import hashlib
import signal
import stat
import subprocess
import json
import os
from pathlib import Path
import re
import secrets
import socket
import sys
import uuid

from tools.swarm import import_assets as assets
from tools.swarm.launch import LaunchError, encoded, launch_config, private_document, retain

ROOT = Path(__file__).resolve().parents[2]


async def command(workspace, label, arguments, *, data=None, environment=None, timeout=60):
    """Bound owned setup children; diagnostic files remain in the private workspace."""
    child = await asyncio.create_subprocess_exec(
        *arguments,
        cwd=ROOT,
        env=environment,
        stdin=asyncio.subprocess.PIPE if data is not None else asyncio.subprocess.DEVNULL,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE,
        start_new_session=True,
    )

    async def read(stream):
        try:
            await stream.readexactly(4_194_305)
        except asyncio.IncompleteReadError as result:
            return result.partial
        raise LaunchError("SETUP_OUTPUT_LIMIT")

    async def collect(*operations):
        pending = [asyncio.create_task(operation) for operation in operations]
        try:
            return await asyncio.gather(*pending)
        finally:
            for task in pending:
                task.cancel()
            await asyncio.gather(*pending, return_exceptions=True)

    async def discard(stream):
        while await stream.read(65_536):
            pass

    async def exchange():
        if data is not None:
            child.stdin.write(data)
            await child.stdin.drain()
            child.stdin.close()
        output, error, code = await collect(read(child.stdout), read(child.stderr), child.wait())
        attempt = label + "-" + uuid.uuid4().hex
        retain(workspace, attempt + ".stdout", output)
        retain(workspace, attempt + ".stderr", error)
        if code:
            raise LaunchError("SETUP_" + label.upper().replace("-", "_") + "_FAILED")
        return output

    try:
        return await asyncio.wait_for(exchange(), timeout)
    except (OSError, asyncio.TimeoutError):
        raise LaunchError("SETUP_PROCESS_UNAVAILABLE") from None
    finally:
        # The leader may already have exited while descendants retain pipes.
        # This command alone created the session/group; never signal our group.
        with contextlib.suppress(ProcessLookupError):
            os.killpg(child.pid, signal.SIGKILL)
        try:
            await asyncio.wait_for(
                collect(discard(child.stdout), discard(child.stderr), child.wait()), 2
            )
        except asyncio.TimeoutError:
            raise LaunchError("SETUP_PROCESS_CLEANUP_UNCONFIRMED") from None


def configuration(path):
    config = private_document(path)
    required = {
        "schema_version",
        "workspace",
        "mode",
        "allow_dependency_download",
        "database_image",
        "binary",
        "scene_package",
        "ui_root",
        "browser_cli",
    }
    optional = {"codex_binary", "budget_path", "approval_path"}
    if (
        not isinstance(config, dict)
        or set(config) - required - optional - {"native_variant"}
        or not required <= config.keys()
    ):
        raise LaunchError("INVALID_SETUP_CONFIGURATION")
    if (
        config["schema_version"] != "engram.swarm-demo/local-setup.v1"
        or type(config["mode"]) is not str
        or config["mode"] not in {"LIVE", "DETERMINISTIC"}
        or config["allow_dependency_download"] is not False
    ):
        raise LaunchError("EXPLICIT_OFFLINE_SETUP_REQUIRED")
    if type(config["database_image"]) is not str or not re.fullmatch(
        r"sha256:[0-9a-f]{64}", config["database_image"]
    ):
        raise LaunchError("PINNED_DATABASE_IMAGE_REQUIRED")
    for key in {"workspace", "binary", "scene_package", "ui_root", "browser_cli"} | (
        optional & config.keys()
    ):
        if type(config[key]) is not str:
            raise LaunchError("INVALID_SETUP_PATH")
        value = Path(config[key])
        if not value.is_absolute() or value.resolve() != value:
            raise LaunchError("ABSOLUTE_SETUP_PATH_REQUIRED")
    if len(os.fsencode(Path(config["workspace"]) / "run/native/gateway.sock")) > 103:
        raise LaunchError("NATIVE_SOCKET_PATH_TOO_LONG")
    if type(config.get("native_variant", "g1")) is not str or config.get(
        "native_variant", "g1"
    ) not in {"g1", "construction-v1"}:
        raise LaunchError("UNSUPPORTED_NATIVE_VARIANT")
    if config["mode"] == "LIVE" and not optional <= config.keys():
        raise LaunchError("LIVE_CONFIGURATION_REQUIRED")
    return config


def installed_inputs(config):
    files = {"binary": Path(config["binary"]), "browser_cli": Path(config["browser_cli"])}
    ui = Path(config["ui_root"])
    files["ui/index.html"] = ui / "index.html"
    entries = sorted((ui / "assets").iterdir())
    if not 1 <= len(entries) <= 64:
        raise LaunchError("BUILT_VIEWER_REQUIRED")
    files.update({"ui/assets/" + path.name: path for path in entries})
    pins = {}
    for name, path in files.items():
        with (
            assets.directory(path.parent) as parent,
            assets.local_file(parent, path.name) as source,
        ):
            info = os.fstat(source.fileno())
            maximum = 1024 * 1024 * 1024 if name == "binary" else 8 * 1024 * 1024
            if not 0 < info.st_size <= maximum:
                raise LaunchError("INSTALLED_INPUT_LIMIT")
            digest = hashlib.sha256()
            count = 0
            while block := source.read(1024 * 1024):
                count += len(block)
                if count > maximum:
                    raise LaunchError("INSTALLED_INPUT_LIMIT")
                digest.update(block)
            if count != info.st_size:
                raise LaunchError("INSTALLED_INPUT_CHANGED")
            pins[name] = {"bytes": count, "sha256": digest.hexdigest()}
    return pins


def create_settings(workspace):
    path = workspace / "database-settings.private.json"
    if path.exists():
        return private_document(path)
    owner = uuid.uuid4().hex
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    settings = {
        "owner": owner,
        "container": "engram-swarm-" + owner,
        "volume": "engram-swarm-" + owner + "-data",
        "port": port,
        "admin_password": secrets.token_hex(32),
        "app_password": secrets.token_hex(32),
        "consent_password": secrets.token_hex(32),
    }
    retain(workspace, path.name, encoded(settings))
    return settings


async def inspect_owner(workspace, receipt):
    output = await command(
        workspace,
        "owner-check",
        [
            "docker",
            "inspect",
            "--format",
            '{{.Id}} {{index .Config.Labels "org.engram.swarm-runtime"}} {{.State.Status}} {{.Image}}',
            receipt["container_id"],
        ],
    )
    fields = output.decode().strip().split()
    if (
        len(fields) != 4
        or fields[0] != receipt["container_id"]
        or fields[1] != receipt["owner"]
        or fields[3] != receipt["image"]
    ):
        raise LaunchError("DATABASE_OWNER_MISMATCH")
    return fields[2]


async def database(workspace, config, settings):
    path = workspace / "database-owner.json"
    if path.exists():
        receipt = private_document(path)
    else:
        # Names derive from retained random identity. Inspect before retrying a
        # possibly successful create whose response was lost.
        existing = await command(
            workspace,
            "presence",
            [
                "docker",
                "ps",
                "--all",
                "--quiet",
                "--no-trunc",
                "--filter",
                f"name=^/{settings['container']}$",
            ],
        )
        if existing.strip():
            cid = existing.decode().strip()
        else:
            await command(
                workspace,
                "volume",
                [
                    "docker",
                    "volume",
                    "create",
                    "--label",
                    "org.engram.swarm-runtime=" + settings["owner"],
                    settings["volume"],
                ],
            )
            label = await command(
                workspace,
                "volume-owner",
                [
                    "docker",
                    "volume",
                    "inspect",
                    "--format",
                    '{{index .Labels "org.engram.swarm-runtime"}}',
                    settings["volume"],
                ],
            )
            if label.decode().strip() != settings["owner"]:
                raise LaunchError("DATABASE_VOLUME_OWNER_MISMATCH")
            cid = (
                (
                    await command(
                        workspace,
                        "create",
                        [
                            "docker",
                            "create",
                            "--pull=never",
                            "--name",
                            settings["container"],
                            "--label",
                            "org.engram.swarm-runtime=" + settings["owner"],
                            "--env",
                            "POSTGRES_PASSWORD",
                            "--env",
                            "POSTGRES_DB=engram",
                            "--publish",
                            f"127.0.0.1:{settings['port']}:5432",
                            "--mount",
                            f"type=volume,source={settings['volume']},target=/var/lib/postgresql",
                            "--mount",
                            f"type=bind,source={ROOT / 'db'},target={ROOT / 'db'},readonly",
                            config["database_image"],
                        ],
                        environment={**os.environ, "POSTGRES_PASSWORD": settings["admin_password"]},
                    )
                )
                .decode()
                .strip()
            )
        receipt = {
            "container_id": cid,
            "container": settings["container"],
            "volume": settings["volume"],
            "owner": settings["owner"],
            "image": config["database_image"],
        }
        await inspect_owner(workspace, receipt)
        retain(workspace, path.name, encoded(receipt))
    if await inspect_owner(workspace, receipt) != "running":
        await command(workspace, "start", ["docker", "start", receipt["container_id"]])
    for _ in range(60):
        try:
            await command(
                workspace,
                "ready",
                [
                    "docker",
                    "exec",
                    receipt["container_id"],
                    "pg_isready",
                    "-h",
                    "127.0.0.1",
                    "-U",
                    "postgres",
                    "-d",
                    "engram",
                ],
                timeout=5,
            )
            break
        except LaunchError:
            if await inspect_owner(workspace, receipt) != "running":
                raise LaunchError("DATABASE_STOPPED") from None
            await asyncio.sleep(0.25)
    else:
        raise LaunchError("DATABASE_UNAVAILABLE")
    return receipt


async def migrate(workspace, receipt, operation):
    # Use the canonical migration/health scripts. The wrapper transports their
    # exact SQL to psql in our owned container; no test harness or new SQL runner.
    wrapper = workspace / "psql-wrapper.py"
    body = """from pathlib import Path
import json,os,subprocess,sys
root=Path(__file__).parent
settings=json.loads((root/'database-settings.private.json').read_text())
receipt=json.loads((root/'database-owner.json').read_text())
a=sys.argv[1:]
i=a.index('--file') if '--file' in a else -1
data=Path(a[i+1]).read_bytes() if i>=0 else None
if i>=0:a[i+1]='-'
env={**os.environ,'PGPASSWORD':settings['admin_password'],
     'PGOPTIONS':'-c statement_timeout=45s -c lock_timeout=5s -c idle_in_transaction_session_timeout=45s'}
sys.exit(subprocess.run(['docker','exec','--interactive','--env','PGPASSWORD','--env','PGOPTIONS',receipt['container_id'],'psql',*a],input=data,env=env).returncode)
"""
    retain(workspace, wrapper.name, body.encode())
    executable = workspace / "psql-wrapper"
    # The interpreter path and wrapper are trusted local files, not model input.
    import shlex

    script = (
        "#!/bin/sh\nexec "
        + shlex.quote(sys.executable)
        + " "
        + shlex.quote(str(wrapper))
        + ' "$@"\n'
    )
    if not executable.exists():
        descriptor = os.open(executable, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o700)
        with os.fdopen(descriptor, "w") as stream:
            stream.write(script)
    else:
        try:
            with (
                assets.directory(workspace) as parent,
                assets.local_file(parent, executable.name) as source,
            ):
                info = os.fstat(source.fileno())
                if (
                    info.st_uid != os.getuid()
                    or info.st_nlink != 1
                    or stat.S_IMODE(info.st_mode) != 0o700
                    or source.read(len(script.encode()) + 1) != script.encode()
                ):
                    raise LaunchError("PSQL_WRAPPER_CONFLICT")
        except (OSError, assets.ImportFailure):
            raise LaunchError("PSQL_WRAPPER_CONFLICT") from None
    await inspect_owner(workspace, receipt)
    await command(
        workspace,
        "db-" + operation,
        [str(ROOT / "scripts/mise.sh"), "exec", "--", str(ROOT / "scripts/db.sh"), operation],
        environment={
            **os.environ,
            "ENGRAM_DATABASE_URL": "postgresql://postgres@127.0.0.1:5432/engram",
            "ENGRAM_PSQL_BIN": str(executable),
            "ENGRAM_MISE_NO_DOWNLOAD": "1",
        },
    )


@contextlib.contextmanager
def launcher_lock(workspace):
    descriptor = os.open(workspace / "launcher.lock", os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    try:
        info = os.fstat(descriptor)
        if info.st_uid != os.getuid() or stat.S_IMODE(info.st_mode) != 0o600 or info.st_nlink != 1:
            raise LaunchError("PRIVATE_LAUNCH_LOCK_REQUIRED")
        try:
            fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            yield False
        else:
            yield True
    finally:
        os.close(descriptor)


def process_identity(pid):
    result = subprocess.run(
        ["ps", "-p", str(pid), "-o", "uid=,lstart=,command="], capture_output=True, timeout=5
    )
    return result.stdout.decode().strip() if result.returncode == 0 else None


def active_launcher(workspace):
    with launcher_lock(workspace) as available:
        if available:
            return None
        owner = private_document(workspace / "launcher-owner.json")
        if (
            type(owner.get("pid")) is not int
            or owner["pid"] <= 1
            or not owner.get("identity")
            or process_identity(owner["pid"]) != owner["identity"]
        ):
            raise LaunchError("LAUNCHER_IDENTITY_UNAVAILABLE")
        return owner


async def execute(operation, config_path):
    config = configuration(config_path)
    workspace = Path(config["workspace"])
    if operation == "doctor":
        missing = [
            key
            for key in ("binary", "scene_package", "ui_root", "browser_cli")
            if not Path(config[key]).exists()
        ]
        return {
            "status": "DEPENDENCY_MISSING" if missing else "LOCAL_INPUTS_PRESENT",
            "missing": missing,
            "live_preflight": "NOT_RUN",
        }
    with assets.directory(workspace, create=operation == "setup"):
        pass
    retain(workspace, "setup-request.private.json", encoded(config))
    if operation in {"status", "down"}:
        receipt = private_document(workspace / "database-owner.json")
        state = await inspect_owner(workspace, receipt)
        launcher = active_launcher(workspace)
        if operation == "down":
            if launcher is not None:
                os.kill(launcher["pid"], signal.SIGINT)
                for _ in range(150):
                    if active_launcher(workspace) is None:
                        break
                    await asyncio.sleep(0.1)
                else:
                    raise LaunchError("LAUNCHER_STOP_UNCONFIRMED")
            if state == "running":
                await command(
                    workspace, "stop", ["docker", "stop", "--time", "10", receipt["container_id"]]
                )
            state = await inspect_owner(workspace, receipt)
            if state not in {"exited", "created"}:
                raise LaunchError("DATABASE_STOP_UNCONFIRMED")
        return {
            "status": "STOPPED_PRESERVED" if operation == "down" else "DATABASE_STATUS",
            "database": state,
            "launcher": "running" if launcher and operation != "down" else "stopped",
            "mission_completion": "UNVERIFIED",
        }
    if operation in {"setup", "up"}:
        retain(workspace, "installed-inputs.json", encoded(installed_inputs(config)))
    if operation == "up":
        # Foreground ownership: Ctrl-C cancels the owned launch children. State
        # and database survive. Fresh-start restrictions remain explicit.
        with launcher_lock(workspace) as available:
            if not available:
                raise LaunchError("LAUNCHER_ALREADY_RUNNING")
            owner = {"pid": os.getpid(), "identity": process_identity(os.getpid())}
            name = "launcher-owner-" + uuid.uuid4().hex + ".json"
            retain(workspace, name, encoded(owner))
            os.replace(workspace / name, workspace / "launcher-owner.json")
            settings = private_document(workspace / "database-settings.private.json")
            receipt = await database(workspace, config, settings)
            await migrate(workspace, receipt, "health")
            await launch_config(workspace / "launch.private.json", live=config["mode"] == "LIVE")
        return {"status": "LAUNCH_STOPPED", "mission_completion": "UNVERIFIED"}
    if operation != "setup":
        raise LaunchError("UNKNOWN_SETUP_OPERATION")
    image = await command(
        workspace,
        "image-preflight",
        ["docker", "image", "inspect", config["database_image"], "--format", "{{.Id}}"],
    )
    if image.decode().strip() != config["database_image"]:
        raise LaunchError("PINNED_DATABASE_IMAGE_MISMATCH")
    settings = create_settings(workspace)
    receipt = await database(workspace, config, settings)
    await migrate(workspace, receipt, "up")
    port = settings["port"]
    request = {
        "schema_version": "engram.swarm-demo/local-database.v1",
        "setup_url": f"postgresql://postgres:{settings['admin_password']}@127.0.0.1:{port}/engram",
        "database_url": f"postgresql://swa_{settings['owner']}:{settings['app_password']}@127.0.0.1:{port}/engram",
        "reserved_consent_url": f"postgresql://swc_{settings['owner']}:{settings['consent_password']}@127.0.0.1:{port}/engram",
    }
    retain(workspace, "database-provision.private.json", encoded(request))
    provisioned = await command(
        workspace,
        "provision",
        [config["binary"], "db-provision"],
        data=encoded(request),
        timeout=40,
    )
    retain(workspace, "database-provision.receipt.json", provisioned)
    await migrate(workspace, receipt, "health")
    imported_config = {
        "workspace": str(workspace / "asset-cache"),
        "scene_root": str(Path(config["scene_package"]).parent),
        "allow_dependency_download": False,
        "max_asset_bytes": 128 * 1024 * 1024,
        "max_total_asset_bytes": 256 * 1024 * 1024,
        "max_scene_extent_m": 100,
    }
    retain(workspace, "asset-import.private.json", encoded(imported_config))
    imported = assets.import_assets(
        Path(config["scene_package"]), workspace / "asset-import.private.json"
    )
    with assets.directory(workspace / "run", create=True):
        pass
    launch = {key: config[key] for key in ("binary", "ui_root", "browser_cli")}
    launch.update(
        workspace=str(workspace / "run"),
        scene_root=imported["asset_root"],
        setup_url=request["setup_url"],
        database_url=request["database_url"],
    )
    launch.update(
        {
            key: config[key]
            for key in ("codex_binary", "budget_path", "approval_path", "native_variant")
            if key in config
        }
    )
    retain(workspace, "launch.private.json", encoded(launch))
    return {
        "status": "SETUP_READY",
        "launch_config": str(workspace / "launch.private.json"),
        "policy_activated": False,
        "model_calls": 0,
    }


def main():
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("setup", "doctor", "status", "up", "down"))
    parser.add_argument("--config", type=Path, required=True)
    args = parser.parse_args()
    try:
        print(json.dumps(asyncio.run(execute(args.operation, args.config))))
    except KeyboardInterrupt:
        print(json.dumps({"status": "LAUNCH_STOPPED_DATABASE_PRESERVED"}))
    except (LaunchError, assets.ImportFailure, OSError, ValueError) as error:
        print(
            json.dumps(
                {
                    "status": str(error) if isinstance(error, LaunchError) else "SETUP_REFUSED",
                    "diagnostic": "Inspect owned private setup receipts.",
                    "failure_type": type(error).__name__,
                }
            ),
            file=sys.stderr,
        )
        raise SystemExit(1) from None


if __name__ == "__main__":
    main()
