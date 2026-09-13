"""Public operator configuration is explicit, closed, local and bounded."""

import copy
import json
import unittest
from pathlib import Path

from jsonschema import Draft202012Validator
from test_local_receiving import at, objects


class LocalOperatorSchema(unittest.TestCase):
    def test_runtime_login_request_and_nonsecret_receipt_are_closed(self):
        root = Path(__file__).resolve().parents[2]
        schema = json.loads(
            (root / "config/schema/homewalk-local-runtime-logins-v1.schema.json").read_text()
        )
        Draft202012Validator.check_schema(schema)
        validator = Draft202012Validator(schema)
        pin = {"path": "/run/engram/explicit.private", "sha256": "ab" * 32}
        request = {
            "contract_version": "engram.local-homewalk-runtime-logins/v1",
            "database": pin,
            "app_database": pin,
            "consent_database": pin,
        }
        validator.validate(request)
        for path, fields in objects(request):
            changed = copy.deepcopy(request)
            at(changed, path)["grant_consent"] = True
            self.assertFalse(validator.is_valid(changed))
            for field in fields:
                changed = copy.deepcopy(request)
                del at(changed, path)[field]
                self.assertFalse(validator.is_valid(changed))
        for field, value in (("path", "relative"), ("path", "/bad\npath"), ("sha256", "AB" * 32)):
            changed = copy.deepcopy(request)
            changed["database"][field] = value
            self.assertFalse(validator.is_valid(changed))
        receipt = {
            "contract_version": "engram.local-homewalk-runtime-logins-receipt/v1",
            "status": "PROVISIONED",
            "provisioning_id": "01950000-0000-7000-8000-000000000601",
        }
        receipt_validator = Draft202012Validator(schema["$defs"]["receipt"])
        receipt_validator.validate(receipt)
        for field in ("password", "dsn", "request_sha256", "verifier_sha256", "scope"):
            self.assertFalse(receipt_validator.is_valid(receipt | {field: "private"}))

    def test_explicit_commands_without_implicit_trust(self):
        root = Path(__file__).resolve().parents[2]
        schema = json.loads(
            (root / "config/schema/homewalk-local-operator-v1.schema.json").read_text()
        )
        Draft202012Validator.check_schema(schema)
        validator = Draft202012Validator(schema)
        pin = {"path": "/run/engram/explicit.private", "sha256": "ab" * 32}
        actor = "01950000-0000-7000-8000-000000000601"
        scope = {
            "contract_version": "engram.local-homewalk-scope/v1",
            "database": pin,
            "source_profile": pin,
            "tenant_display_name": "Local tenant",
            "site_display_name": "Local site",
            "site_purposes": ["integration-test"],
            "actors": [
                {
                    "actor_id": actor,
                    "actor_type": "ADAPTER",
                    "display_name": "Explicit capture adapter",
                    "purposes": ["integration-test"],
                }
            ],
        }
        policy = {
            "contract_version": "engram.local-homewalk-source-policy/v1",
            "database": pin,
            "source_profile": pin,
            "source_policy": pin,
        }
        issue = {
            "contract_version": "engram.local-homewalk-capability-issue/v1",
            "source_configuration": pin,
            "actor_id": actor,
            "source_role": "HUMAN",
            "capability_kind": "MEMORY_READ",
            "ttl_ms": 60000,
            "capability_file": "/run/engram/new-token.private",
        }
        revoke = {
            "contract_version": "engram.local-homewalk-capability-revoke/v1",
            "source_configuration": pin,
            "grant_id": actor,
        }
        for command in (scope, policy, issue, revoke):
            validator.validate(command)
            for path, fields in objects(command):
                changed = copy.deepcopy(command)
                at(changed, path)["grant_consent"] = True
                self.assertFalse(validator.is_valid(changed))
                for field in fields:
                    changed = copy.deepcopy(command)
                    del at(changed, path)[field]
                    self.assertFalse(validator.is_valid(changed))
        for field, value in (
            ("ttl_ms", 0),
            ("ttl_ms", 86400001),
            ("ttl_ms", 0.5),
            ("source_role", "SIMULATOR"),
            ("capability_kind", "SIMULATOR_CONTROL"),
            ("capability_file", "relative.private"),
        ):
            self.assertFalse(validator.is_valid(issue | {field: value}))
        self.assertFalse(validator.is_valid(scope | {"site_purposes": ["*"]}))
        self.assertFalse(validator.is_valid(scope | {"actors": []}))
