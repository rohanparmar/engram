"""Closed HTTP source-evidence representation and exact integer bounds."""

import copy
import json
from pathlib import Path
import unittest

import jsonschema
import yaml

from test_source_evidence_client import sample

ROOT = Path(__file__).resolve().parents[2]


class SourceEvidenceContractTests(unittest.TestCase):
    def test_closed_metadata_and_exact_numeric_bounds(self):
        schema = json.loads(
            (ROOT / "config/schema/homewalk-source-evidence-v1.schema.json").read_text()
        )
        jsonschema.Draft202012Validator.check_schema(schema)
        validator = jsonschema.Draft202012Validator(schema)
        _, _, original, _ = sample()
        validator.validate(original)
        changes = [
            (("unknown",), True),
            (("scope", "organization_id"), "unexpected"),
            (("receipt_revision",), "0"),
            (("receipt_revision",), str(2**64)),
            (("checked_at", "nanos"), "1000000000"),
            (("projection_bytes",), str(67_108_865)),
            (("messages",), []),
            (("messages",), original["messages"] * 257),
            (("reference_ordinal",), "00"),
        ]
        for path, value in changes:
            variant = copy.deepcopy(original)
            owner = variant
            for part in path[:-1]:
                owner = owner[part]
            owner[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(jsonschema.ValidationError):
                validator.validate(variant)

    def test_two_public_reads_require_both_capabilities_and_describe_typed_failures(self):
        api = yaml.safe_load((ROOT / "api/homewalk-source-evidence-v1.openapi.yaml").read_text())
        self.assertEqual(api["security"], [{"MemoryCapability": [], "EvidenceCapability": []}])
        self.assertEqual(len(api["paths"]), 2)
        for path, item in api["paths"].items():
            self.assertTrue(path.startswith("/v1/homewalk/source-imports/"))
            self.assertNotIn("requestBody", item["get"])
            self.assertEqual(
                set(item["get"]["responses"]),
                {"200", "400", "403", "408", "409", "413", "415", "503"},
            )
        self.assertEqual(
            api["components"]["headers"]["Vary"]["schema"]["const"],
            "X-Engram-Memory-Capability, X-Engram-Evidence-Capability",
        )


if __name__ == "__main__":
    unittest.main()
