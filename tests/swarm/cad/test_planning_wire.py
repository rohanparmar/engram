"""Native CAD to canonical planning inputs, separate from model proposals."""

import hashlib
import unittest
from uuid import UUID

from engram_swarm.cad import CadError, Design, Pose, WorkerCapability
from engram_swarm.cad.planning_wire import planning_inputs
from tests.swarm.cad.test_design import nominal_capabilities


class PlanningWireTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.design = Design.load_default()
        cls.capabilities = nominal_capabilities() + (
            WorkerCapability("I1", "4" * 64, ("inspection",), 0, 3, Pose((0, -0.8, 1)), False),
        )
        cls.bindings = {
            cap.worker_name: UUID(f"01900000-0000-7000-8000-{index:012d}").bytes
            for index, cap in enumerate(cls.capabilities, 1)
        }
        cls.stock = tuple(part.part_name for part in cls.design.inspect("design").parts)

    def test_exact_goal_mapping_and_native_cooperative_qualification(self):
        catalogue, nominal = planning_inputs(
            self.design,
            accepted_goal_sha256=self.design.goal_sha256,
            trusted_capabilities=self.capabilities,
            robot_bindings=self.bindings,
            stock_part_names=self.stock,
        )
        self.assertEqual(len(catalogue.requirement_names), 96)
        self.assertEqual(len(catalogue.tasks), 34)
        tasks = {task.task_name: task for task in catalogue.tasks}
        self.assertEqual(set(tasks["solar-01.panel"].required_predecessors), {"solar-01.rail"})
        self.assertEqual(len(tasks["rack-01"].required_predecessors), 6)
        self.assertEqual(tasks["solar-01.panel"].stock_part_name, "solar-01.panel")
        self.assertEqual(tasks["solar-01"].stock_part_name, "")
        qualifications = {task.task_name: task for task in nominal.task_qualifications}
        self.assertEqual(
            [
                list(choice.worker_names)
                for choice in qualifications["solar-01.panel"].allowed_combinations
            ],
            [["A1", "L1"]],  # Reversing grasp roles exceeds the opposite arm's reach.
        )
        self.assertEqual(
            [
                list(choice.worker_names)
                for choice in qualifications["solar-01"].allowed_combinations
            ],
            [["I1"]],
        )
        for message, field in ((catalogue, "catalogue_sha256"), (nominal, "inputs_sha256")):
            digest = getattr(message, field)
            message.ClearField(field)
            self.assertEqual(
                digest, hashlib.sha256(message.SerializeToString(deterministic=True)).digest()
            )

    def test_incomplete_stock_identity_or_capability_never_shrinks_goal(self):
        arguments = dict(
            accepted_goal_sha256=self.design.goal_sha256,
            trusted_capabilities=self.capabilities,
            robot_bindings=self.bindings,
            stock_part_names=self.stock,
        )
        for replacement in (
            {"accepted_goal_sha256": "0" * 64},
            {"stock_part_names": self.stock[:-1]},
            {"stock_part_names": self.stock + self.stock[:1]},
            {"robot_bindings": {name: bytes(16) for name in self.bindings}},
            {"robot_bindings": {**self.bindings, "I1": self.bindings["A1"]}},
            {
                "trusted_capabilities": self.capabilities[:2],
                "robot_bindings": {
                    name: value for name, value in self.bindings.items() if name != "I1"
                },
            },
        ):
            with self.subTest(replacement=replacement), self.assertRaises(CadError):
                planning_inputs(self.design, **{**arguments, **replacement})
