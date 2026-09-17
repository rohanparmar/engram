"""Two real actuated arms manipulating original 16 kg campaign panel."""

from dataclasses import asdict, replace
import gzip
import hashlib
import os
from pathlib import Path
import json
import math
import unittest

import numpy as np

from engram_swarm.controllers.manipulation import CooperativeManipulationCommand, SupportTarget
from engram_swarm.cad.types import Pose
from engram_swarm.sim import World, load_profile
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile
from tests.swarm.physics.test_construction import load_stock, PROFILE, SCENE, STOCK


def world():
    profile = load_profile(PROFILE)
    starts = {"A1": (-12.9, 2.6), "L1": (-11.7, 2.6)}
    profile = replace(
        profile,
        robots=tuple(
            replace(r, start_xy_m=starts[r.name], start_yaw_rad=math.pi / 2)
            if r.name in starts
            else r
            for r in profile.robots
        ),
    )
    stock = json.loads(STOCK.read_bytes())
    stock["source_profile_sha256"] = profile.sha256
    return World(
        "cooperative-panel",
        profile=profile,
        construction=load_stock(json.dumps(stock).encode()),
        mechanisms=mechanism_profile(),
        support_targets=(
            SupportTarget("panel-stage", "solar-01.panel", Pose((-12.3, 3.6, 0)), "floor"),
        ),
        static_scene_mjcf=SCENE.read_text(),
        static_scene_sha256=hashlib.sha256(SCENE.read_bytes()).hexdigest(),
    )


def retain_trace(native, mode):
    directory = os.environ.get("ENGRAM_SWARM_MECHANISM_TRACE_DIR")
    if directory:
        path = Path(directory)
        path.mkdir(parents=True, exist_ok=True)
        record = {
            "sample_interval_ticks": 100,
            "native": asdict(native.evaluator_snapshot()),
            "statuses": [
                asdict(native.mechanism_status(key))
                for key in ("pair", "pair-place")
                if key in native._manipulation.executions
            ],
            "arms": {name: asdict(native.mechanism_observation(name)) for name in ("A1", "L1")},
            "equality_active": native._data.eq_active.tolist(),
        }
        with gzip.open(path / f"{mode}.jsonl.gz", "at", encoding="utf-8") as stream:
            stream.write(json.dumps(record, allow_nan=False) + "\n")


