#!/usr/bin/env python3
"""Reference construction and runtime checks for the accepted draft golden event."""

from __future__ import annotations

import argparse
import hashlib
import hmac
import json
import math
import struct
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Final

from blake3 import blake3
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)
from google.protobuf import json_format
from google.protobuf.message import DecodeError, Message


REPO_ROOT = Path(__file__).resolve().parents[3]
GEN_PYTHON = REPO_ROOT / "gen" / "python"
if str(GEN_PYTHON) not in sys.path:
    sys.path.insert(0, str(GEN_PYTHON))

from engram.v1 import common_pb2, event_pb2  # noqa: E402


PROFILE: Final = "engram-golden-event-v1"
HASH_DOMAIN: Final = b"ENGRAM\x00GOLDEN_EVENT_HASH\x00V1\x00"
SIGNATURE_DOMAIN: Final = b"ENGRAM\x00GOLDEN_EVENT_SIGNATURE\x00V1\x00"
PAYLOAD_TYPE_URL: Final = "type.googleapis.com/engram.v1.EvidenceObject"
SIGNATURE_ALGORITHM: Final = "Ed25519"

# RFC 8032 section 7.1, TEST 1. This is a public interoperability vector, not a secret.
PUBLIC_TEST_SEED: Final = bytes.fromhex(
    "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"
)
PUBLIC_TEST_PUBLIC_KEY: Final = bytes.fromhex(
    "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
)
RFC8032_EMPTY_SIGNATURE: Final = bytes.fromhex(
    "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"
    "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
)
BLAKE3_EMPTY_HASH: Final = bytes.fromhex(
    "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
)

EVENT_ID: Final = bytes.fromhex("01989abc000070008000000000000001")
TENANT_ID: Final = bytes.fromhex("01989abc000070008000000000000002")
SITE_ID: Final = bytes.fromhex("01989abc000070008000000000000003")
SOURCE_ACTOR_ID: Final = bytes.fromhex("01989abc000070008000000000000004")
ROBOT_ID: Final = bytes.fromhex("01989abc000070008000000000000005")
ROBOT_BOOT_ID: Final = bytes.fromhex("01989abc000070008000000000000006")
CAUSAL_PARENT_IDS: Final = (
    bytes.fromhex("01989abc000070008000000000000007"),
    bytes.fromhex("01989abc000070008000000000000008"),
)
EVIDENCE_IDS: Final = (
    bytes.fromhex("01989abc000070008000000000000009"),
    bytes.fromhex("01989abc00007000800000000000000a"),
)
KEY_REFERENCE: Final = bytes.fromhex("01989abc00007000800000000000000b")
TRACE_ID: Final = bytes.fromhex("102132435465768798a9bacbdcedfe0f")
PAYLOAD_SHA256: Final = bytes(range(32))

SOURCE_SEQUENCE: Final = 9_007_199_254_740_993
PAYLOAD_BYTE_SIZE: Final = 9_007_199_254_740_995
OBSERVED_SECONDS: Final = 1_785_853_800
OBSERVED_NANOS: Final = 123_456_789
RECORDED_SECONDS: Final = 1_785_853_802
RECORDED_NANOS: Final = 223_456_789
SIGNED_SECONDS: Final = RECORDED_SECONDS
SIGNED_NANOS: Final = RECORDED_NANOS
HLC_PHYSICAL_TIME_MS: Final = 1_785_853_800_123
KEY_ID: Final = blake3(PUBLIC_TEST_PUBLIC_KEY).digest(length=32)[:16]


class VerificationError(RuntimeError):
    """Typed verification failure with a stable conformance reason code."""

    def __init__(self, code: str, detail: str = "") -> None:
        super().__init__(f"{code}: {detail}" if detail else code)
        self.code = code


