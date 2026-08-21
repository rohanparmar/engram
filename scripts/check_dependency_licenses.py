#!/usr/bin/env python3
"""Inventory resolved CI dependencies and enforce the repository license policy."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import importlib.metadata
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
CARGO_MANIFESTS = (Path("Cargo.toml"), Path("services/hub/fuzz/Cargo.toml"))
OPERATORS = {"AND", "OR", "WITH"}
IDENTIFIER = re.compile(r"[A-Za-z0-9][A-Za-z0-9.+-]*")
CLASSIFIER_LICENSES = {
    "Apache Software License": "Apache-2.0",
    "BSD License": "BSD-3-Clause",
    "MIT License": "MIT",
    "Mozilla Public License 2.0 (MPL 2.0)": "MPL-2.0",
    "Python Software Foundation License": "PSF-2.0",
}
LEGACY_LICENSES = {
    "3-Clause BSD License": "BSD-3-Clause",
    "Apache 2.0": "Apache-2.0",
    "Apache Software License": "Apache-2.0",
}


class LicensePolicyError(RuntimeError):
    """Dependency metadata cannot satisfy the fail-closed intake policy."""


class SpdxExpressionError(ValueError):
    """A purported SPDX expression is lexically or grammatically invalid."""


@dataclass(frozen=True)
class SpdxLicense:
    identifier: str
    exception: str | None = None


@dataclass(frozen=True)
class SpdxAnd:
    left: "SpdxNode"
    right: "SpdxNode"


@dataclass(frozen=True)
class SpdxOr:
    left: "SpdxNode"
    right: "SpdxNode"


SpdxNode = SpdxLicense | SpdxAnd | SpdxOr


def spdx_tokens(expression: str) -> list[str]:
    tokens: list[str] = []
    position = 0
    while position < len(expression):
        if expression[position].isspace():
            position += 1
            continue
        if expression[position] in "()":
            tokens.append(expression[position])
            position += 1
            continue
        match = IDENTIFIER.match(expression, position)
        if match is None:
            raise SpdxExpressionError(
                f"unexpected character {expression[position]!r} at offset {position}"
            )
        tokens.append(match.group(0))
        position = match.end()
    if not tokens:
        raise SpdxExpressionError("expression is empty")
    return tokens


class SpdxParser:
    def __init__(self, tokens: list[str]) -> None:
        self.tokens = tokens
        self.position = 0

    def peek(self) -> str | None:
        return self.tokens[self.position] if self.position < len(self.tokens) else None

    def take(self) -> str:
        token = self.peek()
        if token is None:
            raise SpdxExpressionError("unexpected end of expression")
        self.position += 1
        return token

    def parse(self) -> SpdxNode:
        expression = self.parse_or()
        if self.peek() is not None:
            raise SpdxExpressionError(f"unexpected token {self.peek()!r}")
        return expression

    def parse_or(self) -> SpdxNode:
        expression = self.parse_and()
        while self.peek() == "OR":
            self.take()
            expression = SpdxOr(expression, self.parse_and())
        return expression

    def parse_and(self) -> SpdxNode:
        expression = self.parse_primary()
        while self.peek() == "AND":
            self.take()
            expression = SpdxAnd(expression, self.parse_primary())
        return expression

    def parse_primary(self) -> SpdxNode:
        if self.peek() == "(":
            self.take()
            expression = self.parse_or()
            if self.take() != ")":
                raise SpdxExpressionError("parenthesized expression is not closed")
            if self.peek() == "WITH":
                raise SpdxExpressionError("WITH may only qualify a simple license")
            return expression

        license_token = self.take()
        if license_token in OPERATORS or license_token == ")":
            raise SpdxExpressionError(f"expected license identifier, got {license_token!r}")
        exception: str | None = None
        if self.peek() == "WITH":
            self.take()
            exception = self.take()
            if exception in OPERATORS or exception in {"(", ")"}:
                raise SpdxExpressionError(f"expected SPDX exception identifier, got {exception!r}")
        return SpdxLicense(identifier=license_token, exception=exception)


def parse_spdx_expression(expression: str) -> SpdxNode:
    return SpdxParser(spdx_tokens(expression)).parse()


def evaluate_spdx_expression(
    expression: SpdxNode,
    *,
    allowed: set[str],
    allowed_exceptions: set[str],
    denied_prefixes: tuple[str, ...],
) -> tuple[bool, list[str]]:
    """Return whether at least one SPDX-compliant licensing path is selectable."""

    if isinstance(expression, SpdxLicense):
        failures: list[str] = []
        if expression.identifier.startswith(denied_prefixes):
            failures.append(f"denied license token {expression.identifier}")
        elif expression.identifier not in allowed:
            failures.append(f"unapproved or unknown license token {expression.identifier}")
        if expression.exception is not None and expression.exception not in allowed_exceptions:
            failures.append(f"unapproved SPDX exception {expression.exception}")
        return not failures, failures

    left_ok, left_failures = evaluate_spdx_expression(
        expression.left,
        allowed=allowed,
        allowed_exceptions=allowed_exceptions,
        denied_prefixes=denied_prefixes,
    )
    right_ok, right_failures = evaluate_spdx_expression(
        expression.right,
        allowed=allowed,
        allowed_exceptions=allowed_exceptions,
        denied_prefixes=denied_prefixes,
    )
    if isinstance(expression, SpdxOr):
        if left_ok or right_ok:
            return True, []
        return False, list(dict.fromkeys([*left_failures, *right_failures]))
    if left_ok and right_ok:
        return True, []
    return False, list(
        dict.fromkeys(
            [
                *(left_failures if not left_ok else []),
                *(right_failures if not right_ok else []),
            ]
        )
    )


def run_json(command: list[str], root: Path) -> object:
    completed = subprocess.run(
        command,
        cwd=root,
        check=False,
        capture_output=True,
        text=True,
    )
    if completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise LicensePolicyError(f"{' '.join(command)} failed: {diagnostic}")
    try:
        return json.loads(completed.stdout)
    except json.JSONDecodeError as error:
        raise LicensePolicyError(f"{' '.join(command)} returned invalid JSON: {error}") from error


def cargo_inventory(root: Path) -> list[dict[str, str]]:
    inventory: list[dict[str, str]] = []
    for manifest in CARGO_MANIFESTS:
        metadata = run_json(
            [
                "cargo",
                "metadata",
                "--locked",
                "--format-version",
                "1",
                "--manifest-path",
                str(manifest),
            ],
            root,
        )
        if not isinstance(metadata, dict) or not isinstance(metadata.get("packages"), list):
            raise LicensePolicyError(f"cargo metadata for {manifest} is malformed")
        for package in metadata["packages"]:
            license_expression = str(package.get("license") or "")
            if re.fullmatch(
                r"[A-Za-z0-9.+-]+(?:\s*/\s*[A-Za-z0-9.+-]+)+",
                license_expression,
            ):
                # Cargo historically accepted slash-separated alternatives before
                # SPDX 2.0 expressions became the manifest convention.
                license_expression = re.sub(r"\s*/\s*", " OR ", license_expression)
            inventory.append(
                {
                    "ecosystem": "cargo",
                    "name": str(package.get("name", "")),
                    "version": str(package.get("version", "")),
                    "license": license_expression,
                }
            )
    unique = {
        (entry["ecosystem"], entry["name"], entry["version"], entry["license"]): entry
        for entry in inventory
    }
    return sorted(
        unique.values(),
        key=lambda item: (
            item["ecosystem"],
            item["name"].lower(),
            item["version"],
            item["license"],
        ),
    )


def python_license(distribution: importlib.metadata.Distribution) -> str:
    metadata = distribution.metadata
    expression = metadata.get("License-Expression")
    if expression:
        return expression.strip()
    legacy = (metadata.get("License") or "").strip()
    resolved: list[str] = []
    for classifier in metadata.get_all("Classifier") or []:
        prefix = "License :: OSI Approved :: "
        if classifier.startswith(prefix):
            name = classifier.removeprefix(prefix)
            if name in CLASSIFIER_LICENSES:
                resolved.append(CLASSIFIER_LICENSES[name])
    if legacy in LEGACY_LICENSES:
        return LEGACY_LICENSES[legacy]
    if resolved:
        return " OR ".join(sorted(set(resolved)))
    if legacy and legacy.upper() != "UNKNOWN" and "\n" not in legacy and len(legacy) < 100:
        return legacy
    return " OR ".join(sorted(set(resolved)))


def python_inventory() -> list[dict[str, str]]:
    inventory: list[dict[str, str]] = []
    for distribution in importlib.metadata.distributions():
        name = distribution.metadata.get("Name") or ""
        if not name:
            continue
        inventory.append(
            {
                "ecosystem": "python",
                "name": name,
                "version": distribution.version,
                "license": python_license(distribution),
            }
        )
    return inventory


def package_license(package: dict) -> str:
    value = package.get("license", "")
    if isinstance(value, str):
        return value.strip()
    if isinstance(value, dict) and isinstance(value.get("type"), str):
        return value["type"].strip()
    if isinstance(value, list):
        expressions = [
            item.get("type", "") if isinstance(item, dict) else str(item) for item in value
        ]
        return " OR ".join(expression for expression in expressions if expression)
    return ""


def node_inventory(root: Path) -> list[dict[str, str]]:
    package_paths = {
        root / "package.json",
        root / "tests/conformance/typescript/package.json",
    }
    pnpm_root = root / "node_modules/.pnpm"
    if not pnpm_root.is_dir():
        raise LicensePolicyError("node_modules/.pnpm is absent; run frozen pnpm install first")
    for path in pnpm_root.rglob("package.json"):
        if "node_modules" in path.relative_to(pnpm_root).parts:
            package_paths.add(path)

    inventory: list[dict[str, str]] = []
    for path in sorted(package_paths):
        try:
            package = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, UnicodeError, json.JSONDecodeError) as error:
            raise LicensePolicyError(
                f"cannot read Node package metadata {path}: {error}"
            ) from error
        if not isinstance(package, dict) or not package.get("name"):
            continue
        inventory.append(
            {
                "ecosystem": "npm",
                "name": str(package["name"]),
                "version": str(package.get("version", "workspace")),
                "license": package_license(package),
            }
        )
    return inventory


def cpp_inventory(root: Path) -> list[dict[str, str]]:
    lock = json.loads(
        (root / "tests/conformance/cpp/dependencies.lock.json").read_text(encoding="utf-8")
    )
    archives = lock.get("archives") if isinstance(lock, dict) else None
    if not isinstance(archives, list):
        raise LicensePolicyError("C++ dependency lock has no archive inventory")
    return [
        {
            "ecosystem": "cpp-source",
            "name": str(entry.get("name", "")),
            "version": str(entry.get("version", "")),
            "license": str(entry.get("license", "")),
        }
        for entry in archives
    ]


def generator_inventory(root: Path) -> list[dict[str, str]]:
    with (root / "versions.lock").open("rb") as handle:
        versions = tomllib.load(handle)
    generators = versions.get("proto_generators")
    if not isinstance(generators, dict):
        raise LicensePolicyError("versions.lock has no Protobuf generator inventory")
    return [
        {
            "ecosystem": "buf-generator",
            "name": name,
            "version": str(entry.get("version", "")),
            "license": str(entry.get("license", "")),
        }
        for name, entry in generators.items()
        if isinstance(entry, dict)
    ]


def security_tool_inventory(root: Path) -> list[dict[str, str]]:
    with (root / "versions.lock").open("rb") as handle:
        versions = tomllib.load(handle)
    security = versions.get("security")
    required = {"osv_scanner", "cargo_deny", "trivy"}
    if not isinstance(security, dict) or not required.issubset(security):
        raise LicensePolicyError(
            "versions.lock has no complete OSV-Scanner/cargo-deny/Trivy inventory"
        )
    inventory: list[dict[str, str]] = []
    for name in sorted(required):
        entry = security[name]
        if not isinstance(entry, dict):
            raise LicensePolicyError(f"versions.lock security tool {name} is malformed")
        inventory.append(
            {
                "ecosystem": "security-tool",
                "name": name.replace("_", "-"),
                "version": str(entry.get("version", "")),
                "license": str(entry.get("license", "")),
            }
        )
    return inventory


def resolved_inventory(root: Path) -> list[dict[str, str]]:
    inventory = [
        *cargo_inventory(root),
        *python_inventory(),
        *node_inventory(root),
        *cpp_inventory(root),
        *generator_inventory(root),
        *security_tool_inventory(root),
    ]
    unique = {
        (entry["ecosystem"], entry["name"], entry["version"], entry["license"]): entry
        for entry in inventory
    }
    return sorted(
        unique.values(), key=lambda item: (item["ecosystem"], item["name"].lower(), item["version"])
    )


def policy_failures(inventory: list[dict[str, str]], policy: dict) -> list[str]:
    allowed = set(policy.get("allowed_spdx_identifiers", []))
    exceptions = set(policy.get("allowed_spdx_exceptions", []))
    denied_prefixes = tuple(policy.get("denied_spdx_prefixes", []))
    failures: list[str] = []
    for entry in inventory:
        label = (
            f"{entry.get('ecosystem', '?')}:{entry.get('name', '?')}@{entry.get('version', '?')}"
        )
        expression = str(entry.get("license", "")).strip()
        if not expression:
            failures.append(f"{label}: missing license expression")
            continue
        try:
            parsed_expression = parse_spdx_expression(expression)
        except SpdxExpressionError as error:
            failures.append(f"{label}: invalid SPDX expression {expression!r}: {error}")
            continue
        selectable, expression_failures = evaluate_spdx_expression(
            parsed_expression,
            allowed=allowed,
            allowed_exceptions=exceptions,
            denied_prefixes=denied_prefixes,
        )
        if not selectable:
            failures.extend(f"{label}: {failure}" for failure in expression_failures)
    return failures


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--policy", type=Path, default=Path("config/license-policy.json"))
    parser.add_argument("--inventory-file", type=Path)
    parser.add_argument("--output", type=Path)
    arguments = parser.parse_args()
    root = arguments.root.resolve()
    policy_path = arguments.policy if arguments.policy.is_absolute() else root / arguments.policy
    try:
        policy = json.loads(policy_path.read_text(encoding="utf-8"))
        if arguments.inventory_file:
            inventory_path = (
                arguments.inventory_file
                if arguments.inventory_file.is_absolute()
                else root / arguments.inventory_file
            )
            inventory = json.loads(inventory_path.read_text(encoding="utf-8"))
        else:
            inventory = resolved_inventory(root)
        if not isinstance(inventory, list) or not all(isinstance(item, dict) for item in inventory):
            raise LicensePolicyError("dependency inventory must be an array of objects")
        if not inventory:
            raise LicensePolicyError("dependency inventory is empty")
        failures = policy_failures(inventory, policy)
    except (
        OSError,
        UnicodeError,
        json.JSONDecodeError,
        subprocess.SubprocessError,
        LicensePolicyError,
    ) as error:
        print(f"Dependency license scan failed closed: {error}", file=sys.stderr)
        return 1

    report = {
        "schema_version": 1,
        "dependency_count": len(inventory),
        "failures": failures,
        "inventory": inventory,
        "scope_limit": (
            "Executable dependency and locked-tool intake policy; not a legal opinion. "
            "Container contents are inventoried separately by the CycloneDX image SBOM."
        ),
    }
    if arguments.output:
        output = arguments.output if arguments.output.is_absolute() else root / arguments.output
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    if failures:
        print("\n".join(f"FAIL: {failure}" for failure in failures), file=sys.stderr)
        return 1
    print(f"Dependency license policy passed for {len(inventory)} resolved packages.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
