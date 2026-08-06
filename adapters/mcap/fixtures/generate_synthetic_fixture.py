#!/usr/bin/env python3
"""Generate Engram's small, policy-neutral synthetic MCAP fixture.

This generator intentionally uses only Python's standard library. It emits the
smallest useful unchunked MCAP shape for contract work: one schema, two
channels, four interleaved messages, a Data End record, and a footer. It does
not implement evidence-range, frame, locator, or EventEnvelope semantics.
"""

from __future__ import annotations

import argparse
from collections.abc import Mapping, Sequence
import hashlib
import json
from pathlib import Path
import struct
import sys
from typing import Any


MAGIC = b"\x89MCAP0\r\n"
FIXTURE_NAME = "synthetic-two-channel.mcap"
RECEIPT_NAME = "synthetic-two-channel.expected.json"
MANIFEST_NAME = "manifest.sha256"
LIBRARY = "engram-m1-005-fixture-generator/1"
UPSTREAM_MCAP_REVISION = "95d0673564eac0b27fd9a8616083fdd47c4c2ec7"

OP_HEADER = 0x01
OP_FOOTER = 0x02
OP_SCHEMA = 0x03
OP_CHANNEL = 0x04
OP_MESSAGE = 0x05
OP_DATA_END = 0x0F

SCHEMA = {
    "id": 1,
    "name": "engram.fixture.RawSample",
    "encoding": "jsonschema",
    "data": {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "additionalProperties": False,
        "properties": {
            "sample": {"type": "integer"},
            "source": {"type": "string"},
        },
        "required": ["sample", "source"],
        "title": "EngramMcapRawSample",
        "type": "object",
    },
}

CHANNELS: tuple[dict[str, Any], ...] = (
    {
        "id": 1,
        "schema_id": 1,
        "topic": "/camera/front/raw",
        "message_encoding": "json",
        "metadata": {
            "frame_id": "camera_front_optical",
            "sensor_kind": "camera",
        },
    },
    {
        "id": 2,
        "schema_id": 1,
        "topic": "/joint_states/raw",
        "message_encoding": "json",
        "metadata": {
            "frame_id": "base_link",
            "sensor_kind": "joint_state",
        },
    },
)

# Physical file order is deliberate: log times are not monotonically sorted,
# two records share one log time, and log/publish time differ on every record.
MESSAGES: tuple[dict[str, Any], ...] = (
    {
        "channel_id": 1,
        "sequence": 10,
        "log_time_ns": 1_700_000_000_000_000_101,
        "publish_time_ns": 1_700_000_000_000_000_001,
        "data": {"sample": 101, "source": "camera"},
    },
    {
        "channel_id": 2,
        "sequence": 20,
        "log_time_ns": 1_700_000_000_000_000_050,
        "publish_time_ns": 1_700_000_000_000_000_200,
        "data": {"sample": 200, "source": "joint"},
    },
    {
        "channel_id": 1,
        "sequence": 11,
        "log_time_ns": 1_700_000_000_000_000_101,
        "publish_time_ns": 1_700_000_000_000_000_102,
        "data": {"sample": 102, "source": "camera"},
    },
    {
        "channel_id": 2,
        "sequence": 21,
        "log_time_ns": 1_700_000_000_000_000_300,
        "publish_time_ns": 1_700_000_000_000_000_250,
        "data": {"sample": 201, "source": "joint"},
    },
)


def _u16(value: int) -> bytes:
    return struct.pack("<H", value)


def _u32(value: int) -> bytes:
    return struct.pack("<I", value)


def _u64(value: int) -> bytes:
    return struct.pack("<Q", value)


def _string(value: str) -> bytes:
    encoded = value.encode("utf-8")
    return _u32(len(encoded)) + encoded


def _bytes_u32(value: bytes) -> bytes:
    return _u32(len(value)) + value


def _string_map(values: Mapping[str, str]) -> bytes:
    entries = b"".join(_string(key) + _string(values[key]) for key in sorted(values))
    return _u32(len(entries)) + entries


def _record(opcode: int, content: bytes) -> bytes:
    return bytes((opcode,)) + _u64(len(content)) + content


def _canonical_json_bytes(value: Any) -> bytes:
    return json.dumps(value, ensure_ascii=True, separators=(",", ":"), sort_keys=True).encode(
        "utf-8"
    )