@dataclass(frozen=True)
class LosslessEnvelope:
    """Immutable raw forwarding boundary paired with a detached typed view.

    The typed view is returned as a fresh parse so callers cannot mutate the
    wrapper's internal view. Any semantic mutation invalidates the right to use
    ``forward_bytes`` and requires decode, validation, hashing, and signing with
    a schema that understands every field.
    """

    _wire: bytes

    @classmethod
    def parse(cls, wire: bytes) -> "LosslessEnvelope":
        message = event_pb2.EventEnvelope()
        try:
            message.ParseFromString(wire)
        except DecodeError as error:
            raise VerificationError("DECODE_ERROR", str(error)) from error
        return cls(bytes(wire))

    def typed_view(self) -> event_pb2.EventEnvelope:
        message = event_pb2.EventEnvelope()
        message.ParseFromString(self._wire)
        return message

    def forward_bytes(self) -> bytes:
        return bytes(self._wire)


def _timestamp(message: Message, seconds: int, nanos: int) -> None:
    message.seconds = seconds
    message.nanos = nanos


def deterministic(message: Message) -> bytes:
    return message.SerializeToString(deterministic=True)


def construct_unsigned_event() -> event_pb2.EventEnvelope:
    payload = event_pb2.EvidenceObject(
        evidence_id=EVIDENCE_IDS[0],
        site_id=SITE_ID,
        kind=event_pb2.EVIDENCE_KIND_IMAGE,
        uri="mcap://site-fixture/camera/front/000042",
        mime_type="image/jpeg",
        byte_size=PAYLOAD_BYTE_SIZE,
        sha256=PAYLOAD_SHA256,
        encrypted=True,
        key_reference=KEY_REFERENCE,
        retention_class=common_pb2.RETENTION_CLASS_TASK_WINDOW,
        privacy_class=common_pb2.PRIVACY_CLASS_SENSITIVE_PERSONAL,
        source_actor_id=SOURCE_ACTOR_ID,
    )
    _timestamp(payload.created_at, OBSERVED_SECONDS, OBSERVED_NANOS)

    event = event_pb2.EventEnvelope(
        event_id=EVENT_ID,
        tenant_id=TENANT_ID,
        site_id=SITE_ID,
        source_actor_id=SOURCE_ACTOR_ID,
        robot_id=ROBOT_ID,
        robot_boot_id=ROBOT_BOOT_ID,
        source_sequence=SOURCE_SEQUENCE,
        clock_uncertainty_ms=37,
        event_type="engram.evidence.image.observed",
        schema_version="draft-0001",
        causal_parent_ids=CAUSAL_PARENT_IDS,
        trace_id=TRACE_ID,
        privacy_class=common_pb2.PRIVACY_CLASS_SENSITIVE_PERSONAL,
        retention_class=common_pb2.RETENTION_CLASS_TASK_WINDOW,
    )
    _timestamp(event.observed_at, OBSERVED_SECONDS, OBSERVED_NANOS)
    _timestamp(event.recorded_at, RECORDED_SECONDS, RECORDED_NANOS)
    event.hlc.physical_time_ms = HLC_PHYSICAL_TIME_MS
    event.hlc.logical_counter = 7
    event.hlc.node_id = b"edge-a"
    event.hlc.source_clock_uncertainty_ms = 37
    event.payload.type_url = PAYLOAD_TYPE_URL
    event.payload.value = deterministic(payload)

    first = event.evidence_refs.add(evidence_id=EVIDENCE_IDS[0])
    _timestamp(first.start_time, OBSERVED_SECONDS, OBSERVED_NANOS)
    _timestamp(first.end_time, OBSERVED_SECONDS + 1, OBSERVED_NANOS)
    first.frame_start = 0
    first.frame_end = 42
    first.region_2d.x = 0.125
    first.region_2d.y = 0.25
    first.region_2d.width = 0.5
    first.region_2d.height = 0.375
    first.coordinate_frame = "camera_front_optical"
    first.channel_or_topic = "/camera/front/image_raw"

    second = event.evidence_refs.add(evidence_id=EVIDENCE_IDS[1])
    _timestamp(second.start_time, OBSERVED_SECONDS, 100_000_000)
    _timestamp(second.end_time, OBSERVED_SECONDS + 2, 100_000_000)
    second.coordinate_frame = "microphone_front"
    second.channel_or_topic = "/microphone/front/audio"
    second.transcript_span = "sample:1200-1840"
    return event


