"""Original loose panel carried by two real wheeled arms, without pose writes."""

from dataclasses import replace
import hashlib
import json
import math
import unittest
import xml.etree.ElementTree as ET

import numpy as np

from engram_swarm.cad.types import Pose
from engram_swarm.controllers.manipulation import CooperativeManipulationCommand, SupportTarget
from engram_swarm.sim import World, load_profile
from engram_swarm.sim.profiles import Zone, Obstacle
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile
from tests.swarm.physics.test_construction import load_stock, PROFILE, SCENE, STOCK


def transport_world(
    obstructed=False, extra_zones=(), extra_targets=(), combined=False, mechanisms=None
):
    components = {}
    if combined:
        from engram_swarm.sim.composition import construction_service_components, PROFILE_SHA256

        components = construction_service_components(bytes.fromhex(PROFILE_SHA256))
    profile = components.get("profile", load_profile(PROFILE))
    starts = {"A1": (-12.9, 2.6), "L1": (-11.7, 2.6)}
    profile = replace(
        profile,
        robots=tuple(
            replace(r, start_xy_m=starts[r.name], start_yaw_rad=math.pi / 2)
            if r.name in starts
            else r
            for r in profile.robots
        ),
        zones=tuple(z for z in profile.zones if z.name != "stock-retreat")
        + (Zone("stock-retreat", -12.3, 1.6, math.pi / 2),)
        + extra_zones,
    )
    scene = SCENE.read_text()
    if obstructed:
        obstacle = Obstacle("loaded-aisle-blocker", (-12.3, 2.7, 0.24), (0.06, 0.04, 0.05))
        profile = replace(profile, obstacles=profile.obstacles + (obstacle,))
        root = ET.fromstring(scene)
        ET.SubElement(
            root.find("worldbody"),
            "geom",
            name=obstacle.name,
            type="box",
            pos="-12.3 2.7 .24",
            size=".06 .04 .05",
            rgba=".8 .2 .2 1",
        )
        scene = ET.tostring(root, encoding="unicode")
    stock = json.loads(STOCK.read_bytes())
    stock["static_scene_sha256"] = hashlib.sha256(scene.encode()).hexdigest()
    stock["source_profile_sha256"] = profile.sha256
    return World(
        "loaded-panel",
        **{
            key: components[key]
            for key in ("battery_layout", "energy_profile", "charging_layout")
            if key in components
        },
        profile=profile,
        construction=load_stock(json.dumps(stock).encode()),
        mechanisms=mechanisms or mechanism_profile(),
        support_targets=(
            SupportTarget("retreat-stage", "solar-01.panel", Pose((-12.3, 2.5, 0)), "floor"),
        )
        + extra_targets,
        static_scene_mjcf=scene,
        static_scene_sha256=hashlib.sha256(scene.encode()).hexdigest(),
    )


