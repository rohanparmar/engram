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

class HubDurabilityAuthority(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HUB_DURABILITY_AUTHORITY_UNSPECIFIED: _ClassVar[HubDurabilityAuthority]
    HUB_DURABILITY_AUTHORITY_LOCAL_DEVELOPMENT_ONLY: _ClassVar[HubDurabilityAuthority]
    HUB_DURABILITY_AUTHORITY_AUTHENTICATED_HUB: _ClassVar[HubDurabilityAuthority]

class EvidenceManifestStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EVIDENCE_MANIFEST_STATUS_UNSPECIFIED: _ClassVar[EvidenceManifestStatus]
    EVIDENCE_MANIFEST_STATUS_UPLOAD_REQUIRED: _ClassVar[EvidenceManifestStatus]
    EVIDENCE_MANIFEST_STATUS_ALREADY_DURABLE: _ClassVar[EvidenceManifestStatus]
    EVIDENCE_MANIFEST_STATUS_REJECTED: _ClassVar[EvidenceManifestStatus]
    EVIDENCE_MANIFEST_STATUS_RETRYABLE_ERROR: _ClassVar[EvidenceManifestStatus]

class ArtifactPackageStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ARTIFACT_PACKAGE_STATUS_UNSPECIFIED: _ClassVar[ArtifactPackageStatus]
    ARTIFACT_PACKAGE_STATUS_DOWNLOADED: _ClassVar[ArtifactPackageStatus]
    ARTIFACT_PACKAGE_STATUS_VERIFIED: _ClassVar[ArtifactPackageStatus]
    ARTIFACT_PACKAGE_STATUS_STAGED: _ClassVar[ArtifactPackageStatus]
    ARTIFACT_PACKAGE_STATUS_ACTIVATED: _ClassVar[ArtifactPackageStatus]
    ARTIFACT_PACKAGE_STATUS_REJECTED: _ClassVar[ArtifactPackageStatus]
    ARTIFACT_PACKAGE_STATUS_ROLLED_BACK: _ClassVar[ArtifactPackageStatus]

class SyncLane(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    SYNC_LANE_UNSPECIFIED: _ClassVar[SyncLane]
    SYNC_LANE_EVENTS: _ClassVar[SyncLane]
    SYNC_LANE_EVIDENCE: _ClassVar[SyncLane]
    SYNC_LANE_SNAPSHOTS: _ClassVar[SyncLane]
    SYNC_LANE_ARTIFACT_PACKAGES: _ClassVar[SyncLane]

class SyncDirectiveStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    SYNC_DIRECTIVE_STATUS_UNSPECIFIED: _ClassVar[SyncDirectiveStatus]
    SYNC_DIRECTIVE_STATUS_APPLIED: _ClassVar[SyncDirectiveStatus]
    SYNC_DIRECTIVE_STATUS_REJECTED: _ClassVar[SyncDirectiveStatus]
    SYNC_DIRECTIVE_STATUS_SUPERSEDED: _ClassVar[SyncDirectiveStatus]
    SYNC_DIRECTIVE_STATUS_EXPIRED: _ClassVar[SyncDirectiveStatus]

class EdgeRuntimeObservationStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_OBSERVATION_STATUS_UNSPECIFIED: _ClassVar[EdgeRuntimeObservationStatus]
    EDGE_RUNTIME_OBSERVATION_STATUS_REPORTED: _ClassVar[EdgeRuntimeObservationStatus]
    EDGE_RUNTIME_OBSERVATION_STATUS_UNKNOWN: _ClassVar[EdgeRuntimeObservationStatus]
    EDGE_RUNTIME_OBSERVATION_STATUS_NOT_REPORTED: _ClassVar[EdgeRuntimeObservationStatus]

class EdgeRuntimeDegradedMode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_DEGRADED_MODE_UNSPECIFIED: _ClassVar[EdgeRuntimeDegradedMode]
    EDGE_RUNTIME_DEGRADED_MODE_NORMAL: _ClassVar[EdgeRuntimeDegradedMode]
    EDGE_RUNTIME_DEGRADED_MODE_OFFLINE_READY: _ClassVar[EdgeRuntimeDegradedMode]
    EDGE_RUNTIME_DEGRADED_MODE_VERIFY_ONLY: _ClassVar[EdgeRuntimeDegradedMode]
    EDGE_RUNTIME_DEGRADED_MODE_ABSTAIN_PROTECTED: _ClassVar[EdgeRuntimeDegradedMode]
    EDGE_RUNTIME_DEGRADED_MODE_SAFE_STOP_MEMORY: _ClassVar[EdgeRuntimeDegradedMode]

class EdgeRuntimeDegradedReasonCode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_DEGRADED_REASON_CODE_UNSPECIFIED: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_HUB_DISCONNECTED: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_POLICY_MISSING: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_POLICY_STALE: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_AUTHORITY_MISSING: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_AUTHORITY_STALE: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_REQUIRED_MODEL_UNAVAILABLE: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_CALIBRATION_STALE: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_EVIDENCE_UNAVAILABLE: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_CLOCK_UNCERTAIN: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_STORAGE_CONSTRAINED: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_STORAGE_CRITICAL: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_SENSOR_UNAVAILABLE: _ClassVar[EdgeRuntimeDegradedReasonCode]
    EDGE_RUNTIME_DEGRADED_REASON_CODE_STATE_INVARIANT_VIOLATION: _ClassVar[EdgeRuntimeDegradedReasonCode]

class EdgeRuntimeDurableCapturePosture(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_UNSPECIFIED: _ClassVar[EdgeRuntimeDurableCapturePosture]
    EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_NO_ADDITIONAL_RESTRICTION: _ClassVar[EdgeRuntimeDurableCapturePosture]
    EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_METADATA_ONLY: _ClassVar[EdgeRuntimeDurableCapturePosture]
    EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_REFUSE_NEW_CANONICAL_WRITES: _ClassVar[EdgeRuntimeDurableCapturePosture]

class EdgeRuntimeMemoryReadPosture(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_MEMORY_READ_POSTURE_UNSPECIFIED: _ClassVar[EdgeRuntimeMemoryReadPosture]
    EDGE_RUNTIME_MEMORY_READ_POSTURE_NO_ADDITIONAL_RESTRICTION: _ClassVar[EdgeRuntimeMemoryReadPosture]
    EDGE_RUNTIME_MEMORY_READ_POSTURE_REFUSE_MEMORY_DEPENDENT: _ClassVar[EdgeRuntimeMemoryReadPosture]

class EdgeRuntimeVerificationPosture(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_VERIFICATION_POSTURE_UNSPECIFIED: _ClassVar[EdgeRuntimeVerificationPosture]
    EDGE_RUNTIME_VERIFICATION_POSTURE_NOT_CONFIGURED: _ClassVar[EdgeRuntimeVerificationPosture]
    EDGE_RUNTIME_VERIFICATION_POSTURE_NO_ADDITIONAL_RESTRICTION: _ClassVar[EdgeRuntimeVerificationPosture]
    EDGE_RUNTIME_VERIFICATION_POSTURE_REQUIRED: _ClassVar[EdgeRuntimeVerificationPosture]
    EDGE_RUNTIME_VERIFICATION_POSTURE_UNAVAILABLE: _ClassVar[EdgeRuntimeVerificationPosture]
    EDGE_RUNTIME_VERIFICATION_POSTURE_REFUSE_MEMORY_DEPENDENT: _ClassVar[EdgeRuntimeVerificationPosture]

class EdgeRuntimeProtectedActionPosture(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_UNSPECIFIED: _ClassVar[EdgeRuntimeProtectedActionPosture]
    EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_NOT_CONFIGURED: _ClassVar[EdgeRuntimeProtectedActionPosture]
    EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_NO_ADDITIONAL_RESTRICTION: _ClassVar[EdgeRuntimeProtectedActionPosture]
    EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_OFFLINE_CAPABLE_ONLY: _ClassVar[EdgeRuntimeProtectedActionPosture]
    EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_INDEPENDENT_VERIFICATION_REQUIRED: _ClassVar[EdgeRuntimeProtectedActionPosture]
    EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_ABSTAIN_OR_DENY: _ClassVar[EdgeRuntimeProtectedActionPosture]
    EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_REFUSE_MEMORY_DEPENDENT: _ClassVar[EdgeRuntimeProtectedActionPosture]

class EdgeRuntimeArtifactStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EDGE_RUNTIME_ARTIFACT_STATUS_UNSPECIFIED: _ClassVar[EdgeRuntimeArtifactStatus]
    EDGE_RUNTIME_ARTIFACT_STATUS_DECLARED_ASSERTION: _ClassVar[EdgeRuntimeArtifactStatus]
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
HUB_DURABILITY_AUTHORITY_UNSPECIFIED: HubDurabilityAuthority
HUB_DURABILITY_AUTHORITY_LOCAL_DEVELOPMENT_ONLY: HubDurabilityAuthority
HUB_DURABILITY_AUTHORITY_AUTHENTICATED_HUB: HubDurabilityAuthority
EVIDENCE_MANIFEST_STATUS_UNSPECIFIED: EvidenceManifestStatus
EVIDENCE_MANIFEST_STATUS_UPLOAD_REQUIRED: EvidenceManifestStatus
EVIDENCE_MANIFEST_STATUS_ALREADY_DURABLE: EvidenceManifestStatus
EVIDENCE_MANIFEST_STATUS_REJECTED: EvidenceManifestStatus
EVIDENCE_MANIFEST_STATUS_RETRYABLE_ERROR: EvidenceManifestStatus
ARTIFACT_PACKAGE_STATUS_UNSPECIFIED: ArtifactPackageStatus
ARTIFACT_PACKAGE_STATUS_DOWNLOADED: ArtifactPackageStatus
ARTIFACT_PACKAGE_STATUS_VERIFIED: ArtifactPackageStatus
ARTIFACT_PACKAGE_STATUS_STAGED: ArtifactPackageStatus
ARTIFACT_PACKAGE_STATUS_ACTIVATED: ArtifactPackageStatus
ARTIFACT_PACKAGE_STATUS_REJECTED: ArtifactPackageStatus
ARTIFACT_PACKAGE_STATUS_ROLLED_BACK: ArtifactPackageStatus
SYNC_LANE_UNSPECIFIED: SyncLane
SYNC_LANE_EVENTS: SyncLane
SYNC_LANE_EVIDENCE: SyncLane
SYNC_LANE_SNAPSHOTS: SyncLane
SYNC_LANE_ARTIFACT_PACKAGES: SyncLane
SYNC_DIRECTIVE_STATUS_UNSPECIFIED: SyncDirectiveStatus
SYNC_DIRECTIVE_STATUS_APPLIED: SyncDirectiveStatus
SYNC_DIRECTIVE_STATUS_REJECTED: SyncDirectiveStatus
SYNC_DIRECTIVE_STATUS_SUPERSEDED: SyncDirectiveStatus
SYNC_DIRECTIVE_STATUS_EXPIRED: SyncDirectiveStatus
EDGE_RUNTIME_OBSERVATION_STATUS_UNSPECIFIED: EdgeRuntimeObservationStatus
EDGE_RUNTIME_OBSERVATION_STATUS_REPORTED: EdgeRuntimeObservationStatus
EDGE_RUNTIME_OBSERVATION_STATUS_UNKNOWN: EdgeRuntimeObservationStatus
EDGE_RUNTIME_OBSERVATION_STATUS_NOT_REPORTED: EdgeRuntimeObservationStatus
EDGE_RUNTIME_DEGRADED_MODE_UNSPECIFIED: EdgeRuntimeDegradedMode
EDGE_RUNTIME_DEGRADED_MODE_NORMAL: EdgeRuntimeDegradedMode
EDGE_RUNTIME_DEGRADED_MODE_OFFLINE_READY: EdgeRuntimeDegradedMode
EDGE_RUNTIME_DEGRADED_MODE_VERIFY_ONLY: EdgeRuntimeDegradedMode
EDGE_RUNTIME_DEGRADED_MODE_ABSTAIN_PROTECTED: EdgeRuntimeDegradedMode
EDGE_RUNTIME_DEGRADED_MODE_SAFE_STOP_MEMORY: EdgeRuntimeDegradedMode
EDGE_RUNTIME_DEGRADED_REASON_CODE_UNSPECIFIED: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_HUB_DISCONNECTED: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_POLICY_MISSING: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_POLICY_STALE: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_AUTHORITY_MISSING: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_AUTHORITY_STALE: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_REQUIRED_MODEL_UNAVAILABLE: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_CALIBRATION_STALE: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_EVIDENCE_UNAVAILABLE: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_CLOCK_UNCERTAIN: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_STORAGE_CONSTRAINED: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_STORAGE_CRITICAL: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_SENSOR_UNAVAILABLE: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DEGRADED_REASON_CODE_STATE_INVARIANT_VIOLATION: EdgeRuntimeDegradedReasonCode
EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_UNSPECIFIED: EdgeRuntimeDurableCapturePosture
EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_NO_ADDITIONAL_RESTRICTION: EdgeRuntimeDurableCapturePosture
EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_METADATA_ONLY: EdgeRuntimeDurableCapturePosture
EDGE_RUNTIME_DURABLE_CAPTURE_POSTURE_REFUSE_NEW_CANONICAL_WRITES: EdgeRuntimeDurableCapturePosture
EDGE_RUNTIME_MEMORY_READ_POSTURE_UNSPECIFIED: EdgeRuntimeMemoryReadPosture
EDGE_RUNTIME_MEMORY_READ_POSTURE_NO_ADDITIONAL_RESTRICTION: EdgeRuntimeMemoryReadPosture
EDGE_RUNTIME_MEMORY_READ_POSTURE_REFUSE_MEMORY_DEPENDENT: EdgeRuntimeMemoryReadPosture
EDGE_RUNTIME_VERIFICATION_POSTURE_UNSPECIFIED: EdgeRuntimeVerificationPosture
EDGE_RUNTIME_VERIFICATION_POSTURE_NOT_CONFIGURED: EdgeRuntimeVerificationPosture
EDGE_RUNTIME_VERIFICATION_POSTURE_NO_ADDITIONAL_RESTRICTION: EdgeRuntimeVerificationPosture
EDGE_RUNTIME_VERIFICATION_POSTURE_REQUIRED: EdgeRuntimeVerificationPosture
EDGE_RUNTIME_VERIFICATION_POSTURE_UNAVAILABLE: EdgeRuntimeVerificationPosture
EDGE_RUNTIME_VERIFICATION_POSTURE_REFUSE_MEMORY_DEPENDENT: EdgeRuntimeVerificationPosture
EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_UNSPECIFIED: EdgeRuntimeProtectedActionPosture
EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_NOT_CONFIGURED: EdgeRuntimeProtectedActionPosture
EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_NO_ADDITIONAL_RESTRICTION: EdgeRuntimeProtectedActionPosture
EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_OFFLINE_CAPABLE_ONLY: EdgeRuntimeProtectedActionPosture
EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_INDEPENDENT_VERIFICATION_REQUIRED: EdgeRuntimeProtectedActionPosture
EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_ABSTAIN_OR_DENY: EdgeRuntimeProtectedActionPosture
EDGE_RUNTIME_PROTECTED_ACTION_POSTURE_REFUSE_MEMORY_DEPENDENT: EdgeRuntimeProtectedActionPosture
EDGE_RUNTIME_ARTIFACT_STATUS_UNSPECIFIED: EdgeRuntimeArtifactStatus
EDGE_RUNTIME_ARTIFACT_STATUS_DECLARED_ASSERTION: EdgeRuntimeArtifactStatus

class ProtocolVersion(_message.Message):
    __slots__ = ("canonical_semver",)
    CANONICAL_SEMVER_FIELD_NUMBER: _ClassVar[int]
    canonical_semver: str
    def __init__(self, canonical_semver: _Optional[str] = ...) -> None: ...

class SyncCursor(_message.Message):
    __slots__ = ("opaque_token", "durably_resolved_through_source_sequence", "tenant_id", "site_id", "robot_id", "robot_boot_id", "checkpoint_receipt_id")
    OPAQUE_TOKEN_FIELD_NUMBER: _ClassVar[int]
    DURABLY_RESOLVED_THROUGH_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    CHECKPOINT_RECEIPT_ID_FIELD_NUMBER: _ClassVar[int]
    opaque_token: bytes
    durably_resolved_through_source_sequence: int
    tenant_id: bytes
    site_id: bytes
    robot_id: bytes
    robot_boot_id: bytes
    checkpoint_receipt_id: bytes
    def __init__(self, opaque_token: _Optional[bytes] = ..., durably_resolved_through_source_sequence: _Optional[int] = ..., tenant_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., robot_boot_id: _Optional[bytes] = ..., checkpoint_receipt_id: _Optional[bytes] = ...) -> None: ...

class SyncSession(_message.Message):
    __slots__ = ("session_id", "session_epoch", "tenant_id", "site_id", "robot_id", "robot_boot_id")
    SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    SESSION_EPOCH_FIELD_NUMBER: _ClassVar[int]
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    session_id: bytes
    session_epoch: int
    tenant_id: bytes
    site_id: bytes
    robot_id: bytes
    robot_boot_id: bytes
    def __init__(self, session_id: _Optional[bytes] = ..., session_epoch: _Optional[int] = ..., tenant_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., robot_boot_id: _Optional[bytes] = ...) -> None: ...

class HubDurabilityReceipt(_message.Message):
    __slots__ = ("receipt_id", "operation_id", "object_digest", "durable_object_ids", "session_id", "persisted_at", "authority", "signature")
    RECEIPT_ID_FIELD_NUMBER: _ClassVar[int]
    OPERATION_ID_FIELD_NUMBER: _ClassVar[int]
    OBJECT_DIGEST_FIELD_NUMBER: _ClassVar[int]
    DURABLE_OBJECT_IDS_FIELD_NUMBER: _ClassVar[int]
    SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    PERSISTED_AT_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    receipt_id: bytes
    operation_id: bytes
    object_digest: bytes
    durable_object_ids: _containers.RepeatedScalarFieldContainer[bytes]
    session_id: bytes
    persisted_at: _timestamp_pb2.Timestamp
    authority: HubDurabilityAuthority
    signature: _common_pb2.Signature
    def __init__(self, receipt_id: _Optional[bytes] = ..., operation_id: _Optional[bytes] = ..., object_digest: _Optional[bytes] = ..., durable_object_ids: _Optional[_Iterable[bytes]] = ..., session_id: _Optional[bytes] = ..., persisted_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., authority: _Optional[_Union[HubDurabilityAuthority, str]] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ...) -> None: ...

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
    __slots__ = ("robot_manifest", "robot_boot_id", "supported_protocol_versions", "last_acknowledged_source_sequence", "local_artifact_versions", "available_disk_bytes", "network_class", "clock_estimate", "protocol_versions", "resume_cursor")
    ROBOT_MANIFEST_FIELD_NUMBER: _ClassVar[int]
    ROBOT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    SUPPORTED_PROTOCOL_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    LAST_ACKNOWLEDGED_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    LOCAL_ARTIFACT_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    AVAILABLE_DISK_BYTES_FIELD_NUMBER: _ClassVar[int]
    NETWORK_CLASS_FIELD_NUMBER: _ClassVar[int]
    CLOCK_ESTIMATE_FIELD_NUMBER: _ClassVar[int]
    PROTOCOL_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    RESUME_CURSOR_FIELD_NUMBER: _ClassVar[int]
    robot_manifest: _robot_manifest_pb2.RobotManifest
    robot_boot_id: bytes
    supported_protocol_versions: _containers.RepeatedScalarFieldContainer[str]
    last_acknowledged_source_sequence: int
    local_artifact_versions: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    available_disk_bytes: int
    network_class: str
    clock_estimate: _common_pb2.HybridLogicalClock
    protocol_versions: _containers.RepeatedCompositeFieldContainer[ProtocolVersion]
    resume_cursor: SyncCursor
    def __init__(self, robot_manifest: _Optional[_Union[_robot_manifest_pb2.RobotManifest, _Mapping]] = ..., robot_boot_id: _Optional[bytes] = ..., supported_protocol_versions: _Optional[_Iterable[str]] = ..., last_acknowledged_source_sequence: _Optional[int] = ..., local_artifact_versions: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., available_disk_bytes: _Optional[int] = ..., network_class: _Optional[str] = ..., clock_estimate: _Optional[_Union[_common_pb2.HybridLogicalClock, _Mapping]] = ..., protocol_versions: _Optional[_Iterable[_Union[ProtocolVersion, _Mapping]]] = ..., resume_cursor: _Optional[_Union[SyncCursor, _Mapping]] = ...) -> None: ...

class SyncHelloAck(_message.Message):
    __slots__ = ("selected_protocol_version", "next_required_source_sequence", "site_artifact_versions", "upload_priorities", "maximum_event_batch_size", "maximum_evidence_batch_bytes", "clock_estimate", "selected_version", "resume_cursor", "session")
    SELECTED_PROTOCOL_VERSION_FIELD_NUMBER: _ClassVar[int]
    NEXT_REQUIRED_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    SITE_ARTIFACT_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    UPLOAD_PRIORITIES_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_EVENT_BATCH_SIZE_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_EVIDENCE_BATCH_BYTES_FIELD_NUMBER: _ClassVar[int]
    CLOCK_ESTIMATE_FIELD_NUMBER: _ClassVar[int]
    SELECTED_VERSION_FIELD_NUMBER: _ClassVar[int]
    RESUME_CURSOR_FIELD_NUMBER: _ClassVar[int]
    SESSION_FIELD_NUMBER: _ClassVar[int]
    selected_protocol_version: str
    next_required_source_sequence: int
    site_artifact_versions: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    upload_priorities: _containers.RepeatedScalarFieldContainer[str]
    maximum_event_batch_size: int
    maximum_evidence_batch_bytes: int
    clock_estimate: _common_pb2.HybridLogicalClock
    selected_version: ProtocolVersion
    resume_cursor: SyncCursor
    session: SyncSession
    def __init__(self, selected_protocol_version: _Optional[str] = ..., next_required_source_sequence: _Optional[int] = ..., site_artifact_versions: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., upload_priorities: _Optional[_Iterable[str]] = ..., maximum_event_batch_size: _Optional[int] = ..., maximum_evidence_batch_bytes: _Optional[int] = ..., clock_estimate: _Optional[_Union[_common_pb2.HybridLogicalClock, _Mapping]] = ..., selected_version: _Optional[_Union[ProtocolVersion, _Mapping]] = ..., resume_cursor: _Optional[_Union[SyncCursor, _Mapping]] = ..., session: _Optional[_Union[SyncSession, _Mapping]] = ...) -> None: ...

class SyncEventBatch(_message.Message):
    __slots__ = ("batch_id", "events", "compression", "batch_hash", "event_wires", "prior_cursor", "uncompressed_event_bytes")
    BATCH_ID_FIELD_NUMBER: _ClassVar[int]
    EVENTS_FIELD_NUMBER: _ClassVar[int]
    COMPRESSION_FIELD_NUMBER: _ClassVar[int]
    BATCH_HASH_FIELD_NUMBER: _ClassVar[int]
    EVENT_WIRES_FIELD_NUMBER: _ClassVar[int]
    PRIOR_CURSOR_FIELD_NUMBER: _ClassVar[int]
    UNCOMPRESSED_EVENT_BYTES_FIELD_NUMBER: _ClassVar[int]
    batch_id: bytes
    events: _containers.RepeatedCompositeFieldContainer[_event_pb2.EventEnvelope]
    compression: Compression
    batch_hash: bytes
    event_wires: _containers.RepeatedScalarFieldContainer[bytes]
    prior_cursor: SyncCursor
    uncompressed_event_bytes: int
    def __init__(self, batch_id: _Optional[bytes] = ..., events: _Optional[_Iterable[_Union[_event_pb2.EventEnvelope, _Mapping]]] = ..., compression: _Optional[_Union[Compression, str]] = ..., batch_hash: _Optional[bytes] = ..., event_wires: _Optional[_Iterable[bytes]] = ..., prior_cursor: _Optional[_Union[SyncCursor, _Mapping]] = ..., uncompressed_event_bytes: _Optional[int] = ...) -> None: ...

class SyncEventAck(_message.Message):
    __slots__ = ("batch_id", "results", "highest_durable_source_sequence", "committed_cursor", "batch_hash", "sync_results")
    BATCH_ID_FIELD_NUMBER: _ClassVar[int]
    RESULTS_FIELD_NUMBER: _ClassVar[int]
    HIGHEST_DURABLE_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    COMMITTED_CURSOR_FIELD_NUMBER: _ClassVar[int]
    BATCH_HASH_FIELD_NUMBER: _ClassVar[int]
    SYNC_RESULTS_FIELD_NUMBER: _ClassVar[int]
    batch_id: bytes
    results: _containers.RepeatedCompositeFieldContainer[EventAppendResult]
    highest_durable_source_sequence: int
    committed_cursor: SyncCursor
    batch_hash: bytes
    sync_results: _containers.RepeatedCompositeFieldContainer[SyncEventResult]
    def __init__(self, batch_id: _Optional[bytes] = ..., results: _Optional[_Iterable[_Union[EventAppendResult, _Mapping]]] = ..., highest_durable_source_sequence: _Optional[int] = ..., committed_cursor: _Optional[_Union[SyncCursor, _Mapping]] = ..., batch_hash: _Optional[bytes] = ..., sync_results: _Optional[_Iterable[_Union[SyncEventResult, _Mapping]]] = ...) -> None: ...

class SyncEventResult(_message.Message):
    __slots__ = ("input_index", "event_id", "event_wire_sha256", "status", "reason_code", "error", "durability_receipt")
    INPUT_INDEX_FIELD_NUMBER: _ClassVar[int]
    EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    EVENT_WIRE_SHA256_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    REASON_CODE_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    DURABILITY_RECEIPT_FIELD_NUMBER: _ClassVar[int]
    input_index: int
    event_id: bytes
    event_wire_sha256: bytes
    status: EventAppendStatus
    reason_code: EventAppendReasonCode
    error: _common_pb2.ErrorDetail
    durability_receipt: HubDurabilityReceipt
    def __init__(self, input_index: _Optional[int] = ..., event_id: _Optional[bytes] = ..., event_wire_sha256: _Optional[bytes] = ..., status: _Optional[_Union[EventAppendStatus, str]] = ..., reason_code: _Optional[_Union[EventAppendReasonCode, str]] = ..., error: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ..., durability_receipt: _Optional[_Union[HubDurabilityReceipt, _Mapping]] = ...) -> None: ...

class EvidenceManifestEntry(_message.Message):
    __slots__ = ("evidence_id", "site_id", "kind", "mime_type", "byte_size", "sha256", "created_at", "encrypted", "key_reference", "retention_class", "privacy_class", "source_actor_id")
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    KIND_FIELD_NUMBER: _ClassVar[int]
    MIME_TYPE_FIELD_NUMBER: _ClassVar[int]
    BYTE_SIZE_FIELD_NUMBER: _ClassVar[int]
    SHA256_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    ENCRYPTED_FIELD_NUMBER: _ClassVar[int]
    KEY_REFERENCE_FIELD_NUMBER: _ClassVar[int]
    RETENTION_CLASS_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    evidence_id: bytes
    site_id: bytes
    kind: _event_pb2.EvidenceKind
    mime_type: str
    byte_size: int
    sha256: bytes
    created_at: _timestamp_pb2.Timestamp
    encrypted: bool
    key_reference: bytes
    retention_class: _common_pb2.RetentionClass
    privacy_class: _common_pb2.PrivacyClass
    source_actor_id: bytes
    def __init__(self, evidence_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., kind: _Optional[_Union[_event_pb2.EvidenceKind, str]] = ..., mime_type: _Optional[str] = ..., byte_size: _Optional[int] = ..., sha256: _Optional[bytes] = ..., created_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., encrypted: _Optional[bool] = ..., key_reference: _Optional[bytes] = ..., retention_class: _Optional[_Union[_common_pb2.RetentionClass, str]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., source_actor_id: _Optional[bytes] = ...) -> None: ...

class EvidenceManifest(_message.Message):
    __slots__ = ("evidence", "manifest_hash", "manifest_id", "descriptors")
    EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_HASH_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_ID_FIELD_NUMBER: _ClassVar[int]
    DESCRIPTORS_FIELD_NUMBER: _ClassVar[int]
    evidence: _containers.RepeatedCompositeFieldContainer[_event_pb2.EvidenceObject]
    manifest_hash: bytes
    manifest_id: bytes
    descriptors: _containers.RepeatedCompositeFieldContainer[EvidenceManifestEntry]
    def __init__(self, evidence: _Optional[_Iterable[_Union[_event_pb2.EvidenceObject, _Mapping]]] = ..., manifest_hash: _Optional[bytes] = ..., manifest_id: _Optional[bytes] = ..., descriptors: _Optional[_Iterable[_Union[EvidenceManifestEntry, _Mapping]]] = ...) -> None: ...

class EvidenceManifestResult(_message.Message):
    __slots__ = ("evidence_id", "evidence_sha256", "status", "error", "durability_receipt")
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_SHA256_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    DURABILITY_RECEIPT_FIELD_NUMBER: _ClassVar[int]
    evidence_id: bytes
    evidence_sha256: bytes
    status: EvidenceManifestStatus
    error: _common_pb2.ErrorDetail
    durability_receipt: HubDurabilityReceipt
    def __init__(self, evidence_id: _Optional[bytes] = ..., evidence_sha256: _Optional[bytes] = ..., status: _Optional[_Union[EvidenceManifestStatus, str]] = ..., error: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ..., durability_receipt: _Optional[_Union[HubDurabilityReceipt, _Mapping]] = ...) -> None: ...

class EvidenceManifestAck(_message.Message):
    __slots__ = ("manifest_id", "manifest_hash", "results")
    MANIFEST_ID_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_HASH_FIELD_NUMBER: _ClassVar[int]
    RESULTS_FIELD_NUMBER: _ClassVar[int]
    manifest_id: bytes
    manifest_hash: bytes
    results: _containers.RepeatedCompositeFieldContainer[EvidenceManifestResult]
    def __init__(self, manifest_id: _Optional[bytes] = ..., manifest_hash: _Optional[bytes] = ..., results: _Optional[_Iterable[_Union[EvidenceManifestResult, _Mapping]]] = ...) -> None: ...

class EvidenceUploadTicket(_message.Message):
    __slots__ = ("evidence_id", "upload_uri", "expires_at", "maximum_bytes", "required_headers", "ticket_id", "evidence_sha256", "evidence_byte_size", "method", "issued_at")
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    UPLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_BYTES_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_HEADERS_FIELD_NUMBER: _ClassVar[int]
    TICKET_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_SHA256_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_BYTE_SIZE_FIELD_NUMBER: _ClassVar[int]
    METHOD_FIELD_NUMBER: _ClassVar[int]
    ISSUED_AT_FIELD_NUMBER: _ClassVar[int]
    evidence_id: bytes
    upload_uri: str
    expires_at: _timestamp_pb2.Timestamp
    maximum_bytes: int
    required_headers: _containers.RepeatedScalarFieldContainer[str]
    ticket_id: bytes
    evidence_sha256: bytes
    evidence_byte_size: int
    method: str
    issued_at: _timestamp_pb2.Timestamp
    def __init__(self, evidence_id: _Optional[bytes] = ..., upload_uri: _Optional[str] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., maximum_bytes: _Optional[int] = ..., required_headers: _Optional[_Iterable[str]] = ..., ticket_id: _Optional[bytes] = ..., evidence_sha256: _Optional[bytes] = ..., evidence_byte_size: _Optional[int] = ..., method: _Optional[str] = ..., issued_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class EvidenceUploadComplete(_message.Message):
    __slots__ = ("ticket_id", "evidence_id", "evidence_sha256", "uploaded_bytes", "object_version")
    TICKET_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_SHA256_FIELD_NUMBER: _ClassVar[int]
    UPLOADED_BYTES_FIELD_NUMBER: _ClassVar[int]
    OBJECT_VERSION_FIELD_NUMBER: _ClassVar[int]
    ticket_id: bytes
    evidence_id: bytes
    evidence_sha256: bytes
    uploaded_bytes: int
    object_version: str
    def __init__(self, ticket_id: _Optional[bytes] = ..., evidence_id: _Optional[bytes] = ..., evidence_sha256: _Optional[bytes] = ..., uploaded_bytes: _Optional[int] = ..., object_version: _Optional[str] = ...) -> None: ...

class EvidenceDurabilityAck(_message.Message):
    __slots__ = ("ticket_id", "evidence_id", "evidence_sha256", "durable_bytes", "durability_receipt")
    TICKET_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_SHA256_FIELD_NUMBER: _ClassVar[int]
    DURABLE_BYTES_FIELD_NUMBER: _ClassVar[int]
    DURABILITY_RECEIPT_FIELD_NUMBER: _ClassVar[int]
    ticket_id: bytes
    evidence_id: bytes
    evidence_sha256: bytes
    durable_bytes: int
    durability_receipt: HubDurabilityReceipt
    def __init__(self, ticket_id: _Optional[bytes] = ..., evidence_id: _Optional[bytes] = ..., evidence_sha256: _Optional[bytes] = ..., durable_bytes: _Optional[int] = ..., durability_receipt: _Optional[_Union[HubDurabilityReceipt, _Mapping]] = ...) -> None: ...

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
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately", "package_id", "byte_size", "expires_at", "dependencies")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    PACKAGE_ID_FIELD_NUMBER: _ClassVar[int]
    BYTE_SIZE_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    DEPENDENCIES_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    package_id: bytes
    byte_size: int
    expires_at: _timestamp_pb2.Timestamp
    dependencies: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ..., package_id: _Optional[bytes] = ..., byte_size: _Optional[int] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., dependencies: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ...) -> None: ...

class ModelUpdate(_message.Message):
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately", "package_id", "byte_size", "expires_at", "dependencies")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    PACKAGE_ID_FIELD_NUMBER: _ClassVar[int]
    BYTE_SIZE_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    DEPENDENCIES_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    package_id: bytes
    byte_size: int
    expires_at: _timestamp_pb2.Timestamp
    dependencies: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ..., package_id: _Optional[bytes] = ..., byte_size: _Optional[int] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., dependencies: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ...) -> None: ...

class RiskProfileUpdate(_message.Message):
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately", "package_id", "byte_size", "expires_at", "dependencies")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    PACKAGE_ID_FIELD_NUMBER: _ClassVar[int]
    BYTE_SIZE_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    DEPENDENCIES_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    package_id: bytes
    byte_size: int
    expires_at: _timestamp_pb2.Timestamp
    dependencies: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ..., package_id: _Optional[bytes] = ..., byte_size: _Optional[int] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., dependencies: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ...) -> None: ...

class SchemaUpdate(_message.Message):
    __slots__ = ("artifact", "download_uri", "signature", "apply_immediately", "package_id", "byte_size", "expires_at", "dependencies")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    DOWNLOAD_URI_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    APPLY_IMMEDIATELY_FIELD_NUMBER: _ClassVar[int]
    PACKAGE_ID_FIELD_NUMBER: _ClassVar[int]
    BYTE_SIZE_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    DEPENDENCIES_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    download_uri: str
    signature: _common_pb2.Signature
    apply_immediately: bool
    package_id: bytes
    byte_size: int
    expires_at: _timestamp_pb2.Timestamp
    dependencies: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., download_uri: _Optional[str] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., apply_immediately: _Optional[bool] = ..., package_id: _Optional[bytes] = ..., byte_size: _Optional[int] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., dependencies: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ...) -> None: ...

class ArtifactPackageAck(_message.Message):
    __slots__ = ("package_id", "artifact", "status", "current_artifact", "previous_artifact", "error")
    PACKAGE_ID_FIELD_NUMBER: _ClassVar[int]
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    CURRENT_ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    PREVIOUS_ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    package_id: bytes
    artifact: _common_pb2.ArtifactVersion
    status: ArtifactPackageStatus
    current_artifact: _common_pb2.ArtifactVersion
    previous_artifact: _common_pb2.ArtifactVersion
    error: _common_pb2.ErrorDetail
    def __init__(self, package_id: _Optional[bytes] = ..., artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., status: _Optional[_Union[ArtifactPackageStatus, str]] = ..., current_artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., previous_artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., error: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ...) -> None: ...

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

class EdgeRuntimeBacklog(_message.Message):
    __slots__ = ("status", "unresolved_count", "unresolved_bytes")
    STATUS_FIELD_NUMBER: _ClassVar[int]
    UNRESOLVED_COUNT_FIELD_NUMBER: _ClassVar[int]
    UNRESOLVED_BYTES_FIELD_NUMBER: _ClassVar[int]
    status: EdgeRuntimeObservationStatus
    unresolved_count: int
    unresolved_bytes: int
    def __init__(self, status: _Optional[_Union[EdgeRuntimeObservationStatus, str]] = ..., unresolved_count: _Optional[int] = ..., unresolved_bytes: _Optional[int] = ...) -> None: ...

class EdgeRuntimeDisk(_message.Message):
    __slots__ = ("status", "available_disk_bytes")
    STATUS_FIELD_NUMBER: _ClassVar[int]
    AVAILABLE_DISK_BYTES_FIELD_NUMBER: _ClassVar[int]
    status: EdgeRuntimeObservationStatus
    available_disk_bytes: int
    def __init__(self, status: _Optional[_Union[EdgeRuntimeObservationStatus, str]] = ..., available_disk_bytes: _Optional[int] = ...) -> None: ...

class EdgeRuntimeDegradedReason(_message.Message):
    __slots__ = ("code", "minimum_mode", "guidance", "recovery_condition")
    CODE_FIELD_NUMBER: _ClassVar[int]
    MINIMUM_MODE_FIELD_NUMBER: _ClassVar[int]
    GUIDANCE_FIELD_NUMBER: _ClassVar[int]
    RECOVERY_CONDITION_FIELD_NUMBER: _ClassVar[int]
    code: EdgeRuntimeDegradedReasonCode
    minimum_mode: EdgeRuntimeDegradedMode
    guidance: str
    recovery_condition: str
    def __init__(self, code: _Optional[_Union[EdgeRuntimeDegradedReasonCode, str]] = ..., minimum_mode: _Optional[_Union[EdgeRuntimeDegradedMode, str]] = ..., guidance: _Optional[str] = ..., recovery_condition: _Optional[str] = ...) -> None: ...

class EdgeRuntimeOperationalEnvelope(_message.Message):
    __slots__ = ("durable_capture", "memory_reads", "verification", "protected_actions")
    DURABLE_CAPTURE_FIELD_NUMBER: _ClassVar[int]
    MEMORY_READS_FIELD_NUMBER: _ClassVar[int]
    VERIFICATION_FIELD_NUMBER: _ClassVar[int]
    PROTECTED_ACTIONS_FIELD_NUMBER: _ClassVar[int]
    durable_capture: EdgeRuntimeDurableCapturePosture
    memory_reads: EdgeRuntimeMemoryReadPosture
    verification: EdgeRuntimeVerificationPosture
    protected_actions: EdgeRuntimeProtectedActionPosture
    def __init__(self, durable_capture: _Optional[_Union[EdgeRuntimeDurableCapturePosture, str]] = ..., memory_reads: _Optional[_Union[EdgeRuntimeMemoryReadPosture, str]] = ..., verification: _Optional[_Union[EdgeRuntimeVerificationPosture, str]] = ..., protected_actions: _Optional[_Union[EdgeRuntimeProtectedActionPosture, str]] = ...) -> None: ...

class EdgeRuntimeDegradedSnapshot(_message.Message):
    __slots__ = ("mode", "generation", "reasons", "envelope")
    MODE_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    REASONS_FIELD_NUMBER: _ClassVar[int]
    ENVELOPE_FIELD_NUMBER: _ClassVar[int]
    mode: EdgeRuntimeDegradedMode
    generation: int
    reasons: _containers.RepeatedCompositeFieldContainer[EdgeRuntimeDegradedReason]
    envelope: EdgeRuntimeOperationalEnvelope
    def __init__(self, mode: _Optional[_Union[EdgeRuntimeDegradedMode, str]] = ..., generation: _Optional[int] = ..., reasons: _Optional[_Iterable[_Union[EdgeRuntimeDegradedReason, _Mapping]]] = ..., envelope: _Optional[_Union[EdgeRuntimeOperationalEnvelope, _Mapping]] = ...) -> None: ...

class EdgeRuntimeDeclaredArtifact(_message.Message):
    __slots__ = ("artifact", "status")
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    artifact: _common_pb2.ArtifactVersion
    status: EdgeRuntimeArtifactStatus
    def __init__(self, artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., status: _Optional[_Union[EdgeRuntimeArtifactStatus, str]] = ...) -> None: ...

class EdgeRuntimeObservation(_message.Message):
    __slots__ = ("event_backlog", "evidence_backlog", "disk", "degraded", "declared_artifacts")
    EVENT_BACKLOG_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_BACKLOG_FIELD_NUMBER: _ClassVar[int]
    DISK_FIELD_NUMBER: _ClassVar[int]
    DEGRADED_FIELD_NUMBER: _ClassVar[int]
    DECLARED_ARTIFACTS_FIELD_NUMBER: _ClassVar[int]
    event_backlog: EdgeRuntimeBacklog
    evidence_backlog: EdgeRuntimeBacklog
    disk: EdgeRuntimeDisk
    degraded: EdgeRuntimeDegradedSnapshot
    declared_artifacts: _containers.RepeatedCompositeFieldContainer[EdgeRuntimeDeclaredArtifact]
    def __init__(self, event_backlog: _Optional[_Union[EdgeRuntimeBacklog, _Mapping]] = ..., evidence_backlog: _Optional[_Union[EdgeRuntimeBacklog, _Mapping]] = ..., disk: _Optional[_Union[EdgeRuntimeDisk, _Mapping]] = ..., degraded: _Optional[_Union[EdgeRuntimeDegradedSnapshot, _Mapping]] = ..., declared_artifacts: _Optional[_Iterable[_Union[EdgeRuntimeDeclaredArtifact, _Mapping]]] = ...) -> None: ...

class SyncHeartbeat(_message.Message):
    __slots__ = ("sent_at", "clock", "last_local_source_sequence", "last_acknowledged_source_sequence", "cursor", "producer_revision", "runtime_observation")
    SENT_AT_FIELD_NUMBER: _ClassVar[int]
    CLOCK_FIELD_NUMBER: _ClassVar[int]
    LAST_LOCAL_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    LAST_ACKNOWLEDGED_SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    CURSOR_FIELD_NUMBER: _ClassVar[int]
    PRODUCER_REVISION_FIELD_NUMBER: _ClassVar[int]
    RUNTIME_OBSERVATION_FIELD_NUMBER: _ClassVar[int]
    sent_at: _timestamp_pb2.Timestamp
    clock: _common_pb2.HybridLogicalClock
    last_local_source_sequence: int
    last_acknowledged_source_sequence: int
    cursor: SyncCursor
    producer_revision: int
    runtime_observation: EdgeRuntimeObservation
    def __init__(self, sent_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., clock: _Optional[_Union[_common_pb2.HybridLogicalClock, _Mapping]] = ..., last_local_source_sequence: _Optional[int] = ..., last_acknowledged_source_sequence: _Optional[int] = ..., cursor: _Optional[_Union[SyncCursor, _Mapping]] = ..., producer_revision: _Optional[int] = ..., runtime_observation: _Optional[_Union[EdgeRuntimeObservation, _Mapping]] = ...) -> None: ...

class SyncBackpressure(_message.Message):
    __slots__ = ("directive", "recommended_batch_size", "retry_after_ms", "safe_reason", "directive_id", "revision", "lane", "expires_at", "supersedes_directive_id", "maximum_event_batch_bytes", "maximum_evidence_upload_bytes")
    DIRECTIVE_FIELD_NUMBER: _ClassVar[int]
    RECOMMENDED_BATCH_SIZE_FIELD_NUMBER: _ClassVar[int]
    RETRY_AFTER_MS_FIELD_NUMBER: _ClassVar[int]
    SAFE_REASON_FIELD_NUMBER: _ClassVar[int]
    DIRECTIVE_ID_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    LANE_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDES_DIRECTIVE_ID_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_EVENT_BATCH_BYTES_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_EVIDENCE_UPLOAD_BYTES_FIELD_NUMBER: _ClassVar[int]
    directive: BackpressureDirective
    recommended_batch_size: int
    retry_after_ms: int
    safe_reason: str
    directive_id: bytes
    revision: int
    lane: SyncLane
    expires_at: _timestamp_pb2.Timestamp
    supersedes_directive_id: bytes
    maximum_event_batch_bytes: int
    maximum_evidence_upload_bytes: int
    def __init__(self, directive: _Optional[_Union[BackpressureDirective, str]] = ..., recommended_batch_size: _Optional[int] = ..., retry_after_ms: _Optional[int] = ..., safe_reason: _Optional[str] = ..., directive_id: _Optional[bytes] = ..., revision: _Optional[int] = ..., lane: _Optional[_Union[SyncLane, str]] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., supersedes_directive_id: _Optional[bytes] = ..., maximum_event_batch_bytes: _Optional[int] = ..., maximum_evidence_upload_bytes: _Optional[int] = ...) -> None: ...

class SyncBackpressureAck(_message.Message):
    __slots__ = ("directive_id", "revision", "status", "error")
    DIRECTIVE_ID_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    directive_id: bytes
    revision: int
    status: SyncDirectiveStatus
    error: _common_pb2.ErrorDetail
    def __init__(self, directive_id: _Optional[bytes] = ..., revision: _Optional[int] = ..., status: _Optional[_Union[SyncDirectiveStatus, str]] = ..., error: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ...) -> None: ...

class SyncError(_message.Message):
    __slots__ = ("detail", "stream_terminal")
    DETAIL_FIELD_NUMBER: _ClassVar[int]
    STREAM_TERMINAL_FIELD_NUMBER: _ClassVar[int]
    detail: _common_pb2.ErrorDetail
    stream_terminal: bool
    def __init__(self, detail: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ..., stream_terminal: _Optional[bool] = ...) -> None: ...

class SyncGoodbye(_message.Message):
    __slots__ = ("safe_reason", "clean_shutdown", "producer_revision", "observed_at")
    SAFE_REASON_FIELD_NUMBER: _ClassVar[int]
    CLEAN_SHUTDOWN_FIELD_NUMBER: _ClassVar[int]
    PRODUCER_REVISION_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_AT_FIELD_NUMBER: _ClassVar[int]
    safe_reason: str
    clean_shutdown: bool
    producer_revision: int
    observed_at: _timestamp_pb2.Timestamp
    def __init__(self, safe_reason: _Optional[str] = ..., clean_shutdown: _Optional[bool] = ..., producer_revision: _Optional[int] = ..., observed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class SyncMessage(_message.Message):
    __slots__ = ("message_id", "trace_id", "session_id", "in_reply_to_message_id", "operation_digest", "hello", "hello_ack", "event_batch", "event_ack", "evidence_manifest", "evidence_upload_ticket", "snapshot_request", "snapshot_chunk", "policy_update", "model_update", "risk_profile_update", "schema_update", "tombstone", "heartbeat", "backpressure", "error", "goodbye", "evidence_manifest_ack", "evidence_upload_complete", "evidence_durability_ack", "artifact_package_ack", "backpressure_ack")
    MESSAGE_ID_FIELD_NUMBER: _ClassVar[int]
    TRACE_ID_FIELD_NUMBER: _ClassVar[int]
    SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    IN_REPLY_TO_MESSAGE_ID_FIELD_NUMBER: _ClassVar[int]
    OPERATION_DIGEST_FIELD_NUMBER: _ClassVar[int]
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
    EVIDENCE_MANIFEST_ACK_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_UPLOAD_COMPLETE_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_DURABILITY_ACK_FIELD_NUMBER: _ClassVar[int]
    ARTIFACT_PACKAGE_ACK_FIELD_NUMBER: _ClassVar[int]
    BACKPRESSURE_ACK_FIELD_NUMBER: _ClassVar[int]
    message_id: bytes
    trace_id: bytes
    session_id: bytes
    in_reply_to_message_id: bytes
    operation_digest: bytes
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
    evidence_manifest_ack: EvidenceManifestAck
    evidence_upload_complete: EvidenceUploadComplete
    evidence_durability_ack: EvidenceDurabilityAck
    artifact_package_ack: ArtifactPackageAck
    backpressure_ack: SyncBackpressureAck
    def __init__(self, message_id: _Optional[bytes] = ..., trace_id: _Optional[bytes] = ..., session_id: _Optional[bytes] = ..., in_reply_to_message_id: _Optional[bytes] = ..., operation_digest: _Optional[bytes] = ..., hello: _Optional[_Union[SyncHello, _Mapping]] = ..., hello_ack: _Optional[_Union[SyncHelloAck, _Mapping]] = ..., event_batch: _Optional[_Union[SyncEventBatch, _Mapping]] = ..., event_ack: _Optional[_Union[SyncEventAck, _Mapping]] = ..., evidence_manifest: _Optional[_Union[EvidenceManifest, _Mapping]] = ..., evidence_upload_ticket: _Optional[_Union[EvidenceUploadTicket, _Mapping]] = ..., snapshot_request: _Optional[_Union[SnapshotRequest, _Mapping]] = ..., snapshot_chunk: _Optional[_Union[SnapshotChunk, _Mapping]] = ..., policy_update: _Optional[_Union[PolicyUpdate, _Mapping]] = ..., model_update: _Optional[_Union[ModelUpdate, _Mapping]] = ..., risk_profile_update: _Optional[_Union[RiskProfileUpdate, _Mapping]] = ..., schema_update: _Optional[_Union[SchemaUpdate, _Mapping]] = ..., tombstone: _Optional[_Union[SyncTombstone, _Mapping]] = ..., heartbeat: _Optional[_Union[SyncHeartbeat, _Mapping]] = ..., backpressure: _Optional[_Union[SyncBackpressure, _Mapping]] = ..., error: _Optional[_Union[SyncError, _Mapping]] = ..., goodbye: _Optional[_Union[SyncGoodbye, _Mapping]] = ..., evidence_manifest_ack: _Optional[_Union[EvidenceManifestAck, _Mapping]] = ..., evidence_upload_complete: _Optional[_Union[EvidenceUploadComplete, _Mapping]] = ..., evidence_durability_ack: _Optional[_Union[EvidenceDurabilityAck, _Mapping]] = ..., artifact_package_ack: _Optional[_Union[ArtifactPackageAck, _Mapping]] = ..., backpressure_ack: _Optional[_Union[SyncBackpressureAck, _Mapping]] = ...) -> None: ...
