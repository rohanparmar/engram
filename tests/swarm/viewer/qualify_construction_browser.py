#!/usr/bin/env python3
"""Headed renderer qualification using original retained native frames, no LIVE loop."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import time
from uuid import UUID

from google.protobuf.json_format import MessageToJson
from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm.import_assets import import_assets


ROOT = Path(__file__).resolve().parents[3]
RECORDING_SHA = "ff7e043d5e4508511ac34c0c9fb367f615c00836f533fff970fe5b347392ff2f"
MISSION = "01955000-0000-7000-8000-000000000001"


def qualify(recording, output, node, browser_cli):
    output.mkdir(parents=True, exist_ok=False)
    raw = recording.read_bytes()
    if hashlib.sha256(raw).hexdigest() != RECORDING_SHA:
        raise ValueError("requires exact retained native construction recording")
    (output / "original-native-presentation.jsonl").write_bytes(raw)
    frames = [json.loads(row) for row in raw.splitlines()]
    scene = ROOT / "demo/swarm/assets/construction-worksite-v1"
    config = output / "import-config.json"
    config.write_text(
        json.dumps(
            {
                "scene_root": str(scene),
                "workspace": str(output / "imported"),
                "allow_dependency_download": False,
                "max_asset_bytes": 16 * 1024**2,
                "max_total_asset_bytes": 32 * 1024**2,
                "max_scene_extent_m": 100,
            }
        )
    )
    imported = import_assets(scene / "scene-package.json", config)
    (output / "import-receipt.json").write_text(json.dumps(imported, indent=2) + "\n")
    fixture_config = json.dumps(
        {
            "evidence_class": "RECORDED_NATIVE_PHYSICS_FIXTURE",
            "model_calls": 0,
            "native_recording_sha256": RECORDING_SHA,
            "scene_sha256": imported["scene_hash"],
            "mission_id": MISSION,
            "transport": "loopback recorded viewer test only",
        },
        sort_keys=True,
        separators=(",", ":"),
    ).encode()
    (output / "fixture-config.raw").write_bytes(fixture_config)
    snapshot = output / "snapshot.raw"
    for sequence, frame in enumerate((frames[0], frames[-1]), 1):
        item = wire.PresentationSnapshot(
            schema_version="engram.swarm-demo/presentation.v1",
            mode=wire.RUN_MODE_DETERMINISTIC,
            mission_phase=wire.MISSION_PHASE_PAUSED,
            source_kind=wire.SOURCE_KIND_AUTHORED,
            simulated_body_count=49,
            active_robot_count=6,
            parked_robot_count=1,
            energy_multiplier=1,
            wear_multiplier=1,
            scene_sha256=bytes.fromhex(imported["scene_hash"]),
            configuration_sha256=hashlib.sha256(fixture_config).digest(),
            presentation_sequence=sequence,
            cursor=1,
        )
        for name, last in (("mission_id", 1), ("tenant_id", 2), ("site_id", 3), ("run_id", 4)):
            setattr(item.scope, name, UUID(f"01955000-0000-7000-8000-00000000000{last}").bytes)
        item.scope.purpose = "SIMULATED_RECORDED_RENDERER_FIXTURE"
        item.time.run_id = item.scope.run_id
        item.time.epoch, item.time.tick = frame["epoch"], frame["tick"]
        item.time.dt_numerator, item.time.dt_denominator = (
            frame["dt_numerator"],
            frame["dt_denominator"],
        )
        item.events.add(
            cursor=1,
            kind="RECORDED_FIXTURE",
            summary="RECORDED_NATIVE_PHYSICS_FIXTURE: original loose-stock physics recording. No live mission, model call or verified Outcome.",
        )
        for body in frame["bodies"]:
            p = body["pose"]
            target = item.bodies.add(body_name=body["body_name"])
            target.pose.x_m, target.pose.y_m, target.pose.z_m = p["x_m"], p["y_m"], p["z_m"]
            target.pose.qx, target.pose.qy, target.pose.qz, target.pose.qw = p["quaternion_xyzw"]
        (output / f"snapshot-{frame['tick']}.raw").write_text(
            MessageToJson(item, always_print_fields_with_no_presence=True)
        )
    snapshot.write_bytes((output / "snapshot-0.raw").read_bytes())
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    session = f"construction-{os.getpid()}"
    prefix = [node, str(browser_cli), f"-s={session}"]
    count = 0

    def command(args, *, check=True):
        nonlocal count
        count += 1
        started = time.monotonic()
        result = subprocess.run(
            prefix + args,
            capture_output=True,
            timeout=30,
            env={**os.environ, "NO_UPDATE_NOTIFIER": "1"},
        )
        name = f"browser-{count:02d}"
        (output / f"{name}.stdout").write_bytes(result.stdout)
        (output / f"{name}.stderr").write_bytes(result.stderr)
        (output / f"{name}.json").write_text(
            json.dumps(
                {
                    "argv": prefix + args,
                    "exit_code": result.returncode,
                    "seconds": time.monotonic() - started,
                },
                indent=2,
            )
            + "\n"
        )
        if check and (result.returncode or b"### Error" in result.stdout):
            raise RuntimeError(f"{name} failed; original output retained")

    server = None
    with (
        (output / "server.stdout").open("wb") as stdout,
        (output / "server.stderr").open("wb") as stderr,
    ):
        try:
            server = subprocess.Popen(
                [
                    sys.executable,
                    str(ROOT / "tests/swarm/viewer/serve_recorded_fixture.py"),
                    "--snapshot",
                    str(snapshot),
                    "--asset-root",
                    imported["asset_root"],
                    "--dist",
                    str(ROOT / "ui/swarm/dist"),
                    "--port",
                    str(port),
                ],
                stdout=stdout,
                stderr=stderr,
            )
            deadline = time.monotonic() + 10
            while True:
                if server.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("recorded fixture failed to bind")
                try:
                    with socket.create_connection(("127.0.0.1", port), timeout=0.1):
                        break
                except OSError:
                    time.sleep(0.05)
            command(
                [
                    "open",
                    f"http://127.0.0.1:{port}/?mission={MISSION}",
                    "--headed",
                    "--browser",
                    "chrome",
                ]
            )
            command(["resize", "1920", "1080"])
            command(["snapshot"])
            check = (
                (ROOT / "tests/swarm/viewer/construction-browser-check.js")
                .read_text()
                .strip()
                .removesuffix(";")
            )

            def inspection(tick):
                frame = json.loads((output / f"snapshot-{tick}.raw").read_bytes())
                expected = [
                    {
                        "name": b["bodyName"],
                        "position": f"{b['pose']['xM']:.2f}, {b['pose']['yM']:.2f}, {b['pose']['zM']:.2f} m",
                    }
                    for b in frame["bodies"]
                ]
                return check.replace("EXPECTED_NATIVE_TICK", str(tick)).replace(
                    "EXPECTED_NATIVE_BODIES", json.dumps(expected)
                )

            for tick in (0, 5600):
                staged = output / "snapshot.next"
                staged.write_bytes((output / f"snapshot-{tick}.raw").read_bytes())
                staged.replace(snapshot)
                command(["run-code", inspection(tick)])
                command(["screenshot", "--filename", str(output / f"native-{tick}.png")])
            command(
                [
                    "run-code",
                    "async page => { await page.getByRole('button', { name: 'Top view', exact: true }).click(); }",
                ]
            )
            command(["screenshot", "--filename", str(output / "native-stock-top.png")])
            command(["reload"])
            command(["snapshot"])
            command(["run-code", inspection(5600)])
        finally:
            try:
                command(["close"], check=False)
            finally:
                if server is not None:
                    server.terminate()
                    try:
                        server.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        server.kill()
                        server.wait(timeout=3)
                    (output / "server-cleanup.json").write_text(
                        json.dumps(
                            {"pid": server.pid, "exit_code": server.returncode, "reaped": True}
                        )
                        + "\n"
                    )
    print(
        json.dumps(
            {
                "status": "PASS_RECORDED_CONSTRUCTION_BROWSER_ONLY",
                "native_recording_sha256": RECORDING_SHA,
                "browser_commands": count,
                "model_calls": 0,
            }
        )
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("recording", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--node", default="node")
    parser.add_argument("--browser-cli", type=Path, required=True)
    args = parser.parse_args()
    qualify(args.recording.resolve(), args.output.resolve(), args.node, args.browser_cli.resolve())