class LoadedTransportTests(unittest.TestCase):
    def test_original_panel_retreats_on_two_bounded_drives_then_is_physically_placed(self):
        from engram_swarm.controllers.transport import LoadedTransportCommand
        from engram_swarm.sim import MotionCommand

        native = transport_world()
        native.advance(500)
        for name in ("A1", "L1"):
            native.submit(MotionCommand("prior-" + name, name, "hold", None, 1000, 0))
        native.advance(500)
        for name in ("A1", "L1"):
            self.assertEqual(native.command_status("prior-" + name).phase, "COMPLETED")
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 14000
            )
        )
        for _ in range(140):
            native.advance(100)
            if native.mechanism_status("pair").phase in {"HELD", "FAILED", "UNKNOWN"}:
                break
        self.assertEqual(native.mechanism_status("pair").phase, "HELD")
        command = LoadedTransportCommand(
            "retreat", ("A1", "L1"), "solar-01.panel", "stock-retreat", 20000, 0.1, True
        )
        native.submit_transport(command)
        for _ in range(200):
            native.advance(100)
            status = native.transport_status("retreat")
            if status.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
                break
        print("loaded transport", status, native.observe("A1"), native.observe("L1"))
        self.assertEqual(status.phase, "COMPLETED")
        self.assertEqual(native.submit_transport(command), status)
        for name in command.robot_names:
            self.assertEqual(native.observe(name).execution_id, command.execution_id)
        # A later admission replaces both participants' correlation. An exact
        # historical retry must not make the prior execution current again.
        second = replace(command, execution_id="cancelled-retreat")
        native.submit_transport(second)
        self.assertEqual(native.submit_transport(command), status)
        native.cancel_transport(second.execution_id)
        for _ in range(20):
            native.advance(50)
            if native.transport_status(second.execution_id).phase == "STOPPED":
                break
        self.assertEqual(native.transport_status(second.execution_id).phase, "STOPPED")
        for name in command.robot_names:
            self.assertEqual(native.observe(name).execution_id, second.execution_id)
        panel = next(
            p.pose for p in native.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        self.assertAlmostEqual(panel.y_m, 2.5, delta=0.06)
        self.assertGreater(panel.z_m, 0.18)
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "place", ("A1", "L1"), "place", "solar-01.panel", (0, 1), "retreat-stage", 14000
            )
        )
        for _ in range(140):
            native.advance(100)
            if native.mechanism_status("place").phase in {"PLACED", "FAILED", "UNKNOWN"}:
                break
        self.assertEqual(native.mechanism_status("place").phase, "PLACED")
        panel = next(
            p.pose for p in native.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        self.assertAlmostEqual(panel.y_m, 2.5, delta=0.02)
        self.assertAlmostEqual(panel.z_m, 0, delta=0.02)
        self.assertTrue(
            all(
                native.mechanism_observation(name).attached_part_name is None
                for name in ("A1", "L1")
            )
        )
        for name in command.robot_names:
            later = MotionCommand("later-" + name, name, "hold", None, 1000, 0)
            native.submit(later)
            native.submit_transport(command)
            native.submit_transport(second)
            self.assertEqual(native.observe(name).execution_id, later.execution_id)
        native.advance(500)
        for name in command.robot_names:
            self.assertEqual(native.command_status("later-" + name).phase, "COMPLETED")
            self.assertEqual(native.observe(name).execution_id, "later-" + name)

    def _moving_pair(self, obstructed=False):
        from engram_swarm.controllers.transport import LoadedTransportCommand

        native = transport_world(obstructed)
        native.advance(500)
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 14000
            )
        )
        for _ in range(140):
            native.advance(100)
            if native.mechanism_status("pair").phase in {"HELD", "FAILED", "UNKNOWN"}:
                break
        self.assertEqual(native.mechanism_status("pair").phase, "HELD")
        command = LoadedTransportCommand(
            "retreat", ("A1", "L1"), "solar-01.panel", "stock-retreat", 20000, 0.1, True
        )
        native.submit_transport(command)
        return native, command

    def test_peer_grasp_loss_stops_both_drives_and_retains_exclusion(self):
        from engram_swarm.sim import MotionCommand

        native, command = self._moving_pair()
        native.advance(500)
        self.assertGreater(native.observe("A1").speed_m_s, 0.01)
        self.assertGreater(native.observe("L1").speed_m_s, 0.01)
        native._data.eq_active[native._model.equality("lift-connector.A1.solar-01.panel.0").id] = 0
        native.advance()
        status = native.transport_status(command.execution_id)
        self.assertEqual(status.phase, "UNKNOWN")
        self.assertEqual(status.reason, "LOADED_CUSTODY_LOST")
        self.assertEqual(native.submit_transport(command), status)
        for name in command.robot_names:
            self.assertEqual(native.observe(name).execution_id, command.execution_id)
            # Native fault diagnostic: both actual wheel outputs stop together.
            np.testing.assert_array_equal(native._data.ctrl[list(native._actuators[name])], 0)
            self.assertEqual(
                native.mechanism_observation(name).attached_part_name, "solar-01.panel"
            )
            with self.assertRaisesRegex(ValueError, "LOADED_TRANSPORT_ACTIVE"):
                native.submit(MotionCommand("steal-" + name, name, "hold", None, 1000, 0))

    def test_changed_cargo_footprint_stops_before_an_obstacle_between_the_bases(self):
        native, command = self._moving_pair(True)
        for _ in range(200):
            native.advance(100)
            if native.transport_status(command.execution_id).phase in {
                "FAILED",
                "UNKNOWN",
                "COMPLETED",
            }:
                break
        status = native.transport_status(command.execution_id)
        self.assertEqual(status.phase, "FAILED", status)
        self.assertEqual(status.reason, "LOADED_OBSTACLE_DETECTED")
        self.assertTrue(
            all(
                native.mechanism_observation(name).attached_part_name == "solar-01.panel"
                for name in command.robot_names
            )
        )
        self.assertFalse(
            any(
                "loaded-aisle-blocker" in c.geometry_names and c.normal_force_n > 0.05
                for c in native.evaluator_snapshot().contacts
            )
        )
        self.assertTrue(all(native.observe(name).speed_m_s <= 0.02 for name in command.robot_names))


class CombinedLoadedTransportTests(unittest.TestCase):
    def test_mounted_packs_move_with_exact_custody_and_old_dock_retry_is_retained(self):
        from engram_swarm.controllers.docking import DockCommand
        from engram_swarm.controllers.transport import LoadedTransportCommand

        native = transport_world(combined=True)
        native.advance(500)
        old = DockCommand("old-dock", "A1", "dock-2", 1000, 0.1, 0.9)
        native.submit_dock(old)
        retained = native.cancel_dock(old.execution_id)
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 14000
            )
        )
        for _ in range(140):
            native.advance(100)
            if native.mechanism_status("pair").phase in {"HELD", "FAILED", "UNKNOWN"}:
                break
        self.assertEqual(native.mechanism_status("pair").phase, "HELD")
        command = LoadedTransportCommand(
            "retreat", ("A1", "L1"), "solar-01.panel", "stock-retreat", 20000, 0.1, True
        )
        native.submit_transport(command)
        self.assertEqual(native.submit_dock(old), retained)
        for _ in range(200):
            native.advance(100)
            if native.transport_status(command.execution_id).phase in {
                "COMPLETED",
                "FAILED",
                "UNKNOWN",
            }:
                break
        status = native.transport_status(command.execution_id)
        print("combined carry", status, flush=True)
        self.assertEqual(status.phase, "COMPLETED")
        second = replace(command, execution_id="second")
        native.submit_transport(second)
        native._data.eq_active[native._model.equality("bay-latch.A1.pack-A1").id] = 0
        native.advance()
        status = native.transport_status(second.execution_id)
        self.assertEqual(status.phase, "UNKNOWN")
        self.assertEqual(status.reason, "MOUNTED_PACK_LOST")
        for name in command.robot_names:
            np.testing.assert_array_equal(native._data.ctrl[list(native._actuators[name])], 0)
        self.assertEqual(native.submit_dock(old), retained)
