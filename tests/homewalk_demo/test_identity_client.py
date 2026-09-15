"""Public native identity client against synthetic HTTP replies, not receiver proof."""

import unittest
from uuid import UUID

from engram.homewalk_client import ImportClientError
from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p
from source_evidence_peer import peer

CAPABILITY = "synthetic-native-identity-import-0123456789"
VERSION = "engram.homewalk-identity/v1"
VARY = "X-Engram-Import-Capability"


def identity(tail):
    return UUID(f"01989abc-0000-7000-8000-{tail:012x}")


def sample():
    previous = p.HomewalkEntityMapping(
        mapping_version=VERSION,
        producer_namespace="homewalk/native-review",
        external_candidate_id="camera / α",
        observed_entity_id=identity(0x10).bytes,
        identity_hypothesis_id=identity(0x11).bytes,
        resolution=p.HOMEWALK_REVIEW_DECISION_CONFIRM_SAME,
        source_event_ids=[identity(1).bytes],
        review_event_ids=[identity(3).bytes],
        mapping_receipt_event_id=identity(0x12).bytes,
    )
    review = p.HomewalkReviewReceipt(
        contract_version="engram.homewalk-review/v1",
        source_session_id="recording / α",
        imported_revision=1,
        source_package_sha256=b"p" * 32,
        reviewed_candidate_batch_sha256=b"b" * 32,
        external_candidate_id=previous.external_candidate_id,
        candidate_sha256=b"c" * 32,
        decision=p.HOMEWALK_REVIEW_DECISION_UNRESOLVED,
        alternative_entity_ids=[identity(0x13).bytes],
        supersedes_review_event_id=identity(3).bytes,
        source_evidence=[{"event_id": identity(1).bytes, "evidence_ref_ordinal": 0}],
    )
    corrected = p.HomewalkEntityMapping()
    corrected.CopyFrom(previous)
    corrected.identity_hypothesis_id = identity(0x21).bytes
    corrected.resolution = review.decision
    corrected.alternative_entity_ids[:] = review.alternative_entity_ids
    corrected.review_event_ids[:] = [identity(0x20).bytes]
    corrected.mapping_receipt_event_id = identity(0x22).bytes
    corrected.supersedes_mapping_receipt_event_id = previous.mapping_receipt_event_id
    return previous, review, corrected


def reply(mapping):
    return (
        200,
        "application/x-protobuf",
        [("X-Engram-Homewalk-Contract", VERSION)],
        mapping.SerializeToString(deterministic=True),
    )


