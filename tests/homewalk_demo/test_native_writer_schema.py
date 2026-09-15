"""Writer configuration cannot confer trust or default omitted owner choices."""

import copy
import json
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator
from test_local_receiving import objects, at


class NativeWriterSchema(unittest.TestCase):
    def test_explicit_closed_pins_and_canonical_owner_bounds(self):
        root = Path(__file__).resolve().parents[2]
        schema = json.loads(
            (
                root / "config/schema/homewalk-local-native-identity-writer-v1.schema.json"
            ).read_text()
        )
        Draft202012Validator.check_schema(schema)
        validator = Draft202012Validator(schema)
        pin = {"path": "/run/engram/explicit.private", "sha256": "ab" * 32}
        value = {
            "contract_version": "engram.local-native-identity-writer/v1",
            "source_profile_sha256": "cd" * 32,
            "signing_key": pin,
            "identity": {
                "signer_actor_id": "01950000-0000-7000-8000-000000000601",
                "valid_from_seconds": 1700000000,
                "valid_from_nanos": 0,
                "valid_until_seconds": 1900000000,
                "valid_until_nanos": 999999999,
                "model_registrar_profile": pin,
                "privacy_pairs": [
                    {"native": "RESTRICTED", "engram": "PRIVACY_CLASS_SENSITIVE_PERSONAL"}
                ],
                "entity_privacy_scope": ["explicit-private-scope"],
                "merge_minimum_probability": 1.0,
                "merge_probability_tolerance": 0.0,
            },
        }
        validator.validate(value)
        for path, fields in objects(value):
            changed = copy.deepcopy(value)
            at(changed, path)["implicit_grant"] = True
            self.assertFalse(validator.is_valid(changed))
            for field in fields:
                changed = copy.deepcopy(value)
                del at(changed, path)[field]
                self.assertFalse(validator.is_valid(changed))
        for field, invalid in (
            ("merge_minimum_probability", 0),
            ("merge_probability_tolerance", 0.1),
            ("entity_privacy_scope", []),
            ("privacy_pairs", []),
            ("valid_until_nanos", 1000000000),
        ):
            changed = copy.deepcopy(value)
            changed["identity"][field] = invalid
            self.assertFalse(validator.is_valid(changed))
