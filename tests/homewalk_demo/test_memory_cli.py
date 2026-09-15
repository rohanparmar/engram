"""Fresh command consumers; synthetic HTTP replies are not receiver acceptance."""

import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest

from source_evidence_peer import peer
from test_image_teaching_client import EVIDENCE_VARY, MEMORY_VARY, reply, sample
from test_source_evidence_client import EVIDENCE, MEMORY, success
from engram.v1.common_pb2 import ENGRAM_ERROR_CODE_UNAUTHORIZED
from engram.v1.homewalk_demo_pb2 import HomewalkFailure

ROOT = Path(__file__).resolve().parents[2]


def command(outside, *arguments, credentials, stdout=subprocess.PIPE, storage_ceiling=False):
    environment = os.environ.copy()
    environment["PYTHONPATH"] = os.pathsep.join((str(ROOT / "python"), str(ROOT / "gen/python")))
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    invocation = [sys.executable, "-m", "engram.homewalk_memory_cli", *arguments]
    if storage_ceiling:
        invocation = ["/bin/sh", "-c", 'ulimit -f 0; exec "$@"', "engram-output-loss", *invocation]
    return subprocess.run(
        invocation,
        input=credentials if isinstance(credentials, bytes) else json.dumps(credentials).encode(),
        cwd=outside,
        env=environment,
        stdout=stdout,
        stderr=subprocess.PIPE,
        timeout=40,
        check=False,
    )


