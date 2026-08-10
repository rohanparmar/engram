#!/usr/bin/env python3
"""Contract tests for the policy-neutral synthetic M1-005 MCAP fixture."""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import types
import unittest
from typing import Any


ROOT = Path(__file__).resolve().parents[1]
FIXTURE_DIRECTORY = ROOT / "adapters" / "mcap" / "fixtures"
GENERATOR_PATH = FIXTURE_DIRECTORY / "generate_synthetic_fixture.py"
FIXTURE_PATH = FIXTURE_DIRECTORY / "synthetic-two-channel.mcap"
RECEIPT_PATH = FIXTURE_DIRECTORY / "synthetic-two-channel.expected.json"
MANIFEST_PATH = FIXTURE_DIRECTORY / "manifest.sha256"

MAGIC = b"\x89MCAP0\r\n"
MAX_HARNESS_FIXTURE_BYTES = 1024 * 1024
MAX_HARNESS_RECORD_BYTES = 64 * 1024
EXACT_UINT64_NANOSECOND_FIELDS = ("log_time_ns", "publish_time_ns")
EXACT_UINT64_NANOSECOND_PATHS = [
    f"mcap_raw_facts.messages_file_order[].{field}" for field in EXACT_UINT64_NANOSECOND_FIELDS
]


class FixtureFormatError(ValueError):
    """The test fixture is not in the deliberately small supported shape."""


@dataclass
class Cursor:
    data: bytes
    position: int = 0

    def take(self, length: int) -> bytes:
        if length < 0 or self.position + length > len(self.data):
            raise FixtureFormatError("length-prefixed value exceeds record boundary")
        value = self.data[self.position : self.position + length]
        self.position += length
        return value

    def u16(self) -> int:
        return struct.unpack("<H", self.take(2))[0]

    def u32(self) -> int:
        return struct.unpack("<I", self.take(4))[0]

    def u64(self) -> int:
        return struct.unpack("<Q", self.take(8))[0]

    def string(self) -> str:
        try:
            return self.take(self.u32()).decode("utf-8")
        except UnicodeDecodeError as error:
            raise FixtureFormatError("string is not valid UTF-8") from error

    def bytes_u32(self) -> bytes:
        return self.take(self.u32())

    def string_map(self) -> dict[str, str]:
        nested = Cursor(self.take(self.u32()))
        values: dict[str, str] = {}
        while nested.position < len(nested.data):
            key = nested.string()
            if key in values:
                raise FixtureFormatError("map contains a duplicate key")
            values[key] = nested.string()
        nested.finish()
        return values

    def remainder(self) -> bytes:
        return self.take(len(self.data) - self.position)

    def finish(self) -> None:
        if self.position != len(self.data):
            raise FixtureFormatError("record has unexpected trailing bytes")


def _sha256(value: bytes) -> str:
    return hashlib.sha256(value).hexdigest()


def _load_generator() -> types.ModuleType:
    specification = importlib.util.spec_from_file_location(
        "engram_mcap_fixture_generator", GENERATOR_PATH
    )
    if specification is None or specification.loader is None:
        raise RuntimeError(f"cannot import fixture generator: {GENERATOR_PATH}")
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)
    return module


