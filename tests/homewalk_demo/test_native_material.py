"""Independent synthetic material/assertion evidence, never producer execution."""

import base64
import io
import json
import unittest
import zipfile

from generate_native_composition import ROOT, fixtures, sha
from generate_native_material import OUTPUT, vectors
from test_native_tree import rebuild_retained

try:
    import jsonschema
except ImportError:
    jsonschema = None


def documents(row):
    original = fixtures()
    if row["scope"] == "other":
        original = original["other_scope"]
    docs = [base64.b64decode(item["base64"]) for item in original["documents"]]
    for index, raw in row["document_overrides"].items():
        docs[int(index)] = base64.b64decode(raw, validate=True)
    return docs


class NativeMaterialOracle(unittest.TestCase):
    def test_exact_generator_and_assertion_byte_identities(self):
        expected = vectors()
        self.assertEqual(json.loads(OUTPUT.read_text()), expected)
        for row in expected["cases"]:
            self.assertEqual(sha(bytes.fromhex(row["assertion_hex"])), row["assertion_sha256"])

    def test_all_ten_foreign_documents_and_all_digest_domains_are_explicit(self):
        names = {row["name"] for row in vectors()["cases"]}
        self.assertTrue({f"foreign-document-{i}" for i in range(1, 11)} <= names)
        self.assertTrue({f"asserted-digest-{i}" for i in range(9, 17)} <= names)
        self.assertTrue(
            {
                "indexed-anchor-not-manifest-artifact",
                "nonexistent-manifest-artifact",
                "hmac-consistent-not-authority",
                "repeated-original-member-256",
            }
            <= names
        )

    def test_privacy_counterexamples_rebuild_all_actual_archive_members_and_trees(self):
        for row in vectors()["cases"]:
            if not row["name"].startswith("privacy-"):
                continue
            docs = documents(row)
            with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
                members = {p: archive.read(p) for p in archive.namelist()}
            self.assertEqual(members["manifest/session.json"], docs[1])
            self.assertEqual(members["index/package-index.json"], docs[2])
            tree, _, _ = rebuild_retained(
                {
                    "tree_utf8": docs[5].decode(),
                    "projection_utf8": docs[6].decode(),
                    "index_utf8": docs[2].decode(),
                    "members": {p: base64.b64encode(v).decode() for p, v in members.items()},
                }
            )
            self.assertEqual(json.loads(docs[3])["hash_tree_root_sha256"], tree["root_sha256"])
            self.assertEqual(row["expected_error"], "ExportMismatch")

    @unittest.skipIf(jsonschema is None, "jsonschema unavailable: material schema check NOT_RUN")
    def test_rehashed_access_and_package_documents_remain_shape_valid(self):
        schemas = {
            i: json.loads((ROOT / path).read_text())
            for i, path in (
                (3, "config/schema/homewalk-package-receipts-v1.schema.json"),
                (4, "config/schema/homewalk-package-receipts-v1.schema.json"),
                (8, "config/schema/homewalk-native-consent-receipt-v1.schema.json"),
                (9, "config/schema/homewalk-native-export-receipt-v1.schema.json"),
            )
        }
        for row in vectors()["cases"]:
            docs = documents(row)
            for index, schema in schemas.items():
                jsonschema.Draft202012Validator(
                    schema, format_checker=jsonschema.FormatChecker()
                ).validate(json.loads(docs[index]))

    def test_member_privacy_vectors_rebuild_real_index_without_changing_selected_bytes(self):
        selected = []
        for row in vectors()["cases"]:
            if not row["name"].startswith("member-privacy-"):
                continue
            docs = documents(row)
            with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
                members = {p: archive.read(p) for p in archive.namelist()}
            self.assertEqual(members["manifest/session.json"], docs[1])
            self.assertEqual(members["index/package-index.json"], docs[2])
            rebuild_retained(
                {
                    "tree_utf8": docs[5].decode(),
                    "projection_utf8": docs[6].decode(),
                    "index_utf8": docs[2].decode(),
                    "members": {p: base64.b64encode(raw).decode() for p, raw in members.items()},
                }
            )
            artifact = json.loads(docs[1])["artifacts"][0]
            entry = next(
                e
                for e in json.loads(docs[2])["entries"]
                if e["path"] == f"evidence/streams/{artifact['sha256']}.mcap"
            )
            self.assertEqual(entry["kind"], "EVIDENCE_LOG")
            self.assertIsNone(entry["artifact_id"])
            self.assertEqual(artifact["privacy_label"], "RESTRICTED")
            self.assertEqual(
                entry["privacy_label"], "CONFIDENTIAL" if row["expected_error"] else "RESTRICTED"
            )
            self.assertEqual(
                row["expected_error"],
                "MemberMismatch" if row["name"].endswith("downgraded") else None,
            )
            raw = base64.b64decode(row["selected_members_base64"][0])
            self.assertEqual(raw, members[entry["path"]])
            self.assertEqual(sha(raw), artifact["sha256"])
            self.assertEqual(len(raw), artifact["size_bytes"])
            selected.append(raw)
        self.assertEqual(len(selected), 2)
        self.assertEqual(selected[0], selected[1])

    def test_native_stream_selection_has_no_duplicate_generic_artifact(self):
        row = next(
            row
            for row in vectors()["cases"]
            if row["name"] == "native-evidence-log-without-artifact-duplicate"
        )
        docs = documents(row)
        (artifact,) = json.loads(docs[1])["artifacts"]
        entries = json.loads(docs[2])["entries"]
        self.assertFalse(any(e["artifact_id"] == artifact["artifact_id"] for e in entries))
        (entry,) = [e for e in entries if e["content_sha256"] == artifact["sha256"]]
        self.assertEqual(entry["kind"], "EVIDENCE_LOG")
        self.assertIsNone(entry["artifact_id"])
        self.assertEqual(entry["path"], f"evidence/streams/{artifact['sha256']}.mcap")
        with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
            raw = archive.read(entry["path"])
        self.assertEqual(raw, base64.b64decode(row["selected_members_base64"][0]))
        self.assertEqual(sha(raw), artifact["sha256"])
        self.assertEqual(len(raw), artifact["size_bytes"])


if __name__ == "__main__":
    unittest.main()
