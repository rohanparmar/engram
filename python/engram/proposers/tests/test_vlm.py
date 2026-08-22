from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from struct import pack
from uuid import UUID

from engram.proposers.vlm import (
    EntityRef,
    OpenAICompatibleVlm,
    ProposalRequest,
    VlmConfig,
    VlmError,
)
from engram.proposers.ingest import ModelRunFacts, build_model_run_payload


MUG_ID = UUID("019c8f20-0000-7000-8000-000000000001")
TABLE_ID = UUID("019c8f20-0000-7000-8000-000000000002")
SHELF_ID = UUID("019c8f20-0000-7000-8000-000000000003")
MODEL_REGISTRY_ID = UUID("019c8f20-0000-7000-8000-000000000010")
SOURCE_EVENT_ID = UUID("019c8f20-0000-7000-8000-000000000020")
MODEL_SHA256 = "11" * 32
VISION_PROJECTOR_SHA256 = "22" * 32
MODEL_CONTENT_SHA256 = hashlib.sha256(
    b"engram.vlm-artifact-set/v1\0"
    + bytes.fromhex(MODEL_SHA256)
    + bytes.fromhex(VISION_PROJECTOR_SHA256)
).hexdigest()
BASE_PROMPT_SHA256 = "7f6cba5c162894fbc015ee0095fdb1833ad66d4f2f87df865ede0d1d15076a59"


def _png_chunk(kind: bytes, data: bytes) -> bytes:
    return pack(">I", len(data)) + kind + data + pack(">I", zlib.crc32(kind + data))


def red_blue_png() -> bytes:
    pixels = b"\x00\xff\x00\x00\x00\x00\xff"
    return (
        b"\x89PNG\r\n\x1a\n"
        + _png_chunk(b"IHDR", pack(">IIBBBBB", 2, 1, 8, 2, 0, 0, 0))
        + _png_chunk(b"IDAT", zlib.compress(pixels))
        + _png_chunk(b"IEND", b"")
    )


class _RecordedProvider(BaseHTTPRequestHandler):
    request_body: dict[str, object] | None = None
    request_bodies: list[dict[str, object]] = []
    request_count = 0
    response_contents: list[str] = []

    def do_POST(self) -> None:
        length = int(self.headers["Content-Length"])
        type(self).request_body = json.loads(self.rfile.read(length))
        type(self).request_bodies.append(type(self).request_body)
        type(self).request_count += 1
        content = type(self).response_contents.pop(0)
        payload = json.dumps(
            {
                "id": "recorded-response",
                "choices": [{"message": {"role": "assistant", "content": content}}],
            }
        ).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, _format: str, *_args: object) -> None:
        return


def valid_content() -> str:
    return json.dumps(
        {
            "schema_version": "engram.vlm-claim-proposals/v1",
            "claims": [
                {
                    "subject_entity_id": str(MUG_ID),
                    "predicate": "located_on",
                    "object_entity_id": str(TABLE_ID),
                    "confidence_ppm": 875_000,
                    "alternatives": [],
                    "evidence_region": {
                        "x_min_ppm": 0,
                        "y_min_ppm": 0,
                        "x_max_ppm": 1_000_000,
                        "y_max_ppm": 1_000_000,
                    },
                }
            ],
        }
    )


