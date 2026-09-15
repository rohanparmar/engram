"""Bounded receiving configuration; no scope, policy or current authority is granted."""

import copy
import json
from pathlib import Path
import unittest

import jsonschema
from referencing import Registry, Resource
from test_local_receiving import configuration

ROOT = Path(__file__).resolve().parents[2]


class BoundedReceiving(unittest.TestCase):
    def test_explicit_bounded_receiving_limits_and_closed_personal_shape(self):
        schema_root = ROOT / "config/schema"
        original = json.loads((schema_root / "homewalk-local-receiving-v1.schema.json").read_text())
        registry = Registry().with_resource(original["$id"], Resource.from_contents(original))
        schema = json.loads((schema_root / "homewalk-local-receiving-v9.schema.json").read_text())
        jsonschema.Draft202012Validator.check_schema(schema)
        checked = jsonschema.Draft202012Validator(schema, registry=registry)
        body = configuration() | {
            "contract_version": "engram.local-homewalk-receiving/v9",
            "personal_source_verification": True,
            "image_teaching": {"entity_privacy_scope": ["captured-human-teaching"]},
            "image_history_contract": "engram.homewalk-image-teaching-history/v1",
        }
        native = body["native_import"]
        native.pop("consent_authority")
        native.pop("receiver_connection")
        native["installation"].pop("hmac_secret")
        native["installation"]["personal_policy"] = {
            "path": "/run/engram/synthetic/personal-policy.json",
            "sha256": "0" * 64,
            "name": "personal-policy",
            "version": "synthetic-v1",
        }
        limits = native["limits"]
        limits["max_corpus_bytes"] = 0
        maxima = [
            (("max_input_bytes",), 2147483648),
            (("max_document_bytes",), 268435456),
            (("archive", "max_archive_bytes"), 1073741824),
            (("archive", "max_decoded_bytes"), 1073741824),
            (("archive", "max_members"), 65536),
            (("tree", "max_parent_digests"), 1000000),
            (("tree", "max_selected_bytes"), 2147483648),
        ]
        for path, maximum in maxima:
            parent = limits
            for key in path[:-1]:
                parent = parent[key]
            parent[path[-1]] = maximum
        checked.validate(body)
        for path, maximum in maxima:
            for invalid in [0, maximum + 1]:
                changed = copy.deepcopy(body)
                parent = changed["native_import"]["limits"]
                for key in path[:-1]:
                    parent = parent[key]
                parent[path[-1]] = invalid
                self.assertFalse(checked.is_valid(changed), (path, invalid))
        for key in body:
            self.assertFalse(checked.is_valid({k: v for k, v in body.items() if k != key}))
            self.assertFalse(checked.is_valid(body | {key: None}))
        for path in [
            ("native_import", "consent_authority"),
            ("native_import", "receiver_connection"),
            ("native_import", "installation", "hmac_secret"),
        ]:
            changed = copy.deepcopy(body)
            parent = changed
            for key in path[:-1]:
                parent = parent[key]
            parent[path[-1]] = native["document_manifest"]
            self.assertFalse(checked.is_valid(changed))
        changed = copy.deepcopy(body)
        changed["native_import"]["limits"]["max_corpus_bytes"] = 1
        self.assertFalse(checked.is_valid(changed))
        for version in [6, 7, 8]:
            old = json.loads(
                (schema_root / f"homewalk-local-receiving-v{version}.schema.json").read_text()
            )
            old_validator = jsonschema.Draft202012Validator(old, registry=registry)
            changed = copy.deepcopy(body)
            changed["contract_version"] = f"engram.local-homewalk-receiving/v{version}"
            if version == 6:
                changed.pop("image_history_contract")
            self.assertFalse(old_validator.is_valid(changed))
            self.assertFalse(checked.is_valid(changed))


if __name__ == "__main__":
    unittest.main()
