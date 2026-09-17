#!/usr/bin/env python3
"""Real gateway travel in the frozen authored scene; no canonical Outcome claim."""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import math
from pathlib import Path
import struct
import tempfile
import time
from uuid import UUID
import xml.etree.ElementTree as ET

from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import skill_ir_pb2
from engram_swarm.sim.gateway_wire import canonical
from test_transport import NativeHost

ROOT = Path(__file__).resolve().parents[3]
SCENE = "9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3"
MODEL = "5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98"
RECIPE = "5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b"
SENSORS = {"C1.odometry", *(f"C1.proximity.{s}" for s in ("front-left", "front", "front-right"))}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, sort_keys=True, indent=2, allow_nan=False) + "\n")


def glb(path):
    raw = path.read_bytes()
    assert struct.unpack_from("<4sII", raw) == (b"glTF", 2, len(raw))
    length, kind = struct.unpack_from("<I4s", raw, 12)
    assert kind == b"JSON"
    document = json.loads(raw[20 : 20 + length])
    binary_length, kind = struct.unpack_from("<I4s", raw, 20 + length)
    binary = raw[28 + length :]
    assert kind == b"BIN\0" and len(binary) == binary_length
    return document, binary


def assets(root, output):
    manifest = json.loads((root / "scene-package.json").read_bytes())
    # Exact normalization used by the canonical local asset importer.
    encoded = (json.dumps(manifest, sort_keys=True, separators=(",", ":")) + "\n").encode()
    assert digest(encoded) == SCENE
    (output / "scene-package.json").write_bytes(encoded)
    for entry in manifest["assets"]:
        content = (root / entry["path"]).read_bytes()
        assert len(content) == entry["size_bytes"] and digest(content) == entry["sha256"]
    scene = (root / "scene.xml").read_bytes()
    assert digest(scene) == RECIPE
    boxes = ET.fromstring(scene).findall("worldbody/geom")
    assert len(boxes) == 22
    collider, binary = glb(root / "collider.glb")
    assert collider["nodes"][0]["rotation"] == manifest["view_from_scene"]["quaternion_xyzw"]
    position = collider["accessors"][0]
    assert position["type"] == "VEC3" and position["componentType"] == 5126
    assert position["count"] == len(boxes) * 8
    offset = collider["bufferViews"][position["bufferView"]].get("byteOffset", 0)
    vertices = list(struct.iter_unpack("<fff", binary[offset : offset + len(boxes) * 96]))
    for index, box in enumerate(boxes):
        center, half = ([float(n) for n in box.attrib[key].split()] for key in ("pos", "size"))
        assert box.attrib["type"] == "box"
        # Compare exported mesh positions to the independent XML recipe, including
        # every barrier/wall/beam; tolerances account only for glTF float32 storage.
        for corner in range(8):
            expected = [center[a] + half[a] * (1 if corner & (1 << a) else -1) for a in range(3)]
            assert max(abs(a - b) for a, b in zip(vertices[index * 8 + corner], expected)) < 1e-6
    visuals = json.loads((ROOT / "demo/swarm/robots/g1-visuals.json").read_bytes())
    robot_glb, _ = glb(root / "robot-visuals.glb")
    metadata = robot_glb["asset"]["extras"]
    assert metadata["sourceModelSha256"] == visuals["source_model_sha256"] == MODEL
    assert metadata["sourceStaticRecipeSha256"] == visuals["source_static_recipe_sha256"] == RECIPE
    assert metadata["sourceProfileSha256"] == visuals["source_profile_sha256"]
    assert metadata["sourceVisualMetadataSha256"] == digest(
        (ROOT / "demo/swarm/robots/g1-visuals.json").read_bytes()
    )
    geometries = [
        n["extras"]["nativeGeometry"]
        for n in robot_glb["nodes"]
        if "nativeGeometry" in n.get("extras", {})
    ]
    assert geometries == visuals["geometries"] and len(geometries) == 42
    bodies = {
        n["extras"]["bodyName"] for n in robot_glb["nodes"] if "bodyName" in n.get("extras", {})
    }
    assert len(bodies) == 21 and bodies == {g["body_name"] for g in geometries}
    return scene, bodies


