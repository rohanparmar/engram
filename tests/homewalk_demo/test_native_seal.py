"""Native receipt algorithm corpus, not cross-repository execution."""

import copy
import json
import unittest

from generate_native_seal import OUTPUT, vectors
from generate_native_tree import ROOT
from test_native_tree import rebuild_retained

try:
    import jsonschema
except ImportError:
    jsonschema = None


class NativeSealOracle(unittest.TestCase):
    def test_independent_oracle_matches_retained_bytes(self):
        self.assertEqual(json.loads(OUTPUT.read_text()), vectors())

    def test_actual_authentication_and_collection_endpoints(self):
        values = vectors()["composition"]["receipts"]
        keys = [bytes.fromhex(v["key_hex"]) for v in values if v["key_hex"]]
        self.assertEqual(set(map(len, keys)), {32, 64, 65, 128})
        documents = [json.loads(v["seal_utf8"]) for v in values]
        self.assertEqual(
            {len(v["container_metadata_differences"]) for v in documents}, {0, 1, 2, 3}
        )
        self.assertTrue({10, 240}.issubset({len(v["destination_path"]) for v in documents}))

    def test_relabelled_tree_counterexample_has_valid_hashes_but_other_index_materials(self):
        values = vectors()
        original = values["composition"]
        other = values["cross_index_substitution"]["other_tree"]
        tree, projection, _ = rebuild_retained(other)
        self.assertEqual(original["archive_sha256"], other["archive_sha256"])
        self.assertNotEqual(original["index_utf8"], other["index_utf8"])
        self.assertNotIn(projection["leaf_bindings"][-1]["member_path"], original["members"])
        receipt = json.loads(values["cross_index_substitution"]["receipt"]["seal_utf8"])
        self.assertEqual(receipt["hash_tree_root_sha256"], tree["root_sha256"])

    @unittest.skipIf(jsonschema is None, "jsonschema unavailable: machine schema check NOT_RUN")
    def test_closed_machine_schema_required_nulls_and_bounded_fields(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-package-receipts-v1.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        for receipt in vectors()["composition"]["receipts"]:
            for target in ("seal_utf8", "verification_utf8"):
                doc = json.loads(receipt[target])
                validator.validate(doc)
                for key in doc:
                    missing = copy.deepcopy(doc)
                    del missing[key]
                    self.assertFalse(validator.is_valid(missing), key)
                extra = doc | {"qualified": True}
                self.assertFalse(validator.is_valid(extra))
        values = vectors()
        self.assertFalse(
            validator.is_valid(json.loads(values["empty_basename_receipt"]["seal_utf8"]))
        )
        for receipt in values["basename_positive_receipts"]:
            validator.validate(json.loads(receipt["seal_utf8"]))


if __name__ == "__main__":
    unittest.main()
