import datetime

from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import event_pb2 as _event_pb2
from engram.v1 import robot_manifest_pb2 as _robot_manifest_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class Compression(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    COMPRESSION_UNSPECIFIED: _ClassVar[Compression]
    COMPRESSION_NONE: _ClassVar[Compression]
    COMPRESSION_GZIP: _ClassVar[Compression]
    COMPRESSION_ZSTD: _ClassVar[Compression]

class EventAppendStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EVENT_APPEND_STATUS_UNSPECIFIED: _ClassVar[EventAppendStatus]
    EVENT_APPEND_STATUS_ACCEPTED: _ClassVar[EventAppendStatus]
    EVENT_APPEND_STATUS_DUPLICATE: _ClassVar[EventAppendStatus]
    EVENT_APPEND_STATUS_REJECTED: _ClassVar[EventAppendStatus]
    EVENT_APPEND_STATUS_QUARANTINED: _ClassVar[EventAppendStatus]
    EVENT_APPEND_STATUS_RETRYABLE_ERROR: _ClassVar[EventAppendStatus]

class EventAppendReasonCode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EVENT_APPEND_REASON_CODE_UNSPECIFIED: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_UNKNOWN_SCHEMA: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_INTEGRITY_OR_SOURCE_REJECTED: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_STALE_POLICY_MATCH: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_IDENTITY_CONFLICT: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_BATCH_HASH_MISMATCH: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_UNSUPPORTED_COMPRESSION: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_IDEMPOTENCY_CONFLICT: _ClassVar[EventAppendReasonCode]
    EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE: _ClassVar[EventAppendReasonCode]

class EventAdmissionScope(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EVENT_ADMISSION_SCOPE_UNSPECIFIED: _ClassVar[EventAdmissionScope]
    EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY: _ClassVar[EventAdmissionScope]

class BackpressureDirective(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    BACKPRESSURE_DIRECTIVE_UNSPECIFIED: _ClassVar[BackpressureDirective]
    BACKPRESSURE_DIRECTIVE_REDUCE_BATCH_SIZE: _ClassVar[BackpressureDirective]
    BACKPRESSURE_DIRECTIVE_PAUSE_EVIDENCE_UPLOAD: _ClassVar[BackpressureDirective]
    BACKPRESSURE_DIRECTIVE_METADATA_ONLY: _ClassVar[BackpressureDirective]
    BACKPRESSURE_DIRECTIVE_RETAIN_SELECTED_LOCALLY: _ClassVar[BackpressureDirective]
    BACKPRESSURE_DIRECTIVE_DROP_POLICY_PERMITTED_PAYLOADS: _ClassVar[BackpressureDirective]
COMPRESSION_UNSPECIFIED: Compression
COMPRESSION_NONE: Compression
COMPRESSION_GZIP: Compression
COMPRESSION_ZSTD: Compression
EVENT_APPEND_STATUS_UNSPECIFIED: EventAppendStatus
EVENT_APPEND_STATUS_ACCEPTED: EventAppendStatus
EVENT_APPEND_STATUS_DUPLICATE: EventAppendStatus
EVENT_APPEND_STATUS_REJECTED: EventAppendStatus
EVENT_APPEND_STATUS_QUARANTINED: EventAppendStatus
EVENT_APPEND_STATUS_RETRYABLE_ERROR: EventAppendStatus
EVENT_APPEND_REASON_CODE_UNSPECIFIED: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_UNKNOWN_SCHEMA: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_INTEGRITY_OR_SOURCE_REJECTED: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_STALE_POLICY_MATCH: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_IDENTITY_CONFLICT: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_BATCH_HASH_MISMATCH: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_UNSUPPORTED_COMPRESSION: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_IDEMPOTENCY_CONFLICT: EventAppendReasonCode
EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE: EventAppendReasonCode
EVENT_ADMISSION_SCOPE_UNSPECIFIED: EventAdmissionScope
EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY: EventAdmissionScope
BACKPRESSURE_DIRECTIVE_UNSPECIFIED: BackpressureDirective
BACKPRESSURE_DIRECTIVE_REDUCE_BATCH_SIZE: BackpressureDirective
BACKPRESSURE_DIRECTIVE_PAUSE_EVIDENCE_UPLOAD: BackpressureDirective
BACKPRESSURE_DIRECTIVE_METADATA_ONLY: BackpressureDirective
BACKPRESSURE_DIRECTIVE_RETAIN_SELECTED_LOCALLY: BackpressureDirective
BACKPRESSURE_DIRECTIVE_DROP_POLICY_PERMITTED_PAYLOADS: BackpressureDirective

class EventAppendResult(_message.Message):
    __slots__ = ("event_id", "status", "error", "reason_code", "admission_scope")
    EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    REASON_CODE_FIELD_NUMBER: _ClassVar[int]
    ADMISSION_SCOPE_FIELD_NUMBER: _ClassVar[int]
    event_id: bytes
    status: EventAppendStatus
    error: _common_pb2.ErrorDetail
    reason_code: EventAppendReasonCode
    admission_scope: EventAdmissionScope
    def __init__(self, event_id: _Optional[bytes] = ..., status: _Optional[_Union[EventAppendStatus, str]] = ..., error: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ..., reason_code: _Optional[_Union[EventAppendReasonCode, str]] = ..., admission_scope: _Optional[_Union[EventAdmissionScope, str]] = ...) -> None: ...

class AppendEventsRequest(_message.Message):
    __slots__ = ("context", "robot_boot_id", "events", "compression", "batch_hash", "event_wires")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    ROBOT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    EVENTS_FIELD_NUMBER: _ClassVar[int]
    COMPRESSION_FIELD_NUMBER: _ClassVar[int]
    BATCH_HASH_FIELD_NUMBER: _ClassVar[int]
    EVENT_WIRES_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    robot_boot_id: bytes
    events: _containers.RepeatedCompositeFieldContainer[_event_pb2.EventEnvelope]
    compression: Compression
    batch_hash: bytes
    event_wires: _containers.RepeatedScalarFieldContainer[bytes]
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., robot_boot_id: _Optional[bytes] = ..., events: _Optional[_Iterable[_Union[_event_pb2.EventEnvelope, _Mapping]]] = ..., compression: _Optional[_Union[Compression, str]] = ..., batch_hash: _Optional[bytes] = ..., event_wires: _Optional[_Iterable[bytes]] = ...) -> None: ...

class AppendEventsResponse(_message.Message):
    __slots__ = ("results", "highest_durable_source_sequence", "update_hints", "server_time")
    RESULTS_FIELD_NUMBER: _ClassVar[int]
    HIGHEST_DURABLE_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    UPDATE_HINTS_FIELD_NUMBER: _ClassVar[int]
    SERVER_TIME_FIELD_NUMBER: _ClassVar[int]
    results: _containers.RepeatedCompositeFieldContainer[EventAppendResult]
    highest_durable_source_sequence: int
    update_hints: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    server_time: _timestamp_pb2.Timestamp
    def __init__(self, results: _Optional[_Iterable[_Union[EventAppendResult, _Mapping]]] = ..., highest_durable_source_sequence: _Optional[int] = ..., update_hints: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., server_time: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class SyncHello(_message.Message):
    __slots__ = ("robot_manifest", "robot_boot_id", "supported_protocol_versions", "last_acknowledged_source_sequence", "local_artifact_versions", "available_disk_bytes", "network_class", "clock_estimate")
    ROBOT_MANIFEST_FIELD_NUMBER: _ClassVar[int]
    ROBOT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    SUPPORTED_PROTOCOL_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    LAST_ACKNOWLEDGED_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    LOCAL_ARTIFACT_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    AVAILABLE_DISK_BYTES_FIELD_NUMBER: _ClassVar[int]
    NETWORK_CLASS_FIELD_NUMBER: _ClassVar[int]
    CLOCK_ESTIMATE_FIELD_NUMBER: _ClassVar[int]
    robot_manifest: _robot_manifest_pb2.RobotManifest
    robot_boot_id: bytes
    supported_protocol_versions: _containers.RepeatedScalarFieldContainer[str]
    last_acknowledged_source_sequence: int
    local_artifact_versions: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    available_disk_bytes: int
    network_class: str
    clock_estimate: _common_pb2.HybridLogicalClock
    def __init__(self, robot_manifest: _Optional[_Union[_robot_manifest_pb2.RobotManifest, _Mapping]] = ..., robot_boot_id: _Optional[bytes] = ..., supported_protocol_versions: _Optional[_Iterable[str]] = ..., last_acknowledged_source_sequence: _Optional[int] = ..., local_artifact_versions: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., available_disk_bytes: _Optional[int] = ..., network_class: _Optional[str] = ..., clock_estimate: _Optional[_Union[_common_pb2.HybridLogicalClock, _Mapping]] = ...) -> None: ...

class SyncHelloAck(_message.Message):
    __slots__ = ("selected_protocol_version", "next_required_source_sequence", "site_artifact_versions", "upload_priorities", "maximum_event_batch_size", "maximum_evidence_batch_bytes", "clock_estimate")
    SELECTED_PROTOCOL_VERSION_FIELD_NUMBER: _ClassVar[int]
    NEXT_REQUIRED_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    SITE_ARTIFACT_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    UPLOAD_PRIORITIES_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_EVENT_BATCH_SIZE_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_EVIDENCE_BATCH_BYTES_FIELD_NUMBER: _ClassVar[int]
    CLOCK_ESTIMATE_FIELD_NUMBER: _ClassVar[int]
    selected_protocol_version: str
    next_required_source_sequence: int
    site_artifact_versions: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    upload_priorities: _containers.RepeatedScalarFieldContainer[str]
    maximum_event_batch_size: int
    maximum_evidence_batch_bytes: int
    clock_estimate: _common_pb2.HybridLogicalClock
    def __init__(self, selected_protocol_version: _Optional[str] = ..., next_required_source_sequence: _Optional[int] = ..., site_artifact_versions: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., upload_priorities: _Optional[_Iterable[str]] = ..., maximum_event_batch_size: _Optional[int] = ..., maximum_evidence_batch_bytes: _Optional[int] = ..., clock_estimate: _Optional[_Union[_common_pb2.HybridLogicalClock, _Mapping]] = ...) -> None: ...

class SyncEventBatch(_message.Message):
    __slots__ = ("batch_id", "events", "compression", "batch_hash")
    BATCH_ID_FIELD_NUMBER: _ClassVar[int]
    EVENTS_FIELD_NUMBER: _ClassVar[int]
    COMPRESSION_FIELD_NUMBER: _ClassVar[int]
    BATCH_HASH_FIELD_NUMBER: _ClassVar[int]
    batch_id: bytes
    events: _containers.RepeatedCompositeFieldContainer[_event_pb2.EventEnvelope]
    compression: Compression
    batch_hash: bytes
    def __init__(self, batch_id: _Optional[bytes] = ..., events: _Optional[_Iterable[_Union[_event_pb2.EventEnvelope, _Mapping]]] = ..., compression: _Optional[_Union[Compression, str]] = ..., batch_hash: _Optional[bytes] = ...) -> None: ...

class SyncEventAck(_message.Message):
    __slots__ = ("batch_id", "results", "highest_durable_source_sequence")
    BATCH_ID_FIELD_NUMBER: _ClassVar[int]
    RESULTS_FIELD_NUMBER: _ClassVar[int]
    HIGHEST_DURABLE_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    batch_id: bytes
    results: _containers.RepeatedCompositeFieldContainer[EventAppendResult]
    highest_durable_source_sequence: int
    def __init__(self, batch_id: _Optional[bytes] = ..., results: _Optional[_Iterable[_Union[EventAppendResult, _Mapping]]] = ..., highest_durable_source_sequence: _Optional[int] = ...) -> None: ...

class EvidenceManifest(_message.Message):
    __slots__ = ("evidence", "manifest_hash")
    EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_HASH_FIELD_NUMBER: _ClassVar[int]
    evidence: _containers.RepeatedCompositeFieldContainer[_event_pb2.EvidenceObject]
    manifest_hash: bytes
    def __init__(self, evidence: _Optional[_Iterable[_Union[_event_pb2.EvidenceObject, _Mapping]]] = ..., manifest_hash: _Optional[bytes] = ...) -> None: ...

class EvidenceUploadTicket(_message.Message):
    __slots__ = ("evidence_id", "upload_uri", "expires_at", "maximum_bytes", "required_headers")
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    UPLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_BYTES_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_HEADERS_FIELD_NUMBER: _ClassVar[int]
    evidence_id: bytes
    upload_uri: str
    expires_at: _timestamp_pb2.Timestamp
    maximum_bytes: int
    required_headers: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, evidence_id: _Optional[bytes] = ..., upload_uri: _Optional[str] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., maximum_bytes: _Optional[int] = ..., required_headers: _Optional[_Iterable[str]] = ...) -> None: ...

class SnapshotRequest(_message.Message):
    __slots__ = ("snapshot_id", "projection_names", "resume_cursor")
    SNAPSHOT_ID_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_NAMES_FIELD_NUMBER: _ClassVar[int]
    RESUME_CURSOR_FIELD_NUMBER: _ClassVar[int]
    snapshot_id: bytes
    projection_names: _containers.RepeatedScalarFieldContainer[str]
    resume_cursor: bytes
    def __init__(self, snapshot_id: _Optional[bytes] = ..., projection_names: _Optional[_Iterable[str]] = ..., resume_cursor: _Optional[bytes] = ...) -> None: ...

class SnapshotChunk(_message.Message):
    __slots__ = ("snapshot_id", "chunk_index", "payload", "payload_hash", "final_chunk")
    SNAPSHOT_ID_FIELD_NUMBER: _ClassVar[int]
    CHUNK_INDEX_FIELD_NUMBER: _ClassVar[int]
    PAYLOAD_FIELD_NUMBER: _ClassVar[int]
    PAYLOAD_HASH_FIELD_NUMBER: _ClassVar[int]
    FINAL_CHUNK_FIELD_NUMBER: _ClassVar[int]
    snapshot_id: bytes
    chunk_index: int
    payload: bytes
    payload_hash: bytes
    final_chunk: bool
    def __init__(self, snapshot_id: _Optional[bytes] = ..., chunk_index: _Optional[int] = ..., payload: _Optional[bytes] = ..., payload_hash: _Optional[bytes] = ..., final_chunk: _Optional[bool] = ...) -> None: ...

class PolicyUpdate(_message.Message):
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ...) -> None: ...

class ModelUpdate(_message.Message):
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ...) -> None: ...