def canonical_content(event: event_pb2.EventEnvelope) -> bytes:
    content = event_pb2.EventEnvelope()
    content.CopyFrom(event)
    content.ClearField("content_hash")
    content.ClearField("signature")
    return deterministic(content)


def hash_preimage(content: bytes) -> bytes:
    return HASH_DOMAIN + struct.pack(">Q", len(content)) + content


def compute_content_hash(event: event_pb2.EventEnvelope) -> bytes:
    return blake3(hash_preimage(canonical_content(event))).digest(length=32)


def signature_preimage(event: event_pb2.EventEnvelope) -> bytes:
    if not event.HasField("signature") or not event.signature.HasField("signed_at"):
        raise VerificationError(
            "SIGNATURE_METADATA_INVALID", "signature and signed_at are required"
        )
    algorithm = event.signature.algorithm.encode("utf-8")
    key_id = bytes(event.signature.key_id)
    content_hash = bytes(event.content_hash)
    if len(content_hash) != 32:
        raise VerificationError("HASH_LENGTH_INVALID", "content_hash must be 32 bytes")
    return b"".join(
        (
            SIGNATURE_DOMAIN,
            struct.pack(">I", len(content_hash)),
            content_hash,
            struct.pack(">I", len(algorithm)),
            algorithm,
            struct.pack(">I", len(key_id)),
            key_id,
            struct.pack(">qI", event.signature.signed_at.seconds, event.signature.signed_at.nanos),
        )
    )


def construct_signed_event() -> event_pb2.EventEnvelope:
    event = construct_unsigned_event()
    event.content_hash = compute_content_hash(event)
    event.signature.algorithm = SIGNATURE_ALGORITHM
    event.signature.key_id = KEY_ID
    _timestamp(event.signature.signed_at, SIGNED_SECONDS, SIGNED_NANOS)
    private_key = Ed25519PrivateKey.from_private_bytes(PUBLIC_TEST_SEED)
    event.signature.value = private_key.sign(signature_preimage(event))
    return event


def _known_only(message: Message) -> bytes:
    clean = type(message)()
    clean.CopyFrom(message)
    clean.DiscardUnknownFields()
    return deterministic(clean)


def decode_payload(event: event_pb2.EventEnvelope) -> event_pb2.EvidenceObject:
    if not event.HasField("payload") or event.payload.type_url != PAYLOAD_TYPE_URL:
        raise VerificationError("UNSUPPORTED_PAYLOAD", "golden profile requires EvidenceObject Any")
    payload = event_pb2.EvidenceObject()
    try:
        payload.ParseFromString(event.payload.value)
    except DecodeError as error:
        raise VerificationError("PAYLOAD_DECODE_ERROR", str(error)) from error
    if _known_only(payload) != event.payload.value:
        raise VerificationError(
            "NON_CANONICAL_OR_UNKNOWN_FIELDS", "Any payload is unknown-bearing or noncanonical"
        )
    if payload.HasField("metadata"):
        raise VerificationError("PROFILE_VIOLATION", "Struct metadata is forbidden in this profile")
    return payload


def validate_evidence_reference(reference: common_pb2.EvidenceReference) -> None:
    if reference.HasField("metadata"):
        raise VerificationError("PROFILE_VIOLATION", "Struct metadata is forbidden")
    geometry_values: list[tuple[float, ...]] = []
    if reference.HasField("region_2d"):
        geometry_values.append(
            (
                reference.region_2d.x,
                reference.region_2d.y,
                reference.region_2d.width,
                reference.region_2d.height,
            )
        )
    if reference.HasField("region_3d"):
        geometry_values.append(
            (
                reference.region_3d.min_x_m,
                reference.region_3d.min_y_m,
                reference.region_3d.min_z_m,
                reference.region_3d.max_x_m,
                reference.region_3d.max_y_m,
                reference.region_3d.max_z_m,
            )
        )
    if any(not all(math.isfinite(value) for value in values) for values in geometry_values):
        raise VerificationError("PROFILE_VIOLATION", "non-finite geometry is forbidden")


