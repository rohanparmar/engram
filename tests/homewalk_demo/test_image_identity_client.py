"""Closed SDK transport replies; these synthetic peers are not receiver proof."""

import unittest
import copy
import json
from pathlib import Path

from engram.homewalk_client import ImportClientError
from engram.v1.common_pb2 import ENGRAM_ERROR_CODE_UNAUTHORIZED
from engram.v1.homewalk_demo_pb2 import HomewalkFailure
from source_evidence_peer import peer
from test_image_teaching_client import MEMORY, MEMORY_VARY, reply, sample as teaching_sample


def sample():
    scope, report, source, raw = teaching_sample()
    item = report["items"][0]
    item["image"]["evidence_path"] = item["image"]["evidence_path"].replace("/v1/", "/v2/")
    effects = item["effects"]
    result = {
        "contract_version": "engram.homewalk-human-image-identity/v1",
        "checked_at": report["checked_at"],
        "scope": report["scope"],
        "effects": {
            "assertion_event_id": effects["assertion_event_id"],
            "source_import_id": effects["source_import_id"],
            "entity_id": effects["place_entity_id"],
            "alias_id": effects["place_alias_id"],
        },
        "entity_type": "PLACE",
        "decision": "CREATE_DISTINCT",
        "name": "window desk",
        "image_point": {"x": 0.0, "y": 1.0},
        "reviewer_type": "HUMAN",
        "reviewed_by_actor_id": item["proposed_by_actor_id"],
        "recorded_at": item["recorded_at"],
        "independently_observed": False,
        "relationship_asserted": False,
        "source_import_request_sha256": item["source_import_request_sha256"],
        "image": item["image"],
    }
    return scope, result, source, raw


class ImageIdentityClientTests(unittest.TestCase):
    def test_fresh_identity_read_preserves_original_uncertainty_then_denies_without_cache(self):
        from engram.homewalk_image_identity_client import read_image_identity

        scope, report, _, _ = sample()
        effect = report["effects"]
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        with peer(
            [reply(report), (403, "application/x-protobuf", [], denied)], vary=MEMORY_VARY
        ) as (base, received):
            args = (base, MEMORY, scope, effect["source_import_id"], effect["assertion_event_id"])
            result = read_image_identity(*args)
            self.assertEqual(result.report, report)
            result.report.clear()
            self.assertEqual(result.report, report)
            self.assertNotIn("window desk", repr(result))
            with self.assertRaises(ImportClientError) as caught:
                read_image_identity(*args)
            self.assertEqual(caught.exception.status, 403)
            self.assertFalse(caught.exception.outcome_unknown)
        self.assertEqual(
            [path for path, _ in received],
            [
                f"/v2/homewalk/source-imports/{effect['source_import_id']}/image-identities/{effect['assertion_event_id']}"
            ]
            * 2,
        )

    def test_write_receipt_correlates_exact_pair_and_rejects_teaching_effects(self):
        from engram.homewalk_image_identity_client import consume_image_identity

        _, report, _, _ = sample()
        receipt = {
            "contract_version": report["contract_version"],
            "phase": "IDENTITY_STORED",
            "entity_type": "PLACE",
            "effects": report["effects"],
        }
        changed = copy.deepcopy(receipt)
        changed["effects"]["claim_id"] = report["effects"]["entity_id"]
        with peer([reply(receipt), reply(changed)], vary="X-Engram-Import-Capability") as (
            base,
            received,
        ):
            args = (
                base,
                MEMORY,
                report["effects"]["source_import_id"],
                report["effects"]["assertion_event_id"],
            )
            self.assertEqual(consume_image_identity(*args).report, receipt)
            with self.assertRaises(ImportClientError) as caught:
                consume_image_identity(*args)
            self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
            self.assertTrue(caught.exception.outcome_unknown)
        self.assertEqual(len(received), 2)

    def test_closed_read_refuses_forged_scope_identity_semantics_and_clock_precision(self):
        from engram.homewalk_image_identity_client import read_image_identity

        scope, report, _, _ = sample()
        changes = [
            (("scope", "purpose"), "another"),
            (("effects", "assertion_event_id"), report["effects"]["entity_id"]),
            (("effects", "claim_id"), report["effects"]["entity_id"]),
            (("entity_type",), "PERSON"),
            (("reviewer_type",), "MODEL"),
            (("relationship_asserted",), True),
            (("independently_observed",), True),
            (("decision",), "SELECT_EXISTING"),
            (("image_point", "x"), True),
            (("recorded_at", "nanos"), 19),
            (("image", "clocks", "source_time", "uncertainty_ns"), 18446744073709551615),
            (("image", "evidence_path"), "https://untrusted.invalid/evidence"),
        ]
        replies = []
        for path, value in changes:
            changed = copy.deepcopy(report)
            target = changed
            for part in path[:-1]:
                target = target[part]
            target[path[-1]] = value
            replies.append(reply(changed))
        replies.append(
            (
                200,
                "application/json",
                [],
                reply(report)[3][:-1] + b',"relationship_asserted":false}',
            )
        )
        with peer(replies, vary=MEMORY_VARY) as (base, _):
            for index in range(len(replies)):
                with self.subTest(index=index), self.assertRaises(ImportClientError) as caught:
                    read_image_identity(
                        base,
                        MEMORY,
                        scope,
                        report["effects"]["source_import_id"],
                        report["effects"]["assertion_event_id"],
                    )
                self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
                self.assertFalse(caught.exception.outcome_unknown)

    def test_published_json_schema_keeps_identity_distinct_from_a_teaching(self):
        import jsonschema
        from referencing import Registry, Resource

        root = Path(__file__).resolve().parents[2] / "config/schema"
        schemas = [
            json.loads((root / name).read_text())
            for name in (
                "homewalk-image-teaching-v1.schema.json",
                "homewalk-image-teaching-v2.schema.json",
                "homewalk-image-identity-v1.schema.json",
            )
        ]
        registry = Registry().with_resources(
            (schema["$id"], Resource.from_contents(schema)) for schema in schemas
        )
        jsonschema.Draft202012Validator.check_schema(schemas[-1])
        validator = jsonschema.Draft202012Validator(schemas[-1], registry=registry)
        _, report, _, _ = sample()
        validator.validate(report)
        for extra in (
            {"claim_status": "PROPOSED"},
            {"relationship_asserted": True},
            {"entity_type": "PERSON"},
        ):
            self.assertFalse(validator.is_valid(report | extra))
        source = {
            "contractVersion": "engram.homewalk-human-image-identity-admission/v1",
            "eventId": report["effects"]["assertion_event_id"],
            "disposition": "ACCEPTED",
            "admissionScope": "local-development-only",
        }
        jsonschema.Draft202012Validator(
            schemas[-1]["$defs"]["source_receipt"], registry=registry
        ).validate(source)


if __name__ == "__main__":
    unittest.main()
