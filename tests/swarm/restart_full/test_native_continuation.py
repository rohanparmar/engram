"""New private native cuts continue real physics; no gateway/DB restore claim."""

import hashlib
import json
import struct
import unittest

import mujoco
import numpy as np

from engram_swarm.sim import MotionCommand, PhysicsError, World
from engram_swarm.sim.composition import (
    CARRIER_BALANCED_PROFILE_SHA256,
    construction_service_components,
)
from engram_swarm.sim.wear import ModuleSpec, WearProfile
from engram_swarm.controllers.manipulation import ManipulationCommand
from engram_swarm.controllers.transport import LoadedTransportCommand


def commissioned_world():
    return World(
        "native-continuation-component",
        **construction_service_components(bytes.fromhex(CARRIER_BALANCED_PROFILE_SHA256)),
        wear_profile=WearProfile(
            "continuation-wear.v1",
            (
                ModuleSpec(
                    "C1.drive", "C1", ("C1.wheel.left", "C1.wheel.right"), 0.1, 0.0001, 2, 0.5
                ),
            ),
        ),
    )


class NativeContinuationTests(unittest.TestCase):
    def test_actual_docking_state_refuses_without_losing_original_command(self):
        from engram_swarm.sim.checkpoint import export_world
        from engram_swarm.controllers.docking import DockCommand
        from tests.swarm.charging.test_world import setup

        world = setup()
        command = DockCommand("unfinished-dock", "C1", "dock-1", 5000, 0.1, 0.9)
        world.submit_dock(command)
        world.advance(2000)
        before = world.dock_status(command.execution_id)
        self.assertEqual(before.phase, "CHARGING")
        with self.assertRaisesRegex(PhysicsError, "DOCKING_STATE_UNSUPPORTED"):
            export_world(world)
        self.assertEqual(world.submit_dock(command), before)
        self.assertEqual(world.tick, 2000)

    def test_sensor_configuration_cannot_change_during_continuation(self):
        from engram_swarm.sim.checkpoint import export_world, restore_world

        raw = export_world(World("sensor-refusal", proximity_self_filter=False))
        with self.assertRaisesRegex(PhysicsError, "INCOMPATIBLE_CONFIGURATION"):
            restore_world(
                raw,
                hashlib.sha256(raw).digest(),
                lambda: World("sensor-refusal", proximity_self_filter=True),
            )

    def test_installed_pack_mapping_cannot_rewrite_energy_parameters(self):
        from engram_swarm.sim.checkpoint import export_world, restore_world

        raw = export_world(commissioned_world())
        size, model_size, state_size = struct.unpack("!QQQ", raw[8:32])
        manifest = json.loads(raw[32 : 32 + size])
        energy = dict(manifest["runtime"]["value"])["energy"]
        robots = dict(energy["value"])["_robots"]
        robots["value"][0][1]["value"]["idle_w"] = 0.0
        encoded = json.dumps(
            manifest, sort_keys=True, separators=(",", ":"), allow_nan=False
        ).encode()
        altered = (
            raw[:8]
            + struct.pack("!QQQ", len(encoded), model_size, state_size)
            + encoded
            + raw[32 + size :]
        )
        with self.assertRaisesRegex(PhysicsError, "INSTALLED_PACK_STATE"):
            restore_world(altered, hashlib.sha256(altered).digest(), commissioned_world)

    def test_typed_command_payload_cannot_replace_controller_history(self):
        from engram_swarm.sim.checkpoint import export_world, restore_world

        raw = export_world(World("history-type-refusal"))
        size, model_size, state_size = struct.unpack("!QQQ", raw[8:32])
        manifest = json.loads(raw[32 : 32 + size])
        commands = next(row[1] for row in manifest["runtime"]["value"] if row[0] == "commands")
        commands["value"].append(
            [
                "forged",
                {
                    "type": "engram_swarm.sim.controllers.MotionCommand",
                    "value": {
                        "execution_id": "forged",
                        "robot_name": "C1",
                        "kind": "hold",
                        "zone_name": None,
                        "max_duration_ticks": 1000,
                        "max_speed_m_s": 0,
                    },
                },
            ]
        )
        encoded = json.dumps(
            manifest, sort_keys=True, separators=(",", ":"), allow_nan=False
        ).encode()
        altered = (
            raw[:8]
            + struct.pack("!QQQ", len(encoded), model_size, state_size)
            + encoded
            + raw[32 + size :]
        )
        with self.assertRaisesRegex(PhysicsError, "COMMAND_STATE"):
            restore_world(
                altered, hashlib.sha256(altered).digest(), lambda: World("history-type-refusal")
            )

    def test_corruption_old_format_and_wrong_constructor_never_return_a_world(self):
        from engram_swarm.sim.checkpoint import export_world, restore_world

        raw = export_world(World("refusal-source"))
        digest = hashlib.sha256(raw).digest()
        with self.assertRaisesRegex(PhysicsError, "CUT_HASH"):
            restore_world(
                raw[:-1] + bytes([raw[-1] ^ 1]), digest, lambda: self.fail("constructor ran")
            )
        for corrupted, reason in (
            (raw[:-1], "CUT_LENGTHS"),
            (b"EGSWCUT1" + raw[8:], "CUT_VERSION"),
        ):
            with self.subTest(reason=reason), self.assertRaisesRegex(PhysicsError, reason):
                restore_world(
                    corrupted,
                    hashlib.sha256(corrupted).digest(),
                    lambda: self.fail("constructor ran"),
                )
        with self.assertRaisesRegex(PhysicsError, "INCOMPATIBLE_CONFIGURATION"):
            restore_world(raw, digest, lambda: World("different-run"))

    def test_incomplete_or_incompatible_manifest_and_nonfinite_state_refuse(self):
        from engram_swarm.sim.checkpoint import export_world, restore_world

        raw = export_world(World("manifest-refusal"))
        size, model_size, state_size = struct.unpack("!QQQ", raw[8:32])
        for fault in ("version", "source", "runtime", "oversized_tick"):
            manifest = json.loads(raw[32 : 32 + size])
            if fault == "runtime":
                manifest["runtime"]["value"] = [
                    row for row in manifest["runtime"]["value"] if row[0] != "commands"
                ]
            elif fault == "oversized_tick":
                next(row for row in manifest["runtime"]["value"] if row[0] == "tick")[1] = 10**1000
            else:
                manifest[fault] = "incompatible"
            encoded = json.dumps(
                manifest, sort_keys=True, separators=(",", ":"), allow_nan=False
            ).encode()
            altered = (
                raw[:8]
                + struct.pack("!QQQ", len(encoded), model_size, state_size)
                + encoded
                + raw[32 + size :]
            )
            with self.subTest(fault=fault), self.assertRaises(PhysicsError):
                restore_world(
                    altered, hashlib.sha256(altered).digest(), lambda: World("manifest-refusal")
                )
        altered = raw[:-8] + struct.pack("<d", float("nan"))
        with self.assertRaisesRegex(PhysicsError, "NONFINITE_STATE"):
            restore_world(
                altered, hashlib.sha256(altered).digest(), lambda: World("manifest-refusal")
            )

    def test_unfinished_manipulation_and_service_refuse_without_advancing(self):
        from engram_swarm.sim.checkpoint import export_world
        from engram_swarm.controllers.battery_service import ExchangeCommand
        from tests.swarm.mobile_service.test_mobile_service import make_world

        world = commissioned_world()
        world.advance(500)
        world.submit_mechanism(
            ManipulationCommand(
                "unfinished-pickup", "A1", "pickup", "solar-04.base", 0, None, 15000
            )
        )
        before = world.mechanism_status("unfinished-pickup")
        with self.assertRaisesRegex(PhysicsError, "MANIPULATION_IN_FLIGHT_UNSUPPORTED"):
            export_world(world)
        self.assertEqual(world.mechanism_status("unfinished-pickup"), before)
        self.assertEqual(world.tick, 500)
        service = make_world()
        service.advance(500)
        service.submit_battery_exchange(
            ExchangeCommand("unfinished-service", "C1", "pack-spare-1", "depleted-1")
        )
        before = service.battery_exchange_status()
        with self.assertRaisesRegex(PhysicsError, "SERVICE_STATE_UNSUPPORTED"):
            export_world(service)
        self.assertEqual(service.battery_exchange_status(), before)
        self.assertEqual(service.tick, 500)

    def test_external_callback_cannot_be_omitted_from_a_cut(self):
        from engram_swarm.sim.checkpoint import export_world

        world = World("callback-refusal")
        original = mujoco.get_mjcb_control()
        try:
            mujoco.set_mjcb_control(lambda model, data: None)
            with self.assertRaisesRegex(PhysicsError, "CALLBACKS_UNSUPPORTED"):
                export_world(world)
        finally:
            mujoco.set_mjcb_control(original)

    def test_foreign_model_with_matching_dimensions_is_refused(self):
        from engram_swarm.sim.checkpoint import export_world, restore_world

        raw = export_world(World("model-negative"))
        manifest_size, model_size, state_size = struct.unpack("!QQQ", raw[8:32])
        start = 32 + manifest_size
        model = mujoco.MjModel.from_binary_path(
            "fault.mjb", {"fault.mjb": raw[start : start + model_size]}
        )
        model.body_mass[1] *= 2  # Explicit retained-binary corruption, never a World command.
        altered = np.empty(mujoco.mj_sizeModel(model), dtype=np.uint8)
        mujoco.mj_saveModel(model, buffer=altered)
        broken = raw[:8] + struct.pack("!QQQ", manifest_size, len(altered), state_size)
        broken += raw[32:start] + altered.tobytes() + raw[start + model_size :]
        with self.assertRaisesRegex(PhysicsError, "MODEL_CONFIGURATION"):
            restore_world(broken, hashlib.sha256(broken).digest(), lambda: World("model-negative"))

    def assert_continuation(self, original, restored):
        self.assertEqual(original.tick, restored.tick)
        np.testing.assert_allclose(
            original.evaluator_snapshot().qpos,
            restored.evaluator_snapshot().qpos,
            rtol=0,
            atol=1e-8,
        )
        np.testing.assert_allclose(
            original.evaluator_snapshot().qvel,
            restored.evaluator_snapshot().qvel,
            rtol=0,
            atol=1e-8,
        )
        self.assertEqual(original.energy_snapshot(), restored.energy_snapshot())
        self.assertEqual(
            original.wear_observation("C1.drive"), restored.wear_observation("C1.drive")
        )
        for robot in ("A1", "C1", "C2"):
            self.assertEqual(original.energy_observation(robot), restored.energy_observation(robot))

    def test_resting_installed_energy_wear_and_original_retry_continue(self):
        original = commissioned_world()
        command = MotionCommand("retained-hold", "C1", "hold", None, 1000, 0)
        original.submit(command)
        original.advance(600)
        self.assertEqual(original.command_status(command.execution_id).phase, "COMPLETED")
        from engram_swarm.sim.checkpoint import export_world, restore_world

        raw = export_world(original)
        restored = restore_world(raw, hashlib.sha256(raw).digest(), commissioned_world)
        self.assert_continuation(original, restored)
        self.assertEqual(restored.submit(command), original.command_status(command.execution_id))
        original.advance(100)
        restored.advance(100)
        self.assert_continuation(original, restored)

    def test_actual_held_original_part_continues_loaded_command_with_same_retry(self):
        from engram_swarm.sim.checkpoint import export_world, restore_world

        original = commissioned_world()
        original.advance(500)
        pickup = ManipulationCommand(
            "original-pickup", "A1", "pickup", "solar-04.base", 0, None, 15000
        )
        original.submit_mechanism(pickup)
        for _ in range(150):
            original.advance(100)
            if original.mechanism_status(pickup.execution_id).phase in {
                "HELD",
                "FAILED",
                "UNKNOWN",
            }:
                break
        self.assertEqual(original.mechanism_status(pickup.execution_id).phase, "HELD")
        carry = LoadedTransportCommand(
            "original-carry", ("A1",), "solar-04.base", "arm-back", 30000, 0.05, True
        )
        original.submit_transport(carry)
        original.advance(500)
        raw = export_world(original)
        restored = restore_world(raw, hashlib.sha256(raw).digest(), commissioned_world)
        self.assert_continuation(original, restored)
        self.assertEqual(
            restored.submit_mechanism(pickup), original.mechanism_status(pickup.execution_id)
        )
        self.assertEqual(
            restored.submit_transport(carry), original.transport_status(carry.execution_id)
        )
        for _ in range(300):
            original.advance(100)
            restored.advance(100)
            self.assertEqual(
                restored.transport_status(carry.execution_id),
                original.transport_status(carry.execution_id),
            )
            self.assert_continuation(original, restored)
            self.assertEqual(
                restored.mechanism_observation("A1").attached_part_name, "solar-04.base"
            )
            if original.transport_status(carry.execution_id).phase in {
                "COMPLETED",
                "FAILED",
                "UNKNOWN",
            }:
                break
        self.assertEqual(restored.transport_status(carry.execution_id).phase, "COMPLETED")