def parse_and_validate_wire(wire: bytes) -> event_pb2.EventEnvelope:
    event = event_pb2.EventEnvelope()
    try:
        event.ParseFromString(wire)
    except DecodeError as error:
        raise VerificationError("DECODE_ERROR", str(error)) from error
    if _known_only(event) != wire:
        raise VerificationError(
            "NON_CANONICAL_OR_UNKNOWN_FIELDS", "outer event is unknown-bearing or noncanonical"
    )
    decode_payload(event)
    for reference in event.evidence_refs:
        validate_evidence_reference(reference)
    return event


def verify_wire(wire: bytes) -> event_pb2.EventEnvelope:
    event = parse_and_validate_wire(wire)
    expected_hash = compute_content_hash(event)
    if len(event.content_hash) != 32 or not hmac.compare_digest(event.content_hash, expected_hash):
        raise VerificationError("HASH_MISMATCH")
    if (
        not event.HasField("signature")
        or event.signature.algorithm != SIGNATURE_ALGORITHM
        or event.signature.key_id != KEY_ID
        or not event.signature.HasField("signed_at")
        or len(event.signature.value) != 64
    ):
        raise VerificationError("SIGNATURE_METADATA_INVALID")
    try:
        Ed25519PublicKey.from_public_bytes(PUBLIC_TEST_PUBLIC_KEY).verify(
            event.signature.value, signature_preimage(event)
        )
    except (InvalidSignature, ValueError) as error:
        raise VerificationError("SIGNATURE_INVALID") from error
    expected_signature = Ed25519PrivateKey.from_private_bytes(PUBLIC_TEST_SEED).sign(
        signature_preimage(event)
    )
    if not hmac.compare_digest(event.signature.value, expected_signature):
        raise VerificationError("SIGNATURE_INVALID", "generation mismatch")
    return event


def semantic_projection(event: event_pb2.EventEnvelope) -> str:
    payload = decode_payload(event)
    lines = [
        f"profile={PROFILE}",
        f"event_id={event.event_id.hex()}",
        f"tenant_id={event.tenant_id.hex()}",
        f"site_id={event.site_id.hex()}",
        f"source_actor_id={event.source_actor_id.hex()}",
        f"robot_id={event.robot_id.hex()}",
        f"robot_boot_id={event.robot_boot_id.hex()}",
        f"source_sequence={event.source_sequence}",
        f"observed_at={event.observed_at.seconds}:{event.observed_at.nanos}",
        f"recorded_at={event.recorded_at.seconds}:{event.recorded_at.nanos}",
        f"clock_uncertainty_ms={event.clock_uncertainty_ms}",
        (
            f"hlc={event.hlc.physical_time_ms}:{event.hlc.logical_counter}:"
            f"{event.hlc.node_id.hex()}:{event.hlc.source_clock_uncertainty_ms}"
        ),
        f"event_type={event.event_type}",
        f"schema_version={event.schema_version}",
        f"payload.type_url={event.payload.type_url}",
        f"payload.evidence_id={payload.evidence_id.hex()}",
        f"payload.site_id={payload.site_id.hex()}",
        f"payload.kind={payload.kind}",
        f"payload.uri={payload.uri}",
        f"payload.mime_type={payload.mime_type}",
        f"payload.byte_size={payload.byte_size}",
        f"payload.sha256={payload.sha256.hex()}",
        f"payload.created_at={payload.created_at.seconds}:{payload.created_at.nanos}",
        f"payload.encrypted={str(payload.encrypted).lower()}",
        f"payload.key_reference={payload.key_reference.hex()}",
        f"payload.retention_class={payload.retention_class}",
        f"payload.privacy_class={payload.privacy_class}",
        f"payload.source_actor_id={payload.source_actor_id.hex()}",
    ]
    lines.extend(
        f"causal_parent_ids[{index}]={identifier.hex()}"
        for index, identifier in enumerate(event.causal_parent_ids)
    )
    for index, reference in enumerate(event.evidence_refs):
        prefix = f"evidence_refs[{index}]"
        frame_start = (
            f"present:{reference.frame_start}"
            if reference.HasField("frame_start")
            else "absent"
        )
        frame_end = (
            f"present:{reference.frame_end}"
            if reference.HasField("frame_end")
            else "absent"
        )
        region = "absent"
        if reference.HasField("region_2d"):
            region = (
                f"{reference.region_2d.x:g},{reference.region_2d.y:g},"
                f"{reference.region_2d.width:g},{reference.region_2d.height:g}"
            )
        lines.extend(
            (
                f"{prefix}.evidence_id={reference.evidence_id.hex()}",
                (
                    f"{prefix}.start_time={reference.start_time.seconds}:"
                    f"{reference.start_time.nanos}"
                ),
                (
                    f"{prefix}.end_time={reference.end_time.seconds}:"
                    f"{reference.end_time.nanos}"
                ),
                f"{prefix}.frame_start={frame_start}",
                f"{prefix}.frame_end={frame_end}",
                f"{prefix}.region_2d={region}",
                f"{prefix}.coordinate_frame={reference.coordinate_frame}",
                f"{prefix}.channel_or_topic={reference.channel_or_topic}",
                f"{prefix}.transcript_span={reference.transcript_span}",
            )
        )
    lines.extend(
        (
            f"trace_id={event.trace_id.hex()}",
            f"content_hash={event.content_hash.hex()}",
            f"signature.algorithm={event.signature.algorithm}",
            f"signature.key_id={event.signature.key_id.hex()}",
            f"signature.value={event.signature.value.hex()}",
            (
                f"signature.signed_at={event.signature.signed_at.seconds}:"
                f"{event.signature.signed_at.nanos}"
            ),
            f"privacy_class={event.privacy_class}",
            f"retention_class={event.retention_class}",
        )
    )
    return "\n".join(lines) + "\n"


