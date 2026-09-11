"""Actual temporary Git checkouts and child environments; no Cargo or PostgreSQL."""

import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "pg_build_identity", ROOT / "tests/site-ledger/build_identity.py"
)
helper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helper)


class BuildIdentityTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="engram-pg-identity-")
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name) / "source"
        self.root.mkdir()
        (self.root / "config").mkdir()
        for name in ["VERSION", "config/version-metadata.toml"]:
            shutil.copy2(ROOT / name, self.root / name)
        (self.root / "tracked").write_text("original\n")
        (self.root / "link").symlink_to("tracked")
        self.env = {
            key: value
            for key, value in os.environ.items()
            if not key.startswith("GIT_") and key not in helper.OVERRIDES
        }
        self.git("init", "-q")
        self.git("add", ".")
        self.git(
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "Fixture",
        )
        self.output = Path(self.directory.name) / "child.json"
        self.command = [
            sys.executable,
            "-c",
            "import json,os,pathlib,sys; pathlib.Path(sys.argv[1]).write_text(json.dumps(dict(os.environ)))",
            str(self.output),
        ]

    def git(self, *args):
        return subprocess.check_output(["git", "-C", str(self.root), *args], env=self.env)

    def test_clean_phase_reuses_exact_identity_only_in_child(self):
        phase = helper.prepare_phase(self.root, self.env)
        self.assertTrue(phase["optimized"])
        original = self.env.copy()
        values = []
        for _ in range(2):
            self.assertEqual(helper.run_phase(self.root, phase, self.command, self.env), 0)
            values.append(json.loads(self.output.read_text()))
        self.assertEqual(values[0], values[1])
        self.assertEqual(
            values[0]["ENGRAM_BUILD_GIT_SHA"], self.git("rev-parse", "HEAD").decode().strip()
        )
        self.assertEqual(values[0]["ENGRAM_BUILD_GIT_DIRTY"], "0")
        self.assertGreater(int(values[0]["SOURCE_DATE_EPOCH"]), 0)
        self.assertEqual(self.env, original)

    def test_initial_dirty_or_any_explicit_override_preserves_passthrough(self):
        for key in helper.OVERRIDES:
            with self.subTest(key=key):
                env = {**self.env, key: "intentional-invalid-value"}
                phase = helper.prepare_phase(self.root, env)
                self.assertFalse(phase["optimized"])
                self.assertEqual(helper.run_phase(self.root, phase, self.command, env), 0)
                child = json.loads(self.output.read_text())
                self.assertEqual(child[key], env[key])
                self.assertEqual(set(helper.OVERRIDES).intersection(child), {key})
        (self.root / "untracked").write_text("dirty")
        phase = helper.prepare_phase(self.root, self.env)
        self.assertFalse(phase["optimized"])
        self.assertEqual(helper.run_phase(self.root, phase, self.command, self.env), 0)
        self.assertFalse(set(helper.OVERRIDES).intersection(json.loads(self.output.read_text())))

    def test_restored_mtime_hidden_content_change_refuses_before_child(self):
        phase = helper.prepare_phase(self.root, self.env)
        path = self.root / "tracked"
        before = path.stat()
        self.git("update-index", "--assume-unchanged", "tracked")
        path.write_text("modified\n")
        os.utime(path, ns=(before.st_atime_ns, before.st_mtime_ns))
        self.assertEqual(self.git("status", "--porcelain"), b"")
        with self.assertRaisesRegex(RuntimeError, "tracked|source"):
            helper.run_phase(self.root, phase, self.command, self.env)
        self.assertFalse(self.output.exists())

    def test_untracked_mode_path_and_symlink_drift_refuse_before_child(self):
        for change in ["untracked", "mode", "path", "symlink"]:
            with self.subTest(change=change):
                phase = helper.prepare_phase(self.root, self.env)
                if change == "untracked":
                    (self.root / "new").write_text("new")
                elif change == "mode":
                    (self.root / "tracked").chmod(0o755)
                elif change == "path":
                    self.git("mv", "tracked", "renamed")
                else:
                    (self.root / "link").unlink()
                    (self.root / "link").symlink_to("VERSION")
                with self.assertRaises(RuntimeError):
                    helper.run_phase(self.root, phase, self.command, self.env)
                self.assertFalse(self.output.exists())
                self.git("reset", "--hard", "HEAD")
                if (self.root / "new").exists():
                    (self.root / "new").unlink()

    def test_source_changed_by_child_is_not_reported_as_success(self):
        phase = helper.prepare_phase(self.root, self.env)
        command = [
            sys.executable,
            "-c",
            "import pathlib,sys; pathlib.Path(sys.argv[1]).write_text('changed')",
            str(self.root / "tracked"),
        ]
        with self.assertRaisesRegex(RuntimeError, "source"):
            helper.run_phase(self.root, phase, command, self.env)

    def test_cli_state_roundtrip_preserves_child_output_and_failure(self):
        state = Path(self.directory.name) / "phase.json"
        cli = [sys.executable, str(ROOT / "tests/site-ledger/build_identity.py")]
        prepared = subprocess.run(
            [*cli, "prepare", str(self.root), str(state)],
            env=self.env,
            capture_output=True,
            check=False,
        )
        self.assertEqual(prepared.returncode, 0, prepared.stderr)
        executed = subprocess.run(
            [
                *cli,
                "run",
                str(self.root),
                str(state),
                "--",
                sys.executable,
                "-c",
                "import sys; print('selector stdout'); print('selector stderr', file=sys.stderr); sys.exit(7)",
            ],
            env=self.env,
            capture_output=True,
            check=False,
        )
        self.assertEqual(executed.returncode, 7)
        self.assertEqual(executed.stdout, b"selector stdout\n")
        self.assertEqual(executed.stderr, b"selector stderr\n")

    def test_ambient_git_redirection_cannot_choose_phase_identity(self):
        env = {**self.env, "GIT_DIR": "/nonexistent/foreign.git", "GIT_WORK_TREE": "/nonexistent"}
        phase = helper.prepare_phase(self.root, env)
        self.assertTrue(phase["optimized"])
        self.assertEqual(helper.run_phase(self.root, phase, self.command, env), 0)
        self.assertEqual(
            json.loads(self.output.read_text())["ENGRAM_BUILD_GIT_SHA"],
            self.git("rev-parse", "HEAD").decode().strip(),
        )


if __name__ == "__main__":
    unittest.main()
