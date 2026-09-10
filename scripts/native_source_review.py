#!/usr/bin/env python3
"""Check pinned native source review plans, never implementation or qualification."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys


SCHEMA = "engram.native-source-review/v1"
DISPOSITIONS = {
    "IMPLEMENT",
    "TEST",
    "DOCUMENTATION",
    "BUILD",
    "FIXTURE",
    "DATA_ASSET",
    "VENDOR_ASSET",
}


def git(checkout: Path, *args: str, input_bytes: bytes | None = None) -> bytes:
    # Inspect Git objects only; never open/import/execute a path from the checkout.
    environment = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
    result = subprocess.run(
        ["git", "--no-replace-objects", "-C", str(checkout), *args],
        capture_output=True,
        check=False,
        timeout=30,
        env=environment,
        input=input_bytes,
    )
    if result.returncode:
        raise ValueError("pinned Git metadata unavailable")
    return result.stdout


def closed_pairs(pairs: list[tuple[str, object]]) -> dict:
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate JSON field")
        result[key] = value
    return result


def load(path: Path) -> object:
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=closed_pairs)


def records(path: Path) -> dict:
    result = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            row = json.loads(line, object_pairs_hook=closed_pairs)
            identifier = row["id"]
            if not isinstance(identifier, str) or identifier in result:
                raise ValueError("invalid or duplicate bundle identifier")
            result[identifier] = row
    return result


def text(value: object) -> bool:
    return isinstance(value, str) and bool(value.strip())


def strings(value: object) -> bool:
    return (
        isinstance(value, list)
        and bool(value)
        and all(text(item) for item in value)
        and len(set(value)) == len(value)
    )


def review_error(row: object, source: dict, capabilities: dict, tasks: dict) -> str | None:
    required = {
        "blob_sha",
        "disposition",
        "reviewer",
        "owner",
        "reason",
        "capability_ids",
        "task_ids",
        "native_targets",
        "test_plan_refs",
    }
    optional = {
        "reviewed_on",
        "review_status",
        "review_scope",
        "uncertainty",
        "source_anchors",
        "source_symbols",
        "embedded_code_surfaces",
        "cli_arguments",
        "upstream_test_anchors",
        "implementation_status",
        "qualification_status",
        "approval_status",
    }
    if not isinstance(row, dict) or not required <= row.keys() or row.keys() - required - optional:
        return "malformed disposition fields"
    if row["blob_sha"] != source["blob_sha"] or source["git_type"] != "blob":
        return "stale or unsupported source blob"
    if not isinstance(row["disposition"], str) or row["disposition"] not in DISPOSITIONS:
        return "unknown disposition"
    statuses = {
        "implementation_status": {"NOT_IMPLEMENTED_BY_THIS_REVIEW", "NOT_RUN", "NOT_ASSESSED"},
        "qualification_status": {"NOT_RUN", "NOT_ASSESSED"},
        "approval_status": {"PROPOSED_AGENT_REVIEW_NOT_HUMAN_APPROVAL"},
        "review_status": {"SOURCE_CONTENT_REVIEWED"},
    }
    if any(
        key in row and (not isinstance(row[key], str) or row[key] not in allowed)
        for key, allowed in statuses.items()
    ):
        return "source review cannot certify implementation, qualification or approval"
    for key in [
        "source_anchors",
        "source_symbols",
        "embedded_code_surfaces",
        "cli_arguments",
        "upstream_test_anchors",
    ]:
        if key in row and (
            not isinstance(row[key], list) or not all(isinstance(item, dict) for item in row[key])
        ):
            return "source annotations must be lists of objects"
    if any(
        key in row and not text(row[key]) for key in ["reviewed_on", "review_scope", "uncertainty"]
    ):
        return "source review annotations must be nonempty text"
    if not all(text(row[key]) for key in ["reviewer", "owner", "reason"]):
        return "named reviewer, owner and reason required"
    if not all(strings(row[key]) for key in ["capability_ids", "task_ids", "native_targets"]):
        return "nonempty distinct capability, task and native target links required"
    caps, linked_tasks = set(row["capability_ids"]), set(row["task_ids"])
    if not caps <= capabilities.keys() or not linked_tasks <= tasks.keys():
        return "unknown capability or task"
    if any(not caps.intersection(tasks[task]["capability_ids"]) for task in linked_tasks) or any(
        not linked_tasks.intersection(capabilities[cap]["task_ids"]) for cap in caps
    ):
        return "capability and task links disagree"
    targets = {target for task in linked_tasks for target in tasks[task]["target_paths_proposed"]}
    if not set(row["native_targets"]) <= targets:
        return "native target is not declared by linked task"
    plans = row["test_plan_refs"]
    if not isinstance(plans, list) or not plans:
        return "concrete acceptance test plan required"
    for plan in plans:
        if (
            not isinstance(plan, dict)
            or not {"task_id", "selector", "status"} <= plan.keys()
            or plan.keys() - {"task_id", "selector", "status", "id", "scenario", "execution_status"}
        ):
            return "malformed test plan"
        if not isinstance(plan["task_id"], str) or plan["task_id"] not in linked_tasks:
            return "test plan references an unlinked task"
        task = tasks[plan["task_id"]]
        if not text(plan["selector"]) or plan["selector"] != task["proposed_test_selector"]:
            return "test selector differs from declared task acceptance plan"
        if plan["status"] != "PROPOSED_NOT_IMPLEMENTED":
            return "test plan must explicitly remain PROPOSED_NOT_IMPLEMENTED"
        if "execution_status" in plan and plan["execution_status"] != "NOT_RUN":
            return "test plan cannot certify execution"
        if any(key in plan and not text(plan[key]) for key in ["id", "scenario"]):
            return "test plan annotations must be nonempty"
    return None


def audit(checkout: Path, bundle: Path, reviewed: Path) -> dict:
    baseline = load(bundle / "baseline.json")["dimos"]
    commit = baseline["commit"]
    if not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("baseline must pin a full SHA-1 commit")
    if git(checkout, "rev-parse", "HEAD").decode().strip() != commit:
        raise ValueError("checkout HEAD differs from pinned commit")
    if git(checkout, "rev-parse", "HEAD^{tree}").decode().strip() != baseline["tree"]:
        raise ValueError("checkout tree differs from pinned tree")
    inventory = {}
    for entry in git(checkout, "ls-tree", "-r", "-z", commit).split(b"\0"):
        if entry:
            header, path = entry.split(b"\t", 1)
            mode, kind, sha = header.decode().split()
            inventory[path.decode("utf-8")] = {"mode": mode, "git_type": kind, "blob_sha": sha}
    objects = sorted({row["blob_sha"] for row in inventory.values()})
    inspected = (
        git(
            checkout,
            "cat-file",
            "--batch-check=%(objectname) %(objecttype)",
            input_bytes=("\n".join(objects) + "\n").encode(),
        )
        .decode()
        .splitlines()
    )
    expected = {row["blob_sha"] + " " + row["git_type"] for row in inventory.values()}
    if len(inspected) != len(objects) or set(inspected) != expected:
        raise ValueError("tracked Git object unavailable or type mismatch")
    registry = inventory.get("dimos/robot/all_blueprints.py")
    if not registry or registry["blob_sha"] != baseline["registry_blob"]:
        raise ValueError("registry blob differs from baseline")
    document = load(reviewed)
    required = {"schema_version", "upstream_commit", "files"}
    optional = {
        "upstream_tree",
        "scope",
        "reviewed_file_count",
        "implementation_status",
        "remaining_tracked_paths_outside_review",
    }
    if (
        not isinstance(document, dict)
        or not required <= document.keys()
        or document.keys() - required - optional
    ):
        raise ValueError("malformed review document fields")
    if document["schema_version"] != SCHEMA or document["upstream_commit"] != commit:
        raise ValueError("review document schema or upstream commit mismatch")
    if "upstream_tree" in document and document["upstream_tree"] != baseline["tree"]:
        raise ValueError("review document tree mismatch")
    if "implementation_status" in document and document["implementation_status"] not in (
        "NOT_RUN",
        "NOT_ASSESSED",
        "NOT_IMPLEMENTED_BY_THIS_REVIEW",
    ):
        raise ValueError("source review cannot certify implementation")
    dispositions = document["files"]
    if not isinstance(dispositions, dict):
        raise ValueError("files must be an exact-path disposition object")
    for key, expected in [
        ("reviewed_file_count", len(dispositions)),
        ("remaining_tracked_paths_outside_review", len(inventory.keys() - dispositions.keys())),
    ]:
        if key in document and (type(document[key]) is not int or document[key] != expected):
            raise ValueError("review document file count mismatch")
    capabilities = records(bundle / "capabilities.jsonl")
    tasks = records(bundle / "tasks/agent_tasks.jsonl")
    issues = [
        {"path": path, "issue": "disposition is not an exact tracked path"}
        for path in dispositions
        if path not in inventory
    ]
    rows = []
    for path, source in inventory.items():
        row = {"path": path, **source, "review_status": "UNREVIEWED"}
        disposition = dispositions.get(path)
        error = (
            review_error(disposition, source, capabilities, tasks)
            if disposition is not None
            else "missing per-file reviewed disposition"
        )
        if error:
            issues.append({"path": path, "issue": error})
        else:
            row["review_status"] = "REVIEW_PLAN_COMPLETE"
            row["disposition"] = disposition
        rows.append(row)
    return {
        "schema_version": SCHEMA,
        "result": "SOURCE_REVIEW_PLAN_BLOCKED" if issues else "SOURCE_REVIEW_PLAN_COMPLETE",
        "upstream_commit": commit,
        "upstream_tree": baseline["tree"],
        "tracked_files": len(rows),
        "reviewed_files": sum(row["review_status"] == "REVIEW_PLAN_COMPLETE" for row in rows),
        "implementation_status": "NOT_ASSESSED",
        "qualification_status": "NOT_ASSESSED",
        "issues": issues,
        "files": rows,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ["checkout", "bundle", "reviewed", "out"]:
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    try:
        output = args.out.resolve()
        if any(
            output == path.resolve() or path.resolve() in output.parents
            for path in [args.checkout, args.bundle, args.reviewed]
        ):
            raise ValueError("output must be distinct from all inputs")
        output.mkdir(parents=True, exist_ok=False)
        report = audit(args.checkout, args.bundle, args.reviewed)
        (output / "source_review_report.json").write_text(json.dumps(report, indent=2) + "\n")
        print(
            json.dumps(
                {key: value for key, value in report.items() if key not in {"files", "issues"}}
            )
        )
        return 1 if report["issues"] else 0
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(f"native source review: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
