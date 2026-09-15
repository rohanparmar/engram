"""Closed public correction/history transport; synthetic replies are not receiver proof."""

import copy
import unittest

from engram.homewalk_client import ImportClientError
from engram.v1.common_pb2 import ENGRAM_ERROR_CODE_UNAUTHORIZED
from engram.v1.homewalk_demo_pb2 import HomewalkFailure
from source_evidence_peer import peer
from test_image_teaching_client import MEMORY, MEMORY_VARY, reply, sample as teaching_sample


def sample():
    scope, report, source, raw = teaching_sample()
    original = report["items"][0]
    original["image"]["evidence_path"] = original["image"]["evidence_path"].replace("/v1/", "/v2/")
    identity = lambda tail: f"01989abc-0000-7000-8000-0000000000{tail}"
    correction = {
        "effects": {
            "correction_event_id": identity("20"),
            "assertion_event_id": original["effects"]["assertion_event_id"],
            "source_import_id": original["effects"]["source_import_id"],
            "target_claim_id": original["effects"]["claim_id"],
            "claim_id": identity("21"),
            "object_entity_id": original["effects"]["object_entity_id"],
            "place_entity_id": identity("22"),
            "corrects_edge_id": identity("23"),
            "evidence_edge_id": identity("24"),
        },
        "claim_status": "PROPOSED",
        "proposer_type": "HUMAN",
        "predicate": "normal_location",
        "proposed_by_actor_id": original["proposed_by_actor_id"],
        "initial_confidence": 0.0,
        "initial_confidence_ieee754_hex": "0000000000000000",
        "world_valid_time": copy.deepcopy(original["world_valid_time"]),
        "recorded_at": {"seconds": "1767225600", "nanos": 18},
        "independently_observed": False,
        "reason": "The usual place is the office shelf.",
        "source_import_request_sha256": original["source_import_request_sha256"],
        "evidence_path": original["image"]["evidence_path"],
    }
    report["contract_version"] = "engram.homewalk-image-teaching-history/v1"
    report["items"] = [
        {
            "original": original,
            "corrections": [correction],
            "current_claim_id": correction["effects"]["claim_id"],
        }
    ]
    return scope, report, source, raw


