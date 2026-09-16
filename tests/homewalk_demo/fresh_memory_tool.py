"""Per-run test host; the launcher fixes context, the model supplies only read arguments."""

import json
import os
from pathlib import Path
import stat
import subprocess
import sys
from uuid import uuid4


def failure(code, status):
    sys.stderr.write(json.dumps({"error": {"code": code, "outcome_unknown": False}}) + "\n")
    return status


def run_tool(context_path, arguments):
    query = len(arguments) == 2 and arguments[0] in ("query", "query-id")
    evidence = len(arguments) == 3 and arguments[0] == "evidence"
    if not query and not evidence:
        return failure("INVALID_INPUT", 2)
    try:
        descriptor = os.open(context_path, os.O_RDONLY | os.O_NOFOLLOW)
        with os.fdopen(descriptor, "rb") as source:
            metadata = os.fstat(source.fileno())
            if (
                not stat.S_ISREG(metadata.st_mode)
                or metadata.st_uid != os.geteuid()
                or stat.S_IMODE(metadata.st_mode) & 0o077
                or metadata.st_size > 16_384
            ):
                raise ValueError
            context = json.loads(source.read(16_385))
        if (
            not isinstance(context, dict)
            or set(context) - {"memory_contract", "evidence_contract"}
            != {
                "program",
                "api",
                "scope",
                "memory_capability",
                "evidence_capability",
                "source_contract",
            }
            or not isinstance(context["program"], list)
            or not 1 <= len(context["program"]) <= 4
            or not all(isinstance(part, str) for part in context["program"])
            or not Path(context["program"][0]).is_absolute()
            or not all(isinstance(context[key], str) for key in context if key != "program")
            or context["source_contract"] not in ("PARTICIPANT", "PERSONAL")
            or (
                "memory_contract" in context
                and (
                    context["memory_contract"] != "IMAGE_HISTORY"
                    or context["source_contract"] != "PERSONAL"
                )
            )
            or (
                "evidence_contract" in context
                and (
                    context["evidence_contract"] != "PERSONAL_BOUNDED"
                    or context["source_contract"] != "PERSONAL"
                )
            )
        ):
            raise ValueError
        output = None
        history = context.get("memory_contract") == "IMAGE_HISTORY"
        credentials = {"memory_capability": context["memory_capability"]}
        if query:
            flag = "--object-name" if arguments[0] == "query" else "--object-id"
            operation, selected = "query", [f"{flag}={arguments[1]}"]
        else:
            output = context_path.parent / f"evidence-{uuid4().hex}.mcap"
            credentials["evidence_capability"] = context["evidence_capability"]
            operation, selected = (
                "evidence",
                [
                    f"--object-id={arguments[1]}",
                    f"--assertion={arguments[2]}",
                    "--output",
                    str(output),
                ],
            )
        if evidence and context.get("evidence_contract") == "PERSONAL_BOUNDED":
            selected.extend(["--evidence-contract", "personal-bounded"])
        result = subprocess.run(
            [
                *context["program"],
                (
                    "personal-history-"
                    if history
                    else "personal-"
                    if context["source_contract"] == "PERSONAL"
                    else ""
                )
                + operation,
                "--api",
                context["api"],
                "--scope",
                context["scope"],
                *selected,
            ],
            input=json.dumps(credentials).encode(),
            cwd=context_path.parent,
            env={},
            capture_output=True,
            timeout=45,
            check=False,
        )
        for key in ("memory_capability", "evidence_capability"):
            if context[key].encode() in result.stdout + result.stderr:
                return failure("OUTPUT_UNAVAILABLE", 1)
        if result.returncode:
            sys.stderr.buffer.write(result.stderr)
            return result.returncode if result.returncode in (1, 2) else 1
        if output is None:
            wire = result.stdout
        else:
            if not output.is_file() or stat.S_IMODE(output.stat().st_mode) != 0o600:
                raise OSError
            wire = (
                json.dumps(
                    {
                        "history" if history else "teaching": json.loads(result.stdout),
                        "evidence_file": str(output),
                    },
                    allow_nan=False,
                ).encode()
                + b"\n"
            )
        sys.stdout.buffer.write(wire)
        sys.stdout.buffer.flush()
        return 0
    except (OSError, ValueError, TypeError, subprocess.TimeoutExpired):
        with open(os.devnull, "wb") as sink:
            os.dup2(sink.fileno(), sys.stdout.fileno())
        return failure("OUTPUT_UNAVAILABLE", 1)
