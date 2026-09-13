"""One-shot authorized memory reads with private credentials and no retained context."""

import json
import os
from pathlib import Path
import sys

from engram.homewalk_client import ImportClientError
from engram.homewalk_client_cli import _error, _file, _InputError, _Parser, _stdin
from engram.homewalk_demo import _decode_closed
from engram.homewalk_image_teaching_client import (
    query_image_teachings,
    read_image_teaching_evidence,
)
from engram.homewalk_source_evidence_cli import _publish
from engram.homewalk_source_evidence_client import _unique
from engram.homewalk_source_import import SourceImportContract
from engram.v1.common_pb2 import Scope


def main(argv=None):
    parser = _Parser(prog="engram-memory", allow_abbrev=False)
    commands = parser.add_subparsers(dest="operation", required=True)
    for name in ("query", "evidence", "personal-query", "personal-evidence"):
        command = commands.add_parser(name, allow_abbrev=False)
        for flag in ("api", "scope"):
            command.add_argument("--" + flag, required=True)
        if name.endswith("query"):
            identity = command.add_mutually_exclusive_group(required=True)
            identity.add_argument("--object-name")
            identity.add_argument("--object-id")
        else:
            for flag in ("object-id", "assertion", "output"):
                command.add_argument("--" + flag, required=True)
    try:
        arguments = parser.parse_args(argv)
        contract = (
            SourceImportContract.PERSONAL
            if arguments.operation.startswith("personal-")
            else SourceImportContract.PARTICIPANT
        )
        operation = arguments.operation.removeprefix("personal-")
        scope = _decode_closed(_file(arguments.scope, 1_048_576), Scope)
        credentials = json.loads(_stdin(1024).decode("utf-8"), object_pairs_hook=_unique)
        required = {"memory_capability"}
        if operation == "evidence":
            required.add("evidence_capability")
        if not isinstance(credentials, dict) or set(credentials) != required:
            raise _InputError
        output = None
        if operation == "evidence":
            output = Path(arguments.output)
            if not output.is_absolute() or not output.parent.is_dir() or os.path.lexists(output):
                raise _InputError
    except (_InputError, OSError, ValueError):
        _error("INVALID_INPUT")
        return 2
    try:
        if output is None:
            result = query_image_teachings(
                arguments.api,
                credentials["memory_capability"],
                scope,
                object_name=arguments.object_name,
                object_id=arguments.object_id,
                source_contract=contract,
            )
            wire = result.original_json
        else:
            result = read_image_teaching_evidence(
                arguments.api,
                credentials["memory_capability"],
                credentials["evidence_capability"],
                scope,
                arguments.object_id,
                arguments.assertion,
                source_contract=contract,
            )
            wire = result.teaching_json
    except ImportClientError as error:
        _error(error.code, error.outcome_unknown, error.status, error.failure)
        return 1
    try:
        if output is not None:
            _publish(output, result.source.mcap_bytes)
        sys.stdout.buffer.write(wire + b"\n")
        sys.stdout.buffer.flush()
    except OSError:
        _error("OUTPUT_UNAVAILABLE")
        with open(os.devnull, "wb") as sink:
            os.dup2(sink.fileno(), sys.stdout.fileno())
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