def _sha256(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def build_fixture() -> tuple[bytes, dict[str, Any]]:
    """Return deterministic MCAP bytes and their MCAP-native raw facts."""

    parts: list[bytes] = [MAGIC]
    record_table: list[dict[str, Any]] = []
    message_facts: list[dict[str, Any]] = []
    offset = len(MAGIC)

    def append_record(opcode: int, content: bytes) -> int:
        nonlocal offset
        encoded = _record(opcode, content)
        record_offset = offset
        parts.append(encoded)
        record_table.append(
            {
                "content_length": len(content),
                "offset": record_offset,
                "opcode": f"0x{opcode:02x}",
                "record_length": len(encoded),
            }
        )
        offset += len(encoded)
        return record_offset

    header_content = _string("") + _string(LIBRARY)
    append_record(OP_HEADER, header_content)

    schema_data = _canonical_json_bytes(SCHEMA["data"])
    schema_content = (
        _u16(SCHEMA["id"])
        + _string(SCHEMA["name"])
        + _string(SCHEMA["encoding"])
        + _bytes_u32(schema_data)
    )
    append_record(OP_SCHEMA, schema_content)

    channel_facts: list[dict[str, Any]] = []
    channel_by_id: dict[int, dict[str, Any]] = {}
    for definition_order, channel in enumerate(CHANNELS):
        channel_content = (
            _u16(channel["id"])
            + _u16(channel["schema_id"])
            + _string(channel["topic"])
            + _string(channel["message_encoding"])
            + _string_map(channel["metadata"])
        )
        record_offset = append_record(OP_CHANNEL, channel_content)
        fact = {
            "definition_order": definition_order,
            "id": channel["id"],
            "message_encoding": channel["message_encoding"],
            "metadata": dict(sorted(channel["metadata"].items())),
            "record_offset": record_offset,
            "schema_id": channel["schema_id"],
            "topic": channel["topic"],
        }
        channel_facts.append(fact)
        channel_by_id[channel["id"]] = fact

    for file_order, message in enumerate(MESSAGES):
        data = _canonical_json_bytes(message["data"])
        message_content = (
            _u16(message["channel_id"])
            + _u32(message["sequence"])
            + _u64(message["log_time_ns"])
            + _u64(message["publish_time_ns"])
            + data
        )
        record_offset = append_record(OP_MESSAGE, message_content)
        channel = channel_by_id[message["channel_id"]]
        message_facts.append(
            {
                "channel_id": message["channel_id"],
                "data_hex": data.hex(),
                "data_sha256": _sha256(data),
                "file_order": file_order,
                "log_time_ns": str(message["log_time_ns"]),
                "publish_time_ns": str(message["publish_time_ns"]),
                "record_offset": record_offset,
                "sequence": message["sequence"],
                "topic": channel["topic"],
            }
        )

    data_end_offset = append_record(OP_DATA_END, _u32(0))
    footer_offset = append_record(OP_FOOTER, _u64(0) + _u64(0) + _u32(0))
    parts.append(MAGIC)

    fixture = b"".join(parts)
    raw_facts = {
        "channels_definition_order": channel_facts,
        "data_end": {
            "data_section_crc32": 0,
            "record_offset": data_end_offset,
        },
        "footer": {
            "record_offset": footer_offset,
            "summary_crc32": 0,
            "summary_offset_start": 0,
            "summary_start": 0,
        },
        "format_major_version": 0,
        "header": {"library": LIBRARY, "profile": ""},
        "magic_hex": MAGIC.hex(),
        "messages_file_order": message_facts,
        "record_table": record_table,
        "schemas_definition_order": [
            {
                "data_hex": schema_data.hex(),
                "data_sha256": _sha256(schema_data),
                "encoding": SCHEMA["encoding"],
                "id": SCHEMA["id"],
                "name": SCHEMA["name"],
            }
        ],
    }
    return fixture, raw_facts


def _receipt(fixture: bytes, raw_facts: dict[str, Any]) -> bytes:
    generator_bytes = Path(__file__).read_bytes()
    value = {
        "artifact": {
            "byte_size": len(fixture),
            "path": FIXTURE_NAME,
            "sha256": _sha256(fixture),
        },
        "fixture_profile": "engram-m1-005-policy-neutral-raw-facts-v1",
        "license_and_redistribution": {
            "applies_to": [
                "adapters/mcap/fixtures/generate_synthetic_fixture.py",
                "adapters/mcap/fixtures/synthetic-two-channel.expected.json",
                "adapters/mcap/fixtures/synthetic-two-channel.mcap",
                "tests/mcap_fixture_contracts.py",
            ],
            "contains_third_party_bytes_or_data": False,
            "copyright": "Copyright 2026 Engram contributors",
            "license_file": "LICENSE",
            "notice_file": "NOTICE",
            "origin": (
                "original Engram-authored generator, synthetic definitions, receipt, and tests"
            ),
            "redistribution_terms": (
                "Use, modification, and redistribution are permitted under Apache-2.0 "
                "subject to the repository LICENSE and NOTICE, including retaining "
                "applicable notices and marking modified files."
            ),
            "spdx": "Apache-2.0",
        },
        "mcap_raw_facts": raw_facts,
        "normative_semantics": "none; EMP-RFC proposed-m1-005 remains unaccepted",
        "receipt_contract": {
            "exact_uint64_nanosecond_fields": {
                "encoding": "uint64-decimal-string",
                "json_type": "string",
                "paths": [
                    "mcap_raw_facts.messages_file_order[].log_time_ns",
                    "mcap_raw_facts.messages_file_order[].publish_time_ns",
                ],
                "scope": "fixture raw-facts receipt only",
            }
        },
        "provenance": {
            "contains_real_world_data": False,
            "generated_at_runtime": False,
            "generator": Path(__file__).name,
            "generator_sha256": _sha256(generator_bytes),
            "kind": "fully synthetic",
            "source_access_date": "2026-08-05",
            "upstream_fixture_bytes_copied": False,
            "upstream_mcap_repository": "https://github.com/foxglove/mcap",
            "upstream_mcap_revision": UPSTREAM_MCAP_REVISION,
            "upstream_specification": "https://mcap.dev/spec",
        },
        "semantic_exclusions": [
            "EventEnvelope evidence selector mapping",
            "log_time versus publish_time selection policy",
            "time-range boundary policy",
            "frame-range meaning",
            "durable local or S3 locator syntax",
            "presigned URL persistence or refresh behavior",
        ],
    }
    return json.dumps(value, indent=2, sort_keys=True).encode("utf-8") + b"\n"


def expected_outputs() -> dict[str, bytes]:
    fixture, raw_facts = build_fixture()
    receipt = _receipt(fixture, raw_facts)
    manifest = (f"{_sha256(fixture)}  {FIXTURE_NAME}\n{_sha256(receipt)}  {RECEIPT_NAME}\n").encode(
        "ascii"
    )
    return {
        FIXTURE_NAME: fixture,
        RECEIPT_NAME: receipt,
        MANIFEST_NAME: manifest,
    }


def write_outputs(output_directory: Path) -> None:
    output_directory.mkdir(parents=True, exist_ok=True)
    for name, content in expected_outputs().items():
        (output_directory / name).write_bytes(content)


def check_outputs(output_directory: Path) -> list[str]:
    failures: list[str] = []
    for name, expected in expected_outputs().items():
        path = output_directory / name
        if not path.is_file():
            failures.append(f"missing generated output: {path}")
            continue
        actual = path.read_bytes()
        if actual != expected:
            failures.append(
                f"generated output drift: {path} "
                f"(expected sha256={_sha256(expected)}, actual sha256={_sha256(actual)})"
            )
    return failures


def _parse_arguments(arguments: Sequence[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="compare generated bytes with committed outputs without writing",
    )
    parser.add_argument(
        "--output-directory",
        type=Path,
        default=Path(__file__).resolve().parent,
        help="directory for the fixture, expected receipt, and manifest",
    )
    return parser.parse_args(arguments)


def main(arguments: Sequence[str] | None = None) -> int:
    options = _parse_arguments(sys.argv[1:] if arguments is None else arguments)
    output_directory = options.output_directory.resolve()
    if options.check:
        failures = check_outputs(output_directory)
        if failures:
            for failure in failures:
                print(failure, file=sys.stderr)
            return 1
        print(f"MCAP fixture generation is byte-idempotent: {output_directory}")
        return 0

    write_outputs(output_directory)
    print(f"Generated policy-neutral MCAP fixture outputs: {output_directory}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
