#!/usr/bin/env python3
"""Validate Engram's duplicated version pins and installed toolchain."""

from __future__ import annotations

import argparse
import base64
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib


ROOT = Path(os.environ.get("ENGRAM_CONFORMANCE_ROOT", Path(__file__).resolve().parents[1]))


def load_toml(path: str) -> dict:
    with (ROOT / path).open("rb") as handle:
        return tomllib.load(handle)


def command_version(command: list[str], pattern: str) -> str:
    completed = subprocess.run(command, check=False, capture_output=True, text=True)
    output = f"{completed.stdout}\n{completed.stderr}"
    if completed.returncode != 0:
        raise RuntimeError(f"{' '.join(command)} failed: {output.strip()}")
    match = re.search(pattern, output)
    if not match:
        raise RuntimeError(f"could not parse {' '.join(command)} output: {output.strip()}")
    return match.group(1)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--installed", action="store_true")
    args = parser.parse_args()

    failures: list[str] = []
    versions = load_toml("versions.lock")
    expected = versions["tools"]
    mise = load_toml("mise.toml")
    mise_lock = load_toml("mise.lock")
    rust = load_toml("rust-toolchain.toml")
    pyproject = load_toml("pyproject.toml")
    package = json.loads((ROOT / "package.json").read_text())

    def equal(label: str, actual: str, wanted: str) -> None:
        if actual != wanted:
            failures.append(f"{label}: expected {wanted!r}, got {actual!r}")

    equal(".python-version", (ROOT / ".python-version").read_text().strip(), expected["python"])
    equal(".node-version", (ROOT / ".node-version").read_text().strip(), expected["node"])
    equal("rust-toolchain", rust["toolchain"]["channel"], expected["rust"])
    if set(rust["toolchain"]["components"]) != {"clippy", "rustfmt"}:
        failures.append("rust-toolchain must install clippy and rustfmt")
    equal("python range", pyproject["project"]["requires-python"], ">=3.12,<3.13")
    equal("node engine", package["engines"]["node"], f">={expected['node']} <25")

    integrity = versions["package_integrity"]["pnpm"]
    algorithm, encoded = integrity.split("-", 1)
    corepack_integrity = f"{algorithm}.{base64.b64decode(encoded).hex()}"
    equal(
        "packageManager",
        package["packageManager"],
        f"pnpm@{expected['pnpm']}+{corepack_integrity}",
    )

    mise_expected = {
        "rust": "rust",
        "python": "python",
        "node": "node",
        "uv": "uv",
        "protoc": "protoc",
        "buf": "buf",
        "cmake": "cmake",
        "just": "just",
        "shellcheck": "shellcheck",
    }
    if mise["settings"].get("locked") is not True:
        failures.append("mise strict lock mode is not enabled")
    for mise_name, version_name in mise_expected.items():
        equal(f"mise {mise_name}", mise["tools"][mise_name], expected[version_name])

    locked_tools = mise_lock["tools"]
    if set(locked_tools) != set(mise_expected):
        failures.append("mise.lock tool set differs from mise.toml")
    platform_keys = {
        "platforms.linux-arm64",
        "platforms.linux-x64",
        "platforms.macos-arm64",
        "platforms.macos-x64",
    }
    for name, version_name in mise_expected.items():
        entries = locked_tools.get(name, [])
        if len(entries) != 1:
            failures.append(f"mise.lock must have one entry for {name}")
            continue
        equal(f"mise.lock {name}", entries[0]["version"], expected[version_name])
        if name != "rust":
            actual_platforms = {key for key in entries[0] if key.startswith("platforms.")}
            if actual_platforms != platform_keys:
                failures.append(f"mise.lock platform coverage is incomplete for {name}")

    python_artifact = versions.get("tool_artifacts", {}).get("python", {})
    python_source = str(python_artifact.get("source", ""))
    python_release = str(python_artifact.get("release", ""))
    python_flavor = str(python_artifact.get("flavor", ""))
    python_provenance = str(python_artifact.get("provenance", ""))
    equal(
        "Python artifact source",
        python_source,
        "https://github.com/astral-sh/python-build-standalone",
    )
    if not re.fullmatch(r"[0-9]{8}", python_release):
        failures.append("Python artifact release must be a reviewed YYYYMMDD pin")
    equal("Python artifact flavor", python_flavor, "install_only_stripped")
    equal("Python artifact provenance", python_provenance, "github-attestations")

    python_platform_targets = {
        "platforms.linux-arm64": ("linux_arm64", "aarch64-unknown-linux-gnu"),
        "platforms.linux-x64": ("linux_x64", "x86_64-unknown-linux-gnu"),
        "platforms.macos-arm64": ("macos_arm64", "aarch64-apple-darwin"),
        "platforms.macos-x64": ("macos_x64", "x86_64-apple-darwin"),
    }
    python_assets = python_artifact.get("assets", {})
    if set(python_assets) != {entry[0] for entry in python_platform_targets.values()}:
        failures.append("Python artifact four-platform asset set is incomplete")
    python_entries = locked_tools.get("python", [])
    if len(python_entries) == 1:
        for platform, (asset_name, expected_target) in python_platform_targets.items():
            artifact = python_entries[0].get(platform, {})
            authority = python_assets.get(asset_name, {})
            target = str(authority.get("target", ""))
            equal(f"Python artifact {asset_name} target", target, expected_target)
            authority_sha256 = str(authority.get("sha256", ""))
            if not re.fullmatch(r"[0-9a-f]{64}", authority_sha256):
                failures.append(f"Python artifact {asset_name} SHA-256 is invalid")
            expected_url = (
                f"{python_source}/releases/download/{python_release}/"
                f"cpython-{expected['python']}+{python_release}-{target}-"
                f"{python_flavor}.tar.gz"
            )
            equal(
                f"mise.lock Python artifact {platform} URL",
                str(artifact.get("url", "")),
                expected_url,
            )
            equal(
                f"mise.lock Python artifact {platform} checksum",
                str(artifact.get("checksum", "")),
                f"sha256:{authority_sha256}",
            )
            equal(
                f"mise.lock Python artifact {platform} provenance",
                str(artifact.get("provenance", "")),
                python_provenance,
            )

    for lockfile in ("Cargo.lock", "uv.lock", "pnpm-lock.yaml", "mise.lock"):
        path = ROOT / lockfile
        if not path.is_file() or path.stat().st_size == 0:
            failures.append(f"missing or empty lockfile: {lockfile}")

    dockerfile = (ROOT / ".devcontainer/Dockerfile").read_text()
    development_reference = versions["containers"]["mise_bootstrap"]["reference"]
    if development_reference not in dockerfile:
        failures.append("devcontainer base does not match versions.lock")

    script = (ROOT / "scripts/mise.sh").read_text()
    bootstrap_script = (ROOT / "scripts/bootstrap.sh").read_text()
    bootstrap = versions["bootstrap"]["mise"]
    equal("mise bootstrap version", bootstrap["version"], expected["mise"])
    for platform, entry in bootstrap["assets"].items():
        script_platform = platform.replace("_", "-")
        if entry["sha256"] not in script or script_platform not in script:
            failures.append(f"mise bootstrap pin missing from script: {platform}")
    mise_image = versions["containers"]["mise_bootstrap"]["reference"]
    if mise_image not in script:
        failures.append("Docker-only mise bootstrap image does not match versions.lock")
    for local_home in ("RUSTUP_HOME", "CARGO_HOME", "COREPACK_HOME"):
        if local_home not in script:
            failures.append(f"repository-local {local_home} is not configured")

    lock_script = (ROOT / "scripts/check-lockfiles.sh").read_text()
    if "cargo metadata --locked --format-version 1" not in lock_script:
        failures.append("root Cargo lock validation must use locked metadata")
    if "cargo generate-lockfile --locked" in lock_script:
        failures.append("root Cargo lock validation must not depend on registry freshness")

    fuzz_lock_script = (ROOT / "scripts/hub-fuzz.sh").read_text()
    if "cargo metadata --locked" not in fuzz_lock_script:
        failures.append("Hub fuzz Cargo lock validation must use locked metadata")
    if "cargo generate-lockfile --locked" in fuzz_lock_script:
        failures.append("Hub fuzz Cargo lock validation must not depend on registry freshness")
    if "services/hub/fuzz/Cargo.lock" not in fuzz_lock_script:
        failures.append("Hub fuzz Cargo lock validation must bind its separate lockfile")
    if fuzz_lock_script.count('git hash-object --no-filters -- "$lockfile"') < 2:
        failures.append("Hub fuzz Cargo lock validation must preserve its lockfile bytes")

    regenerated_match = re.search(
        r"^mise_regenerated_tools=\(([^)]*)\)$", lock_script, re.MULTILINE
    )
    expected_regenerated_tools = set(mise_expected) - {"python"}
    regenerated_tools = regenerated_match.group(1).split() if regenerated_match is not None else []
    if (
        len(regenerated_tools) != len(expected_regenerated_tools)
        or set(regenerated_tools) != expected_regenerated_tools
    ):
        failures.append("mise lock regeneration tool set must contain every tool except Python")
    if 'lock "${mise_regenerated_tools[@]}"' not in lock_script:
        failures.append("mise lock regeneration must use its reviewed tool set")

    for corepack_step in ("corepack enable pnpm", "corepack install"):
        if corepack_step not in bootstrap_script:
            failures.append(f"bootstrap omits exact pnpm setup: {corepack_step}")

    ci_language_script = (ROOT / "scripts/ci_language_tests.sh").read_text()
    if versions.get("ci", {}).get("coverage", {}).get("rust_component") != ("llvm-tools-preview"):
        failures.append("Rust coverage component is not pinned to llvm-tools-preview")
    if "rust_component" not in ci_language_script or "rustup component add" not in (
        ci_language_script
    ):
        failures.append("Rust coverage gate does not install its locked llvm-tools component")

    osv = versions.get("security", {}).get("osv_scanner", {})
    osv_assets = osv.get("assets", {})
    expected_osv_assets = {
        "darwin_amd64",
        "darwin_arm64",
        "linux_amd64",
        "linux_arm64",
    }
    if osv.get("version") != "2.3.8" or set(osv_assets) != expected_osv_assets:
        failures.append("OSV scanner version or four-platform asset set is incomplete")
    for platform, asset in osv_assets.items():
        if not re.fullmatch(r"[0-9a-f]{64}", str(asset.get("sha256", ""))):
            failures.append(f"OSV scanner SHA-256 is invalid for {platform}")
        if not isinstance(asset.get("bytes"), int) or asset["bytes"] <= 1_000_000:
            failures.append(f"OSV scanner byte size is invalid for {platform}")
        if not str(asset.get("name", "")).startswith("osv-scanner_"):
            failures.append(f"OSV scanner asset name is invalid for {platform}")

    security = versions.get("security", {})
    security_tool_contracts = {
        "cargo_deny": {
            "version": "0.20.2",
            "asset_prefix": "cargo-deny-",
            "affected": set(),
        },
        "trivy": {
            "version": "0.70.0",
            "asset_prefix": "trivy_",
            "affected": {"0.69.4", "0.69.5", "0.69.6"},
        },
    }
    for tool_name, contract in security_tool_contracts.items():
        tool = security.get(tool_name, {})
        version = str(tool.get("version", "")) if isinstance(tool, dict) else ""
        if version != contract["version"]:
            failures.append(
                f"locked {tool_name} version must be {contract['version']}, got {version or 'missing'}"
            )
        if version in contract["affected"]:
            failures.append(f"locked {tool_name} version is explicitly affected: {version}")
        if not str(tool.get("source", "")).startswith("https://github.com/"):
            failures.append(f"locked {tool_name} source must be an HTTPS GitHub release")
        if not str(tool.get("license", "")).strip():
            failures.append(f"locked {tool_name} license is absent")
        assets = tool.get("assets", {}) if isinstance(tool, dict) else {}
        if set(assets) != expected_osv_assets:
            failures.append(f"{tool_name} four-platform asset set is incomplete")
            continue
        for platform, asset in assets.items():
            name = str(asset.get("name", ""))
            member = str(asset.get("member", ""))
            if not name.startswith(str(contract["asset_prefix"])) or "/" in name or ".." in name:
                failures.append(f"{tool_name} asset name is invalid for {platform}")
            if not re.fullmatch(r"[0-9a-f]{64}", str(asset.get("sha256", ""))):
                failures.append(f"{tool_name} SHA-256 is invalid for {platform}")
            if not isinstance(asset.get("bytes"), int) or asset["bytes"] <= 1_000_000:
                failures.append(f"{tool_name} byte size is invalid for {platform}")
            if not member or member.startswith("/") or "../" in member:
                failures.append(f"{tool_name} archive member is unsafe for {platform}")
    if security.get("trivy", {}).get("release_immutable") is not True:
        failures.append("Trivy lock must attest the immutable fixed release boundary")

    buf_config = (ROOT / "buf.yaml").read_text()
    buf_generation = (ROOT / "buf.gen.yaml").read_text()
    if "version: v2" not in buf_config or "path: proto" not in buf_config:
        failures.append("buf.yaml does not declare the v2 proto module")
    if (
        "version: v2" not in buf_generation
        or "clean: true" not in buf_generation
        or "revision:" not in buf_generation
        or "plugins: []" in buf_generation
    ):
        failures.append("buf.gen.yaml must use pinned, revision-locked generators")

    if args.installed:
        commands = {
            "rust": (["rustc", "--version"], r"rustc ([0-9.]+)"),
            "python": (["python3", "--version"], r"Python ([0-9.]+)"),
            "node": (["node", "--version"], r"v([0-9.]+)"),
            "pnpm": (["pnpm", "--version"], r"([0-9.]+)"),
            "uv": (["uv", "--version"], r"uv ([0-9.]+)"),
            "protoc": (["protoc", "--version"], r"libprotoc ([0-9.]+)"),
            "buf": (["buf", "--version"], r"([0-9.]+)"),
            "cmake": (["cmake", "--version"], r"cmake version ([0-9.]+)"),
            "just": (["just", "--version"], r"just ([0-9.]+)"),
            "shellcheck": (["shellcheck", "--version"], r"version: ([0-9.]+)"),
        }
        for name, (command, pattern) in commands.items():
            try:
                equal(f"installed {name}", command_version(command, pattern), expected[name])
            except (OSError, RuntimeError) as error:
                failures.append(str(error))

            managed_root = os.environ.get("ENGRAM_MISE_ROOT")
            executable = shutil.which(command[0])
            if not managed_root:
                failures.append("ENGRAM_MISE_ROOT is not set by scripts/mise.sh")
            elif executable:
                try:
                    Path(executable).resolve().relative_to(Path(managed_root).resolve())
                except ValueError:
                    failures.append(f"installed {name} resolved outside ENGRAM_MISE_ROOT")

        for command in (
            ["cargo", "--version"],
            ["rustfmt", "--version"],
            ["cargo", "clippy", "--version"],
        ):
            completed = subprocess.run(command, check=False, capture_output=True, text=True)
            if completed.returncode != 0:
                failures.append(f"required Rust component failed: {' '.join(command)}")

        mise_bin = os.environ.get("ENGRAM_MISE_BIN")
        if not mise_bin:
            failures.append("ENGRAM_MISE_BIN is not set by scripts/mise.sh")
        else:
            try:
                equal(
                    "installed mise",
                    command_version([mise_bin, "--version"], r"^([0-9.]+)"),
                    expected["mise"],
                )
            except (OSError, RuntimeError) as error:
                failures.append(str(error))

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        return 1

    mode = "installed and manifest" if args.installed else "manifest"
    print(f"Toolchain {mode} conformance passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
