#!/usr/bin/env python3
"""Adversarial controls for immutable CI base selection."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/resolve_ci_base.py"
DCO_SCRIPT = ROOT / "tests/dco_signoff.sh"


class CiBaseSelfTest(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary.name)
        subprocess.run(["git", "init", "-q", "-b", "main"], cwd=self.root, check=True)
        subprocess.run(
            ["git", "config", "user.email", "ci-fixture@example.invalid"],
            cwd=self.root,
            check=True,
        )
        subprocess.run(["git", "config", "user.name", "CI fixture"], cwd=self.root, check=True)
        (self.root / "value.txt").write_text("base\n", encoding="utf-8")
        subprocess.run(["git", "add", "value.txt"], cwd=self.root, check=True)
        subprocess.run(["git", "commit", "-qm", "base"], cwd=self.root, check=True)
        self.base = self.rev_parse("HEAD")
        subprocess.run(
            ["git", "remote", "add", "origin", str(self.root)], cwd=self.root, check=True
        )
        subprocess.run(
            ["git", "update-ref", "refs/remotes/origin/main", self.base],
            cwd=self.root,
            check=True,
        )
        (self.root / "value.txt").write_text("candidate\n", encoding="utf-8")
        subprocess.run(["git", "commit", "-qam", "candidate"], cwd=self.root, check=True)
        self.candidate = self.rev_parse("HEAD")

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def rev_parse(self, reference: str) -> str:
        return subprocess.run(
            ["git", "rev-parse", reference],
            cwd=self.root,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def run_resolver(self, *arguments: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [os.environ.get("PYTHON", "python3"), str(SCRIPT), *arguments],
            cwd=self.root,
            check=False,
            capture_output=True,
            text=True,
        )

    def test_pull_request_uses_exact_ancestor(self) -> None:
        completed = self.run_resolver(
            "--event-name",
            "pull_request",
            "--candidate-sha",
            self.candidate,
            "--pull-request-base-sha",
            self.base,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertEqual(completed.stdout.strip(), self.base)

    def test_push_uses_valid_before_sha(self) -> None:
        completed = self.run_resolver(
            "--event-name",
            "push",
            "--candidate-sha",
            self.candidate,
            "--push-before-sha",
            self.base,
            "--default-branch",
            "main",
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertEqual(completed.stdout.strip(), self.base)

    def test_zero_push_sha_cannot_collapse_range_at_candidate_tip(self) -> None:
        subprocess.run(
            ["git", "update-ref", "refs/remotes/origin/main", self.candidate],
            cwd=self.root,
            check=True,
        )
        completed = self.run_resolver(
            "--event-name",
            "push",
            "--candidate-sha",
            self.candidate,
            "--push-before-sha",
            "0" * 40,
            "--default-branch",
            "main",
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("zero push boundary", completed.stderr)

    def test_unavailable_push_boundary_fails_closed(self) -> None:
        completed = self.run_resolver(
            "--event-name",
            "push",
            "--candidate-sha",
            self.candidate,
            "--push-before-sha",
            "f" * 40,
            "--default-branch",
            "main",
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("git cat-file", completed.stderr)

    def test_explicit_invalid_dco_base_never_falls_back(self) -> None:
        environment = os.environ.copy()
        environment["DCO_BASE_REF"] = "definitely-not-a-commit"
        completed = subprocess.run(
            [str(DCO_SCRIPT)],
            cwd=ROOT,
            env=environment,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("Explicit DCO_BASE_REF", completed.stderr)

    def test_dependabot_identity_is_not_bypassed_and_maintainer_resign_passes(
        self,
    ) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            (root / "tests").mkdir()
            script = root / "tests/dco_signoff.sh"
            shutil.copy2(DCO_SCRIPT, script)
            script.chmod(0o755)
            subprocess.run(["git", "init", "-q", "-b", "main"], cwd=root, check=True)
            subprocess.run(
                ["git", "config", "user.email", "maintainer@example.invalid"],
                cwd=root,
                check=True,
            )
            subprocess.run(
                ["git", "config", "user.name", "Fixture Maintainer"],
                cwd=root,
                check=True,
            )
            (root / "value.txt").write_text("base\n", encoding="utf-8")
            subprocess.run(["git", "add", "value.txt"], cwd=root, check=True)
            subprocess.run(["git", "commit", "-qm", "base"], cwd=root, check=True)
            base = subprocess.run(
                ["git", "rev-parse", "HEAD"],
                cwd=root,
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()

            (root / "value.txt").write_text("dependency update\n", encoding="utf-8")
            bot_environment = os.environ.copy()
            bot_environment.update(
                {
                    "GIT_AUTHOR_NAME": "dependabot[bot]",
                    "GIT_AUTHOR_EMAIL": ("49699333+dependabot[bot]@users.noreply.github.com"),
                    "GIT_COMMITTER_NAME": "dependabot[bot]",
                    "GIT_COMMITTER_EMAIL": ("49699333+dependabot[bot]@users.noreply.github.com"),
                }
            )
            subprocess.run(["git", "add", "value.txt"], cwd=root, check=True)
            subprocess.run(
                [
                    "git",
                    "commit",
                    "-qm",
                    "Bump dependency\n\nSigned-off-by: dependabot[bot] <support@github.com>",
                ],
                cwd=root,
                env=bot_environment,
                check=True,
            )
            dco_environment = os.environ.copy()
            dco_environment["DCO_BASE_REF"] = base
            rejected = subprocess.run(
                [str(script)],
                cwd=root,
                env=dco_environment,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(rejected.returncode, 0)
            self.assertIn("DCO sign-off missing", rejected.stderr)

            subprocess.run(
                ["git", "commit", "--amend", "--no-edit", "-s", "-q"],
                cwd=root,
                check=True,
            )
            accepted = subprocess.run(
                [str(script)],
                cwd=root,
                env=dco_environment,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertEqual(accepted.returncode, 0, accepted.stderr)

    def test_short_sha_and_nonancestor_fail_closed(self) -> None:
        short = self.run_resolver(
            "--event-name",
            "pull_request",
            "--candidate-sha",
            self.candidate,
            "--pull-request-base-sha",
            self.base[:12],
        )
        self.assertNotEqual(short.returncode, 0)
        self.assertIn("full 40-hex", short.stderr)

        unrelated = subprocess.run(
            ["git", "commit-tree", f"{self.base}^{{tree}}"],
            cwd=self.root,
            input="unrelated\n",
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        rejected = self.run_resolver(
            "--event-name",
            "pull_request",
            "--candidate-sha",
            self.candidate,
            "--pull-request-base-sha",
            unrelated,
        )
        self.assertNotEqual(rejected.returncode, 0)
        self.assertIn("not an ancestor", rejected.stderr)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--quiet", action="store_true")
    arguments = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CiBaseSelfTest)
    result = unittest.TextTestRunner(verbosity=1 if arguments.quiet else 2).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
