"""Fresh public import CLI processes, with no import-owner acceptance claim."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[2]


class ImportClientCliTests(unittest.TestCase):
    def invoke(self, *arguments, capability=b"synthetic-import-capability-for-tests"):
        environment = os.environ.copy()
        environment["PYTHONPATH"] = os.pathsep.join(
            [str(ROOT / "python"), str(ROOT / "gen/python")]
        )
        return subprocess.run(
            [sys.executable, "-m", "engram.homewalk_client_cli", *arguments],
            input=capability,
            capture_output=True,
            timeout=8,
            env=environment,
            cwd=ROOT,
            check=False,
        )

    def test_public_command_help(self):
        result = self.invoke("--help")
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        self.assertEqual(result.stderr, b"")
        self.assertIn(b"submit", result.stdout)
        self.assertIn(b"receipt", result.stdout)

    def test_valid_remote_failure_preserves_its_typed_profile(self):
        import json
        from test_import_client import corpus, peer
        from engram.v1 import common_pb2 as c, homewalk_demo_pb2 as p

        command, scope, _ = corpus()
        with tempfile.TemporaryDirectory() as directory:
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString(deterministic=True))
            for reason, code in (
                (p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT, c.ENGRAM_ERROR_CODE_INVALID_ARGUMENT),
                (
                    p.HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT,
                    c.ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH,
                ),
            ):
                failure = p.HomewalkFailure(reason=reason, code=code)
                with peer(failure.SerializeToString(deterministic=True), 400) as (base, _):
                    result = self.invoke(
                        "submit",
                        "--api",
                        base,
                        "--command",
                        str(command_path),
                        "--scope",
                        str(scope_path),
                        "--key",
                        "same-key",
                    )
                    self.assertEqual(result.returncode, 1)
                    self.assertEqual(result.stdout, b"")
                    self.assertEqual(
                        json.loads(result.stderr),
                        {
                            "error": {
                                "code": "REMOTE_FAILURE",
                                "outcome_unknown": False,
                                "status": 400,
                                "failure": {"code": code, "reason": reason, "retryable": False},
                            }
                        },
                    )

    def test_invalid_arguments_and_file_errors_are_redacted(self):
        secret = "untrusted-private-sentinel"
        with tempfile.TemporaryDirectory() as directory:
            missing = str(Path(directory) / secret)
            for arguments in (
                ("--unexpected-" + secret,),
                (
                    "submit",
                    "--api",
                    "http://127.0.0.1:1",
                    "--command",
                    missing,
                    "--scope",
                    missing,
                    "--key",
                    "same-key",
                ),
            ):
                with self.subTest(arguments=arguments):
                    result = self.invoke(*arguments)
                    self.assertEqual(result.returncode, 2)
                    self.assertEqual(result.stdout, b"")
                    self.assertEqual(
                        result.stderr,
                        b'{"error":{"code":"INVALID_INPUT","outcome_unknown":false}}\n',
                    )

    def test_fresh_submit_and_receipt_preserve_exact_binary_contract(self):
        from test_import_client import corpus, peer
        from engram.v1.homewalk_demo_pb2 import HomewalkImportReceipt
        from uuid import UUID

        command, scope, receipt = corpus()
        identity = str(UUID(bytes=HomewalkImportReceipt.FromString(receipt).import_id))
        with tempfile.TemporaryDirectory() as directory, peer(receipt) as (base, received):
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString(deterministic=True))
            common = ["--api", base, "--command", str(command_path), "--scope", str(scope_path)]
            for operation in (
                ("submit", "--key", "permanent-key"),
                ("receipt", "--import", identity),
            ):
                result = self.invoke(
                    operation[0],
                    *common,
                    *operation[1:],
                    capability=b"synthetic-import-capability-for-tests\r\n",
                )
                self.assertEqual(result.returncode, 0, result.stderr.decode())
                self.assertEqual(result.stderr, b"")
                self.assertEqual(result.stdout, receipt)
            self.assertEqual(len(received), 2)
            self.assertEqual(received[0][0:2], ("POST", "/v2/homewalk/imports"))
            self.assertEqual(received[0][2]["Idempotency-Key"], "permanent-key")
            self.assertEqual(
                received[0][2]["X-Engram-Import-Capability"],
                "synthetic-import-capability-for-tests",
            )
            self.assertEqual(received[0][3], command)
            self.assertEqual(received[1][0:2], ("GET", "/v2/homewalk/imports/" + identity))
            self.assertEqual(received[1][3], b"")

    def test_bounded_input_refusals_never_dispatch(self):
        from test_import_client import corpus, peer

        command, scope, receipt = corpus()
        with tempfile.TemporaryDirectory() as directory, peer(receipt) as (base, received):
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString(deterministic=True))
            arguments = [
                "submit",
                "--api",
                base,
                "--command",
                str(command_path),
                "--scope",
                str(scope_path),
                "--key",
                "permanent-key",
            ]
            for capability in (
                b"x" * 31,
                b"x" * 257,
                b"x" * 256 + b"\r\nx",
                b"x" * 32 + b"\n\n",
                b"x" * 32 + b"\x80",
            ):
                result = self.invoke(*arguments, capability=capability)
                self.assertEqual(result.returncode, 2)
                self.assertEqual(result.stdout, b"")
                self.assertEqual(
                    result.stderr, b'{"error":{"code":"INVALID_INPUT","outcome_unknown":false}}\n'
                )
            for wire in (b"", b"x" * 1_048_577):
                command_path.write_bytes(wire)
                self.assertEqual(self.invoke(*arguments).returncode, 2)
            command_path.unlink()
            os.mkfifo(command_path)
            self.assertEqual(self.invoke(*arguments).returncode, 2)
            command_path.unlink()
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString(deterministic=True) + b"\xf8\x07\x01")
            result = self.invoke(*arguments)
            self.assertEqual(result.returncode, 2)
            self.assertEqual(result.stdout, b"")
            self.assertNotIn(b"Traceback", result.stderr)
            self.assertEqual(received, [])

    def test_capability_requires_eof_within_whole_deadline(self):
        from test_import_client import corpus, peer

        command, scope, receipt = corpus()
        with tempfile.TemporaryDirectory() as directory, peer(receipt) as (base, received):
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString(deterministic=True))
            environment = os.environ.copy()
            environment["PYTHONPATH"] = os.pathsep.join(
                [str(ROOT / "python"), str(ROOT / "gen/python")]
            )
            arguments = [
                sys.executable,
                "-m",
                "engram.homewalk_client_cli",
                "submit",
                "--api",
                base,
                "--command",
                str(command_path),
                "--scope",
                str(scope_path),
                "--key",
                "permanent-key",
            ]
            started = time.monotonic()
            with subprocess.Popen(
                arguments,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                env=environment,
            ) as child:
                child.stdin.write(b"x" * 256 + b"\r\n")
                child.stdin.flush()
                try:
                    child.wait(timeout=7)
                    self.assertEqual(child.returncode, 2)
                    self.assertEqual(child.stdout.read(), b"")
                    self.assertEqual(
                        child.stderr.read(),
                        b'{"error":{"code":"INVALID_INPUT","outcome_unknown":false}}\n',
                    )
                finally:
                    if child.poll() is None:
                        child.kill()
            self.assertLess(time.monotonic() - started, 7)
            self.assertEqual(received, [])

    def test_not_visible_and_malformed_response_have_fixed_diagnostics(self):
        from test_import_client import corpus, peer

        command, scope, _ = corpus()
        with tempfile.TemporaryDirectory() as directory:
            command_path, scope_path = Path(directory) / "command.pb", Path(directory) / "scope.pb"
            command_path.write_bytes(command)
            scope_path.write_bytes(scope.SerializeToString(deterministic=True))
            common = ["--command", str(command_path), "--scope", str(scope_path)]
            for status, body, operation, expected in (
                (
                    404,
                    b"",
                    ["receipt", "--import", "01950000-0000-7000-8000-000000000001"],
                    b'{"error":{"code":"NOT_VISIBLE","outcome_unknown":false,"status":404}}\n',
                ),
                (
                    200,
                    b"untrusted-private-sentinel",
                    ["submit", "--key", "same-key"],
                    b'{"error":{"code":"INVALID_RESPONSE","outcome_unknown":true,"status":200}}\n',
                ),
            ):
                with peer(body, status) as (base, received):
                    result = self.invoke(*operation, "--api", base, *common)
                    self.assertEqual(result.returncode, 1)
                    self.assertEqual(result.stdout, b"")
                    self.assertEqual(result.stderr, expected)
                    self.assertEqual(len(received), 1)


if __name__ == "__main__":
    unittest.main()
