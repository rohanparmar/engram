"""Draft cross-language EventEnvelope integrity profile.

The outer encoder is schema-specific; it never treats a Protobuf runtime's
``deterministic`` option as a portable canonical format. ``Any.value`` remains
byte-exact after the bundled schema-stage admission check.
"""

from __future__ import annotations

import hashlib
import hmac
import math
from pathlib import Path
import struct
from typing import Final

from blake3 import blake3
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)
from google.protobuf.message import DecodeError, Message
from google.protobuf.struct_pb2 import ListValue, Struct, Value
from google.protobuf.timestamp_pb2 import Timestamp

from engram.v1 import authorization_pb2, event_pb2, robot_pb2


INTEGRITY_PROFILE: Final = "engram.event-integrity/draft-m1-002-v1"
SIGNATURE_ALGORITHM: Final = "Ed25519"
ROBOT_OBSERVATION_EVENT_TYPE: Final = "engram.robot.observation.recorded"
ROBOT_OBSERVATION_TYPE_URL: Final = "type.googleapis.com/engram.v1.RobotObservation"
ROBOT_OBSERVATION_SCHEMA_VERSION: Final = "draft-0001"
ACTION_OUTCOME_EVENT_TYPE: Final = "engram.action.outcome.recorded"
ACTION_OUTCOME_TYPE_URL: Final = "type.googleapis.com/engram.v1.ActionOutcome"
ACTION_OUTCOME_SCHEMA_VERSION: Final = "draft-0001"
_HASH_DOMAIN: Final = b"ENGRAM\x00GOLDEN_EVENT_HASH\x00V1\x00"
_SIGNATURE_DOMAIN: Final = b"ENGRAM\x00GOLDEN_EVENT_SIGNATURE\x00V1\x00"
_MAX_WIRE_BYTES: Final = 1024 * 1024
_MAX_CAUSAL_PARENT_IDS: Final = 256
_MAX_EVIDENCE_REFERENCES: Final = 256
_MAX_METADATA_NODES: Final = 4096
_MAX_NESTING_DEPTH: Final = 32
_MAX_OBSERVATION_TYPE_BYTES: Final = 128
_MAX_OBSERVATION_ENCODING_BYTES: Final = 128
_MAX_OBSERVATION_VALUE_BYTES: Final = 64 * 1024
_MAX_OUTCOME_EFFECTS: Final = 256
_MAX_OUTCOME_EVIDENCE: Final = 256
_MAX_OUTCOME_FAILURE_CODES: Final = 256
_MAX_OUTCOME_TEXT_BYTES: Final = 256
_MAX_HUMAN_CORRECTION_BYTES: Final = 4096
_PACKAGED_PROFILE: Final = Path(__file__).with_name("draft-m1-002-profile.json")
_PROFILE_MANIFEST: Final = (
    _PACKAGED_PROFILE
    if _PACKAGED_PROFILE.is_file()
    else Path(__file__).resolve().parents[2] / "config/event-integrity/draft-m1-002-profile.json"
).read_bytes()
_PROFILE_SHA256: Final = hashlib.sha256(_PROFILE_MANIFEST).digest()
_CONSTRUCTOR_TOKEN: Final = object()
# Complete low-order compressed-point encodings manually transcribed, without
# transformation or generated code, from the displayed table in C2SP CCTV's
# ed25519vectors/README.md, pinned at commit
# 5ea85644bd035c555900a2f707f7e4c31ea65ced (blob
# a6a638c82308edd5bb57989de558da6124d101ef):
# https://github.com/C2SP/CCTV/tree/5ea85644bd035c555900a2f707f7e4c31ea65ced/ed25519vectors
# The BSD-3-Clause source permits redistribution with its copyright notice,
# conditions, and disclaimer retained; the complete required text and
# attribution are in the repository NOTICE. No endorsement is claimed.
# This is the explicit Python equivalent of ed25519-dalek's pinned
# VerifyingKey::is_weak plus verify_strict rejection scope.
_LOW_ORDER_ED25519_ENCODINGS: Final = frozenset(
    bytes.fromhex(value)
    for value in (
        "0000000000000000000000000000000000000000000000000000000000000000",
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "0000000000000000000000000000000000000000000000000000000000000080",
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        "0100000000000000000000000000000000000000000000000000000000000000",
        "0100000000000000000000000000000000000000000000000000000000000080",
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05",
        "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85",
        "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
        "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac03fa",
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    )
)
_ED25519_FIELD_MODULUS: Final = (1 << 255) - 19
_ED25519_SCALAR_ORDER: Final = 2**252 + 27742317777372353535851937790883648493


class IntegrityError(ValueError):
    """Stable integrity/admission failure without event or key material."""

    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


class _WireBudget:
    __slots__ = ("metadata_nodes",)

    def __init__(self) -> None:
        self.metadata_nodes = 0

    def add_metadata_node(self) -> None:
        self.metadata_nodes += 1
        if self.metadata_nodes > _MAX_METADATA_NODES:
            raise IntegrityError("METADATA_NODE_LIMIT")

    @staticmethod
    def check_metadata_depth(depth: int) -> None:
        if depth > _MAX_NESTING_DEPTH:
            raise IntegrityError("METADATA_DEPTH_LIMIT")


