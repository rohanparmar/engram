#!/usr/bin/env python3
"""Hostile public-interface tests for scoped temporary-directory cleanup."""

from __future__ import annotations

import shlex
import subprocess
import tempfile
import unittest
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[1]
HELPER = REPO_ROOT / "scripts" / "remove_temp_dir.py"
SHELL_SOURCE_PATHS = (
    "*.sh",
    ":(glob)**/Dockerfile*",
    ":(glob).github/workflows/*.yml",
    ":(glob).github/workflows/*.yaml",
)


def contains_recursive_forced_rm(source: str) -> bool:
    operators = {";", "&&", "||", "|", "(", ")"}
    logical_lines: list[str] = []
    pending = ""
    for line in source.splitlines():
        pending += line
        if pending.endswith("\\"):
            pending = pending[:-1] + " "
        else:
            logical_lines.append(pending)
            pending = ""
    if pending:
        logical_lines.append(pending)

    for line in logical_lines:
        lexer = shlex.shlex(line, posix=True, punctuation_chars=";&|()")
        lexer.whitespace_split = True
        lexer.commenters = ""
        try:
            words = list(lexer)
        except ValueError:
            continue

        for index, word in enumerate(words):
            if word != line and any(character.isspace() for character in word):
                if contains_recursive_forced_rm(word):
                    return True
            substitution_start = word.find("$(")
            if substitution_start >= 0 and word.endswith(")"):
                if contains_recursive_forced_rm(word[substitution_start + 2 : -1]):
                    return True
            if word in operators:
                continue
            if word.rsplit("/", 1)[-1] != "rm":
                continue

            short_flags: set[str] = set()
            long_flags: set[str] = set()
            for argument in words[index + 1 :]:
                if argument in operators or argument == "--":
                    break
                if argument.startswith("--"):
                    long_flags.add(argument)
                elif argument.startswith("-"):
                    short_flags.update(argument[1:])
            recursive = "r" in short_flags or "R" in short_flags or "--recursive" in long_flags
            forced = "f" in short_flags or "--force" in long_flags
            if recursive and forced:
                return True
    return False


class RemoveTempDirSelfTest(unittest.TestCase):
    def run_helper(
        self, target: Path | str, allowed_parent: Path | str, prefix: str
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                "python3",
                str(HELPER),
                "--target",
                str(target),
                "--allowed-parent",
                str(allowed_parent),
                "--required-prefix",
                prefix,
            ],
            cwd=REPO_ROOT,
            check=False,
            capture_output=True,
            text=True,
        )

    def test_removes_only_the_matching_direct_child(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-cleanup-parent.") as parent_name:
            parent = Path(parent_name)
            target = parent / "engram-probe.target"
            sibling = parent / "engram-probe.sibling"
            (target / "nested").mkdir(parents=True)
            (target / "nested" / "data").write_text("fixture", encoding="utf-8")
            sibling.mkdir()

            result = self.run_helper(target, parent, "engram-probe.")

            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertFalse(target.exists())
            self.assertTrue(sibling.is_dir())

    def test_missing_matching_target_is_an_idempotent_success(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-cleanup-parent.") as parent_name:
            parent = Path(parent_name)
            target = parent / "engram-probe.missing"

            result = self.run_helper(target, parent, "engram-probe.")

            self.assertEqual(result.returncode, 0, result.stderr)

    def test_rejects_hostile_targets_without_mutating_them(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-cleanup-parent.") as parent_name:
            parent = Path(parent_name)
            nested = parent / "container" / "engram-probe.nested"
            nested.mkdir(parents=True)
            wrong_name = parent / "unrelated"
            wrong_name.mkdir()
            file_target = parent / "engram-probe.file"
            file_target.write_text("fixture", encoding="utf-8")

            cases = (
                ("relative target", "engram-probe.relative", parent, "engram-probe."),
                ("nested target", nested, parent, "engram-probe."),
                ("wrong name", wrong_name, parent, "engram-probe."),
                ("file target", file_target, parent, "engram-probe."),
                ("empty prefix", wrong_name, parent, ""),
                ("relative parent", parent / "engram-probe.missing", ".", "engram-probe."),
                (
                    "missing parent",
                    parent / "missing" / "engram-probe.missing",
                    parent / "missing",
                    "engram-probe.",
                ),
            )
            for label, target, allowed_parent, prefix in cases:
                with self.subTest(label=label):
                    result = self.run_helper(target, allowed_parent, prefix)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("cleanup refused", result.stderr.lower())

            self.assertTrue(nested.is_dir())
            self.assertTrue(wrong_name.is_dir())
            self.assertEqual(file_target.read_text(encoding="utf-8"), "fixture")

    def test_rejects_symlink_target_without_following_it(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-cleanup-parent.") as parent_name:
            parent = Path(parent_name)
            real_target = parent / "real-target"
            real_target.mkdir()
            marker = real_target / "marker"
            marker.write_text("retained", encoding="utf-8")
            link = parent / "engram-probe.link"
            link.symlink_to(real_target, target_is_directory=True)

            result = self.run_helper(link, parent, "engram-probe.")

            self.assertNotEqual(result.returncode, 0)
            self.assertIn("cleanup refused", result.stderr.lower())
            self.assertTrue(link.is_symlink())
            self.assertEqual(marker.read_text(encoding="utf-8"), "retained")

    def test_rejects_matching_directory_outside_allowed_parent(self) -> None:
        with (
            tempfile.TemporaryDirectory(prefix="engram-cleanup-parent.") as parent_name,
            tempfile.TemporaryDirectory(prefix="engram-cleanup-outside.") as outside_name,
        ):
            parent = Path(parent_name)
            outside = Path(outside_name)
            target = outside / "engram-probe.target"
            target.mkdir()

            result = self.run_helper(target, parent, "engram-probe.")

            self.assertNotEqual(result.returncode, 0)
            self.assertIn("cleanup refused", result.stderr.lower())
            self.assertTrue(target.is_dir())

    def test_repository_shell_cleanup_never_uses_unscoped_recursive_delete(self) -> None:
        tracked = subprocess.run(
            ["git", "ls-files", "-z", "--", *SHELL_SOURCE_PATHS],
            cwd=REPO_ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        paths = [REPO_ROOT / path for path in tracked.split("\0") if path]
        offenders = [
            path.relative_to(REPO_ROOT)
            for path in paths
            if contains_recursive_forced_rm(path.read_text(encoding="utf-8"))
        ]

        self.assertEqual(offenders, [])

    def test_recursive_force_guard_recognizes_equivalent_flag_spellings(self) -> None:
        for source in (
            "rm -rf target",
            "rm -fr target",
            "rm -r -f target",
            "rm -R --force target",
            "rm --recursive --force target",
            "/bin/rm -rf target",
            "command rm -r -f target",
            "run: rm -rf target",
            "{ rm -rf target; }",
            "env -- rm -rf target",
            "/usr/bin/env rm -rf target",
            "xargs rm -rf",
            "find . -exec rm -rf {} +",
            'value="$(rm -rf target)"',
            "trap 'rm -rf \"$target\"' EXIT",
            "run: |\n  rm --force --recursive target",
        ):
            with self.subTest(source=source):
                self.assertTrue(contains_recursive_forced_rm(source))

        for source in (
            "rm -r target",
            "rm --force target",
            "rm -r target && echo -f",
            "docker rm --force container",
            "python3 scripts/remove_temp_dir.py --target target",
        ):
            with self.subTest(source=source):
                self.assertFalse(contains_recursive_forced_rm(source))


if __name__ == "__main__":
    unittest.main()
