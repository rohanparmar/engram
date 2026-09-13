"""Personal public client through a synthetic wire peer, not a configured owner."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from uuid import UUID

from import_http_peer import peer

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_client import (  # noqa: E402
    ImportClientError,
    reconcile_personal_source_import,
    get_personal_source_import,
    reconcile_source_import,
)
from engram.v1.common_pb2 import Scope  # noqa: E402
from engram.v1.homewalk_source_import_pb2 import HomewalkSourceImportReceipt  # noqa: E402

CAPABILITY = "synthetic-personal-source-capability-0123456789"


class PersonalSourceClient(unittest.TestCase):
    def test_fresh_personal_cli_reports_only_source_phase_and_counts(self):
        personal = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/personal-source-import.json").read_text()
        )
        wire = bytes.fromhex(personal["receipt_hex"])
        identity = str(UUID(bytes=HomewalkSourceImportReceipt.FromString(wire).import_id))
        environment = os.environ.copy()
        environment["PYTHONPATH"] = os.pathsep.join(
            [str(ROOT / "python"), str(ROOT / "gen/python")]
        )
        with tempfile.TemporaryDirectory() as directory, peer(wire) as (base, received):
            command, scope = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command.write_bytes(bytes.fromhex(personal["request_hex"]))
            scope.write_bytes(bytes.fromhex(personal["scope_hex"]))
            for operation in ("submit", "receipt", "status"):
                result = subprocess.run(
                    [
                        sys.executable,
                        "-B",
                        "-m",
                        "engram.homewalk_client_cli",
                        "personal-source-" + operation,
                        "--api",
                        base,
                        "--command",
                        str(command),
                        "--scope",
                        str(scope),
                        *(
                            ["--key", "same-key"]
                            if operation == "submit"
                            else ["--import", identity]
                        ),
                    ],
                    input=CAPABILITY.encode(),
                    capture_output=True,
                    timeout=10,
                    env=environment,
                    cwd=ROOT,
                    check=False,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                if operation == "status":
                    report = json.loads(result.stdout)
                    self.assertEqual(
                        report["phase"], "HOMEWALK_SOURCE_IMPORT_PHASE_SOURCE_VERIFIED"
                    )
                    self.assertEqual(
                        set(report["counts"]), {"accepted_event_ids", "verified_evidence_ids"}
                    )
                else:
                    self.assertEqual(result.stdout, wire)
            self.assertEqual(len(received), 3)

    def test_explicit_personal_client_uses_v2_route_and_rejects_old_command_before_dispatch(self):
        personal = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/personal-source-import.json").read_text()
        )
        old = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/source-import.json").read_text())
        wire = bytes.fromhex(personal["receipt_hex"])
        command = bytes.fromhex(personal["request_hex"])
        scope = Scope.FromString(bytes.fromhex(personal["scope_hex"]))
        identity = str(UUID(bytes=HomewalkSourceImportReceipt.FromString(wire).import_id))
        with peer(wire) as (base, received):
            self.assertEqual(
                reconcile_personal_source_import(
                    base, CAPABILITY, "same-key", command, scope
                ).original_wire,
                wire,
            )
            self.assertEqual(
                get_personal_source_import(
                    base, CAPABILITY, identity, command, scope
                ).original_wire,
                wire,
            )
        self.assertEqual(
            [(r[0], r[1]) for r in received],
            [
                ("POST", "/v2/homewalk/source-imports"),
                ("GET", "/v2/homewalk/source-imports/" + identity),
            ],
        )
        self.assertEqual(received[0][3], command)
        self.assertTrue(
            all(
                r[2]["X-Engram-Homewalk-Contract"] == "engram.homewalk-source-import/v2"
                for r in received
            )
        )
        with peer(wire) as (base, received):
            for submit, invalid in (
                (reconcile_personal_source_import, bytes.fromhex(old["request_hex"])),
                (reconcile_source_import, command),
            ):
                with self.assertRaises(ImportClientError) as error:
                    submit(base, CAPABILITY, "same-key", invalid, scope)
                self.assertEqual(error.exception.code, "INVALID_ARGUMENT")
                self.assertFalse(error.exception.outcome_unknown)
            self.assertEqual(received, [])
        with peer(bytes.fromhex(old["receipts"][0]["wire_hex"])) as (base, received):
            with self.assertRaises(ImportClientError) as error:
                reconcile_personal_source_import(base, CAPABILITY, "same-key", command, scope)
            self.assertEqual(error.exception.code, "INVALID_RESPONSE")
            self.assertTrue(error.exception.outcome_unknown)
            self.assertEqual(len(received), 1)


if __name__ == "__main__":
    unittest.main()
