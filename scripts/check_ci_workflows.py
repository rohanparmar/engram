#!/usr/bin/env python3
"""Validate the repository-owned GitHub Actions and required-check contract."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parents[1]
FULL_SHA = re.compile(r"^[0-9a-f]{40}$")
JOB_ID = re.compile(r"^  ([A-Za-z][A-Za-z0-9_-]*):\s*$")
JOB_NAME = re.compile(r"^    name:\s*(.+?)\s*$")

EXPECTED_ACTIONS = {
    "actions/cache": {
        "version": "v6.1.0",
        "sha": "55cc8345863c7cc4c66a329aec7e433d2d1c52a9",
    },
    "actions/checkout": {
        "version": "v7.0.1",
        "sha": "3d3c42e5aac5ba805825da76410c181273ba90b1",
    },
    "actions/upload-artifact": {
        "version": "v7.0.1",
        "sha": "043fb46d1a93c77aae656e7c1c64a875d1fc6a0a",
    },
}


PRESERVED_COMMANDS = {
    ".github/workflows/toolchain-locks.yml": (
        "run: ./scripts/bootstrap.sh",
        "./scripts/mise.sh exec -- just lint",
        "./scripts/mise.sh exec -- just test",
        'ENGRAM_VERIFY_REMOTE_DIGESTS: "1"',
        "run: git diff --exit-code -- Cargo.lock uv.lock pnpm-lock.yaml mise.lock versions.lock",
    ),
    ".github/workflows/proto.yml": (
        "run: ./scripts/bootstrap.sh",
        "run: ./scripts/mise.sh exec -- just proto-check",
        'drift="$(git status --porcelain -- gen proto/compatibility/draft-baselines)"',
    ),
    ".github/workflows/database.yml": (
        "run: ./scripts/bootstrap.sh",
        './scripts/check-migration-history.sh "$ENGRAM_MIGRATION_BASE_REF"',
        "./scripts/mise.sh exec -- just db-verify",
        "run: ./scripts/mise.sh exec -- just db-test",
    ),
    ".github/workflows/conformance.yml": (
        "run: ./scripts/bootstrap.sh",
        "run: ./scripts/mise.sh exec -- just conformance-lint",
        "run: ./scripts/mise.sh exec -- just conformance",
        "tests/fixtures tests/conformance/cpp/dependencies.lock.json",
    ),
}

PRESERVED_JOB_IDS = {
    ".github/workflows/toolchain-locks.yml": "locked-toolchain",
    ".github/workflows/proto.yml": "protobuf-contracts",
    ".github/workflows/database.yml": "database-migrations",
    ".github/workflows/conformance.yml": "golden-event",
}

EXPECTED_REQUIRED_CHECKS = {
    "ci-quality-gate": (".github/workflows/ci.yml", "quality-gate", "M0-006"),
    "security-supply-chain": (
        ".github/workflows/security.yml",
        "security-gate",
        "M0-006",
    ),
    "locked-toolchain": (
        ".github/workflows/toolchain-locks.yml",
        "locked-toolchain",
        "M0-002",
    ),
    "protobuf-contracts": (
        ".github/workflows/proto.yml",
        "protobuf-contracts",
        "M0-004",
    ),
    "database-migrations": (
        ".github/workflows/database.yml",
        "database-migrations",
        "M0-007",
    ),
    "four-language-golden-event": (
        ".github/workflows/conformance.yml",
        "golden-event",
        "M0-005",
    ),
}

EXPECTED_CACHE_LOCKS = {
    "mise.lock",
    "versions.lock",
    "Cargo.lock",
    "uv.lock",
    "pnpm-lock.yaml",
    "tests/conformance/cpp/dependencies.lock.json",
}

EXPECTED_DEPENDABOT = [
    ("cargo", "/"),
    ("uv", "/"),
    ("npm", "/"),
    ("github-actions", "/"),
]

EXPECTED_LANGUAGE_MATRIX = {
    (language, architecture, runner)
    for architecture, runner in (
        ("x86_64", "ubuntu-24.04"),
        ("arm64", "ubuntu-24.04-arm"),
    )
    for language in ("rust", "python", "typescript", "cpp")
}

EXPECTED_MATRIX_SECTION = ["        include:"]
for architecture, runner in (
    ("x86_64", "ubuntu-24.04"),
    ("arm64", "ubuntu-24.04-arm"),
):
    for language in ("rust", "python", "typescript", "cpp"):
        EXPECTED_MATRIX_SECTION.extend(
            (
                f"          - language: {language}",
                f"            architecture: {architecture}",
                f"            runner: {runner}",
            )
        )

COMMON_BASE_CONTRACT = (
    "CANDIDATE_SHA: ${{ github.sha }}",
    "DEFAULT_BRANCH: ${{ github.event.repository.default_branch }}",
    "EVENT_NAME: ${{ github.event_name }}",
    "PR_BASE_SHA: ${{ github.event.pull_request.base.sha }}",
    "PUSH_BEFORE_SHA: ${{ github.event.before }}",
    'base="$(python3 scripts/resolve_ci_base.py',
    '--event-name "$EVENT_NAME"',
    '--candidate-sha "$CANDIDATE_SHA"',
    '--pull-request-base-sha "$PR_BASE_SHA"',
    '--push-before-sha "$PUSH_BEFORE_SHA"',
    '--default-branch "$DEFAULT_BRANCH")"',
)

BASE_JOB_CONTRACTS = {
    ".github/workflows/toolchain-locks.yml": (
        "locked-toolchain",
        (
            "ENGRAM_CI_BASE_REF",
            "DCO_BASE_REF",
            "ENGRAM_PROTO_BASE_REF",
            "ENGRAM_MIGRATION_BASE_REF",
        ),
    ),
    ".github/workflows/proto.yml": ("protobuf-contracts", ("ENGRAM_PROTO_BASE_REF",)),
    ".github/workflows/database.yml": (
        "database-migrations",
        ("ENGRAM_MIGRATION_BASE_REF",),
    ),
    ".github/workflows/ci.yml": (
        "contracts",
        (
            "ENGRAM_CI_BASE_REF",
            "DCO_BASE_REF",
            "ENGRAM_PROTO_BASE_REF",
            "ENGRAM_MIGRATION_BASE_REF",
        ),
    ),
    ".github/workflows/security.yml": ("policy", ("ENGRAM_CI_BASE_REF",)),
}

QUALITY_JOB_CONTRACTS = {
    ".github/workflows/ci.yml": {
        "contracts": (
            "run: ./scripts/mise.sh exec -- pnpm install --frozen-lockfile --ignore-scripts",
            "run: ./scripts/mise.sh exec -- just ci-format-check",
            "run: ./scripts/mise.sh exec -- just ci-contracts",
        ),
        "language-unit": (
            "fail-fast: false",
            'run: ./scripts/mise.sh exec -- ./scripts/ci_language_tests.sh "${{ matrix.language }}" "${{ matrix.architecture }}"',
            "id: verify-report",
            "python3 scripts/ci_report_manifest.py verify",
            '--language "${{ matrix.language }}"',
            '--architecture "${{ matrix.architecture }}"',
            "if: ${{ success() && steps.verify-report.outcome == 'success' }}",
            "uses: actions/upload-artifact@043fb46d1a93c77aae656e7c1c64a875d1fc6a0a",
            "path: .cache/ci/reports/${{ matrix.language }}-${{ matrix.architecture }}/",
        ),
        "quality-gate": (
            "if: ${{ always() }}",
            "      - contracts",
            "      - language-unit",
            "CONTRACTS_RESULT: ${{ needs.contracts.result }}",
            "LANGUAGE_RESULT: ${{ needs.language-unit.result }}",
            'test "$CONTRACTS_RESULT" = success',
            'test "$LANGUAGE_RESULT" = success',
        ),
    },
    ".github/workflows/security.yml": {
        "policy": ("run: ./scripts/mise.sh exec -- ./scripts/security.sh policy",),
        "dependency-vulnerabilities": (
            "run: ./scripts/mise.sh exec -- ./scripts/security.sh dependencies",
            "run: ./scripts/mise.sh exec -- ./scripts/security.sh dependency-fixture",
        ),
        "container-security": ("run: ./scripts/mise.sh exec -- ./scripts/security.sh container",),
        "security-gate": (
            "if: ${{ always() }}",
            "      - policy",
            "      - dependency-vulnerabilities",
            "      - container-security",
            "CONTAINER_RESULT: ${{ needs.container-security.result }}",
            "DEPENDENCY_RESULT: ${{ needs.dependency-vulnerabilities.result }}",
            "POLICY_RESULT: ${{ needs.policy.result }}",
            'test "$POLICY_RESULT" = success',
            'test "$DEPENDENCY_RESULT" = success',
            'test "$CONTAINER_RESULT" = success',
        ),
    },
}


def load_json(path: Path) -> dict:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read {path}: {error}") from error


def workflow_job_blocks(text: str) -> dict[str, str]:
    lines = text.splitlines()
    in_jobs = False
    jobs: dict[str, list[str]] = {}
    current = ""
    for line in lines:
        if line == "jobs:":
            in_jobs = True
            continue
        if in_jobs and line and not line.startswith(" "):
            break
        if not in_jobs:
            continue
        if match := JOB_ID.match(line):
            current = match.group(1)
            jobs[current] = []
        elif current:
            jobs[current].append(line)

    return {job_id: "\n".join(block) for job_id, block in jobs.items()}


def workflow_job_names(text: str) -> dict[str, str]:
    result: dict[str, str] = {}
    jobs = workflow_job_blocks(text)
    for job_id, block in jobs.items():
        names = [match.group(1) for line in block.splitlines() if (match := JOB_NAME.match(line))]
        if names:
            result[job_id] = names[0].strip("\"'")
    return result


def workflow_step_blocks(job_block: str) -> list[str]:
    lines = job_block.splitlines()
    in_steps = False
    blocks: list[list[str]] = []
    for line in lines:
        if line == "    steps:":
            in_steps = True
            continue
        if not in_steps:
            continue
        if re.match(r"^      - (?:name|uses):", line):
            blocks.append([line])
        elif blocks:
            blocks[-1].append(line)
    return ["\n".join(block) for block in blocks]


def indented_section(block: str, header: str, indent: int) -> list[str] | None:
    lines = block.splitlines()
    expected_header = " " * indent + header
    try:
        start = lines.index(expected_header)
    except ValueError:
        return None
    result: list[str] = []
    for line in lines[start + 1 :]:
        leading = len(line) - len(line.lstrip())
        if line.strip() and leading <= indent:
            break
        if line.strip():
            result.append(line)
    return result


def action_blocks(text: str) -> list[tuple[str, str]]:
    lines = text.splitlines()
    blocks: list[tuple[str, str]] = []
    for index, line in enumerate(lines):
        match = re.match(r"^(\s*)(?:-\s+)?uses:\s*([^\s#]+)(?:\s+#.*)?\s*$", line)
        if not match:
            continue
        is_inline_step = bool(re.match(r"^\s*-\s+uses:", line))
        step_indent = len(match.group(1)) if is_inline_step else max(0, len(match.group(1)) - 2)
        start = index
        if not is_inline_step:
            while start > 0:
                candidate = lines[start - 1]
                if candidate.strip() and len(candidate) - len(candidate.lstrip()) <= step_indent:
                    start -= 1
                    break
                start -= 1
        end = index + 1
        while end < len(lines):
            candidate = lines[end]
            if candidate.strip() and len(candidate) - len(candidate.lstrip()) <= step_indent:
                break
            end += 1
        blocks.append((match.group(2), "\n".join(lines[start:end])))
    return blocks


def cache_lock_inputs(key_values: list[str]) -> set[str] | None:
    if len(key_values) != 1:
        return None
    calls = re.findall(r"hashFiles\(([^)]*)\)", key_values[0])
    if len(calls) != 1:
        return None
    arguments = calls[0]
    locks = re.findall(r"(['\"])([^'\"]+)\1", arguments)
    residue = re.sub(r"(['\"])[^'\"]+\1", "", arguments)
    if residue.replace(",", "").strip():
        return None
    values = [value for _, value in locks]
    if len(values) != len(set(values)):
        return None
    return set(values)


def top_level_section(text: str, header: str) -> list[str] | None:
    lines = text.splitlines()
    try:
        start = lines.index(header)
    except ValueError:
        return None
    section: list[str] = []
    for line in lines[start + 1 :]:
        if line and not line.startswith(" "):
            break
        if line.strip():
            section.append(line)
    return section


def action_value(block: str, key: str) -> list[str]:
    lines = block.splitlines()
    for index, line in enumerate(lines):
        match = re.match(rf"^(\s+){re.escape(key)}:\s*(.*?)\s*$", line)
        if not match:
            continue
        value = match.group(2).strip("\"'")
        if value and value != "|":
            return [value]
        if value != "|":
            return []
        indent = len(match.group(1))
        values: list[str] = []
        for candidate in lines[index + 1 :]:
            if candidate.strip() and len(candidate) - len(candidate.lstrip()) <= indent:
                break
            if candidate.strip():
                values.append(candidate.strip().strip("\"'"))
        return values
    return []


def has_contract_line(block: str, fragment: str) -> bool:
    return bool(
        re.search(
            rf"^\s*{re.escape(fragment)}(?:\s*\\)?(?:\s+#.*)?\s*$",
            block,
            re.MULTILINE,
        )
    )


def validate_dependabot(root: Path) -> list[str]:
    path = root / ".github/dependabot.yml"
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        return [f".github/dependabot.yml: cannot read exact update contract: {error}"]
    errors: list[str] = []
    if not re.search(r"^version:\s*2\s*$", text, re.MULTILINE):
        errors.append(".github/dependabot.yml: version must be exactly 2")
    entries = [
        (ecosystem.strip("\"'"), directory.strip().strip("\"'"))
        for ecosystem, directory in re.findall(
            r"^  - package-ecosystem:\s*([^\s#]+)\s*\n"
            r"    directory:\s*([^\s#]+)\s*$",
            text,
            re.MULTILINE,
        )
    ]
    if entries != EXPECTED_DEPENDABOT:
        errors.append(
            ".github/dependabot.yml: exact ecosystem/directory contract changed; "
            f"expected={EXPECTED_DEPENDABOT!r}, actual={entries!r}"
        )
    return errors


def validate_workflow(path: Path, root: Path, action_locks: dict[str, dict]) -> list[str]:
    relative = path.relative_to(root).as_posix()
    text = path.read_text(encoding="utf-8")
    errors: list[str] = []

    forbidden = {
        "pull_request_target:": "pull_request_target is forbidden",
        "paths:": "required workflows may not use path filters",
        "paths-ignore:": "required workflows may not use path filters",
        "continue-on-error: true": "required gates may not continue on error",
        "persist-credentials: true": "checkout credentials are forbidden",
        "restore-keys:": "broad cache restore keys are forbidden",
        "run: true": "placeholder run commands are forbidden",
    }
    for needle, diagnostic in forbidden.items():
        if re.search(rf"^\s*{re.escape(needle)}\s*$", text, re.MULTILINE):
            errors.append(f"{relative}: {diagnostic}")

    expected_triggers = [
        "  pull_request:",
        "  push:",
        "    branches:",
        "      - main",
    ]
    if top_level_section(text, "on:") != expected_triggers:
        errors.append(
            f"{relative}: triggers must be exactly unrestricted pull_request and main-only push"
        )
    permission_section = top_level_section(text, "permissions:")
    if permission_section is None or [line.strip() for line in permission_section] != [
        "contents: read"
    ]:
        errors.append(f"{relative}: top-level permissions must be exactly contents: read")
    if re.search(r"^ +permissions:", text, re.MULTILINE):
        errors.append(f"{relative}: job or step permissions overrides are forbidden")
    if re.search(r"^    (?:container|services):", text, re.MULTILINE):
        errors.append(f"{relative}: job containers and services are forbidden")
    if "|| true" in text:
        errors.append(f"{relative}: failure-masking '|| true' is forbidden")
    if not re.search(
        r"^concurrency:\n  group: .+\n  cancel-in-progress: true\s*$",
        text,
        re.MULTILINE,
    ):
        errors.append(f"{relative}: cancellation concurrency is required")

    uses_lines = re.findall(r"^\s*(?:-\s+)?uses:\s*", text, re.MULTILINE)
    blocks = action_blocks(text)
    if len(blocks) != len(uses_lines):
        errors.append(f"{relative}: every uses entry must be an immutable locked action")
    for action_reference, block in blocks:
        parsed = re.fullmatch(r"([^@\s]+)@([^@\s]+)", action_reference)
        if parsed is None:
            errors.append(
                f"{relative}: unsupported uses entry; expected owner/action@full-sha: "
                f"{action_reference}"
            )
            continue
        action, reference = parsed.groups()
        if not FULL_SHA.fullmatch(reference):
            errors.append(f"{relative}: action is not pinned by full SHA: {action}@{reference}")
            continue
        locked = action_locks.get(action)
        if locked is None:
            errors.append(f"{relative}: action is absent from config/actions.lock.json: {action}")
        elif locked.get("sha") != reference:
            errors.append(f"{relative}: action SHA differs from lock: {action}@{reference}")

        if action == "actions/checkout":
            if action_value(block, "persist-credentials") != ["false"]:
                errors.append(f"{relative}: checkout must disable credential persistence")
            if action_value(block, "fetch-depth") != ["0"]:
                errors.append(f"{relative}: checkout must fetch immutable comparison history")
        elif action == "actions/cache":
            if "${{ runner.os }}" not in block or "${{ runner.arch }}" not in block:
                errors.append(f"{relative}: cache keys must include OS and architecture")
            lock_inputs = cache_lock_inputs(action_value(block, "key"))
            if lock_inputs != EXPECTED_CACHE_LOCKS:
                errors.append(
                    f"{relative}: cache key must bind the exact lockfile set; "
                    f"got {sorted(lock_inputs) if lock_inputs is not None else 'invalid'}"
                )
            if action_value(block, "enableCrossOsArchive") != ["false"]:
                errors.append(f"{relative}: cross-OS cache archives must be explicitly disabled")
            approved_paths = {
                ".cache/engram-tools",
                ".cache/conformance/cpp-deps",
            }
            actual_paths = action_value(block, "path")
            if len(actual_paths) != len(set(actual_paths)) or set(actual_paths) != approved_paths:
                errors.append(
                    f"{relative}: cache paths must equal the verified archive scopes; "
                    f"got {actual_paths!r}"
                )
        elif action == "actions/upload-artifact":
            artifact_paths = action_value(block, "path")
            if (
                len(artifact_paths) != 1
                or not artifact_paths[0].startswith(".cache/ci/")
                or ".." in Path(artifact_paths[0]).parts
            ):
                errors.append(f"{relative}: artifact upload must stay below .cache/ci")
            if action_value(block, "if-no-files-found") != ["error"]:
                errors.append(f"{relative}: missing artifacts must fail closed")
            if action_value(block, "include-hidden-files") != ["false"]:
                errors.append(f"{relative}: hidden artifact upload must remain disabled")
            if action_value(block, "if") != [
                "${{ success() && steps.verify-report.outcome == 'success' }}"
            ]:
                errors.append(f"{relative}: only successfully verified reports may be uploaded")
            if action_value(block, "retention-days") != ["7"]:
                errors.append(f"{relative}: report artifact retention must be exactly 7 days")

    preserved_block = workflow_job_blocks(text).get(PRESERVED_JOB_IDS.get(relative, ""), "")
    for required in PRESERVED_COMMANDS.get(relative, ()):
        if not has_contract_line(preserved_block, required):
            errors.append(f"{relative}: accepted task gate lost command fragment: {required}")
    if relative in BASE_JOB_CONTRACTS:
        job_id, outputs = BASE_JOB_CONTRACTS[relative]
        job_block = workflow_job_blocks(text).get(job_id, "")
        base_steps = [
            block
            for block in workflow_step_blocks(job_block)
            if has_contract_line(block, 'base="$(python3 scripts/resolve_ci_base.py')
        ]
        required_base_lines = (
            *COMMON_BASE_CONTRACT,
            *(f'printf \'{output}=%s\\n\' "$base" >> "$GITHUB_ENV"' for output in outputs),
        )
        if len(base_steps) != 1 or any(
            not has_contract_line(base_steps[0], fragment) for fragment in required_base_lines
        ):
            errors.append(f"{relative}: job {job_id!r} lost exact immutable base resolution wiring")
    if relative in QUALITY_JOB_CONTRACTS:
        jobs = workflow_job_blocks(text)
        expected_jobs = QUALITY_JOB_CONTRACTS[relative]
        if set(jobs) != set(expected_jobs):
            errors.append(
                f"{relative}: exact repository quality job set changed; "
                f"expected={sorted(expected_jobs)}, actual={sorted(jobs)}"
            )
        for job_id, fragments in expected_jobs.items():
            block = jobs.get(job_id, "")
            for fragment in fragments:
                if not has_contract_line(block, fragment):
                    errors.append(
                        f"{relative}: job {job_id!r} lost required command or sentinel "
                        f"fragment: {fragment}"
                    )
        if relative == ".github/workflows/ci.yml":
            language_block = jobs.get("language-unit", "")
            matrix_section = indented_section(language_block, "matrix:", 6)
            if matrix_section != EXPECTED_MATRIX_SECTION:
                errors.append(
                    f"{relative}: exact native language matrix changed; "
                    f"expected={sorted(EXPECTED_LANGUAGE_MATRIX)}, "
                    f"actual_section={matrix_section!r}"
                )
            verify_steps = [
                block
                for block in workflow_step_blocks(language_block)
                if has_contract_line(block, "python3 scripts/ci_report_manifest.py verify")
            ]
            if len(verify_steps) != 1 or not all(
                has_contract_line(verify_steps[0], fragment)
                for fragment in ("id: verify-report", "if: ${{ always() }}")
            ):
                errors.append(
                    f"{relative}: report verifier step must own id verify-report and always run"
                )
    return errors


def collect_errors(root: Path) -> list[str]:
    root = root.resolve()
    errors: list[str] = []
    try:
        action_manifest = load_json(root / "config/actions.lock.json")
        check_manifest = load_json(root / "config/required-checks.json")
    except ValueError as error:
        return [str(error)]

    actions = action_manifest.get("actions")
    checks = check_manifest.get("required_checks")
    if action_manifest.get("schema_version") != 1 or not isinstance(actions, dict):
        errors.append("config/actions.lock.json: unsupported schema or action map")
        actions = {}
    if actions != EXPECTED_ACTIONS:
        errors.append("config/actions.lock.json: exact reviewed action lock contract changed")
    for action, entry in actions.items():
        if not isinstance(entry, dict) or not FULL_SHA.fullmatch(str(entry.get("sha", ""))):
            errors.append(f"config/actions.lock.json: invalid full SHA for {action}")
    if check_manifest.get("schema_version") != 1 or not isinstance(checks, list):
        errors.append("config/required-checks.json: unsupported schema or required_checks")
        checks = []
    manifest_contexts = [
        str(entry.get("context", "")) for entry in checks if isinstance(entry, dict)
    ]
    expected_contexts = set(EXPECTED_REQUIRED_CHECKS)
    actual_contexts = set(manifest_contexts)
    if len(checks) != len(EXPECTED_REQUIRED_CHECKS) or actual_contexts != expected_contexts:
        missing = sorted(expected_contexts - actual_contexts)
        unexpected = sorted(actual_contexts - expected_contexts)
        errors.append(
            "config/required-checks.json: exact required context contract changed "
            f"(expected={len(EXPECTED_REQUIRED_CHECKS)}, actual={len(checks)}, "
            f"missing={missing}, unexpected={unexpected})"
        )

    workflow_root = root / ".github/workflows"
    workflow_paths = sorted({*workflow_root.glob("*.yml"), *workflow_root.glob("*.yaml")})
    known_workflows = {path.relative_to(root).as_posix() for path in workflow_paths}
    for path in workflow_paths:
        errors.extend(validate_workflow(path, root, actions))
    errors.extend(validate_dependabot(root))

    seen_contexts: set[str] = set()
    for entry in checks:
        if not isinstance(entry, dict):
            errors.append("config/required-checks.json: each check must be an object")
            continue
        context = str(entry.get("context", ""))
        workflow = str(entry.get("workflow", ""))
        job_id = str(entry.get("job_id", ""))
        owner = str(entry.get("owner", ""))
        if not context or context in seen_contexts:
            errors.append(f"config/required-checks.json: duplicate or empty context: {context}")
        seen_contexts.add(context)
        expected = EXPECTED_REQUIRED_CHECKS.get(context)
        if expected is not None and (workflow, job_id, owner) != expected:
            errors.append(
                "config/required-checks.json: immutable mapping changed for "
                f"{context}: expected {expected!r}, got {(workflow, job_id, owner)!r}"
            )
        if workflow not in known_workflows:
            errors.append(f"config/required-checks.json: workflow does not exist: {workflow}")
            continue
        text = (root / workflow).read_text(encoding="utf-8")
        jobs = workflow_job_names(text)
        if jobs.get(job_id) != context:
            errors.append(f"{workflow}: job {job_id!r} must expose stable context {context!r}")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=ROOT)
    arguments = parser.parse_args()
    errors = collect_errors(arguments.root)
    if errors:
        print("\n".join(f"FAIL: {error}" for error in errors), file=sys.stderr)
        return 1
    print("CI workflow and required-check contracts passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
