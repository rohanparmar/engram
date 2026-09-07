"""A declared HUMAN prior is neither a calibrated belief nor source admission."""

import hashlib
import json
import struct
import unittest

from engram.homewalk_demo import ContractError
from engram.homewalk_human_teaching import decode_human_teaching_assertion
from engram.homewalk_review_inputs import decode_predicate_teaching
from generate_human_teaching import OUTPUT, corpus
from generate_review_inputs import message, teaching


class HumanTeachingContracts(unittest.TestCase):
    def test_independent_closed_wire_corpus_and_exact_confidence_bits(self):
        fixture = json.loads(OUTPUT.read_text())
        self.assertEqual(OUTPUT.read_text(), json.dumps(corpus(), indent=2) + "\n")
        for case in fixture["cases"]:
            with self.subTest(case=case["name"]):
                wire = bytes.fromhex(case["wire_hex"])
                self.assertEqual(hashlib.sha256(wire).hexdigest(), case["sha256"])
                if "error" in case:
                    with self.assertRaises(ContractError) as rejected:
                        decode_human_teaching_assertion(wire)
                    self.assertEqual(str(rejected.exception), case["error"])
                else:
                    assertion = decode_human_teaching_assertion(wire)
                    self.assertTrue(assertion.HasField("initial_confidence"))
                    self.assertEqual(
                        struct.pack("<d", assertion.initial_confidence).hex(),
                        case["confidence_bits_le"],
                    )
                    self.assertEqual(assertion.SerializeToString(deterministic=True), wire)

    def test_old_teaching_and_new_assertion_are_not_interchangeable(self):
        fixture = json.loads(OUTPUT.read_text())
        original = bytes.fromhex(fixture["original_teaching_hex"])
        self.assertEqual(decode_predicate_teaching(original).predicate, "owned_by")
        with self.assertRaises(ContractError):
            decode_human_teaching_assertion(original)
        for case in fixture["cases"]:
            if "error" not in case:
                with self.subTest(case=case["name"]), self.assertRaises(ContractError):
                    decode_predicate_teaching(bytes.fromhex(case["wire_hex"]))

    def test_empty_and_oversized_payloads_are_closed(self):
        for wire in (b"", b"\x00" * 1_048_577):
            with self.subTest(size=len(wire)), self.assertRaises(ContractError):
                decode_human_teaching_assertion(wire)

    def test_confidence_is_explicit_finite_and_bounded(self):
        for confidence in (None, float("nan"), float("inf"), -float("inf"), -0.01, 1.01):
            body = {
                1: ["engram.homewalk-human-teaching-assertion/v1"],
                2: [message(teaching())],
            }
            if confidence is not None:
                body[3] = [confidence]
            with self.subTest(confidence=confidence), self.assertRaises(ContractError):
                decode_human_teaching_assertion(message(body))

    def test_explicit_zero_is_a_real_human_prior(self):
        wire = message(
            {
                1: ["engram.homewalk-human-teaching-assertion/v1"],
                2: [message(teaching())],
                3: [0.0],
            }
        )
        assertion = decode_human_teaching_assertion(wire)
        self.assertTrue(assertion.HasField("initial_confidence"))
        self.assertEqual(assertion.initial_confidence, 0.0)
        self.assertEqual(assertion.teaching.predicate, "owned_by")


if __name__ == "__main__":
    unittest.main()
