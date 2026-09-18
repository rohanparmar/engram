"""Original CAD stock passes from a real arm to finite forks and back."""

from dataclasses import replace
import hashlib
import json
import math
import unittest

from engram_swarm.cad.types import Pose
from engram_swarm.controllers.manipulation import ManipulationCommand, LiftCommand
from engram_swarm.controllers.transport import LoadedTransportCommand
from engram_swarm.sim import MotionCommand, World, load_profile
from engram_swarm.sim.profiles import Zone
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile
from tests.swarm.physics.test_construction import load_stock, PROFILE, SCENE, STOCK


PART = "solar-04.base"


def carrier_world(*, carrier_name="C2", target_pose=None, installed_energy=False):
    from engram_swarm.controllers.carrier import CarrierSupportTarget

    # Declared commissioning worker starts, before compilation. All 28 original
    # CAD parts, their loose-stock poses, mass and geometry remain unchanged.
    profile = load_profile(PROFILE)
    starts = {"A1": (-9.7, 8.7, -math.pi / 2), "C2": (-6.9, 9.8, math.pi)}
    profile = replace(
        profile,
        robots=tuple(
            replace(r, start_xy_m=starts[r.name][:2], start_yaw_rad=starts[r.name][2])
            if r.name in starts
            else r
            for r in profile.robots
        ),
        zones=profile.zones
        + (
            Zone("carrier-load", -7.8, 9.8, math.pi),
            Zone("carrier-delivery", -7.5, 9.8, math.pi),
            Zone("arm-back", -9.7, 9.8, -math.pi / 2),
            Zone("arm-handoff", -9.7, 9.8, 0.0),
            Zone("arm-retrieve", -9.4, 9.8, 0.0),
        ),
    )
    stock = json.loads(STOCK.read_bytes())
    stock["source_profile_sha256"] = profile.sha256
    energy = {}
    mechanisms = mechanism_profile()
    if installed_energy:
        from engram_swarm.sim.composition import (
            CARRIER_BASE_PROFILE_SHA256,
            construction_service_components,
        )

        installed = construction_service_components(bytes.fromhex(CARRIER_BASE_PROFILE_SHA256))
        mechanisms = installed["mechanisms"]
        energy = {
            key: installed[key] for key in ("battery_layout", "energy_profile", "charging_layout")
        }
    return World(
        "original-base-carrier-handoff",
        profile=profile,
        construction=load_stock(json.dumps(stock).encode()),
        mechanisms=mechanisms,
        **energy,
        loaded_single_yaw_rate_rad_s=0.08,
        stow_after_release=True,
        release_stow_part_names=(PART,),
        carrier_supports=(
            CarrierSupportTarget(
                "C2-base-support",
                carrier_name,
                PART,
                target_pose
                or Pose((0.85, 0, -0.12), (0, 0, -math.sin(math.pi / 4), math.cos(math.pi / 4))),
            ),
        ),
        static_scene_mjcf=SCENE.read_text(),
        static_scene_sha256=hashlib.sha256(SCENE.read_bytes()).hexdigest(),
    )


