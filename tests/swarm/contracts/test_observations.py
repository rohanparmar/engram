"""Separate trusted command/source validation from agent proposals."""

from __future__ import annotations

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402
from engram_swarm.contracts import ContractError, decode_command_wire, decode_observation_wire  # noqa: E402


def golden(name, cls):
    directory = ROOT / "tests/swarm/contracts/goldens"
    return cls.FromString((directory / (name + ".pb")).read_bytes())


class TrustedMessageValidation(unittest.TestCase):
    def test_valid_command_and_public_sensor_are_distinct(self):
        command = golden("bounded-command", wire.SkillCommand)
        self.assertEqual(decode_command_wire(command.SerializeToString()), command)
        observed = golden("odometry-observation", wire.RobotObservation)
        self.assertEqual(decode_observation_wire(observed.SerializeToString()), observed)
        with self.assertRaises(ContractError):
            decode_command_wire(observed.SerializeToString())

    def test_ambient_sensor_report_does_not_invent_an_execution(self):
        observed = golden("odometry-observation", wire.RobotObservation)
        observed.ClearField("execution_id")
        self.assertEqual(decode_observation_wire(observed.SerializeToString()).execution_id, b"")

    def test_measured_turn_rate_must_be_finite_and_may_be_signed(self):
        observed = golden("odometry-yaw-rate", wire.RobotObservation)
        for turn_rate in (0.003, -0.003, 0.0):
            observed.odometry.yaw_rate_rad_s = turn_rate
            self.assertEqual(decode_observation_wire(observed.SerializeToString()), observed)
        for turn_rate in (float("nan"), float("inf"), -float("inf")):
            observed.odometry.yaw_rate_rad_s = turn_rate
            with self.subTest(turn_rate=turn_rate), self.assertRaises(ContractError):
                decode_observation_wire(observed.SerializeToString())

    def test_command_requires_positive_bounded_grant_and_simulated_source(self):
        changes = [
            lambda c: setattr(c, "evidence_class", "PHYSICAL"),
            lambda c: setattr(c, "scene_sha256", b""),
            lambda c: setattr(c.lease, "gateway_boot_id", b""),
            lambda c: setattr(c.lease, "assignment_fence", 0),
            lambda c: setattr(c.lease, "duration_ns", 0),
            lambda c: setattr(c, "max_speed_m_s", float("inf")),
            lambda c: setattr(c, "max_duration_ticks", 0),
            lambda c: c.lease.resources.append(c.lease.resources[0]),
        ]
        for change in changes:
            command = golden("bounded-command", wire.SkillCommand)
            change(command)
            with self.subTest(change=changes.index(change)), self.assertRaises(ContractError):
                decode_command_wire(command.SerializeToString())

    def test_bad_clock_identity_quaternion_and_unavailable_reading_fail_closed(self):
        changes = [
            lambda o: setattr(o.sample_time, "run_id", o.robot_id),
            lambda o: setattr(o.sample_time, "dt_denominator", 0),
            lambda o: setattr(o.odometry.pose, "qw", 0.5),
            lambda o: setattr(o.odometry.pose, "x_m", float("nan")),
            lambda o: setattr(o.odometry, "position_uncertainty_m", -0.1),
            lambda o: setattr(o, "available", False),
            lambda o: setattr(o, "evidence_class", "CAPTURED"),
        ]
        for change in changes:
            observed = golden("odometry-observation", wire.RobotObservation)
            change(observed)
            with self.subTest(change=changes.index(change)), self.assertRaises(ContractError):
                decode_observation_wire(observed.SerializeToString())
        observed = golden("odometry-observation", wire.RobotObservation)
        observed.available = False
        observed.ClearField("odometry")
        self.assertFalse(decode_observation_wire(observed.SerializeToString()).available)


if __name__ == "__main__":
    unittest.main()
