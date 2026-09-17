"""Execution facts are typed server records, separate from model proposals."""

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "gen/python"))
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402


class ExecutionContracts(unittest.TestCase):
    def test_execution_uses_canonical_action_types_and_exact_oneof(self):
        message = wire.MissionExecutionEvent()
        message.configured.authority_epoch = 9007199254740993
        self.assertEqual(message.WhichOneof("operation"), "configured")
        message.requested.proposal.action_proposal_id = b"a" * 16
        self.assertEqual(message.WhichOneof("operation"), "requested")
        self.assertFalse(message.HasField("configured"))
        self.assertEqual(
            message.requested.proposal.DESCRIPTOR.full_name, "engram.v1.ActionProposal"
        )
        self.assertEqual(
            message.requested.decision.DESCRIPTOR.full_name, "engram.v1.AuthorizationDecision"
        )
        self.assertEqual(message.verified.outcome.DESCRIPTOR.full_name, "engram.v1.ActionOutcome")
        self.assertNotIn("authority_grant_id", wire.WorkerIntent.DESCRIPTOR.fields_by_name)

    def test_measured_turn_rate_and_presentation_config_are_separate(self):
        odometry = wire.Odometry(yaw_rate_rad_s=0.003)
        self.assertEqual(wire.Odometry.FromString(odometry.SerializeToString()), odometry)
        snapshot = wire.PresentationSnapshot(
            configuration_sha256=b"c" * 32, presentation_sequence=9007199254740993
        )
        self.assertEqual(
            wire.PresentationSnapshot.FromString(snapshot.SerializeToString()), snapshot
        )


if __name__ == "__main__":
    unittest.main()
