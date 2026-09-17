"""Real authenticated native host with the frozen 28-part construction tuple."""

import hashlib
import math
from pathlib import Path
import tempfile
import time
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim import World, load_profile
from engram_swarm.sim.construction import Construction
from test_transport import NativeHost

ROOT = Path(__file__).resolve().parents[3]


class ConstructionTransportTest(unittest.TestCase):
    def test_frozen_construction_tuple_streams_49_native_bodies(self):
        profile = load_profile(ROOT / "demo/swarm/physics/construction-v1/profile.json")
        stock = (ROOT / "demo/swarm/physics/construction-v1/stock.json").read_bytes()
        construction = Construction.load(
            ROOT / "demo/swarm/cad/design-v1/export",
            manifest_sha256="27a32cf8dad209083a6d983e99ec28deb75c7918c2dd15f3ad6c790d58c1d7a7",
            stock=stock,
            stock_sha256="24068c7428283897abe14f329e66ac0d0a912a84f4a62bc43fe9ed856ba0203b",
        )
        scene = (ROOT / "demo/swarm/assets/authored-worksite-v1/scene.xml").read_bytes()
        model = World(
            "construction-reference",
            profile=profile,
            static_scene_mjcf=scene.decode(),
            static_scene_sha256=hashlib.sha256(scene).hexdigest(),
            construction=construction,
        )
        with tempfile.TemporaryDirectory(prefix="sw-cad-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                config = host.configuration()
                config.source_profile_sha256 = bytes.fromhex(profile.sha256)
                config.static_scene_mjcf = scene
                config.static_scene_sha256 = hashlib.sha256(scene).digest()
                config.model_sha256 = bytes.fromhex(model.model_sha256)
                config.max_lease_duration_ns = 10_000_000_000
                zones = {z.name: z for z in profile.zones}
                for rule in config.skills:
                    zone = zones[rule.binding.request.navigate.destination_zone]
                    rule.binding.max_duration_ticks = 5000
                    rule.binding.target_pose.CopyFrom(
                        wire.Pose(
                            x_m=zone.x_m,
                            y_m=zone.y_m,
                            qz=math.sin(zone.yaw_rad / 2),
                            qw=math.cos(zone.yaw_rad / 2),
                        )
                    )
                with host.client() as operator:
                    wrong = wire.GatewayInitialize()
                    wrong.CopyFrom(config)
                    wrong.model_sha256 = b"x" * 32
                    self.assertEqual(
                        operator.request("initialize", wrong).error.code,
                        wire.ERROR_CODE_UNSUPPORTED_PROFILE,
                    )
                    ready = operator.request("initialize", config)
                    self.assertEqual(ready.WhichOneof("result"), "ready", str(ready))
                    with host.client("presentation") as viewer:
                        first = viewer.request(
                            "presentation", wire.GatewayPresentation()
                        ).presentation
                        self.assertEqual(len(first.bodies), 49)
                        self.assertEqual(
                            sum(b.body_name.startswith("part.") for b in first.bodies), 28
                        )
                        time.sleep(0.1)
                        later = viewer.request(
                            "presentation", wire.GatewayPresentation()
                        ).presentation
                        self.assertGreater(later.time.tick, first.time.tick)
                        self.assertEqual(operator.request("initialize", config).ready, ready.ready)
            finally:
                host.stop()
