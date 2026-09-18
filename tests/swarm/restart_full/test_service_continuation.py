"""Actual mobile exchange continuation; no gateway or database recovery claim."""

import hashlib
import copy
import json
import struct
import unittest

import numpy as np

from engram_swarm.controllers.battery_service import ExchangeCommand
from engram_swarm.sim.profiles import PhysicsError
from tests.swarm.mobile_service.test_mobile_service import make_world


class ServiceContinuationTests(unittest.TestCase):
    def servicing_world(self, desired="OLD_ATTACHED"):
        original = make_world()
        original.advance(500)
        command = ExchangeCommand("retained-service", "C1", "pack-spare-1", "depleted-1")
        original.submit_battery_exchange(command)
        for _ in range(250):
            original.advance(100)
            status = original.battery_exchange_status()
            if status.phase in {desired, "UNKNOWN", "COMPLETED"}:
                break
        self.assertEqual(status.phase, desired)
        return original, command, status

    def altered_cut(self, raw, mutate):
        size, model_size, state_size = struct.unpack("!QQQ", raw[8:32])
        manifest = json.loads(raw[32 : 32 + size])
        mutate(dict(manifest["runtime"]["value"]))
        encoded = json.dumps(
            manifest, sort_keys=True, separators=(",", ":"), allow_nan=False
        ).encode()
        return (
            raw[:8]
            + struct.pack("!QQQ", len(encoded), model_size, state_size)
            + encoded
            + raw[32 + size :]
        )

    def assert_reading(self, actual, expected):
        if isinstance(expected, dict):
            self.assertEqual(actual.keys(), expected.keys())
            for key in expected:
                self.assert_reading(actual[key], expected[key])
        elif isinstance(expected, float):
            self.assertAlmostEqual(actual, expected, delta=1e-8)
        else:
            self.assertEqual(actual, expected)

    def test_before_custody_transfer_isolation_and_exact_active_command_are_required(self):
        from engram_swarm.sim.checkpoint import export_service_world, restore_world

        original, command, status = self.servicing_world("PICK_OLD")
        raw = export_service_world(original)

        def drop_isolation(runtime):
            runtime["energy_isolation"]["value"] = []

        def foreign_command(runtime):
            mechanisms = dict(runtime["mechanisms"]["value"])
            executions = mechanisms["executions"]["value"]
            key = command.execution_id + ":alien"
            source = next(v for k, v in executions if k.endswith(":approach-clearance"))
            alien = copy.deepcopy(source)
            alien["value"]["command"]["value"]["execution_id"] = key
            executions.append([key, alien])
            mechanisms["active"]["value"].append(["C1", key])

        for mutate in (drop_isolation, foreign_command):
            altered = self.altered_cut(raw, mutate)
            with self.subTest(mutate=mutate.__name__), self.assertRaises(PhysicsError):
                restore_world(altered, hashlib.sha256(altered).digest(), make_world)
        self.assertEqual(original.submit_battery_exchange(command), status)

    def test_cancelled_service_preserves_unknown_and_original_retry(self):
        from engram_swarm.sim.checkpoint import export_service_world, restore_world

        original = make_world()
        command = ExchangeCommand("cancel-retained", "C1", "pack-spare-1", "depleted-1")
        original.submit_battery_exchange(command)
        original.advance(20)
        status = original.cancel_battery_exchange(command.execution_id)
        self.assertEqual(status.phase, "UNKNOWN")
        raw = export_service_world(original)
        restored = restore_world(raw, hashlib.sha256(raw).digest(), make_world)
        self.assertEqual(restored.submit_battery_exchange(command), status)
        self.assertEqual(restored.cancel_battery_exchange(command.execution_id), status)
        self.assertEqual(restored.energy_snapshot(), original.energy_snapshot())
        with self.assertRaisesRegex(PhysicsError, "RECOVERY_REQUIRED"):
            restored.battery_service_reading()

    def test_missing_service_references_and_journals_refuse_before_returning_world(self):
        from engram_swarm.sim.checkpoint import export_service_world, export_world, restore_world

        original, command, status = self.servicing_world()
        with self.assertRaisesRegex(PhysicsError, "SERVICE_STATE_UNSUPPORTED"):
            export_world(original)
        raw = export_service_world(original)
        size, model_size, state_size = struct.unpack("!QQQ", raw[8:32])
        for field, value in (
            ("current", None),
            ("fork_key", None),
            ("journal", []),
            ("mobile_journal", []),
            ("old_pack_at_isolation", None),
            ("replacement_before", None),
            ("accepted_tick", None),
            ("current", "retained-service:approach-clearance"),
            ("energy_isolation", {}),
            ("active", {}),
            ("attachments", {}),
            ("latest", {}),
        ):
            manifest = json.loads(raw[32 : 32 + size])
            runtime = dict(manifest["runtime"]["value"])
            state = runtime["mobile_service"]["value"]
            if field == "energy_isolation":
                runtime[field]["value"] = []
            elif field in {"active", "attachments", "latest"}:
                dict(runtime["mechanisms"]["value"])[field]["value"] = []
            else:
                state[field] = {"type": "list", "value": value} if value == [] else value
            encoded = json.dumps(
                manifest, sort_keys=True, separators=(",", ":"), allow_nan=False
            ).encode()
            altered = (
                raw[:8]
                + struct.pack("!QQQ", len(encoded), model_size, state_size)
                + encoded
                + raw[32 + size :]
            )
            with self.subTest(field=field), self.assertRaises(PhysicsError):
                restore_world(altered, hashlib.sha256(altered).digest(), make_world)
        self.assertEqual(original.submit_battery_exchange(command), status)

    def test_actual_isolated_pack_manipulation_continues_to_original_completion(self):
        original, command, status = self.servicing_world()

        from engram_swarm.sim.checkpoint import export_service_world, restore_world

        raw = export_service_world(original)
        restored = restore_world(raw, hashlib.sha256(raw).digest(), make_world)
        self.assertEqual(restored.submit_battery_exchange(command), status)
        observed = set()
        for _ in range(1000):
            self.assertEqual(restored.battery_exchange_status(), original.battery_exchange_status())
            self.assertEqual(restored.energy_snapshot(), original.energy_snapshot())
            self.assert_reading(
                restored.battery_service_reading(), original.battery_service_reading()
            )
            metadata = json.loads(original.checkpoint_state().metadata_json)["battery_service"]
            retained = json.loads(restored.checkpoint_state().metadata_json)["battery_service"]
            for field in (
                "journal",
                "mobile_journal",
                "old_pack_at_isolation",
                "replacement_before",
                "postcheck_measurements",
                "service_energy",
            ):
                self.assert_reading(retained[field], metadata[field])
            phase = (metadata["mobile_stage"], metadata["phase"])
            if phase not in observed:
                raw = export_service_world(original)
                restored = restore_world(raw, hashlib.sha256(raw).digest(), make_world)
                observed.add(phase)
                print("restored service phase", phase, "tick", original.tick, flush=True)
            for name in ("C1", "S1"):
                try:
                    reading = original.energy_observation(name)
                except PhysicsError as error:
                    self.assertEqual(error.reason, "ISOLATED_PACK_TELEMETRY_UNAVAILABLE")
                    with self.assertRaisesRegex(
                        PhysicsError, "ISOLATED_PACK_TELEMETRY_UNAVAILABLE"
                    ):
                        restored.energy_observation(name)
                else:
                    self.assertEqual(restored.energy_observation(name), reading)
            a, b = original.evaluator_snapshot(), restored.evaluator_snapshot()
            np.testing.assert_allclose(a.qpos, b.qpos, atol=1e-8, rtol=0)
            np.testing.assert_allclose(a.qvel, b.qvel, atol=1e-8, rtol=0)
            if original.battery_exchange_status().phase in {"COMPLETED", "UNKNOWN"}:
                break
            original.advance(100)
            restored.advance(100)
        self.assertEqual(restored.battery_exchange_status().phase, "COMPLETED")
        self.assertIn(("EXCHANGE", "LATCH_NEW"), observed)
        self.assertIn(("EXCHANGE", "POSTCHECK_RETURN"), observed)
        self.assertIn(("RELEASED", "COMPLETED"), observed)
        self.assertEqual(
            restored.submit_battery_exchange(command), original.battery_exchange_status()
        )
        raw = export_service_world(original)

        def drop_postcheck(runtime):
            runtime["mobile_service"]["value"]["postcheck_measurements"]["value"] = []

        def mistype_measurement(runtime):
            measurements = runtime["mobile_service"]["value"]["postcheck_measurements"]["value"]
            next(row for row in measurements if row[0] == "peak_position_m")[1] = "invalid"

        def drop_peak(runtime):
            measurements = runtime["mobile_service"]["value"]["postcheck_measurements"]
            measurements["value"] = [
                row for row in measurements["value"] if not row[0].startswith("peak_")
            ]

        def drop_return(runtime):
            measurements = runtime["mobile_service"]["value"]["postcheck_measurements"]
            measurements["value"] = [
                row for row in measurements["value"] if not row[0].startswith("return_")
            ]

        for mutate in (drop_postcheck, mistype_measurement, drop_peak, drop_return):
            altered = self.altered_cut(raw, mutate)
            with (
                self.subTest(mutate=mutate.__name__),
                self.assertRaisesRegex(PhysicsError, "SERVICE_POSTCHECK"),
            ):
                restore_world(altered, hashlib.sha256(altered).digest(), make_world)