def parse_policy_neutral_fixture(data: bytes) -> dict[str, Any]:
    """Independently parse the committed, unchunked fixture profile.

    The size limits here protect this test harness. They are not proposed M1-005
    runtime limits and must not be copied into product code as policy.
    """

    if len(data) > MAX_HARNESS_FIXTURE_BYTES:
        raise FixtureFormatError("fixture exceeds the test-harness byte limit")
    if len(data) < len(MAGIC) * 2 or not data.startswith(MAGIC) or not data.endswith(MAGIC):
        raise FixtureFormatError("missing leading or trailing MCAP magic")

    position = len(MAGIC)
    records_end = len(data) - len(MAGIC)
    record_table: list[dict[str, Any]] = []
    schemas: dict[int, dict[str, Any]] = {}
    channels: dict[int, dict[str, Any]] = {}
    messages: list[dict[str, Any]] = []
    header: dict[str, Any] | None = None
    data_end: dict[str, Any] | None = None
    footer: dict[str, Any] | None = None
    seen_opcodes: list[int] = []

    while position < records_end:
        record_offset = position
        if records_end - position < 9:
            raise FixtureFormatError("truncated record header")
        opcode = data[position]
        content_length = struct.unpack_from("<Q", data, position + 1)[0]
        if opcode == 0:
            raise FixtureFormatError("zero is not a valid MCAP opcode")
        if content_length > MAX_HARNESS_RECORD_BYTES:
            raise FixtureFormatError("record exceeds the test-harness byte limit")
        content_start = position + 9
        content_end = content_start + content_length
        if content_end > records_end:
            raise FixtureFormatError("record content exceeds the file boundary")
        content = data[content_start:content_end]
        position = content_end
        seen_opcodes.append(opcode)
        record_table.append(
            {
                "content_length": content_length,
                "offset": record_offset,
                "opcode": f"0x{opcode:02x}",
                "record_length": content_length + 9,
            }
        )
        cursor = Cursor(content)

        if opcode == 0x01:
            if header is not None or len(seen_opcodes) != 1:
                raise FixtureFormatError("Header must be the first and only Header record")
            header = {"profile": cursor.string(), "library": cursor.string()}
            cursor.finish()
        elif opcode == 0x03:
            schema_id = cursor.u16()
            if schema_id == 0 or schema_id in schemas:
                raise FixtureFormatError("Schema ID must be unique and nonzero")
            name = cursor.string()
            encoding = cursor.string()
            schema_data = cursor.bytes_u32()
            cursor.finish()
            schemas[schema_id] = {
                "data_hex": schema_data.hex(),
                "data_sha256": _sha256(schema_data),
                "encoding": encoding,
                "id": schema_id,
                "name": name,
            }
        elif opcode == 0x04:
            channel_id = cursor.u16()
            schema_id = cursor.u16()
            if channel_id in channels:
                raise FixtureFormatError("Channel ID must be unique in this fixture profile")
            if schema_id != 0 and schema_id not in schemas:
                raise FixtureFormatError("Channel references an undefined Schema")
            topic = cursor.string()
            encoding = cursor.string()
            metadata = cursor.string_map()
            cursor.finish()
            channels[channel_id] = {
                "definition_order": len(channels),
                "id": channel_id,
                "message_encoding": encoding,
                "metadata": metadata,
                "record_offset": record_offset,
                "schema_id": schema_id,
                "topic": topic,
            }
        elif opcode == 0x05:
            channel_id = cursor.u16()
            sequence = cursor.u32()
            log_time_ns = cursor.u64()
            publish_time_ns = cursor.u64()
            message_data = cursor.remainder()
            cursor.finish()
            channel = channels.get(channel_id)
            if channel is None:
                raise FixtureFormatError("Message references an undefined Channel")
            try:
                decoded = json.loads(message_data)
            except (UnicodeDecodeError, json.JSONDecodeError) as error:
                raise FixtureFormatError("fixture JSON message is malformed") from error
            if not isinstance(decoded, dict):
                raise FixtureFormatError("fixture JSON message must be an object")
            messages.append(
                {
                    "channel_id": channel_id,
                    "data_hex": message_data.hex(),
                    "data_sha256": _sha256(message_data),
                    "file_order": len(messages),
                    "log_time_ns": str(log_time_ns),
                    "publish_time_ns": str(publish_time_ns),
                    "record_offset": record_offset,
                    "sequence": sequence,
                    "topic": channel["topic"],
                }
            )
        elif opcode == 0x0F:
            if data_end is not None:
                raise FixtureFormatError("fixture has multiple Data End records")
            data_end = {
                "data_section_crc32": cursor.u32(),
                "record_offset": record_offset,
            }
            cursor.finish()
        elif opcode == 0x02:
            if footer is not None:
                raise FixtureFormatError("fixture has multiple Footer records")
            footer = {
                "record_offset": record_offset,
                "summary_start": cursor.u64(),
                "summary_offset_start": cursor.u64(),
                "summary_crc32": cursor.u32(),
            }
            cursor.finish()
            if position != records_end:
                raise FixtureFormatError("Footer must be the final record")
        else:
            raise FixtureFormatError(f"unsupported opcode in small fixture profile: 0x{opcode:02x}")

    if header is None or data_end is None or footer is None:
        raise FixtureFormatError("fixture is missing Header, Data End, or Footer")
    if seen_opcodes[-2:] != [0x0F, 0x02]:
        raise FixtureFormatError("Data End and Footer must close the fixture")
    if footer["summary_start"] != 0 or footer["summary_offset_start"] != 0:
        raise FixtureFormatError("small fixture profile must not claim a summary section")

    return {
        "channels_definition_order": list(channels.values()),
        "data_end": data_end,
        "footer": footer,
        "format_major_version": 0,
        "header": header,
        "magic_hex": MAGIC.hex(),
        "messages_file_order": messages,
        "record_table": record_table,
        "schemas_definition_order": list(schemas.values()),
    }