class _WireCursor:
    __slots__ = ("_bytes", "_offset")

    def __init__(self, wire: bytes | memoryview) -> None:
        self._bytes = memoryview(wire)
        self._offset = 0

    def is_empty(self) -> bool:
        return self._offset == len(self._bytes)

    def read_varint(self) -> int:
        value = 0
        for shift in range(0, 70, 7):
            if self._offset >= len(self._bytes):
                raise IntegrityError("DECODE_ERROR")
            byte = self._bytes[self._offset]
            self._offset += 1
            if shift == 63 and byte > 1:
                raise IntegrityError("DECODE_ERROR")
            value |= (byte & 0x7F) << shift
            if byte < 0x80:
                return value
        raise IntegrityError("DECODE_ERROR")

    def read_key(self) -> tuple[int, int]:
        key = self.read_varint()
        field = key >> 3
        if field == 0 or field > 0xFFFF_FFFF:
            raise IntegrityError("DECODE_ERROR")
        return field, key & 0x07

    def take(self, length: int) -> memoryview:
        end = self._offset + length
        if end > len(self._bytes):
            raise IntegrityError("DECODE_ERROR")
        value = self._bytes[self._offset : end]
        self._offset = end
        return value

    def take_length_delimited(self) -> memoryview:
        return self.take(self.read_varint())

    def skip_field(
        self,
        field: int,
        wire_type: int,
        group_depth: int,
        *,
        group_limit_code: str,
    ) -> None:
        if wire_type == 0:
            self.read_varint()
        elif wire_type == 1:
            self.take(8)
        elif wire_type == 2:
            self.take_length_delimited()
        elif wire_type == 3:
            if group_depth + 1 > _MAX_NESTING_DEPTH:
                raise IntegrityError(group_limit_code)
            while True:
                inner_field, inner_wire_type = self.read_key()
                if inner_wire_type == 4:
                    if inner_field != field:
                        raise IntegrityError("DECODE_ERROR")
                    break
                self.skip_field(
                    inner_field,
                    inner_wire_type,
                    group_depth + 1,
                    group_limit_code=group_limit_code,
                )
        elif wire_type == 4:
            raise IntegrityError("DECODE_ERROR")
        elif wire_type == 5:
            self.take(4)
        else:
            raise IntegrityError("DECODE_ERROR")


class KeyValidity:
    """Half-open key-version interval ``[not_before, not_after)``."""

    __slots__ = ("_not_before", "_not_after")

    def __init__(
        self,
        not_before_seconds: int,
        not_before_nanos: int,
        not_after_seconds: int,
        not_after_nanos: int,
    ) -> None:
        before = (not_before_seconds, not_before_nanos)
        after = (not_after_seconds, not_after_nanos)
        if not 0 <= not_before_nanos < 1_000_000_000:
            raise IntegrityError("INVALID_KEY_VALIDITY")
        if not 0 <= not_after_nanos < 1_000_000_000 or before >= after:
            raise IntegrityError("INVALID_KEY_VALIDITY")
        self._not_before = before
        self._not_after = after

    def contains(self, seconds: int, nanos: int) -> bool:
        """Return whether a timestamp is inside this key-version window."""

        return self._not_before <= (seconds, nanos) < self._not_after


class SigningKeyRecord:
    """A workload/device private key plus its bounded validity interval."""

    __slots__ = ("_key", "_validity")

    def __init__(self, key: Ed25519PrivateKey, validity: KeyValidity) -> None:
        self._key = key
        self._validity = validity

    def __repr__(self) -> str:
        return "SigningKeyRecord(key=<redacted>, key_id=<redacted>)"


class VerificationKeyRecord:
    """A workload/device public key plus its bounded validity interval."""

    __slots__ = ("_key", "_validity")

    def __init__(self, key: Ed25519PublicKey, validity: KeyValidity) -> None:
        self._key = key
        self._validity = validity

    def __repr__(self) -> str:
        return "VerificationKeyRecord(key=<redacted>, key_id=<redacted>)"


class SchemaValidatedEventEnvelope:
    """Exact outer wire admitted under one explicitly bundled draft payload schema."""

    __slots__ = ("_wire", "_event")

    def __init__(self, token: object, wire: bytes, event: event_pb2.EventEnvelope) -> None:
        if token is not _CONSTRUCTOR_TOKEN:
            raise TypeError("use admit_event_wire")
        self._wire = wire
        self._event = event

    @property
    def original_wire(self) -> bytes:
        """Return the exact immutable input bytes."""

        return self._wire

    @property
    def event(self) -> event_pb2.EventEnvelope:
        """Return a detached typed copy; mutation cannot invalidate this wrapper."""

        copied = event_pb2.EventEnvelope()
        copied.CopyFrom(self._event)
        return copied

    def __repr__(self) -> str:
        return f"SchemaValidatedEventEnvelope(wire_len={len(self._wire)}, event=<redacted>)"


class CanonicallySignedEventEnvelope:
    """Exact Draft-profile bytes produced by signing."""

    __slots__ = ("_wire",)

    def __init__(self, token: object, wire: bytes) -> None:
        if token is not _CONSTRUCTOR_TOKEN:
            raise TypeError("use sign")
        self._wire = wire

    @property
    def wire(self) -> bytes:
        """Return exact signed bytes for schema re-admission."""

        return self._wire

    def __repr__(self) -> str:
        return f"CanonicallySignedEventEnvelope(wire_len={len(self._wire)}, wire=<redacted>)"


class IntegrityVerifiedEventEnvelope:
    """Owning schema-plus-integrity result; no detachable receipt is exposed."""

    __slots__ = (
        "_admitted",
        "_profile_sha256",
        "_wire_sha256",
        "_content_hash",
        "_key_id",
        "_signed_at",
    )

    def __init__(
        self,
        token: object,
        admitted: SchemaValidatedEventEnvelope,
        content_digest: bytes,
        selected_key_id: bytes,
        signed_at: tuple[int, int],
    ) -> None:
        if token is not _CONSTRUCTOR_TOKEN:
            raise TypeError("use verify")
        self._admitted = admitted
        self._profile_sha256 = _PROFILE_SHA256
        self._wire_sha256 = hashlib.sha256(admitted.original_wire).digest()
        self._content_hash = content_digest
        self._key_id = selected_key_id
        self._signed_at = signed_at

    @property
    def format_version(self) -> int:
        return 1

    @property
    def profile(self) -> str:
        return INTEGRITY_PROFILE

    @property
    def integrity_profile_sha256(self) -> bytes:
        return self._profile_sha256

    @property
    def exact_wire_sha256(self) -> bytes:
        return self._wire_sha256

    @property
    def content_hash(self) -> bytes:
        return self._content_hash

    @property
    def key_id(self) -> bytes:
        return self._key_id

    @property
    def signed_at_seconds(self) -> int:
        return self._signed_at[0]

    @property
    def signed_at_nanos(self) -> int:
        return self._signed_at[1]

    @property
    def original_wire(self) -> bytes:
        return self._admitted.original_wire

    @property
    def event(self) -> event_pb2.EventEnvelope:
        return self._admitted.event

    def __repr__(self) -> str:
        return (
            "IntegrityVerifiedEventEnvelope(event=<redacted>, schema_receipt=<redacted>, "
            "integrity_receipt=<redacted>)"
        )