def encode_varint(value: int) -> bytes:
    output = bytearray()
    while value > 0x7F:
        output.append((value & 0x7F) | 0x80)
        value >>= 7
    output.append(value)
    return bytes(output)


def _read_varint(data: bytes, offset: int) -> tuple[int, int]:
    value = 0
    shift = 0
    while offset < len(data) and shift < 70:
        byte = data[offset]
        offset += 1
        value |= (byte & 0x7F) << shift
        if byte < 0x80:
            return value, offset
        shift += 7
    raise ValueError("invalid varint")


def replace_length_delimited(
    data: bytes,
    field_number: int,
    occurrence: int,
    transform: Callable[[bytes], bytes],
) -> bytes:
    offset = 0
    seen = 0
    while offset < len(data):
        field_start = offset
        key, offset = _read_varint(data, offset)
        number, wire_type = key >> 3, key & 7
        if wire_type == 0:
            _, offset = _read_varint(data, offset)
        elif wire_type == 1:
            offset += 8
        elif wire_type == 2:
            size_start = offset
            size, payload_start = _read_varint(data, offset)
            payload_end = payload_start + size
            if payload_end > len(data):
                raise ValueError("truncated length-delimited field")
            offset = payload_end
            if number == field_number:
                if seen == occurrence:
                    changed = transform(data[payload_start:payload_end])
                    return (
                        data[:size_start]
                        + encode_varint(len(changed))
                        + changed
                        + data[payload_end:]
                    )
                seen += 1
        elif wire_type == 5:
            offset += 4
        else:
            raise ValueError(f"unsupported wire type {wire_type} at {field_start}")
        if offset > len(data):
            raise ValueError("truncated field")
    raise ValueError(f"field {field_number} occurrence {occurrence} not found")


def unknown_field_bytes(label: bytes) -> bytes:
    return encode_varint((2047 << 3) | 2) + encode_varint(len(label)) + label


def append_unknown(data: bytes, label: bytes) -> bytes:
    return data + unknown_field_bytes(label)


def write_bytes(path: Path, value: bytes) -> None:
    path.write_bytes(value)


