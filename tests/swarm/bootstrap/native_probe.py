"""One native process proves the Rust pre-boot bytes against authored assets.

Synthetic transport credentials stay in RAM/an inherited pipe. No model, Cedar
activation, command, hidden-state grading or retained source signing key is used.
"""

from __future__ import annotations

import asyncio
import base64
import contextlib
import hashlib
import json
import os
from pathlib import Path
import secrets
import tempfile

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.bootstrap import serve_native
from engram_swarm.sim.gateway_wire import GatewayClient, uuid7
from tools.swarm.import_assets import import_assets

ROOT = Path(__file__).resolve().parents[3]


async def observe_native(parent: Path, material: dict):
    config = wire.GatewayInitialize.FromString(base64.b64decode(material["initialize"]))
    source = ROOT / "demo/swarm/assets/authored-worksite-v1"
    settings = parent / "import.json"
    settings.write_text(
        json.dumps(
            {
                "workspace": str(parent / "cache"),
                "scene_root": str(source),
                "allow_dependency_download": False,
                "max_asset_bytes": 16_000_000,
                "max_total_asset_bytes": 20_000_000,
                "max_scene_extent_m": 100,
            }
        )
    )
    imported = import_assets(source / "scene-package.json", settings)
    runtime = parent / "runtime"
    runtime.mkdir(mode=0o700)
    keys = {role: secrets.token_bytes(32) for role in ("operator", "driver", "presentation")}
    actors = {
        "operator": material["operator"],
        "driver": material["driver"],
        "presentation": str(uuid7()),
    }
    private = {
        "schema_version": "engram.swarm-demo/gateway-bootstrap.v1",
        "private_dir": str(runtime),
        "credentials": [
            {"name": role, "role": role.upper(), "actor_id": actors[role], "secret_hex": key.hex()}
            for role, key in keys.items()
        ],
    }
    read_fd, write_fd = os.pipe()
    try:
        with os.fdopen(write_fd, "wb") as pipe:
            pipe.write(json.dumps(private).encode())
    except BaseException:
        os.close(read_fd)
        raise
    ready = asyncio.get_running_loop().create_future()
    digest = hashlib.sha256(config.SerializeToString(deterministic=True)).digest()
    host = asyncio.create_task(
        serve_native(
            read_fd,
            Path(imported["asset_root"]),
            config,
            digest,
            lambda boot, reply: ready.set_result((boot, reply)),
        )
    )
    try:
        boot, reply = await asyncio.wait_for(ready, timeout=5)
        assert reply.ready.configuration_sha256 == digest

        def authenticated_read():
            with GatewayClient(runtime / "gateway.sock", "driver", keys["driver"]) as client:
                assert client.boot_id == boot and client.hello.hello.initialized
                observed = client.request(
                    "observe", wire.GatewayObserve(robot_ids=[config.robots[0].robot_id])
                )
                assert observed.status.time.run_id == config.scope.run_id
                assert observed.status.time.epoch == config.run_epoch
                assert not observed.status.dispatch_fault
                samples = observed.observations.observations
                assert len(samples) == 4
                assert all(
                    sample.source_profile_sha256 == config.source_profile_sha256
                    and sample.valid_for_ticks == 50
                    for sample in samples
                )
                return {
                    "boot_id": boot.hex(),
                    "configuration_sha256": digest.hex(),
                    "sample_tick": observed.status.time.tick,
                    "sensor_names": [sample.sensor_name for sample in samples],
                }

        return await asyncio.wait_for(asyncio.to_thread(authenticated_read), timeout=5)
    finally:
        host.cancel()
        with contextlib.suppress(asyncio.CancelledError):
            await host


def main():
    material = json.loads(Path(os.environ["ENGRAM_BOOTSTRAP_PRIVATE_INPUT"]).read_bytes())
    parent = ROOT / ".cache/gw"
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="ai-", dir=parent) as directory:
        result = asyncio.run(observe_native(Path(directory).resolve(), material))
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    main()
