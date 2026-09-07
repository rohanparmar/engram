"""Closed receiving shapes, not signatures, native execution or permission."""

import base64
import copy
import json
from pathlib import Path
import unittest

import jsonschema

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "specs/homewalk-demo/v1/fixtures"
SCHEMA = ROOT / "config/schema/homewalk-current-consent-v1.schema.json"


def documents():
    vectors = json.loads((FIXTURES / "current-consent.json").read_text())
    enrollment = json.loads(vectors["enrollment_utf8"])

    def source(value):
        return json.loads(base64.b64decode(value["bytes_base64"], validate=True))

    return {
        "authority": json.loads((FIXTURES / "current-consent-profile.json").read_text()),
        "enrollment": enrollment,
        "coverage": source(enrollment["coverage"]),
        "delegation": source(enrollment["participant_authorities"][0]["verification"]),
        "append": json.loads(vectors["append_utf8"]),
        "binding": json.loads(vectors["binding_utf8"]),
        "suspension": json.loads(
            json.loads((FIXTURES / "current-consent-lifecycle.json").read_text())["suspension"][
                "valid"
            ]["command_utf8"]
        ),
    }


def objects(value, path=()):
    if isinstance(value, dict):
        yield path, value
        for key, child in value.items():
            yield from objects(child, (*path, key))
    elif isinstance(value, list):
        for index, child in enumerate(value):
            yield from objects(child, (*path, index))


def at(value, path):
    for key in path:
        value = value[key]
    return value


class CurrentConsentSchema(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        schema = json.loads(SCHEMA.read_text())
        jsonschema.Draft202012Validator.check_schema(schema)
        cls.validator = jsonschema.Draft202012Validator(
            schema, format_checker=jsonschema.Draft202012Validator.FORMAT_CHECKER
        )

    def test_original_seven_receiving_shapes(self):
        for name, document in documents().items():
            with self.subTest(shape=name):
                self.validator.validate(document)

    def test_every_nested_object_is_closed_and_every_field_is_required_and_typed(self):
        cases = 0
        for name, document in documents().items():
            for path, original in objects(document):
                unknown = copy.deepcopy(document)
                at(unknown, path)["unrecognized_critical_field"] = "deny"
                with self.subTest(shape=name, path=path, change="unknown"):
                    self.assertFalse(self.validator.is_valid(unknown))
                cases += 1
                for field in original:
                    for change in ("missing", "null", "boolean"):
                        changed = copy.deepcopy(document)
                        target = at(changed, path)
                        if change == "missing":
                            del target[field]
                        else:
                            target[field] = None if change == "null" else True
                        with self.subTest(shape=name, path=path, field=field, change=change):
                            self.assertFalse(self.validator.is_valid(changed))
                        cases += 1
        self.assertEqual(
            cases, 402, "all seven retained shapes and their nested fields are exercised"
        )

    def test_version_and_scalar_limits_fail_closed(self):
        for name, document in documents().items():
            changed = document | {"contract_version": "engram.current-consent-unknown/v99"}
            with self.subTest(shape=name):
                self.assertFalse(self.validator.is_valid(changed))
        vectors = documents()
        for shape, field, values in (
            ("authority", "maximum_corpus_bytes", [0, 67_108_865, 1.5]),
            ("authority", "source_purpose", ["*", "two words", "x" * 257]),
            ("authority", "native_revision", ["0" * 40, ""]),
            ("enrollment", "imported_revision", [0, 18_446_744_073_709_551_616, 1.5]),
            ("enrollment", "participant_authorities", [[], [{}] * 65]),
            ("enrollment", "use_mappings", [[], [{}] * 65]),
            ("coverage", "training_permission", ["GRANTED", "OPTIONAL"]),
            ("append", "expected_revision", [0, 9_223_372_036_854_775_807, 1.5]),
            ("append", "request_id", ["enrollment", "*", "", "x" * 129]),
            ("append", "expected_head_sha256", ["A" * 64, "0" * 63]),
            ("binding", "imported_revision", [0, -1]),
            ("suspension", "reason", ["RESUME", "", "ERASED"]),
            (
                "delegation",
                "assertions",
                [[], ["EXPLICIT_CONSENT"], ["EXPLICIT_REVOCATION", "EXPLICIT_CONSENT"]],
            ),
        ):
            for value in values:
                with self.subTest(shape=shape, field=field, value=value):
                    self.assertFalse(self.validator.is_valid(vectors[shape] | {field: value}))

    def test_suspension_shape_is_not_signature_or_retry_authorization(self):
        vectors = json.loads((FIXTURES / "current-consent-lifecycle.json").read_text())[
            "suspension"
        ]
        for name in ("valid", "wrong_signer", "changed_retry"):
            with self.subTest(vector=name):
                self.validator.validate(json.loads(vectors[name]["command_utf8"]))
        for name in ("unknown_reason", "unknown_field"):
            with self.subTest(vector=name):
                self.assertFalse(self.validator.is_valid(json.loads(vectors[name]["command_utf8"])))

    def test_source_is_an_exact_base64_container_not_a_decoded_json_substitute(self):
        document = documents()["append"]
        for value in ("", "AA", "AA=", "AA==\n", "AB==", {"decoded": "not original bytes"}):
            changed = copy.deepcopy(document)
            changed["corpus"]["bytes_base64"] = value
            with self.subTest(value=value):
                self.assertFalse(self.validator.is_valid(changed))

    def test_key_timestamps_are_checked_not_silently_ignored_formats(self):
        document = documents()["authority"]
        for value in (
            "not-a-time",
            "2026-02-30T00:00:00Z",
            "2026-01-01T00:00:00",
            "2026-01-01T00:00:00+25:00",
        ):
            changed = copy.deepcopy(document)
            changed["enrollment_key"]["not_before_utc"] = value
            with self.subTest(value=value):
                self.assertFalse(self.validator.is_valid(changed))


if __name__ == "__main__":
    unittest.main()