class ImageCorrectionClientTests(unittest.TestCase):
    def test_published_history_schema_preserves_closed_testimony_and_chain_bounds(self):
        import json
        from pathlib import Path
        import jsonschema
        from referencing import Registry, Resource

        root = Path(__file__).resolve().parents[2]
        schemas = [
            json.loads((root / "config/schema" / filename).read_text())
            for filename in (
                "homewalk-image-teaching-v1.schema.json",
                "homewalk-image-teaching-v2.schema.json",
                "homewalk-image-correction-v1.schema.json",
            )
        ]
        registry = Registry().with_resources(
            (schema["$id"], Resource.from_contents(schema)) for schema in schemas
        )
        jsonschema.Draft202012Validator.check_schema(schemas[-1])
        validator = jsonschema.Draft202012Validator(schemas[-1], registry=registry)
        _, original, _, _ = sample()
        validator.validate(original)
        for path, value in [
            (("authority",), "invented"),
            (("items", 0, "original", "authority"), "invented"),
            (("items", 0, "corrections", 0, "claim_status"), "ACCEPTED"),
            (("items", 0, "corrections", 0, "independently_observed"), True),
            (("items", 0, "corrections", 0, "reason"), ""),
            (("items", 0, "corrections"), original["items"][0]["corrections"] * 33),
        ]:
            changed = copy.deepcopy(original)
            target = changed
            for key in path[:-1]:
                target = target[key]
            target[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(jsonschema.ValidationError):
                validator.validate(changed)

    def test_fresh_history_cli_returns_facts_then_empty_stdout_on_denial(self):
        import json
        from pathlib import Path
        import tempfile
        from test_memory_cli import command

        scope, report, _, _ = sample()
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        with (
            tempfile.TemporaryDirectory() as directory,
            peer(
                [reply(report), (403, "application/x-protobuf", [], denied)], vary=MEMORY_VARY
            ) as (base, received),
        ):
            root = Path(directory)
            scope_file = root / "scope.pb"
            scope_file.write_bytes(scope.SerializeToString(deterministic=True))
            arguments = (
                "personal-history-query",
                "--api",
                base,
                "--scope",
                str(scope_file),
                "--object-name",
                "camera / α",
            )
            first = command(root, *arguments, credentials={"memory_capability": MEMORY})
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertEqual(json.loads(first.stdout), report)
            second = command(root, *arguments, credentials={"memory_capability": MEMORY})
            self.assertEqual(second.returncode, 1, second.stderr)
            self.assertEqual(second.stdout, b"")
            self.assertEqual(json.loads(second.stderr)["error"]["status"], 403)
            self.assertEqual(sorted(path.name for path in root.iterdir()), ["scope.pb"])
            self.assertEqual(len(received), 2)

    def test_evidence_requeries_history_and_discards_it_when_bytes_are_revoked(self):
        from engram.homewalk_image_correction_client import read_image_teaching_history_evidence
        from test_image_teaching_client import EVIDENCE, EVIDENCE_VARY
        from test_source_evidence_client import success

        scope, report, source, raw = sample()
        source["contract_version"] = "engram.homewalk-source-evidence/v2"
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        item = report["items"][0]
        headers = [
            (key, source["contract_version"] if key == "X-Engram-Homewalk-Contract" else value)
            for key, value in success(source, raw)[0][2]
        ]
        for revoked in (False, True):
            responses = [reply(report)] + success(source, raw, headers=headers)
            if revoked:
                responses[-1] = (403, "application/x-protobuf", [], denied)
            with (
                self.subTest(revoked=revoked),
                peer(responses, vary=[MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY]) as (
                    base,
                    received,
                ),
            ):
                call = lambda: read_image_teaching_history_evidence(
                    base,
                    MEMORY,
                    EVIDENCE,
                    scope,
                    item["original"]["effects"]["object_entity_id"],
                    item["original"]["effects"]["assertion_event_id"],
                )
                if revoked:
                    with self.assertRaises(ImportClientError) as caught:
                        call()
                    self.assertEqual(caught.exception.status, 403)
                else:
                    result = call()
                    self.assertEqual(result.history, item)
                    self.assertEqual(result.source.mcap_bytes, raw)
                    self.assertNotIn("camera", repr(result))
                self.assertEqual(len(received), 3)

    def test_history_evidence_cli_publishes_only_after_all_current_reads(self):
        import json
        from pathlib import Path
        import tempfile
        from test_memory_cli import command
        from test_image_teaching_client import EVIDENCE, EVIDENCE_VARY
        from test_source_evidence_client import success

        scope, report, source, raw = sample()
        source["contract_version"] = "engram.homewalk-source-evidence/v2"
        headers = [
            (key, source["contract_version"] if key == "X-Engram-Homewalk-Contract" else value)
            for key, value in success(source, raw)[0][2]
        ]
        item = report["items"][0]
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        for revoked in (False, True):
            responses = [reply(report)] + success(source, raw, headers=headers)
            if revoked:
                responses[-1] = (403, "application/x-protobuf", [], denied)
            with (
                self.subTest(revoked=revoked),
                tempfile.TemporaryDirectory() as directory,
                peer(responses, vary=[MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY]) as (
                    base,
                    received,
                ),
            ):
                root = Path(directory)
                scope_file = root / "scope.pb"
                scope_file.write_bytes(scope.SerializeToString(deterministic=True))
                output = root / "original.mcap"
                result = command(
                    root,
                    "personal-history-evidence",
                    "--api",
                    base,
                    "--scope",
                    str(scope_file),
                    "--object-id",
                    item["original"]["effects"]["object_entity_id"],
                    "--assertion",
                    item["original"]["effects"]["assertion_event_id"],
                    "--output",
                    str(output),
                    credentials={"memory_capability": MEMORY, "evidence_capability": EVIDENCE},
                )
                if revoked:
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertEqual(result.stdout, b"")
                    self.assertFalse(output.exists())
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(json.loads(result.stdout), item)
                    self.assertEqual(output.read_bytes(), raw)
                    self.assertEqual(output.stat().st_mode & 0o777, 0o600)
                self.assertEqual(len(received), 3)

    def test_signed_admission_and_exact_correction_retry_use_separate_public_contracts(self):
        from uuid import UUID
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        from engram.crypto import KeyValidity, SigningKeyRecord, admit_event_wire, sign
        from engram.homewalk_image_correction_client import (
            admit_image_correction,
            consume_image_correction,
        )
        from test_image_correction import unsigned_image_correction

        event, intent = unsigned_image_correction()
        wire = sign(
            admit_event_wire(event.SerializeToString(deterministic=True)),
            SigningKeyRecord(
                Ed25519PrivateKey.from_private_bytes(b"x" * 32),
                KeyValidity(1700000000, 0, 1900000000, 0),
            ),
        ).wire
        identity = lambda value: str(UUID(bytes=value))
        admitted = {
            "contractVersion": "engram.homewalk-human-image-correction-admission/v1",
            "eventId": identity(event.event_id),
            "disposition": "ACCEPTED",
            "admissionScope": "local-development-only",
        }
        effect = {
            "correction_event_id": identity(event.event_id),
            "assertion_event_id": identity(intent.image_assertion_event_id),
            "source_import_id": identity(intent.source_import_id),
            "target_claim_id": identity(intent.target_claim_id),
            "claim_id": "01900000-0000-7000-8000-000000000085",
            "object_entity_id": identity(intent.correction.subject_entity_id),
            "place_entity_id": identity(intent.correction.corrected_value.entity_id),
            "corrects_edge_id": "01900000-0000-7000-8000-000000000086",
            "evidence_edge_id": "01900000-0000-7000-8000-000000000087",
        }
        receipt = {
            "contract_version": intent.contract_version,
            "phase": "CORRECTION_STORED",
            "claim_status": "PROPOSED",
            "proposer_type": "HUMAN",
            "effects": effect,
        }
        with peer(
            [reply(admitted), reply(receipt), reply(receipt)],
            vary=[
                "X-Engram-Import-Capability, X-Engram-Review-Capability",
                "X-Engram-Import-Capability",
                "X-Engram-Import-Capability",
            ],
        ) as (base, received):
            self.assertEqual(
                admit_image_correction(base, MEMORY, wire, intent.scope).report, admitted
            )
            for _ in range(2):
                self.assertEqual(
                    consume_image_correction(
                        base,
                        MEMORY,
                        effect["source_import_id"],
                        effect["assertion_event_id"],
                        effect["correction_event_id"],
                    ).report,
                    receipt,
                )
        path = f"/v1/homewalk/source-imports/{effect['source_import_id']}/image-teachings/{effect['assertion_event_id']}/corrections/{effect['correction_event_id']}"
        self.assertEqual(
            [path for path, _ in received],
            ["/v1/homewalk/human-image-correction-assertions", path, path],
        )

    def test_history_preserves_original_and_correction_then_reports_fresh_denial(self):
        from engram.homewalk_image_correction_client import query_image_teaching_history

        scope, report, _, _ = sample()
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        with peer(
            [reply(report), (403, "application/x-protobuf", [], denied)], vary=MEMORY_VARY
        ) as (base, received):
            result = query_image_teaching_history(base, MEMORY, scope, object_name="camera / α")
            self.assertEqual(result.report, report)
            result.report.clear()
            self.assertEqual(result.report, report)
            self.assertNotIn("camera", repr(result))
            with self.assertRaises(ImportClientError) as caught:
                query_image_teaching_history(base, MEMORY, scope, object_name="camera / α")
            self.assertEqual(
                (caught.exception.code, caught.exception.status), ("REMOTE_FAILURE", 403)
            )
            self.assertFalse(caught.exception.outcome_unknown)
        self.assertEqual(
            [path for path, _ in received],
            ["/v1/homewalk/image-teaching-history?object_name=camera%20%2F%20%CE%B1"] * 2,
        )
        self.assertTrue(
            all(
                headers["X-Engram-Homewalk-Contract"] == report["contract_version"]
                for _, headers in received
            )
        )

    def test_history_refuses_forged_chain_author_time_evidence_and_signed_intent(self):
        from engram.homewalk_image_correction_client import query_image_teaching_history

        scope, report, _, _ = sample()
        item = report["items"][0]
        variants = []
        edits = [
            (("current_claim_id",), item["original"]["effects"]["claim_id"]),
            (
                ("corrections", 0, "effects", "target_claim_id"),
                item["corrections"][0]["effects"]["place_entity_id"],
            ),
            (
                ("corrections", 0, "effects", "place_entity_id"),
                item["original"]["effects"]["place_entity_id"],
            ),
            (("corrections", 0, "effects", "claim_id"), item["original"]["effects"]["claim_id"]),
            (
                ("corrections", 0, "proposed_by_actor_id"),
                item["original"]["effects"]["object_entity_id"],
            ),
            (("corrections", 0, "claim_status"), "ACCEPTED"),
            (("corrections", 0, "independently_observed"), True),
            (("corrections", 0, "initial_confidence_ieee754_hex"), "8000000000000000"),
            (("corrections", 0, "world_valid_time", "start", "nanos"), 0),
            (("corrections", 0, "recorded_at", "nanos"), 19),
            (("corrections", 0, "evidence_path"), "/v1/homewalk/evidence"),
            (("corrections", 0, "reason"), "x" * 257),
            (("corrections", 0, "reason"), "a\nb"),
            (("corrections", 0, "reason"), " padded "),
        ]
        for path, changed in edits:
            variant = copy.deepcopy(report)
            owner = variant["items"][0]
            for part in path[:-1]:
                owner = owner[part]
            owner[path[-1]] = changed
            variants.append(reply(variant))
        with peer(variants, vary=MEMORY_VARY) as (base, received):
            for index in range(len(variants)):
                with self.subTest(index=index):
                    with self.assertRaises(ImportClientError) as caught:
                        query_image_teaching_history(base, MEMORY, scope, object_name="camera / α")
                    self.assertEqual(caught.exception.code, "INVALID_RESPONSE")
        self.assertEqual(len(received), len(variants))
