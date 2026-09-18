"""Installed carrier commissioning keeps original cargo and real energy enabled."""

import unittest
import hashlib
import json
from pathlib import Path

from engram_swarm.sim import World
from engram_swarm.sim.composition import CARRIER_PROFILE_SHA256, construction_service_components

CARRIER_PROFILE = bytes.fromhex(CARRIER_PROFILE_SHA256)


class CarrierMaterialTests(unittest.TestCase):
    def test_scene_and_original_stock_match_registered_commissioning_tuple(self):
        root = Path(__file__).resolve().parents[3]
        components = construction_service_components(CARRIER_PROFILE)
        world = World("carrier-scene-bindings", **components)
        original = json.loads(
            (root / "demo/swarm/physics/construction-full-v12/profile.json").read_bytes()
        )
        candidate = json.loads(
            (root / "demo/swarm/physics/construction-carrier-v2/profile.json").read_bytes()
        )
        self.assertEqual(candidate["zones"][:-5], original["zones"])
        self.assertEqual(
            {k: v for k, v in candidate.items() if k not in {"profile_id", "robots", "zones"}},
            {k: v for k, v in original.items() if k not in {"profile_id", "robots", "zones"}},
        )
        for before, after in zip(original["robots"], candidate["robots"], strict=True):
            if before["name"] not in {"A1", "C2"}:
                self.assertEqual(before, after)
        old_stock = json.loads(
            (root / "demo/swarm/physics/construction-v1/stock.json").read_bytes()
        )
        new_stock = json.loads(
            (root / "demo/swarm/physics/construction-carrier-v2/stock.json").read_bytes()
        )
        old_stock["source_profile_sha256"] = world.profile.sha256
        self.assertEqual(new_stock, old_stock)
        scene = root / "demo/swarm/assets/construction-carrier-worksite-v2"
        for name in ("native-visuals.json", "native-fixed-visuals.json"):
            metadata = json.loads((scene / name).read_bytes())
            self.assertEqual(metadata["source_model_sha256"], world.model_sha256)
            self.assertEqual(metadata["source_profile_sha256"], world.profile.sha256)
        package = json.loads((scene / "scene-package.json").read_bytes())
        for entry in package["assets"]:
            raw = (scene / entry["path"]).read_bytes()
            self.assertEqual(len(raw), entry["size_bytes"])
            self.assertEqual(hashlib.sha256(raw).hexdigest(), entry["sha256"])

    def test_installed_original_part_has_empty_forks_and_mounted_energy(self):
        world = World(
            "installed-carrier-material", **construction_service_components(CARRIER_PROFILE)
        )
        world.advance(50)
        self.assertEqual(
            sum(
                b.body_name.startswith(("part.solar-", "part.rack-"))
                for b in world.evaluator_snapshot().bodies
            ),
            28,
        )
        sample = world.carrier_observation("C2")
        self.assertEqual(sample["part_name"], "solar-04.base")
        self.assertFalse(sample["supported"])
        self.assertFalse(sample["occupied"])
        self.assertEqual(sample["fork_contact_force_n"], (0, 0))
        self.assertEqual(world.energy_observation("C2").pack_id, "pack-C2")
        self.assertGreater(world.energy_observation("C2").soc_fraction, 0.5)