class RiskProfileUpdate(_message.Message):
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ...) -> None: ...

class SchemaUpdate(_message.Message):
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ...) -> None: ...

class SyncTombstone(_message.Message):
    __slots__ = ("deleted_object_id", "deleted_at", "authority_id", "reason", "affected_derived_artifact_ids", "completion_state")
    DELETED_OBJECT_ID_FIELD_NUMBER: _ClassVar[int]
    DELETED_AT_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_ID_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    AFFECTED_DERIVED_ARTIFACT_IDS_FIELD_NUMBER: _ClassVar[int]
    COMPLETION_STATE_FIELD_NUMBER: _ClassVar[int]
    deleted_object_id: bytes
    deleted_at: _timestamp_pb2.Timestamp
    authority_id: bytes
    reason: str
    affected_derived_artifact_ids: _containers.RepeatedScalarFieldContainer[bytes]
    completion_state: str
    def __init__(self, deleted_object_id: _Optional[bytes] = ..., deleted_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., authority_id: _Optional[bytes] = ..., reason: _Optional[str] = ..., affected_derived_artifact_ids: _Optional[_Iterable[bytes]] = ..., completion_state: _Optional[str] = ...) -> None: ...

class SyncHeartbeat(_message.Message):
    __slots__ = ("sent_at", "clock", "last_local_source_sequence", "last_acknowledged_source_sequence")
    SENT_AT_FIELD_NUMBER: _ClassVar[int]
    CLOCK_FIELD_NUMBER: _ClassVar[int]
    LAST_LOCAL_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    LAST_ACKNOWLEDGED_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    sent_at: _timestamp_pb2.Timestamp
    clock: _common_pb2.HybridLogicalClock
    last_local_source_sequence: int
    last_acknowledged_source_sequence: int
    def __init__(self, sent_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., clock: _Optional[_Union[_common_pb2.HybridLogicalClock, _Mapping]] = ..., last_local_source_sequence: _Optional[int] = ..., last_acknowledged_source_sequence: _Optional[int] = ...) -> None: ...

