"""Explicit aa9 configuration shapes; no source trust or consent authorization."""

import copy
import json
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource
from test_local_receiving import at, objects

ROOT = Path(__file__).resolve().parents[2]
AA9 = "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f"


def validator(name):
    schema = json.loads((ROOT / "config/schema" / name).read_text())
    Draft202012Validator.check_schema(schema)
    old = json.loads((ROOT / "config/schema/homewalk-current-consent-v1.schema.json").read_text())
    registry = Registry().with_resource(old["$id"], Resource.from_contents(old))
    return Draft202012Validator(
        schema, registry=registry, format_checker=Draft202012Validator.FORMAT_CHECKER
    )


class NativeProfilesSchema(unittest.TestCase):
    def test_capture_clock_binding_is_explicit_closed_and_preserves_namespaces(self):
        check = validator("homewalk-capture-clock-binding-v1.schema.json")
        binding = {
            "contract_version": "engram.homewalk-capture-clock-binding/v1",
            "source_profile_sha256": "12" * 32,
            "session_id": "hw:v2:session:" + "11" * 16 + ":" + "22" * 16,
            "capture_clock_id": "clock:ios.device.monotonic",
            "capture_segment_id": "13",
            "capture_mapping_receipt_sha256": "34" * 32,
            "native_mapping_sha256": "56" * 32,
            "native_clock_id": "hw:v2:stream:" + "11" * 16 + ":" + "33" * 16,
            "native_segment_id": "0",
        }
        check.validate(binding)
        self.assertFalse(check.is_valid(binding | {"qualified": True}))
        for key in binding:
            with self.subTest(missing=key):
                self.assertFalse(check.is_valid({k: v for k, v in binding.items() if k != key}))
        for key, value in (
            ("source_profile_sha256", "AB" * 32),
            ("capture_segment_id", "0"),
            ("capture_segment_id", "013"),
            ("native_segment_id", "00"),
            ("native_segment_id", 7),
            ("capture_clock_id", binding["native_clock_id"]),
            ("native_clock_id", binding["capture_clock_id"]),
        ):
            with self.subTest(field=key, invalid=value):
                self.assertFalse(check.is_valid(binding | {key: value}))

    def test_explicit_profiles_reject_cross_version_and_unknown_or_missing_fields(self):
        fixtures = ROOT / "specs/homewalk-demo/v1/fixtures"
        installation = json.loads(
            json.loads((fixtures / "native-installation.json").read_text())["descriptor_utf8"]
        )
        authority = json.loads((fixtures / "current-consent-profile.json").read_text())
        for name, original, replacements in (
            (
                "homewalk-native-installation-v2.schema.json",
                installation,
                {
                    "contract_version": "engram.homewalk-native-installation/v2",
                    "homewalk_revision": AA9,
                    "native_profile": "homewalk-aa9aad6-native-verification/v1",
                },
            ),
            (
                "homewalk-current-consent-authority-v2.schema.json",
                authority,
                {"contract_version": "engram.current-consent-authority/v2", "native_revision": AA9},
            ),
        ):
            check = validator(name)
            selected = original | replacements
            check.validate(selected)
            self.assertFalse(check.is_valid(original))
            for key in replacements:
                self.assertFalse(check.is_valid(selected | {key: original[key]}))
            for path, fields in objects(selected):
                invalid = copy.deepcopy(selected)
                at(invalid, path)["implicit_authorization"] = True
                self.assertFalse(check.is_valid(invalid))
                for key in fields:
                    invalid = copy.deepcopy(selected)
                    del at(invalid, path)[key]
                    with self.subTest(schema=name, path=path, missing=key):
                        self.assertFalse(check.is_valid(invalid))
        self.assertFalse(
            validator("homewalk-native-installation-v1.schema.json").is_valid(
                installation
                | {
                    "contract_version": "engram.homewalk-native-installation/v2",
                    "homewalk_revision": AA9,
                    "native_profile": "homewalk-aa9aad6-native-verification/v1",
                }
            )
        )
        self.assertFalse(
            validator("homewalk-current-consent-v1.schema.json").is_valid(
                authority
                | {
                    "contract_version": "engram.current-consent-authority/v2",
                    "native_revision": AA9,
                }
            )
        )

    def test_pinned_source_inventories_preserve_exact_reviewed_file_hashes(self):
        root = ROOT / "specs/homewalk-demo/v1"
        for filename in ("native-manifest-inputs", "native-consent-sources"):
            original = json.loads((root / f"{filename}.json").read_text())
            current = json.loads((root / f"{filename}-aa9aad6.json").read_text())
            revision = (
                "source_revision" if filename == "native-manifest-inputs" else "homewalk_revision"
            )
            self.assertEqual(current[revision], AA9)
            self.assertEqual(current["files"], original["files"])


if __name__ == "__main__":
    unittest.main()
