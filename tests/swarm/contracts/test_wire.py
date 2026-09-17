"""Public wire contracts for the separately selected simulation adapter."""

from __future__ import annotations

import pathlib
import subprocess
import tempfile
import unittest

from google.protobuf import descriptor_pb2


ROOT = pathlib.Path(__file__).resolve().parents[3]
SOURCE = "engram/demo/v1/swarm.proto"


class SwarmWireContractTests(unittest.TestCase):
    def test_model_intent_cannot_supply_dispatch_authority_or_observed_success(self):
        with tempfile.TemporaryDirectory(prefix="engram-swarm-wire-") as temporary:
            output = pathlib.Path(temporary) / "swarm.binpb"
            subprocess.run(
                [
                    "protoc",
                    f"--proto_path={ROOT / 'proto'}",
                    f"--descriptor_set_out={output}",
                    SOURCE,
                ],
                cwd=ROOT,
                check=True,
                capture_output=True,
            )
            descriptor = descriptor_pb2.FileDescriptorSet.FromString(output.read_bytes())
        schema = next(file for file in descriptor.file if file.name == SOURCE)
        self.assertEqual(schema.package, "engram.demo.v1")
        messages = {message.name: message for message in schema.message_type}
        intent = messages["WorkerIntent"]
        self.assertEqual(
            {field.name for field in intent.field},
            {
                "schema_version",
                "mission_id",
                "idempotency_key",
                "expected_revisions",
                "assignment",
                "skill",
                "cancel",
                "cooperative_consent",
            },
        )
        reachable = {"WorkerIntent"}
        todo = list(reachable)
        while todo:
            for field in messages[todo.pop()].field:
                name = field.type_name.removeprefix(".engram.demo.v1.")
                if name in messages and name not in reachable:
                    reachable.add(name)
                    todo.append(name)
        forbidden = {
            "actor_id",
            "lease",
            "assignment_fence",
            "policy_epoch",
            "expires_monotonic_ns",
            "pose",
            "health",
            "battery",
            "passed",
            "verdict",
            "qpos",
            "authority",
        }
        for name in reachable:
            self.assertFalse(forbidden & {field.name for field in messages[name].field}, name)
        self.assertNotIn("SkillCommand", reachable)
        self.assertNotIn("RobotObservation", reachable)
        self.assertNotIn("VerificationResult", reachable)
        self.assertNotIn("AdapterReport", reachable)

    def test_report_retains_producer_clock_observations_separately_from_simulation_ticks(self):
        from engram.demo.v1 import swarm_pb2

        fields = swarm_pb2.AdapterReport.DESCRIPTOR.fields_by_name
        self.assertEqual(fields["produced_at"].number, 10)
        self.assertEqual(fields["produced_at"].message_type.full_name, "google.protobuf.Timestamp")
        self.assertEqual(fields["produced_monotonic_ns"].number, 11)
        self.assertEqual(
            fields["produced_monotonic_ns"].type, fields["produced_monotonic_ns"].TYPE_UINT64
        )
        report = swarm_pb2.AdapterReport()
        self.assertFalse(report.HasField("produced_at"))
        report.produced_at.seconds = 1_789_592_400
        report.produced_at.nanos = 123_456_789
        report.produced_monotonic_ns = 9_007_199_254_740_993
        recovered = swarm_pb2.AdapterReport.FromString(report.SerializeToString(deterministic=True))
        self.assertEqual(recovered.produced_at.nanos, 123_456_789)
        self.assertEqual(recovered.produced_monotonic_ns, 9_007_199_254_740_993)


if __name__ == "__main__":
    unittest.main()
