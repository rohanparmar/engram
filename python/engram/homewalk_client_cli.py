"""Fresh-process commands for the private local native import client."""

import argparse
import json
import os
import stat
import sys
import time


class _InputError(Exception):
    pass


class _Parser(argparse.ArgumentParser):
    def error(self, message):
        raise _InputError


def _file(path, limit):
    descriptor = os.open(path, os.O_RDONLY | os.O_NONBLOCK | os.O_CLOEXEC)
    with os.fdopen(descriptor, "rb") as stream:
        info = os.fstat(stream.fileno())
        if not stat.S_ISREG(info.st_mode) or not 1 <= info.st_size <= limit:
            raise _InputError
        wire = stream.read(limit + 1)
    if not 1 <= len(wire) <= limit:
        raise _InputError
    return wire


def _error(code, outcome_unknown=False, status=None, failure=None):
    error = {"code": code, "outcome_unknown": outcome_unknown}
    if status is not None:
        error["status"] = status
    if failure is not None:
        error["failure"] = {
            "code": failure.code,
            "reason": failure.reason,
            "retryable": failure.retryable,
        }
    sys.stderr.write(json.dumps({"error": error}, separators=(",", ":")) + "\n")


def _stdin(maximum):
    descriptor = sys.stdin.fileno()
    was_blocking = os.get_blocking(descriptor)
    data = bytearray()
    deadline = time.monotonic() + 5
    try:
        os.set_blocking(descriptor, False)
        while True:
            if time.monotonic() >= deadline:
                raise _InputError
            try:
                piece = os.read(descriptor, maximum + 1 - len(data))
            except BlockingIOError:
                time.sleep(0.01)
                continue
            if not piece:
                break
            data.extend(piece)
            if len(data) > maximum:
                raise _InputError
    finally:
        os.set_blocking(descriptor, was_blocking)
    return bytes(data)


def _capability():
    data = bytearray(_stdin(258))
    if data.endswith(b"\r\n"):
        del data[-2:]
    elif data.endswith(b"\n"):
        del data[-1:]
    if not 32 <= len(data) <= 256 or any(byte < 33 or byte > 126 for byte in data):
        raise _InputError
    return data.decode("ascii")


def main(argv=None):
    parser = _Parser(prog="engram-import", allow_abbrev=False)
    commands = parser.add_subparsers(dest="command_name", required=True)
    for name in (
        "submit",
        "receipt",
        "status",
        "source-submit",
        "source-receipt",
        "source-status",
        "personal-source-submit",
        "personal-source-receipt",
        "personal-source-status",
    ):
        command = commands.add_parser(name, allow_abbrev=False)
        command.add_argument("--api", required=True)
        command.add_argument("--command", required=True)
        command.add_argument("--scope", required=True)
        command.add_argument("--key" if name.endswith("submit") else "--import", required=True)
    try:
        arguments = parser.parse_args(argv)
        from engram.homewalk_demo import _decode_closed
        from engram.homewalk_client import (
            ImportClientError,
            get_verified_import,
            reconcile_verified_import,
            get_source_import,
            reconcile_source_import,
            get_personal_source_import,
            reconcile_personal_source_import,
        )
        from engram.v1.common_pb2 import Scope

        command_wire = _file(arguments.command, 1_048_576)
        scope = _decode_closed(_file(arguments.scope, 1_048_576), Scope)
        capability = _capability()
        personal = arguments.command_name.startswith("personal-source-")
        source_only = personal or arguments.command_name.startswith("source-")
        operation = arguments.command_name.removeprefix("personal-").removeprefix("source-")
    except (_InputError, OSError, ValueError):
        _error("INVALID_INPUT")
        return 2
    try:
        if operation == "submit":
            submit = (
                reconcile_personal_source_import
                if personal
                else (reconcile_source_import if source_only else reconcile_verified_import)
            )
            result = submit(arguments.api, capability, arguments.key, command_wire, scope)
        else:
            read = (
                get_personal_source_import
                if personal
                else (get_source_import if source_only else get_verified_import)
            )
            result = read(
                arguments.api, capability, getattr(arguments, "import"), command_wire, scope
            )
    except ImportClientError as error:
        _error(error.code, error.outcome_unknown, error.status, error.failure)
        return 1
    try:
        output = result.original_wire
        if operation == "status":
            from uuid import UUID
            from engram.v1.homewalk_demo_pb2 import HomewalkImportPhase
            from engram.v1.homewalk_source_import_pb2 import HomewalkSourceImportPhase

            receipt = result.receipt
            failure = receipt.failure if receipt.HasField("failure") else None
            output = (
                json.dumps(
                    {
                        "import_id": str(UUID(bytes=receipt.import_id)),
                        "phase": (
                            HomewalkSourceImportPhase if source_only else HomewalkImportPhase
                        ).Name(receipt.phase),
                        "receipt_revision": str(receipt.receipt_revision),
                        "counts": {
                            field: len(getattr(receipt, field))
                            for field in (
                                "accepted_event_ids",
                                "verified_evidence_ids",
                                "entity_mappings",
                                "claim_ids",
                                "projection_receipt_ids",
                            )
                            if not source_only
                            or field in ("accepted_event_ids", "verified_evidence_ids")
                        },
                        "failure": None
                        if failure is None
                        else {
                            "code": failure.code,
                            "reason": failure.reason,
                            "retryable": failure.retryable,
                        },
                    },
                    separators=(",", ":"),
                )
                + "\n"
            ).encode("utf-8")
        sys.stdout.buffer.write(output)
        sys.stdout.buffer.flush()
    except OSError:
        # A receipt that cannot reach the caller cannot establish its outcome.
        _error("OUTPUT_UNAVAILABLE", operation == "submit")
        # Avoid a second failed flush during interpreter shutdown.
        with open(os.devnull, "wb") as sink:
            os.dup2(sink.fileno(), sys.stdout.fileno())
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