def admit_event_wire(wire: bytes) -> SchemaValidatedEventEnvelope:
    """Admit exact canonical wire under the explicitly bundled draft payload schemas.

    This is a bounded Python reference adapter, not an implementation claim for
    an arbitrary future schema registry.
    """

    if len(wire) > _MAX_WIRE_BYTES:
        raise IntegrityError("ENVELOPE_TOO_LARGE")
    _preflight_envelope_wire(wire)
    event = event_pb2.EventEnvelope()
    try:
        event.ParseFromString(wire)
    except DecodeError as error:
        raise IntegrityError("DECODE_ERROR") from error
    if _encode_event(event, include_integrity=True) != wire:
        raise IntegrityError("NON_CANONICAL_WIRE")
    _validate_bundled_schema(event)
    return SchemaValidatedEventEnvelope(_CONSTRUCTOR_TOKEN, bytes(wire), event)


def canonical_content_bytes(event: SchemaValidatedEventEnvelope) -> bytes:
    """Return Draft canonical bytes for fields 1-17 and 20-21."""

    if _encode_event(event._event, include_integrity=True) != event.original_wire:
        raise IntegrityError("NON_CANONICAL_WIRE")
    return _encode_event(event._event, include_integrity=False)


def content_hash(event: SchemaValidatedEventEnvelope) -> bytes:
    """Return the domain-separated BLAKE3-256 immutable-content hash."""

    content = canonical_content_bytes(event)
    return blake3(_HASH_DOMAIN + struct.pack(">Q", len(content)) + content).digest(length=32)


def key_id(verifying_key: Ed25519PublicKey) -> bytes:
    """Derive the stable 16-byte identity of an Ed25519 public key."""

    raw = _raw_public_key(verifying_key)
    return blake3(raw).digest(length=32)[:16]


def sign(
    event: SchemaValidatedEventEnvelope,
    signing_key: SigningKeyRecord,
) -> CanonicallySignedEventEnvelope:
    """Sign an admitted unsigned event and return custom-canonical outer wire."""

    typed = event._event
    if typed.content_hash or typed.HasField("signature"):
        raise IntegrityError("ALREADY_SIGNED")
    signed = event_pb2.EventEnvelope()
    signed.CopyFrom(typed)
    signed.content_hash = content_hash(event)
    if not signed.HasField("recorded_at"):
        raise IntegrityError("INVALID_SIGNATURE_METADATA")
    signed_at = signed.recorded_at
    if not signing_key._validity.contains(signed_at.seconds, signed_at.nanos):
        raise IntegrityError("KEY_OUTSIDE_VALIDITY")
    signed.signature.algorithm = SIGNATURE_ALGORITHM
    signed.signature.key_id = key_id(signing_key._key.public_key())
    signed.signature.signed_at.CopyFrom(signed_at)
    signed.signature.value = signing_key._key.sign(_signature_preimage(signed))
    wire = _encode_event(signed, include_integrity=True)
    if len(wire) > _MAX_WIRE_BYTES:
        raise IntegrityError("SIGNED_ENVELOPE_TOO_LARGE")
    return CanonicallySignedEventEnvelope(_CONSTRUCTOR_TOKEN, wire)


def verify(
    event: SchemaValidatedEventEnvelope,
    verifying_key: VerificationKeyRecord,
) -> IntegrityVerifiedEventEnvelope:
    """Verify and return an owning schema-plus-integrity wrapper."""

    typed = event._event
    if not typed.HasField("signature"):
        raise IntegrityError("MISSING_SIGNATURE")
    signature = typed.signature
    if signature.algorithm != SIGNATURE_ALGORITHM:
        raise IntegrityError("UNSUPPORTED_ALGORITHM")
    raw_verifying_key = _raw_public_key(verifying_key._key)
    if raw_verifying_key in _LOW_ORDER_ED25519_ENCODINGS:
        raise IntegrityError("WEAK_VERIFICATION_KEY")
    if not _is_canonical_ed25519_point(raw_verifying_key):
        raise IntegrityError("INVALID_SIGNATURE")
    selected_key_id = blake3(raw_verifying_key).digest(length=32)[:16]
    if not hmac.compare_digest(signature.key_id, selected_key_id):
        raise IntegrityError("KEY_ID_MISMATCH")
    expected_hash = content_hash(event)
    if len(typed.content_hash) != 32 or not hmac.compare_digest(typed.content_hash, expected_hash):
        raise IntegrityError("CONTENT_HASH_MISMATCH")
    if not signature.HasField("signed_at") or not typed.HasField("recorded_at"):
        raise IntegrityError("INVALID_SIGNATURE_METADATA")
    signed_at = signature.signed_at
    if signed_at != typed.recorded_at:
        raise IntegrityError("SIGNED_AT_MISMATCH")
    if not verifying_key._validity.contains(signed_at.seconds, signed_at.nanos):
        raise IntegrityError("KEY_OUTSIDE_VALIDITY")
    if len(signature.value) != 64:
        raise IntegrityError("INVALID_SIGNATURE")
    signature_r = bytes(signature.value[:32])
    signature_s = bytes(signature.value[32:])
    if signature_r in _LOW_ORDER_ED25519_ENCODINGS:
        raise IntegrityError("SMALL_ORDER_SIGNATURE_R")
    if not _is_canonical_ed25519_point(signature_r) or not _is_canonical_ed25519_scalar(
        signature_s
    ):
        raise IntegrityError("INVALID_SIGNATURE")
    try:
        verifying_key._key.verify(signature.value, _signature_preimage(typed))
    except (InvalidSignature, ValueError) as error:
        raise IntegrityError("INVALID_SIGNATURE") from error
    return IntegrityVerifiedEventEnvelope(
        _CONSTRUCTOR_TOKEN,
        event,
        expected_hash,
        selected_key_id,
        (signed_at.seconds, signed_at.nanos),
    )


def _raw_public_key(verifying_key: Ed25519PublicKey) -> bytes:
    return verifying_key.public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)


def _is_canonical_ed25519_point(value: bytes) -> bool:
    encoded_y = int.from_bytes(value, "little") & ((1 << 255) - 1)
    return len(value) == 32 and encoded_y < _ED25519_FIELD_MODULUS


