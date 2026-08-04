#!/usr/bin/env python3
"""Prove that the strict documentation build rejects broken internal links."""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

CONFIG = """\
site_name: Link fixture
docs_dir: docs
site_dir: site
strict: true
validation:
  links:
    not_found: warn
    anchors: warn
"""
CHECKER = Path(__file__).resolve().parents[1] / "scripts" / "check_docs_links.py"


def run_build(root: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-m", "mkdocs", "build", "--strict", "--clean", "-f", "mkdocs.yml"],
        cwd=root,
        check=False,
        capture_output=True,
        text=True,
    )


def run_repository_check(root: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(CHECKER), "--root", str(root), "docs"],
        cwd=root,
        check=False,
        capture_output=True,
        text=True,
    )


def require_failure(result: subprocess.CompletedProcess[str], reason: str) -> None:
    if result.returncode == 0:
        raise SystemExit(f"strict docs build accepted {reason}")
    output = f"{result.stdout}\n{result.stderr}".lower()
    if "warning" not in output and "not found" not in output:
        raise SystemExit(f"strict docs build failed for the wrong reason:\n{output}")


with tempfile.TemporaryDirectory(prefix="engram-doc-links-") as temporary:
    root = Path(temporary)
    docs = root / "docs"
    docs.mkdir()
    (root / "mkdocs.yml").write_text(CONFIG, encoding="utf-8")
    (docs / "target.md").write_text("# Existing heading\n", encoding="utf-8")

    (docs / "index.md").write_text("[missing](missing.md)\n", encoding="utf-8")
    require_failure(run_build(root), "a missing document link")

    (docs / "index.md").write_text(
        "[missing anchor](target.md#not-a-heading)\n", encoding="utf-8"
    )
    require_failure(run_build(root), "a missing document anchor")

    (docs / "index.md").write_text(
        "[working link](target.md#existing-heading)\n", encoding="utf-8"
    )
    valid = run_build(root)
    if valid.returncode != 0:
        raise SystemExit(f"strict docs build rejected a valid fixture:\n{valid.stderr}")

    (root / "GOVERNANCE.md").write_text("# RFC process\n", encoding="utf-8")
    (docs / "index.md").write_text(
        "[governance](https://github.com/generalrobotics/engram/blob/main/"
        "GOVERNANCE.md#rfc-process)\n",
        encoding="utf-8",
    )
    repository_valid = run_repository_check(root)
    if repository_valid.returncode != 0:
        raise SystemExit(
            "repository-aware checker rejected a valid canonical link:\n"
            f"{repository_valid.stderr}"
        )

    (docs / "index.md").write_text(
        "[bad root](https://github.com/generalrobotics/engram/blob/main/MISSING.md)\n",
        encoding="utf-8",
    )
    if run_repository_check(root).returncode == 0:
        raise SystemExit("repository-aware checker accepted a missing root document")

    (docs / "index.md").write_text('<a href="missing.html">broken HTML</a>\n', encoding="utf-8")
    if run_repository_check(root).returncode == 0:
        raise SystemExit("repository-aware checker accepted a broken raw-HTML link")

print("Documentation broken-link and anchor self-test passed.")
