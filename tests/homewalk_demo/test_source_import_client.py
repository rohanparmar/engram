"""Source-only public client through a loopback peer; synthetic protocol evidence."""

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
    get_source_import,
    reconcile_source_import,
    reconcile_verified_import,
)
from engram.v1.common_pb2 import Scope  # noqa: E402
from engram.v1.homewalk_source_import_pb2 import HomewalkSourceImportReceipt  # noqa: E402

CAPABILITY = "synthetic-source-import-capability-0123456789"


def corpus():
    value = json.loads((ROOT / "specs/homewalk-demo/v1/fixtures/source-import.json").read_text())
    return (
        value,
        bytes.fromhex(value["request_hex"]),
        Scope.FromString(bytes.fromhex(value["scope_hex"])),
    )


class SourceImportClientTests(unittest.TestCase):
    def test_explicit_methods_keep_exact_request_receipt_and_distinct_route(self):
        value, command, scope = corpus()
        wire = bytes.fromhex(value["receipts"][0]["wire_hex"])
        identity = str(UUID(bytes=HomewalkSourceImportReceipt.FromString(wire).import_id))
        with peer(wire) as (base, received):
            result = reconcile_source_import(base, CAPABILITY, "source-key", command, scope)
            self.assertEqual(result.original_wire, wire)
            result.receipt.Clear()
            self.assertEqual(result.original_wire, wire)
            self.assertEqual(result.receipt.phase, 3)
            self.assertEqual(repr(result), "SourceImportReceipt(<redacted>)")
            self.assertEqual(
                get_source_import(base, CAPABILITY, identity, command, scope).original_wire, wire
            )
        self.assertEqual(
            [(item[0], item[1]) for item in received],
            [
                ("POST", "/v1/homewalk/source-imports"),
                ("GET", "/v1/homewalk/source-imports/" + identity),
            ],
        )
        self.assertEqual(received[0][3], command)
        self.assertEqual(received[1][3], b"")
        self.assertEqual(
            received[0][2]["X-Engram-Homewalk-Contract"], "engram.homewalk-source-import/v1"
        )
        with peer(wire) as (base, received):
            with self.assertRaises(ImportClientError) as error:
                reconcile_verified_import(base, CAPABILITY, "source-key", command, scope)
            self.assertEqual(error.exception.code, "INVALID_ARGUMENT")
            self.assertEqual(received, [])

    def test_every_closed_receipt_case_is_checked_after_dispatch(self):
        value, command, scope = corpus()
        for case in value["receipts"]:
            wire = bytes.fromhex(case["wire_hex"])
            with self.subTest(case=case["name"]), peer(wire) as (base, _):
                if case["error"]:
                    with self.assertRaises(ImportClientError) as error:
                        reconcile_source_import(base, CAPABILITY, "source-key", command, scope)
                    self.assertEqual(error.exception.code, "INVALID_RESPONSE")
                    self.assertTrue(error.exception.outcome_unknown)
                else:
                    self.assertEqual(
                        reconcile_source_import(
                            base, CAPABILITY, "source-key", command, scope
                        ).original_wire,
                        wire,
                    )

    def test_fresh_cli_has_source_phase_and_only_source_counts(self):
        environment = os.environ.copy()
        environment["PYTHONPATH"] = os.pathsep.join(
            [str(ROOT / "python"), str(ROOT / "gen/python")]
        )
        value, command, scope = corpus()
        wire = bytes.fromhex(value["receipts"][0]["wire_hex"])
        identity = str(UUID(bytes=HomewalkSourceImportReceipt.FromString(wire).import_id))
        with tempfile.TemporaryDirectory() as directory, peer(wire) as (base, _):
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString())
            for name in ("source-submit", "source-receipt", "source-status"):
                result = subprocess.run(
                    [
                        sys.executable,
                        "-m",
                        "engram.homewalk_client_cli",
                        name,
                        "--api",
                        base,
                        "--command",
                        str(command_path),
                        "--scope",
                        str(scope_path),
                        *(
                            ["--key", "source-key"]
                            if name == "source-submit"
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
                if name == "source-status":
                    status = json.loads(result.stdout)
                    self.assertEqual(
                        status["phase"], "HOMEWALK_SOURCE_IMPORT_PHASE_SOURCE_VERIFIED"
                    )
                    self.assertEqual(
                        set(status["counts"]), {"accepted_event_ids", "verified_evidence_ids"}
                    )
                else:
                    self.assertEqual(result.stdout, wire)


if __name__ == "__main__":
    unittest.main()