def _is_canonical_ed25519_scalar(value: bytes) -> bool:
    return len(value) == 32 and int.from_bytes(value, "little") < _ED25519_SCALAR_ORDER


def _validate_bundled_schema(event: event_pb2.EventEnvelope) -> None:
    for value in (event.event_id, event.tenant_id, event.site_id, event.source_actor_id):
        if not _is_uuid_v7(value):
            raise IntegrityError("INVALID_REQUIRED_UUID_V7")
    robot_tuple = (
        bool(event.robot_id),
        bool(event.robot_boot_id),
        event.HasField("source_sequence"),
    )
    if robot_tuple not in ((False, False, False), (True, True, True)):
        raise IntegrityError("INCOMPLETE_ROBOT_IDENTITY")
    if robot_tuple[0] and (not _is_uuid_v7(event.robot_id) or not _is_uuid_v7(event.robot_boot_id)):
        raise IntegrityError("INVALID_ROBOT_UUID_V7")
    if not event.HasField("observed_at") or not event.HasField("recorded_at"):
        raise IntegrityError("MISSING_TIMESTAMP")
    _validate_timestamp(event.observed_at)
    _validate_timestamp(event.recorded_at)
    if not event.HasField("hlc") or not event.hlc.node_id:
        raise IntegrityError("INVALID_HLC")
    if not _required_text(event.event_type) or not _required_text(event.schema_version):
        raise IntegrityError("INVALID_SCHEMA_KEY")
    if not event.HasField("payload") or not _required_text(event.payload.type_url):
        raise IntegrityError("MISSING_PAYLOAD")
    schema = (event.event_type, event.payload.type_url, event.schema_version)
    if schema == (
        "engram.evidence.image.observed",
        "type.googleapis.com/engram.v1.EvidenceObject",
        "draft-0001",
    ):
        _validate_evidence_object_payload(event.payload.value)
    elif schema == (
        ROBOT_OBSERVATION_EVENT_TYPE,
        ROBOT_OBSERVATION_TYPE_URL,
        ROBOT_OBSERVATION_SCHEMA_VERSION,
    ):
        _validate_robot_observation_payload(event.payload.value)
    elif schema == (
        ACTION_OUTCOME_EVENT_TYPE,
        ACTION_OUTCOME_TYPE_URL,
        ACTION_OUTCOME_SCHEMA_VERSION,
    ):
        _validate_action_outcome_payload(event.payload.value)
    elif schema == (
        "engram.homewalk.source.verification.recorded",
        "type.googleapis.com/engram.v1.HomewalkSourceVerification",
        "homewalk-source-verification-personal-3def75f-v1",
    ):
        from engram.homewalk_demo import ContractError
        from engram.homewalk_ingest import decode_personal_source_verification

        try:
            decode_personal_source_verification(event.payload.value)
        except ContractError:
            raise IntegrityError("INVALID_PERSONAL_SOURCE_VERIFICATION") from None
    elif schema == (
        "engram.homewalk.source.verification.recorded",
        "type.googleapis.com/engram.v1.HomewalkSourceVerification",
        "homewalk-source-verification-personal-b830c82-v1",
    ):
        from engram.homewalk_demo import ContractError
        from engram.homewalk_ingest import decode_personal_b830c82_source_verification

        try:
            decode_personal_b830c82_source_verification(event.payload.value)
        except ContractError:
            raise IntegrityError("INVALID_PERSONAL_SOURCE_VERIFICATION") from None
    elif schema == (
        "engram.homewalk.source.verification.recorded",
        "type.googleapis.com/engram.v1.HomewalkSourceVerification",
        "homewalk-source-verification-personal-bounded-22ba9d8-v1",
    ):
        from engram.homewalk_demo import ContractError
        from engram.homewalk_ingest import decode_personal_bounded_source_verification

        try:
            decode_personal_bounded_source_verification(event.payload.value)
        except ContractError:
            raise IntegrityError("INVALID_PERSONAL_SOURCE_VERIFICATION") from None
    elif schema == (
        "engram.homewalk.human.image.teaching.corrected",
        "type.googleapis.com/engram.v1.HomewalkHumanImageCorrection",
        "homewalk-human-image-correction-v1",
    ):
        from engram.homewalk_demo import ContractError
        from engram.homewalk_image_correction import decode_human_image_correction

        try:
            decode_human_image_correction(event.payload.value)
        except ContractError:
            raise IntegrityError("INVALID_HUMAN_IMAGE_CORRECTION") from None
    elif schema == (
        "engram.homewalk.human.image.identity.asserted",
        "type.googleapis.com/engram.v1.HomewalkHumanImageIdentity",
        "homewalk-human-image-identity-v1",
    ):
        from engram.homewalk_demo import ContractError
        from engram.homewalk_image_identity import decode_human_image_identity

        try:
            decode_human_image_identity(event.payload.value)
        except ContractError:
            raise IntegrityError("INVALID_HUMAN_IMAGE_IDENTITY") from None
    elif schema == (
        "engram.homewalk.human.image.teaching.asserted",
        "type.googleapis.com/engram.v1.HomewalkHumanImageTeaching",
        "homewalk-human-image-teaching-v1",
    ):
        from engram.homewalk_demo import ContractError
        from engram.homewalk_image_teaching import decode_human_image_teaching

        try:
            decode_human_image_teaching(event.payload.value)
        except ContractError:
            raise IntegrityError("INVALID_HUMAN_IMAGE_TEACHING") from None
    else:
        raise IntegrityError("UNREGISTERED_SCHEMA")
    _validate_outer_event_fields(event)


def _validate_evidence_object_payload(wire: bytes) -> None:
    try:
        _preflight_bundled_payload_wire(wire)
    except IntegrityError as error:
        if error.code == "DECODE_ERROR":
            raise IntegrityError("INVALID_PAYLOAD") from error
        raise
    try:
        payload = event_pb2.EvidenceObject.FromString(wire)
    except DecodeError as error:
        raise IntegrityError("INVALID_PAYLOAD") from error
    if not all(
        _is_uuid_v7(value)
        for value in (payload.evidence_id, payload.site_id, payload.source_actor_id)
    ):
        raise IntegrityError("INVALID_PAYLOAD_UUID_V7")
    if not payload.uri or not payload.mime_type or len(payload.sha256) != 32:
        raise IntegrityError("INVALID_PAYLOAD_REQUIRED_FIELDS")
    if payload.HasField("metadata"):
        _validate_metadata_budget(payload.metadata, 1, [0])