class MemoryCliTests(unittest.TestCase):
    def test_fresh_query_emits_exact_attributed_facts_then_denial_without_cached_output(self):
        scope, report, _, _ = sample()
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        with (
            tempfile.TemporaryDirectory() as temporary,
            peer(
                [reply(report), (403, "application/x-protobuf", [], denied)], vary=MEMORY_VARY
            ) as (base, received),
        ):
            outside = Path(temporary)
            scope_file = outside / "scope.pb"
            scope_file.write_bytes(scope.SerializeToString(deterministic=True))
            arguments = (
                "query",
                "--api",
                base,
                "--scope",
                str(scope_file),
                "--object-name",
                "camera / α",
            )
            first = command(outside, *arguments, credentials={"memory_capability": MEMORY})
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertEqual(first.stdout, reply(report)[3] + b"\n")
            self.assertEqual(first.stderr, b"")
            second = command(outside, *arguments, credentials={"memory_capability": MEMORY})
            self.assertEqual(second.returncode, 1)
            self.assertEqual(second.stdout, b"")
            self.assertEqual(
                json.loads(second.stderr),
                {
                    "error": {
                        "code": "REMOTE_FAILURE",
                        "outcome_unknown": False,
                        "status": 403,
                        "failure": {
                            "code": ENGRAM_ERROR_CODE_UNAUTHORIZED,
                            "reason": 3,
                            "retryable": False,
                        },
                    }
                },
            )
            self.assertNotIn(MEMORY.encode(), first.stdout + first.stderr + second.stderr)
            self.assertEqual(sorted(path.name for path in outside.iterdir()), ["scope.pb"])
        self.assertEqual(
            [path for path, _ in received],
            ["/v1/homewalk/image-teachings?object_name=camera%20%2F%20%CE%B1"] * 2,
        )

    def test_evidence_requeries_and_publishes_private_originals_only_after_all_reads_succeed(self):
        scope, report, source, raw = sample()
        item = report["items"][0]
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        for revoked in (False, True):
            replies = [reply(report)] + success(source, raw)
            if revoked:
                replies[2] = (403, "application/x-protobuf", [], denied)
            with (
                self.subTest(revoked=revoked),
                tempfile.TemporaryDirectory() as temporary,
                peer(replies, vary=[MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY]) as (base, received),
            ):
                outside = Path(temporary)
                scope_file = outside / "scope.pb"
                scope_file.write_bytes(scope.SerializeToString(deterministic=True))
                output = outside / "selected.mcap"
                result = command(
                    outside,
                    "evidence",
                    "--api",
                    base,
                    "--scope",
                    str(scope_file),
                    "--object-id",
                    item["effects"]["object_entity_id"],
                    "--assertion",
                    item["effects"]["assertion_event_id"],
                    "--output",
                    str(output),
                    credentials={"memory_capability": MEMORY, "evidence_capability": EVIDENCE},
                )
                if revoked:
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertEqual(result.stdout, b"")
                    self.assertEqual(json.loads(result.stderr)["error"]["status"], 403)
                    self.assertFalse(output.exists())
                else:
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(json.loads(result.stdout), item)
                    self.assertEqual(result.stderr, b"")
                    self.assertEqual(output.read_bytes(), raw)
                    self.assertEqual(stat.S_IMODE(output.stat().st_mode), 0o600)
                for secret in (MEMORY, EVIDENCE):
                    self.assertNotIn(secret.encode(), result.stdout + result.stderr)
                self.assertEqual(len(received), 3)
                self.assertFalse(list(outside.glob(".engram-selected-*")))

    def test_private_input_and_existing_outputs_are_refused_without_a_request_or_secret_echo(self):
        scope, report, _, _ = sample()
        item = report["items"][0]
        with tempfile.TemporaryDirectory() as temporary, peer([]) as (base, received):
            outside = Path(temporary)
            scope_file = outside / "scope.pb"
            scope_file.write_bytes(scope.SerializeToString(deterministic=True))
            arguments = (
                "query",
                "--api",
                base,
                "--scope",
                str(scope_file),
                "--object-name",
                "camera",
            )
            for invalid in (
                b"x" * 1025,
                b'{"memory_capability":"one","memory_capability":"two"}',
                {"memory_capability": MEMORY, "evidence_capability": EVIDENCE},
                {"capability": MEMORY},
            ):
                with self.subTest(credentials=type(invalid).__name__):
                    result = command(outside, *arguments, credentials=invalid)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertEqual(result.stdout, b"")
                    self.assertEqual(json.loads(result.stderr)["error"]["code"], "INVALID_INPUT")
                    self.assertNotIn(MEMORY.encode(), result.stderr)
            unknown = command(
                outside,
                *arguments,
                "--private-token",
                MEMORY,
                credentials={"memory_capability": MEMORY},
            )
            self.assertEqual(unknown.returncode, 2)
            self.assertEqual(unknown.stdout, b"")
            self.assertNotIn(MEMORY.encode(), unknown.stderr)
            output = outside / "existing.mcap"
            output.write_bytes(b"retained original")
            link = outside / "dangling.mcap"
            link.symlink_to(outside / "missing.mcap")
            for destination in (str(output), str(link), "relative.mcap"):
                result = command(
                    outside,
                    "evidence",
                    "--api",
                    base,
                    "--scope",
                    str(scope_file),
                    "--object-id",
                    item["effects"]["object_entity_id"],
                    "--assertion",
                    item["effects"]["assertion_event_id"],
                    "--output",
                    destination,
                    credentials={"memory_capability": MEMORY, "evidence_capability": EVIDENCE},
                )
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(result.stdout, b"")
            self.assertEqual(output.read_bytes(), b"retained original")
            self.assertTrue(link.is_symlink())
            self.assertFalse((outside / "relative.mcap").exists())
            self.assertEqual(received, [])

    def test_output_failure_is_typed_and_only_completed_evidence_publication_survives(self):
        scope, report, source, raw = sample()
        item = report["items"][0]
        for operation, failure in (
            ("query", "stdout"),
            ("evidence", "storage"),
            ("evidence", "stdout"),
        ):
            with (
                self.subTest(operation=operation, failure=failure),
                tempfile.TemporaryDirectory() as temporary,
            ):
                outside = Path(temporary)
                scope_file = outside / "scope.pb"
                scope_file.write_bytes(scope.SerializeToString(deterministic=True))
                output = outside / "selected.mcap"
                replies = [reply(report)]
                varies = [MEMORY_VARY]
                if operation == "evidence":
                    replies.extend(success(source, raw))
                    varies.extend([EVIDENCE_VARY, EVIDENCE_VARY])
                with peer(replies, vary=varies) as (base, received):
                    arguments = [operation, "--api", base, "--scope", str(scope_file)]
                    credentials = {"memory_capability": MEMORY}
                    if operation == "query":
                        arguments.extend(["--object-name", "camera / α"])
                    else:
                        arguments.extend(
                            [
                                "--object-id",
                                item["effects"]["object_entity_id"],
                                "--assertion",
                                item["effects"]["assertion_event_id"],
                                "--output",
                                str(output),
                            ]
                        )
                        credentials["evidence_capability"] = EVIDENCE
                    stdout = subprocess.PIPE
                    if failure == "stdout":
                        reader, stdout = os.pipe()
                        os.close(reader)
                    try:
                        result = command(
                            outside,
                            *arguments,
                            credentials=credentials,
                            stdout=stdout,
                            storage_ceiling=failure == "storage",
                        )
                    finally:
                        if failure == "stdout":
                            os.close(stdout)
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertFalse(result.stdout)
                    self.assertEqual(
                        json.loads(result.stderr),
                        {"error": {"code": "OUTPUT_UNAVAILABLE", "outcome_unknown": False}},
                    )
                    self.assertEqual(len(received), 3 if operation == "evidence" else 1)
                    for secret in (MEMORY, EVIDENCE):
                        self.assertNotIn(secret.encode(), result.stderr)
                expected = ["scope.pb"]
                if operation == "evidence" and failure == "stdout":
                    self.assertEqual(output.read_bytes(), raw)
                    self.assertEqual(stat.S_IMODE(output.stat().st_mode), 0o600)
                    expected.append("selected.mcap")
                else:
                    self.assertFalse(output.exists())
                self.assertEqual(sorted(path.name for path in outside.iterdir()), expected)


if __name__ == "__main__":
    unittest.main()
