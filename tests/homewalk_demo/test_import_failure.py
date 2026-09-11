"""Public bounded failure decoding; no HTTP status or admission claim."""

import unittest

from engram.homewalk_demo import ContractError, decode_import_failure
from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p


class ImportFailureTests(unittest.TestCase):
    def test_known_reason_code_pairs_preserve_retryable(self):
        pairs = [
            (p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT, c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT),
            (
                p.HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT,
                c.ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH,
            ),
            (p.HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE, c.ENGRAM_ERROR_CODE_UNAUTHORIZED),
            (p.HOMEWALK_FAILURE_REASON_REVOKED_CONSENT, c.ENGRAM_ERROR_CODE_POLICY_DENIED),
            (p.HOMEWALK_FAILURE_REASON_SCOPE_MISMATCH, c.ENGRAM_ERROR_CODE_SCOPE_DENIED),
            (p.HOMEWALK_FAILURE_REASON_DIGEST_CONFLICT, c.ENGRAM_ERROR_CODE_HASH_MISMATCH),
            (p.HOMEWALK_FAILURE_REASON_MISSING_EVIDENCE, c.ENGRAM_ERROR_CODE_EVIDENCE_MISSING),
            (p.HOMEWALK_FAILURE_REASON_AMBIGUOUS_IDENTITY, c.ENGRAM_ERROR_CODE_DEGRADED_MODE),
            (p.HOMEWALK_FAILURE_REASON_UNQUALIFIED_GEOMETRY, c.ENGRAM_ERROR_CODE_DEGRADED_MODE),
            (p.HOMEWALK_FAILURE_REASON_STALE_PRECONDITION, c.ENGRAM_ERROR_CODE_DEGRADED_MODE),
            (p.HOMEWALK_FAILURE_REASON_INCOMPATIBLE_ROBOT, c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT),
            (p.HOMEWALK_FAILURE_REASON_EXPIRED_DECISION, c.ENGRAM_ERROR_CODE_DECISION_EXPIRED),
            (p.HOMEWALK_FAILURE_REASON_OUTCOME_UNKNOWN, c.ENGRAM_ERROR_CODE_DEGRADED_MODE),
            (p.HOMEWALK_FAILURE_REASON_MODEL_UNAVAILABLE, c.ENGRAM_ERROR_CODE_MODEL_UNAVAILABLE),
            (p.HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE, c.ENGRAM_ERROR_CODE_RETRYABLE),
        ]
        for reason, code in pairs:
            for retryable in (False, True):
                expected = p.HomewalkFailure(code=code, reason=reason, retryable=retryable)
                wire = expected.SerializeToString(deterministic=True)
                with self.subTest(reason=reason, retryable=retryable):
                    actual = decode_import_failure(wire)
                    self.assertEqual(actual, expected)
                    self.assertEqual(actual.SerializeToString(deterministic=True), wire)

    def test_unknown_and_mismatched_enum_values_refuse(self):
        for reason, code in [(0, 0), (999, 1), (1, 999), (1, c.ENGRAM_ERROR_CODE_RETRYABLE)]:
            with self.subTest(reason=reason, code=code):
                wire = p.HomewalkFailure(code=code, reason=reason).SerializeToString(
                    deterministic=True
                )
                with self.assertRaisesRegex(ContractError, "^invalid_argument$"):
                    decode_import_failure(wire)

    def test_unknown_noncanonical_and_malformed_wire_refuse_without_payload_leaks(self):
        valid = p.HomewalkFailure(
            code=c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT,
            reason=p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT,
        ).SerializeToString(deterministic=True)
        sentinel = b"private-import-failure-sentinel"
        unknown = b"\x22" + bytes([len(sentinel)]) + sentinel
        for wire in [b"", valid + unknown, valid + valid, valid + b"\x18\x00", b"\x08\x80"]:
            with self.subTest(length=len(wire)):
                with self.assertRaises(ContractError) as caught:
                    decode_import_failure(wire)
                self.assertEqual(caught.exception.code, "invalid_argument")
                self.assertNotIn(sentinel.decode(), str(caught.exception))
                self.assertNotIn(sentinel.decode(), repr(caught.exception))
        self.assertNotIn(sentinel.decode(), repr(decode_import_failure(valid)))

    def test_nonbytes_and_large_wire_refuse(self):
        # The closed three-scalar failure has no legal padding to reach1024bytes.
        # Neither this limit boundary nor a larger body may bypass closed decoding.
        for wire in [
            None,
            "secret-failure-input",
            bytearray(b"\x08\x01"),
            b"x" * 1024,
            b"x" * 1025,
        ]:
            with self.subTest(kind=type(wire).__name__):
                with self.assertRaisesRegex(ContractError, "^invalid_argument$"):
                    decode_import_failure(wire)


if __name__ == "__main__":
    unittest.main()