def _validate_robot_observation_payload(wire: bytes) -> None:
    try:
        _preflight_payload_struct_fields(wire, frozenset((5,)))
        payload = robot_pb2.RobotObservation.FromString(wire)
    except (DecodeError, IntegrityError) as error:
        if isinstance(error, IntegrityError) and error.code != "DECODE_ERROR":
            raise
        raise IntegrityError("INVALID_PAYLOAD") from error
    if not _valid_observation_text(payload.observation_type, _MAX_OBSERVATION_TYPE_BYTES):
        raise IntegrityError("INVALID_ROBOT_OBSERVATION")
    if not _valid_observation_text(payload.encoding, _MAX_OBSERVATION_ENCODING_BYTES):
        raise IntegrityError("INVALID_ROBOT_OBSERVATION")
    if not payload.value or len(payload.value) > _MAX_OBSERVATION_VALUE_BYTES:
        raise IntegrityError("INVALID_ROBOT_OBSERVATION")
    if len(payload.value_sha256) != 32 or not hmac.compare_digest(
        payload.value_sha256, hashlib.sha256(payload.value).digest()
    ):
        raise IntegrityError("INVALID_ROBOT_OBSERVATION")


def _valid_observation_text(value: str, maximum: int) -> bool:
    try:
        encoded = value.encode("ascii")
    except UnicodeEncodeError:
        return False
    return (
        0 < len(encoded) <= maximum
        and all(0x20 <= byte <= 0x7E for byte in encoded)
        and not value.startswith(" ")
        and not value.endswith(" ")
    )


def _validate_action_outcome_payload(wire: bytes) -> None:
    try:
        _preflight_action_outcome_payload(wire)
        payload = authorization_pb2.ActionOutcome.FromString(wire)
    except (DecodeError, IntegrityError) as error:
        if isinstance(error, IntegrityError) and error.code != "DECODE_ERROR":
            raise
        raise IntegrityError("INVALID_PAYLOAD") from error
    if not all(
        _is_uuid_v7(value)
        for value in (
            payload.action_outcome_id,
            payload.action_proposal_id,
            payload.authorization_decision_id,
        )
    ):
        raise IntegrityError("INVALID_ACTION_OUTCOME")
    if not payload.HasField("started_at"):
        raise IntegrityError("INVALID_ACTION_OUTCOME")
    _validate_timestamp(payload.started_at)
    if payload.status not in range(1, 6):
        raise IntegrityError("INVALID_ACTION_OUTCOME")
    if payload.status == authorization_pb2.ACTION_OUTCOME_STATUS_STARTED:
        if payload.HasField("ended_at"):
            raise IntegrityError("INVALID_ACTION_OUTCOME")
    elif not payload.HasField("ended_at"):
        raise IntegrityError("INVALID_ACTION_OUTCOME")
    else:
        _validate_timestamp(payload.ended_at)
        if _timestamp_key(payload.started_at) > _timestamp_key(payload.ended_at):
            raise IntegrityError("INVALID_ACTION_OUTCOME")
    if (
        len(payload.observed_effects) > _MAX_OUTCOME_EFFECTS
        or len(payload.postcondition_evidence) > _MAX_OUTCOME_EVIDENCE
        or len(payload.failure_codes) > _MAX_OUTCOME_FAILURE_CODES
    ):
        raise IntegrityError("OUTCOME_COLLECTION_LIMIT")
    for effect in payload.observed_effects:
        if (
            not _valid_ascii_token(effect.effect_type, _MAX_OUTCOME_TEXT_BYTES)
            or not _is_uuid_v7(effect.resource_id)
            or not effect.HasField("observed_value")
            or effect.observed_value.WhichOneof("value") is None
            or effect.risk_group not in range(1, 5)
        ):
            raise IntegrityError("INVALID_ACTION_OUTCOME")
    node_budget = [0]
    for reference in payload.postcondition_evidence:
        _validate_evidence_reference(reference, node_budget)
    if payload.HasField("robot_telemetry_ref"):
        _validate_evidence_reference(payload.robot_telemetry_ref, node_budget)
    if (
        any(
            not _valid_ascii_token(value, _MAX_OUTCOME_TEXT_BYTES)
            for value in payload.failure_codes
        )
        or len(payload.human_correction.encode()) > _MAX_HUMAN_CORRECTION_BYTES
    ):
        raise IntegrityError("INVALID_ACTION_OUTCOME")


def _valid_ascii_token(value: str, maximum: int) -> bool:
    try:
        encoded = value.encode("ascii")
    except UnicodeEncodeError:
        return False
    return 0 < len(encoded) <= maximum and all(0x21 <= byte <= 0x7E for byte in encoded)


def _validate_outer_event_fields(event: event_pb2.EventEnvelope) -> None:
    if (
        len(event.causal_parent_ids) > 256
        or list(event.causal_parent_ids) != sorted(event.causal_parent_ids)
        or len(set(event.causal_parent_ids)) != len(event.causal_parent_ids)
    ):
        raise IntegrityError("INVALID_CAUSAL_PARENTS")
    if any(not _is_uuid_v7(value) or value == event.event_id for value in event.causal_parent_ids):
        raise IntegrityError("INVALID_CAUSAL_PARENT_UUID_V7")
    if len(event.evidence_refs) > 256:
        raise IntegrityError("TOO_MANY_EVIDENCE_REFERENCES")
    node_budget = [0]
    for reference in event.evidence_refs:
        _validate_evidence_reference(reference, node_budget)
    if len(event.trace_id) != 16 or not any(event.trace_id):
        raise IntegrityError("INVALID_TRACE_ID")
    if event.content_hash and len(event.content_hash) != 32:
        raise IntegrityError("INVALID_CONTENT_HASH")
    if event.HasField("signature"):
        signature = event.signature
        if not event.content_hash or not _required_text(signature.algorithm):
            raise IntegrityError("INVALID_SIGNATURE_METADATA")
        if not signature.key_id or not signature.value or not signature.HasField("signed_at"):
            raise IntegrityError("INVALID_SIGNATURE_METADATA")
        _validate_timestamp(signature.signed_at)
    if event.privacy_class not in range(1, 7) or event.retention_class not in range(1, 8):
        raise IntegrityError("INVALID_CLASSIFICATION")


