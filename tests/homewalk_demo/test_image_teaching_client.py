"""Public SDK HTTP contracts; synthetic replies are not receiver acceptance."""

import copy
import json
from pathlib import Path
import unittest
from uuid import UUID

import jsonschema

from source_evidence_peer import peer
from test_source_evidence_client import MEMORY, EVIDENCE, sample as source_sample, success
from engram.homewalk_client import ImportClientError
from engram.homewalk_image_teaching_client import (
    query_image_teachings,
    read_image_teaching_evidence,
    admit_image_teaching,
)
from engram.v1.common_pb2 import PrivacyClass, ENGRAM_ERROR_CODE_UNAUTHORIZED
from engram.v1.homewalk_demo_pb2 import HomewalkFailure

ROOT = Path(__file__).resolve().parents[2]
MEMORY_VARY = "X-Engram-Memory-Capability"
EVIDENCE_VARY = "X-Engram-Memory-Capability, X-Engram-Evidence-Capability"


def sample():
    reference, scope, source, raw = source_sample()
    identity = lambda tail: f"01989abc-0000-7000-8000-0000000000{tail}"
    item = {
        "effects": {
            "assertion_event_id": identity("10"),
            "source_import_id": reference.import_id,
            "object_entity_id": identity("11"),
            "place_entity_id": identity("12"),
            "object_alias_id": identity("13"),
            "place_alias_id": identity("14"),
            "claim_id": identity("15"),
        },
        "source_import_request_sha256": reference.request_sha256,
        "object_name": "camera / α",
        "place_name": "cabinet",
        "claim_status": "PROPOSED",
        "proposer_type": "HUMAN",
        "proposed_by_actor_id": identity("16"),
        "predicate": "normal_location",
        "initial_confidence": -0.0,
        "initial_confidence_ieee754_hex": "8000000000000000",
        "world_valid_time": {"start": {"seconds": "1767225500", "nanos": 123456789}, "end": None},
        "recorded_at": {"seconds": "1767225600", "nanos": 17},
        "independently_observed": False,
        "image": {
            "source_event_id": reference.event_id,
            "reference_ordinal": 0,
            "message_wire_sha256": "f" * 64,
            "header_wire_sha256": "a" * 64,
            "pixel_payload_sha256": "b" * 64,
            "width": 640,
            "height": 480,
            "original_record_ordinal": "3",
            "original_message_ordinal": "0",
            "original_channel_message_ordinal": "0",
            "original_channel_id": 1,
            "original_sequence": 0,
            "original_log_time_ns": "1700000000000000100",
            "original_publish_time_ns": "1700000000000000100",
            "clocks": {
                "source_time": {
                    "domain": "DEVICE_MONOTONIC",
                    "clock_id": "capture-clock",
                    "segment_id": "1",
                    "ticks": "-9223372036854775808",
                    "ticks_per_second": "1000000000",
                    "uncertainty_ns": "18446744073709551615",
                    "wrap_modulus_ticks": None,
                    "wrap_count": None,
                    "wall_time_label_rfc3339": None,
                    "leap_second_label": False,
                },
                "session_time": {
                    "time_ns": "16666667",
                    "uncertainty_ns": "18446744073709551615",
                    "mapping_receipt_sha256": "c" * 64,
                },
                "parent_lineage_sha256": ["d" * 64],
                "parent_receipt_sha256": "e" * 64,
            },
            "evidence_path": f"/v1/homewalk/source-imports/{reference.import_id}/evidence/{reference.event_id}/0/mcap",
        },
    }
    report = {
        "contract_version": "engram.homewalk-human-image-teaching/v1",
        "checked_at": {"seconds": "1767225600", "nanos": 18},
        "scope": {
            "tenant_id": str(UUID(bytes=scope.tenant_id)),
            "site_id": str(UUID(bytes=scope.site_id)),
            "purpose": scope.purpose,
            "privacy_class": PrivacyClass.Name(scope.privacy_class),
        },
        "matching_object_ids": [item["effects"]["object_entity_id"]],
        "items": [item],
    }
    return scope, report, source, raw


def reply(report):
    return 200, "application/json", [], json.dumps(report, allow_nan=False).encode()


