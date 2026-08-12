#!/usr/bin/env python3
"""Fail-closed verification for bounded claims-and-beliefs property receipts."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[1]
CONFIG_PATH = ROOT / "config/property-tests.json"
HEX_256 = re.compile(r"[0-9a-f]{64}")
INVARIANTS = {
    "no_destructive_mutation",
    "deterministic_replay",
    "temporal_consistency",
    "lineage_completeness",
}
STATUSES = {"PASS", "PROPERTY_FAILURE", "INFRA_FAILURE"}
COUNTEREXAMPLE_INVARIANTS = {
    "NO_DESTRUCTIVE_MUTATION",
    "DETERMINISTIC_REPLAY",
    "TEMPORAL_CONSISTENCY",
    "LINEAGE_COMPLETENESS",
    "REPLACEMENT_CYCLE_REJECTION",
}
CLAIM_STATUSES = {
    "RAW",
    "PROPOSED",
    "PROVISIONAL",
    "CORROBORATED",
    "DISPUTED",
    "REJECTED",
    "STALE",
    "SUPERSEDED",
}
RELATION_KINDS = {
    "CORRECTS",
    "SUPERSEDES",
    "DERIVED_FROM",
    "DEPENDS_ON",
    "SUPPORTS",
    "CONTRADICTS",
}
PAIR_VERDICTS = {"SUPPORT", "UNKNOWN"}
U64_MAX = (1 << 64) - 1
I64_MIN = -(1 << 63)
I64_MAX = (1 << 63) - 1


class ReportError(RuntimeError):
    """The receipt is unsafe, malformed, stale, or semantically inconsistent."""


def object_exact(value: Any, keys: set[str], label: str) -> dict[str, Any]:
    if not isinstance(value, dict) or set(value) != keys:
        actual = set(value) if isinstance(value, dict) else set()
        raise ReportError(
            f"{label} fields differ: missing={sorted(keys - actual)}, "
            f"unexpected={sorted(actual - keys)}"
        )
    return value


def natural(value: Any, label: str) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or value < 0:
        raise ReportError(f"{label} must be a non-negative integer")
    return value


def positive(value: Any, label: str) -> int:
    number = natural(value, label)
    if number == 0:
        raise ReportError(f"{label} must be positive")
    return number


def text(value: Any, label: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise ReportError(f"{label} must be a nonempty string")
    return value


def integer(value: Any, label: str) -> int:
    if (
        isinstance(value, bool)
        or not isinstance(value, int)
        or value < I64_MIN
        or value > I64_MAX
    ):
        raise ReportError(f"{label} must be an i64 integer")
    return value


def identifier(value: Any, label: str) -> int:
    number = positive(value, label)
    if number > U64_MAX:
        raise ReportError(f"{label} must fit u64")
    return number


def load_json(path: Path, label: str) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ReportError(f"{label} is unreadable or malformed: {error}") from error


def load_config() -> dict[str, Any]:
    config = object_exact(
        load_json(CONFIG_PATH, "property-test config"),
        {
            "schema_version",
            "generator_schema_version",
            "shrinker_schema_version",
            "fixture_schema_version",
            "report_schema_version",
            "profiles",
            "minimum_arrival_replays_per_history",
            "minimum_regression_fixtures",
            "report",
        },
        "property-test config",
    )
    for key in (
        "schema_version",
        "generator_schema_version",
        "shrinker_schema_version",
        "fixture_schema_version",
        "report_schema_version",
    ):
        if config[key] != 1:
            raise ReportError(f"unsupported {key}: {config[key]!r}")
    profiles = object_exact(config["profiles"], {"smoke", "nightly"}, "profiles")
    smoke = object_exact(profiles["smoke"], {"histories", "seed"}, "smoke profile")
    if smoke["histories"] != 256:
        raise ReportError("smoke profile must pin exactly 256 histories")
    if not isinstance(smoke["seed"], str) or HEX_256.fullmatch(smoke["seed"]) is None:
        raise ReportError("smoke seed must be lowercase 64-hex")
    nightly = object_exact(profiles["nightly"], {"histories", "seed_policy"}, "nightly profile")
    if nightly["histories"] != 10_000:
        raise ReportError("nightly profile must pin exactly 10000 histories")
    if nightly["seed_policy"] != "dynamic-lowercase-64-hex":
        raise ReportError("nightly seed policy must require dynamic lowercase 64-hex")
    if config["minimum_arrival_replays_per_history"] != 2:
        raise ReportError("property tests must pin at least two arrival replays per history")
    if positive(config["minimum_regression_fixtures"], "minimum_regression_fixtures") < 2:
        raise ReportError("property tests must replay both tracked regression fixture classes")
    report = object_exact(
        config["report"],
        {
            "root",
            "max_result_bytes",
            "max_log_bytes",
            "max_manifest_bytes",
            "max_counterexample_bytes",
        },
        "report config",
    )
    if report["root"] != ".cache/ci/property":
        raise ReportError("property report root must remain .cache/ci/property")
    for key in set(report) - {"root"}:
        positive(report[key], f"report.{key}")
    return config


def safe_report_dir(raw: Path, config: dict[str, Any]) -> Path:
    raw_absolute = raw.absolute()
    if raw_absolute.is_symlink():
        raise ReportError(f"report directory is symlinked: {raw_absolute}")
    report_dir = raw_absolute.resolve()
    boundary = (ROOT / config["report"]["root"]).resolve()
    if not report_dir.is_relative_to(boundary) or report_dir == boundary:
        raise ReportError(f"report directory must be a child of {boundary}")
    if not report_dir.is_dir() or report_dir.is_symlink():
        raise ReportError(f"report directory is absent or symlinked: {report_dir}")
    return report_dir


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def validate_files(report_dir: Path, status: str, config: dict[str, Any]) -> set[str]:
    expected = {"result.json", "test.log", "manifest.json"}
    if status == "PROPERTY_FAILURE":
        expected.add("counterexample.json")
    actual = {entry.name for entry in report_dir.iterdir()}
    if actual != expected:
        raise ReportError(
            f"report file set differs: missing={sorted(expected - actual)}, "
            f"unexpected={sorted(actual - expected)}"
        )
    limits = {
        "result.json": config["report"]["max_result_bytes"],
        "test.log": config["report"]["max_log_bytes"],
        "manifest.json": config["report"]["max_manifest_bytes"],
        "counterexample.json": config["report"]["max_counterexample_bytes"],
    }
    for name in expected:
        path = report_dir / name
        if path.is_symlink() or not path.is_file():
            raise ReportError(f"report entry is not a regular file: {name}")
        size = path.stat().st_size
        if size <= 0 or size > limits[name]:
            raise ReportError(f"report entry has invalid size {size}: {name}")
    return expected


def validate_result(result: Any, config: dict[str, Any]) -> tuple[str, str, str, int]:
    if not isinstance(result, dict):
        raise ReportError("result must be an object")
    status = result.get("status")
    if status not in STATUSES:
        raise ReportError(f"unknown result status: {status!r}")
    common = {
        "schema_version",
        "generator_schema_version",
        "shrinker_schema_version",
        "fixture_schema_version",
        "profile",
        "seed",
        "requested_histories",
        "status",
    }
    semantic = {
        "histories_generated",
        "arrival_replays",
        "regression_fixtures_replayed",
        "invariant_checks",
    }
    status_specific = {
        "PASS": set(),
        "PROPERTY_FAILURE": {"counterexample_file"},
        "INFRA_FAILURE": {"failure_reason"},
    }[status]
    expected = common | status_specific | (semantic if status != "INFRA_FAILURE" else set())
    object_exact(result, expected, "result")
    versions = {
        "schema_version": config["report_schema_version"],
        "generator_schema_version": config["generator_schema_version"],
        "shrinker_schema_version": config["shrinker_schema_version"],
        "fixture_schema_version": config["fixture_schema_version"],
    }
    for key, expected_version in versions.items():
        if result[key] != expected_version:
            raise ReportError(f"result {key} must equal {expected_version}")
    profile = result["profile"]
    if profile not in config["profiles"]:
        raise ReportError(f"unknown property-test profile: {profile!r}")
    expected_profile = config["profiles"][profile]
    seed = result["seed"]
    if not isinstance(seed, str) or HEX_256.fullmatch(seed) is None:
        raise ReportError(f"{profile} result seed must be lowercase 64-hex")
    if profile == "smoke" and seed != expected_profile["seed"]:
        raise ReportError(f"{profile} result seed differs from the fixed seed")
    requested = positive(result["requested_histories"], "requested_histories")
    if requested != expected_profile["histories"]:
        raise ReportError(
            f"{profile} must request exactly {expected_profile['histories']} histories"
        )
    if status == "INFRA_FAILURE":
        text(result["failure_reason"], "failure_reason")
        return status, profile, seed, requested

    generated = natural(result["histories_generated"], "histories_generated")
    arrivals = natural(result["arrival_replays"], "arrival_replays")
    regressions = natural(result["regression_fixtures_replayed"], "regression_fixtures_replayed")
    checks = object_exact(result["invariant_checks"], INVARIANTS, "invariant_checks")
    counts = {name: natural(value, f"invariant_checks.{name}") for name, value in checks.items()}
    if regressions < config["minimum_regression_fixtures"]:
        raise ReportError(
            "regression_fixtures_replayed must meet the configured minimum of "
            f"{config['minimum_regression_fixtures']}"
        )
    if status == "PASS":
        if generated != requested:
            raise ReportError(f"PASS must generate exactly {requested} histories")
        minimum_arrivals = generated * config["minimum_arrival_replays_per_history"]
        if arrivals < minimum_arrivals:
            raise ReportError(f"PASS must record at least {minimum_arrivals} arrival replays")
        for name, count in counts.items():
            if count != generated:
                raise ReportError(f"PASS invariant {name} must equal {generated}")
    else:
        if result["counterexample_file"] != "counterexample.json":
            raise ReportError("PROPERTY_FAILURE counterexample_file must be counterexample.json")
        if generated == 0 or generated > requested:
            raise ReportError("PROPERTY_FAILURE generated history count is inconsistent")
        if arrivals > generated * 4:
            raise ReportError("PROPERTY_FAILURE arrival replay count exceeds the runner bound")
        if any(count > generated for count in counts.values()):
            raise ReportError("PROPERTY_FAILURE invariant count exceeds generated histories")
    return status, profile, seed, requested


def validate_counterexample(payload: Any, config: dict[str, Any], seed: str) -> None:
    counterexample = object_exact(
        payload,
        {
            "schema_version",
            "name",
            "generator_schema_version",
            "shrinker_schema_version",
            "minimized",
            "profile",
            "seed",
            "case_index",
            "invariant",
            "reason",
            "reproduction_command",
            "promotion_path",
            "history",
        },
        "counterexample",
    )
    if counterexample["schema_version"] != config["fixture_schema_version"]:
        raise ReportError("counterexample schema_version differs from fixture_schema_version")
    text(counterexample["name"], "counterexample.name")
    if counterexample["generator_schema_version"] != config["generator_schema_version"]:
        raise ReportError("counterexample generator_schema_version is unsupported")
    if counterexample["shrinker_schema_version"] != config["shrinker_schema_version"]:
        raise ReportError("counterexample shrinker_schema_version is unsupported")
    if counterexample["profile"] not in config["profiles"]:
        raise ReportError("counterexample profile is unknown")
    if counterexample["minimized"] is not True:
        raise ReportError("counterexample must be marked minimized")
    if counterexample["seed"] != seed:
        raise ReportError("counterexample seed differs from result seed")
    natural(counterexample["case_index"], "counterexample.case_index")
    if counterexample["invariant"] not in COUNTEREXAMPLE_INVARIANTS:
        raise ReportError("counterexample invariant is unknown")
    text(counterexample["reason"], "counterexample.reason")
    reproduction = text(
        counterexample["reproduction_command"], "counterexample.reproduction_command"
    )
    if "engram-property-tests" not in reproduction or counterexample["seed"] not in reproduction:
        raise ReportError("counterexample reproduction_command is incomplete")
    promotion = text(counterexample["promotion_path"], "counterexample.promotion_path")
    if not re.fullmatch(
        r"tests/property/(?:claims|beliefs)/fixtures/regressions/[a-z0-9-]+\.json",
        promotion,
    ):
        raise ReportError("counterexample promotion_path is outside the regression corpus")
    history = object_exact(
        counterexample["history"],
        {
            "evaluated_at",
            "subject",
            "claims",
            "relations",
            "pair_validations",
            "arrival_seed",
        },
        "counterexample.history",
    )
    integer(history["evaluated_at"], "counterexample evaluated_at")
    identifier(history["subject"], "counterexample subject")
    if not isinstance(history["claims"], list) or not history["claims"]:
        raise ReportError("counterexample claims must be a nonempty array")
    if not isinstance(history["relations"], list):
        raise ReportError("counterexample relations must be an array")
    if not isinstance(history["pair_validations"], list):
        raise ReportError("counterexample pair_validations must be an array")
    if (
        not isinstance(history["arrival_seed"], str)
        or HEX_256.fullmatch(history["arrival_seed"]) is None
    ):
        raise ReportError("counterexample arrival_seed must be lowercase 64-hex")
    claim_ids: set[int] = set()
    for index, payload in enumerate(history["claims"]):
        claim = object_exact(
            payload,
            {
                "id",
                "owner",
                "valid_start",
                "valid_end",
                "recorded_at",
                "status",
                "confidence_basis_points",
            },
            f"counterexample.history.claims[{index}]",
        )
        claim_id = identifier(claim["id"], f"counterexample claim {index} id")
        if claim_id > I64_MAX:
            raise ReportError("counterexample claim id exceeds the replayable UUID domain")
        if claim_id in claim_ids:
            raise ReportError("counterexample claim ids must be unique")
        claim_ids.add(claim_id)
        identifier(claim["owner"], f"counterexample claim {index} owner")
        start = integer(claim["valid_start"], f"counterexample claim {index} valid_start")
        end = claim["valid_end"]
        if end is not None and integer(end, f"counterexample claim {index} valid_end") <= start:
            raise ReportError("counterexample Claim valid interval must be nonempty")
        integer(claim["recorded_at"], f"counterexample claim {index} recorded_at")
        if claim["status"] not in CLAIM_STATUSES:
            raise ReportError("counterexample Claim status is unknown")
        confidence = natural(
            claim["confidence_basis_points"],
            f"counterexample claim {index} confidence_basis_points",
        )
        if confidence > 10_000:
            raise ReportError("counterexample Claim confidence exceeds one")
    relation_ids: set[int] = set()
    for index, payload in enumerate(history["relations"]):
        relation = object_exact(
            payload,
            {"id", "source", "target", "kind", "recorded_at"},
            f"counterexample.history.relations[{index}]",
        )
        relation_id = identifier(relation["id"], f"counterexample relation {index} id")
        if relation_id in relation_ids:
            raise ReportError("counterexample relation ids must be unique")
        relation_ids.add(relation_id)
        if relation["source"] not in claim_ids or relation["target"] not in claim_ids:
            raise ReportError("counterexample relation endpoint is absent")
        if relation["source"] == relation["target"]:
            raise ReportError("counterexample relation cannot be a self-edge")
        if relation["source"] < relation["target"]:
            raise ReportError("counterexample relation violates the generated DAG order")
        if relation["kind"] not in RELATION_KINDS:
            raise ReportError("counterexample relation kind is unknown")
        integer(relation["recorded_at"], f"counterexample relation {index} recorded_at")
    for index, payload in enumerate(history["pair_validations"]):
        pair = object_exact(
            payload,
            {"first", "second", "verdict"},
            f"counterexample.history.pair_validations[{index}]",
        )
        if pair["first"] not in claim_ids or pair["second"] not in claim_ids:
            raise ReportError("counterexample pair validation target is absent")
        if pair["first"] == pair["second"]:
            raise ReportError("counterexample pair validation targets must differ")
        if pair["verdict"] not in PAIR_VERDICTS:
            raise ReportError("counterexample pair validation verdict is unknown")


def validate_manifest(
    payload: Any, report_dir: Path, profile: str, seed: str, requested: int, status: str
) -> None:
    manifest = object_exact(
        payload,
        {"schema_version", "profile", "seed", "requested_histories", "files"},
        "manifest",
    )
    if manifest["schema_version"] != 1:
        raise ReportError("manifest schema_version must equal 1")
    if (manifest["profile"], manifest["seed"], manifest["requested_histories"]) != (
        profile,
        seed,
        requested,
    ):
        raise ReportError("manifest run identity differs from result")
    expected_names = {"result.json", "test.log"}
    if status == "PROPERTY_FAILURE":
        expected_names.add("counterexample.json")
    files = manifest["files"]
    if not isinstance(files, list):
        raise ReportError("manifest files must be an array")
    entries: dict[str, dict[str, Any]] = {}
    for index, raw_entry in enumerate(files):
        entry = object_exact(raw_entry, {"path", "bytes", "sha256"}, f"manifest.files[{index}]")
        name = entry["path"]
        if name not in expected_names or name in entries:
            raise ReportError(f"manifest has unexpected or duplicate path: {name!r}")
        entries[name] = entry
    if set(entries) != expected_names:
        raise ReportError("manifest file paths differ from the bounded report set")
    for name, entry in entries.items():
        path = report_dir / name
        if not isinstance(entry["sha256"], str) or HEX_256.fullmatch(entry["sha256"]) is None:
            raise ReportError(f"manifest SHA-256 is malformed for {name}")
        if entry["sha256"] != sha256(path):
            raise ReportError(f"manifest SHA-256 differs for {name}")
        if entry["bytes"] != path.stat().st_size:
            raise ReportError(f"manifest byte count differs for {name}")


def verify(report_dir: Path) -> str:
    config = load_config()
    safe = safe_report_dir(report_dir, config)
    result = load_json(safe / "result.json", "result")
    status, profile, seed, requested = validate_result(result, config)
    validate_files(safe, status, config)
    if status == "PROPERTY_FAILURE":
        validate_counterexample(
            load_json(safe / "counterexample.json", "counterexample"), config, seed
        )
    validate_manifest(
        load_json(safe / "manifest.json", "manifest"), safe, profile, seed, requested, status
    )
    return status


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=("verify", "require-pass"))
    parser.add_argument("--report-dir", required=True, type=Path)
    arguments = parser.parse_args()
    try:
        status = verify(arguments.report_dir)
        if arguments.action == "require-pass" and status != "PASS":
            raise ReportError(f"property-test result is {status}, not PASS")
    except (OSError, UnicodeError, ReportError) as error:
        print(f"Property-test report validation failed: {error}", file=sys.stderr)
        return 1
    print(f"Property-test report {arguments.action} passed with status {status}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
