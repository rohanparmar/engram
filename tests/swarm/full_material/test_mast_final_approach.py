"""Explicit final mast approach speeds; no old tuple or physical limit edits."""

import json
import shutil
import tempfile
from pathlib import Path
import unittest

from engram_swarm.sim.composition import FULL_V19_PROFILE_SHA256, installed_full_routes
from engram_swarm.sim.profiles import load_profile_bytes

ROOT = Path(__file__).resolve().parents[3]
V20 = ROOT / "demo/swarm/physics/construction-full-v20"


class MastFinalApproachTests(unittest.TestCase):
    def test_only_three_final_mast_approach_caps_change(self):
        digest = load_profile_bytes((V20 / "profile.json").read_bytes()).sha256
        before = installed_full_routes(FULL_V19_PROFILE_SHA256)
        after = installed_full_routes(digest)
        changed = []
        for old, new in zip(before["parents"], after["parents"], strict=True):
            for a, b in zip(old["stages"], new["stages"], strict=True):
                if a != b:
                    self.assertIn(
                        old["task_name"], {"solar-02.mast", "solar-03.mast", "solar-04.mast"}
                    )
                    self.assertEqual(a["operation"], "loaded_transport")
                    self.assertIs(a, old["stages"][-2])
                    self.assertEqual(a["max_speed_m_s"], 0.12)
                    self.assertEqual(b["max_speed_m_s"], 0.05)
                    changed.append((old["task_name"], a["stage_name"]))
                    a["max_speed_m_s"] = 0.05
            self.assertEqual(old, new)
        self.assertEqual(len(changed), 3)
        self.assertEqual(before, after)
        original = ROOT / "demo/swarm/physics/construction-full-v19"
        p = json.loads((original / "profile.json").read_bytes())
        q = json.loads((V20 / "profile.json").read_bytes())
        self.assertEqual(q.pop("profile_id"), "engram.swarm.construction-full.v20")
        p.pop("profile_id")
        self.assertEqual(p, q)
        for name in ("battery.json", "energy.json", "charging.json"):
            self.assertEqual((V20 / name).read_bytes(), (original / name).read_bytes())

    def test_offline_author_reproduces_immutable_v20(self):
        from tools.swarm.prepare_mast_approach import generate

        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            base = root / "demo/swarm/physics/construction-full-v19"
            shutil.copytree(ROOT / "demo/swarm/physics/construction-full-v19", base)
            generate(root)
            self.assertEqual(
                {p.name: p.read_bytes() for p in base.with_name("construction-full-v20").iterdir()},
                {p.name: p.read_bytes() for p in V20.iterdir()},
            )

    def test_native_v20_admission_retains_floor_and_inspection_guards(self):
        from engram.demo.v1 import swarm_pb2 as wire
        from engram_swarm.sim.composition import FULL_V20_PROFILE_SHA256
        from tests.swarm.full_material.test_gateway import native_material, rehash
        from tests.swarm.gateway.test_transport import NativeHost

        original = native_material(profile_sha256=FULL_V20_PROFILE_SHA256)
        self.assertEqual(len(original.skills), 744)
        with tempfile.TemporaryDirectory(prefix="mast-v20-admit-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as owner:
                    for variant in ("version", "floor", "inspection"):
                        config = wire.GatewayInitialize.FromString(original.SerializeToString())
                        if variant == "version":
                            config.execution_profile_version = (
                                "engram.swarm-demo/execution-profile.v5"
                            )
                        elif variant == "floor":
                            binding = next(
                                r.binding
                                for r in config.skills
                                if r.binding.manipulation.support_target_name
                            )
                            binding.manipulation.support_target_pose.x_m += 0.1
                            rehash(binding)
                        else:
                            binding = next(
                                r.binding for r in config.skills if r.binding.HasField("inspection")
                            )
                            support = next(
                                p
                                for p in binding.inspection.parts
                                if p.minimum_floor_support_force_n > 0
                            )
                            support.minimum_floor_support_force_n = 0.01
                            rehash(binding)
                        reply = owner.request("initialize", config)
                        self.assertEqual(reply.WhichOneof("result"), "error", str(reply))
                        if variant != "version":
                            self.assertEqual(
                                reply.error.reason,
                                {
                                    "floor": "FLOOR_SUPPORT_TARGET_BINDING",
                                    "inspection": "INSPECTION_FLOOR_SUPPORT",
                                }[variant],
                            )
                    reply = owner.request("initialize", original)
                    self.assertEqual(reply.WhichOneof("result"), "ready", str(reply))
                    self.assertFalse(reply.status.dispatch_fault)
            finally:
                host.stop()

    def test_original_solar02_pickup_carry_and_mate(self):
        from tests.swarm.full_material import test_north_loaded_clearance as native

        digest = load_profile_bytes((V20 / "profile.json").read_bytes()).sha256
        # Existing public World helper declares prior poses as constructor-only
        # NOT_EXECUTED prerequisites, including six bases and the first mast.
        native.NorthLoadedClearanceTests().run_parent(digest, "solar-02.mast")
