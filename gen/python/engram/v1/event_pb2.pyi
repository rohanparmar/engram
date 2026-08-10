import datetime

from engram.v1 import common_pb2 as _common_pb2
from google.protobuf import any_pb2 as _any_pb2
from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class EvidenceKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EVIDENCE_KIND_UNSPECIFIED: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_MCAP: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_IMAGE: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_VIDEO_CLIP: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_AUDIO_CLIP: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_TRANSCRIPT: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_POINT_CLOUD: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_TELEMETRY: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_DOCUMENT: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_EXTERNAL_RECORD: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_MODEL_ARTIFACT: _ClassVar[EvidenceKind]
    EVIDENCE_KIND_HUMAN_ATTESTATION: _ClassVar[EvidenceKind]
EVIDENCE_KIND_UNSPECIFIED: EvidenceKind
EVIDENCE_KIND_MCAP: EvidenceKind
EVIDENCE_KIND_IMAGE: EvidenceKind
EVIDENCE_KIND_VIDEO_CLIP: EvidenceKind
EVIDENCE_KIND_AUDIO_CLIP: EvidenceKind
EVIDENCE_KIND_TRANSCRIPT: EvidenceKind
EVIDENCE_KIND_POINT_CLOUD: EvidenceKind
EVIDENCE_KIND_TELEMETRY: EvidenceKind
EVIDENCE_KIND_DOCUMENT: EvidenceKind
EVIDENCE_KIND_EXTERNAL_RECORD: EvidenceKind
EVIDENCE_KIND_MODEL_ARTIFACT: EvidenceKind
EVIDENCE_KIND_HUMAN_ATTESTATION: EvidenceKind