class VlmProposalContractTest(unittest.TestCase):
    def setUp(self) -> None:
        _RecordedProvider.request_body = None
        _RecordedProvider.request_bodies = []
        _RecordedProvider.request_count = 0
        _RecordedProvider.response_contents = [valid_content()]
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), _RecordedProvider)
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def tearDown(self) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.thread.join()

    def test_loopback_model_returns_typed_proposed_claim_with_bound_provenance(self) -> None:
        endpoint = f"http://127.0.0.1:{self.server.server_port}/v1/chat/completions"
        proposer = OpenAICompatibleVlm(
            VlmConfig(
                endpoint=endpoint,
                model_registry_id=MODEL_REGISTRY_ID,
                model_id="smolvlm-local",
                model_version="pinned-test-revision",
                model_sha256=MODEL_SHA256,
                vision_projector_sha256=VISION_PROJECTOR_SHA256,
                timeout_seconds=2,
            )
        )
        request = ProposalRequest(
            image=red_blue_png(),
            media_type="image/png",
            source_event_id=SOURCE_EVENT_ID,
            evidence_reference_ordinal=0,
            entities=(EntityRef(MUG_ID, "red mug"), EntityRef(TABLE_ID, "blue table")),
            predicates=("located_on",),
        )

        result = proposer.propose(request)

        self.assertEqual(result.contract_version, "engram.vlm-proposal-batch/v1")
        self.assertEqual(result.disposition, "PROPOSED_ONLY")
        self.assertEqual(result.source_event_id, SOURCE_EVENT_ID)
        self.assertEqual(result.evidence_reference_ordinal, 0)
        self.assertEqual(result.model_registry_id, MODEL_REGISTRY_ID)
        self.assertEqual(result.model_id, "smolvlm-local")
        self.assertEqual(result.model_version, "pinned-test-revision")
        self.assertEqual(result.model_sha256, MODEL_SHA256)
        self.assertEqual(result.vision_projector_sha256, VISION_PROJECTOR_SHA256)
        self.assertEqual(result.model_content_sha256, MODEL_CONTENT_SHA256)
        self.assertEqual(
            result.output_sha256,
            "ccb66889589b462ecab62897421451d3c629d09e4134a57af6dad891f1253603",
        )
        self.assertEqual(result.prompt_sha256, BASE_PROMPT_SHA256)
        self.assertEqual(len(result.input_sha256), 64)
        self.assertEqual(len(result.prompt_sha256), 64)
        self.assertEqual(len(result.schema_sha256), 64)
        self.assertEqual(len(result.claims), 1)
        claim = result.claims[0]
        self.assertEqual(claim.status, "PROPOSED")
        self.assertEqual(claim.subject_entity_id, MUG_ID)
        self.assertEqual(claim.predicate, "located_on")
        self.assertEqual(claim.object_entity_id, TABLE_ID)
        self.assertEqual(claim.confidence_ppm, 875_000)
        self.assertEqual(claim.alternatives, ())
        self.assertEqual(claim.evidence_region.x_min_ppm, 0)

        sent = _RecordedProvider.request_body
        self.assertIsNotNone(sent)
        assert sent is not None
        self.assertEqual(sent["model"], "smolvlm-local")
        self.assertEqual(sent["temperature"], 0)
        response_format = sent["response_format"]
        self.assertEqual(response_format["type"], "json_schema")
        self.assertTrue(response_format["json_schema"]["strict"])
        sent_schema = response_format["json_schema"]["schema"]
        self.assertEqual(sent_schema["additionalProperties"], False)
        self.assertEqual(sent_schema["properties"]["claims"]["maxItems"], 1)
        claim_properties = sent_schema["properties"]["claims"]["items"]["properties"]
        expected_entities = [str(MUG_ID), str(TABLE_ID)]
        self.assertEqual(claim_properties["subject_entity_id"]["enum"], expected_entities)
        self.assertEqual(claim_properties["object_entity_id"]["enum"], expected_entities)
        self.assertEqual(claim_properties["predicate"]["enum"], ["located_on"])
        self.assertEqual(claim_properties["alternatives"]["maxItems"], 0)
        region = claim_properties["evidence_region"]["properties"]
        self.assertEqual(region["x_min_ppm"]["const"], 0)
        self.assertEqual(region["y_min_ppm"]["const"], 0)
        self.assertEqual(region["x_max_ppm"]["const"], 1_000_000)
        self.assertEqual(region["y_max_ppm"]["const"], 1_000_000)
        image_url = sent["messages"][1]["content"][1]["image_url"]["url"]
        self.assertTrue(image_url.startswith("data:image/png;base64,"))

    def test_ingest_payload_binds_exact_batch_runtime_usage_cost_and_disposition(self) -> None:
        proposer, request = self._proposer_and_request("smolvlm-local")
        batch = proposer.propose(request)

        payload = build_model_run_payload(
            batch,
            ModelRunFacts(
                calibration_domain="visual-relation-demo",
                domain_policy_epoch=1,
                domain_policy_sha256="96f23dafac69f26591f71c81ebaf80b87bdaec33ef0f0687a411eded645f2c3a",
                serving_runtime="llama.cpp-b10567",
                prompt_template_id="vlm-claim-proposals-v1",
                sampling_parameters={"temperature": 0},
                latency_us=125_000,
                cost_microusd=0,
                prompt_tokens=128,
                completion_tokens=32,
                media_units=1,
                cache_status="MISS",
                safety_filters={"enabled": True},
                disposition="PROPOSED",
            ),
        )

        self.assertEqual(
            set(payload.fields),
            {
                "cache_status",
                "calibration_domain",
                "completion_tokens",
                "contract_version",
                "cost_microusd",
                "disposition",
                "domain_policy_epoch",
                "domain_policy_sha256",
                "latency_us",
                "media_units",
                "prompt_template_id",
                "prompt_tokens",
                "proposal_batch_json",
                "safety_filters_json",
                "sampling_parameters_json",
                "serving_runtime",
            },
        )
        self.assertEqual(payload.fields["latency_us"].string_value, "125000")
        self.assertEqual(payload.fields["cost_microusd"].string_value, "0")
        self.assertEqual(payload.fields["domain_policy_epoch"].string_value, "1")
        self.assertEqual(
            payload.fields["domain_policy_sha256"].string_value,
            "96f23dafac69f26591f71c81ebaf80b87bdaec33ef0f0687a411eded645f2c3a",
        )
        retained_batch = json.loads(payload.fields["proposal_batch_json"].string_value)
        self.assertEqual(retained_batch["source_event_id"], str(SOURCE_EVENT_ID))
        self.assertEqual(retained_batch["claims"][0]["status"], "PROPOSED")

    def test_ingest_payload_rejects_non_finite_sampling_values(self) -> None:
        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_RUN_FACTS"):
            ModelRunFacts(
                calibration_domain="visual-relation-demo",
                domain_policy_epoch=1,
                domain_policy_sha256="96f23dafac69f26591f71c81ebaf80b87bdaec33ef0f0687a411eded645f2c3a",
                serving_runtime="llama.cpp-b10567",
                prompt_template_id="vlm-claim-proposals-v1",
                sampling_parameters={"temperature": float("nan")},
                latency_us=125_000,
                cost_microusd=0,
                prompt_tokens=128,
                completion_tokens=32,
                media_units=1,
                cache_status="MISS",
                safety_filters={"enabled": True},
                disposition="PROPOSED",
            )

    def test_ingest_payload_rejects_invalid_policy_receipts(self) -> None:
        valid = {
            "calibration_domain": "visual-relation-demo",
            "domain_policy_epoch": 1,
            "domain_policy_sha256": "96f23dafac69f26591f71c81ebaf80b87bdaec33ef0f0687a411eded645f2c3a",
            "serving_runtime": "llama.cpp-b10567",
            "prompt_template_id": "vlm-claim-proposals-v1",
            "sampling_parameters": {"temperature": 0},
            "latency_us": 125_000,
            "cost_microusd": 0,
            "prompt_tokens": 128,
            "completion_tokens": 32,
            "media_units": 1,
            "cache_status": "MISS",
            "safety_filters": {"enabled": True},
            "disposition": "PROPOSED",
        }
        for invalid in (
            {"domain_policy_epoch": 0},
            {"domain_policy_sha256": "A" * 64},
        ):
            with self.subTest(invalid=invalid):
                with self.assertRaisesRegex(VlmError, "INVALID_MODEL_RUN_FACTS"):
                    ModelRunFacts(**(valid | invalid))

    def test_malformed_structured_output_gets_one_retry_only(self) -> None:
        _RecordedProvider.response_contents = ["not-json", valid_content()]
        endpoint = f"http://127.0.0.1:{self.server.server_port}/v1/chat/completions"
        proposer = OpenAICompatibleVlm(
            VlmConfig(
                endpoint,
                MODEL_REGISTRY_ID,
                "smolvlm-local",
                "pinned-test-revision",
                MODEL_SHA256,
                VISION_PROJECTOR_SHA256,
                2,
            )
        )
        request = ProposalRequest(
            red_blue_png(),
            "image/png",
            SOURCE_EVENT_ID,
            0,
            (EntityRef(MUG_ID, "red mug"), EntityRef(TABLE_ID, "blue table")),
            ("located_on",),
        )

        result = proposer.propose(request)

        self.assertEqual(len(result.claims), 1)
        self.assertEqual(_RecordedProvider.request_count, 2)
        self.assertNotEqual(result.prompt_sha256, BASE_PROMPT_SHA256)
        first_text = _RecordedProvider.request_bodies[0]["messages"][1]["content"][0]["text"]
        retry_text = _RecordedProvider.request_bodies[1]["messages"][1]["content"][0]["text"]
        self.assertNotEqual(first_text, retry_text)
        self.assertIn("Previous output failed", retry_text)

    def test_cli_emits_canonical_proposal_batch(self) -> None:
        endpoint = f"http://127.0.0.1:{self.server.server_port}/v1/chat/completions"
        root = Path(__file__).resolve().parents[4]
        with tempfile.TemporaryDirectory() as directory:
            temporary = Path(directory)
            image = temporary / "scene.png"
            image.write_bytes(red_blue_png())
            context = temporary / "context.json"
            context.write_text(
                json.dumps(
                    {
                        "entities": [
                            {"entity_id": str(MUG_ID), "label": "red mug"},
                            {"entity_id": str(TABLE_ID), "label": "blue table"},
                        ],
                        "predicates": ["located_on"],
                    }
                )
            )
            environment = os.environ.copy()
            environment["PYTHONPATH"] = str(root / "python")
            completed = subprocess.run(
                [
                    sys.executable,
                    str(root / "model-plugins/openai-compatible/propose.py"),
                    "--endpoint",
                    endpoint,
                    "--model-id",
                    "smolvlm-local",
                    "--model-registry-id",
                    str(MODEL_REGISTRY_ID),
                    "--model-version",
                    "pinned-test-revision",
                    "--model-sha256",
                    MODEL_SHA256,
                    "--vision-projector-sha256",
                    VISION_PROJECTOR_SHA256,
                    "--image",
                    str(image),
                    "--media-type",
                    "image/png",
                    "--source-event-id",
                    str(SOURCE_EVENT_ID),
                    "--evidence-reference-ordinal",
                    "0",
                    "--context",
                    str(context),
                ],
                cwd=root,
                env=environment,
                capture_output=True,
                text=True,
                timeout=5,
                check=False,
            )

        self.assertEqual(completed.returncode, 0, completed.stderr)
        receipt = json.loads(completed.stdout)
        self.assertEqual(receipt["contract_version"], "engram.vlm-proposal-batch/v1")
        self.assertEqual(receipt["disposition"], "PROPOSED_ONLY")
        self.assertEqual(receipt["claims"][0]["status"], "PROPOSED")
        self.assertEqual(receipt["claims"][0]["predicate"], "located_on")

    def test_checked_in_fixture_manifest_matches_exact_bytes(self) -> None:
        root = Path(__file__).resolve().parents[4]
        fixture_dir = root / "demo/fixtures/vlm"
        entries = {}
        for line in (fixture_dir / "manifest.sha256").read_text().splitlines():
            digest, filename = line.split("  ", 1)
            entries[filename] = digest

        self.assertEqual(
            entries.keys(),
            {"PROVENANCE.md", "context.json", "red-mug-on-blue-table.png"},
        )
        for filename, expected_digest in entries.items():
            actual_digest = hashlib.sha256((fixture_dir / filename).read_bytes()).hexdigest()
            self.assertEqual(actual_digest, expected_digest, filename)

    def test_model_cannot_add_belief_or_authority_fields(self) -> None:
        output = json.loads(valid_content())
        output["claims"][0]["status"] = "BELIEF"
        _RecordedProvider.response_contents = [json.dumps(output), json.dumps(output)]
        proposer, request = self._proposer_and_request("smolvlm-local")

        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_OUTPUT"):
            proposer.propose(request)

        self.assertEqual(_RecordedProvider.request_count, 2)

    def test_model_cannot_reference_an_entity_outside_the_request(self) -> None:
        output = json.loads(valid_content())
        output["claims"][0]["object_entity_id"] = "019c8f20-0000-7000-8000-000000000099"
        _RecordedProvider.response_contents = [json.dumps(output), json.dumps(output)]
        proposer, request = self._proposer_and_request("smolvlm-local")

        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_OUTPUT"):
            proposer.propose(request)

        self.assertEqual(_RecordedProvider.request_count, 2)

    def test_model_cannot_offer_the_subject_as_an_alternative_object(self) -> None:
        output = json.loads(valid_content())
        output["claims"][0]["alternatives"] = [
            {"object_entity_id": str(MUG_ID), "confidence_ppm": 100_000}
        ]
        _RecordedProvider.response_contents = [json.dumps(output), json.dumps(output)]
        proposer, request = self._proposer_and_request("smolvlm-local")

        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_OUTPUT"):
            proposer.propose(request)

        self.assertEqual(_RecordedProvider.request_count, 2)

    def test_model_cannot_repeat_the_same_proposition(self) -> None:
        output = json.loads(valid_content())
        output["claims"].append(dict(output["claims"][0]))
        _RecordedProvider.response_contents = [json.dumps(output), json.dumps(output)]
        proposer, request = self._proposer_and_request("smolvlm-local")

        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_OUTPUT"):
            proposer.propose(request)

        self.assertEqual(_RecordedProvider.request_count, 2)

    def test_model_must_follow_the_full_frame_specialized_schema(self) -> None:
        output = json.loads(valid_content())
        output["claims"][0]["evidence_region"]["x_min_ppm"] = 1
        _RecordedProvider.response_contents = [json.dumps(output), json.dumps(output)]
        proposer, request = self._proposer_and_request("smolvlm-local")

        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_OUTPUT"):
            proposer.propose(request)

        self.assertEqual(_RecordedProvider.request_count, 2)

    def test_model_cannot_return_an_alternative_for_the_zero_alternative_schema(self) -> None:
        output = json.loads(valid_content())
        output["claims"][0]["alternatives"] = [
            {"object_entity_id": str(SHELF_ID), "confidence_ppm": 100_000}
        ]
        _RecordedProvider.response_contents = [json.dumps(output), json.dumps(output)]
        proposer, request = self._proposer_and_request("smolvlm-local")
        request = ProposalRequest(
            request.image,
            request.media_type,
            request.source_event_id,
            request.evidence_reference_ordinal,
            request.entities + (EntityRef(SHELF_ID, "blue shelf"),),
            request.predicates,
        )

        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_OUTPUT"):
            proposer.propose(request)

        self.assertEqual(_RecordedProvider.request_count, 2)

    def test_model_output_rejects_duplicate_json_members(self) -> None:
        output = json.loads(valid_content())
        duplicate = (
            '{"schema_version":"engram.vlm-claim-proposals/v1","claims":[],'
            '"claims":' + json.dumps(output["claims"]) + "}"
        )
        _RecordedProvider.response_contents = [duplicate, duplicate]
        proposer, request = self._proposer_and_request("smolvlm-local")

        with self.assertRaisesRegex(VlmError, "INVALID_MODEL_OUTPUT"):
            proposer.propose(request)

        self.assertEqual(_RecordedProvider.request_count, 2)

    def test_non_loopback_endpoint_is_rejected(self) -> None:
        with self.assertRaisesRegex(VlmError, "INVALID_LOCAL_ENDPOINT"):
            VlmConfig(
                "https://models.example.com/v1/chat/completions",
                MODEL_REGISTRY_ID,
                "remote-model",
                "revision",
                MODEL_SHA256,
                VISION_PROJECTOR_SHA256,
            )

    def test_cross_language_request_contract_rejects_one_entity_and_non_ascii_identity(
        self,
    ) -> None:
        _, request = self._proposer_and_request("smolvlm-local")
        endpoint = f"http://127.0.0.1:{self.server.server_port}/v1/chat/completions"

        with self.assertRaisesRegex(VlmError, "INVALID_ENTITY_CONTEXT"):
            ProposalRequest(
                request.image,
                request.media_type,
                request.source_event_id,
                request.evidence_reference_ordinal,
                request.entities[:1],
                request.predicates,
            )
        for model_id, model_version in (
            ("model name", "pinned-test-revision"),
            ("mødel", "pinned-test-revision"),
            ("smolvlm-local", "version with spaces"),
            ("smolvlm-local", "revisiøn"),
        ):
            with (
                self.subTest(model_id=model_id, model_version=model_version),
                self.assertRaisesRegex(VlmError, "INVALID_MODEL_IDENTITY"),
            ):
                VlmConfig(
                    endpoint,
                    MODEL_REGISTRY_ID,
                    model_id,
                    model_version,
                    MODEL_SHA256,
                    VISION_PROJECTOR_SHA256,
                    2,
                )

    def test_model_swap_preserves_the_typed_proposal_contract(self) -> None:
        proposer, request = self._proposer_and_request("model-family-a")
        first = proposer.propose(request)
        _RecordedProvider.response_contents = [valid_content()]
        second, request = self._proposer_and_request("model-family-b")

        swapped = second.propose(request)

        self.assertEqual(first.claims, swapped.claims)
        self.assertEqual(first.contract_version, swapped.contract_version)
        self.assertEqual(swapped.model_id, "model-family-b")
        assert _RecordedProvider.request_body is not None
        self.assertEqual(_RecordedProvider.request_body["model"], "model-family-b")

    def _proposer_and_request(self, model_id: str) -> tuple[OpenAICompatibleVlm, ProposalRequest]:
        endpoint = f"http://127.0.0.1:{self.server.server_port}/v1/chat/completions"
        proposer = OpenAICompatibleVlm(
            VlmConfig(
                endpoint,
                MODEL_REGISTRY_ID,
                model_id,
                "pinned-test-revision",
                MODEL_SHA256,
                VISION_PROJECTOR_SHA256,
                2,
            )
        )
        request = ProposalRequest(
            red_blue_png(),
            "image/png",
            SOURCE_EVENT_ID,
            0,
            (EntityRef(MUG_ID, "red mug"), EntityRef(TABLE_ID, "blue table")),
            ("located_on",),
        )
        return proposer, request


if __name__ == "__main__":
    unittest.main()
