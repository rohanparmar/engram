"""Exact synthetic native composition, not native execution or import acceptance."""

import base64
import copy
import io
import json
import unittest
import zipfile

from generate_native_composition import OUTPUT, ROOT, build, fixtures, sha
from generate_native_consent import oracle_decision, rebind, vectors
from test_native_tree import rebuild_retained

try:
    import jsonschema
except ImportError:
    jsonschema = None


def documents(value):
    return {
        item["role"]: base64.b64decode(item["base64"], validate=True) for item in value["documents"]
    }


class NativeCompositionOracle(unittest.TestCase):
    def test_supplied_authority_corpus_is_preserved_in_the_complete_package(self):
        inputs = vectors()
        authority = inputs["corpus"]["consents"][0]["authority"]
        authority["evidence_sha256"] = sha(b"synthetic explicit self attestation")
        authority["verification_receipt_sha256"] = sha(b"synthetic signed delegation")
        rebind(inputs["corpus"])
        before = copy.deepcopy(inputs)
        bundle = build(consent_inputs=inputs)
        self.assertEqual(inputs, before, "fixture composition must not mutate signed inputs")
        self.assertEqual(json.loads(bundle["consent_corpus_utf8"]), before["corpus"])
        self.assertEqual(bundle["consent_request"], before["request"])
        docs = documents(bundle)
        decision, receipt = oracle_decision(before["corpus"], before["request"])
        self.assertEqual(decision, "CONSISTENT")
        self.assertEqual(json.loads(docs["CONSENT_RECEIPT"]), receipt)
        actual_manifest = json.loads(docs["SESSION_MANIFEST"])
        self.assertEqual(
            actual_manifest["privacy"]["consent"]["receipt_sha256"],
            before["corpus"]["consents"][0]["operation_receipt_sha256"],
        )
        self.assertNotEqual(docs["ARCHIVE"], documents(build())["ARCHIVE"])
        with zipfile.ZipFile(io.BytesIO(docs["ARCHIVE"])) as archive:
            self.assertEqual(archive.read("manifest/session.json"), docs["SESSION_MANIFEST"])
            self.assertEqual(archive.read("index/package-index.json"), docs["PACKAGE_INDEX"])
        for item in bundle["documents"]:
            self.assertEqual(item["exact_sha256"], sha(docs[item["role"]]))
            self.assertEqual(item["byte_count"], len(docs[item["role"]]))

    def test_retained_fixture_is_reproducible_and_both_scopes_are_distinct(self):
        value = json.loads(OUTPUT.read_text())
        self.assertEqual(value, fixtures())
        self.assertNotEqual(
            value["expected"]["native_session_id"],
            value["other_scope"]["expected"]["native_session_id"],
        )
        self.assertNotEqual(documents(value)["ARCHIVE"], documents(value["other_scope"])["ARCHIVE"])

    def test_ten_original_documents_share_actual_members_and_all_seven_leaf_classes(self):
        value = json.loads(OUTPUT.read_text())
        for bundle in (value, value["other_scope"]):
            docs = documents(bundle)
            self.assertEqual(len(docs), 10)
            for item in bundle["documents"]:
                self.assertEqual(item["exact_sha256"], sha(docs[item["role"]]))
                self.assertEqual(item["byte_count"], len(docs[item["role"]]))
            with zipfile.ZipFile(io.BytesIO(docs["ARCHIVE"])) as archive:
                members = {path: archive.read(path) for path in archive.namelist()}
                self.assertEqual(len(members), len(archive.infolist()))
            self.assertEqual(members["manifest/session.json"], docs["SESSION_MANIFEST"])
            self.assertEqual(members["index/package-index.json"], docs["PACKAGE_INDEX"])
            tree, projection, _ = rebuild_retained(
                {
                    "tree_utf8": docs["HASH_TREE"].decode(),
                    "projection_utf8": docs["TREE_VERIFICATION_RECEIPT"].decode(),
                    "index_utf8": docs["PACKAGE_INDEX"].decode(),
                    "members": {p: base64.b64encode(raw).decode() for p, raw in members.items()},
                }
            )
            self.assertEqual(len({leaf["kind"] for leaf in tree["leaves"]}), 7)
            self.assertEqual(projection["archive_sha256"], sha(docs["ARCHIVE"]))
            self.assertEqual(
                json.loads(docs["SEAL_RECEIPT"])["hash_tree_root_sha256"], tree["root_sha256"]
            )
            mcap = members[bundle["member_paths"]["evidence"]]
            self.assertEqual(mcap, members[bundle["member_paths"]["stream"]])
            expected = json.loads(
                (ROOT / "adapters/mcap/fixtures/synthetic-two-channel.expected.json").read_text()
            )
            self.assertEqual(sha(mcap), expected["artifact"]["sha256"])
            anchor = json.loads(members[bundle["member_paths"]["anchor"]])
            self.assertEqual(anchor["source_content_sha256"], sha(mcap))
            self.assertEqual(anchor["session_id"], tree["session_id"])

    def test_original_corpus_reproduces_exact_historical_receipt_not_future_permission(self):
        value = json.loads(OUTPUT.read_text())
        for bundle in (value, value["other_scope"]):
            corpus = json.loads(bundle["consent_corpus_utf8"])
            request = bundle["consent_request"]
            decision, receipt = oracle_decision(corpus, request)
            self.assertEqual(decision, "CONSISTENT")
            self.assertEqual(receipt, json.loads(documents(bundle)["CONSENT_RECEIPT"]))
            decision, receipt = oracle_decision(
                corpus, request | {"commit_at_utc": "2026-06-01T00:00:00Z"}
            )
            self.assertEqual(decision, "RevocationRace")
            self.assertIsNone(receipt)

    @unittest.skipIf(
        jsonschema is None, "jsonschema unavailable: explicit machine schema check NOT_RUN"
    )
    def test_existing_closed_receiving_schemas_accept_actual_composed_documents(self):
        schema_paths = {
            "SEAL_RECEIPT": "config/schema/homewalk-package-receipts-v1.schema.json",
            "PACKAGE_VERIFICATION_RECEIPT": "config/schema/homewalk-package-receipts-v1.schema.json",
            "TREE_VERIFICATION_RECEIPT": "config/schema/homewalk-tree-verification-document-v1.schema.json",
            "MANIFEST_VALIDATION_RECEIPT": "specs/homewalk-demo/v1/manifest-validation-receipt-v1.schema.json",
            "CONSENT_RECEIPT": "config/schema/homewalk-native-consent-receipt-v1.schema.json",
            "EXPORT_RECEIPT": "config/schema/homewalk-native-export-receipt-v1.schema.json",
        }
        value = json.loads(OUTPUT.read_text())
        for bundle in (value, value["other_scope"]):
            docs = documents(bundle)
            for role, path in schema_paths.items():
                schema = json.loads((ROOT / path).read_text())
                jsonschema.Draft202012Validator.check_schema(schema)
                jsonschema.Draft202012Validator(schema).validate(json.loads(docs[role]))
            schema = json.loads(
                (ROOT / "config/schema/homewalk-consent-corpus-v1.schema.json").read_text()
            )
            jsonschema.Draft202012Validator(schema).validate(
                json.loads(bundle["consent_corpus_utf8"])
            )


if __name__ == "__main__":
    unittest.main()