def _validate_evidence_reference(reference: Message, node_budget: list[int]) -> None:
    if not _is_uuid_v7(reference.evidence_id):
        raise IntegrityError("INVALID_EVIDENCE_REFERENCE")
    if reference.HasField("end_time") and not reference.HasField("start_time"):
        raise IntegrityError("INVALID_EVIDENCE_INTERVAL")
    if reference.HasField("start_time"):
        _validate_timestamp(reference.start_time)
    if reference.HasField("end_time"):
        _validate_timestamp(reference.end_time)
        if _timestamp_key(reference.start_time) > _timestamp_key(reference.end_time):
            raise IntegrityError("INVALID_EVIDENCE_INTERVAL")
    if reference.HasField("frame_end") and not reference.HasField("frame_start"):
        raise IntegrityError("INVALID_EVIDENCE_FRAMES")
    if reference.HasField("frame_end") and reference.frame_start > reference.frame_end:
        raise IntegrityError("INVALID_EVIDENCE_FRAMES")
    if reference.HasField("region_2d") and reference.HasField("region_3d"):
        raise IntegrityError("CONFLICTING_REGIONS")
    if reference.HasField("region_2d"):
        region = reference.region_2d
        values = (region.x, region.y, region.width, region.height)
        if (
            not all(math.isfinite(value) for value in values)
            or region.width < 0
            or region.height < 0
        ):
            raise IntegrityError("INVALID_REGION_2D")
    if reference.HasField("region_3d"):
        region = reference.region_3d
        values = (
            region.min_x_m,
            region.min_y_m,
            region.min_z_m,
            region.max_x_m,
            region.max_y_m,
            region.max_z_m,
        )
        if not all(math.isfinite(value) for value in values):
            raise IntegrityError("INVALID_REGION_3D")
        if region.min_x_m > region.max_x_m or region.min_y_m > region.max_y_m:
            raise IntegrityError("INVALID_REGION_3D")
        if region.min_z_m > region.max_z_m or not _required_text(region.coordinate_frame):
            raise IntegrityError("INVALID_REGION_3D")
        if reference.coordinate_frame and reference.coordinate_frame != region.coordinate_frame:
            raise IntegrityError("CONFLICTING_COORDINATE_FRAMES")
    if _surrounding_ascii_whitespace(reference.coordinate_frame):
        raise IntegrityError("INVALID_COORDINATE_FRAME")
    if reference.HasField("metadata"):
        _validate_metadata_budget(reference.metadata, 1, node_budget)


def _preflight_envelope_wire(wire: bytes) -> None:
    cursor = _WireCursor(wire)
    causal_parents = 0
    evidence_references = 0
    budget = _WireBudget()
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 15 and wire_type == 2:
            causal_parents += 1
            if causal_parents > _MAX_CAUSAL_PARENT_IDS:
                raise IntegrityError("CAUSAL_PARENT_LIMIT")
            cursor.take_length_delimited()
        elif field == 16 and wire_type == 2:
            evidence_references += 1
            if evidence_references > _MAX_EVIDENCE_REFERENCES:
                raise IntegrityError("EVIDENCE_REFERENCE_LIMIT")
            _scan_evidence_reference(cursor.take_length_delimited(), budget)
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code="UNKNOWN_GROUP_DEPTH_LIMIT")


def _preflight_bundled_payload_wire(wire: bytes) -> None:
    _preflight_payload_struct_fields(wire, frozenset((14,)))


def _preflight_payload_struct_fields(wire: bytes, struct_fields: frozenset[int]) -> None:
    cursor = _WireCursor(wire)
    budget = _WireBudget()
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field in struct_fields and wire_type == 2:
            _scan_struct(
                cursor.take_length_delimited(),
                1,
                budget,
                group_limit_code="METADATA_DEPTH_LIMIT",
            )
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code="METADATA_DEPTH_LIMIT")


def _preflight_action_outcome_payload(wire: bytes) -> None:
    cursor = _WireCursor(wire)
    budget = _WireBudget()
    observed_effects = 0
    evidence_references = 0
    failure_codes = 0
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 7 and wire_type == 2:
            observed_effects += 1
            if observed_effects > _MAX_OUTCOME_EFFECTS:
                raise IntegrityError("OUTCOME_COLLECTION_LIMIT")
            _scan_observed_effect(cursor.take_length_delimited(), budget)
        elif field in (8, 11) and wire_type == 2:
            evidence_references += 1
            if evidence_references > _MAX_OUTCOME_EVIDENCE + 1:
                raise IntegrityError("OUTCOME_COLLECTION_LIMIT")
            _scan_evidence_reference(cursor.take_length_delimited(), budget)
        elif field == 9 and wire_type == 2:
            failure_codes += 1
            if failure_codes > _MAX_OUTCOME_FAILURE_CODES:
                raise IntegrityError("OUTCOME_COLLECTION_LIMIT")
            cursor.take_length_delimited()
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code="METADATA_DEPTH_LIMIT")


def _scan_observed_effect(wire: memoryview, budget: _WireBudget) -> None:
    cursor = _WireCursor(wire)
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 3 and wire_type == 2:
            _scan_outcome_scalar(cursor.take_length_delimited(), budget)
        elif field == 5 and wire_type == 2:
            _scan_struct(
                cursor.take_length_delimited(),
                2,
                budget,
                group_limit_code="METADATA_DEPTH_LIMIT",
            )
        else:
            cursor.skip_field(field, wire_type, 1, group_limit_code="METADATA_DEPTH_LIMIT")


def _scan_outcome_scalar(wire: memoryview, budget: _WireBudget) -> None:
    cursor = _WireCursor(wire)
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 9 and wire_type == 2:
            _scan_struct(
                cursor.take_length_delimited(),
                3,
                budget,
                group_limit_code="METADATA_DEPTH_LIMIT",
            )
        else:
            cursor.skip_field(field, wire_type, 2, group_limit_code="METADATA_DEPTH_LIMIT")


