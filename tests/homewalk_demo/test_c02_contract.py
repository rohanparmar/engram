"""Independent Python consumer at the new command seam, not a Homewalk run."""

from pathlib import Path
import base64
import hashlib
import json
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import (
    ContractError,
    MAX_COMMAND_BYTES,
    decode_import_request,
    decode_review_receipt,
)  # noqa: E402
from engram.v1.homewalk_demo_pb2 import HomewalkImportRequest, HomewalkReviewReceipt  # noqa: E402


def uuid(last: int) -> bytes:
    return bytes.fromhex("000000000000700080000000000000") + bytes([last])


def request() -> HomewalkImportRequest:
    return HomewalkImportRequest(
        contract_version="engram.homewalk-import/v1",
        source_session_id="hw:v2:session:synthetic-home",
        source_package_sha256=b"\x11" * 32,
        source_manifest_sha256=b"\x22" * 32,
        source_event_ids=[uuid(1)],
        source_evidence=[{"event_id": uuid(1), "evidence_ref_ordinal": 0}],
        reviewed_candidate_batch_sha256=b"\x33" * 32,
        review_receipt_event_ids=[uuid(2)],
        external_identity_mapping_version="engram.homewalk-identity/v1",
        imported_revision=1,
    )


class ImportContractTest(unittest.TestCase):
    def test_contract_manifest_and_binary_http_projection(self) -> None:
        import yaml
        from engram.v1 import homewalk_demo_pb2

        manifest = json.loads((ROOT / "specs/homewalk-demo/v1/manifest.json").read_text())
        self.assertEqual(manifest["status"], "ENGRAM_OPERATION_CONTRACTS_NOT_RELEASED")
        for entry in manifest["files"]:
            path = ROOT / entry["path"]
            self.assertFalse(path.is_symlink())
            self.assertEqual(
                hashlib.sha256(path.read_bytes()).hexdigest(), entry["sha256"], entry["path"]
            )
        api = yaml.safe_load((ROOT / "api/homewalk-demo-v1.openapi.yaml").read_text())
        self.assertEqual(
            api["x-engram-implementation-status"], "LOCAL_JOURNAL_PENDING_VERIFICATION"
        )
        for path, method in [
            ("/v1/homewalk/imports", "post"),
            ("/v1/homewalk/imports/{import_id}", "get"),
        ]:
            self.assertEqual(
                api["paths"][path][method]["responses"]["408"]["$ref"],
                "#/components/responses/BodyDeadline",
            )
        self.assertEqual(api["security"], [{"ImportCapability": []}])
        self.assertEqual(
            api["components"]["securitySchemes"]["ImportCapability"]["name"],
            "X-Engram-Import-Capability",
        )
        body = api["paths"]["/v1/homewalk/imports"]["post"]["requestBody"]["content"]
        self.assertEqual(set(body), {"application/x-protobuf"})
        for schema in api["components"]["schemas"].values():
            message = schema["x-engram-message"]
            self.assertEqual(
                getattr(homewalk_demo_pb2, message.rsplit(".", 1)[1]).DESCRIPTOR.full_name, message
            )

        def references(node):
            if isinstance(node, dict):
                if "$ref" in node:
                    target = api
                    for segment in node["$ref"].removeprefix("#/").split("/"):
                        target = target[segment]
                for child in node.values():
                    references(child)
            elif isinstance(node, list):
                for child in node:
                    references(child)

        references(api)
        for response in api["components"]["responses"].values():
            self.assertEqual(
                response["headers"]["Cache-Control"]["$ref"], "#/components/headers/NoStore"
            )
            self.assertEqual(
                response["headers"]["Vary"]["$ref"], "#/components/headers/VaryCapability"
            )

    def test_opaque_session_and_present_zero_are_preserved(self) -> None:
        wire = request().SerializeToString(deterministic=True)
        accepted = decode_import_request(wire)
        self.assertEqual(accepted.request.source_session_id, "hw:v2:session:synthetic-home")
        self.assertTrue(accepted.request.source_evidence[0].HasField("evidence_ref_ordinal"))
        self.assertEqual(accepted.request.source_evidence[0].evidence_ref_ordinal, 0)
        self.assertEqual(accepted.original_wire, wire)

    def test_explicit_unresolved_review_binds_candidate_and_source(self) -> None:
        review = HomewalkReviewReceipt(
            contract_version="engram.homewalk-review/v1",
            source_session_id=request().source_session_id,
            source_package_sha256=b"\x11" * 32,
            reviewed_candidate_batch_sha256=b"\x33" * 32,
            candidate_sha256=b"\x44" * 32,
            external_candidate_id="hw:v2:candidate:blue-mug",
            imported_revision=1,
            source_evidence=request().source_evidence,
            decision=4,
            alternative_entity_ids=[uuid(3), uuid(4)],
        )
        decoded = decode_review_receipt(review.SerializeToString(deterministic=True))
        self.assertEqual(decoded.decision, 4)
        self.assertEqual(decoded.target_entity_id, b"")
        self.assertEqual(decoded.candidate_sha256, b"\x44" * 32)

    def test_shared_positive_and_negative_wires(self) -> None:
        corpus = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/commands.json").read_text())
        for case in corpus["cases"]:
            with self.subTest(kind=case["kind"], name=case["name"]):
                wire = bytes.fromhex(case["wire_hex"])
                decode = {"import": decode_import_request, "review": decode_review_receipt}[
                    case["kind"]
                ]
                if case["error"] is not None:
                    with self.assertRaises(ContractError) as error:
                        decode(wire)
                    self.assertEqual(error.exception.code, case["error"])
                else:
                    decoded = decode(wire)
                    if case["kind"] == "import":
                        self.assertEqual(decoded.original_wire, wire)
                        self.assertEqual(decoded.request_sha256.hex(), case["request_sha256"])
                        if case["name"] == "golden":
                            self.assertEqual(wire, request().SerializeToString(deterministic=True))
                        if case["name"] == "large_revision":
                            self.assertEqual(
                                decoded.request.imported_revision, 9_007_199_254_740_993
                            )

    def test_changed_key_content_conflicts_and_typed_view_cannot_mutate_digest(self) -> None:
        original = decode_import_request(request().SerializeToString(deterministic=True))
        original.request.source_session_id = "unretained caller mutation"
        self.assertEqual(original.request.source_session_id, "hw:v2:session:synthetic-home")
        retry = decode_import_request(original.original_wire)
        retry.reconcile_digest(original.request_sha256)
        changed = request()
        changed.source_package_sha256 = b"\x55" * 32
        with self.assertRaisesRegex(ContractError, "^digest_conflict$"):
            decode_import_request(changed.SerializeToString(deterministic=True)).reconcile_digest(
                original.request_sha256
            )

    def test_oversize_is_rejected(self) -> None:
        for decode in (decode_import_request, decode_review_receipt):
            with self.assertRaisesRegex(ContractError, "^invalid_argument$"):
                decode(b"\0" * (MAX_COMMAND_BYTES + 1))

    def test_repr_does_not_echo_source_or_wire(self) -> None:
        value = decode_import_request(request().SerializeToString(deterministic=True))
        self.assertIn("<redacted>", repr(value))
        self.assertNotIn("synthetic-home", repr(value))

    def test_pinned_producer_fixture_preserves_original_source_and_degraded_state(self) -> None:
        # Pinned synthetic Homewalk source, NOT a Swift/device interoperability run.
        encoded = (
            ROOT / "specs/homewalk-demo/v1/fixtures/teaching-selection.json.base64"
        ).read_bytes()
        original = base64.b64decode(b"".join(encoded.splitlines()), validate=True)
        self.assertEqual(len(original), 26188)
        self.assertEqual(
            hashlib.sha256(original).hexdigest(),
            "f3e1ca1a808c6af5defc29ee34728f848fcd27a0615df97c431d552fdb3df4ac",
        )
        fixture = json.loads(original)
        self.assertEqual(fixture["applicability"], "DEGRADED")
        self.assertEqual(len(fixture["markers"]), 11)
        self.assertEqual(len(fixture["selections"]), 4)
        body = request()
        body.source_session_id = fixture["session_id"]
        self.assertEqual(
            decode_import_request(
                body.SerializeToString(deterministic=True)
            ).request.source_session_id,
            fixture["session_id"],
        )
        by_kind = {marker["kind"]: marker for marker in fixture["markers"]}
        self.assertEqual(by_kind["OWNERSHIP"]["semantic_role"], "HUMAN_REPORT")
        self.assertEqual(by_kind["NORMAL_LOCATION"]["semantic_role"], "HUMAN_REPORT")
        self.assertEqual(by_kind["PERMISSION"]["semantic_role"], "HUMAN_REPORT")
        self.assertEqual(by_kind["OWNERSHIP"]["source_time"]["source_domain"], "DEVICE_MONOTONIC")

    def test_event_integrity_and_opaque_wire_rules_are_unchanged(self) -> None:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
        from engram.crypto import (
            admit_event_wire,
            verify,
            KeyValidity,
            VerificationKeyRecord,
            IntegrityError,
        )

        sys.path.insert(0, str(ROOT / "tests/conformance/python"))
        from golden_event import LosslessEnvelope

        key = VerificationKeyRecord(
            Ed25519PublicKey.from_public_bytes(
                bytes.fromhex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
            ),
            KeyValidity(1_700_000_000, 0, 1_900_000_000, 0),
        )
        fixture_dir = ROOT / "tests/fixtures"
        golden = (fixture_dir / "golden_event.pb").read_bytes()
        verify(admit_event_wire(golden), key)
        with self.assertRaises(ContractError):
            decode_import_request(golden)
        for name in ("golden_event_unknown_top_level.pb", "golden_event_unknown_nested.pb"):
            wire = (fixture_dir / name).read_bytes()
            self.assertEqual(LosslessEnvelope.parse(wire).forward_bytes(), wire)
            with self.assertRaises(IntegrityError):
                admit_event_wire(wire)
        for name in ("golden_event_tampered_signature.pb", "golden_event_tampered_payload.pb"):
            with self.assertRaises(IntegrityError):
                verify(admit_event_wire((fixture_dir / name).read_bytes()), key)
        unknown = admit_event_wire(golden).event
        unknown.schema_version = "unknown/v99"
        with self.assertRaises(IntegrityError):
            admit_event_wire(unknown.SerializeToString(deterministic=True))
        with self.assertRaises(IntegrityError):
            admit_event_wire((fixture_dir / "golden_event_wrong_any_type.pb").read_bytes())


if __name__ == "__main__":
    unittest.main()
