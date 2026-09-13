"""Trusted conversational tool host; synthetic HTTP is separate from live-agent proof."""

import json
import os
from pathlib import Path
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
HOST = ROOT / "tests/homewalk_demo/fresh_memory_tool.py"


def prepare_context(directory, scope, base):
    scope_file = directory / "scope.pb"
    scope_file.write_bytes(scope.SerializeToString(deterministic=True))
    launcher = directory / "memory-cli.py"
    launcher.write_text(
        "import runpy,sys\n"
        f"sys.path[:0] = {[str(ROOT / 'python'), str(ROOT / 'gen/python')]!r}\n"
        "runpy.run_module('engram.homewalk_memory_cli',run_name='__main__')\n"
    )
    context = directory / "context.json"
    context.write_text(
        json.dumps(
            {
                "program": [sys.executable, "-B", str(launcher)],
                "api": base,
                "scope": str(scope_file),
                "memory_capability": MEMORY,
                "evidence_capability": EVIDENCE,
            }
        )
    )
    context.chmod(0o600)
    return context


def invoke(context, *arguments, stdout=subprocess.PIPE):
    environment = os.environ.copy()
    environment["PYTHONPATH"] = os.pathsep.join((str(ROOT / "python"), str(ROOT / "gen/python")))
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    return subprocess.run(
        [
            sys.executable,
            "-c",
            "import runpy,sys; from pathlib import Path; "
            "host=runpy.run_path(sys.argv[1]); "
            "raise SystemExit(host['run_tool'](Path(sys.argv[2]),sys.argv[3:]))",
            str(HOST),
            str(context),
            *arguments,
        ],
        cwd=context.parent,
        env=environment,
        stdout=stdout,
        stderr=subprocess.PIPE,
        timeout=50,
        check=False,
    )


class FreshMemoryToolTests(unittest.TestCase):
    def test_output_loss_is_typed_and_preserves_completed_evidence(self):
        scope, report, source, raw = sample()
        item = report["items"][0]
        for operation in ("query", "evidence"):
            replies = [reply(report)]
            vary = [MEMORY_VARY]
            arguments = ["query", "camera / α"]
            if operation == "evidence":
                replies += success(source, raw)
                vary += [EVIDENCE_VARY, EVIDENCE_VARY]
                arguments = [
                    "evidence",
                    item["effects"]["object_entity_id"],
                    item["effects"]["assertion_event_id"],
                ]
            with (
                self.subTest(operation=operation),
                tempfile.TemporaryDirectory() as temporary,
                peer(replies, vary=vary) as (base, requests),
            ):
                directory = Path(temporary)
                context = prepare_context(directory, scope, base)
                reader, writer = os.pipe()
                os.close(reader)
                try:
                    result = invoke(context, *arguments, stdout=writer)
                finally:
                    os.close(writer)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIsNone(result.stdout)
                self.assertEqual(
                    json.loads(result.stderr),
                    {"error": {"code": "OUTPUT_UNAVAILABLE", "outcome_unknown": False}},
                )
                self.assertEqual(len(requests), len(replies))
                artifacts = list(directory.glob("*.mcap"))
                self.assertEqual(len(artifacts), int(operation == "evidence"))
                if artifacts:
                    self.assertEqual(artifacts[0].read_bytes(), raw)
                    self.assertEqual(artifacts[0].stat().st_mode & 0o777, 0o600)

    def test_fixed_private_context_and_fresh_denial_without_cached_facts(self):
        scope, report, _, _ = sample()
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        with (
            tempfile.TemporaryDirectory() as temporary,
            peer(
                [reply(report), (403, "application/x-protobuf", [], denied)], vary=MEMORY_VARY
            ) as (base, requests),
        ):
            directory = Path(temporary)
            context = prepare_context(directory, scope, base)
            invalid = invoke(context, "query", "--api", "http://127.0.0.1:1")
            self.assertEqual(invalid.returncode, 2)
            self.assertEqual(invalid.stdout, b"")
            self.assertEqual(requests, [])
            first = invoke(context, "query", "camera / α")
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertEqual(first.stdout, reply(report)[3] + b"\n")
            second = invoke(context, "query", "camera / α")
            self.assertEqual(second.returncode, 1, second.stderr)
            self.assertEqual(second.stdout, b"")
            self.assertEqual(json.loads(second.stderr)["error"]["status"], 403)
            self.assertEqual(len(requests), 2)
            for result in (invalid, first, second):
                for secret in (MEMORY, EVIDENCE):
                    self.assertNotIn(secret.encode(), result.stdout + result.stderr)
            self.assertEqual(
                sorted(p.name for p in directory.iterdir()),
                ["context.json", "memory-cli.py", "scope.pb"],
            )

    def test_evidence_uses_returned_ids_and_publishes_only_after_current_reads(self):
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
                peer(replies, vary=[MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY]) as (base, requests),
            ):
                directory = Path(temporary)
                context = prepare_context(directory, scope, base)
                result = invoke(
                    context,
                    "evidence",
                    item["effects"]["object_entity_id"],
                    item["effects"]["assertion_event_id"],
                )
                self.assertEqual(result.returncode, 1 if revoked else 0, result.stderr)
                self.assertEqual(len(requests), 3)
                artifacts = list(directory.glob("*.mcap"))
                if revoked:
                    self.assertEqual(result.stdout, b"")
                    self.assertEqual(json.loads(result.stderr)["error"]["status"], 403)
                    self.assertEqual(artifacts, [])
                else:
                    output = json.loads(result.stdout)
                    self.assertEqual(output["teaching"], item)
                    self.assertEqual(artifacts, [Path(output["evidence_file"])])
                    self.assertEqual(artifacts[0].read_bytes(), raw)
                    self.assertEqual(artifacts[0].stat().st_mode & 0o777, 0o600)
                for secret in (MEMORY, EVIDENCE):
                    self.assertNotIn(secret.encode(), result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
