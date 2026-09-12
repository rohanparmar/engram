"""Fresh evidence transport and exact correlations through a synthetic HTTP peer."""

import copy
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from uuid import UUID

from source_evidence_peer import peer

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_client import ImportClientError  # noqa: E402
from engram.homewalk_source_evidence_client import (  # noqa: E402
    SourceEvidenceReference,
    get_source_evidence_metadata,
    read_source_evidence,
)
from engram.v1.common_pb2 import Scope, ENGRAM_ERROR_CODE_UNAUTHORIZED  # noqa: E402
from engram.v1.homewalk_demo_pb2 import HomewalkFailure  # noqa: E402

MEMORY = "synthetic-memory-capability-0123456789"
EVIDENCE = "synthetic-evidence-capability-0123456789"
CONTRACT = "engram.homewalk-source-evidence/v1"
IMPORT = "01989abc-0000-7000-8000-000000000001"
EVENT = "01989abc-0000-7000-8000-000000000002"
TENANT = "01989abc-0000-7000-8000-000000000003"
SITE = "01989abc-0000-7000-8000-000000000004"


def sample():
    # Real MCAP bytes serve only as opaque transport data in this synthetic peer.
    # Receiver tests independently prove selected-message derivation and lineage.
    raw = (ROOT / "adapters/mcap/fixtures/synthetic-two-channel.mcap").read_bytes()
    scope = Scope(
        tenant_id=UUID(TENANT).bytes, site_id=UUID(SITE).bytes, purpose="fixture", privacy_class=4
    )
    reference = SourceEvidenceReference(IMPORT, EVENT, 0, "a" * 64)
    report = {
        "contract_version": CONTRACT,
        "representation": "SELECTED_ORIGINAL_MESSAGES_IN_DERIVED_MCAP",
        "import_id": IMPORT,
        "checked_at": {"seconds": "1767225600", "nanos": "0"},
        "request_sha256": "a" * 64,
        "receipt_revision": "3",
        "receipt_sha256": "b" * 64,
        "source_policy_sha256": "c" * 64,
        "scope": {"tenant_id": TENANT, "site_id": SITE, "purpose": "fixture", "privacy_class": 4},
        "event_id": EVENT,
        "event_wire_sha256": "d" * 64,
        "reference_ordinal": "0",
        "evidence_id": EVENT,
        "selector_profile": "mcap-log-time-channel-order-half-open-v0",
        "content_sha256": "e" * 64,
        "file_bytes": str(len(raw)),
        "privacy_class": "SENSITIVE_PERSONAL",
        "topic": "/camera/front/raw",
        "selection": {
            "start_time_ns": None,
            "end_time_exclusive_ns": None,
            "frame_start": None,
            "frame_end_exclusive": None,
        },
        "messages": [
            {
                "record_ordinal": "3",
                "message_ordinal": "0",
                "channel_message_ordinal": "0",
                "channel_id": "1",
                "sequence": "0",
                "log_time_ns": "1700000000000000100",
                "publish_time_ns": "1700000000000000100",
                "data_bytes": "4",
                "data_sha256": "f" * 64,
            }
        ],
        "projection_sha256": hashlib.sha256(raw).hexdigest(),
        "projection_bytes": str(len(raw)),
    }
    return reference, scope, report, raw


def success(report, raw, *, headers=None):
    values = (
        [
            ("X-Engram-Homewalk-Contract", CONTRACT),
            ("X-Engram-Source-Import-Request-Sha256", report["request_sha256"]),
            ("X-Engram-Source-Import-Receipt-Sha256", report["receipt_sha256"]),
            ("X-Engram-Projection-Sha256", report["projection_sha256"]),
        ]
        if headers is None
        else headers
    )
    return [
        (200, "application/json", values, json.dumps(report).encode()),
        (200, "application/mcap", values, raw),
    ]