def finish_mechanism(world, command, expected):
    world.submit_mechanism(command)
    for _ in range(command.max_duration_ticks // 100):
        world.advance(100)
        status = world.mechanism_status(command.execution_id)
        if status.phase in {expected, "FAILED", "UNKNOWN", "STOPPED"}:
            break
    print("mechanism", world.tick, status, flush=True)
    if status.phase != expected:
        print(
            "failed handoff measurement",
            world.carrier_observation("C2"),
            world.observe("C2"),
            flush=True,
        )
        print("actual arm", world.mechanism_observation("A1"), flush=True)
        raise AssertionError(status)
    return status


def finish_transport(world, command):
    world.submit_transport(command)
    for _ in range(command.max_duration_ticks // 100):
        world.advance(100)
        status = world.transport_status(command.execution_id)
        if status.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
            break
    print("transport", world.tick, status, flush=True)
    if status.phase != "COMPLETED":
        import mujoco
        import numpy as np

        roots = {world._body_ids[name] for name in command.robot_names}
        roots.add(world._model.body("part." + command.part_name).id)
        owned = [
            g
            for g in range(world._model.ngeom)
            if world._model.body_rootid[world._model.geom_bodyid[g]] in roots
        ]
        foreign = [g for g in range(world._model.ngeom) if g not in owned and g != world._floor_id]
        closest = []
        for a in owned:
            for b in foreign:
                distance = mujoco.mj_geomDistance(world._model, world._data, a, b, 0.2, np.zeros(6))
                if distance < 0.2:
                    closest.append(
                        (float(distance), world._model.geom(a).name, world._model.geom(b).name)
                    )
        print("native nearby pairs", sorted(closest)[:20], flush=True)
        print(
            "native transport poses",
            [world.observe(name) for name in command.robot_names],
            flush=True,
        )
        raise AssertionError(status)
    return status


class CarrierBindingTests(unittest.TestCase):
    def test_parked_replacement_and_floating_destination_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "TARGET_BINDING"):
            carrier_world(carrier_name="C3")
        with self.assertRaisesRegex(ValueError, "FINITE_SUPPORT_TARGET"):
            carrier_world(target_pose=Pose((0.8, 0, 0.5)))

    def test_unobserved_cargo_cannot_move_with_forks(self):
        world = carrier_world()
        world.advance(500)
        self.assertFalse(world.carrier_observation("C2")["supported"])
        with self.assertRaisesRegex(ValueError, "CARRIER_OCCUPANCY_REQUIRED"):
            world.submit_transport(
                LoadedTransportCommand(
                    "false-carry", ("C2",), PART, "carrier-delivery", 20000, 0.05
                )
            )


class CarrierHandoffTests(unittest.TestCase):
    make_world = staticmethod(carrier_world)
    navigation_max_ticks = 15000

    def _handoff_world(self):
        world = self.make_world()
        world.advance(500)
        finish_mechanism(
            world, ManipulationCommand("load-pickup", "A1", "pickup", PART, 0, None, 15000), "HELD"
        )
        # Exactly the declared solar-04.base pickup and first two loaded legs
        # from construction-full-v10/routes.json; this test qualifies them
        # before exercising the new carrier approach and handoff.
        for zone, reverse, speed in (("arm-back", True, 0.05), ("arm-handoff", False, 0.12)):
            finish_transport(
                world, LoadedTransportCommand(zone, ("A1",), PART, zone, 30000, speed, reverse)
            )
        world.submit(
            MotionCommand(
                "carrier-approach",
                "C2",
                "navigate",
                "carrier-load",
                self.navigation_max_ticks,
                0.15,
            )
        )
        for _ in range(self.navigation_max_ticks // 100):
            world.advance(100)
            approach = world.command_status("carrier-approach")
            if approach.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
                break
        print("approach", world.tick, approach, flush=True)
        if approach.phase != "COMPLETED":
            print(
                "approach contacts",
                [
                    (c.geometry_names, c.normal_force_n)
                    for c in world.evaluator_snapshot().contacts
                    if c.normal_force_n > 0.05
                ],
                flush=True,
            )
        self.assertEqual(approach.phase, "COMPLETED", approach)
        return world

    def _loaded_world(self):
        world = self._handoff_world()
        finish_mechanism(
            world,
            ManipulationCommand("fork-place", "A1", "place", PART, 0, "C2-base-support", 15000),
            "PLACED",
        )
        reading = world.carrier_observation("C2")
        print("fork support", world.tick, reading, flush=True)
        contacts = world.evaluator_snapshot().contacts
        per_fork = {
            name: sum(c.normal_force_n for c in contacts if name in c.geometry_names)
            for name in ("C2.fork.-1", "C2.fork.1")
        }
        print("actual fork contact forces", per_fork, flush=True)
        self.assertTrue(all(force > 6 for force in per_fork.values()))
        self.assertTrue(reading["supported"])
        self.assertGreater(reading["support_force_n"], 32)
        for robot in ("A1", "C2"):
            self.assertIsNone(world.mechanism_observation(robot).attached_part_name)
        for robot in ("A1", "L1"):
            self.assertFalse(
                world._data.eq_active[world._model.equality(f"lift-connector.{robot}.{PART}.0").id]
            )
        with self.assertRaisesRegex(ValueError, "CARRIER_CARGO_OR_HANDOFF_ACTIVE"):
            world.submit(MotionCommand("unbound-drive", "C2", "hold", None, 1000, 0))
        with self.assertRaisesRegex(ValueError, "CARRIER_CARGO_OR_HANDOFF_ACTIVE"):
            world.submit_mechanism(LiftCommand("unbound-lift", "C2", 0.2, 1000))
        return world

    def test_original_base_loads_on_forks_is_carried_and_retrieved_without_attachment(self):
        world = self._loaded_world()
        before = world.observe("C2").pose.x_m
        command = LoadedTransportCommand(
            "carrier-travel", ("C2",), PART, "carrier-delivery", 20000, 0.03, True
        )
        world.submit_transport(command)
        for _ in range(200):
            world.advance(100)
            status = world.transport_status(command.execution_id)
            if status.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
                break
        self.assertEqual(status.phase, "COMPLETED", status)
        self.assertGreater(world.observe("C2").pose.x_m, before + 0.15)
        print("actual carry", status, before, world.observe("C2").pose.x_m, flush=True)
        self.assertTrue(world.carrier_observation("C2")["supported"])
        self.assertEqual(world.submit_transport(command), status)
        # The carrier departs away from the supplying arm. The empty arm then
        # follows through actual bounded base motion to retrieve the same part.
        world.submit(
            MotionCommand(
                "arm-follow", "A1", "navigate", "arm-retrieve", self.navigation_max_ticks, 0.12
            )
        )
        for _ in range(self.navigation_max_ticks // 100):
            world.advance(100)
            follow = world.command_status("arm-follow")
            if follow.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
                break
        print("empty arm follow", world.tick, follow, flush=True)
        self.assertEqual(follow.phase, "COMPLETED", follow)
        finish_mechanism(
            world,
            ManipulationCommand("unload-pickup", "A1", "pickup", PART, 0, None, 15000),
            "HELD",
        )
        self.assertFalse(world.carrier_observation("C2")["supported"])
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, PART)
        self.assertFalse(world.carrier_observation("C2")["occupied"])
        original = world.mechanism_status("fork-place")
        self.assertEqual(
            world.submit_mechanism(
                ManipulationCommand("fork-place", "A1", "place", PART, 0, "C2-base-support", 15000)
            ),
            original,
        )
        self.assertFalse(world.carrier_observation("C2")["occupied"])

    def test_actual_recipient_motion_during_handoff_retains_held_cargo_and_unknown(self):
        world = self._handoff_world()
        command = ManipulationCommand(
            "moving-fork-place", "A1", "place", PART, 0, "C2-base-support", 15000
        )
        world.submit_mechanism(command)
        world.advance(100)
        body = world._model.body("C2.base").id
        world._data.xfrc_applied[body, :3] = (1000, 0, 0)
        for _ in range(200):
            world.advance()
            status = world.mechanism_status(command.execution_id)
            if status.phase == "UNKNOWN":
                break
        world._data.xfrc_applied[body, :3] = 0
        print("actual moving recipient", world.tick, status, world.observe("C2"), flush=True)
        self.assertEqual(status.phase, "UNKNOWN")
        self.assertEqual(status.reason, "CARRIER_HANDOFF_MOVED")
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, PART)
        self.assertTrue(world.carrier_observation("C2")["occupied"])
        self.assertEqual(world.submit_mechanism(command), status)
        self.assertEqual(world.cancel_mechanism(command.execution_id), status)
        with self.assertRaisesRegex(ValueError, "CARRIER_CARGO_OR_HANDOFF_ACTIVE"):
            world.submit(MotionCommand("escape-handoff", "C2", "hold", None, 1000, 0))

    def _force_fault(self, force, reason, *, preload_ticks=0, ramp_ticks=1):
        import numpy as np

        world = self._loaded_world()
        command = LoadedTransportCommand(
            "fault-carry", ("C2",), PART, "carrier-delivery", 20000, 0.03, True
        )
        world.submit_transport(command)
        world.advance(100)
        self.assertEqual(world.transport_status(command.execution_id).phase, "STARTED")
        # Explicit native fault: external force changes actual dynamics, rather
        # than changing observed support, poses, contacts, or controller results.
        body = world._model.body("part." + PART).id
        if preload_ticks:
            world._data.xfrc_applied[body, :3] = (0, 0, force[2])
            world.advance(preload_ticks)
            self.assertEqual(world.transport_status(command.execution_id).phase, "STARTED")
            self.assertTrue(world.carrier_observation("C2")["supported"])
            print("actual settled fault preload", world.carrier_observation("C2"), flush=True)
        for index in range(200):
            ratio = min(1, (index + 1) / ramp_ticks)
            world._data.xfrc_applied[body, :3] = (force[0] * ratio, force[1] * ratio, force[2])
            world.advance()
            status = world.transport_status(command.execution_id)
            if status.phase == "UNKNOWN":
                break
        print(
            "actual force fault",
            force,
            world.tick,
            status,
            world.carrier_observation("C2"),
            flush=True,
        )
        world._data.xfrc_applied[body, :3] = 0
        self.assertEqual(status.phase, "UNKNOWN", status)
        self.assertEqual(status.reason, reason)
        self.assertEqual(world.submit_transport(command), status)
        self.assertEqual(world.cancel_transport(command.execution_id), status)
        np.testing.assert_array_equal(world._data.ctrl[list(world._actuators["C2"])], 0)
        self.assertTrue(world.carrier_observation("C2")["occupied"])
        with self.assertRaisesRegex(ValueError, "LOADED_TRANSPORT_ACTIVE"):
            world.submit(MotionCommand("escape-unknown", "C2", "hold", None, 1000, 0))

    def test_actual_upward_force_loses_support_and_retains_unknown_occupancy(self):
        self._force_fault((0, 0, 300), "CARRIER_SUPPORT_LOST")

    def test_actual_lateral_force_slips_cargo_and_stops_the_drive(self):
        # Abrupt lateral impulses unload the forks first. Settle a downward
        # fault preload, then ramp lateral force to isolate supported sliding.
        self._force_fault((180, 0, -100), "CARRIER_CARGO_SLIP", preload_ticks=100, ramp_ticks=50)

    def test_actual_downward_force_exceeds_measured_carrier_capacity(self):
        self._force_fault((0, 0, -350), "CARRIER_OVERLOAD")