def _manifest_entries(content: str) -> dict[str, str]:
    entries: dict[str, str] = {}
    for line in content.splitlines():
        try:
            digest, name = line.split("  ", 1)
        except ValueError as error:
            raise AssertionError(f"malformed manifest line: {line!r}") from error
        if len(digest) != 64 or any(character not in "0123456789abcdef" for character in digest):
            raise AssertionError(f"malformed SHA-256 digest: {digest!r}")
        if Path(name).name != name or name in entries:
            raise AssertionError(f"unsafe or duplicate manifest name: {name!r}")
        entries[name] = digest
    return entries


class McapFixtureContractsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.generator = _load_generator()
        cls.fixture = FIXTURE_PATH.read_bytes()
        cls.receipt = json.loads(RECEIPT_PATH.read_text(encoding="utf-8"))

    def test_committed_outputs_are_byte_idempotent(self) -> None:
        self.assertEqual(self.generator.check_outputs(FIXTURE_DIRECTORY), [])
        with tempfile.TemporaryDirectory(prefix="engram-mcap-fixture-") as temporary:
            output_directory = Path(temporary)
            self.generator.write_outputs(output_directory)
            first = {path.name: path.read_bytes() for path in sorted(output_directory.iterdir())}
            self.generator.write_outputs(output_directory)
            second = {path.name: path.read_bytes() for path in sorted(output_directory.iterdir())}
            self.assertEqual(first, second)
            for name, content in first.items():
                self.assertEqual(content, (FIXTURE_DIRECTORY / name).read_bytes())

    def test_manifest_binds_fixture_and_raw_facts_receipt(self) -> None:
        entries = _manifest_entries(MANIFEST_PATH.read_text(encoding="ascii"))
        self.assertEqual(
            set(entries),
            {"synthetic-two-channel.mcap", "synthetic-two-channel.expected.json"},
        )
        for name, expected_digest in entries.items():
            self.assertEqual(_sha256((FIXTURE_DIRECTORY / name).read_bytes()), expected_digest)
        self.assertEqual(self.receipt["artifact"]["sha256"], _sha256(self.fixture))
        self.assertEqual(self.receipt["artifact"]["byte_size"], len(self.fixture))
        self.assertEqual(
            self.receipt["provenance"]["generator_sha256"],
            _sha256(GENERATOR_PATH.read_bytes()),
        )

    def test_receipt_declares_original_generation_license_and_redistribution(self) -> None:
        terms = self.receipt["license_and_redistribution"]
        self.assertEqual(terms["spdx"], "Apache-2.0")
        self.assertEqual(terms["license_file"], "LICENSE")
        self.assertEqual(terms["notice_file"], "NOTICE")
        self.assertEqual(
            set(terms["applies_to"]),
            {
                "adapters/mcap/fixtures/generate_synthetic_fixture.py",
                "adapters/mcap/fixtures/synthetic-two-channel.expected.json",
                "adapters/mcap/fixtures/synthetic-two-channel.mcap",
                "tests/mcap_fixture_contracts.py",
            },
        )
        self.assertEqual(
            terms["origin"],
            "original Engram-authored generator, synthetic definitions, receipt, and tests",
        )
        self.assertFalse(terms["contains_third_party_bytes_or_data"])
        self.assertTrue((ROOT / terms["license_file"]).is_file())
        self.assertTrue((ROOT / terms["notice_file"]).is_file())

    def test_independent_parser_matches_expected_raw_facts(self) -> None:
        parsed = parse_policy_neutral_fixture(self.fixture)
        self.assertEqual(parsed, self.receipt["mcap_raw_facts"])
        self.assertEqual(
            [entry["opcode"] for entry in parsed["record_table"]],
            ["0x01", "0x03", "0x04", "0x04", "0x05", "0x05", "0x05", "0x05", "0x0f", "0x02"],
        )

    def test_fixture_preserves_both_timestamps_and_physical_order(self) -> None:
        messages = self.receipt["mcap_raw_facts"]["messages_file_order"]
        log_times = [int(message["log_time_ns"]) for message in messages]
        self.assertNotEqual(log_times, sorted(log_times))
        self.assertEqual(log_times[0], log_times[2])
        self.assertEqual([message["file_order"] for message in messages], list(range(4)))
        self.assertTrue(
            all(
                int(message["log_time_ns"]) != int(message["publish_time_ns"])
                for message in messages
            )
        )
        self.assertTrue(any(int(message["log_time_ns"]) % 1_000 != 0 for message in messages))
        self.assertEqual(self.receipt["normative_semantics"].split(";", 1)[0], "none")
        self.assertIn(
            "EventEnvelope evidence selector mapping", self.receipt["semantic_exclusions"]
        )

    def test_exact_uint64_nanoseconds_survive_stock_javascript_json_parse(self) -> None:
        contract = self.receipt["receipt_contract"]["exact_uint64_nanosecond_fields"]
        self.assertEqual(contract["encoding"], "uint64-decimal-string")
        self.assertEqual(contract["json_type"], "string")
        self.assertEqual(contract["paths"], EXACT_UINT64_NANOSECOND_PATHS)
        self.assertEqual(contract["scope"], "fixture raw-facts receipt only")

        messages = self.receipt["mcap_raw_facts"]["messages_file_order"]
        for message in messages:
            for field in EXACT_UINT64_NANOSECOND_FIELDS:
                value = message[field]
                self.assertIs(type(value), str)
                self.assertRegex(value, r"^(0|[1-9][0-9]*)$")
                self.assertLessEqual(int(value), 2**64 - 1)

        node = shutil.which("node")
        if node is None:
            self.skipTest("stock Node.js unavailable; receipt type/shape proof passed")

        javascript = r"""
const fs = require("node:fs");
const receipt = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
const messages = receipt.mcap_raw_facts.messages_file_order;
const fields = ["log_time_ns", "publish_time_ns"];
for (const message of messages) {
  for (const field of fields) {
    const value = message[field];
    if (typeof value !== "string" || !/^(0|[1-9][0-9]*)$/.test(value)) {
      throw new Error(`${field} is not a canonical decimal string`);
    }
    if (BigInt(value) < 0n || BigInt(value) > 18446744073709551615n) {
      throw new Error(`${field} is outside uint64`);
    }
  }
}
const adjacentLeft = messages[0].log_time_ns;
const adjacentRight = messages[2].publish_time_ns;
if (adjacentLeft === adjacentRight || BigInt(adjacentRight) - BigInt(adjacentLeft) !== 1n) {
  throw new Error("adjacent nanoseconds were not preserved distinctly");
}
"""
        completed = subprocess.run(
            [node, "-e", javascript, str(RECEIPT_PATH)],
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_truncation_and_oversized_record_fail_closed(self) -> None:
        with self.assertRaisesRegex(FixtureFormatError, "magic"):
            parse_policy_neutral_fixture(self.fixture[:-1])

        malformed = bytearray(self.fixture)
        malformed[len(MAGIC) + 1 : len(MAGIC) + 9] = struct.pack("<Q", MAX_HARNESS_RECORD_BYTES + 1)
        with self.assertRaisesRegex(FixtureFormatError, "record exceeds"):
            parse_policy_neutral_fixture(bytes(malformed))

    def test_undefined_channel_fails_closed(self) -> None:
        first_message = self.receipt["mcap_raw_facts"]["messages_file_order"][0]
        malformed = bytearray(self.fixture)
        message_content_offset = first_message["record_offset"] + 9
        malformed[message_content_offset : message_content_offset + 2] = struct.pack("<H", 99)
        with self.assertRaisesRegex(FixtureFormatError, "undefined Channel"):
            parse_policy_neutral_fixture(bytes(malformed))

    def test_shape_preserving_payload_corruption_changes_content_identity(self) -> None:
        first_message = self.receipt["mcap_raw_facts"]["messages_file_order"][0]
        malformed = bytearray(self.fixture)
        data_offset = first_message["record_offset"] + 9 + 2 + 4 + 8 + 8
        original_data = bytes.fromhex(first_message["data_hex"])
        digit_offset = original_data.index(b"101")
        malformed[data_offset + digit_offset] = ord("9")
        malformed_bytes = bytes(malformed)

        parsed = parse_policy_neutral_fixture(malformed_bytes)
        self.assertNotEqual(parsed, self.receipt["mcap_raw_facts"])
        self.assertNotEqual(_sha256(malformed_bytes), self.receipt["artifact"]["sha256"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