class SourceEvidenceClientTests(unittest.TestCase):
    def test_fresh_metadata_and_bytes_have_exact_request_scope_and_hash_correlations(self):
        reference, scope, report, raw = sample()
        with peer(success(report, raw)) as (base, received):
            result = read_source_evidence(base, MEMORY, EVIDENCE, reference, scope)
            self.assertEqual(result.mcap_bytes, raw)
            self.assertEqual(result.metadata.report, report)
            result.metadata.report.clear()
            self.assertEqual(result.metadata.report, report)
            self.assertNotIn("camera", repr(result))
            self.assertNotIn(MEMORY, repr(result))
        path = f"/v1/homewalk/source-imports/{IMPORT}/evidence/{EVENT}/0"
        self.assertEqual([item[0] for item in received], [path, path + "/mcap"])
        for _, headers in received:
            self.assertEqual(headers["X-Engram-Memory-Capability"], MEMORY)
            self.assertEqual(headers["X-Engram-Evidence-Capability"], EVIDENCE)
            self.assertEqual(headers["X-Engram-Homewalk-Contract"], CONTRACT)

    def test_metadata_rejects_wrong_scope_selector_numbers_unknown_fields_and_duplicates(self):
        reference, scope, original, raw = sample()
        variants = []
        for key, value in [
            ("import_id", SITE),
            ("event_id", SITE),
            ("request_sha256", "0" * 64),
            ("reference_ordinal", "00"),
            ("receipt_revision", 3),
            ("projection_bytes", str(67_108_865)),
            ("unexpected", True),
        ]:
            report = copy.deepcopy(original)
            report[key] = value
            variants.append(report)
        report = copy.deepcopy(original)
        report["scope"]["site_id"] = TENANT
        variants.append(report)
        report = copy.deepcopy(original)
        report["messages"][0]["data_bytes"] = -1
        variants.append(report)
        for report in variants:
            with self.subTest(report=report), peer(success(report, raw)) as (base, received):
                with self.assertRaises(ImportClientError) as error:
                    get_source_evidence_metadata(base, MEMORY, EVIDENCE, reference, scope)
                self.assertEqual(error.exception.code, "INVALID_RESPONSE")
                self.assertFalse(error.exception.outcome_unknown)
                self.assertEqual(len(received), 1)
        replies = success(original, raw)
        status, kind, headers, body = replies[0]
        body = body[:-1] + b',"topic":"duplicate"}'
        with peer([(status, kind, headers, body)]) as (base, _):
            with self.assertRaises(ImportClientError):
                get_source_evidence_metadata(base, MEMORY, EVIDENCE, reference, scope)

    def test_changed_or_denied_second_read_does_not_return_cached_bytes(self):
        reference, scope, report, raw = sample()
        denied = HomewalkFailure(
            code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3, retryable=False
        ).SerializeToString()
        for second in [
            (200, "application/mcap", success(report, raw)[1][2], raw + b"changed"),
            (
                200,
                "application/mcap",
                [(k, "0" * 64 if "Receipt" in k else v) for k, v in success(report, raw)[1][2]],
                raw,
            ),
            (403, "application/x-protobuf", [], denied),
        ]:
            with (
                self.subTest(status=second[0]),
                peer([success(report, raw)[0], second]) as (base, received),
            ):
                with self.assertRaises(ImportClientError) as error:
                    read_source_evidence(base, MEMORY, EVIDENCE, reference, scope)
                self.assertFalse(error.exception.outcome_unknown)
                self.assertEqual(len(received), 2)
                self.assertEqual(
                    error.exception.code,
                    "REMOTE_FAILURE" if second[0] == 403 else "INVALID_RESPONSE",
                )

    def test_point_selectors_remain_exact_and_orphan_ends_are_rejected(self):
        reference, scope, original, raw = sample()
        for field, start, end in (
            ("log_time_ns", "start_time_ns", "end_time_exclusive_ns"),
            ("channel_message_ordinal", "frame_start", "frame_end_exclusive"),
        ):
            report = copy.deepcopy(original)
            point = report["messages"][0][field]
            report["selection"][start] = point
            with peer(success(report, raw)) as (base, _):
                selected = get_source_evidence_metadata(base, MEMORY, EVIDENCE, reference, scope)
                self.assertEqual(selected.report["selection"][start], point)
                self.assertIsNone(selected.report["selection"][end])
            later = copy.deepcopy(report)
            later["messages"][0][field] = str(int(point) + 1)
            orphan = copy.deepcopy(original)
            orphan["selection"][end] = str(int(point) + 1)
            invalid_reports = [later, orphan]
            if field == "channel_message_ordinal":
                overflow = copy.deepcopy(report)
                overflow["selection"][start] = str(2**64 - 1)
                overflow["messages"][0][field] = str(2**64 - 1)
                invalid_reports.append(overflow)
            for invalid in invalid_reports:
                with self.subTest(field=field, selection=invalid["selection"]):
                    with peer(success(invalid, raw)) as (base, received):
                        with self.assertRaises(ImportClientError) as error:
                            get_source_evidence_metadata(base, MEMORY, EVIDENCE, reference, scope)
                        self.assertEqual(error.exception.code, "INVALID_RESPONSE")
                        self.assertEqual(len(received), 1)

    def test_invalid_reference_or_capability_never_dispatches(self):
        reference, scope, report, raw = sample()
        for base, capability, ref in [
            ("http://example.com", MEMORY, reference),
            (None, "bad", reference),
            (None, MEMORY, SourceEvidenceReference(IMPORT, EVENT, True, "a" * 64)),
            (None, MEMORY, SourceEvidenceReference(IMPORT, EVENT, 256, "a" * 64)),
            (None, MEMORY, SourceEvidenceReference(IMPORT, EVENT, 0, "A" * 64)),
        ]:
            with peer(success(report, raw)) as (local, received):
                with self.assertRaises(ImportClientError) as error:
                    read_source_evidence(base or local, capability, EVIDENCE, ref, scope)
                self.assertEqual(error.exception.code, "INVALID_ARGUMENT")
                self.assertEqual(received, [])

    def test_fresh_cli_writes_verified_bytes_to_a_new_private_file_without_overwrite(self):
        reference, scope, report, raw = sample()
        environment = os.environ.copy()
        environment["PYTHONPATH"] = os.pathsep.join(
            [str(ROOT / "python"), str(ROOT / "gen/python")]
        )
        credentials = json.dumps(
            {"memory_capability": MEMORY, "evidence_capability": EVIDENCE}
        ).encode()
        with tempfile.TemporaryDirectory() as directory:
            scope_path = Path(directory) / "scope.pb"
            output = Path(directory) / "selected.mcap"
            scope_path.write_bytes(scope.SerializeToString())
            for operation in ("metadata", "mcap", "mcap"):
                replies = success(report, raw)
                with peer(replies) as (base, _):
                    command = [
                        sys.executable,
                        "-m",
                        "engram.homewalk_source_evidence_cli",
                        operation,
                        "--api",
                        base,
                        "--scope",
                        str(scope_path),
                        "--import",
                        reference.import_id,
                        "--event",
                        reference.event_id,
                        "--ordinal",
                        "0",
                        "--request-sha256",
                        reference.request_sha256,
                    ]
                    exists = output.exists()
                    if operation == "mcap":
                        command += ["--output", str(output)]
                    result = subprocess.run(
                        command,
                        input=credentials,
                        capture_output=True,
                        timeout=10,
                        env=environment,
                        cwd=ROOT,
                        check=False,
                    )
                    if exists:
                        self.assertNotEqual(result.returncode, 0)
                    else:
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertEqual(json.loads(result.stdout), report)
                if operation == "mcap":
                    self.assertEqual(output.read_bytes(), raw)
                    self.assertEqual(stat.S_IMODE(output.stat().st_mode), 0o600)
            self.assertEqual(
                sorted(path.name for path in Path(directory).iterdir()),
                ["scope.pb", "selected.mcap"],
            )

    def test_cli_output_failures_cleanup_unpublished_bytes_and_preserve_published_file(self):
        reference, scope, report, raw = sample()
        environment = os.environ.copy()
        environment["PYTHONDONTWRITEBYTECODE"] = "1"
        environment["PYTHONPATH"] = os.pathsep.join(
            [str(ROOT / "python"), str(ROOT / "gen/python")]
        )
        credentials = json.dumps(
            {"memory_capability": MEMORY, "evidence_capability": EVIDENCE}
        ).encode()
        for failure in ("storage", "stdout"):
            with self.subTest(failure=failure), tempfile.TemporaryDirectory() as directory:
                scope_path = Path(directory) / "scope.pb"
                scope_path.write_bytes(scope.SerializeToString())
                output = Path(directory) / "selected.mcap"
                with peer(success(report, raw)) as (base, received):
                    command = [
                        sys.executable,
                        "-m",
                        "engram.homewalk_source_evidence_cli",
                        "mcap",
                        "--api",
                        base,
                        "--scope",
                        str(scope_path),
                        "--import",
                        reference.import_id,
                        "--event",
                        reference.event_id,
                        "--ordinal",
                        "0",
                        "--request-sha256",
                        reference.request_sha256,
                        "--output",
                        str(output),
                    ]
                    stdout = subprocess.PIPE
                    if failure == "storage":
                        # Only the child gets a zero regular-file write ceiling.
                        # Pipes and HTTP still work; publication must fail and
                        # remove the owned empty temporary file.
                        command = [
                            "/bin/sh",
                            "-c",
                            'ulimit -f 0; exec "$@"',
                            "engram-output-loss",
                            *command,
                        ]
                    else:
                        # The selected file can publish normally. Its later
                        # metadata output sees an actual pipe with no reader.
                        reader, stdout = os.pipe()
                        os.close(reader)
                    try:
                        result = subprocess.run(
                            command,
                            input=credentials,
                            stdout=stdout,
                            stderr=subprocess.PIPE,
                            timeout=10,
                            env=environment,
                            cwd=ROOT,
                            check=False,
                        )
                    finally:
                        if failure == "stdout":
                            os.close(stdout)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertEqual(
                        json.loads(result.stderr),
                        {"error": {"code": "OUTPUT_UNAVAILABLE", "outcome_unknown": False}},
                    )
                    self.assertFalse(result.stdout)
                    self.assertEqual(len(received), 2)
                    for secret in (MEMORY.encode(), EVIDENCE.encode()):
                        self.assertNotIn(secret, result.stderr)
                if failure == "storage":
                    self.assertFalse(output.exists())
                    self.assertEqual(
                        sorted(p.name for p in Path(directory).iterdir()), ["scope.pb"]
                    )
                else:
                    self.assertEqual(output.read_bytes(), raw)
                    self.assertEqual(stat.S_IMODE(output.stat().st_mode), 0o600)
                    self.assertEqual(
                        sorted(p.name for p in Path(directory).iterdir()),
                        ["scope.pb", "selected.mcap"],
                    )


if __name__ == "__main__":
    unittest.main()