class EvidenceObject(_message.Message):
    __slots__ = ("evidence_id", "site_id", "kind", "uri", "mime_type", "byte_size", "sha256", "created_at", "encrypted", "key_reference", "retention_class", "privacy_class", "source_actor_id", "metadata")
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    KIND_FIELD_NUMBER: _ClassVar[int]
    URI_FIELD_NUMBER: _ClassVar[int]
    MIME_TYPE_FIELD_NUMBER: _ClassVar[int]
    BYTE_SIZE_FIELD_NUMBER: _ClassVar[int]
    SHA256_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    ENCRYPTED_FIELD_NUMBER: _ClassVar[int]
    KEY_REFERENCE_FIELD_NUMBER: _ClassVar[int]
    RETENTION_CLASS_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    METADATA_FIELD_NUMBER: _ClassVar[int]
    evidence_id: bytes
    site_id: bytes
    kind: EvidenceKind
    uri: str
    mime_type: str
    byte_size: int
    sha256: bytes
    created_at: _timestamp_pb2.Timestamp
    encrypted: bool
    key_reference: bytes
    retention_class: _common_pb2.RetentionClass
    privacy_class: _common_pb2.PrivacyClass
    source_actor_id: bytes
    metadata: _struct_pb2.Struct
    def __init__(self, evidence_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., kind: _Optional[_Union[EvidenceKind, str]] = ..., uri: _Optional[str] = ..., mime_type: _Optional[str] = ..., byte_size: _Optional[int] = ..., sha256: _Optional[bytes] = ..., created_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., encrypted: _Optional[bool] = ..., key_reference: _Optional[bytes] = ..., retention_class: _Optional[_Union[_common_pb2.RetentionClass, str]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., source_actor_id: _Optional[bytes] = ..., metadata: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class EventEnvelope(_message.Message):
    __slots__ = ("event_id", "tenant_id", "site_id", "source_actor_id", "robot_id", "robot_boot_id", "source_sequence", "observed_at", "recorded_at", "clock_uncertainty_ms", "hlc", "event_type", "schema_version", "payload", "causal_parent_ids", "evidence_refs", "trace_id", "content_hash", "signature", "privacy_class", "retention_class")
    EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_AT_FIELD_NUMBER: _ClassVar[int]
    RECORDED_AT_FIELD_NUMBER: _ClassVar[int]
    CLOCK_UNCERTAINTY_MS_FIELD_NUMBER: _ClassVar[int]
    HLC_FIELD_NUMBER: _ClassVar[int]
    EVENT_TYPE_FIELD_NUMBER: _ClassVar[int]
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    PAYLOAD_FIELD_NUMBER: _ClassVar[int]
    CAUSAL_PARENT_IDS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    TRACE_ID_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    RETENTION_CLASS_FIELD_NUMBER: _ClassVar[int]
    event_id: bytes
    tenant_id: bytes
    site_id: bytes
    source_actor_id: bytes
    robot_id: bytes
    robot_boot_id: bytes
    source_sequence: int
    observed_at: _timestamp_pb2.Timestamp
    recorded_at: _timestamp_pb2.Timestamp
    clock_uncertainty_ms: int
    hlc: _common_pb2.HybridLogicalClock
    event_type: str
    schema_version: str
    payload: _any_pb2.Any
    causal_parent_ids: _containers.RepeatedScalarFieldContainer[bytes]
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    trace_id: bytes
    content_hash: bytes
    signature: _common_pb2.Signature
    privacy_class: _common_pb2.PrivacyClass
    retention_class: _common_pb2.RetentionClass
    def __init__(self, event_id: _Optional[bytes] = ..., tenant_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., source_actor_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., robot_boot_id: _Optional[bytes] = ..., source_sequence: _Optional[int] = ..., observed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., recorded_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., clock_uncertainty_ms: _Optional[int] = ..., hlc: _Optional[_Union[_common_pb2.HybridLogicalClock, _Mapping]] = ..., event_type: _Optional[str] = ..., schema_version: _Optional[str] = ..., payload: _Optional[_Union[_any_pb2.Any, _Mapping]] = ..., causal_parent_ids: _Optional[_Iterable[bytes]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., trace_id: _Optional[bytes] = ..., content_hash: _Optional[bytes] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., retention_class: _Optional[_Union[_common_pb2.RetentionClass, str]] = ...) -> None: ...

class SchemaRegistryEntry(_message.Message):
    __slots__ = ("type_url", "schema_version", "owner", "compatibility_mode", "privacy_class_default", "retention_class_default", "validator_ids", "projection_handler", "descriptor_hash", "event_type")
    TYPE_URL_FIELD_NUMBER: _ClassVar[int]
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    OWNER_FIELD_NUMBER: _ClassVar[int]
    COMPATIBILITY_MODE_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_DEFAULT_FIELD_NUMBER: _ClassVar[int]
    RETENTION_CLASS_DEFAULT_FIELD_NUMBER: _ClassVar[int]
    VALIDATOR_IDS_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_HANDLER_FIELD_NUMBER: _ClassVar[int]
    DESCRIPTOR_HASH_FIELD_NUMBER: _ClassVar[int]
    EVENT_TYPE_FIELD_NUMBER: _ClassVar[int]
    type_url: str
    schema_version: str
    owner: str
    compatibility_mode: str
    privacy_class_default: _common_pb2.PrivacyClass
    retention_class_default: _common_pb2.RetentionClass
    validator_ids: _containers.RepeatedScalarFieldContainer[bytes]
    projection_handler: str
    descriptor_hash: bytes
    event_type: str
    def __init__(self, type_url: _Optional[str] = ..., schema_version: _Optional[str] = ..., owner: _Optional[str] = ..., compatibility_mode: _Optional[str] = ..., privacy_class_default: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., retention_class_default: _Optional[_Union[_common_pb2.RetentionClass, str]] = ..., validator_ids: _Optional[_Iterable[bytes]] = ..., projection_handler: _Optional[str] = ..., descriptor_hash: _Optional[bytes] = ..., event_type: _Optional[str] = ...) -> None: ...
