"""Closed exact-input operator contracts; no participant authority is inferred."""

import copy
import json
from pathlib import Path
import unittest

from jsonschema import Draft202012Validator
from test_local_receiving import at, objects


class ConsentOperatorSchema(unittest.TestCase):
    def test_app_commands_require_v2_wrappers_and_v3_authority(self):
        self.check_app_commands(2, 3)

    def test_2271d48_commands_require_v3_wrappers_and_v4_authority(self):
        self.check_app_commands(3, 4)

    def check_app_commands(self, wrapper_version, authority_version):
        root = Path(__file__).resolve().parents[2]
        schema = json.loads(
            (
                root
                / f"config/schema/homewalk-local-consent-operator-v{wrapper_version}.schema.json"
            ).read_text()
        )
        Draft202012Validator.check_schema(schema)
        validator = Draft202012Validator(schema)
        pin = {"path": "/run/engram/original.private", "sha256": "ab" * 32}
        commands = [
            {
                "contract_version": f"engram.local-homewalk-consent-source/v{wrapper_version}",
                "source_configuration": pin,
                "authority_contract": f"engram.current-consent-authority/v{authority_version}",
                "authority_profile": pin,
                "event": pin,
            }
        ]
        commands.extend(
            {
                "contract_version": f"engram.local-homewalk-consent-command/v{wrapper_version}",
                "operation": operation,
                "database": pin,
                "authority_contract": f"engram.current-consent-authority/v{authority_version}",
                "authority_profile": pin,
                "command": pin,
                "signature": pin,
            }
            for operation in ("ENROLL", "APPEND", "BIND_MANIFEST", "SUSPEND")
        )
        for command in commands:
            validator.validate(command)
            for path, fields in objects(command):
                changed = copy.deepcopy(command)
                at(changed, path)["grant_consent"] = True
                self.assertFalse(validator.is_valid(changed))
                for field in fields:
                    changed = copy.deepcopy(command)
                    del at(changed, path)[field]
                    self.assertFalse(validator.is_valid(changed))
            for version in {1, 2, 3, 4} - {authority_version}:
                self.assertFalse(
                    validator.is_valid(
                        command
                        | {"authority_contract": f"engram.current-consent-authority/v{version}"}
                    )
                )
            self.assertFalse(
                validator.is_valid(
                    command
                    | {
                        "contract_version": command["contract_version"].replace(
                            f"/v{wrapper_version}", "/v1"
                        )
                    }
                )
            )

    def test_commands_are_explicit_and_closed_at_every_object(self):
        root = Path(__file__).resolve().parents[2]
        schema = json.loads(
            (root / "config/schema/homewalk-local-consent-operator-v1.schema.json").read_text()
        )
        Draft202012Validator.check_schema(schema)
        validator = Draft202012Validator(schema)
        pin = {"path": "/run/engram/original.private", "sha256": "ab" * 32}
        for version in (
            "engram.current-consent-authority/v1",
            "engram.current-consent-authority/v2",
        ):
            commands = [
                {
                    "contract_version": "engram.local-homewalk-consent-source/v1",
                    "source_configuration": pin,
                    "authority_contract": version,
                    "authority_profile": pin,
                    "event": pin,
                }
            ]
            commands.extend(
                {
                    "contract_version": "engram.local-homewalk-consent-command/v1",
                    "operation": operation,
                    "database": pin,
                    "authority_contract": version,
                    "authority_profile": pin,
                    "command": pin,
                    "signature": pin,
                }
                for operation in ("ENROLL", "APPEND", "BIND_MANIFEST", "SUSPEND")
            )
            for command in commands:
                validator.validate(command)
                for path, fields in objects(command):
                    changed = copy.deepcopy(command)
                    at(changed, path)["grant_consent"] = True
                    self.assertFalse(validator.is_valid(changed))
                    for field in fields:
                        changed = copy.deepcopy(command)
                        del at(changed, path)[field]
                        self.assertFalse(validator.is_valid(changed))
                for value in ("AUTOMATIC", "engram.current-consent-authority/v3"):
                    self.assertFalse(validator.is_valid(command | {"authority_contract": value}))
            self.assertFalse(validator.is_valid(commands[-1] | {"operation": "RESUME"}))

    def test_receipts_keep_journal_identity_separate_from_permission(self):
        root = Path(__file__).resolve().parents[2]
        schema = json.loads(
            (root / "config/schema/homewalk-local-consent-operator-v1.schema.json").read_text()
        )
        validator = Draft202012Validator({"$ref": "#/$defs/receipt", "$defs": schema["$defs"]})
        receipt = {
            "contract_version": "engram.local-homewalk-consent-receipt/v1",
            "status": "COMMITTED",
            "operation": "ENROLL",
            "authority_sha256": "ab" * 32,
            "command_sha256": "cd" * 32,
            "journal_revision": "1",
            "journal_head_sha256": "ef" * 32,
        }
        validator.validate(receipt)
        for changed in (
            receipt | {"status": "CONSENT_GRANTED"},
            receipt | {"journal_revision": 1},
            receipt | {"journal_revision": "01"},
            receipt | {"allowed": True},
        ):
            self.assertFalse(validator.is_valid(changed))
