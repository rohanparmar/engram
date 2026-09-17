"""Commissioned anchored-recipient native service fixture, not full SW-21."""

import unittest
from engram_swarm.sim.batteries import commissioned_cell


class BatteryExchangeTests(unittest.TestCase):
    def test_finite_pack_inventory_has_physical_mass_and_inertia(self):
        model, data, bindings, layout = commissioned_cell()
        self.assertEqual(len(layout.packs), 10)
        self.assertEqual(len(layout.bays), 7)
        self.assertEqual(len(layout.depleted_cradles), 2)
        for pack in layout.packs:
            body = model.body("part." + pack)
            self.assertAlmostEqual(float(body.mass[0]), 4)
            self.assertTrue(all(v > 0 for v in body.inertia))
        self.assertEqual(sum(bool(v) for v in data.eq_active), 13)  # 7bays+6commissioningstands

    def test_s1_physically_exchanges_packs_and_preserves_finite_energy(self):
        from engram_swarm.controllers.battery_service import BatteryService, ExchangeCommand

        model, data, bindings, layout = commissioned_cell()
        service = BatteryService(model, data, bindings, layout)
        for tick in range(500):
            service.step()
        command = ExchangeCommand("exchange-1", "C1", "pack-spare-1", "depleted-1")
        self.assertFalse(service.connector_observation("pack-spare-1")["aligned_contact"])
        self.assertFalse(service.connector_observation("pack-spare-1")["latch_active"])
        service.submit(command, 500)
        import gzip
        import json
        import os
        from pathlib import Path

        trace_dir = os.environ.get("ENGRAM_BATTERY_EVIDENCE_DIR")
        stream = None
        if trace_dir:
            Path(trace_dir).mkdir(parents=True, exist_ok=True)
            stream = gzip.open(Path(trace_dir) / "exchange-native-trace.jsonl.gz", "wt")
        maximum_height = {p: 0.0 for p in ("pack-C1", "pack-spare-1")}
        for tick in range(500, 40000):
            service.step()
            for p in maximum_height:
                maximum_height[p] = max(maximum_height[p], float(data.body("part." + p).xpos[2]))
            if stream:
                sample = service.manipulation.observe("S1")
                packs = {p.pack_id: p.energy_wh for p in service.energy.snapshot().packs}
                stream.write(
                    json.dumps(
                        {
                            "tick": service.tick,
                            "phase": service.phase,
                            "old_pack_xyz": list(map(float, data.body("part.pack-C1").xpos)),
                            "new_pack_xyz": list(map(float, data.body("part.pack-spare-1").xpos)),
                            "joint_positions": sample.joint_positions,
                            "joint_velocities": sample.joint_velocities,
                            "actuator_efforts": sample.actuator_efforts,
                            "tool_force_n": sample.tool_force_n,
                            "old_wh": packs["pack-C1"],
                            "new_wh": packs["pack-spare-1"],
                            "service_supply_wh": sum(
                                service.energy.service_snapshot()["supplied_wh"].values()
                            ),
                        },
                        allow_nan=False,
                    )
                    + "\n"
                )
            if service.status().phase in {"COMPLETED", "UNKNOWN"}:
                break
        if stream:
            stream.close()
        print("exchange status", service.status())
        self.assertTrue(all(z > 0.59 for z in maximum_height.values()))
        self.assertEqual(service.status().phase, "COMPLETED")
        self.assertTrue(service.connector_observation("pack-spare-1")["aligned_contact"])
        self.assertTrue(service.connector_observation("pack-spare-1")["latch_active"])
        self.assertFalse(service.connector_observation("pack-C1")["latch_active"])
        self.assertEqual(sum(bool(v) for v in data.eq_active), 13)
        snapshot = service.checkpoint_state()
        self.assertEqual(len(snapshot["packs"]), 10)
        self.assertEqual(snapshot["packs"]["pack-C1"]["custody"], "depleted-1")
        self.assertEqual(
            snapshot["packs"]["pack-C1"]["energy_wh"],
            snapshot["old_pack_at_isolation"]["energy_wh"],
        )
        self.assertEqual(snapshot["installed"]["C1"], "pack-spare-1")
        self.assertGreater(snapshot["service_supply_wh"], 0)
        self.assertEqual(model.nbody, service.initial_body_count)
        self.assertAlmostEqual(
            3162 - sum(p["energy_wh"] for p in snapshot["packs"].values()),
            sum(p["draw_wh"] for p in snapshot["packs"].values()),
            places=7,
        )
        self.assertGreater(snapshot["packs"]["pack-spare-1"]["draw_wh"], 0)
        self.assertGreater(snapshot["packs"]["pack-S1"]["draw_wh"], 0)
        before = service.checkpoint_state()
        service.submit(command)
        self.assertEqual(before, service.checkpoint_state())
        from dataclasses import replace
        from engram_swarm.sim.profiles import PhysicsError

        with self.assertRaisesRegex(PhysicsError, "EXECUTION_CONFLICT"):
            service.submit(replace(command, depleted_cradle="depleted-2"))
        if trace_dir:
            (Path(trace_dir) / "exchange-final-cut.json").write_text(
                json.dumps(snapshot, indent=2) + "\n"
            )

    def test_incompatible_pack_is_rejected_before_latch_or_power_changes(self):
        from dataclasses import replace
        from engram_swarm.sim.batteries import commissioned_energy_profile
        from engram_swarm.controllers.battery_service import BatteryService, ExchangeCommand
        from engram_swarm.sim.profiles import PhysicsError

        model, data, bindings, layout = commissioned_cell()
        profile = commissioned_energy_profile(model, layout)
        profile = replace(
            profile,
            packs=tuple(
                replace(p, compatibility="incompatible") if p.pack_id == "pack-spare-1" else p
                for p in profile.packs
            ),
        )
        service = BatteryService(model, data, bindings, layout, energy_profile=profile)
        for _ in range(500):
            service.step()
        before = service.checkpoint_state()
        active = data.eq_active.copy()
        with self.assertRaisesRegex(PhysicsError, "INCOMPATIBLE_PACK"):
            service.submit(ExchangeCommand("bad", "C1", "pack-spare-1", "depleted-1"))
        self.assertEqual(before, service.checkpoint_state())
        self.assertTrue((active == data.eq_active).all())

    def test_losing_installed_latch_during_postcheck_is_unknown_and_isolated(self):
        from engram_swarm.controllers.battery_service import BatteryService, ExchangeCommand
        from engram_swarm.sim.profiles import PhysicsError

        model, data, bindings, layout = commissioned_cell()
        service = BatteryService(model, data, bindings, layout)
        for _ in range(500):
            service.step()
        service.submit(ExchangeCommand("latch-loss", "C1", "pack-spare-1", "depleted-1"))
        for _ in range(35000):
            service.step()
            if service.phase in {"CONNECTED_POSTCHECK", "UNKNOWN"}:
                break
        self.assertEqual(service.phase, "CONNECTED_POSTCHECK")
        data.eq_active[model.equality("bay-latch.C1.pack-spare-1").id] = (
            0  # labeled physical fault injection
        )
        service.step()
        self.assertEqual(service.phase, "UNKNOWN")
        self.assertIn("POSTCHECK_LATCH_LOST", service.status().reason)
        self.assertIn("C1", service.checkpoint_state()["service_energy"]["isolated"])
        self.assertEqual(len(service.checkpoint_state()["packs"]), 10)
        with self.assertRaises(PhysicsError):
            service.step()
        with self.assertRaises(PhysicsError):
            service.connector_observation("pack-spare-1")

    def test_cancel_after_actual_grasp_never_becomes_success_or_creates_inventory(self):
        from engram_swarm.controllers.battery_service import BatteryService, ExchangeCommand

        model, data, bindings, layout = commissioned_cell()
        service = BatteryService(model, data, bindings, layout)
        for _ in range(500):
            service.step()
        command = ExchangeCommand("cancel", "C1", "pack-spare-1", "depleted-1")
        service.submit(command)
        for _ in range(10000):
            service.step()
            if service.phase in {"OLD_ATTACHED", "UNKNOWN"}:
                break
        self.assertEqual(service.phase, "OLD_ATTACHED")
        service.cancel("cancel")
        for _ in range(6000):
            service.step()
            if service.phase == "UNKNOWN":
                break
        self.assertEqual(service.phase, "UNKNOWN")
        self.assertEqual(len(service.checkpoint_state()["packs"]), 10)
        self.assertEqual(service.checkpoint_state()["packs"]["pack-spare-1"]["energy_wh"], 450)
        before = service.checkpoint_state()
        service.submit(command)  # lost-reply retry reconciles retained command
        self.assertEqual(before, service.checkpoint_state())
