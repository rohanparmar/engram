"""Native mobile service; no compile-time recipient anchor."""

import hashlib
from pathlib import Path
import unittest
from engram_swarm.sim.batteries import MobileBatteryLayout
from engram_swarm.sim.mechanisms import Mechanisms
from engram_swarm.sim.world import World

ROOT = Path(__file__).resolve().parents[3]


def layout(version="v2"):
    raw = (ROOT / f"demo/swarm/battery/mobile-service-{version}.json").read_bytes()
    return MobileBatteryLayout.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())


def make_world(version="v2"):
    selected = layout(version)
    raw = (ROOT / "demo/swarm/robots/mechanisms-v1.json").read_bytes()
    return World(
        "mobile-service",
        profile=selected.world_profile(),
        mechanisms=Mechanisms.load(
            raw, expected_sha256=selected.configuration["mechanism_profile_sha256"]
        ),
        battery_layout=selected,
    )


class MobileServiceTests(unittest.TestCase):
    def test_seven_packs_are_body_mounted_and_recipient_stand_starts_inactive(self):
        world = make_world("v1")
        state = world.checkpoint_state()
        import mujoco

        model = mujoco.MjModel.from_binary_path("mobile.mjb", {"mobile.mjb": state.model_mjb})
        self.assertGreaterEqual(model.joint("C1.free").id, 0)
        self.assertEqual(model.eq_active0[model.equality("C1.service-stand").id], 0)
        for name in ("C1", "C2", "C3", "A1", "L1", "I1", "S1"):
            self.assertEqual(
                model.site("bay-connector." + name).bodyid[0], model.body(name + ".base").id
            )
            self.assertEqual(model.body("part.pack-" + name).mass[0], 4)
        self.assertEqual(sum(model.eq_active0), 7)

    def test_mobile_recipient_exchanges_then_departs_under_replacement_power(self):
        from engram_swarm.controllers.battery_service import ExchangeCommand

        world = make_world()
        world.advance(500)
        command = ExchangeCommand("mobile-exchange-1", "C1", "pack-spare-1", "depleted-1")
        world.submit_battery_exchange(command)
        from dataclasses import asdict
        import gzip
        import json
        import os

        directory = os.environ.get("ENGRAM_MOBILE_SERVICE_EVIDENCE_DIR")
        stream = None
        if directory:
            Path(directory).mkdir(parents=True, exist_ok=True)
            stream = gzip.open(Path(directory) / "mobile-exchange.jsonl.gz", "wt")
            self.addCleanup(stream.close)
        last, maximum_height = None, {"part.pack-C1": 0.0, "part.pack-spare-1": 0.0}
        for _ in range(100001):
            world.advance()
            status = world.battery_exchange_status()
            if world.tick % 10 == 0 or status.phase != last:
                poses = {
                    p.body_name: asdict(p.pose)
                    for p in world.presentation_poses()
                    if p.body_name in maximum_height
                }
                for name, pose in poses.items():
                    maximum_height[name] = max(maximum_height[name], pose["z_m"])
                if stream:
                    stream.write(
                        json.dumps(
                            {
                                "tick": world.tick,
                                "status": asdict(status),
                                "recipient": asdict(world.observe("C1")),
                                "pack_poses": poses,
                                "service": world.battery_service_observation(),
                                "mechanism": asdict(world.mechanism_observation("S1")),
                                "energy": asdict(world.energy_snapshot()),
                            },
                            allow_nan=False,
                        )
                        + "\n"
                    )
            if status.phase != last:
                print("phase", status, flush=True)
                last = status.phase
            if status.phase in {"COMPLETED", "UNKNOWN"}:
                break
        if stream:
            stream.close()
        print("mobile exchange", status, world.battery_service_observation())
        self.assertEqual(status.phase, "COMPLETED", status.reason)
        self.assertLess(world.observe("C1").pose.x_m, 0.8)
        self.assertEqual(world.submit_battery_exchange(command), status)
        self.assertTrue(all(height > 0.65 for height in maximum_height.values()), maximum_height)
        observation = world.battery_service_observation()
        self.assertFalse(observation["stand"]["latch_active"])
        self.assertEqual(observation["stand"]["support_force_n"], 0)
        self.assertTrue(observation["replacement_pack"]["aligned_contact"])
        cut = world.checkpoint_state()
        state = json.loads(cut.metadata_json)["battery_service"]
        self.assertEqual(len(state["packs"]), 10)
        self.assertEqual(state["packs"]["pack-C1"]["custody"], "depleted-1")
        self.assertEqual(
            state["packs"]["pack-C1"]["energy_wh"], state["old_pack_at_isolation"]["energy_wh"]
        )
        self.assertEqual(state["installed"]["C1"], "pack-spare-1")
        self.assertGreater(state["packs"]["pack-spare-1"]["draw_wh"], 0)
        self.assertGreater(state["service_energy"]["stand_supplied_wh"], 0)
        self.assertGreater(state["service_supply_wh"], 0)
        self.assertAlmostEqual(
            3162 - sum(p["energy_wh"] for p in state["packs"].values()),
            sum(p["draw_wh"] for p in state["packs"].values()),
            places=7,
        )
        if directory:
            Path(directory, "final-cut.json").write_bytes(cut.metadata_json)
            Path(directory, "model.mjb").write_bytes(cut.model_mjb)
        print(
            "accounting",
            state["packs"]["pack-C1"],
            state["service_energy"],
            "maximum_pack_height_m",
            maximum_height,
        )

    def test_incompatible_inventory_is_rejected_before_any_mobile_motion(self):
        from dataclasses import replace
        from engram_swarm.controllers.battery_service import ExchangeCommand
        from engram_swarm.sim.profiles import PhysicsError

        world = make_world()
        # Explicit operator fault fixture: replacement electrical compatibility,
        # not a model-controlled value or a successful service substitution.
        world._energy._specs["pack-spare-1"] = replace(
            world._energy._specs["pack-spare-1"], compatibility="incompatible-test-pack"
        )
        with self.assertRaisesRegex(PhysicsError, "INCOMPATIBLE_PACK"):
            world.submit_battery_exchange(
                ExchangeCommand("bad", "C1", "pack-spare-1", "depleted-1")
            )
        self.assertEqual(world.tick, 0)
        self.assertEqual(world._manipulation.executions, {})

    def test_cancel_before_stand_holds_resources_and_never_consumes_spare(self):
        from engram_swarm.controllers.battery_service import ExchangeCommand

        world = make_world()
        command = ExchangeCommand("cancel-before-stand", "C1", "pack-spare-1", "depleted-1")
        world.submit_battery_exchange(command)
        world.advance(20)
        status = world.cancel_battery_exchange(command.execution_id)
        self.assertEqual(status.phase, "UNKNOWN")
        self.assertEqual(world.submit_battery_exchange(command), status)
        self.assertEqual(
            next(p for p in world.energy_snapshot().packs if p.pack_id == "pack-spare-1").energy_wh,
            450,
        )

    def test_lost_latch_or_physical_contact_cannot_pass_postcheck(self):
        import mujoco
        from engram_swarm.controllers.battery_service import ExchangeCommand

        for fault in ("latch", "contact"):
            with self.subTest(fault=fault):
                world = make_world()
                world.advance(500)
                command = ExchangeCommand("postcheck-" + fault, "C1", "pack-spare-1", "depleted-1")
                world.submit_battery_exchange(command)
                for _ in range(40000):
                    world.advance()
                    if world.battery_exchange_status().phase in {"CONNECTED_POSTCHECK", "UNKNOWN"}:
                        break
                self.assertEqual(world.battery_exchange_status().phase, "CONNECTED_POSTCHECK")
                # Audited test-only native fault; no runtime model setter exists.
                if fault == "latch":
                    world._data.eq_active[world._model.equality("bay-latch.C1.pack-spare-1").id] = 0
                else:
                    world._model.geom_pos[world._model.geom("bay-bracket.C1").id, 1] -= 0.02
                mujoco.mj_forward(world._model, world._data)
                world.advance()
                status = world.battery_exchange_status()
                self.assertEqual(status.phase, "UNKNOWN")
                self.assertIn("POSTCHECK_LATCH_LOST", status.reason)
                self.assertEqual(world.submit_battery_exchange(command), status)
                self.assertEqual(len(world.energy_snapshot().packs), 10)

    def test_lost_stand_contact_during_clearance_cannot_complete(self):
        import mujoco
        from engram_swarm.controllers.battery_service import ExchangeCommand

        world = make_world()
        world.advance(500)
        command = ExchangeCommand("clearance-contact", "C1", "pack-spare-1", "depleted-1")
        world.submit_battery_exchange(command)
        for _ in range(40000):
            world.advance()
            if world.battery_service_observation()["status"]["phase"] == "DEPARTURE_CLEARANCE":
                break
        self.assertEqual(world.battery_exchange_status().phase, "DEPARTURE_CLEARANCE")
        self.assertTrue(world.battery_service_observation()["stand"]["latch_active"])
        # Native test-only contact loss while the connector equality remains active.
        for name in ("service-stand-support", "service-stand-support-right"):
            world._model.geom_pos[world._model.geom(name).id, 2] -= 0.03
        mujoco.mj_forward(world._model, world._data)
        self.assertFalse(world.battery_service_observation()["stand"]["ready"])
        world.advance()
        status = world.battery_exchange_status()
        self.assertEqual(status.phase, "UNKNOWN")
        self.assertIn("SERVICE_STAND_LOST", status.reason)
        self.assertEqual(world.submit_battery_exchange(command), status)
        self.assertEqual(len(world.energy_snapshot().packs), 10)

    def test_interrupted_old_pack_handling_never_consumes_replacement(self):
        import json
        from engram_swarm.controllers.battery_service import ExchangeCommand

        world = make_world()
        world.advance(500)
        command = ExchangeCommand("interrupt-held", "C1", "pack-spare-1", "depleted-1")
        world.submit_battery_exchange(command)
        for _ in range(25000):
            world.advance()
            if world.battery_exchange_status().phase in {"OLD_ATTACHED", "UNKNOWN"}:
                break
        self.assertEqual(world.battery_exchange_status().phase, "OLD_ATTACHED")
        world.cancel_battery_exchange(command.execution_id)
        for _ in range(8000):
            world.advance()
            if world.battery_exchange_status().phase == "UNKNOWN":
                break
        status = world.battery_exchange_status()
        self.assertEqual(status.phase, "UNKNOWN")
        self.assertEqual(world.submit_battery_exchange(command), status)
        state = json.loads(world.checkpoint_state().metadata_json)["battery_service"]
        self.assertEqual(state["packs"]["pack-spare-1"]["energy_wh"], 450)
        self.assertEqual(
            state["packs"]["pack-C1"]["energy_wh"], state["old_pack_at_isolation"]["energy_wh"]
        )
        self.assertEqual(len(state["packs"]), 10)
