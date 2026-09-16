"""Public evidence transport: large original metadata never widens selected bytes."""

import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import jsonschema
from referencing import Registry, Resource

from source_evidence_peer import peer
from test_source_evidence_client import ROOT, MEMORY, EVIDENCE, sample, success
from engram.homewalk_client import ImportClientError
from engram.homewalk_source_evidence_client import SourceEvidenceContract, read_source_evidence
from engram.homewalk_source_import import SourceImportContract


class PersonalBoundedEvidence(unittest.TestCase):
    def test_fresh_evidence_commands_require_explicit_bounded_selection(self):
        reference, scope, report, raw = sample()
        report["contract_version"] = "engram.homewalk-source-evidence/v3"
        report["file_bytes"] = "155779484"
        headers = [
            (key, report["contract_version"] if key == "X-Engram-Homewalk-Contract" else value)
            for key, value in success(report, raw)[0][2]
        ]
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            scope_path = root / "scope.pb"
            scope_path.write_bytes(scope.SerializeToString())
            for operation, bounded in (("metadata", True), ("mcap", True), ("mcap", False)):
                with self.subTest(operation=operation, bounded=bounded):
                    output = root / f"{operation}-{bounded}.mcap"
                    replies = success(report, raw, headers=headers)
                    with peer(replies if operation == "mcap" and bounded else replies[:1]) as (
                        base,
                        received,
                    ):
                        result = subprocess.run(
                            [
                                sys.executable,
                                "-B",
                                "-m",
                                "engram.homewalk_source_evidence_cli",
                                "personal-" + operation,
                                "--api",
                                base,
                                "--scope",
                                str(scope_path),
                                "--import",
                                reference.import_id,
                                "--event",
                                reference.event_id,
                                "--ordinal",
                                str(reference.reference_ordinal),
                                "--request-sha256",
                                reference.request_sha256,
                                *(["--output", str(output)] if operation == "mcap" else []),
                                *(["--evidence-contract", "personal-bounded"] if bounded else []),
                            ],
                            input=json.dumps(
                                {"memory_capability": MEMORY, "evidence_capability": EVIDENCE}
                            ).encode(),
                            capture_output=True,
                            timeout=10,
                            cwd=ROOT,
                            env=os.environ
                            | {
                                "PYTHONPATH": os.pathsep.join(
                                    [str(ROOT / "python"), str(ROOT / "gen/python")]
                                )
                            },
                            check=False,
                        )
                    if bounded:
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertEqual(json.loads(result.stdout), report)
                        if operation == "mcap":
                            self.assertEqual(output.read_bytes(), raw)
                            self.assertEqual(output.stat().st_mode & 0o777, 0o600)
                        for path, header in received:
                            self.assertTrue(path.startswith("/v2/homewalk/source-imports/"))
                            self.assertEqual(
                                header["X-Engram-Homewalk-Contract"], report["contract_version"]
                            )
                    else:
                        self.assertEqual(result.returncode, 1)
                        self.assertEqual(result.stdout, b"")
                        self.assertEqual(
                            json.loads(result.stderr)["error"]["code"], "INVALID_RESPONSE"
                        )
                        self.assertFalse(output.exists())
                        self.assertEqual(len(received), 1)

    def test_personal_metadata_accepts_bounded_original_with_small_exact_projection(self):
        reference, scope, report, raw = sample()
        report["contract_version"] = "engram.homewalk-source-evidence/v3"
        for original_bytes in (67_108_865, 155_779_484, 536_870_912):
            with self.subTest(original_bytes=original_bytes):
                report["file_bytes"] = str(original_bytes)
                headers = [
                    (
                        key,
                        report["contract_version"]
                        if key == "X-Engram-Homewalk-Contract"
                        else value,
                    )
                    for key, value in success(report, raw)[0][2]
                ]
                with peer(success(report, raw, headers=headers)) as (base, received):
                    result = read_source_evidence(
                        base,
                        MEMORY,
                        EVIDENCE,
                        reference,
                        scope,
                        source_contract=SourceImportContract.PERSONAL,
                        evidence_contract=SourceEvidenceContract.PERSONAL_BOUNDED,
                    )
                    self.assertEqual(result.metadata.report, report)
                    self.assertEqual(result.mcap_bytes, raw)
                    self.assertEqual(len(received), 2)

    def test_original_and_selected_byte_limits_remain_independent_and_versioned(self):
        reference, scope, original, raw = sample()
        cases = (
            (
                SourceImportContract.PARTICIPANT,
                SourceEvidenceContract.PARTICIPANT,
                "file_bytes",
                67_108_865,
            ),
            (
                SourceImportContract.PERSONAL,
                SourceEvidenceContract.PERSONAL,
                "file_bytes",
                67_108_865,
            ),
            (
                SourceImportContract.PERSONAL,
                SourceEvidenceContract.PERSONAL_BOUNDED,
                "file_bytes",
                536_870_913,
            ),
            (
                SourceImportContract.PERSONAL,
                SourceEvidenceContract.PERSONAL_BOUNDED,
                "projection_bytes",
                67_108_865,
            ),
            (
                SourceImportContract.PERSONAL,
                SourceEvidenceContract.PERSONAL_BOUNDED,
                "message_bytes",
                67_108_865,
            ),
        )
        for source_contract, evidence_contract, field, count in cases:
            with self.subTest(evidence_contract=evidence_contract, field=field):
                report = copy.deepcopy(original)
                report["contract_version"] = evidence_contract.value
                if field == "message_bytes":
                    report["messages"][0]["data_bytes"] = str(count)
                else:
                    report[field] = str(count)
                headers = [
                    (
                        key,
                        report["contract_version"]
                        if key == "X-Engram-Homewalk-Contract"
                        else value,
                    )
                    for key, value in success(report, raw)[0][2]
                ]
                with peer(success(report, raw, headers=headers)[:1]) as (base, received):
                    with self.assertRaises(ImportClientError) as error:
                        read_source_evidence(
                            base,
                            MEMORY,
                            EVIDENCE,
                            reference,
                            scope,
                            source_contract=source_contract,
                            evidence_contract=evidence_contract,
                        )
                    self.assertEqual(error.exception.code, "INVALID_RESPONSE")
                    self.assertFalse(error.exception.outcome_unknown)
                    self.assertEqual(len(received), 1)

    def test_explicit_selection_refuses_mixed_contracts_and_has_no_upgrade_fallback(self):
        reference, scope, report, raw = sample()
        for source, evidence in (
            (SourceImportContract.PARTICIPANT, SourceEvidenceContract.PERSONAL_BOUNDED),
            (SourceImportContract.PERSONAL, SourceEvidenceContract.PARTICIPANT),
            (SourceImportContract.PERSONAL, "engram.homewalk-source-evidence/v3"),
        ):
            with (
                self.subTest(source=source, evidence=evidence),
                self.assertRaises(ImportClientError) as error,
            ):
                read_source_evidence(
                    "http://127.0.0.1:1",
                    MEMORY,
                    EVIDENCE,
                    reference,
                    scope,
                    source_contract=source,
                    evidence_contract=evidence,
                )
            self.assertEqual(error.exception.code, "INVALID_ARGUMENT")
        for expected, returned in (
            (None, "engram.homewalk-source-evidence/v3"),
            (SourceEvidenceContract.PERSONAL_BOUNDED, "engram.homewalk-source-evidence/v2"),
        ):
            report["contract_version"] = returned
            headers = [
                (key, returned if key == "X-Engram-Homewalk-Contract" else value)
                for key, value in success(report, raw)[0][2]
            ]
            with peer(success(report, raw, headers=headers)[:1]) as (base, received):
                with self.assertRaises(ImportClientError) as error:
                    read_source_evidence(
                        base,
                        MEMORY,
                        EVIDENCE,
                        reference,
                        scope,
                        source_contract=SourceImportContract.PERSONAL,
                        evidence_contract=expected,
                    )
                self.assertEqual(error.exception.code, "INVALID_RESPONSE")
                self.assertEqual(len(received), 1)

    def test_closed_successor_schema_preserves_legacy_and_selected_byte_bounds(self):
        schemas = [
            json.loads(
                (
                    ROOT / f"config/schema/homewalk-source-evidence-v{version}.schema.json"
                ).read_text()
            )
            for version in (1, 2, 3)
        ]
        registry = Registry().with_resources(
            [(body["$id"], Resource.from_contents(body)) for body in schemas]
        )
        _, _, report, _ = sample()
        for version, schema, limit in zip(
            (1, 2, 3), schemas, (67_108_864, 67_108_864, 536_870_912)
        ):
            jsonschema.Draft202012Validator.check_schema(schema)
            validator = jsonschema.Draft202012Validator(schema, registry=registry)
            report["contract_version"] = f"engram.homewalk-source-evidence/v{version}"
            for count in (
                0,
                1,
                67_108_864,
                67_108_865,
                155_779_484,
                536_870_911,
                536_870_912,
                536_870_913,
                2**64 - 1,
            ):
                with self.subTest(version=version, count=count):
                    report["file_bytes"] = str(count)
                    self.assertEqual(validator.is_valid(report), 1 <= count <= limit)
            report["file_bytes"] = "1"
            self.assertFalse(validator.is_valid(report | {"projection_bytes": "67108865"}))
            self.assertFalse(validator.is_valid(report | {"unexpected": True}))
            self.assertFalse(validator.is_valid(report | {"file_bytes": "01"}))


if __name__ == "__main__":
    unittest.main()
