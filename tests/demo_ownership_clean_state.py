"""Run the public ownership smoke twice from independent build and runtime state."""

import os
import socket
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[1]
DEMO = ROOT / "scripts" / "demo-ownership.sh"
CONTAINER_PREFIX = "engram-ownership-demo-"
PORT_ATTEMPTS = 3
PORT_FAILURE_MARKERS = (
    "requested loopback ports are unavailable",
    "address already in use",
)


if sys.flags.optimize:
    raise SystemExit("clean-state verification requires unoptimized Python")


def available_ports() -> tuple[int, int]:
    listeners = []
    try:
        for _ in range(2):
            listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            listener.bind(("127.0.0.1", 0))
            listeners.append(listener)
        return tuple(listener.getsockname()[1] for listener in listeners)
    finally:
        for listener in listeners:
            listener.close()


def demo_containers(environment: dict[str, str]) -> set[str]:
    docker = environment.get("ENGRAM_DEMO_DOCKER", "docker")
    try:
        completed = subprocess.run(
            [docker, "ps", "--all", "--format", "{{.Names}}"],
            cwd=ROOT,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
            timeout=10,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise SystemExit(f"ownership clean-state could not inspect demo containers: {error}")
    if completed.returncode:
        sys.stderr.write(completed.stderr)
        raise SystemExit(
            f"ownership clean-state container inspection failed: {completed.returncode}"
        )
    return {
        name
        for raw_name in completed.stdout.splitlines()
        if (name := raw_name.strip()).startswith(CONTAINER_PREFIX)
    }


def run_once(target: Path, smoke_mode: str = "--smoke") -> str:
    if smoke_mode not in ("--smoke", "--mvp-smoke"):
        raise ValueError("clean-state smoke mode is invalid")
    environment = os.environ.copy()
    environment["CARGO_TARGET_DIR"] = str(target)
    for attempt in range(1, PORT_ATTEMPTS + 1):
        api_port, ui_port = available_ports()
        environment["ENGRAM_DEMO_API_PORT"] = str(api_port)
        environment["ENGRAM_DEMO_UI_PORT"] = str(ui_port)
        completed = subprocess.run(
            [str(DEMO), smoke_mode],
            cwd=ROOT,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
        )
        residual = demo_containers(environment)
        if residual:
            sys.stderr.write(completed.stdout)
            sys.stderr.write(completed.stderr)
            names = ", ".join(sorted(residual))
            raise SystemExit(f"ownership clean-state leaked demo containers: {names}")
        if not completed.returncode:
            return completed.stdout
        diagnostic = f"{completed.stdout}\n{completed.stderr}".lower()
        if attempt < PORT_ATTEMPTS and any(marker in diagnostic for marker in PORT_FAILURE_MARKERS):
            continue
        sys.stderr.write(completed.stdout)
        sys.stderr.write(completed.stderr)
        raise SystemExit(f"ownership clean-state run failed: {completed.returncode}")
    raise AssertionError("bounded clean-state port attempts were exhausted")


def main() -> None:
    arguments = sys.argv[1:]
    if not arguments:
        smoke_mode = "--smoke"
    elif arguments == ["--mvp"]:
        smoke_mode = "--mvp-smoke"
    else:
        raise SystemExit("usage: demo_ownership_clean_state.py [--mvp]")
    existing = demo_containers(os.environ.copy())
    if existing:
        names = ", ".join(sorted(existing))
        raise SystemExit(f"ownership clean-state requires no existing demo containers: {names}")

    with TemporaryDirectory(prefix="engram-ownership-clean-state-") as temporary:
        root = Path(temporary)
        first = run_once(root / "target-first", smoke_mode)
        second = run_once(root / "target-second", smoke_mode)

    if first != second:
        raise SystemExit("ownership clean-state runs emitted different receipts")

    sys.stdout.write(first)
    print(f"clean_state_mode={'MVP' if smoke_mode == '--mvp-smoke' else 'OWNERSHIP'}")
    print("clean_state_runs=2")
    print("deterministic_replay=BYTE_IDENTICAL")


if __name__ == "__main__":
    main()