class SyncBackpressure(_message.Message):
    __slots__ = ("directive", "recommended_batch_size", "retry_after_ms", "safe_reason")
    DIRECTIVE_FIELD_NUMBER: _ClassVar[int]
    RECOMMENDED_BATCH_SIZE_FIELD_NUMBER: _ClassVar[int]
    RETRY_AFTER_MS_FIELD_NUMBER: _ClassVar[int]
    SAFE_REASON_FIELD_NUMBER: _ClassVar[int]
    directive: BackpressureDirective
    recommended_batch_size: int
    retry_after_ms: int
    safe_reason: str
    def __init__(self, directive: _Optional[_Union[BackpressureDirective, str]] = ..., recommended_batch_size: _Optional[int] = ..., retry_after_ms: _Optional[int] = ..., safe_reason: _Optional[str] = ...) -> None: ...

class SyncError(_message.Message):
    __slots__ = ("detail", "stream_terminal")
    DETAIL_FIELD_NUMBER: _ClassVar[int]
    STREAM_TERMINAL_FIELD_NUMBER: _ClassVar[int]
    detail: _common_pb2.ErrorDetail
    stream_terminal: bool
    def __init__(self, detail: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ..., stream_terminal: _Optional[bool] = ...) -> None: ...

class SyncGoodbye(_message.Message):
    __slots__ = ("safe_reason", "clean_shutdown")
    SAFE_REASON_FIELD_NUMBER: _ClassVar[int]
    CLEAN_SHUTDOWN_FIELD_NUMBER: _ClassVar[int]
    safe_reason: str
    clean_shutdown: bool
    def __init__(self, safe_reason: _Optional[str] = ..., clean_shutdown: _Optional[bool] = ...) -> None: ...

