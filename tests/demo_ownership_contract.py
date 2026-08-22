import copy
import importlib.util
import json
import stat
import subprocess
import sys
import types
import unittest
from pathlib import Path
from unittest import mock


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "demo-ownership.sh"
RECEIPT_VALIDATOR = ROOT / "scripts" / "validate_ownership_correction_receipt.py"
CLEAN_STATE = ROOT / "tests" / "demo_ownership_clean_state.py"
JUSTFILE = ROOT / "justfile"
TUTORIAL = ROOT / "docs" / "tutorials" / "claims-beliefs.md"
README = ROOT / "README.md"

VALID_RECEIPT = {
    "belief_id": "01920000-0000-7000-8000-000000000aaa",
    "correction_event_id": "01920000-0000-7000-8000-000000000402",
    "correction_status": "PROJECTED",
    "corrects_edge_id": "01920000-0000-7000-8000-000000000801",
    "historical_recorded_as_of": "2026-08-14T12:34:56.123456789Z",
    "new_claim_id": "01920000-0000-7000-8000-000000000704",
    "seed": {
        "alice_claim_id": "01920000-0000-7000-8000-000000000701",
        "bob_claim_id": "01920000-0000-7000-8000-000000000702",
        "late_wrong_claim_id": "01920000-0000-7000-8000-000000000703",
        "source_event_id": "01920000-0000-7000-8000-000000000401",
        "status": "CANONICAL",
        "supersedes_edge_id": "01920000-0000-7000-8000-000000000800",
    },
    "target_claim_id": "01920000-0000-7000-8000-000000000703",
}


def load_clean_state_runner() -> types.ModuleType:
    specification = importlib.util.spec_from_file_location(
        "demo_ownership_clean_state", CLEAN_STATE
    )
    if specification is None or specification.loader is None:
        raise RuntimeError("clean-state runner could not be loaded")
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)
    return module


