"""One original loose-stock world with finite mobile service and charging."""

import json
from pathlib import Path
import unittest

from engram_swarm.sim.composition import construction_service_components, PROFILE_SHA256
from engram_swarm.sim.world import World

ROOT = Path(__file__).resolve().parents[3]
DIRECTORY = ROOT / "demo/swarm/physics/construction-service-v1"


def make_world():
    return World(
        "construction-service", **construction_service_components(bytes.fromhex(PROFILE_SHA256))
    )


class CombinedWorldTests(unittest.TestCase):
    def test_original_stock_ten_packs_seven_robots_and_two_docks_share_one_clock(self):
        original = json.loads((ROOT / "demo/swarm/physics/construction-v1/stock.json").read_text())
        combined = json.loads((DIRECTORY / "stock.json").read_text())
        self.assertEqual(original["parts"], combined["parts"])
        world = make_world()
        names = {p.body_name for p in world.presentation_poses() if p.body_name.startswith("part.")}
        self.assertEqual(len(names), 38)
        self.assertEqual(len(world.energy_snapshot().packs), 10)
        self.assertEqual(len(world.profile.robots), 7)
        world.advance(500)
        self.assertEqual(world.energy_snapshot().tick, world.tick)
        self.assertIsNone(world.evaluator_snapshot().fault_reason)
        self.assertEqual(len(world._charging_layout.stations), 2)
        self.assertEqual(len(world._charging_layout.pack_stations), 1)
        spare = next(p for p in world.energy_snapshot().packs if p.pack_id == "pack-spare-2")
        self.assertGreater(spare.charge_input_wh, 0)
        self.assertLessEqual(spare.charge_input_wh, 500 / 3600)
        bodies = {body.body_name: body for body in world.evaluator_snapshot().bodies}
        for pack in world.energy_snapshot().packs:
            self.assertAlmostEqual(bodies["part." + pack.pack_id].mass_kg, 4.0)

    def test_wrong_tuple_and_energy_inventory_changes_are_rejected(self):
        from dataclasses import replace
        from engram_swarm.sim.profiles import PhysicsError

        with self.assertRaisesRegex(PhysicsError, "COMPOSITION_PROFILE_MISMATCH"):
            construction_service_components(bytes(32))
        components = construction_service_components(bytes.fromhex(PROFILE_SHA256))
        energy = components["energy_profile"]
        components["energy_profile"] = replace(
            energy, packs=(replace(energy.packs[0], initial_energy_wh=400),) + energy.packs[1:]
        )
        with self.assertRaisesRegex(PhysicsError, "ENERGY_INVENTORY_MISMATCH"):
            World("altered-inventory", **components)

    def test_mobile_exchange_in_the_same_loose_construction_world(self):
        from engram_swarm.controllers.battery_service import ExchangeCommand

        world = make_world()
        world.advance(500)
        command = ExchangeCommand("combined-exchange", "C1", "pack-spare-1", "depleted-1")
        world.submit_battery_exchange(command)
        last = None
        for _ in range(100001):
            world.advance()
            status = world.battery_exchange_status()
            if status.phase != last:
                print("combined service", status, flush=True)
                last = status.phase
            if status.phase in {"COMPLETED", "UNKNOWN"}:
                break
        self.assertEqual(status.phase, "COMPLETED")
        packs = {p.pack_id: p for p in world.energy_snapshot().packs}
        self.assertEqual(len(packs), 10)
        self.assertEqual(packs["pack-C1"].custody, "depleted-1")
        self.assertEqual(packs["pack-spare-1"].custody, "C1")
        self.assertGreater(packs["pack-spare-2"].charge_input_wh, 0)
        self.assertGreater(packs["pack-spare-1"].draw_wh, 0)
        self.assertEqual(len(world._construction.parts), 28)
        print("combined final", world.tick, packs, flush=True)
        import gzip
        import os

        directory = os.environ.get("ENGRAM_COMPOSITION_EVIDENCE_DIR")
        if directory:
            target = Path(directory)
            target.mkdir(parents=True, exist_ok=True)
            cut = world.checkpoint_state()
            for name, raw in (
                ("final-model.mjb.gz", cut.model_mjb),
                ("final-metadata.json.gz", cut.metadata_json),
                ("final-state.f64.gz", cut.integration_state_le_f64),
            ):
                (target / name).write_bytes(gzip.compress(raw, mtime=0))