def create_negative_fixtures(
    event: event_pb2.EventEnvelope, golden: bytes, fixture_dir: Path
) -> dict[str, str]:
    fixtures: dict[str, tuple[bytes, str]] = {}

    def mutated(
        name: str, operation: Callable[[event_pb2.EventEnvelope], None], code: str
    ) -> None:
        candidate = event_pb2.EventEnvelope()
        candidate.CopyFrom(event)
        operation(candidate)
        fixtures[name] = (deterministic(candidate), code)

    def payload_uri(candidate: event_pb2.EventEnvelope) -> None:
        payload = event_pb2.EvidenceObject()
        payload.ParseFromString(candidate.payload.value)
        payload.uri += "-tampered"
        candidate.payload.value = deterministic(payload)

    def source_actor(candidate: event_pb2.EventEnvelope) -> None:
        candidate.source_actor_id = (
            bytes([candidate.source_actor_id[0] ^ 1]) + candidate.source_actor_id[1:]
        )

    def content_hash(candidate: event_pb2.EventEnvelope) -> None:
        candidate.content_hash = bytes([candidate.content_hash[0] ^ 1]) + candidate.content_hash[1:]

    def signature_time(candidate: event_pb2.EventEnvelope) -> None:
        candidate.signature.signed_at.seconds += 1

    def signature_value(candidate: event_pb2.EventEnvelope) -> None:
        candidate.signature.value = (
            bytes([candidate.signature.value[0] ^ 1]) + candidate.signature.value[1:]
        )

    def wrong_any_type(candidate: event_pb2.EventEnvelope) -> None:
        candidate.payload.type_url = "type.googleapis.com/engram.v1.UnknownPayload"

    def nonfinite_region3d(candidate: event_pb2.EventEnvelope) -> None:
        candidate.evidence_refs[1].region_3d.min_x_m = math.nan
        candidate.content_hash = compute_content_hash(candidate)
        candidate.signature.value = Ed25519PrivateKey.from_private_bytes(
            PUBLIC_TEST_SEED
        ).sign(signature_preimage(candidate))
        if not hmac.compare_digest(candidate.content_hash, compute_content_hash(candidate)):
            raise AssertionError("non-finite Region3D fixture hash regeneration failed")
        Ed25519PublicKey.from_public_bytes(PUBLIC_TEST_PUBLIC_KEY).verify(
            candidate.signature.value, signature_preimage(candidate)
        )

    mutated(
        "golden_event_nonfinite_region3d.pb",
        nonfinite_region3d,
        "PROFILE_VIOLATION",
    )

    mutated("golden_event_tampered_payload.pb", payload_uri, "HASH_MISMATCH")
    mutated(
        "golden_event_tampered_time.pb",
        lambda candidate: setattr(candidate.observed_at, "nanos", candidate.observed_at.nanos + 1),
        "HASH_MISMATCH",
    )
    mutated(
        "golden_event_tampered_actor.pb",
        source_actor,
        "HASH_MISMATCH",
    )
    mutated(
        "golden_event_tampered_evidence.pb",
        lambda candidate: setattr(candidate.evidence_refs[0], "frame_end", 43),
        "HASH_MISMATCH",
    )
    mutated(
        "golden_event_tampered_hash.pb",
        content_hash,
        "HASH_MISMATCH",
    )
    mutated(
        "golden_event_tampered_signature_metadata.pb",
        signature_time,
        "SIGNATURE_INVALID",
    )
    mutated(
        "golden_event_tampered_signature.pb",
        signature_value,
        "SIGNATURE_INVALID",
    )
    mutated(
        "golden_event_wrong_any_type.pb",
        wrong_any_type,
        "UNSUPPORTED_PAYLOAD",
    )

    fixtures["golden_event_unknown_top_level.pb"] = (
        append_unknown(golden, b"future-top-level"),
        "NON_CANONICAL_OR_UNKNOWN_FIELDS",
    )
    fixtures["golden_event_unknown_nested.pb"] = (
        replace_length_delimited(
            golden,
            16,
            0,
            lambda nested: append_unknown(nested, b"future-evidence-ref"),
        ),
        "NON_CANONICAL_OR_UNKNOWN_FIELDS",
    )
    fixtures["golden_event_unknown_any_payload.pb"] = (
        replace_length_delimited(
            golden,
            14,
            0,
            lambda any_wire: replace_length_delimited(
                any_wire,
                2,
                0,
                lambda payload_wire: append_unknown(payload_wire, b"future-any-payload"),
            ),
        ),
        "NON_CANONICAL_OR_UNKNOWN_FIELDS",
    )
    fixtures["golden_event_truncated.pb"] = (golden[:-1], "DECODE_ERROR")

    for filename, (wire, _) in fixtures.items():
        write_bytes(fixture_dir / filename, wire)
    return {filename: code for filename, (_, code) in sorted(fixtures.items())}


