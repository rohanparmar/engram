"""Independent ancillary relationship oracle, not native capture/owner acceptance."""

import base64
import io
import json
import unittest
import zipfile

from generate_native_observed_binding import OUTPUT, sha, vectors
from generate_native_index_vectors import canonical
from test_native_tree import rebuild_retained


def documents(fixture, case):
    result = [bytes.fromhex(value) for value in fixture["documents_hex"]]
    for position, encoded in case.get("document_overrides_hex", {}).items():
        result[int(position)] = bytes.fromhex(encoded)
    return result


def oracle(docs, case):
    ar = json.loads(case["anchor_utf8"])
    manifest, index = json.loads(docs[1]), json.loads(docs[2])
    ids = [item["anchor_id"] for item in ar["anchors"]]
    if len(ids) != len(set(ids)):
        return "InvalidObservation"
    if ar["session_id"] != manifest["session_id"]:
        return "SessionMismatch"
    members = [entry for entry in index["entries"] if entry["artifact_id"] == ar["artifact_id"]]
    if len(members) != 1:
        return "MemberMismatch"
    member = members[0]
    raw = case["anchor_utf8"].encode()
    if member["kind"] != "ARTIFACT" or (
        member["content_sha256"],
        member["uncompressed_size_bytes"],
    ) != (sha(raw), len(raw)):
        return "MemberMismatch"
    parent = manifest["artifacts"][0]
    if (ar["source_artifact_id"], ar["source_content_sha256"]) != (
        parent["artifact_id"],
        parent["sha256"],
    ):
        return "ParentMismatch"
    if ar["applicability"] != "APPLICABLE" or member["applicability"] != "APPLICABLE":
        return "NotApplicable"
    privacy = ["PUBLIC", "INTERNAL", "CONFIDENTIAL", "RESTRICTED"]
    rank = privacy.index
    if rank(member["privacy_label"]) < rank(ar["privacy_label"]) or rank(ar["privacy_label"]) < max(
        rank(parent["privacy_label"]), rank(manifest["privacy"]["privacy_label"])
    ):
        return "PrivacyMismatch"
    anchor = next((item for item in ar["anchors"] if item["anchor_id"] == case["anchor_id"]), None)
    if anchor is None:
        return "AnchorNotFound"
    if case["declared_kind"] == "OBJECT" and anchor["kind"] != "OBJECT":
        return "KindMismatch"
    return None


class NativeObservedBindingOracle(unittest.TestCase):
    def test_new_fixture_is_reproducible_without_changing_original_sources(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), vectors())

    def test_every_rebuilt_package_preserves_original_members_and_full_hash_tree(self):
        fixture = vectors()
        for case in fixture["cases"]:
            with self.subTest(case=case["name"]):
                docs = documents(fixture, case)
                with zipfile.ZipFile(io.BytesIO(docs[0])) as archive:
                    members = {path: archive.read(path) for path in archive.namelist()}
                self.assertEqual(members["manifest/session.json"], docs[1])
                self.assertEqual(members["index/package-index.json"], docs[2])
                tree, projection, _ = rebuild_retained(
                    {
                        "tree_utf8": docs[5].decode(),
                        "projection_utf8": docs[6].decode(),
                        "index_utf8": docs[2].decode(),
                        "members": {p: base64.b64encode(b).decode() for p, b in members.items()},
                    }
                )
                self.assertEqual(projection["archive_sha256"], sha(docs[0]))
                self.assertEqual(json.loads(docs[3])["hash_tree_root_sha256"], tree["root_sha256"])
                parent = json.loads(docs[1])["artifacts"][0]
                selected = bytes.fromhex(fixture["selected_hex"])
                self.assertEqual(
                    (parent["sha256"], parent["size_bytes"]), (sha(selected), len(selected))
                )
                entries = [
                    e
                    for e in json.loads(docs[2])["entries"]
                    if e["artifact_id"] == parent["artifact_id"]
                ]
                self.assertEqual(len(entries), 1)
                self.assertEqual(members[entries[0]["path"]], selected)

    def test_independent_original_byte_self_hash_and_relationship_verdicts(self):
        fixture = vectors()
        for case in fixture["cases"]:
            with self.subTest(case=case["name"]):
                raw = case["anchor_utf8"].encode()
                ar = json.loads(raw)
                self_hash = ar.pop("artifact_sha256")
                self.assertEqual(self_hash, sha(canonical(ar)))
                self.assertEqual(case["raw_sha256"], sha(raw))
                self.assertEqual(oracle(documents(fixture, case), case), case["expected_error"])


if __name__ == "__main__":
    unittest.main()