class CooperativeTests(unittest.TestCase):
    def test_original_panel_uses_both_real_arms_and_synchronized_supported_cancel(self):
        self._native_pair("cancel")

    def test_original_panel_cooperatively_moves_to_supported_destination(self):
        self._native_pair("place")

    def test_lost_peer_constraint_retains_both_custodies_unknown(self):
        self._native_pair("fault")

    def test_measured_overload_stops_common_motion_and_retains_unknown_custody(self):
        self._native_pair("overload")

    def test_bad_pair_and_repeated_grasp_refuse_without_controls_or_constraints(self):
        native = world()
        command = CooperativeManipulationCommand(
            "bad", ("A1", "S1"), "pickup", "solar-01.panel", (0, 1), None, 14000
        )
        before = native._data.ctrl.copy()
        for bad in (command, replace(command, robot_names=("A1", "L1"), grasp_indices=(0, 0))):
            with self.assertRaisesRegex(ValueError, "COOPERATIVE_BINDING"):
                native.submit_mechanism(bad)
        np.testing.assert_array_equal(native._data.ctrl, before)
        self.assertEqual(int(native._data.eq_active.sum()), 0)

    def test_delayed_pair_cancel_cannot_take_new_held_custody(self):
        self._native_pair("place", stale_cancel=True)

    def _native_pair(self, mode, stale_cancel=False):
        native = world()
        native.advance(500)
        initial = next(
            p.pose for p in native.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        command = CooperativeManipulationCommand(
            "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 14000
        )
        native.submit_mechanism(command)
        for _ in range(140):
            native.advance(100)
            retain_trace(native, mode)
            if native.mechanism_status("pair").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        status = native.mechanism_status("pair")
        print(
            "cooperative pickup",
            status,
            native.mechanism_observation("A1"),
            native.mechanism_observation("L1"),
        )
        self.assertEqual(status.phase, "HELD")
        self.assertEqual(status.robot_names, ("A1", "L1"))
        pose = next(
            p.pose for p in native.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        self.assertGreater(pose.z_m - initial.z_m, 0.18)
        for name in command.robot_names:
            sample = native.mechanism_observation(name)
            self.assertEqual(sample.attached_part_name, "solar-01.panel")
            self.assertGreater(np.linalg.norm(sample.tool_force_n), 40)
            self.assertLess(np.linalg.norm(sample.tool_force_n), 108.1)
        self.assertEqual(native.submit_mechanism(command).accepted_tick, 500)
        from engram_swarm.sim import MotionCommand

        with self.assertRaisesRegex(ValueError, "ROBOT_BUSY"):
            native.submit(MotionCommand("steal-peer", "L1", "hold", None, 1000, 0))
        if mode == "overload":
            # Explicit downward force disturbance on the original panel; no pose setters.
            native._data.xfrc_applied[native._model.body("part.solar-01.panel").id, 2] = -200
            for _ in range(50):
                native.advance()
                if native.mechanism_status("pair").phase == "UNKNOWN":
                    break
            retain_trace(native, mode)
            self.assertEqual(native.mechanism_status("pair").phase, "UNKNOWN")
            self.assertEqual(native.mechanism_status("pair").reason, "MECHANISM_OVERLOAD")
            for name in command.robot_names:
                self.assertEqual(
                    native.mechanism_observation(name).attached_part_name, "solar-01.panel"
                )
            return
        if mode == "fault":
            # Explicit native connector-loss fault; no acknowledged release occurs.
            native._data.eq_active[
                native._model.equality("lift-connector.A1.solar-01.panel.0").id
            ] = 0
            native.advance()
            self.assertEqual(native.mechanism_status("pair").phase, "UNKNOWN")
            self.assertEqual(native.mechanism_status("pair").reason, "GRASP_CONSTRAINT_LOST")
            for name in command.robot_names:
                self.assertEqual(
                    native.mechanism_observation(name).attached_part_name, "solar-01.panel"
                )
            with self.assertRaisesRegex(ValueError, "ROBOT_BUSY"):
                native.submit_mechanism(replace(command, execution_id="replacement"))
            return
        key, final_phase = "pair", "STOPPED"
        if mode == "place":
            key, final_phase = "pair-place", "PLACED"
            native.submit_mechanism(
                replace(command, execution_id=key, kind="place", destination_name="panel-stage")
            )
        else:
            native.cancel_mechanism("pair")
        for _ in range(100):
            native.advance(100)
            retain_trace(native, mode)
            if native.mechanism_status(key).phase in {final_phase, "UNKNOWN", "FAILED"}:
                break
        print("cooperative release", native.mechanism_status(key))
        self.assertEqual(native.mechanism_status(key).phase, final_phase)
        for name in command.robot_names:
            self.assertIsNone(native.mechanism_observation(name).attached_part_name)
        pose = next(
            p.pose for p in native.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        self.assertAlmostEqual(pose.z_m, initial.z_m, delta=0.02)
        self.assertAlmostEqual(pose.y_m, 3.6 if mode == "place" else initial.y_m, delta=0.02)
        self.assertEqual(len(native.presentation_poses()), 70)
        if stale_cancel:
            native.submit_mechanism(replace(command, execution_id="pair-2"))
            for _ in range(140):
                native.advance(100)
                if native.mechanism_status("pair-2").phase in {"HELD", "UNKNOWN", "FAILED"}:
                    break
            self.assertEqual(native.mechanism_status("pair-2").phase, "HELD")
            before = native.checkpoint_state().metadata_json
            with self.assertRaisesRegex(ValueError, "STALE_EXECUTION"):
                native.cancel_mechanism("pair")
            self.assertEqual(native.checkpoint_state().metadata_json, before)
            self.assertEqual(native.cancel_mechanism("pair-2").phase, "STOP_REQUESTED")


if __name__ == "__main__":
    unittest.main()
