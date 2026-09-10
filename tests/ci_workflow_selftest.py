#!/usr/bin/env python3
"""Negative controls for the GitHub Actions contract validator."""

from __future__ import annotations

import argparse
import importlib.util
import json
from pathlib import Path
import shutil
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "check_ci_workflows", ROOT / "scripts/check_ci_workflows.py"
)
assert SPEC is not None and SPEC.loader is not None
CHECKER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKER)


class WorkflowContractSelfTest(unittest.TestCase):
    def fixture(self) -> Path:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        (root / ".github").mkdir()
        shutil.copytree(ROOT / ".github/workflows", root / ".github/workflows")
        shutil.copy2(ROOT / ".github/dependabot.yml", root / ".github/dependabot.yml")
        (root / "config").mkdir()
        shutil.copy2(ROOT / "config/actions.lock.json", root / "config/actions.lock.json")
        shutil.copy2(ROOT / "config/required-checks.json", root / "config/required-checks.json")
        return root

    def assert_rejected(self, root: Path, diagnostic: str) -> None:
        errors = CHECKER.collect_errors(root)
        self.assertTrue(errors, "hostile workflow unexpectedly passed")
        self.assertTrue(
            any(diagnostic in error for error in errors),
            f"expected {diagnostic!r} in {errors!r}",
        )

    def test_unpinned_action_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8")
        text = text.replace(
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1",
            "actions/checkout@v7",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "not pinned by full SHA")

    def test_action_and_lock_cannot_move_together_to_unreviewed_sha(self) -> None:
        root = self.fixture()
        original = "3d3c42e5aac5ba805825da76410c181273ba90b1"
        hostile = "a" * 40
        for path in (root / ".github/workflows").glob("*.yml"):
            path.write_text(
                path.read_text(encoding="utf-8").replace(original, hostile),
                encoding="utf-8",
            )
        lock_path = root / "config/actions.lock.json"
        payload = json.loads(lock_path.read_text(encoding="utf-8"))
        payload["actions"]["actions/checkout"]["sha"] = hostile
        lock_path.write_text(json.dumps(payload), encoding="utf-8")
        self.assert_rejected(root, "exact reviewed action lock contract changed")

    def test_non_action_uses_entry_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1",
            "uses: docker://alpine:latest",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "unsupported uses entry")

    def test_m0_gate_commands_cannot_be_replaced_by_true(self) -> None:
        cases = (
            ("ci.yml", "run: ./scripts/mise.sh exec -- just ci-format-check"),
            ("ci.yml", "run: ./scripts/mise.sh exec -- just ci-contracts"),
            (
                "ci.yml",
                'run: ./scripts/mise.sh exec -- ./scripts/ci_language_tests.sh "${{ matrix.language }}" "${{ matrix.architecture }}"',
            ),
            (
                "security.yml",
                "run: ./scripts/mise.sh exec -- ./scripts/security.sh policy",
            ),
            (
                "security.yml",
                "run: ./scripts/mise.sh exec -- ./scripts/security.sh dependencies",
            ),
            (
                "security.yml",
                "run: ./scripts/mise.sh exec -- ./scripts/security.sh dependency-fixture",
            ),
            (
                "security.yml",
                "run: ./scripts/mise.sh exec -- ./scripts/security.sh container",
            ),
        )
        for workflow, command in cases:
            with self.subTest(workflow=workflow, command=command):
                root = self.fixture()
                path = root / ".github/workflows" / workflow
                text = path.read_text(encoding="utf-8").replace(command, "run: true", 1)
                self.assertNotEqual(text, path.read_text(encoding="utf-8"))
                path.write_text(text, encoding="utf-8")
                self.assert_rejected(root, "placeholder run commands are forbidden")

    def test_required_command_in_comment_cannot_mask_false_step(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        command = "run: ./scripts/mise.sh exec -- just ci-contracts"
        text = path.read_text(encoding="utf-8").replace(
            command,
            "# " + command + "\n        run: false",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'contracts' lost required")

    def test_quality_sentinel_dependency_cannot_be_removed(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "      - language-unit\n", "      - contracts\n", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'quality-gate' lost required")

    def test_property_smoke_cannot_be_removed_from_quality_gate(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "      - claims-beliefs-property-smoke\n", "", 1
        )
        self.assertNotEqual(text, path.read_text(encoding="utf-8"))
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'quality-gate' lost required")

    def test_property_smoke_case_floor_cannot_be_weakened(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace("--cases 256", "--cases 1", 1)
        self.assertNotEqual(text, path.read_text(encoding="utf-8"))
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'claims-beliefs-property-smoke' lost required")

    def test_security_sentinel_result_cannot_be_forged(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace(
            "DEPENDENCY_RESULT: ${{ needs.dependency-vulnerabilities.result }}",
            "DEPENDENCY_RESULT: success",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'security-gate' lost required")

    def test_nats_source_replay_cannot_be_removed(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8")
        replay_start = text.index(
            "      - name: Replay authenticated NATS source and build provenance\n"
        )
        next_job = text.index("\n  dependency-vulnerabilities:\n", replay_start)
        path.write_text(text[:replay_start] + text[next_job:], encoding="utf-8")
        self.assert_rejected(root, "job 'policy' lost required")

    def test_nats_source_replay_authority_cannot_be_mutated(self) -> None:
        cases = (
            (
                "https://codeload.github.com/nats-io/nats-server/tar.gz/"
                "d3bc0453384d00d37991b084263e59af828fa90d",
                "https://attacker.invalid/source.tar.gz",
            ),
            (
                "--manifest config/go-module-provenance/nats.json",
                "--manifest config/ci-source-gaps.json",
            ),
            ("--source-archive", "--ignored-archive"),
            ("--proto '=https'", "--proto '=http,https'"),
            ("--proto-redir '=https'", "--proto-redir '=http,https'"),
            ("--tlsv1.2", "--tlsv1.0"),
            ("--connect-timeout 20", "--connect-timeout 0"),
            ("--max-time 300", "--max-time 0"),
            ("--retry 2", "--retry 0"),
            ("--retry-all-errors", "--retry-connrefused"),
        )
        for required, hostile in cases:
            with self.subTest(required=required):
                root = self.fixture()
                path = root / ".github/workflows/security.yml"
                original = path.read_text(encoding="utf-8")
                mutated = original.replace(required, hostile, 1)
                self.assertNotEqual(mutated, original)
                path.write_text(mutated, encoding="utf-8")
                self.assert_rejected(root, "job 'policy' lost required")

    def test_nats_source_replay_cannot_be_skipped_or_downgraded(self) -> None:
        cases = (
            (
                "      - name: Replay authenticated NATS source and build provenance\n",
                "      - name: Replay authenticated NATS source and build provenance\n"
                "        if: ${{ false }}\n",
            ),
            (
                "        run: |\n"
                '          nats_source_dir="$(mktemp -d "${RUNNER_TEMP}/engram-nats-source.XXXXXX")"\n',
                "        run: |\n"
                "          exit 0\n"
                '          nats_source_dir="$(mktemp -d "${RUNNER_TEMP}/engram-nats-source.XXXXXX")"\n',
            ),
            (
                "          python3 scripts/verify_go_module_provenance.py "
                "--manifest config/go-module-provenance/nats.json ",
                "          python3 scripts/verify_go_module_provenance.py "
                "--test-local-runner --manifest config/go-module-provenance/nats.json ",
            ),
            (
                "          python3 scripts/verify_go_module_provenance.py "
                "--manifest config/go-module-provenance/nats.json ",
                "          export ENGRAM_GO_PROVENANCE_TEST_LOCAL_RUNNER=1\n"
                "          python3 scripts/verify_go_module_provenance.py "
                "--manifest config/go-module-provenance/nats.json ",
            ),
        )
        for required, hostile in cases:
            with self.subTest(hostile=hostile):
                root = self.fixture()
                path = root / ".github/workflows/security.yml"
                original = path.read_text(encoding="utf-8")
                mutated = original.replace(required, hostile, 1)
                self.assertNotEqual(mutated, original)
                path.write_text(mutated, encoding="utf-8")
                self.assert_rejected(root, "job 'policy' lost required")

    def test_otel_generated_replay_cannot_be_removed_or_downgraded(self) -> None:
        cases = (
            (
                "      - name: Replay authenticated OTel generated source and build provenance\n"
                "        run: python3 scripts/verify_go_module_provenance.py "
                "--manifest config/go-module-provenance/otel-minimal.json "
                "--replay-generated\n",
                "",
            ),
            ("--replay-generated", ""),
            (
                "--manifest config/go-module-provenance/otel-minimal.json",
                "--manifest config/go-module-provenance/nats.json",
            ),
        )
        for required, hostile in cases:
            with self.subTest(hostile=hostile):
                root = self.fixture()
                path = root / ".github/workflows/security.yml"
                original = path.read_text(encoding="utf-8")
                mutated = original.replace(required, hostile, 1)
                self.assertNotEqual(mutated, original)
                path.write_text(mutated, encoding="utf-8")
                self.assert_rejected(root, "job 'policy' lost required")

    def test_container_security_sentinel_dependency_cannot_be_removed(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace("      - container-security\n", "", 1)
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'security-gate' lost required")

    def test_container_security_sentinel_result_cannot_be_forged(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace(
            "CONTAINER_RESULT: ${{ needs.container-security.result }}",
            "CONTAINER_RESULT: success",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'security-gate' lost required")

    def test_arm_matrix_entry_cannot_be_removed(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "          - language: rust\n"
            "            architecture: arm64\n"
            "            runner: ubuntu-24.04-arm\n",
            "",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "exact native language matrix changed")

    def test_arm_matrix_runner_cannot_be_substituted(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "            runner: ubuntu-24.04-arm\n",
            "            runner: ubuntu-24.04\n",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "exact native language matrix changed")

    def test_matrix_exclusion_or_axis_cannot_bypass_exact_entries(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "      matrix:\n        include:\n",
            "      matrix:\n        extra-axis: [hostile]\n        include:\n",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "exact native language matrix changed")

    def test_immutable_base_resolution_cannot_be_replaced(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace(
            '          base="$(python3 scripts/resolve_ci_base.py \\\n',
            '          base="$CANDIDATE_SHA"\n',
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "lost exact immutable base resolution wiring")

    def test_report_verifier_id_must_belong_to_verifier_step(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "        id: verify-report\n", "        id: unrelated-verifier\n", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "report verifier step must own id verify-report")

    def test_failed_report_verification_cannot_upload(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "if: ${{ success() && steps.verify-report.outcome == 'success' }}",
            "if: ${{ always() }}",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "only successfully verified reports may be uploaded")

    def test_job_container_or_service_fails(self) -> None:
        for hostile in ("    container: alpine:latest\n", "    services:\n      db:\n"):
            with self.subTest(hostile=hostile):
                root = self.fixture()
                path = root / ".github/workflows/ci.yml"
                text = path.read_text(encoding="utf-8").replace(
                    "    runs-on: ubuntu-24.04\n",
                    hostile + "    runs-on: ubuntu-24.04\n",
                    1,
                )
                path.write_text(text, encoding="utf-8")
                self.assert_rejected(root, "job containers and services are forbidden")

    def test_path_filter_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace(
            "  pull_request:\n", "  pull_request:\n    paths:\n      - 'src/**'\n", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "path filters")

    def test_checkout_credentials_fail(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/conformance.yml"
        text = path.read_text(encoding="utf-8").replace(
            "persist-credentials: false", "persist-credentials: true", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "checkout credentials")

    def test_renamed_required_context_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/proto.yml"
        text = path.read_text(encoding="utf-8").replace(
            "    name: protobuf-contracts", "    name: renamed-protobuf", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "stable context")

    def test_empty_required_context_manifest_fails(self) -> None:
        root = self.fixture()
        path = root / "config/required-checks.json"
        payload = json.loads(path.read_text(encoding="utf-8"))
        payload["required_checks"] = []
        path.write_text(json.dumps(payload), encoding="utf-8")
        self.assert_rejected(root, "exact required context contract changed")

    def test_removing_legacy_required_context_fails(self) -> None:
        root = self.fixture()
        path = root / "config/required-checks.json"
        payload = json.loads(path.read_text(encoding="utf-8"))
        payload["required_checks"] = [
            entry
            for entry in payload["required_checks"]
            if entry["context"] != "four-language-golden-event"
        ]
        path.write_text(json.dumps(payload), encoding="utf-8")
        self.assert_rejected(root, "four-language-golden-event")

    def test_extra_write_permission_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace(
            "permissions:\n  contents: read\n",
            "permissions:\n  contents: read\n  pull-requests: write\n",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "exactly contents: read")

    def test_extra_cache_path_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace(
            "            .cache/conformance/cpp-deps\n",
            "            .cache/conformance/cpp-deps\n            .cache/trivy\n",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "cache paths must equal")

    def test_cache_lockfile_set_must_be_exact(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/ci.yml"
        text = path.read_text(encoding="utf-8").replace("'mise.lock'", "'README.md'", 1)
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "exact lockfile set")

    def test_cross_os_cache_archive_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace(
            "enableCrossOsArchive: false", "enableCrossOsArchive: true", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "cross-OS cache archives")

    def test_dependabot_ecosystems_and_directories_are_exact(self) -> None:
        root = self.fixture()
        path = root / ".github/dependabot.yml"
        text = path.read_text(encoding="utf-8").replace(
            "package-ecosystem: uv", "package-ecosystem: pip", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "exact ecosystem/directory contract changed")

    def test_yaml_extension_workflow_is_validated(self) -> None:
        root = self.fixture()
        source = root / ".github/workflows/security.yml"
        hostile = source.read_text(encoding="utf-8").replace(
            "permissions:\n  contents: read\n",
            "permissions:\n  contents: write\n",
            1,
        )
        (root / ".github/workflows/hostile.yaml").write_text(hostile, encoding="utf-8")
        self.assert_rejected(root, "hostile.yaml: top-level permissions")

    def test_scheduled_or_dispatch_trigger_fails(self) -> None:
        for event in ("schedule:\n    - cron: '0 0 * * *'", "workflow_dispatch:"):
            with self.subTest(event=event):
                root = self.fixture()
                path = root / ".github/workflows/ci.yml"
                text = path.read_text(encoding="utf-8").replace(
                    "on:\n  pull_request:\n", f"on:\n  {event}\n  pull_request:\n", 1
                )
                path.write_text(text, encoding="utf-8")
                self.assert_rejected(root, "triggers must be exactly")

    def test_nightly_property_trigger_is_exactly_allowlisted_schedule(self) -> None:
        for hostile in (
            "  pull_request:\n",
            "  workflow_dispatch:\n",
            "    - cron: '18 2 * * *'\n",
        ):
            with self.subTest(hostile=hostile):
                root = self.fixture()
                path = root / ".github/workflows/claims-beliefs-property-nightly.yml"
                text = path.read_text(encoding="utf-8")
                if "cron:" in hostile:
                    text = text.replace("    - cron: '17 2 * * *'\n", hostile, 1)
                else:
                    text = text.replace("  schedule:\n", hostile + "  schedule:\n", 1)
                path.write_text(text, encoding="utf-8")
                self.assert_rejected(root, "nightly triggers must be exactly")

    def test_nightly_property_workflow_cannot_be_removed(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/claims-beliefs-property-nightly.yml"
        path.unlink()
        self.assert_rejected(root, "required nightly property workflow is missing")

    def test_nightly_property_case_floor_cannot_be_weakened(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/claims-beliefs-property-nightly.yml"
        text = path.read_text(encoding="utf-8").replace("--cases 10000", "--cases 9999", 1)
        self.assertNotEqual(text, path.read_text(encoding="utf-8"))
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'nightly-randomized-replay' lost required")

    def test_nightly_property_rerun_seed_must_remain_reproducible(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/claims-beliefs-property-nightly.yml"
        text = path.read_text(encoding="utf-8").replace(
            "${{ github.sha }}:${{ github.run_id }}",
            "${{ github.sha }}:${{ github.run_id }}:${{ github.run_attempt }}",
            1,
        )
        self.assertNotEqual(text, path.read_text(encoding="utf-8"))
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'nightly-randomized-replay' lost required")

    def test_nightly_property_require_pass_cannot_be_removed(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/claims-beliefs-property-nightly.yml"
        text = path.read_text(encoding="utf-8").replace(
            "          python3 scripts/property_test_report.py require-pass \\\n"
            "            --report-dir .cache/ci/property/nightly\n",
            "          true\n",
            1,
        )
        self.assertNotEqual(text, path.read_text(encoding="utf-8"))
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "job 'nightly-randomized-replay' lost required")

    def test_nightly_property_artifact_cannot_upload_before_verification(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/claims-beliefs-property-nightly.yml"
        text = path.read_text(encoding="utf-8")
        verify_start = text.index("      - name: Verify bounded property report manifest\n")
        upload_start = text.index(
            "      - name: Upload bounded property reports and counterexample\n"
        )
        require_start = text.index("      - name: Require passing property result\n")
        verify = text[verify_start:upload_start]
        upload = text[upload_start:require_start]
        text = text[:verify_start] + upload + verify + text[require_start:]
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "must order run, verification, upload, and pass gate")

    def test_extra_push_branch_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/security.yml"
        text = path.read_text(encoding="utf-8").replace(
            "      - main\n", "      - main\n      - release\n", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "triggers must be exactly")

    def test_pull_request_type_filter_fails(self) -> None:
        root = self.fixture()
        path = root / ".github/workflows/conformance.yml"
        text = path.read_text(encoding="utf-8").replace(
            "  pull_request:\n", "  pull_request:\n    types: [opened, synchronize]\n", 1
        )
        path.write_text(text, encoding="utf-8")
        self.assert_rejected(root, "triggers must be exactly")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--quiet", action="store_true")
    arguments = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(WorkflowContractSelfTest)
    result = unittest.TextTestRunner(verbosity=1 if arguments.quiet else 2).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