def _scan_evidence_reference(wire: memoryview, budget: _WireBudget) -> None:
    cursor = _WireCursor(wire)
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 11 and wire_type == 2:
            _scan_struct(
                cursor.take_length_delimited(),
                1,
                budget,
                group_limit_code="UNKNOWN_GROUP_DEPTH_LIMIT",
            )
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code="UNKNOWN_GROUP_DEPTH_LIMIT")


def _scan_struct(
    wire: memoryview,
    depth: int,
    budget: _WireBudget,
    *,
    group_limit_code: str,
) -> None:
    budget.check_metadata_depth(depth)
    cursor = _WireCursor(wire)
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 1 and wire_type == 2:
            budget.add_metadata_node()
            _scan_struct_entry(
                cursor.take_length_delimited(),
                depth,
                budget,
                group_limit_code=group_limit_code,
            )
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code=group_limit_code)


def _scan_struct_entry(
    wire: memoryview,
    depth: int,
    budget: _WireBudget,
    *,
    group_limit_code: str,
) -> None:
    cursor = _WireCursor(wire)
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 2 and wire_type == 2:
            _scan_value(
                cursor.take_length_delimited(),
                depth,
                budget,
                group_limit_code=group_limit_code,
            )
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code=group_limit_code)


def _scan_value(
    wire: memoryview,
    depth: int,
    budget: _WireBudget,
    *,
    group_limit_code: str,
) -> None:
    cursor = _WireCursor(wire)
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 5 and wire_type == 2:
            _scan_struct(
                cursor.take_length_delimited(),
                depth + 1,
                budget,
                group_limit_code=group_limit_code,
            )
        elif field == 6 and wire_type == 2:
            _scan_list(
                cursor.take_length_delimited(),
                depth + 1,
                budget,
                group_limit_code=group_limit_code,
            )
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code=group_limit_code)


def _scan_list(
    wire: memoryview,
    depth: int,
    budget: _WireBudget,
    *,
    group_limit_code: str,
) -> None:
    budget.check_metadata_depth(depth)
    cursor = _WireCursor(wire)
    while not cursor.is_empty():
        field, wire_type = cursor.read_key()
        if field == 1 and wire_type == 2:
            budget.add_metadata_node()
            _scan_value(
                cursor.take_length_delimited(),
                depth,
                budget,
                group_limit_code=group_limit_code,
            )
        else:
            cursor.skip_field(field, wire_type, 0, group_limit_code=group_limit_code)


def _validate_metadata_budget(value: Struct, depth: int, budget: list[int]) -> None:
    if depth > 32:
        raise IntegrityError("METADATA_DEPTH_LIMIT")
    for child in value.fields.values():
        budget[0] += 1
        if budget[0] > 4096:
            raise IntegrityError("METADATA_NODE_LIMIT")
        _validate_metadata_value(child, depth, budget)


def _validate_metadata_value(value: Value, depth: int, budget: list[int]) -> None:
    kind = value.WhichOneof("kind")
    if kind == "struct_value":
        _validate_metadata_budget(value.struct_value, depth + 1, budget)
    elif kind == "list_value":
        if depth + 1 > 32:
            raise IntegrityError("METADATA_DEPTH_LIMIT")
        for nested in value.list_value.values:
            budget[0] += 1
            if budget[0] > 4096:
                raise IntegrityError("METADATA_NODE_LIMIT")
            _validate_metadata_value(nested, depth + 1, budget)


def _validate_timestamp(value: Timestamp) -> None:
    if not -62_135_596_800 <= value.seconds <= 253_402_300_799:
        raise IntegrityError("INVALID_TIMESTAMP")
    if not 0 <= value.nanos < 1_000_000_000:
        raise IntegrityError("INVALID_TIMESTAMP")


def _timestamp_key(value: Timestamp) -> tuple[int, int]:
    return value.seconds, value.nanos


def _is_uuid_v7(value: bytes) -> bool:
    return len(value) == 16 and value[6] >> 4 == 7 and value[8] & 0xC0 == 0x80


def _required_text(value: str) -> bool:
    return bool(value) and not _surrounding_ascii_whitespace(value)


def _surrounding_ascii_whitespace(value: str) -> bool:
    return bool(value) and (
        ord(value[0]) in (9, 10, 11, 12, 13, 32) or ord(value[-1]) in (9, 10, 11, 12, 13, 32)
    )


def _signature_preimage(event: event_pb2.EventEnvelope) -> bytes:
    if not event.HasField("signature") or not event.signature.HasField("signed_at"):
        raise IntegrityError("INVALID_SIGNATURE_METADATA")
    signature = event.signature
    if len(event.content_hash) != 32 or not 0 <= signature.signed_at.nanos < 1_000_000_000:
        raise IntegrityError("INVALID_SIGNATURE_METADATA")
    algorithm = signature.algorithm.encode("utf-8")
    selected_key = bytes(signature.key_id)
    return b"".join(
        (
            _SIGNATURE_DOMAIN,
            struct.pack(">I", len(event.content_hash)),
            event.content_hash,
            struct.pack(">I", len(algorithm)),
            algorithm,
            struct.pack(">I", len(selected_key)),
            selected_key,
            struct.pack(">qI", signature.signed_at.seconds, signature.signed_at.nanos),
        )
    )


def _encode_event(event: event_pb2.EventEnvelope, *, include_integrity: bool) -> bytes:
    out = bytearray()
    _bytes_field(out, 1, event.event_id)
    _bytes_field(out, 2, event.tenant_id)
    _bytes_field(out, 3, event.site_id)
    _bytes_field(out, 4, event.source_actor_id)
    _bytes_field(out, 5, event.robot_id)
    _bytes_field(out, 6, event.robot_boot_id)
    if event.HasField("source_sequence"):
        _varint_field(out, 7, event.source_sequence, force=True)
    if event.HasField("observed_at"):
        _message_field(out, 8, _encode_timestamp(event.observed_at))
    if event.HasField("recorded_at"):
        _message_field(out, 9, _encode_timestamp(event.recorded_at))
    _varint_field(out, 10, event.clock_uncertainty_ms)
    if event.HasField("hlc"):
        _message_field(out, 11, _encode_hlc(event.hlc))
    _bytes_field(out, 12, event.event_type.encode())
    _bytes_field(out, 13, event.schema_version.encode())
    if event.HasField("payload"):
        _message_field(out, 14, _encode_any(event.payload))
    for value in event.causal_parent_ids:
        _bytes_field(out, 15, value, force=True)
    for value in event.evidence_refs:
        _message_field(out, 16, _encode_evidence_reference(value))
    _bytes_field(out, 17, event.trace_id)
    if include_integrity:
        _bytes_field(out, 18, event.content_hash)
        if event.HasField("signature"):
            _message_field(out, 19, _encode_signature(event.signature))
    _signed_varint_field(out, 20, event.privacy_class)
    _signed_varint_field(out, 21, event.retention_class)
    return bytes(out)


