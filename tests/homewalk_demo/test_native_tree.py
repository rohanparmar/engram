"""Independent oracle conformance, not a native execution or ZIP fixture."""

import base64
import copy
import json
import unittest

from generate_native_tree import OUTPUT, ROOT, PROFILES, rebuild, sha, vectors

try:
    import jsonschema
except ImportError:
    jsonschema = None


def rebuild_retained(case):
    tree = json.loads(case["tree_utf8"])
    document = json.loads(case["projection_utf8"])
    members = {path: base64.b64decode(raw) for path, raw in case["members"].items()}
    index = json.loads(case["index_utf8"])
    assert members["index/package-index.json"] == case["index_utf8"].encode()
    assert set(members) == {entry["path"] for entry in index["entries"]} | {
        "index/package-index.json"
    }
    for entry in index["entries"]:
        assert sha(members[entry["path"]]) == entry["content_sha256"]
        assert len(members[entry["path"]]) == entry["uncompressed_size_bytes"]
    leaves = copy.deepcopy(tree["leaves"])
    assert len(leaves) == len(document["leaf_bindings"])
    for i, (leaf, binding) in enumerate(zip(leaves, document["leaf_bindings"], strict=True)):
        assert i == binding["leaf_index"]
        raw = members[binding["member_path"]]
        start, length = binding["offset_bytes"], binding["length_bytes"]
        assert 0 <= start < start + length <= len(raw)
        leaf["content_sha256"] = sha(raw[start : start + length])
        leaf["length_bytes"] = length
    expected, receipt = rebuild(document["build_request"], leaves)
    assert tree == expected
    assert document["native_receipt"] == receipt
    assert document["hash_tree_exact_sha256"] == sha(case["tree_utf8"].encode())
    return tree, document, members


class NativeTreeOracle(unittest.TestCase):
    @unittest.skipIf(
        jsonschema is None, "jsonschema unavailable: explicit machine-schema check not run"
    )
    def test_closed_schema_and_final_payload_profiles(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-tree-verification-document-v1.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        for case in vectors()["cases"]:
            projection = json.loads(case["projection_utf8"])
            validator.validate(projection)
            changed = copy.deepcopy(projection)
            changed["qualified"] = True
            self.assertFalse(validator.is_valid(changed))
            changed = copy.deepcopy(projection)
            del changed["build_request"]["degraded_state"]
            self.assertFalse(validator.is_valid(changed))
        for case in vectors()["invalid_final_payload_cases"]:
            projection = json.loads(case["projection_utf8"])
            binding = projection["leaf_bindings"][-1]
            raw = base64.b64decode(case["members"][binding["member_path"]])
            if projection["final_receipt_payload_profile"] == PROFILES[2]:
                subschema = {"$defs": schema["$defs"], "$ref": "#/$defs/finalReceiptText"}
                if raw.endswith(b"\n\n"):
                    self.assertFalse(
                        jsonschema.Draft202012Validator(subschema).is_valid(raw.decode())
                    )

    def test_exact_full_tree_and_receipt_vectors(self):
        actual = json.loads(OUTPUT.read_text())
        self.assertEqual(actual, vectors())
        for case in actual["cases"]:
            tree, document, _ = rebuild_retained(case)
            self.assertEqual(tree["root_sha256"], case["expected_root"])
            self.assertEqual(document["native_receipt"]["input_sha256"], case["expected_input"])

    def test_mutation_of_every_retained_leaf_is_detected(self):
        case = vectors()["cases"][0]
        for binding in json.loads(case["projection_utf8"])["leaf_bindings"]:
            mutated = copy.deepcopy(case)
            path = binding["member_path"]
            raw = bytearray(base64.b64decode(mutated["members"][path]))
            raw[binding["offset_bytes"]] ^= 1
            mutated["members"][path] = base64.b64encode(raw).decode()
            with self.assertRaises(AssertionError):
                rebuild_retained(mutated)

    def test_final_payload_counterexamples_have_valid_native_hash_recipes(self):
        for case in vectors()["invalid_final_payload_cases"]:
            # Native build/verify hashes alone do not parse receipt payloads.
            # These must fail the separately named receiving payload profile.
            rebuild_retained(case)

    def test_original_request_privacy_changes_input_not_content_root(self):
        cases = vectors()["cases"]
        self.assertEqual(cases[0]["expected_root"], cases[3]["expected_root"])
        self.assertNotEqual(cases[0]["expected_input"], cases[3]["expected_input"])


if __name__ == "__main__":
    unittest.main()