class OwnershipDemoPackagingContract(unittest.TestCase):
    def test_unified_mvp_has_one_interactive_and_one_receipted_interface(self) -> None:
        script = SCRIPT.read_text(encoding="utf-8")
        justfile = JUSTFILE.read_text(encoding="utf-8")
        readme = README.read_text(encoding="utf-8")

        self.assertRegex(
            justfile,
            r"(?m)^demo-mvp:\n\s+\./scripts/demo-ownership\.sh --mvp$",
        )
        self.assertRegex(
            justfile,
            r"(?m)^demo-mvp-smoke:\n"
            r"\s+\./scripts/demo-ownership\.sh --mvp-smoke$",
        )
        self.assertIn(
            "--mvp) action_loop=1; product_spine=1; two_robot_pilot=1; process_pilot=1; mvp=1 ;;",
            script,
        )
        self.assertIn(
            "--mvp-smoke) action_loop=1; product_spine=1; two_robot_pilot=1; "
            "process_pilot=1; mvp=1; smoke=1 ;;",
            script,
        )
        self.assertIn(
            '"ENGRAM_ASSESSMENT_SQLITE_PATH=$demo_dir/assessments.sqlite"',
            script,
        )
        self.assertIn(
            '"$race_assessment_id_b" "$demo_dir/assessments.sqlite"',
            script,
        )
        self.assertIn("if (( action_loop && ! two_robot_pilot )); then", script)
        self.assertIn(
            'printf \'event_inspector_url=%s?event_id=%s\\n\' "$event_url" "$event_id"',
            script,
        )
        self.assertIn(
            "printf 'memory_inspector_capability=%s\\n' \"$memory_inspector_capability\"",
            script,
        )
        self.assertIn('f"{api_url}/v1/events/{event_id}"', script)
        self.assertIn(
            'assert event_detail["event"]["event_id"] == event_id',
            script,
        )
        for receipt in (
            "mvp=PASS",
            "mvp_story=EVENT->CLAIM->BELIEF->MEMORY->DECISION->EXECUTION->OUTCOME",
            "procedure_inspector_url=",
            "pilot_a_proposal_id=",
            "pilot_a_decision_id=",
            "pilot_a_execution_id=",
            "pilot_a_outcome_id=",
            "pilot_b_proposal_id=",
            "pilot_b_decision_id=",
            "pilot_b_execution_id=",
            "pilot_b_outcome_id=",
        ):
            self.assertIn(receipt, script)
        for command in ("just demo-mvp", "just demo-mvp-smoke"):
            self.assertIn(command, readme)
        tutorial = (ROOT / "docs" / "tutorials" / "mvp.md").read_text(encoding="utf-8")
        for receipt in (
            "memory_compile_current_owner=Bob",
            "memory_compile_actionable=true",
            "memory_compile_replay=BYTE_IDENTICAL",
        ):
            self.assertIn(receipt, tutorial)

    def test_unified_mvp_includes_one_recorded_vlm_proposal_trace(self) -> None:
        script = SCRIPT.read_text(encoding="utf-8")
        tutorial = (ROOT / "docs" / "tutorials" / "mvp.md").read_text(encoding="utf-8")

        self.assertIn("--example engram-vlm-proposal-demo", script)
        self.assertIn(
            '"ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES=$memory_allowed_privacy_classes"',
            script,
        )
        privacy_setup = script.split("memory_allowed_privacy_classes=PERSONAL\n", 1)[1].split(
            "api_environment=(", 1
        )[0]
        self.assertIn("if (( mvp )); then", privacy_setup)
        self.assertIn(
            "memory_allowed_privacy_classes=PERSONAL,SENSITIVE_PERSONAL",
            privacy_setup,
        )
        for receipt in (
            "vlm_proposal=RECORDED_SMOLVLM_FIXTURE",
            "vlm_proposal_ingest=",
            "vlm_proposal_retry=",
            "vlm_proposal_disposition=",
            "vlm_proposal_model_id=",
            "vlm_proposal_claim_status=",
            "vlm_proposal_edge=DERIVED_FROM",
            "vlm_proposal_evidence_ordinal=",
            "vlm_proposal_belief_count=",
            "vlm_proposal_evidence=EXACT_MCAP_VERIFIED",
            "vlm_proposal_story=MODEL_EVENT->PROPOSED_CLAIM->DERIVED_FROM->SOURCE_EVIDENCE",
            "vlm_proposal_inspector_url=",
            "vlm_model_inspector_url=",
            "vlm_source_event_inspector_url=",
            "vlm_evidence_reference_url=",
            "vlm_evidence_reference_status=UNVERIFIED_EDGE_ROUTE",
        ):
            self.assertIn(receipt, script)
        for evidence_contract in (
            "ENGRAM_DEMO_EVIDENCE_ROOT",
            "ENGRAM_LOCAL_EVIDENCE_CAPABILITY",
            "--evidence-catalog",
            "vlm_proposal_evidence_messages=",
            'b"ENGRAM / INSPECTOR"',
            'f"{models_url}?event_id={model_event_id}"',
            'f"{proposals_url}?event_id={model_event_id}"',
            'f"{event_url}?event_id={source_event_id}"',
            'b"PROPOSED is not BELIEF"',
        ):
            self.assertIn(evidence_contract, script)
        for receipt in (
            "vlm_proposal_ingest=ACCEPTED",
            "vlm_proposal_retry=DUPLICATE",
            "vlm_proposal_disposition=PROPOSED",
            "vlm_proposal_model_id=smolvlm-local",
            "vlm_proposal_claim_status=PROPOSED",
            "vlm_proposal_edge=DERIVED_FROM",
            "vlm_proposal_evidence_ordinal=0",
            "vlm_proposal_belief_count=0",
            "vlm_proposal_api=VERIFIED",
            "vlm_evidence_reference_url=",
            "vlm_evidence_reference_status=UNVERIFIED_EDGE_ROUTE",
        ):
            self.assertIn(receipt, tutorial)
        self.assertNotIn("vlm_evidence_inspector_url", tutorial)

    def test_public_demo_runs_correction_and_bitemporal_history(self) -> None:
        script = SCRIPT.read_text(encoding="utf-8")

        self.assertTrue(SCRIPT.stat().st_mode & stat.S_IXUSR)
        for required in (
            "engram-correction-demo",
            "--database-url-env",
            "--seed-claims-only",
            "ENGRAM_DEMO_DATABASE_URL",
            "correction_status",
            "correction_event_id",
            "new_claim_id",
            "target_claim_id",
            "corrects_edge_id",
            "belief_id",
            "historical_recorded_as_of",
            "validate_ownership_correction_receipt.py",
            "ENGRAM_LOCAL_MEMORY_CAPABILITY",
            "X-Engram-Memory-Capability",
            "world_at=",
            "recorded_as_of=",
            "current_query_cli=curl",
            "historical_query_cli=curl",
            "correction_lineage=NEW_CORRECTS_ORIGINAL",
            "original_claim=PRESERVED",
            "historical_query=ALICE_BEFORE_CORRECTION",
        ):
            self.assertIn(required, script)

        correction_call = script.split('"$correction_demo_binary"', 1)[1].split(
            "correction_status=", 1
        )[0]
        canonical_seed = script.split('if (( ! action_loop )); then\ncorrection_json="$(', 1)[
            1
        ].split("\nelse\nsubject_receipt=", 1)[0]
        self.assertNotIn("engram correct memory", correction_call)
        self.assertNotRegex(correction_call, r"(?i)\b(?:update|delete)\s+engram\.claims")
        self.assertNotIn("services/hub/bin/append-events", canonical_seed)
        self.assertNotIn("run_entity_cli ownership-append", canonical_seed)
        self.assertNotIn("run_entity_cli ownership-transfer", canonical_seed)
        self.assertNotIn("rm -rf", script)

    def test_canonical_and_legacy_ownership_modes_are_isolated(self) -> None:
        script = SCRIPT.read_text(encoding="utf-8")

        canonical_start = script.index('if (( ! action_loop )); then\ncorrection_json="$(')
        canonical_end = script.index("\nelse\nsubject_receipt=", canonical_start)
        canonical_seed = script[canonical_start:canonical_end]
        legacy_end = script.index("\nfi\n\napi_url=", canonical_end)
        legacy_seed = script[canonical_end:legacy_end]

        self.assertIn('"$correction_demo_binary"', canonical_seed)
        self.assertNotIn("append-events", canonical_seed)
        self.assertNotIn("services/hub/bin/append-events", script)
        self.assertIn("run_entity_cli entity-create", legacy_seed)
        self.assertNotIn("run_entity_cli ownership-append", legacy_seed)
        self.assertNotIn("run_entity_cli ownership-transfer", legacy_seed)
        self.assertIn('"$correction_demo_binary"', legacy_seed)
        self.assertIn("--seed-claims-only", legacy_seed)
        self.assertIn("canonical Belief isolation failed", script)
        self.assertIn("legacy Belief isolation failed", script)

    def test_python_verification_cannot_be_optimized_away(self) -> None:
        script = SCRIPT.read_text(encoding="utf-8")
        self.assertIn("sys.flags.optimize", script)
        self.assertIn("ownership demo verification requires unoptimized Python", script)

    def test_clean_state_recipe_runs_twice_with_fresh_build_state(self) -> None:
        justfile = JUSTFILE.read_text(encoding="utf-8")
        runner = CLEAN_STATE.read_text(encoding="utf-8")

        self.assertRegex(
            justfile,
            r"(?m)^demo-ownership-clean-state-test:\n"
            r"\s+\./scripts/mise\.sh exec -- python3 "
            r"tests/demo_ownership_clean_state\.py$",
        )
        self.assertRegex(
            justfile,
            r"(?m)^demo-mvp-clean-state-test:\n"
            r"\s+\./scripts/mise\.sh exec -- python3 "
            r"tests/demo_ownership_clean_state\.py --mvp$",
        )
        self.assertNotIn("demo-ownership-clean-machine-test", justfile)
        self.assertIn('TemporaryDirectory(prefix="engram-ownership-clean-state-', runner)
        self.assertIn('environment["CARGO_TARGET_DIR"]', runner)
        self.assertEqual(runner.count("run_once("), 3)
        self.assertIn("first != second", runner)
        self.assertIn("clean_state_runs=2", runner)
        self.assertIn("deterministic_replay=BYTE_IDENTICAL", runner)
        self.assertIn('smoke_mode = "--mvp-smoke"', runner)
        self.assertIn("sys.flags.optimize", runner)
        self.assertIn("ownership clean-state requires no existing demo containers", runner)
        self.assertIn("ownership clean-state leaked demo containers", runner)

    def test_optimized_clean_state_runner_fails_before_live_work(self) -> None:
        completed = subprocess.run(
            [sys.executable, "-O", str(CLEAN_STATE)],
            cwd=ROOT,
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn(
            "clean-state verification requires unoptimized Python",
            completed.stderr,
        )

    def test_tutorial_documents_acceptance_receipts(self) -> None:
        tutorial = TUTORIAL.read_text(encoding="utf-8")
        for required in (
            "just demo-ownership-clean-state-test",
            "correction_status=PROJECTED",
            "correction_lineage=NEW_CORRECTS_ORIGINAL",
            "original_claim=PRESERVED",
            "historical_query=ALICE_BEFORE_CORRECTION",
            "recorded_as_of",
        ):
            self.assertIn(required, tutorial)


class OwnershipCorrectionReceiptContract(unittest.TestCase):
    def run_validator(self, receipt: object) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(RECEIPT_VALIDATOR)],
            cwd=ROOT,
            input=json.dumps(receipt),
            text=True,
            capture_output=True,
            check=False,
        )

    def test_exact_receipt_is_accepted(self) -> None:
        completed = self.run_validator(VALID_RECEIPT)

        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertEqual(
            completed.stdout.strip(),
            "|".join(
                (
                    "PROJECTED",
                    "01920000-0000-7000-8000-000000000402",
                    "01920000-0000-7000-8000-000000000704",
                    "01920000-0000-7000-8000-000000000703",
                    "01920000-0000-7000-8000-000000000801",
                    "01920000-0000-7000-8000-000000000aaa",
                    "2026-08-14T12:34:56.123456789Z",
                )
            ),
        )

    def test_receipt_shape_and_types_fail_closed(self) -> None:
        cases = {}

        extra_top = copy.deepcopy(VALID_RECEIPT)
        extra_top["debug"] = "unexpected"
        cases["extra top-level field"] = extra_top

        missing_top = copy.deepcopy(VALID_RECEIPT)
        del missing_top["belief_id"]
        cases["missing top-level field"] = missing_top

        wrong_top_type = copy.deepcopy(VALID_RECEIPT)
        wrong_top_type["correction_status"] = True
        cases["wrong top-level type"] = wrong_top_type

        extra_seed = copy.deepcopy(VALID_RECEIPT)
        extra_seed["seed"]["debug"] = "unexpected"
        cases["extra seed field"] = extra_seed

        missing_seed = copy.deepcopy(VALID_RECEIPT)
        del missing_seed["seed"]["status"]
        cases["missing seed field"] = missing_seed

        wrong_seed_type = copy.deepcopy(VALID_RECEIPT)
        wrong_seed_type["seed"]["alice_claim_id"] = 7
        cases["wrong seed type"] = wrong_seed_type

        wrong_seed_id = copy.deepcopy(VALID_RECEIPT)
        wrong_seed_id["seed"]["alice_claim_id"] = VALID_RECEIPT["seed"]["bob_claim_id"]
        cases["wrong seed ID"] = wrong_seed_id

        wrong_seed_status = copy.deepcopy(VALID_RECEIPT)
        wrong_seed_status["seed"]["status"] = "ACCEPTED"
        cases["wrong seed status"] = wrong_seed_status

        for label, receipt in cases.items():
            with self.subTest(label=label):
                completed = self.run_validator(receipt)
                self.assertNotEqual(completed.returncode, 0)
                self.assertIn("ownership correction receipt rejected", completed.stderr)


