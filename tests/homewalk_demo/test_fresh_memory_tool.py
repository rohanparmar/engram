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


def prepare_context(directory, scope, base, source_contract="PARTICIPANT"):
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
                "source_contract": source_contract,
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
    def test_personal_history_is_selected_by_trusted_context_and_denial_stays_fresh(self):
        from test_image_correction_client import sample as history_sample

        scope, report, source, raw = history_sample()
        source["contract_version"] = "engram.homewalk-source-evidence/v2"
        headers = [
            (key, source["contract_version"] if key == "X-Engram-Homewalk-Contract" else value)
            for key, value in success(source, raw)[0][2]
        ]
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        replies = [
            reply(report),
            reply(report),
            *success(source, raw, headers=headers),
            (403, "application/x-protobuf", [], denied),
        ]
        with (
            tempfile.TemporaryDirectory() as temporary,
            peer(
                replies, vary=[MEMORY_VARY, MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY, MEMORY_VARY]
            ) as (base, requests),
        ):
            directory = Path(temporary)
            context = prepare_context(directory, scope, base, "PERSONAL")
            original = json.loads(context.read_text())
            context.write_text(json.dumps(original | {"memory_contract": "IMAGE_HISTORY"}))
            first = invoke(context, "query", "camera / α")
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertEqual(json.loads(first.stdout), report)
            item = report["items"][0]
            selected = item["original"]["effects"]
            evidence = invoke(
                context, "evidence", selected["object_entity_id"], selected["assertion_event_id"]
            )
            self.assertEqual(evidence.returncode, 0, evidence.stderr)
            self.assertEqual(json.loads(evidence.stdout)["history"], item)
            artifact = Path(json.loads(evidence.stdout)["evidence_file"])
            self.assertEqual(artifact.read_bytes(), raw)
            second = invoke(context, "query", "camera / α")
            self.assertEqual(second.returncode, 1, second.stderr)
            self.assertEqual(second.stdout, b"")
            self.assertEqual(json.loads(second.stderr)["error"]["status"], 403)
            self.assertEqual(len(requests), 5)
            self.assertEqual(
                [path for path, _ in requests][0],
                "/v1/homewalk/image-teaching-history?object_name=camera%20%2F%20%CE%B1",
            )
            for contract, source_contract in [
                (None, "PERSONAL"),
                ("AUTO", "PERSONAL"),
                ("IMAGE_HISTORY", "PARTICIPANT"),
            ]:
                context.write_text(
                    json.dumps(
                        original | {"memory_contract": contract, "source_contract": source_contract}
                    )
                )
                invalid = invoke(context, "query", "camera / α")
                self.assertEqual(invalid.returncode, 1)
                self.assertEqual(invalid.stdout, b"")
                self.assertEqual(len(requests), 5)
            self.assertEqual(list(directory.glob("*.mcap")), [artifact])

    def test_contract_is_explicit_and_wrong_version_never_retries_another_profile(self):
        scope, report, _, _ = sample()
        with (
            tempfile.TemporaryDirectory() as temporary,
            peer([reply(report)], vary=MEMORY_VARY) as (base, requests),
        ):
            directory = Path(temporary)
            context = prepare_context(directory, scope, base, "PERSONAL")
            original = json.loads(context.read_text())
            for selection in (None, "AUTO", "personal", False):
                with self.subTest(selection=selection):
                    invalid = original | {"source_contract": selection}
                    if selection is None:
                        del invalid["source_contract"]
                    context.write_text(json.dumps(invalid))
                    result = invoke(context, "query", "camera / α")
                    self.assertEqual(result.returncode, 1, result.stderr)
                    self.assertEqual(result.stdout, b"")
                    self.assertEqual(requests, [])
            context.write_text(json.dumps(original))
            result = invoke(context, "query", "camera / α")
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertEqual(result.stdout, b"")
            self.assertEqual(len(requests), 1)
            self.assertTrue(requests[0][0].startswith("/v2/homewalk/"))
            self.assertEqual(list(directory.glob("*.mcap")), [])

    def test_personal_context_fixes_v2_reads_and_preserves_current_denial(self):
        scope, report, source, raw = sample()
        report["contract_version"] = "engram.homewalk-human-image-teaching/v2"
        item = report["items"][0]
        item["image"]["evidence_path"] = item["image"]["evidence_path"].replace("/v1/", "/v2/", 1)
        source["contract_version"] = "engram.homewalk-source-evidence/v2"
        headers = [
            (key, source["contract_version"] if key == "X-Engram-Homewalk-Contract" else value)
            for key, value in success(source, raw)[0][2]
        ]
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        replies = [
            reply(report),
            reply(report),
            *success(source, raw, headers=headers),
            (403, "application/x-protobuf", [], denied),
        ]
        with (
            tempfile.TemporaryDirectory() as temporary,
            peer(
                replies, vary=[MEMORY_VARY, MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY, MEMORY_VARY]
            ) as (base, requests),
        ):
            directory = Path(temporary)
            context = prepare_context(directory, scope, base, "PERSONAL")
            invalid = invoke(context, "personal-query", "camera / α")
            self.assertEqual(invalid.returncode, 2)
            self.assertEqual(requests, [])
            first = invoke(context, "query", "camera / α")
            self.assertEqual(first.returncode, 0, first.stderr)
            self.assertEqual(json.loads(first.stdout), report)
            evidence = invoke(
                context,
                "evidence",
                item["effects"]["object_entity_id"],
                item["effects"]["assertion_event_id"],
            )
            self.assertEqual(evidence.returncode, 0, evidence.stderr)
            artifact = Path(json.loads(evidence.stdout)["evidence_file"])
            self.assertEqual(artifact.read_bytes(), raw)
            self.assertEqual(artifact.stat().st_mode & 0o777, 0o600)
            second = invoke(context, "query-id", item["effects"]["object_entity_id"])
            self.assertEqual(second.returncode, 1, second.stderr)
            self.assertEqual(second.stdout, b"")
            self.assertEqual(json.loads(second.stderr)["error"]["status"], 403)
            self.assertEqual(list(directory.glob("*.mcap")), [artifact])
            self.assertEqual(len(requests), 5)
            self.assertTrue(all(path.startswith("/v2/homewalk/") for path, _ in requests))
            for result in (invalid, first, evidence, second):
                for secret in (MEMORY, EVIDENCE):
                    self.assertNotIn(secret.encode(), result.stdout + result.stderr)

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
