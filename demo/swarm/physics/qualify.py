#!/usr/bin/env python3
"""Retain a native, base-only qualification trace in one composed MuJoCo world."""

import argparse
from dataclasses import asdict
import hashlib
import json
import math
from pathlib import Path
import platform
import sys

from engram_swarm.sim import MotionCommand, World


def packed(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)


def visual_document(world):
    return {
        "schema_version": "engram.swarm-demo/mujoco-robot-visuals.v1",
        "units": "m",
        "up_axis": "Z",
        "quaternion_order": "xyzw",
        "source_model_sha256": world.model_sha256,
        "source_profile_sha256": world.profile.sha256,
        "source_static_recipe_sha256": world.static_scene_sha256,
        "size_convention": {
            "box": "half extents xyz",
            "sphere": "radius at size_m[0]",
            "cylinder": "radius at size_m[0], half length at size_m[1], intrinsic axis +Z",
        },
        "geometries": [asdict(g) for g in world.visual_geometry() if g.body_name != "world"],
    }


def diagnostic_json(value):
    """Preserve any nonfinite fault value explicitly, never as a normal reading."""
    if isinstance(value, dict):
        return {key: diagnostic_json(item) for key, item in value.items()}
    if isinstance(value, (tuple, list)):
        return [diagnostic_json(item) for item in value]
    if isinstance(value, float) and not math.isfinite(value):
        return {"invalid_native_number": str(value)}
    return value