def generate_fixtures(fixture_dir: Path) -> None:
    fixture_dir.mkdir(parents=True, exist_ok=True)
    event = construct_signed_event()
    golden = deterministic(event)
    verify_wire(golden)
    write_bytes(fixture_dir / "golden_event.pb", golden)
    write_bytes(fixture_dir / "golden_event.content.pb", canonical_content(event))
    (fixture_dir / "golden_event.semantic.txt").write_text(
        semantic_projection(event), encoding="utf-8"
    )
    proto_json = json_format.MessageToDict(
        event,
        preserving_proto_field_name=True,
        use_integers_for_enums=False,
        always_print_fields_with_no_presence=False,
    )
    (fixture_dir / "golden_event.json").write_text(
        json.dumps(proto_json, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    key_vector = {
        "classification": "PUBLIC TEST ONLY - RFC 8032 interoperability vector, never a credential",
        "rfc8032_section": "7.1 TEST 1",
        "source": "https://www.rfc-editor.org/rfc/rfc8032#section-7.1",
        "seed_hex": PUBLIC_TEST_SEED.hex(),
        "public_key_hex": PUBLIC_TEST_PUBLIC_KEY.hex(),
        "empty_message_signature_hex": RFC8032_EMPTY_SIGNATURE.hex(),
        "engram_key_id_hex": KEY_ID.hex(),
    }
    (fixture_dir / "golden_event.public-test-key.json").write_text(
        json.dumps(key_vector, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    negative_manifest = create_negative_fixtures(event, golden, fixture_dir)
    (fixture_dir / "golden_event.negative.json").write_text(
        json.dumps(negative_manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )

    covered = sorted(
        path
        for path in fixture_dir.iterdir()
        if path.is_file() and path.name not in {"manifest.sha256", "README.md"}
    )
    manifest_lines = [
        f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}" for path in covered
    ]
    (fixture_dir / "manifest.sha256").write_text(
        "\n".join(manifest_lines) + "\n", encoding="utf-8"
    )


def run_runtime(fixture_dir: Path, output_dir: Path) -> None:
    selftest_algorithms()
    output_dir.mkdir(parents=True, exist_ok=True)
    constructed = construct_signed_event()
    constructed_wire = deterministic(constructed)
    committed = (fixture_dir / "golden_event.pb").read_bytes()
    if constructed_wire != committed:
        raise AssertionError("Python typed construction does not match committed golden bytes")
    verified = verify_wire(committed)

    write_bytes(output_dir / "constructed.pb", constructed_wire)
    write_bytes(output_dir / "canonical-content.pb", canonical_content(constructed))
    (output_dir / "semantic.txt").write_text(semantic_projection(verified), encoding="utf-8")
    (output_dir / "hash.txt").write_text(constructed.content_hash.hex() + "\n", encoding="utf-8")
    (output_dir / "signature.txt").write_text(
        constructed.signature.value.hex() + "\n", encoding="utf-8"
    )

    negative_manifest = json.loads(
        (fixture_dir / "golden_event.negative.json").read_text(encoding="utf-8")
    )
    if not isinstance(negative_manifest, dict) or not all(
        isinstance(filename, str) and isinstance(code, str)
        for filename, code in negative_manifest.items()
    ):
        raise AssertionError("negative manifest must map string filenames to string codes")
    for filename, expected_code in negative_manifest.items():
        try:
            verify_wire((fixture_dir / filename).read_bytes())
        except VerificationError as error:
            if error.code != expected_code:
                raise AssertionError(
                    f"{filename}: expected {expected_code}, got {error.code}"
                ) from error
        else:
            raise AssertionError(f"negative fixture unexpectedly verified: {filename}")
    (output_dir / "negative-cases.txt").write_text(
        "".join(
            f"{filename}={negative_manifest[filename]}\n"
            for filename in sorted(negative_manifest)
        ),
        encoding="utf-8",
    )

    unknown_wire = (fixture_dir / "golden_event_unknown_top_level.pb").read_bytes()
    lossless = LosslessEnvelope.parse(unknown_wire)
    if semantic_projection(lossless.typed_view()) != semantic_projection(verified):
        raise AssertionError("unknown-bearing typed view changed known semantics")
    forwarded = lossless.forward_bytes()
    if forwarded != unknown_wire:
        raise AssertionError("lossless forwarding changed original bytes")
    write_bytes(output_dir / "unknown-forwarded.pb", forwarded)
    typed = lossless.typed_view()
    write_bytes(output_dir / "unknown-typed-reencode.pb", deterministic(typed))
    (output_dir / "unknown-behavior.txt").write_text(
        f"typed_reencode_preserved={str(deterministic(typed) == unknown_wire).lower()}\n"
        "forwarding_strategy=immutable-original-bytes\n",
        encoding="utf-8",
    )

    parsed_json = event_pb2.EventEnvelope()
    json_format.Parse(
        (fixture_dir / "golden_event.json").read_text(encoding="utf-8"), parsed_json
    )
    if semantic_projection(parsed_json) != semantic_projection(verified):
        raise AssertionError("ProtoJSON semantic fixture differs from Protobuf fixture")
    print("PASS python")


def selftest_algorithms() -> None:
    if blake3(b"").digest(length=32) != BLAKE3_EMPTY_HASH:
        raise AssertionError("BLAKE3 empty-input vector mismatch")
    private_key = Ed25519PrivateKey.from_private_bytes(PUBLIC_TEST_SEED)
    public_key = Ed25519PublicKey.from_public_bytes(PUBLIC_TEST_PUBLIC_KEY)
    generated = private_key.sign(b"")
    if generated != RFC8032_EMPTY_SIGNATURE:
        raise AssertionError("RFC 8032 generation vector mismatch")
    public_key.verify(RFC8032_EMPTY_SIGNATURE, b"")
    region3d_fields = (
        "min_x_m",
        "min_y_m",
        "min_z_m",
        "max_x_m",
        "max_y_m",
        "max_z_m",
    )
    for field in region3d_fields:
        for invalid in (math.nan, math.inf, -math.inf):
            reference = common_pb2.EvidenceReference()
            setattr(reference.region_3d, field, invalid)
            try:
                validate_evidence_reference(reference)
            except VerificationError as error:
                if error.code != "PROFILE_VIOLATION":
                    raise AssertionError(f"{field}: unexpected error {error.code}") from error
            else:
                raise AssertionError(f"{field}: non-finite Region3D value was accepted")


def main() -> int:
    parser = argparse.ArgumentParser()
    subparsers = parser.add_subparsers(dest="command", required=True)
    generate = subparsers.add_parser("generate")
    generate.add_argument(
        "--output-dir", type=Path, default=REPO_ROOT / "tests" / "fixtures"
    )
    runtime = subparsers.add_parser("runtime")
    runtime.add_argument("--fixture-dir", type=Path, required=True)
    runtime.add_argument("--output-dir", type=Path, required=True)
    arguments = parser.parse_args()
    if arguments.command == "generate":
        selftest_algorithms()
        generate_fixtures(arguments.output_dir.resolve())
    else:
        run_runtime(arguments.fixture_dir.resolve(), arguments.output_dir.resolve())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
