import stat
import subprocess
import sys
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "demo-ownership.sh"
CLEAN_STATE = ROOT / "tests" / "demo_ownership_clean_state.py"
JUSTFILE = ROOT / "justfile"
TUTORIAL = ROOT / "docs" / "tutorials" / "claims-beliefs.md"


class OwnershipDemoPackagingContract(unittest.TestCase):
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
            r"(?m)^demo-ownership-clean-machine-test:\n"
            r"\s+\./scripts/mise\.sh exec -- python3 "
            r"tests/demo_ownership_clean_state\.py$",
        )
        self.assertIn('TemporaryDirectory(prefix="engram-ownership-clean-state-', runner)
        self.assertIn('environment["CARGO_TARGET_DIR"]', runner)
        self.assertEqual(runner.count("run_once("), 3)
        self.assertIn("first != second", runner)
        self.assertIn("clean_state_runs=2", runner)
        self.assertIn("deterministic_replay=BYTE_IDENTICAL", runner)
        self.assertIn("sys.flags.optimize", runner)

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
            "just demo-ownership-clean-machine-test",
            "correction_status=PROJECTED",
            "correction_lineage=NEW_CORRECTS_ORIGINAL",
            "original_claim=PRESERVED",
            "historical_query=ALICE_BEFORE_CORRECTION",
            "recorded_as_of",
        ):
            self.assertIn(required, tutorial)


if __name__ == "__main__":
    unittest.main()