def qualify(scene, expected_hash, output):
    output.mkdir(parents=True, exist_ok=False)
    world = World(
        "native-composed-qualification",
        static_scene_mjcf=scene.read_text(),
        static_scene_sha256=expected_hash,
    )
    (output / "world.xml").write_text(world.mjcf)
    (output / "robot-visuals.json").write_text(
        json.dumps(visual_document(world), sort_keys=True, indent=2) + "\n"
    )
    peak_torque = peak_speed = 0.0
    concurrent_samples = 0
    samples = 0
    results = {}
    with (output / "private-state-trace.jsonl").open("w") as trace:

        def advance(ticks=10):
            nonlocal peak_torque, peak_speed, concurrent_samples, samples
            try:
                frame = world.step(ticks)
            finally:
                native = asdict(world.evaluator_snapshot())
                trace.write(packed(diagnostic_json({"native": native})) + "\n")
            trace.write(packed({"presentation_and_sensors": asdict(frame)}) + "\n")
            samples += 1
            peak_torque = max(peak_torque, *(abs(v) for v in native["actuator_forces_nm"]))
            peak_speed = max(peak_speed, *(robot.speed_m_s for robot in frame.robots))
            active = [r for r in frame.robots if r.robot_name in {"C1", "C2"}]
            concurrent_samples += int(all(r.speed_m_s > 0.2 for r in active))
            return frame

        def until(executions, phase, bound=3000):
            for _ in range(bound):
                advance()
                statuses = [world.command_status(key) for key in executions]
                if all(status.phase == phase for status in statuses):
                    return
                if any(
                    status.phase in {"FAILED", "UNKNOWN", "STOPPED"} and status.phase != phase
                    for status in statuses
                ):
                    raise RuntimeError(f"unexpected execution status: {statuses}")
            raise RuntimeError(f"qualification tick bound exceeded: {executions}")

        for _ in range(25):
            initial = advance()
        for name in ("C1", "C2"):
            world.submit(
                MotionCommand(f"move-{name}", name, "navigate", f"work-{name.lower()}", 15000, 0.6)
            )
        until(("move-C1", "move-C2"), "COMPLETED")
        results["concurrent_target_samples"] = [
            asdict(world.observe(name)) for name in ("C1", "C2")
        ]
        for name, y in (("C1", -2.0), ("C2", 0.0)):
            sample = world.observe(name)
            if (
                math.hypot(sample.pose.x_m - 1, sample.pose.y_m - y)
                > world.profile.position_tolerance_m
                or sample.speed_m_s > world.profile.stopped_speed_m_s
            ):
                raise RuntimeError("measured target condition failed")
        world.submit(MotionCommand("park-C2", "C2", "park", "inspection", 30000, 0.6))
        until(("park-C2",), "COMPLETED")
        results["parked_C2"] = asdict(world.observe("C2"))
        if (
            abs(world.observe("C2").pose.yaw_rad - math.pi / 2)
            > world.profile.heading_tolerance_rad
        ):
            raise RuntimeError("measured parking heading failed")
        world.submit(MotionCommand("blocked-C1", "C1", "navigate", "blocked-c1", 15000, 0.6))
        until(("blocked-C1",), "FAILED")
        results["obstacle_stop"] = asdict(world.command_status("blocked-C1"))
        if results["obstacle_stop"]["reason"] != "OBSTACLE_DETECTED":
            raise RuntimeError("expected a proximity stop")
        world.submit(MotionCommand("cancel-C2", "C2", "navigate", "work-c2", 15000, 0.6))
        for _ in range(150):
            advance()
        results["before_cancel"] = asdict(world.observe("C2"))
        if world.cancel("cancel-C2").phase != "STOP_REQUESTED":
            raise RuntimeError("cancel did not request a stop")
        until(("cancel-C2",), "STOPPED")
        results["cancelled"] = asdict(world.command_status("cancel-C2"))
        results["after_cancel"] = asdict(world.observe("C2"))
        if (
            not concurrent_samples
            or world.observe("C2").speed_m_s > world.profile.stopped_speed_m_s
        ):
            raise RuntimeError("concurrency or measured cancel stop failed")
        spare_start = next(r for r in initial.robots if r.robot_name == "C3")
        spare_end = world.observe("C3")
        results["spare_displacement_m"] = math.hypot(
            spare_end.pose.x_m - spare_start.pose.x_m, spare_end.pose.y_m - spare_start.pose.y_m
        )
        if results["spare_displacement_m"] > 0.02:
            raise RuntimeError("parked spare moved outside qualification tolerance")
    source_root = Path(__file__).resolve().parents[3]
    sources = [
        "python/engram_swarm/sim/world.py",
        "python/engram_swarm/sim/controllers.py",
        "python/engram_swarm/sim/profiles.py",
        "demo/swarm/physics/g1-profile.json",
        "demo/swarm/physics/qualify.py",
    ]
    summary = {
        "evidence_class": "NATIVE_PHYSICS_BASE_ONLY",
        "status": "PASS",
        "full_G1_or_campaign_acceptance": False,
        "model_inference_used": False,
        "python_version": platform.python_version(),
        "platform": platform.platform(),
        "engine_version": world.evaluator_snapshot().engine_version,
        "profile_sha256": world.profile.sha256,
        "static_scene_sha256": expected_hash,
        "model_sha256": world.model_sha256,
        "tick": world.tick,
        "sim_time_s": world.sim_time_s,
        "trace_samples": samples,
        "concurrent_moving_samples": concurrent_samples,
        "peak_observed_motor_torque_nm": peak_torque,
        "peak_observed_base_speed_m_s": peak_speed,
        "commands": [asdict(status) for status in world.snapshot().commands],
        "results": results,
        "source_sha256": {
            name: hashlib.sha256((source_root / name).read_bytes()).hexdigest() for name in sources
        },
        "artifacts": {
            path.name: {
                "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                "bytes": path.stat().st_size,
            }
            for path in sorted(output.iterdir())
        },
    }
    (output / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    return summary


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scene-mjcf", type=Path, required=True)
    parser.add_argument("--scene-sha256", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        print(json.dumps(qualify(args.scene_mjcf, args.scene_sha256, args.output), indent=2))
    except Exception as error:
        print(f"Native qualification failed: {error}", file=sys.stderr)
        raise