def _encode_timestamp(value: Timestamp) -> bytes:
    out = bytearray()
    _signed_varint_field(out, 1, value.seconds)
    _signed_varint_field(out, 2, value.nanos)
    return bytes(out)


def _encode_hlc(value: Message) -> bytes:
    out = bytearray()
    _signed_varint_field(out, 1, value.physical_time_ms)
    _varint_field(out, 2, value.logical_counter)
    _bytes_field(out, 3, value.node_id)
    _varint_field(out, 4, value.source_clock_uncertainty_ms)
    return bytes(out)


def _encode_any(value: Message) -> bytes:
    out = bytearray()
    _bytes_field(out, 1, value.type_url.encode())
    _bytes_field(out, 2, value.value)
    return bytes(out)


def _encode_evidence_reference(value: Message) -> bytes:
    out = bytearray()
    _bytes_field(out, 1, value.evidence_id)
    if value.HasField("start_time"):
        _message_field(out, 2, _encode_timestamp(value.start_time))
    if value.HasField("end_time"):
        _message_field(out, 3, _encode_timestamp(value.end_time))
    if value.HasField("frame_start"):
        _varint_field(out, 4, value.frame_start, force=True)
    if value.HasField("frame_end"):
        _varint_field(out, 5, value.frame_end, force=True)
    if value.HasField("region_2d"):
        _message_field(out, 6, _encode_region_2d(value.region_2d))
    if value.HasField("region_3d"):
        _message_field(out, 7, _encode_region_3d(value.region_3d))
    _bytes_field(out, 8, value.coordinate_frame.encode())
    _bytes_field(out, 9, value.channel_or_topic.encode())
    _bytes_field(out, 10, value.transcript_span.encode())
    if value.HasField("metadata"):
        _message_field(out, 11, _encode_struct(value.metadata))
    return bytes(out)


def _encode_region_2d(value: Message) -> bytes:
    out = bytearray()
    _double_field(out, 1, value.x)
    _double_field(out, 2, value.y)
    _double_field(out, 3, value.width)
    _double_field(out, 4, value.height)
    return bytes(out)


def _encode_region_3d(value: Message) -> bytes:
    out = bytearray()
    _bytes_field(out, 1, value.coordinate_frame.encode())
    _double_field(out, 2, value.min_x_m)
    _double_field(out, 3, value.min_y_m)
    _double_field(out, 4, value.min_z_m)
    _double_field(out, 5, value.max_x_m)
    _double_field(out, 6, value.max_y_m)
    _double_field(out, 7, value.max_z_m)
    return bytes(out)


def _encode_struct(value: Struct) -> bytes:
    out = bytearray()
    for map_key, child in sorted(value.fields.items(), key=lambda item: item[0].encode()):
        entry = bytearray()
        _bytes_field(entry, 1, map_key.encode())
        _message_field(entry, 2, _encode_value(child))
        _message_field(out, 1, bytes(entry))
    return bytes(out)


def _encode_value(value: Value) -> bytes:
    out = bytearray()
    kind = value.WhichOneof("kind")
    if kind == "null_value":
        _signed_varint_field(out, 1, value.null_value, force=True)
    elif kind == "number_value":
        if not math.isfinite(value.number_value):
            raise IntegrityError("NON_FINITE_METADATA_NUMBER")
        _double_field(out, 2, value.number_value, force=True)
    elif kind == "string_value":
        _bytes_field(out, 3, value.string_value.encode(), force=True)
    elif kind == "bool_value":
        _varint_field(out, 4, int(value.bool_value), force=True)
    elif kind == "struct_value":
        _message_field(out, 5, _encode_struct(value.struct_value))
    elif kind == "list_value":
        _message_field(out, 6, _encode_list(value.list_value))
    return bytes(out)


def _encode_list(value: ListValue) -> bytes:
    out = bytearray()
    for child in value.values:
        _message_field(out, 1, _encode_value(child))
    return bytes(out)


def _encode_signature(value: Message) -> bytes:
    out = bytearray()
    _bytes_field(out, 1, value.algorithm.encode())
    _bytes_field(out, 2, value.key_id)
    _bytes_field(out, 3, value.value)
    if value.HasField("signed_at"):
        _message_field(out, 4, _encode_timestamp(value.signed_at))
    return bytes(out)


def _signed_varint_field(out: bytearray, field: int, value: int, *, force: bool = False) -> None:
    if force or value != 0:
        _key(out, field, 0)
        _varint(out, value & ((1 << 64) - 1))


def _varint_field(out: bytearray, field: int, value: int, *, force: bool = False) -> None:
    if force or value != 0:
        _key(out, field, 0)
        _varint(out, value)


def _double_field(out: bytearray, field: int, value: float, *, force: bool = False) -> None:
    if force or value != 0.0:
        _key(out, field, 1)
        out.extend(struct.pack("<d", value))


def _bytes_field(out: bytearray, field: int, value: bytes, *, force: bool = False) -> None:
    if force or value:
        _key(out, field, 2)
        _varint(out, len(value))
        out.extend(value)


def _message_field(out: bytearray, field: int, value: bytes) -> None:
    _bytes_field(out, field, value, force=True)


def _key(out: bytearray, field: int, wire_type: int) -> None:
    _varint(out, field << 3 | wire_type)


def _varint(out: bytearray, value: int) -> None:
    while value >= 0x80:
        out.append(value & 0x7F | 0x80)
        value >>= 7
    out.append(value)