def qualify(asset_root, output):
    output.mkdir(mode=0o700, parents=True, exist_ok=False)
    scene, bodies = assets(asset_root, output)
    runtime_parent = ROOT / ".cache/gw"
    runtime_parent.mkdir(parents=True, exist_ok=True)
    runtime = Path(tempfile.mkdtemp(prefix="nav-", dir=runtime_parent)).resolve()
    (output / "private-runtime.root").write_text(str(runtime) + "\n")
    host = NativeHost(str(runtime))
    observations, reports, samples = [], {}, []
    (output / "public-observations").mkdir()
    (output / "reports").mkdir()
    started_wall = time.monotonic()
    try:
        config = host.configuration()
        config.scope.purpose = "authored-navigation-qualification"
        config.scene_sha256 = bytes.fromhex(SCENE)
        config.static_scene_mjcf = scene
        config.static_scene_sha256 = bytes.fromhex(RECIPE)
        config.model_sha256 = bytes.fromhex(MODEL)
        config.max_lease_duration_ns = 10_000_000_000
        del config.skills[1:]
        binding = config.skills[0].binding
        binding.max_duration_ticks, binding.max_speed_m_s = 5000, 0.6
        binding.procedure.goal = "Native authored-worksite C1 navigation qualification"
        binding.procedure.skill_slots.add(
            slot_name="drive",
            kind=skill_ir_pb2.SKILL_SLOT_KIND_EFFECTOR,
            compatible_skill_names=["navigate"],
        )
        binding.procedure_sha256 = hashlib.sha256(canonical(binding.procedure)).digest()
        binding.ClearField("binding_sha256")
        binding.binding_sha256 = hashlib.sha256(canonical(binding)).digest()
        (output / "initialize.pb").write_bytes(canonical(config))
        with host.client() as owner:
            bad = wire.GatewayInitialize()
            bad.CopyFrom(config)
            bad.static_scene_mjcf += b"\n"
            rejected = owner.request("initialize", bad)
            assert rejected.WhichOneof("result") == "error"
            assert rejected.error.code == wire.ERROR_CODE_INVALID_ARGUMENT
            ready = owner.request("initialize", config)
            assert ready.WhichOneof("result") == "ready", ready
            assert ready.ready.configuration_sha256 == hashlib.sha256(canonical(config)).digest()
            time.sleep(0.5)  # Initial passive settling precedes the one committed lease.
            command = host.command("C1", owner.boot_id, duration_ns=10_000_000_000)
            (output / "command.pb").write_bytes(canonical(command))
            assert owner.request("grant", wire.GatewayGrant(command=command)).grant == command
        with host.client("presentation") as presentation:
            initial_view = presentation.request(
                "presentation", wire.GatewayPresentation()
            ).presentation
            assert {b.body_name for b in initial_view.bodies} == bodies
            (output / "presentation-initial.pb").write_bytes(canonical(initial_view))
        with host.client("driver") as driver:
            request = wire.GatewayObserve(robot_ids=[host.robots["C1"]])

            def observe():
                reply = driver.request("observe", request)
                assert reply.WhichOneof("result") == "observations", reply
                batch = reply.observations.observations
                assert {o.sensor_name for o in batch} == SENSORS
                assert len({o.sample_time.tick for o in batch}) == 1
                for o in batch:
                    assert o.source_profile_sha256 == config.source_profile_sha256
                    assert o.scope == config.scope and o.sample_time.epoch == config.run_epoch
                    assert o.available and o.valid_for_ticks == 50
                    assert o.execution_id in (b"", command.execution_id)
                    preimage = (runtime / "evidence" / f"{o.evidence_sha256.hex()}.pb").read_bytes()
                    assert hashlib.sha256(preimage).digest() == o.evidence_sha256
                    recovered = wire.RobotObservation.FromString(preimage)
                    recovered.evidence_sha256 = o.evidence_sha256
                    assert recovered == o
                    (
                        output / "public-observations" / f"{UUID(bytes=o.observation_id)}.pb"
                    ).write_bytes(canonical(o))
                observations.extend(batch)
                sample = next(o for o in batch if o.sensor_name == "C1.odometry")
                samples.append(sample)
                return batch, sample

            _, initial = observe()
            accepted = driver.request("execute", command)
            assert accepted.reports.reports[-1].phase == wire.ADAPTER_PHASE_ACCEPTED
            deadline, terminal = time.monotonic() + 12, None
            while time.monotonic() < deadline:
                cycle = time.monotonic()
                batch, sample = observe()
                assert all(o.execution_id == command.execution_id for o in batch)
                history = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                )
                assert history.WhichOneof("result") == "reports", history
                for report in history.reports.reports:
                    encoded = canonical(report)
                    assert reports.setdefault(report.report_cursor, encoded) == encoded
                    (output / "reports" / f"{report.report_cursor:08d}.pb").write_bytes(encoded)
                latest = history.reports.reports[-1]
                assert latest.phase not in {
                    wire.ADAPTER_PHASE_FAILED,
                    wire.ADAPTER_PHASE_UNKNOWN,
                    wire.ADAPTER_PHASE_STOPPED,
                }, latest
                if latest.phase == wire.ADAPTER_PHASE_COMPLETED:
                    terminal = latest
                    if sample.sample_time.tick >= terminal.time.tick + 150:
                        break
                time.sleep(max(0, 0.04 - (time.monotonic() - cycle)))
            assert terminal is not None and sample.sample_time.tick >= terminal.time.tick + 150
            assert driver.request("execute", command).reports == history.reports
            final_batch, final = observe()
        ordered = [wire.AdapterReport.FromString(encoded) for _, encoded in sorted(reports.items())]
        assert [r.phase for r in ordered] == [
            wire.ADAPTER_PHASE_ACCEPTED,
            wire.ADAPTER_PHASE_STARTED,
            wire.ADAPTER_PHASE_COMPLETED,
        ]
        assert all(
            r.execution_id == command.execution_id
            and r.gateway_boot_id == command.lease.gateway_boot_id
            and r.HasField("produced_at")
            and r.produced_monotonic_ns > 0
            for r in ordered
        )
        assert all(
            a.produced_monotonic_ns < b.produced_monotonic_ns for a, b in zip(ordered, ordered[1:])
        )
        assert all(
            a.produced_at.ToNanoseconds() <= b.produced_at.ToNanoseconds()
            for a, b in zip(ordered, ordered[1:])
        )
        assert terminal.produced_monotonic_ns < command.lease.expires_monotonic_ns
        with host.client("driver") as current:
            assert current.hello.gateway_monotonic_ns >= terminal.produced_monotonic_ns
            (output / "final-hello.pb").write_bytes(canonical(current.hello))
        displacement = math.hypot(
            final.odometry.pose.x_m - initial.odometry.pose.x_m,
            final.odometry.pose.y_m - initial.odometry.pose.y_m,
        )
        assert displacement > 3.8
        stopped = [s for s in samples if s.sample_time.tick >= terminal.time.tick]
        assert stopped[-1].sample_time.tick - stopped[0].sample_time.tick >= 100
        for before, after in zip(stopped, stopped[1:]):
            assert 0 < after.sample_time.tick - before.sample_time.tick <= before.valid_for_ticks
        for sample in stopped:
            o, p = sample.odometry, sample.odometry.pose
            assert math.hypot(p.x_m - 1, p.y_m + 2) <= 0.06
            yaw = math.atan2(2 * (p.qw * p.qz + p.qx * p.qy), 1 - 2 * (p.qy**2 + p.qz**2))
            assert abs(yaw) <= 0.06 and o.speed_m_s <= 0.025 and abs(o.yaw_rate_rad_s) <= 0.06
        front = next(
            o.proximity.range_m for o in final_batch if o.sensor_name == "C1.proximity.front"
        )
        assert 1.3 < front < 1.6  # Ray measures the authored barrier's near face at x=2.35.
        with host.client("presentation") as presentation:
            final_view = presentation.request(
                "presentation", wire.GatewayPresentation()
            ).presentation
            assert {b.body_name for b in final_view.bodies} == bodies
            (output / "presentation-final.pb").write_bytes(canonical(final_view))
        initial_spare = next(b.pose for b in initial_view.bodies if b.body_name == "C3.base")
        final_spare = next(b.pose for b in final_view.bodies if b.body_name == "C3.base")
        assert (
            math.hypot(final_spare.x_m - initial_spare.x_m, final_spare.y_m - initial_spare.y_m)
            < 0.02
        )
        cut = (
            runtime / "checkpoints" / f"{terminal.effect_checkpoint_sha256.hex()}.bin"
        ).read_bytes()
        assert hashlib.sha256(cut).digest() == terminal.effect_checkpoint_sha256
        assert cut[:8] == b"EGSWCUT1"
        lengths = struct.unpack_from("!QQQ", cut, 8)
        assert len(cut) == 32 + sum(lengths)
        manifest = json.loads(cut[32 : 32 + lengths[0]])
        assert manifest["world"]["tick"] == terminal.time.tick
        assert digest(manifest["world"]["compiled_mjcf"].encode()) == MODEL
        assert manifest["world"]["static_scene_sha256"] == RECIPE
        assert manifest["gateway"]["configuration_sha256"] == digest(canonical(config))
        preimage = wire.AdapterReport.FromString(
            base64.b64decode(manifest["gateway"]["terminal_report_preimage_base64"])
        )
        preimage.effect_checkpoint_sha256 = terminal.effect_checkpoint_sha256
        assert preimage == terminal
        assert manifest["gateway"]["commands"][0]["command_sha256"] == digest(canonical(command))
        summary = {
            "status": "PASS",
            "evidence_class": "NATIVE_AUTHORED_NAVIGATION_ONLY",
            "canonical_outcome_claimed": False,
            "G1_or_LIVE_claimed": False,
            "scene_sha256": SCENE,
            "static_scene_sha256": RECIPE,
            "model_sha256": MODEL,
            "source_profile_sha256": config.source_profile_sha256.hex(),
            "configuration_sha256": digest(canonical(config)),
            "command_sha256": digest(canonical(command)),
            "execution_id": str(UUID(bytes=command.execution_id)),
            "robot_name": "C1",
            "target": "work-c1",
            "displacement_m": displacement,
            "initial_xy_m": [initial.odometry.pose.x_m, initial.odometry.pose.y_m],
            "final_xy_m": [final.odometry.pose.x_m, final.odometry.pose.y_m],
            "final_speed_m_s": final.odometry.speed_m_s,
            "front_proximity_m": front,
            "max_observed_speed_m_s": max(s.odometry.speed_m_s for s in samples),
            "execution_ticks": terminal.time.tick - ordered[0].time.tick,
            "execution_wall_observed_seconds": (
                terminal.produced_monotonic_ns - ordered[0].produced_monotonic_ns
            )
            / 1e9,
            "lease_margin_at_terminal_seconds": (
                command.lease.expires_monotonic_ns - terminal.produced_monotonic_ns
            )
            / 1e9,
            "elapsed_seconds": time.monotonic() - started_wall,
            "terminal_cut_sha256": terminal.effect_checkpoint_sha256.hex(),
            "terminal_cut_bytes": len(cut),
            "public_observation_count": len(observations),
            "sensor_names": sorted(SENSORS),
            "stopped_interval_ticks": stopped[-1].sample_time.tick - stopped[0].sample_time.tick,
            "max_stopped_sample_gap_ticks": max(
                b.sample_time.tick - a.sample_time.tick for a, b in zip(stopped, stopped[1:])
            ),
            "report_cursors": [r.report_cursor for r in ordered],
            "reports": [
                {
                    "phase": wire.AdapterPhase.Name(r.phase),
                    "tick": r.time.tick,
                    "produced_at": r.produced_at.ToJsonString(),
                    "produced_monotonic_ns": r.produced_monotonic_ns,
                }
                for r in ordered
            ],
            "implementation": manifest["implementation"],
            "static_boxes": len(ET.fromstring(scene).findall("worldbody/geom")),
            "presentation_bodies": len(bodies),
            "robot_visual_geometries": 42,
            "changed_scene_bytes_rejected_before_initialization": True,
        }
        write_json(output / "summary.json", summary)
        print(json.dumps(summary, sort_keys=True))
    finally:
        if host.process.poll() is None:
            host.process.terminate()
        stdout, stderr = host.process.communicate(timeout=10)
        write_json(
            output / "gateway-process.json",
            {
                "command": host.process.args,
                "exit_code": host.process.returncode,
                "stdout": stdout.decode(),
                "stderr": stderr.decode(),
            },
        )
        assert host.process.returncode == 0 and not stdout and not stderr


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--asset-root", type=Path, default=ROOT / "demo/swarm/assets/authored-worksite-v1"
    )
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    qualify(args.asset_root, args.output)
