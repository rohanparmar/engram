"""Explicit personal memory/evidence transport; synthetic replies do not prove an owner."""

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
from test_image_teaching_client import ROOT, sample, reply, MEMORY_VARY, EVIDENCE_VARY
from test_source_evidence_client import MEMORY, EVIDENCE, success
from engram.homewalk_client import ImportClientError
from engram.homewalk_source_import import SourceImportContract
from engram.homewalk_image_teaching_client import (
    query_image_teachings,
    read_image_teaching_evidence,
)
from engram.v1.common_pb2 import ENGRAM_ERROR_CODE_UNAUTHORIZED
from engram.v1.homewalk_demo_pb2 import HomewalkFailure


class PersonalMemoryClient(unittest.TestCase):
    def test_fresh_personal_memory_and_evidence_commands_select_only_the_explicit_contract(self):
        scope, report, source, raw = sample()
        report["contract_version"] = "engram.homewalk-human-image-teaching/v2"
        item = report["items"][0]
        item["image"]["evidence_path"] = item["image"]["evidence_path"].replace("/v1/", "/v2/", 1)
        source["contract_version"] = "engram.homewalk-source-evidence/v2"
        headers = [
            (key, source["contract_version"] if key == "X-Engram-Homewalk-Contract" else value)
            for key, value in success(source, raw)[0][2]
        ]
        environment = os.environ.copy()
        environment["PYTHONPATH"] = os.pathsep.join(
            [str(ROOT / "python"), str(ROOT / "gen/python")]
        )
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            scope_path = path / "scope.pb"
            scope_path.write_bytes(scope.SerializeToString())
            for operation in ("query", "evidence", "metadata", "mcap"):
                memory = operation in ("query", "evidence")
                output = path / (operation + ".mcap")
                replies = ([reply(report)] if memory else []) + (
                    [] if operation == "query" else success(source, raw, headers=headers)
                )
                vary = ([MEMORY_VARY] if memory else []) + (
                    [] if operation == "query" else [EVIDENCE_VARY, EVIDENCE_VARY]
                )
                credentials = {"memory_capability": MEMORY}
                if operation != "query":
                    credentials["evidence_capability"] = EVIDENCE
                extra = (
                    (
                        ["--object-name", item["object_name"]]
                        if operation == "query"
                        else [
                            "--object-id",
                            item["effects"]["object_entity_id"],
                            "--assertion",
                            item["effects"]["assertion_event_id"],
                            "--output",
                            str(output),
                        ]
                    )
                    if memory
                    else [
                        "--import",
                        source["import_id"],
                        "--event",
                        source["event_id"],
                        "--ordinal",
                        "0",
                        "--request-sha256",
                        source["request_sha256"],
                        *(["--output", str(output)] if operation == "mcap" else []),
                    ]
                )
                with peer(replies, vary=vary) as (base, received):
                    result = subprocess.run(
                        [
                            sys.executable,
                            "-B",
                            "-m",
                            "engram.homewalk_memory_cli"
                            if memory
                            else "engram.homewalk_source_evidence_cli",
                            "personal-" + operation,
                            "--api",
                            base,
                            "--scope",
                            str(scope_path),
                            *extra,
                        ],
                        input=json.dumps(credentials).encode(),
                        capture_output=True,
                        timeout=10,
                        env=environment,
                        cwd=ROOT,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(
                        json.loads(result.stdout),
                        report
                        if operation == "query"
                        else item
                        if operation == "evidence"
                        else source,
                    )
                    self.assertTrue(all(p.startswith("/v2/homewalk/") for p, _ in received))
                    if operation in ("evidence", "mcap"):
                        self.assertEqual(output.read_bytes(), raw)

    def test_closed_personal_read_schemas_preserve_old_versions(self):
        _, teaching, source, _ = sample()
        resources = []
        for filename in (
            "homewalk-image-teaching-v1.schema.json",
            "homewalk-source-evidence-v1.schema.json",
        ):
            body = json.loads((ROOT / "config/schema" / filename).read_text())
            resources.append((body["$id"], Resource.from_contents(body)))
        registry = Registry().with_resources(resources)
        for stem, body, contract in (
            ("homewalk-image-teaching", teaching, "engram.homewalk-human-image-teaching/v2"),
            ("homewalk-source-evidence", source, "engram.homewalk-source-evidence/v2"),
        ):
            old = json.loads((ROOT / "config/schema" / (stem + "-v1.schema.json")).read_text())
            schema = json.loads((ROOT / "config/schema" / (stem + "-v2.schema.json")).read_text())
            jsonschema.Draft202012Validator.check_schema(schema)
            validator = jsonschema.Draft202012Validator(schema, registry=registry)
            self.assertFalse(validator.is_valid(body))
            personal = copy.deepcopy(body)
            personal["contract_version"] = contract
            if stem == "homewalk-image-teaching":
                personal["items"][0]["image"]["evidence_path"] = personal["items"][0]["image"][
                    "evidence_path"
                ].replace("/v1/", "/v2/", 1)
            validator.validate(personal)
            self.assertFalse(jsonschema.Draft202012Validator(old).is_valid(personal))
            self.assertFalse(validator.is_valid(personal | {"unexpected": True}))
            for key in personal:
                missing = personal.copy()
                del missing[key]
                self.assertFalse(validator.is_valid(missing))

    def test_personal_read_requeries_and_correlates_v2_original_evidence_without_fallback(self):
        scope, report, source, raw = sample()
        report["contract_version"] = "engram.homewalk-human-image-teaching/v2"
        item = report["items"][0]
        item["image"]["evidence_path"] = item["image"]["evidence_path"].replace("/v1/", "/v2/", 1)
        source["contract_version"] = "engram.homewalk-source-evidence/v2"
        headers = [
            (
                key,
                "engram.homewalk-source-evidence/v2"
                if key == "X-Engram-Homewalk-Contract"
                else value,
            )
            for key, value in success(source, raw)[0][2]
        ]
        denied = HomewalkFailure(code=ENGRAM_ERROR_CODE_UNAUTHORIZED, reason=3).SerializeToString()
        for revoked in (False, True):
            replies = [reply(report)] + success(source, raw, headers=headers)
            if revoked:
                replies[-1] = (403, "application/x-protobuf", [], denied)
            with peer(replies, vary=[MEMORY_VARY, EVIDENCE_VARY, EVIDENCE_VARY]) as (
                base,
                received,
            ):

                def call():
                    return read_image_teaching_evidence(
                        base,
                        MEMORY,
                        EVIDENCE,
                        scope,
                        item["effects"]["object_entity_id"],
                        item["effects"]["assertion_event_id"],
                        source_contract=SourceImportContract.PERSONAL,
                    )

                if revoked:
                    with self.assertRaises(ImportClientError) as error:
                        call()
                    self.assertEqual(
                        (error.exception.code, error.exception.status), ("REMOTE_FAILURE", 403)
                    )
                else:
                    result = call()
                    self.assertEqual(result.teaching, item)
                    self.assertEqual(result.source.mcap_bytes, raw)
                    self.assertEqual(result.teaching["claim_status"], "PROPOSED")
                    self.assertFalse(result.teaching["independently_observed"])
                self.assertEqual(len(received), 3)
                self.assertTrue(all(path.startswith("/v2/homewalk/") for path, _ in received))
                self.assertEqual(
                    received[0][1]["X-Engram-Homewalk-Contract"], report["contract_version"]
                )
                self.assertTrue(
                    all(
                        h["X-Engram-Homewalk-Contract"] == source["contract_version"]
                        for _, h in received[1:]
                    )
                )
        for expected, body in (
            (SourceImportContract.PARTICIPANT, report),
            (SourceImportContract.PERSONAL, sample()[1]),
        ):
            with peer([reply(body)], vary=MEMORY_VARY) as (base, received):
                with self.assertRaises(ImportClientError) as error:
                    query_image_teachings(
                        base,
                        MEMORY,
                        scope,
                        object_name=item["object_name"],
                        source_contract=expected,
                    )
                self.assertEqual(error.exception.code, "INVALID_RESPONSE")
                self.assertEqual(len(received), 1)
        wrong_path = copy.deepcopy(report)
        wrong_path["items"][0]["image"]["evidence_path"] = sample()[1]["items"][0]["image"][
            "evidence_path"
        ]
        with peer([reply(wrong_path)], vary=MEMORY_VARY) as (base, received):
            with self.assertRaises(ImportClientError):
                query_image_teachings(
                    base,
                    MEMORY,
                    scope,
                    object_name=item["object_name"],
                    source_contract=SourceImportContract.PERSONAL,
                )
            self.assertEqual(len(received), 1)


if __name__ == "__main__":
    unittest.main()
