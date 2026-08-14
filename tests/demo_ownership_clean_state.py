"""Run the public ownership smoke twice from independent build and runtime state."""

import os
import socket
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[1]
DEMO = ROOT / "scripts" / "demo-ownership.sh"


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


def run_once(target: Path) -> str:
    api_port, ui_port = available_ports()
    environment = os.environ.copy()
    environment["CARGO_TARGET_DIR"] = str(target)
    environment["ENGRAM_DEMO_API_PORT"] = str(api_port)
    environment["ENGRAM_DEMO_UI_PORT"] = str(ui_port)
    completed = subprocess.run(
        [str(DEMO), "--smoke"],
        cwd=ROOT,
        env=environment,
        text=True,
        capture_output=True,
        check=False,
    )
    if completed.returncode:
        sys.stderr.write(completed.stdout)
        sys.stderr.write(completed.stderr)
        raise SystemExit(f"ownership clean-state run failed: {completed.returncode}")
    return completed.stdout


with TemporaryDirectory(prefix="engram-ownership-clean-state-") as temporary:
    root = Path(temporary)
    first = run_once(root / "target-first")
    second = run_once(root / "target-second")

if first != second:
    raise SystemExit("ownership clean-state runs emitted different receipts")

sys.stdout.write(first)
print("clean_state_runs=2")
print("deterministic_replay=BYTE_IDENTICAL")
