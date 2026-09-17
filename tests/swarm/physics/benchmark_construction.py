"""Actual construction World stepping throughput; no gateway or LIVE acceptance."""

import argparse
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import time

from engram_swarm.sim import MotionCommand
from tests.swarm.physics.test_construction import load_stock, make_world


def measure(output: Path, minimum_rtf: float) -> bool:
    output.mkdir(parents=True, exist_ok=False)
    world = make_world(load_stock())
    world.step(1000)
    for name in ("C1", "C2"):
        world.submit(
            MotionCommand(f"moving-{name}", name, "navigate", f"work-{name.lower()}", 5000, 0.65)
        )
    wall_seconds = 0.0
    public = hashlib.sha256()
    for _ in range(500):
        started = time.perf_counter()
        frame = world.step(10)  # The native gateway's unchanged cadence.
        wall_seconds += time.perf_counter() - started
        public.update(
            (json.dumps(asdict(frame), sort_keys=True, separators=(",", ":")) + "\n").encode()
        )
    cut = world.checkpoint_state()
    result = {
        "evidence_class": "DETERMINISTIC_NATIVE_WORLD_STEPPING_ONLY",
        "model_sha256": world.model_sha256,
        "profile_sha256": world.profile.sha256,
        "steps_per_snapshot": 10,
        "command_speed_m_s": 0.65,
        "command_duration_ticks": 5000,
        "lease_claim": "NO_GATEWAY_WALL_LEASE_EXERCISED",
        "simulated_seconds": 10.0,
        "step_wall_seconds": wall_seconds,
        "realtime_factor": 10.0 / wall_seconds,
        "minimum_realtime_factor": minimum_rtf,
        "public_trace_sha256": public.hexdigest(),
        "integration_state_sha256": hashlib.sha256(cut.integration_state_le_f64).hexdigest(),
        "commands": [asdict(world.command_status(f"moving-{name}")) for name in ("C1", "C2")],
        "timing_scope": "World.step including its returned snapshot; excludes test trace serialization",
    }
    (output / "summary.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))
    return result["realtime_factor"] >= minimum_rtf


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--minimum-rtf", type=float, default=0.9)
    args = parser.parse_args()
    raise SystemExit(0 if measure(args.output, args.minimum_rtf) else 1)
