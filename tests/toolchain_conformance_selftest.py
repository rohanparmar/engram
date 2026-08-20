#!/usr/bin/env python3
"""Prove the version conformance gate detects a duplicated-pin mismatch."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
FILES = (
    ".node-version",
    ".python-version",
    "Cargo.lock",
    "buf.gen.yaml",
    "buf.yaml",
    "mise.lock",
    "mise.toml",
    "package.json",
    "pnpm-lock.yaml",
    "pyproject.toml",
    "rust-toolchain.toml",
    "uv.lock",
    "versions.lock",
    ".devcontainer/Dockerfile",
    "scripts/bootstrap.sh",
    "scripts/check-lockfiles.sh",
    "scripts/ci_language_tests.sh",
    "scripts/hub-fuzz.sh",
    "scripts/mise.sh",
)


def run_probe(probe_root: Path) -> subprocess.CompletedProcess[str]:
    environment = os.environ.copy()
    environment["ENGRAM_CONFORMANCE_ROOT"] = str(probe_root)
    return subprocess.run(
        [sys.executable, str(ROOT / "tests/toolchain_conformance.py")],
        check=False,
        capture_output=True,
        text=True,
        env=environment,
    )


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="engram-toolchain-conformance-") as temporary:
        probe_root = Path(temporary)
        for relative in FILES:
            destination = probe_root / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / relative, destination)

        baseline = run_probe(probe_root)
        if baseline.returncode != 0:
            raise AssertionError(f"valid fixture failed: {baseline.stderr}")

        (probe_root / ".node-version").write_text("0.0.0\n")
        drift = run_probe(probe_root)
        if drift.returncode == 0 or ".node-version" not in drift.stderr:
            raise AssertionError("duplicated Node pin mismatch was not rejected")

        shutil.copy2(ROOT / ".node-version", probe_root / ".node-version")
        versions_lock = probe_root / "versions.lock"
        versions_lock.write_text(
            versions_lock.read_text().replace('release = "20260728"', 'release = "20990101"', 1)
        )
        release_drift = run_probe(probe_root)
        if release_drift.returncode == 0 or "mise.lock Python artifact" not in release_drift.stderr:
            raise AssertionError("unreviewed Python artifact release was not rejected")

        shutil.copy2(ROOT / "versions.lock", versions_lock)
        mise_lock = probe_root / "mise.lock"
        mise_lock.write_text(mise_lock.read_text().replace("/20260728/", "/20990101/", 1))
        url_drift = run_probe(probe_root)
        if url_drift.returncode == 0 or "Python artifact" not in url_drift.stderr:
            raise AssertionError("Python artifact URL drift was not rejected")

        shutil.copy2(ROOT / "mise.lock", mise_lock)
        mise_lock.write_text(
            mise_lock.read_text().replace(
                "e125d3e75034fe75d49ae8577b53758b0bb7d7817fadde2c020ad2cf7afe64c4",
                "0" * 64,
                1,
            )
        )
        checksum_drift = run_probe(probe_root)
        if checksum_drift.returncode == 0 or "checksum" not in checksum_drift.stderr:
            raise AssertionError("Python artifact checksum drift was not rejected")

        shutil.copy2(ROOT / "mise.lock", mise_lock)
        mise_lock.write_text(
            mise_lock.read_text().replace(
                'provenance = "github-attestations"', 'provenance = "none"', 1
            )
        )
        provenance_drift = run_probe(probe_root)
        if provenance_drift.returncode == 0 or "Python artifact" not in provenance_drift.stderr:
            raise AssertionError("Python artifact provenance downgrade was not rejected")

        shutil.copy2(ROOT / "mise.lock", mise_lock)
        lock_script = probe_root / "scripts/check-lockfiles.sh"
        lock_script.write_text(
            lock_script.read_text().replace(
                "(rust node uv protoc buf cmake just shellcheck)",
                "(rust python node uv protoc buf cmake just shellcheck)",
                1,
            )
        )
        regeneration_drift = run_probe(probe_root)
        if (
            regeneration_drift.returncode == 0
            or "regeneration tool set" not in regeneration_drift.stderr
        ):
            raise AssertionError("rolling Python lock regeneration was not rejected")

        shutil.copy2(ROOT / "scripts/check-lockfiles.sh", lock_script)
        lock_script.write_text(
            lock_script.read_text().replace(
                "cargo metadata --locked --format-version 1",
                "cargo generate-lockfile --locked",
                1,
            )
        )
        registry_freshness = run_probe(probe_root)
        if (
            registry_freshness.returncode == 0
            or "registry freshness" not in registry_freshness.stderr
        ):
            raise AssertionError("time-dependent root lock regeneration was not rejected")

        shutil.copy2(ROOT / "scripts/check-lockfiles.sh", lock_script)
        fuzz_lock_script = probe_root / "scripts/hub-fuzz.sh"
        fuzz_lock_script.write_text(
            fuzz_lock_script.read_text().replace(
                "cargo metadata --locked", "cargo generate-lockfile --locked", 1
            )
        )
        fuzz_registry_freshness = run_probe(probe_root)
        if (
            fuzz_registry_freshness.returncode == 0
            or "registry freshness" not in fuzz_registry_freshness.stderr
        ):
            raise AssertionError("time-dependent fuzz lock regeneration was not rejected")

        shutil.copy2(ROOT / "scripts/hub-fuzz.sh", fuzz_lock_script)
        fuzz_lock_script.write_text(
            fuzz_lock_script.read_text().replace(
                '  after="$(git hash-object --no-filters -- "$lockfile")"\n', "", 1
            )
        )
        fuzz_lock_byte_guard = run_probe(probe_root)
        if (
            fuzz_lock_byte_guard.returncode == 0
            or "preserve its lockfile bytes" not in fuzz_lock_byte_guard.stderr
        ):
            raise AssertionError("missing Hub fuzz lockfile byte guard was not rejected")

        shutil.copy2(ROOT / "scripts/hub-fuzz.sh", fuzz_lock_script)
        shutil.copy2(ROOT / "mise.lock", mise_lock)
        shutil.copy2(ROOT / "versions.lock", versions_lock)

        original_versions = versions_lock.read_text(encoding="utf-8")
        versions_lock.write_text(
            original_versions.replace(
                '[security.trivy]\nversion = "0.70.0"',
                '[security.trivy]\nversion = "0.69.5"',
                1,
            ),
            encoding="utf-8",
        )
        affected = run_probe(probe_root)
        if affected.returncode == 0 or "explicitly affected" not in affected.stderr:
            raise AssertionError("affected Trivy release was not rejected")

        versions_lock.write_text(
            original_versions.replace('member = "trivy"', 'member = "../trivy"', 1),
            encoding="utf-8",
        )
        traversal = run_probe(probe_root)
        if traversal.returncode == 0 or "archive member is unsafe" not in traversal.stderr:
            raise AssertionError("security-tool archive traversal was not rejected")

    print("Toolchain conformance negative fixtures passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
