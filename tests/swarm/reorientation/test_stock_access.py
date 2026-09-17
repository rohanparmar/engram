"""Original loose-stock access from declared robot approach poses, not full routes."""

from dataclasses import replace
import json
import math
from pathlib import Path
import unittest

from engram_swarm.controllers.manipulation import (
    ManipulationCommand,
    CooperativeManipulationCommand,
)
from engram_swarm.sim import World
from engram_swarm.sim.composition import construction_service_components, PROFILE_SHA256
from tests.swarm.physics.test_construction import load_stock

ROOT = Path(__file__).resolve().parents[3]


def original_stock_approach(name, xy, yaw):
    return original_stock_approaches({name: (xy, yaw)})


def original_stock_approaches(starts):
    components = construction_service_components(bytes.fromhex(PROFILE_SHA256))
    profile = components["profile"]
    profile = replace(
        profile,
        robots=tuple(
            replace(r, start_xy_m=starts[r.name][0], start_yaw_rad=starts[r.name][1])
            if r.name in starts
            else r
            for r in profile.robots
        ),
    )
    stock = json.loads(
        (ROOT / "demo/swarm/physics/construction-service-v1/stock.json").read_bytes()
    )
    stock["source_profile_sha256"] = profile.sha256
    components["profile"] = profile
    components["construction"] = load_stock(json.dumps(stock).encode())
    return World("stock-access", **components)


class OriginalStockAccessTests(unittest.TestCase):
    def _pick(self, part, xy, yaw, expected="HELD"):
        native = original_stock_approach("A1", xy, yaw)
        native.advance(500)
        self.assertEqual(native.observe("A1").non_support_contact_count, 0)
        command = ManipulationCommand("pick", "A1", "pickup", part, 0, None, 15000)
        native.submit_mechanism(command)
        for _ in range(150):
            native.advance(100)
            if native.mechanism_status("pick").phase in {"HELD", "FAILED", "UNKNOWN"}:
                break
        sample = native.manipulation_observation("A1", part, part + ".grasp.0")
        print("stock access", part, xy, yaw, native.mechanism_status("pick"), sample, flush=True)
        self.assertEqual(native.mechanism_status("pick").phase, expected)
        if expected == "HELD":
            self.assertTrue(sample.grasp_connector_active)
            self.assertTrue(sample.grasp_connector_binding_valid)
        else:
            self.assertEqual(native.mechanism_status("pick").reason, "UNEXPECTED_MECHANISM_CONTACT")
            self.assertFalse(sample.grasp_connector_active)

    def test_north_rack_base_pickup_clears_access_to_solar_bases(self):
        self._pick("rack-01.base", (-12.3, 9.5), -math.pi / 2)

    def test_east_mast_pickup_keeps_original_panels_in_place(self):
        self._pick("solar-01.mast", (-8.6, 3.16), math.pi)

    def test_east_rail_pickup_stops_when_fourth_mast_blocks_the_wrist(self):
        self._pick("solar-01.rail", (-8.6, 4.56), math.pi, expected="FAILED")

    def test_panel_pickup_too_close_to_chassis_stops_on_actual_overload(self):
        native = original_stock_approaches(
            {"A1": ((-12.9, 2.7), math.pi / 2), "L1": ((-11.7, 2.7), math.pi / 2)}
        )
        native.advance(500)
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 15000
            )
        )
        for _ in range(150):
            native.advance(100)
            if native.mechanism_status("pair").phase in {"HELD", "FAILED", "UNKNOWN"}:
                break
        print("shorter original panel pickup", native.mechanism_status("pair"), flush=True)
        self.assertEqual(native.mechanism_status("pair").phase, "UNKNOWN")
        self.assertEqual(native.mechanism_status("pair").reason, "MECHANISM_OVERLOAD")
        readings = native.cooperative_manipulation_observation(
            ("A1", "L1"), "solar-01.panel", ("solar-01.panel.grasp.0", "solar-01.panel.grasp.1")
        )
        for sample in readings:
            self.assertTrue(sample.grasp_connector_active and sample.grasp_connector_binding_valid)
            self.assertGreater(sample.tool_contact_force_n, 0.05)