class OwnershipCleanStateRunnerContract(unittest.TestCase):
    def setUp(self) -> None:
        self.runner = load_clean_state_runner()

    def test_port_collision_retries_with_new_ports(self) -> None:
        collision = subprocess.CompletedProcess(
            args=[],
            returncode=1,
            stdout="",
            stderr="Address already in use",
        )
        success = subprocess.CompletedProcess(
            args=[], returncode=0, stdout="smoke=PASS\n", stderr=""
        )
        with (
            mock.patch.object(
                self.runner, "available_ports", side_effect=[(18081, 14173), (18082, 14174)]
            ),
            mock.patch.object(self.runner, "demo_containers", return_value=set()),
            mock.patch.object(
                self.runner.subprocess, "run", side_effect=[collision, success]
            ) as run,
        ):
            receipt = self.runner.run_once(Path("/tmp/engram-clean-state-test"))

        self.assertEqual(receipt, "smoke=PASS\n")
        self.assertEqual(run.call_count, 2)
        self.assertEqual(run.call_args_list[0].args[0][1], "--smoke")

    def test_residual_demo_container_fails_closed(self) -> None:
        success = subprocess.CompletedProcess(
            args=[], returncode=0, stdout="smoke=PASS\n", stderr=""
        )
        with (
            mock.patch.object(self.runner, "available_ports", return_value=(18081, 14173)),
            mock.patch.object(
                self.runner,
                "demo_containers",
                return_value={"engram-ownership-demo-1-2"},
            ),
            mock.patch.object(self.runner.subprocess, "run", return_value=success),
            self.assertRaisesRegex(SystemExit, "leaked demo containers"),
        ):
            self.runner.run_once(Path("/tmp/engram-clean-state-test"))


if __name__ == "__main__":
    unittest.main()
