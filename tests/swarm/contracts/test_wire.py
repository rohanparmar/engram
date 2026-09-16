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


if __name__ == "__main__":
    unittest.main()
