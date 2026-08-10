"""Direct unit checks for the generated Python golden-event boundary."""

from __future__ import annotations

from pathlib import Path
import unittest

from google.protobuf.message import DecodeError

import golden_event
from engram.v1 import event_pb2


FIXTURE = Path(__file__).resolve().parents[2] / "fixtures/golden_event.pb"


class GoldenEventBindingUnitTest(unittest.TestCase):
    def test_generated_binding_preserves_optional_zero_and_uint64(self) -> None:
        message = event_pb2.EventEnvelope.FromString(FIXTURE.read_bytes())
        self.assertTrue(message.HasField("source_sequence"))
        self.assertEqual(message.source_sequence, 9_007_199_254_740_993)
        self.assertEqual(len(message.evidence_refs), 2)
        self.assertTrue(message.evidence_refs[0].HasField("frame_start"))
        self.assertEqual(message.evidence_refs[0].frame_start, 0)
        self.assertFalse(message.evidence_refs[1].HasField("frame_start"))
        self.assertEqual(message.signature.algorithm, "Ed25519")

    def test_reference_verifier_rejects_truncation(self) -> None:
        with self.assertRaises((DecodeError, golden_event.VerificationError)):
            golden_event.LosslessEnvelope.parse(FIXTURE.read_bytes()[:-1])


if __name__ == "__main__":
    unittest.main()
