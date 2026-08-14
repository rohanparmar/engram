#!/usr/bin/env python3
"""Hostile public-interface tests for claims-and-beliefs property receipts."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
BOUNDARY = ROOT / ".cache/ci/property"
SCRIPT = ROOT / "scripts/property_test_report.py"
SEED = "a782d05facbf842afbbfb160af1c6a8cd19b4d4d64143714a45ff5213dfd3bc3"


def write_json(path: Path, payload: object) -> None:
    path.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def file_entry(path: Path) -> dict[str, object]:
    return {
        "path": path.name,
        "bytes": path.stat().st_size,
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
    }


class PropertyReportSelfTest(unittest.TestCase):
    def setUp(self) -> None:
        BOUNDARY.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(dir=BOUNDARY)
        self.report = Path(self.temporary.name)

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def result(self, status: str = "PASS") -> dict[str, object]:
        result: dict[str, object] = {
            "schema_version": 1,
            "generator_schema_version": 1,
            "shrinker_schema_version": 1,
            "fixture_schema_version": 1,
            "profile": "smoke",
            "seed": SEED,
            "requested_histories": 256,
            "status": status,
        }
        if status != "INFRA_FAILURE":
            result.update(
                {
                    "histories_generated": 256 if status == "PASS" else 7,
                    "arrival_replays": 1024 if status == "PASS" else 28,
                    "regression_fixtures_replayed": 2,
                    "invariant_checks": {
                        "no_destructive_mutation": 256 if status == "PASS" else 7,
                        "deterministic_replay": 256 if status == "PASS" else 6,
                        "temporal_consistency": 256 if status == "PASS" else 7,
                        "lineage_completeness": 256 if status == "PASS" else 7,
                    },
                }
            )
        if status == "PROPERTY_FAILURE":
            result["counterexample_file"] = "counterexample.json"
        elif status == "INFRA_FAILURE":
            result["failure_reason"] = "fixture could not be decoded"
        return result

    def counterexample(self) -> dict[str, object]:
        return {
            "schema_version": 1,
            "name": "generated-smoke-7-deterministic-replay",
            "generator_schema_version": 1,
            "shrinker_schema_version": 1,
            "minimized": True,
            "profile": "smoke",
            "seed": SEED,
            "case_index": 7,
            "invariant": "DETERMINISTIC_REPLAY",
            "reason": "projection hashes differ",
            "reproduction_command": (
                "cargo run -p engram-property-tests -- --profile smoke --cases 8 "
                f"--seed {SEED} --report-dir .cache/ci/property/reproduction"
            ),
            "promotion_path": (
                "tests/property/beliefs/fixtures/regressions/"
                "generated-smoke-7-deterministic-replay.json"
            ),
            "history": {
                "evaluated_at": 30,
                "subject": 8,
                "claims": [
                    {
                        "id": 1,
                        "owner": 9,
                        "valid_start": 10,
                        "valid_end": None,
                        "recorded_at": 20,
                        "status": "CORROBORATED",
                        "confidence_basis_points": 9000,
                    }
                ],
                "relations": [],
                "pair_validations": [],
                "arrival_seed": SEED,
            },
        }

    def stage(self, status: str = "PASS") -> None:
        write_json(self.report / "result.json", self.result(status))
        (self.report / "test.log").write_text("property run completed\n", encoding="utf-8")
        paths = [self.report / "result.json", self.report / "test.log"]
        if status == "PROPERTY_FAILURE":
            write_json(self.report / "counterexample.json", self.counterexample())
            paths.append(self.report / "counterexample.json")
        write_json(
            self.report / "manifest.json",
            {
                "schema_version": 1,
                "profile": "smoke",
                "seed": SEED,
                "requested_histories": 256,
                "files": [file_entry(path) for path in sorted(paths)],
            },
        )

    def run_cli(self, action: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["python3", str(SCRIPT), action, "--report-dir", str(self.report)],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )

    def assert_rejected(self, diagnostic: str) -> None:
        completed = self.run_cli("verify")
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn(diagnostic, completed.stderr)

    def test_pass_receipt_verifies_and_satisfies_require_pass(self) -> None:
        self.stage()
        self.assertEqual(self.run_cli("verify").returncode, 0)
        self.assertEqual(self.run_cli("require-pass").returncode, 0)

    def test_well_formed_property_failure_verifies_but_does_not_pass(self) -> None:
        self.stage("PROPERTY_FAILURE")
        self.assertEqual(self.run_cli("verify").returncode, 0)
        completed = self.run_cli("require-pass")
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("PROPERTY_FAILURE", completed.stderr)

    def test_tracked_shrinker_envelope_passes_the_authoritative_verifier(self) -> None:
        self.stage("PROPERTY_FAILURE")
        tracked = (
            ROOT
            / "tests/property/beliefs/fixtures/regressions"
            / "generated-smoke-99-deterministic-replay.json"
        )
        (self.report / "counterexample.json").write_bytes(tracked.read_bytes())
        self._refresh_manifest(include_counterexample=True)
        self.assertEqual(self.run_cli("verify").returncode, 0)

    def test_well_formed_infrastructure_failure_verifies_without_semantic_claims(self) -> None:
        self.stage("INFRA_FAILURE")
        self.assertEqual(self.run_cli("verify").returncode, 0)
        completed = self.run_cli("require-pass")
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("INFRA_FAILURE", completed.stderr)

    def test_tampered_result_fails_digest_verification(self) -> None:
        self.stage()
        with (self.report / "result.json").open("a", encoding="utf-8") as handle:
            handle.write(" \n")
        self.assert_rejected("SHA-256")

    def test_unexpected_file_cannot_escape_bounded_report_set(self) -> None:
        self.stage()
        (self.report / "debug.dump").write_text("secret\n", encoding="utf-8")
        self.assert_rejected("report file set")

    def test_pass_requires_exact_profile_quota(self) -> None:
        self.stage()
        payload = self.result()
        payload["histories_generated"] = 255
        write_json(self.report / "result.json", payload)
        self._refresh_manifest()
        self.assert_rejected("exactly 256 histories")

    def test_pass_requires_two_arrival_replays_per_history(self) -> None:
        self.stage()
        payload = self.result()
        payload["arrival_replays"] = 511
        write_json(self.report / "result.json", payload)
        self._refresh_manifest()
        self.assert_rejected("at least 512 arrival replays")

    def test_pass_requires_every_invariant_for_every_history(self) -> None:
        self.stage()
        payload = self.result()
        checks = dict(payload["invariant_checks"])
        checks["lineage_completeness"] = 255
        payload["invariant_checks"] = checks
        write_json(self.report / "result.json", payload)
        self._refresh_manifest()
        self.assert_rejected("lineage_completeness")

    def test_property_failure_requires_a_minimized_counterexample(self) -> None:
        self.stage("PROPERTY_FAILURE")
        counterexample = self.counterexample()
        counterexample["minimized"] = False
        write_json(self.report / "counterexample.json", counterexample)
        self._refresh_manifest(include_counterexample=True)
        self.assert_rejected("minimized")

    def test_property_failure_requires_a_rust_replayable_claim_domain(self) -> None:
        self.stage("PROPERTY_FAILURE")
        counterexample = self.counterexample()
        counterexample["history"]["claims"][0]["status"] = "ACCEPTED"
        write_json(self.report / "counterexample.json", counterexample)
        self._refresh_manifest(include_counterexample=True)
        self.assert_rejected("Claim status")

    def test_property_failure_requires_present_relation_endpoints(self) -> None:
        self.stage("PROPERTY_FAILURE")
        counterexample = self.counterexample()
        counterexample["history"]["relations"] = [
            {
                "id": 2,
                "source": 1,
                "target": 99,
                "kind": "SUPPORTS",
                "recorded_at": 31,
            }
        ]
        write_json(self.report / "counterexample.json", counterexample)
        self._refresh_manifest(include_counterexample=True)
        self.assert_rejected("endpoint is absent")

    def test_property_failure_requires_generated_dag_order(self) -> None:
        self.stage("PROPERTY_FAILURE")
        counterexample = self.counterexample()
        counterexample["history"]["claims"].append(
            {
                "id": 2,
                "owner": 10,
                "valid_start": 11,
                "valid_end": None,
                "recorded_at": 21,
                "status": "RAW",
                "confidence_basis_points": 8000,
            }
        )
        counterexample["history"]["relations"] = [
            {
                "id": 3,
                "source": 1,
                "target": 2,
                "kind": "SUPPORTS",
                "recorded_at": 31,
            }
        ]
        write_json(self.report / "counterexample.json", counterexample)
        self._refresh_manifest(include_counterexample=True)
        self.assert_rejected("DAG order")

    def test_infrastructure_failure_cannot_claim_semantic_counts(self) -> None:
        self.stage("INFRA_FAILURE")
        payload = self.result("INFRA_FAILURE")
        payload["histories_generated"] = 0
        write_json(self.report / "result.json", payload)
        self._refresh_manifest()
        self.assert_rejected("result fields")

    def _refresh_manifest(self, *, include_counterexample: bool = False) -> None:
        paths = [self.report / "result.json", self.report / "test.log"]
        if include_counterexample:
            paths.append(self.report / "counterexample.json")
        write_json(
            self.report / "manifest.json",
            {
                "schema_version": 1,
                "profile": "smoke",
                "seed": SEED,
                "requested_histories": 256,
                "files": [file_entry(path) for path in sorted(paths)],
            },
        )


if __name__ == "__main__":
    unittest.main()
