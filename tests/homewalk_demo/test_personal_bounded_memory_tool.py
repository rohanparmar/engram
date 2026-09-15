"""Explicit bounded evidence in a fresh private host; no live-model acceptance."""

import json
from pathlib import Path
import tempfile
import unittest

from source_evidence_peer import peer
from test_fresh_memory_tool import prepare_context, invoke
from test_image_teaching_client import EVIDENCE_VARY, MEMORY_VARY, reply, sample
from test_image_correction_client import sample as history_sample
from test_source_evidence_client import success
from engram.v1.common_pb2 import ENGRAM_ERROR_CODE_UNAUTHORIZED
from engram.v1.homewalk_demo_pb2 import HomewalkFailure


class PersonalBoundedMemoryTool(unittest.TestCase):
    def test_trusted_bounded_selection_reaches_teaching_and_history_evidence_then_refuses_revocation(
        self,
    ):
        for history in (False, True):
            with self.subTest(history=history):
                scope, report, source, raw = history_sample() if history else sample()
                if not history:
                    report["contract_version"] = "engram.homewalk-human-image-teaching/v2"
                    image = report["items"][0]["image"]
                    image["evidence_path"] = image["evidence_path"].replace("/v1/", "/v2/", 1)
                source["contract_version"] = "engram.homewalk-source-evidence/v3"
                source["file_bytes"] = "155779484"
                headers = [
                    (
                        key,
                        source["contract_version"]
                        if key == "X-Engram-Homewalk-Contract"
                        else value,
                    )
                    for key, value in success(source, raw)[0][2]
                ]
                denied = HomewalkFailure(
                    code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3
                ).SerializeToString()
                replies = [
                    reply(report),
                    reply(report),
                    *success(source, raw, headers=headers),
                    reply(report),
                    success(source, raw, headers=headers)[0],
                    (403, "application/x-protobuf", [], denied),
                ]
                vary = [
                    MEMORY_VARY,
                    MEMORY_VARY,
                    EVIDENCE_VARY,
                    EVIDENCE_VARY,
                    MEMORY_VARY,
                    EVIDENCE_VARY,
                    EVIDENCE_VARY,
                ]
                with (
                    tempfile.TemporaryDirectory() as temporary,
                    peer(replies, vary=vary) as (base, received),
                ):
                    directory = Path(temporary)
                    context = prepare_context(directory, scope, base, "PERSONAL")
                    value = json.loads(context.read_text()) | {
                        "evidence_contract": "PERSONAL_BOUNDED"
                    }
                    if history:
                        value["memory_contract"] = "IMAGE_HISTORY"
                    context.write_text(json.dumps(value))
                    first = invoke(context, "query", "camera / α")
                    self.assertEqual(first.returncode, 0, first.stderr)
                    self.assertEqual(json.loads(first.stdout), report)
                    item = report["items"][0]
                    effects = (item["original"] if history else item)["effects"]
                    arguments = (
                        "evidence",
                        effects["object_entity_id"],
                        effects["assertion_event_id"],
                    )
                    opened = invoke(context, *arguments)
                    self.assertEqual(opened.returncode, 0, opened.stderr)
                    evidence = json.loads(opened.stdout)
                    self.assertEqual(evidence["history" if history else "teaching"], item)
                    artifact = Path(evidence["evidence_file"])
                    self.assertEqual(artifact.read_bytes(), raw)
                    refused = invoke(context, *arguments)
                    self.assertEqual(refused.returncode, 1, refused.stderr)
                    self.assertEqual(refused.stdout, b"")
                    self.assertEqual(json.loads(refused.stderr)["error"]["status"], 403)
                    self.assertEqual(list(directory.glob("*.mcap")), [artifact])
                    self.assertEqual(len(received), 7)
                    for index in (2, 3, 5, 6):
                        path, header = received[index]
                        self.assertTrue(path.startswith("/v2/homewalk/source-imports/"))
                        self.assertEqual(
                            header["X-Engram-Homewalk-Contract"], source["contract_version"]
                        )

    def test_host_rejects_unknown_or_mixed_bounded_selection_before_io(self):
        scope, report, _, _ = sample()
        with (
            tempfile.TemporaryDirectory() as temporary,
            peer([], vary=MEMORY_VARY) as (base, received),
        ):
            context = prepare_context(Path(temporary), scope, base, "PERSONAL")
            original = json.loads(context.read_text())
            for source, evidence in (
                ("PARTICIPANT", "PERSONAL_BOUNDED"),
                ("PERSONAL", "AUTO"),
                ("PERSONAL", None),
            ):
                context.write_text(
                    json.dumps(
                        original | {"source_contract": source, "evidence_contract": evidence}
                    )
                )
                result = invoke(context, "query", "camera / α")
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, b"")
                self.assertEqual(received, [])


if __name__ == "__main__":
    unittest.main()
