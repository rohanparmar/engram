"""Original stock panel physically travels to its worksite via named waypoints."""

from dataclasses import asdict
import gzip
import json
import math
import os
from pathlib import Path
import unittest

from engram_swarm.cad.types import Pose
from engram_swarm.controllers.manipulation import CooperativeManipulationCommand, SupportTarget
from engram_swarm.controllers.transport import LoadedTransportCommand
from engram_swarm.sim.profiles import Zone
from tests.swarm.mechanisms.test_loaded_transport import transport_world


class LoadedRouteTests(unittest.TestCase):
    def test_original_panel_turns_and_carries_to_actual_worksite_then_releases(self):
        self.run_route()

    def run_route(self, mechanisms=None, speed=0.1):
        manipulation_ticks = 30000 if mechanisms is not None else 14000
        zones = (
            Zone("stock-face-east", -12.3, 1.6, 0),
            Zone("worksite-south", -8, 1.6, 0),
            Zone("worksite-face-north", -8, 1.6, math.pi / 2),
            Zone("solar-01-approach", -8, 6.1, math.pi / 2),
        )
        native = transport_world(
            mechanisms=mechanisms,
            extra_zones=zones,
            extra_targets=(
                SupportTarget("solar-01-floor-stage", "solar-01.panel", Pose((-8, 7, 0)), "floor"),
            ),
        )
        directory = os.environ.get("ENGRAM_LOADED_ROUTE_EVIDENCE_DIR")
        stream = None
        if directory:
            path = Path(directory)
            path.mkdir(parents=True, exist_ok=True)
            cut = native.checkpoint_state()
            (path / "initial-model.mjb").write_bytes(cut.model_mjb)
            (path / "initial-cut.json").write_bytes(cut.metadata_json)
            stream = gzip.open(path / "native-route.jsonl.gz", "wt")
            self.addCleanup(stream.close)

        def advance(stage, count=100):
            native.advance(count)
            if stream:
                record = {
                    "tick": native.tick,
                    "stage": stage,
                    "robots": {name: asdict(native.observe(name)) for name in ("A1", "L1")},
                    "arms": {
                        name: asdict(native.mechanism_observation(name)) for name in ("A1", "L1")
                    },
                    "grasps": [
                        asdict(v)
                        for v in native.cooperative_manipulation_observation(
                            ("A1", "L1"),
                            "solar-01.panel",
                            ("solar-01.panel.grasp.0", "solar-01.panel.grasp.1"),
                        )
                    ],
                }
                stream.write(json.dumps(record, allow_nan=False) + "\n")

        native.advance(500)
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, manipulation_ticks
            )
        )
        for _ in range(manipulation_ticks // 100):
            advance("pickup")
            if native.mechanism_status("pair").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        self.assertEqual(native.mechanism_status("pair").phase, "HELD")
        for name, reverse in (("stock-retreat", True), *((z.name, False) for z in zones)):
            command = LoadedTransportCommand(
                "route-" + name, ("A1", "L1"), "solar-01.panel", name, 30000, speed, reverse
            )
            native.submit_transport(command)
            for _ in range(300):
                advance(name)
                status = native.transport_status(command.execution_id)
                if status.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
                    break
            print("route stage", status, flush=True)
            if status.phase != "COMPLETED":
                print(
                    "route contacts",
                    tuple(
                        c
                        for c in native.evaluator_snapshot().contacts
                        if c.normal_force_n > 0.05
                        and any(
                            n.startswith(("A1.", "L1.")) or "solar-01.panel" in n
                            for n in c.geometry_names
                        )
                    ),
                    flush=True,
                )
                print("route robot poses", native.observe("A1"), native.observe("L1"), flush=True)
            self.assertEqual(status.phase, "COMPLETED")
        panel = next(
            p.pose for p in native.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        self.assertAlmostEqual(panel.x_m, -8, delta=0.06)
        self.assertAlmostEqual(panel.y_m, 7, delta=0.06)
        self.assertGreater(panel.z_m, 0.18)
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "place",
                ("A1", "L1"),
                "place",
                "solar-01.panel",
                (0, 1),
                "solar-01-floor-stage",
                manipulation_ticks,
            )
        )
        for _ in range(manipulation_ticks // 100):
            advance("place")
            if native.mechanism_status("place").phase in {"PLACED", "FAILED", "UNKNOWN"}:
                break
        self.assertEqual(native.mechanism_status("place").phase, "PLACED")
        panel = next(
            p.pose for p in native.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        self.assertAlmostEqual(panel.x_m, -8, delta=0.02)
        self.assertAlmostEqual(panel.y_m, 7, delta=0.02)
        self.assertAlmostEqual(panel.z_m, 0, delta=0.02)
        if stream:
            stream.close()
            cut = native.checkpoint_state()
            (Path(directory) / "final-cut.json").write_bytes(cut.metadata_json)
        print("route physically placed", native.tick, panel, flush=True)
