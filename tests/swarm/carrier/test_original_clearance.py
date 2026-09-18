"""Explicit full-carrier v2 preserves the original mission and earlier tuples."""

import base64
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class OriginalCarrierClearanceTests(unittest.TestCase):
    def test_v2_composes_v17_and_keeps_turn_below_north_wall(self):
        from tools.swarm.prepare_full_carrier import V2_PROFILE_SHA256
        from engram_swarm.sim.composition import (
            construction_service_components,
            installed_full_routes,
        )

        root = Path(__file__).resolve().parents[3]
        old = json.loads(
            (root / "demo/swarm/physics/construction-full-v17/routes.json").read_bytes()
        )
        old_profile = json.loads(
            (root / "demo/swarm/physics/construction-full-v17/profile.json").read_bytes()
        )
        c = construction_service_components(bytes.fromhex(V2_PROFILE_SHA256))
        routes = installed_full_routes(V2_PROFILE_SHA256)
        self.assertEqual(
            [(r.name, list(r.start_xy_m), r.start_yaw_rad) for r in c["profile"].robots],
            [(r["name"], r["start_xy_m"], r["start_yaw_rad"]) for r in old_profile["robots"]],
        )
        self.assertEqual(
            c["pickup_lateral_targets"],
            (("rack-01.base", 0.25), ("rack-02.base", 0.25), ("solar-04.base", 0.35)),
        )
        for key in (
            "goal_sha256",
            "design_sha256",
            "original_stock",
            "requirements",
            "finite_limits",
        ):
            self.assertEqual(routes[key], old[key])
        for before, after in zip(old["parents"], routes["parents"], strict=True):
            if before["task_name"] != "solar-04.base":
                self.assertEqual(before, after)
            else:
                self.assertEqual(len(after["stages"]), 32)
                self.assertEqual(after["stages"][:13], before["stages"][:13])
                self.assertEqual(after["stages"][26:], before["stages"][13:])
                stages = {s["stage_name"]: s for s in after["stages"]}
                for name in ("exit-north-leg", "exit-east-turn"):
                    self.assertEqual(stages[name]["target_xy_yaw"][1], 9.2)
                    self.assertEqual(stages[name]["max_duration_ticks"], 30000)
                self.assertEqual(stages["exit-original-join"]["target_xy_yaw"], [-6.5, 9.5, 0])

    @unittest.skipUnless(os.environ.get("ENGRAM_SWARM_LAUNCH_BINARY"), "compiled launcher required")
    def test_v2_compiled_full_material_keeps_exact_v7_admission(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from tools.swarm.launch import new_identity
        from tools.swarm.prepare_full_carrier import V2_PROFILE_SHA256
        from tools.swarm.prepare_full_carrier_material import prepare_material
        from tests.swarm.gateway.test_transport import NativeHost

        identity = new_identity("original-carrier-v2", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        material = prepare_material(identity, profile_sha256=V2_PROFILE_SHA256)
        self.assertEqual(len(material["tasks"]), 98)
        identity["installed_material"] = material
        result = subprocess.run(
            [os.environ["ENGRAM_SWARM_LAUNCH_BINARY"], "prepare"],
            input=json.dumps(identity).encode(),
            capture_output=True,
            timeout=30,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        config = wire.GatewayInitialize.FromString(
            base64.b64decode(json.loads(result.stdout)["native_initialize"])
        )
        self.assertEqual(
            (len(config.skills), config.source_profile_sha256.hex()), (766, V2_PROFILE_SHA256)
        )
        for version, expected in (
            ("engram.swarm-demo/execution-profile.v6", "error"),
            ("engram.swarm-demo/execution-profile.v7", "ready"),
        ):
            with (
                self.subTest(version=version),
                tempfile.TemporaryDirectory(prefix="carrier-v2-admit-", dir="/tmp") as directory,
            ):
                host = NativeHost(directory)
                try:
                    config.execution_profile_version = version
                    with host.client() as operator:
                        self.assertEqual(
                            operator.request("initialize", config).WhichOneof("result"), expected
                        )
                finally:
                    host.stop()
