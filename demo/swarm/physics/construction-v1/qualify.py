#!/usr/bin/env python3
"""Retain actual loose-stock dynamics and native presentation geometry, offline.

This is deterministic physics qualification. It invokes no model, gateway,
database, policy activation, manipulation or canonical Outcome verification.
"""

import argparse
from dataclasses import asdict
import hashlib
import json
import os
from pathlib import Path
import platform
import time

from engram_swarm.sim import MotionCommand, World, load_profile
from engram_swarm.sim.construction import (
    COLLISION_DEFLECTION_M,
    Construction,
    MANIFEST_SHA256,
    VISUAL_DEFLECTION_M,
)


ROOT = Path(__file__).resolve().parents[4]
STOCK_SHA256 = "24068c7428283897abe14f329e66ac0d0a912a84f4a62bc43fe9ed856ba0203b"


def packed(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)


def qualify(output):
    os.umask(0o077)
    output.mkdir(parents=True, exist_ok=False)
    start = time.monotonic()
    stock_root = ROOT / "demo/swarm/physics/construction-v1"
    profile = load_profile(stock_root / "profile.json")
    stock = Construction.load(
        ROOT / "demo/swarm/cad/design-v1/export",
        manifest_sha256=MANIFEST_SHA256,
        stock=(stock_root / "stock.json").read_bytes(),
        stock_sha256=STOCK_SHA256,
    )
    scene = (ROOT / "demo/swarm/assets/authored-worksite-v1/scene.xml").read_bytes()
    world = World(
        "deterministic-loose-construction",
        profile=profile,
        static_scene_mjcf=scene.decode(),
        static_scene_sha256=hashlib.sha256(scene).hexdigest(),
        construction=stock,
    )
    binding = {
        "evidence_class": "DETERMINISTIC_NATIVE_CONSTRUCTION_STOCK",
        "design_manifest_sha256": MANIFEST_SHA256,
        "construction_sha256": stock.sha256,
        "stock_sha256": stock.stock_sha256,
        "profile_sha256": profile.sha256,
        "static_scene_sha256": world.static_scene_sha256,
        "model_sha256": world.model_sha256,
        "construction_source_sha256": stock.source_sha256,
        "world_source_sha256": hashlib.sha256(
            (ROOT / "python/engram_swarm/sim/world.py").read_bytes()
        ).hexdigest(),
    }
    (output / "world.xml").write_text(world.mjcf)
    meshes = world.visual_meshes()
    (output / "construction-meshes.json").write_text(
        packed(
            {
                "schema_version": "engram.swarm-demo/native-construction-visuals.v1",
                "audience": "PRESENTATION_ONLY",
                "units": "m",
                "up_axis": "Z",
                "quaternion_order": "xyzw",
                "binding": binding,
                "mesh_frame": "vertices in local_pose geom frame; apply body pose from same native snapshot",
                "meshes": [asdict(mesh) for mesh in meshes],
            }
        )
        + "\n"
    )
    (output / "part-roster.json").write_text(
        packed(
            {
                "binding": binding,
                "parts": [
                    {
                        "body_name": item.body_name,
                        "part": asdict(item.part),
                        "initial_stock_pose": asdict(item.pose),
                        "collision_prisms": len(item.collision_prisms),
                        "collision_volume_m3": item.collision_volume_m3,
                    }
                    for item in stock.parts
                ],
                "visual_deflection_m": VISUAL_DEFLECTION_M,
                "collision_deflection_m": COLLISION_DEFLECTION_M,
            }
        )
        + "\n"
    )
    initialized = time.monotonic()
    before = {body.body_name: body.pose for body in world.snapshot().presentation}
    concurrent = 0
    with (
        (output / "presentation.jsonl").open("w") as presentation,
        (output / "public-sensors.jsonl").open("w") as sensors,
        (output / "private-native.jsonl").open("w") as private,
    ):
        for tick in range(0, 5601, 20):
            if tick:
                world.step(20)
            frame = world.snapshot()
            presentation.write(
                packed(
                    {
                        "run_id": frame.run_id,
                        "epoch": frame.epoch,
                        "tick": frame.tick,
                        "dt_numerator": frame.dt_numerator,
                        "dt_denominator": frame.dt_denominator,
                        "bodies": [asdict(body) for body in frame.presentation],
                    }
                )
                + "\n"
            )
            sensors.write(
                packed({"tick": tick, "robots": [asdict(sample) for sample in frame.robots]}) + "\n"
            )
            private.write(packed(asdict(world.evaluator_snapshot())) + "\n")
            concurrent += int(all(world.observe(name).speed_m_s > 0.2 for name in ("C1", "C2")))
            if tick == 1000:
                for name in ("C1", "C2"):
                    world.submit(
                        MotionCommand(
                            f"loose-stock-{name}",
                            name,
                            "navigate",
                            f"work-{name.lower()}",
                            5000,
                            0.6,
                        )
                    )
    finished = time.monotonic()
    native = world.evaluator_snapshot()
    cut = world.checkpoint_state()
    (output / "private-model.mjb").write_bytes(cut.model_mjb)
    (output / "private-state.f64").write_bytes(cut.integration_state_le_f64)
    (output / "private-checkpoint-metadata.json").write_bytes(cut.metadata_json)
    final = {body.body_name: body.pose for body in world.snapshot().presentation}
    drops = {
        item.body_name: before[item.body_name].z_m - final[item.body_name].z_m
        for item in stock.parts
    }
    floor_contacts = {
        name.split(".collision.")[0]
        for contact in native.contacts
        if "floor" in contact.geometry_names and contact.normal_force_n > 0
        for name in contact.geometry_names
        if ".collision." in name
    }
    if floor_contacts != {item.body_name for item in stock.parts} or not all(
        0.009 < value < 0.012 for value in drops.values()
    ):
        raise RuntimeError("native loose-stock contact/displacement qualification failed")
    for name in ("C1", "C2"):
        if (
            world.command_status(f"loose-stock-{name}").phase != "COMPLETED"
            or world.observe(name).pose.x_m <= 0.9
            or world.observe(name).speed_m_s >= 0.025
        ):
            raise RuntimeError("native drive qualification failed")
    if concurrent == 0 or native.fault_reason is not None:
        raise RuntimeError("native clock/concurrency qualification failed")
    artifacts = {
        path.name: {
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "bytes": path.stat().st_size,
        }
        for path in sorted(output.iterdir())
    }
    summary = {
        **binding,
        "status": "PASS",
        "full_G2_or_LIVE_acceptance": False,
        "canonical_outcome_verified": False,
        "model_calls": 0,
        "python": platform.python_version(),
        "platform": platform.platform(),
        "mujoco": native.engine_version,
        "tick": world.tick,
        "sim_time_s": world.sim_time_s,
        "preparation_wall_s": initialized - start,
        "stepping_and_capture_wall_s": finished - initialized,
        "recorded_run_realtime_factor": world.sim_time_s / (finished - initialized),
        "body_count": len(final),
        "construction_parts": len(stock.parts),
        "visible_cad_meshes": len(meshes),
        "vertices": sum(len(m.vertices_m) for m in meshes),
        "triangles": sum(len(m.triangles) for m in meshes),
        "collision_prisms": sum(len(item.collision_prisms) for item in stock.parts),
        "floor_contact_parts_at_final_tick": len(floor_contacts),
        "vertical_stock_displacement_m": drops,
        "concurrent_moving_samples": concurrent,
        "robots": {name: asdict(world.observe(name)) for name in ("C1", "C2")},
        "private_state_spec": cut.state_spec,
        "private_state_count": cut.state_count,
        "artifacts": artifacts,
    }
    (output / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    qualify(parser.parse_args().output)
