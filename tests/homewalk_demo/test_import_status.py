"""Readable status through fresh CLI and existing closed receipt transport."""

import json
import hashlib
import os
import subprocess
import sys
from pathlib import Path
import tempfile
import unittest
from uuid import UUID

import test_import_client_cli as cli
from test_import_client import corpus, peer
from engram.v1.homewalk_demo_pb2 import HomewalkImportPhase, HomewalkImportReceipt


class ImportStatusTests(unittest.TestCase):
    invoke = cli.ImportClientCliTests.invoke

    def test_status_is_one_get_of_exact_validated_receipt(self):
        command, scope, wire = corpus()
        receipt = HomewalkImportReceipt.FromString(wire)
        identity = str(UUID(bytes=receipt.import_id))
        with tempfile.TemporaryDirectory() as directory, peer(wire) as (base, requests):
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString(deterministic=True))
            result = self.invoke(
                "status",
                "--api",
                base,
                "--command",
                str(command_path),
                "--scope",
                str(scope_path),
                "--import",
                identity,
            )
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        self.assertEqual(result.stderr, b"")
        self.assertEqual(
            json.loads(result.stdout),
            {
                "import_id": identity,
                "phase": HomewalkImportPhase.Name(receipt.phase),
                "receipt_revision": str(receipt.receipt_revision),
                "counts": {
                    field: len(getattr(receipt, field))
                    for field in (
                        "accepted_event_ids",
                        "verified_evidence_ids",
                        "entity_mappings",
                        "claim_ids",
                        "projection_receipt_ids",
                    )
                },
                "failure": None,
            },
        )
        self.assertEqual(len(requests), 1)
        self.assertEqual(requests[0][0:2], ("GET", "/v2/homewalk/imports/" + identity))
        self.assertEqual(requests[0][3], b"")

    def test_phases_large_revision_and_typed_failure_are_direct_fields(self):
        from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p
        from engram.homewalk_ingest import VERIFIED_IMPORT_RECEIPT_DOMAIN

        command, scope, wire = corpus()
        receipt = HomewalkImportReceipt.FromString(wire)
        identity = str(UUID(bytes=receipt.import_id))
        with tempfile.TemporaryDirectory() as directory:
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString())
            for phase in (
                p.HOMEWALK_IMPORT_PHASE_REVIEW_PENDING,
                p.HOMEWALK_IMPORT_PHASE_FAILED,
                p.HOMEWALK_IMPORT_PHASE_QUARANTINED,
            ):
                receipt.phase = phase
                receipt.receipt_revision = 2**64 - 1
                receipt.ClearField("failure")
                if phase != p.HOMEWALK_IMPORT_PHASE_REVIEW_PENDING:
                    receipt.failure.CopyFrom(
                        p.HomewalkFailure(
                            code=c.ENGRAM_ERROR_CODE_EVIDENCE_MISSING,
                            reason=p.HOMEWALK_FAILURE_REASON_MISSING_EVIDENCE,
                        )
                    )
                receipt.ClearField("receipt_sha256")
                receipt.receipt_sha256 = hashlib.sha256(
                    VERIFIED_IMPORT_RECEIPT_DOMAIN + receipt.SerializeToString(deterministic=True)
                ).digest()
                with (
                    self.subTest(phase=phase),
                    peer(receipt.SerializeToString(deterministic=True)) as (base, requests),
                ):
                    result = self.invoke(
                        "status",
                        "--api",
                        base,
                        "--command",
                        str(command_path),
                        "--scope",
                        str(scope_path),
                        "--import",
                        identity,
                    )
                self.assertEqual(result.returncode, 0, result.stderr)
                value = json.loads(result.stdout)
                self.assertEqual(value["phase"], HomewalkImportPhase.Name(phase))
                self.assertEqual(value["receipt_revision"], "18446744073709551615")
                self.assertEqual(
                    value["failure"],
                    None
                    if not receipt.HasField("failure")
                    else {
                        "code": receipt.failure.code,
                        "reason": receipt.failure.reason,
                        "retryable": receipt.failure.retryable,
                    },
                )
                self.assertEqual(len(requests), 1)

    def test_status_refuses_untrusted_or_oversized_response_without_disclosure(self):
        from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p

        command, scope, wire = corpus()
        receipt = HomewalkImportReceipt.FromString(wire)
        identity = str(UUID(bytes=receipt.import_id))
        foreign = HomewalkImportReceipt.FromString(wire)
        foreign.scope.purpose = "private-sentinel"
        unspecified = HomewalkImportReceipt.FromString(wire)
        unspecified.phase = 0
        denied = p.HomewalkFailure(
            code=c.ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=p.HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE
        ).SerializeToString()
        with tempfile.TemporaryDirectory() as directory:
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString())
            for status, body, selected in [
                (200, b"private-sentinel", identity),
                (200, b"x" * 1_048_577, identity),
                (200, foreign.SerializeToString(), identity),
                (200, unspecified.SerializeToString(), identity),
                (200, wire, "01950000-0000-7000-8000-000000000001"),
                (403, denied, identity),
            ]:
                with (
                    self.subTest(status=status, size=len(body)),
                    peer(body, status) as (base, requests),
                ):
                    result = self.invoke(
                        "status",
                        "--api",
                        base,
                        "--command",
                        str(command_path),
                        "--scope",
                        str(scope_path),
                        "--import",
                        selected,
                    )
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, b"")
                self.assertNotIn(b"private-sentinel", result.stderr)
                self.assertFalse(json.loads(result.stderr)["error"]["outcome_unknown"])
                self.assertEqual(len(requests), 1)
                self.assertEqual(requests[0][0], "GET")

    def test_status_broken_output_does_not_claim_unknown_import_effect(self):
        command, scope, wire = corpus()
        identity = str(UUID(bytes=HomewalkImportReceipt.FromString(wire).import_id))
        with tempfile.TemporaryDirectory() as directory, peer(wire) as (base, requests):
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString())
            environment = os.environ.copy()
            environment["PYTHONPATH"] = os.pathsep.join(
                [str(cli.ROOT / "python"), str(cli.ROOT / "gen/python")]
            )
            child = subprocess.Popen(
                [
                    sys.executable,
                    "-m",
                    "engram.homewalk_client_cli",
                    "status",
                    "--api",
                    base,
                    "--command",
                    str(command_path),
                    "--scope",
                    str(scope_path),
                    "--import",
                    identity,
                ],
                env=environment,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            child.stdout.close()
            child.stdin.write(b"synthetic-import-capability-for-tests\n")
            child.stdin.close()
            errors = child.stderr.read()
            self.assertEqual(child.wait(timeout=10), 1)
            child.stderr.close()
        self.assertEqual(
            json.loads(errors), {"error": {"code": "OUTPUT_UNAVAILABLE", "outcome_unknown": False}}
        )
        self.assertEqual(len(requests), 1)


if __name__ == "__main__":
    unittest.main()