class IdentityClientTests(unittest.TestCase):
    def test_same_correction_keeps_the_original_observation_and_new_review(self):
        from engram.homewalk_identity_client import consume_native_identity_review

        previous, review, corrected = sample()
        review.decision = p.HOMEWALK_REVIEW_DECISION_CONFIRM_SAME
        review.target_entity_id = identity(0x40).bytes
        corrected.resolution = p.HOMEWALK_REVIEW_DECISION_CONFIRM_SAME
        prior_wire = previous.SerializeToString(deterministic=True)
        with peer([reply(corrected)], vary=VARY) as (base, received):
            result = consume_native_identity_review(
                base,
                CAPABILITY,
                str(identity(0x30)),
                str(identity(0x20)),
                review.SerializeToString(deterministic=True),
                previous_mapping_wire=prior_wire,
            )
            self.assertEqual(result.mapping.resolution, p.HOMEWALK_REVIEW_DECISION_CONFIRM_SAME)
            self.assertEqual(result.mapping.observed_entity_id, identity(0x10).bytes)
            self.assertEqual(result.mapping.review_event_ids, [identity(0x20).bytes])
            self.assertEqual(result.mapping.alternative_entity_ids, [identity(0x13).bytes])
            self.assertEqual(
                result.mapping.supersedes_mapping_receipt_event_id, identity(0x12).bytes
            )
            self.assertEqual(previous.SerializeToString(deterministic=True), prior_wire)
            self.assertEqual(len(received), 1)
            self.assertEqual(received[0][1]["Content-Length"], "0")

    def test_mismatched_review_or_nonoriginal_mapping_refuses_before_dispatch(self):
        from engram.homewalk_identity_client import consume_native_identity_review

        for field in (
            "candidate",
            "prior_review",
            "evidence",
            "review_id",
            "prior_mapping",
            "reviews",
        ):
            previous, review, corrected = sample()
            review_id = str(identity(0x20))
            if field == "candidate":
                review.external_candidate_id = "a different candidate"
            elif field == "prior_review":
                review.supersedes_review_event_id = identity(0x40).bytes
            elif field == "evidence":
                review.source_evidence[0].event_id = identity(0x40).bytes
            elif field == "review_id":
                review_id = str(identity(3))
            elif field == "prior_mapping":
                previous.supersedes_mapping_receipt_event_id = identity(0x40).bytes
            else:
                previous.review_event_ids.append(identity(4).bytes)
            with self.subTest(field=field), peer([reply(corrected)], vary=VARY) as (base, received):
                with self.assertRaises(ImportClientError) as caught:
                    consume_native_identity_review(
                        base,
                        CAPABILITY,
                        str(identity(0x30)),
                        review_id,
                        review.SerializeToString(deterministic=True),
                        previous_mapping_wire=previous.SerializeToString(deterministic=True),
                    )
                self.assertEqual(caught.exception.code, "INVALID_ARGUMENT")
                self.assertFalse(caught.exception.outcome_unknown)
                self.assertEqual(received, [])

    def test_other_mapping_cannot_replace_the_reviewed_object_or_correction_history(self):
        from engram.homewalk_identity_client import consume_native_identity_review

        previous, review, corrected = sample()
        for field, value in (
            ("observed_entity_id", identity(0x40).bytes),
            ("producer_namespace", "another-producer"),
            ("external_candidate_id", "another candidate"),
            ("identity_hypothesis_id", previous.identity_hypothesis_id),
            ("supersedes_mapping_receipt_event_id", identity(0x41).bytes),
            ("source_event_ids", [identity(0x42).bytes]),
            ("review_event_ids", previous.review_event_ids),
            ("alternative_entity_ids", []),
            ("resolution", p.HOMEWALK_REVIEW_DECISION_CONFIRM_SAME),
        ):
            changed = p.HomewalkEntityMapping()
            changed.CopyFrom(corrected)
            if field in ("source_event_ids", "review_event_ids", "alternative_entity_ids"):
                getattr(changed, field)[:] = value
            else:
                setattr(changed, field, value)
            with self.subTest(field=field), peer([reply(changed)], vary=VARY) as (base, received):
                with self.assertRaises(ImportClientError) as caught:
                    consume_native_identity_review(
                        base,
                        CAPABILITY,
                        str(identity(0x30)),
                        str(identity(0x20)),
                        review.SerializeToString(deterministic=True),
                        previous_mapping_wire=previous.SerializeToString(deterministic=True),
                    )
                self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
                self.assertEqual(caught.exception.status, 200)
                self.assertTrue(caught.exception.outcome_unknown)
                self.assertEqual(len(received), 1)

    def test_same_review_retries_exact_effects_then_obeys_current_denial(self):
        from engram.homewalk_identity_client import consume_native_identity_review

        previous, review, corrected = sample()
        denied = p.HomewalkFailure(
            code=c.ENGRAM_ERROR_CODE_UNAUTHORIZED,
            reason=p.HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE,
        ).SerializeToString(deterministic=True)
        with peer(
            [reply(corrected), reply(corrected), (403, "application/x-protobuf", [], denied)],
            vary=VARY,
        ) as (base, received):
            call = lambda: consume_native_identity_review(
                base,
                CAPABILITY,
                str(identity(0x30)),
                str(identity(0x20)),
                review.SerializeToString(deterministic=True),
                previous_mapping_wire=previous.SerializeToString(deterministic=True),
            )
            first = call()
            self.assertEqual(first.mapping, corrected)
            first.mapping.Clear()
            self.assertEqual(first.mapping, corrected)
            self.assertNotIn("camera", repr(first))
            self.assertEqual(call().original_wire, first.original_wire)
            with self.assertRaises(ImportClientError) as caught:
                call()
            self.assertEqual(caught.exception.status, 403)
            self.assertEqual(
                caught.exception.failure.reason, p.HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE
            )
            self.assertFalse(caught.exception.outcome_unknown)
            self.assertEqual(len(received), 3)
            for path, headers in received:
                self.assertEqual(
                    path,
                    "/v2/homewalk/imports/01989abc-0000-7000-8000-000000000030/identity-reviews/01989abc-0000-7000-8000-000000000020",
                )
                self.assertEqual(headers["X-Engram-Import-Capability"], CAPABILITY)
                self.assertEqual(headers["X-Engram-Homewalk-Contract"], VERSION)
                self.assertEqual(headers["Content-Length"], "0")
