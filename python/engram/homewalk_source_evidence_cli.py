"""Installed fresh evidence reader with bounded private stdin and new-file output."""

import json
import os
from pathlib import Path
import sys
import tempfile

from engram.homewalk_client import ImportClientError
from engram.homewalk_client_cli import _error, _file, _InputError, _Parser, _stdin
from engram.homewalk_demo import _decode_closed
from engram.homewalk_source_evidence_client import (
    SourceEvidenceContract,
    SourceEvidenceReference,
    _unique,
    get_source_evidence_metadata,
    read_source_evidence,
)
from engram.v1.common_pb2 import Scope
from engram.homewalk_source_import import SourceImportContract


def _publish(path, data):
    # A private owned temporary file is linked atomically without replacing any
    # existing destination. Only the file created by this operation is removed.
    descriptor, temporary = tempfile.mkstemp(prefix=".engram-selected-", dir=path.parent)
    try:
        with os.fdopen(descriptor, "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.link(temporary, path)
    finally:
        os.unlink(temporary)


def main(argv=None):
    parser = _Parser(prog="engram-evidence", allow_abbrev=False)
    commands = parser.add_subparsers(dest="operation", required=True)
    for name in ("metadata", "mcap", "personal-metadata", "personal-mcap"):
        command = commands.add_parser(name, allow_abbrev=False)
        for flag in ("api", "scope", "import", "event", "ordinal", "request-sha256"):
            command.add_argument("--" + flag, required=True)
        if name.endswith("mcap"):
            command.add_argument("--output", required=True)
        if name.startswith("personal-"):
            command.add_argument("--evidence-contract", choices=("personal-bounded",))
    try:
        arguments = parser.parse_args(argv)
        contract = (
            SourceImportContract.PERSONAL
            if arguments.operation.startswith("personal-")
            else SourceImportContract.PARTICIPANT
        )
        operation = arguments.operation.removeprefix("personal-")
        ordinal = int(arguments.ordinal)
        if str(ordinal) != arguments.ordinal:
            raise _InputError
        reference = SourceEvidenceReference(
            getattr(arguments, "import"), arguments.event, ordinal, arguments.request_sha256
        )
        scope = _decode_closed(_file(arguments.scope, 1_048_576), Scope)
        credentials = json.loads(_stdin(1024).decode("utf-8"), object_pairs_hook=_unique)
        if not isinstance(credentials, dict) or set(credentials) != {
            "memory_capability",
            "evidence_capability",
        }:
            raise _InputError
        output = None
        if operation == "mcap":
            output = Path(arguments.output)
            if not output.is_absolute() or not output.parent.is_dir() or os.path.lexists(output):
                raise _InputError
    except (_InputError, OSError, ValueError):
        _error("INVALID_INPUT")
        return 2
    try:
        read = read_source_evidence if output is not None else get_source_evidence_metadata
        result = read(
            arguments.api,
            credentials["memory_capability"],
            credentials["evidence_capability"],
            reference,
            scope,
            source_contract=contract,
            evidence_contract=(
                SourceEvidenceContract.PERSONAL_BOUNDED
                if getattr(arguments, "evidence_contract", None) == "personal-bounded"
                else None
            ),
        )
    except ImportClientError as error:
        _error(error.code, error.outcome_unknown, error.status, error.failure)
        return 1
    try:
        if output is not None:
            _publish(output, result.mcap_bytes)
            metadata = result.metadata
        else:
            metadata = result
        sys.stdout.buffer.write(metadata.original_json + b"\n")
        sys.stdout.buffer.flush()
    except OSError:
        _error("OUTPUT_UNAVAILABLE")
        with open(os.devnull, "wb") as sink:
            os.dup2(sink.fileno(), sys.stdout.fileno())
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