class SyncMessage(_message.Message):
    __slots__ = ("message_id", "trace_id", "hello", "hello_ack", "event_batch", "event_ack", "evidence_manifest", "evidence_upload_ticket", "snapshot_request", "snapshot_chunk", "policy_update", "model_update", "risk_profile_update", "schema_update", "tombstone", "heartbeat", "backpressure", "error", "goodbye")
    MESSAGE_ID_FIELD_NUMBER: _ClassVar[int]
    TRACE_ID_FIELD_NUMBER: _ClassVar[int]
    HELLO_FIELD_NUMBER: _ClassVar[int]
    HELLO_ACK_FIELD_NUMBER: _ClassVar[int]
    EVENT_BATCH_FIELD_NUMBER: _ClassVar[int]
    EVENT_ACK_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_MANIFEST_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_UPLOAD_TICKET_FIELD_NUMBER: _ClassVar[int]
    SNAPSHOT_REQUEST_FIELD_NUMBER: _ClassVar[int]
    SNAPSHOT_CHUNK_FIELD_NUMBER: _ClassVar[int]
    POLICY_UPDATE_FIELD_NUMBER: _ClassVar[int]
    MODEL_UPDATE_FIELD_NUMBER: _ClassVar[int]
    RISK_PROFILE_UPDATE_FIELD_NUMBER: _ClassVar[int]
    SCHEMA_UPDATE_FIELD_NUMBER: _ClassVar[int]
    TOMBSTONE_FIELD_NUMBER: _ClassVar[int]
    HEARTBEAT_FIELD_NUMBER: _ClassVar[int]
    BACKPRESSURE_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    GOODBYE_FIELD_NUMBER: _ClassVar[int]
    message_id: bytes
    trace_id: bytes
    hello: SyncHello
    hello_ack: SyncHelloAck
    event_batch: SyncEventBatch
    event_ack: SyncEventAck
    evidence_manifest: EvidenceManifest
    evidence_upload_ticket: EvidenceUploadTicket
    snapshot_request: SnapshotRequest
    snapshot_chunk: SnapshotChunk
    policy_update: PolicyUpdate
    model_update: ModelUpdate
    risk_profile_update: RiskProfileUpdate
    schema_update: SchemaUpdate
    tombstone: SyncTombstone
    heartbeat: SyncHeartbeat
    backpressure: SyncBackpressure
    error: SyncError
    goodbye: SyncGoodbye
    def __init__(self, message_id: _Optional[bytes] = ..., trace_id: _Optional[bytes] = ..., hello: _Optional[_Union[SyncHello, _Mapping]] = ..., hello_ack: _Optional[_Union[SyncHelloAck, _Mapping]] = ..., event_batch: _Optional[_Union[SyncEventBatch, _Mapping]] = ..., event_ack: _Optional[_Union[SyncEventAck, _Mapping]] = ..., evidence_manifest: _Optional[_Union[EvidenceManifest, _Mapping]] = ..., evidence_upload_ticket: _Optional[_Union[EvidenceUploadTicket, _Mapping]] = ..., snapshot_request: _Optional[_Union[SnapshotRequest, _Mapping]] = ..., snapshot_chunk: _Optional[_Union[SnapshotChunk, _Mapping]] = ..., policy_update: _Optional[_Union[PolicyUpdate, _Mapping]] = ..., model_update: _Optional[_Union[ModelUpdate, _Mapping]] = ..., risk_profile_update: _Optional[_Union[RiskProfileUpdate, _Mapping]] = ..., schema_update: _Optional[_Union[SchemaUpdate, _Mapping]] = ..., tombstone: _Optional[_Union[SyncTombstone, _Mapping]] = ..., heartbeat: _Optional[_Union[SyncHeartbeat, _Mapping]] = ..., backpressure: _Optional[_Union[SyncBackpressure, _Mapping]] = ..., error: _Optional[_Union[SyncError, _Mapping]] = ..., goodbye: _Optional[_Union[SyncGoodbye, _Mapping]] = ...) -> None: ...