class ImageTeachingClientTests(unittest.TestCase):
    def test_query_preserves_attribution_exact_times_negative_zero_and_original_uncertainty(self):
        scope, report, _, _ = sample()
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        with peer(
            [reply(report), (403, "application/x-protobuf", [], denied)], vary=MEMORY_VARY
        ) as (base, received):
            result = query_image_teachings(base, MEMORY, scope, object_name="camera / α")
            self.assertEqual(result.report, report)
            result.report.clear()
            self.assertEqual(result.report, report)
            self.assertNotIn("camera", repr(result))
            with self.assertRaises(ImportClientError) as caught:
                query_image_teachings(base, MEMORY, scope, object_name="camera / α")
            self.assertEqual(
                (caught.exception.code, caught.exception.status), ("REMOTE_FAILURE", 403)
            )
            self.assertFalse(caught.exception.outcome_unknown)
        self.assertEqual(
            [p for p, _ in received],
            ["/v1/homewalk/image-teachings?object_name=camera%20%2F%20%CE%B1"] * 2,
        )
        self.assertTrue(all(h["X-Engram-Memory-Capability"] == MEMORY for _, h in received))

    def test_query_refuses_forged_semantics_scope_history_clocks_and_duplicate_fields(self):
        scope, report, _, _ = sample()
        changes = [
            (("scope", "purpose"), "other"),
            (("unexpected",), True),
            (("items", 0, "proposer_type"), "MODEL"),
            (("items", 0, "claim_status"), "ACCEPTED"),
            (("items", 0, "independently_observed"), True),
            (("items", 0, "initial_confidence_ieee754_hex"), "0000000000000000"),
            (("items", 0, "recorded_at", "nanos"), 19),
            (("items", 0, "object_name"), "another camera"),
            (("items", 0, "image", "evidence_path"), "https://untrusted.invalid/evidence"),
            (("items", 0, "image", "clocks", "source_time", "ticks"), "-9223372036854775809"),
            (
                ("items", 0, "image", "clocks", "session_time", "uncertainty_ns"),
                "18446744073709551616",
            ),
            (("items", 0, "image", "width"), True),
            (("matching_object_ids",), []),
            (("items",), report["items"] * 2),
        ]
        variants = []
        for path, value in changes:
            changed = copy.deepcopy(report)
            owner = changed
            for part in path[:-1]:
                owner = owner[part]
            owner[path[-1]] = value
            variants.append(reply(changed))
        variants.append((200, "application/json", [], reply(report)[3][:-1] + b',"items":[]}'))
        with peer(variants, vary=MEMORY_VARY) as (base, received):
            for index in range(len(variants)):
                with self.subTest(index=index), self.assertRaises(ImportClientError) as caught:
                    query_image_teachings(base, MEMORY, scope, object_name="camera / α")
                self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
                self.assertFalse(caught.exception.outcome_unknown)
        self.assertEqual(len(received), len(variants))

    def test_evidence_requeries_and_refuses_mismatch_or_revocation_without_cached_teaching(self):
        scope, report, source, raw = sample()
        item = report["items"][0]
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        for case in ("success", "changed-selection", "revoked"):
            evidence = copy.deepcopy(source)
            if case == "changed-selection":
                evidence["messages"][0]["sequence"] = "1"
            replies = [reply(report)] + success(evidence, raw)
            if case == "revoked":
                replies[2] = (403, "application/x-protobuf", [], denied)
            with (
                self.subTest(case=case),
                peer(replies, vary=[MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY]) as (base, received),
            ):
                call = lambda: read_image_teaching_evidence(
                    base,
                    MEMORY,
                    EVIDENCE,
                    scope,
                    item["effects"]["object_entity_id"],
                    item["effects"]["assertion_event_id"],
                )
                if case == "success":
                    result = call()
                    self.assertEqual(result.teaching, item)
                    self.assertEqual(result.source.mcap_bytes, raw)
                    self.assertNotIn("camera", repr(result))
                else:
                    with self.assertRaises(ImportClientError) as caught:
                        call()
                    self.assertEqual(
                        caught.exception.code,
                        "REMOTE_FAILURE" if case == "revoked" else "INVALID_RESPONSE",
                    )
                self.assertEqual(len(received), 3)

    def test_source_admission_preserves_bare_unknown_outcome_and_refuses_error_content(self):
        from test_image_teaching import unsigned_image_event
        from engram.crypto import KeyValidity, SigningKeyRecord, admit_event_wire, sign
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

        event, intent = unsigned_image_event()
        key = Ed25519PrivateKey.from_private_bytes(b"x" * 32)
        wire = sign(
            admit_event_wire(event.SerializeToString(deterministic=True)),
            SigningKeyRecord(key, KeyValidity(1700000000, 0, 1900000000, 0)),
        ).wire
        for kind, body, expected in [
            (None, b"", "REMOTE_FAILURE"),
            (None, b"private", "INVALID_RESPONSE"),
            ("application/json", b"", "INVALID_RESPONSE"),
        ]:
            with (
                self.subTest(kind=kind, body=body),
                peer(
                    [(503, kind, [], body)],
                    vary="X-Engram-Import-Capability, X-Engram-Review-Capability",
                ) as (base, received),
            ):
                with self.assertRaises(ImportClientError) as caught:
                    admit_image_teaching(base, MEMORY, wire, intent.scope)
                self.assertEqual(caught.exception.code, expected)
                self.assertTrue(caught.exception.outcome_unknown)
                self.assertNotIn("private", str(caught.exception))
                self.assertEqual(len(received), 1)

    def test_closed_json_contract_accepts_exact_bounds_and_refuses_overflow(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-image-teaching-v1.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        _, original, _, _ = sample()
        validator.validate(original)
        for name, minimum, maximum in [
            ("uint64", 0, 2**64 - 1),
            ("int64", -(2**63), 2**63 - 1),
            ("seconds", -62135596800, 253402300799),
        ]:
            leaf = jsonschema.Draft202012Validator(schema["$defs"][name])
            for number in (minimum, maximum, 0):
                leaf.validate(str(number))
            for invalid in (str(minimum - 1), str(maximum + 1), "00", "+1", "-0", 1, True):
                with (
                    self.subTest(name=name, value=invalid),
                    self.assertRaises(jsonschema.ValidationError),
                ):
                    leaf.validate(invalid)
        changed = copy.deepcopy(original)
        changed["items"][0]["image"]["clocks"]["source_time"]["uncertainty_ns"] = None
        changed["items"][0]["image"]["clocks"]["session_time"]["uncertainty_ns"] = None
        validator.validate(changed)


if __name__ == "__main__":
    unittest.main()
