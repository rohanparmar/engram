import datetime

from google.protobuf import duration_pb2 as _duration_pb2
from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class PrivacyClass(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    PRIVACY_CLASS_UNSPECIFIED: _ClassVar[PrivacyClass]
    PRIVACY_CLASS_PUBLIC: _ClassVar[PrivacyClass]
    PRIVACY_CLASS_SITE_INTERNAL: _ClassVar[PrivacyClass]
    PRIVACY_CLASS_PERSONAL: _ClassVar[PrivacyClass]
    PRIVACY_CLASS_SENSITIVE_PERSONAL: _ClassVar[PrivacyClass]
    PRIVACY_CLASS_RESTRICTED_OPERATIONAL: _ClassVar[PrivacyClass]
    PRIVACY_CLASS_SAFETY_CRITICAL: _ClassVar[PrivacyClass]

class RetentionClass(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    RETENTION_CLASS_UNSPECIFIED: _ClassVar[RetentionClass]
    RETENTION_CLASS_EPHEMERAL_RING: _ClassVar[RetentionClass]
    RETENTION_CLASS_TASK_WINDOW: _ClassVar[RetentionClass]
    RETENTION_CLASS_INCIDENT: _ClassVar[RetentionClass]
    RETENTION_CLASS_TRAINING_OPT_IN: _ClassVar[RetentionClass]
    RETENTION_CLASS_AUDIT_REQUIRED: _ClassVar[RetentionClass]
    RETENTION_CLASS_LEGAL_HOLD: _ClassVar[RetentionClass]
    RETENTION_CLASS_DELETE_ON_COMPLETION: _ClassVar[RetentionClass]

class Decision(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    DECISION_UNSPECIFIED: _ClassVar[Decision]
    DECISION_USE: _ClassVar[Decision]
    DECISION_INSPECT: _ClassVar[Decision]
    DECISION_ASK: _ClassVar[Decision]
    DECISION_IGNORE: _ClassVar[Decision]
    DECISION_ABSTAIN: _ClassVar[Decision]
    DECISION_DENY: _ClassVar[Decision]

class EngramErrorCode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ENGRAM_ERROR_CODE_UNSPECIFIED: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_INVALID_ARGUMENT: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_UNSUPPORTED_SCHEMA: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_UNAUTHENTICATED: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_UNAUTHORIZED: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_SCOPE_DENIED: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_POLICY_DENIED: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_AUTHORITY_STALE: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_DECISION_EXPIRED: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_EVENT_DUPLICATE: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_SEQUENCE_GAP: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_HASH_MISMATCH: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_EVIDENCE_MISSING: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_MODEL_UNAVAILABLE: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_VALIDATOR_TIMEOUT: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_PROJECTION_STALE: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_SYNC_BACKPRESSURE: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_DEGRADED_MODE: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_LEGAL_HOLD: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_RETRYABLE: _ClassVar[EngramErrorCode]
    ENGRAM_ERROR_CODE_INTERNAL: _ClassVar[EngramErrorCode]
PRIVACY_CLASS_UNSPECIFIED: PrivacyClass
PRIVACY_CLASS_PUBLIC: PrivacyClass
PRIVACY_CLASS_SITE_INTERNAL: PrivacyClass
PRIVACY_CLASS_PERSONAL: PrivacyClass
PRIVACY_CLASS_SENSITIVE_PERSONAL: PrivacyClass
PRIVACY_CLASS_RESTRICTED_OPERATIONAL: PrivacyClass
PRIVACY_CLASS_SAFETY_CRITICAL: PrivacyClass
RETENTION_CLASS_UNSPECIFIED: RetentionClass
RETENTION_CLASS_EPHEMERAL_RING: RetentionClass
RETENTION_CLASS_TASK_WINDOW: RetentionClass
RETENTION_CLASS_INCIDENT: RetentionClass
RETENTION_CLASS_TRAINING_OPT_IN: RetentionClass
RETENTION_CLASS_AUDIT_REQUIRED: RetentionClass
RETENTION_CLASS_LEGAL_HOLD: RetentionClass
RETENTION_CLASS_DELETE_ON_COMPLETION: RetentionClass
DECISION_UNSPECIFIED: Decision
DECISION_USE: Decision
DECISION_INSPECT: Decision
DECISION_ASK: Decision
DECISION_IGNORE: Decision
DECISION_ABSTAIN: Decision
DECISION_DENY: Decision
ENGRAM_ERROR_CODE_UNSPECIFIED: EngramErrorCode
ENGRAM_ERROR_CODE_INVALID_ARGUMENT: EngramErrorCode
ENGRAM_ERROR_CODE_UNSUPPORTED_SCHEMA: EngramErrorCode
ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH: EngramErrorCode
ENGRAM_ERROR_CODE_UNAUTHENTICATED: EngramErrorCode
ENGRAM_ERROR_CODE_UNAUTHORIZED: EngramErrorCode
ENGRAM_ERROR_CODE_SCOPE_DENIED: EngramErrorCode
ENGRAM_ERROR_CODE_POLICY_DENIED: EngramErrorCode
ENGRAM_ERROR_CODE_AUTHORITY_STALE: EngramErrorCode
ENGRAM_ERROR_CODE_DECISION_EXPIRED: EngramErrorCode
ENGRAM_ERROR_CODE_EVENT_DUPLICATE: EngramErrorCode
ENGRAM_ERROR_CODE_SEQUENCE_GAP: EngramErrorCode
ENGRAM_ERROR_CODE_HASH_MISMATCH: EngramErrorCode
ENGRAM_ERROR_CODE_EVIDENCE_MISSING: EngramErrorCode
ENGRAM_ERROR_CODE_MODEL_UNAVAILABLE: EngramErrorCode
ENGRAM_ERROR_CODE_VALIDATOR_TIMEOUT: EngramErrorCode
ENGRAM_ERROR_CODE_PROJECTION_STALE: EngramErrorCode
ENGRAM_ERROR_CODE_SYNC_BACKPRESSURE: EngramErrorCode
ENGRAM_ERROR_CODE_DEGRADED_MODE: EngramErrorCode
ENGRAM_ERROR_CODE_LEGAL_HOLD: EngramErrorCode
ENGRAM_ERROR_CODE_RETRYABLE: EngramErrorCode
ENGRAM_ERROR_CODE_INTERNAL: EngramErrorCode

class HybridLogicalClock(_message.Message):
    __slots__ = ("physical_time_ms", "logical_counter", "node_id", "source_clock_uncertainty_ms")
    PHYSICAL_TIME_MS_FIELD_NUMBER: _ClassVar[int]
    LOGICAL_COUNTER_FIELD_NUMBER: _ClassVar[int]
    NODE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_CLOCK_UNCERTAINTY_MS_FIELD_NUMBER: _ClassVar[int]
    physical_time_ms: int
    logical_counter: int
    node_id: bytes
    source_clock_uncertainty_ms: int
    def __init__(self, physical_time_ms: _Optional[int] = ..., logical_counter: _Optional[int] = ..., node_id: _Optional[bytes] = ..., source_clock_uncertainty_ms: _Optional[int] = ...) -> None: ...

class TimeInterval(_message.Message):
    __slots__ = ("start", "end")
    START_FIELD_NUMBER: _ClassVar[int]
    END_FIELD_NUMBER: _ClassVar[int]
    start: _timestamp_pb2.Timestamp
    end: _timestamp_pb2.Timestamp
    def __init__(self, start: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., end: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class SpatialPose(_message.Message):
    __slots__ = ("coordinate_frame", "position_x_m", "position_y_m", "position_z_m", "orientation_x", "orientation_y", "orientation_z", "orientation_w", "covariance", "transform_version")
    COORDINATE_FRAME_FIELD_NUMBER: _ClassVar[int]
    POSITION_X_M_FIELD_NUMBER: _ClassVar[int]
    POSITION_Y_M_FIELD_NUMBER: _ClassVar[int]
    POSITION_Z_M_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_X_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_Y_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_Z_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_W_FIELD_NUMBER: _ClassVar[int]
    COVARIANCE_FIELD_NUMBER: _ClassVar[int]
    TRANSFORM_VERSION_FIELD_NUMBER: _ClassVar[int]
    coordinate_frame: str
    position_x_m: float
    position_y_m: float
    position_z_m: float
    orientation_x: float
    orientation_y: float
    orientation_z: float
    orientation_w: float
    covariance: _containers.RepeatedScalarFieldContainer[float]
    transform_version: str
    def __init__(self, coordinate_frame: _Optional[str] = ..., position_x_m: _Optional[float] = ..., position_y_m: _Optional[float] = ..., position_z_m: _Optional[float] = ..., orientation_x: _Optional[float] = ..., orientation_y: _Optional[float] = ..., orientation_z: _Optional[float] = ..., orientation_w: _Optional[float] = ..., covariance: _Optional[_Iterable[float]] = ..., transform_version: _Optional[str] = ...) -> None: ...

class Region2D(_message.Message):
    __slots__ = ("x", "y", "width", "height")
    X_FIELD_NUMBER: _ClassVar[int]
    Y_FIELD_NUMBER: _ClassVar[int]
    WIDTH_FIELD_NUMBER: _ClassVar[int]
    HEIGHT_FIELD_NUMBER: _ClassVar[int]
    x: float
    y: float
    width: float
    height: float
    def __init__(self, x: _Optional[float] = ..., y: _Optional[float] = ..., width: _Optional[float] = ..., height: _Optional[float] = ...) -> None: ...

class Region3D(_message.Message):
    __slots__ = ("coordinate_frame", "min_x_m", "min_y_m", "min_z_m", "max_x_m", "max_y_m", "max_z_m")
    COORDINATE_FRAME_FIELD_NUMBER: _ClassVar[int]
    MIN_X_M_FIELD_NUMBER: _ClassVar[int]
    MIN_Y_M_FIELD_NUMBER: _ClassVar[int]
    MIN_Z_M_FIELD_NUMBER: _ClassVar[int]
    MAX_X_M_FIELD_NUMBER: _ClassVar[int]
    MAX_Y_M_FIELD_NUMBER: _ClassVar[int]
    MAX_Z_M_FIELD_NUMBER: _ClassVar[int]
    coordinate_frame: str
    min_x_m: float
    min_y_m: float
    min_z_m: float
    max_x_m: float
    max_y_m: float
    max_z_m: float
    def __init__(self, coordinate_frame: _Optional[str] = ..., min_x_m: _Optional[float] = ..., min_y_m: _Optional[float] = ..., min_z_m: _Optional[float] = ..., max_x_m: _Optional[float] = ..., max_y_m: _Optional[float] = ..., max_z_m: _Optional[float] = ...) -> None: ...

class Geometry(_message.Message):
    __slots__ = ("region_2d", "region_3d")
    REGION_2D_FIELD_NUMBER: _ClassVar[int]
    REGION_3D_FIELD_NUMBER: _ClassVar[int]
    region_2d: Region2D
    region_3d: Region3D
    def __init__(self, region_2d: _Optional[_Union[Region2D, _Mapping]] = ..., region_3d: _Optional[_Union[Region3D, _Mapping]] = ...) -> None: ...

class ScalarValue(_message.Message):
    __slots__ = ("entity_id", "string_value", "integer_value", "float_value", "boolean_value", "timestamp_value", "duration_value", "spatial_pose_value", "json_value", "bytes_value", "geometry_value")
    ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    STRING_VALUE_FIELD_NUMBER: _ClassVar[int]
    INTEGER_VALUE_FIELD_NUMBER: _ClassVar[int]
    FLOAT_VALUE_FIELD_NUMBER: _ClassVar[int]
    BOOLEAN_VALUE_FIELD_NUMBER: _ClassVar[int]
    TIMESTAMP_VALUE_FIELD_NUMBER: _ClassVar[int]
    DURATION_VALUE_FIELD_NUMBER: _ClassVar[int]
    SPATIAL_POSE_VALUE_FIELD_NUMBER: _ClassVar[int]
    JSON_VALUE_FIELD_NUMBER: _ClassVar[int]
    BYTES_VALUE_FIELD_NUMBER: _ClassVar[int]
    GEOMETRY_VALUE_FIELD_NUMBER: _ClassVar[int]
    entity_id: bytes
    string_value: str
    integer_value: int
    float_value: float
    boolean_value: bool
    timestamp_value: _timestamp_pb2.Timestamp
    duration_value: _duration_pb2.Duration
    spatial_pose_value: SpatialPose
    json_value: _struct_pb2.Struct
    bytes_value: bytes
    geometry_value: Geometry
    def __init__(self, entity_id: _Optional[bytes] = ..., string_value: _Optional[str] = ..., integer_value: _Optional[int] = ..., float_value: _Optional[float] = ..., boolean_value: _Optional[bool] = ..., timestamp_value: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., duration_value: _Optional[_Union[datetime.timedelta, _duration_pb2.Duration, _Mapping]] = ..., spatial_pose_value: _Optional[_Union[SpatialPose, _Mapping]] = ..., json_value: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., bytes_value: _Optional[bytes] = ..., geometry_value: _Optional[_Union[Geometry, _Mapping]] = ...) -> None: ...

class Scope(_message.Message):
    __slots__ = ("tenant_id", "site_id", "organization_id", "household_id", "user_id", "robot_id", "task_id", "purpose", "valid_time", "visibility_groups", "privacy_class")
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    ORGANIZATION_ID_FIELD_NUMBER: _ClassVar[int]
    HOUSEHOLD_ID_FIELD_NUMBER: _ClassVar[int]
    USER_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    PURPOSE_FIELD_NUMBER: _ClassVar[int]
    VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    VISIBILITY_GROUPS_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    tenant_id: bytes
    site_id: bytes
    organization_id: bytes
    household_id: bytes
    user_id: bytes
    robot_id: bytes
    task_id: bytes
    purpose: str
    valid_time: TimeInterval
    visibility_groups: _containers.RepeatedScalarFieldContainer[str]
    privacy_class: PrivacyClass
    def __init__(self, tenant_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., organization_id: _Optional[bytes] = ..., household_id: _Optional[bytes] = ..., user_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., task_id: _Optional[bytes] = ..., purpose: _Optional[str] = ..., valid_time: _Optional[_Union[TimeInterval, _Mapping]] = ..., visibility_groups: _Optional[_Iterable[str]] = ..., privacy_class: _Optional[_Union[PrivacyClass, str]] = ...) -> None: ...

class PrivacyContext(_message.Message):
    __slots__ = ("allowed_scope", "allowed_privacy_classes", "allowed_visibility_groups", "policy_context_id")
    ALLOWED_SCOPE_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_PRIVACY_CLASSES_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_VISIBILITY_GROUPS_FIELD_NUMBER: _ClassVar[int]
    POLICY_CONTEXT_ID_FIELD_NUMBER: _ClassVar[int]
    allowed_scope: Scope
    allowed_privacy_classes: _containers.RepeatedScalarFieldContainer[PrivacyClass]
    allowed_visibility_groups: _containers.RepeatedScalarFieldContainer[str]
    policy_context_id: bytes
    def __init__(self, allowed_scope: _Optional[_Union[Scope, _Mapping]] = ..., allowed_privacy_classes: _Optional[_Iterable[_Union[PrivacyClass, str]]] = ..., allowed_visibility_groups: _Optional[_Iterable[str]] = ..., policy_context_id: _Optional[bytes] = ...) -> None: ...

class RequestContext(_message.Message):
    __slots__ = ("request_id", "trace_id", "span_id", "principal_id", "on_behalf_of_id", "tenant_id", "site_id", "robot_id", "purpose")
    REQUEST_ID_FIELD_NUMBER: _ClassVar[int]
    TRACE_ID_FIELD_NUMBER: _ClassVar[int]
    SPAN_ID_FIELD_NUMBER: _ClassVar[int]
    PRINCIPAL_ID_FIELD_NUMBER: _ClassVar[int]
    ON_BEHALF_OF_ID_FIELD_NUMBER: _ClassVar[int]
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PURPOSE_FIELD_NUMBER: _ClassVar[int]
    request_id: bytes
    trace_id: bytes
    span_id: bytes
    principal_id: bytes
    on_behalf_of_id: bytes
    tenant_id: bytes
    site_id: bytes
    robot_id: bytes
    purpose: str
    def __init__(self, request_id: _Optional[bytes] = ..., trace_id: _Optional[bytes] = ..., span_id: _Optional[bytes] = ..., principal_id: _Optional[bytes] = ..., on_behalf_of_id: _Optional[bytes] = ..., tenant_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., purpose: _Optional[str] = ...) -> None: ...

class EvidenceReference(_message.Message):
    __slots__ = ("evidence_id", "start_time", "end_time", "frame_start", "frame_end", "region_2d", "region_3d", "coordinate_frame", "channel_or_topic", "transcript_span", "metadata")
    EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    START_TIME_FIELD_NUMBER: _ClassVar[int]
    END_TIME_FIELD_NUMBER: _ClassVar[int]
    FRAME_START_FIELD_NUMBER: _ClassVar[int]
    FRAME_END_FIELD_NUMBER: _ClassVar[int]
    REGION_2D_FIELD_NUMBER: _ClassVar[int]
    REGION_3D_FIELD_NUMBER: _ClassVar[int]
    COORDINATE_FRAME_FIELD_NUMBER: _ClassVar[int]
    CHANNEL_OR_TOPIC_FIELD_NUMBER: _ClassVar[int]
    TRANSCRIPT_SPAN_FIELD_NUMBER: _ClassVar[int]
    METADATA_FIELD_NUMBER: _ClassVar[int]
    evidence_id: bytes
    start_time: _timestamp_pb2.Timestamp
    end_time: _timestamp_pb2.Timestamp
    frame_start: int
    frame_end: int
    region_2d: Region2D
    region_3d: Region3D
    coordinate_frame: str
    channel_or_topic: str
    transcript_span: str
    metadata: _struct_pb2.Struct
    def __init__(self, evidence_id: _Optional[bytes] = ..., start_time: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., end_time: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., frame_start: _Optional[int] = ..., frame_end: _Optional[int] = ..., region_2d: _Optional[_Union[Region2D, _Mapping]] = ..., region_3d: _Optional[_Union[Region3D, _Mapping]] = ..., coordinate_frame: _Optional[str] = ..., channel_or_topic: _Optional[str] = ..., transcript_span: _Optional[str] = ..., metadata: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class Signature(_message.Message):
    __slots__ = ("algorithm", "key_id", "value", "signed_at")
    ALGORITHM_FIELD_NUMBER: _ClassVar[int]
    KEY_ID_FIELD_NUMBER: _ClassVar[int]
    VALUE_FIELD_NUMBER: _ClassVar[int]
    SIGNED_AT_FIELD_NUMBER: _ClassVar[int]
    algorithm: str
    key_id: bytes
    value: bytes
    signed_at: _timestamp_pb2.Timestamp
    def __init__(self, algorithm: _Optional[str] = ..., key_id: _Optional[bytes] = ..., value: _Optional[bytes] = ..., signed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class ArtifactVersion(_message.Message):
    __slots__ = ("name", "version", "content_hash")
    NAME_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    name: str
    version: str
    content_hash: bytes
    def __init__(self, name: _Optional[str] = ..., version: _Optional[str] = ..., content_hash: _Optional[bytes] = ...) -> None: ...

class ResourceUsage(_message.Message):
    __slots__ = ("cpu_time_ms", "accelerator_time_ms", "memory_bytes_peak", "input_bytes", "output_bytes", "input_tokens", "output_tokens", "cost", "cost_currency")
    CPU_TIME_MS_FIELD_NUMBER: _ClassVar[int]
    ACCELERATOR_TIME_MS_FIELD_NUMBER: _ClassVar[int]
    MEMORY_BYTES_PEAK_FIELD_NUMBER: _ClassVar[int]
    INPUT_BYTES_FIELD_NUMBER: _ClassVar[int]
    OUTPUT_BYTES_FIELD_NUMBER: _ClassVar[int]
    INPUT_TOKENS_FIELD_NUMBER: _ClassVar[int]
    OUTPUT_TOKENS_FIELD_NUMBER: _ClassVar[int]
    COST_FIELD_NUMBER: _ClassVar[int]
    COST_CURRENCY_FIELD_NUMBER: _ClassVar[int]
    cpu_time_ms: int
    accelerator_time_ms: int
    memory_bytes_peak: int
    input_bytes: int
    output_bytes: int
    input_tokens: int
    output_tokens: int
    cost: float
    cost_currency: str
    def __init__(self, cpu_time_ms: _Optional[int] = ..., accelerator_time_ms: _Optional[int] = ..., memory_bytes_peak: _Optional[int] = ..., input_bytes: _Optional[int] = ..., output_bytes: _Optional[int] = ..., input_tokens: _Optional[int] = ..., output_tokens: _Optional[int] = ..., cost: _Optional[float] = ..., cost_currency: _Optional[str] = ...) -> None: ...

class ErrorDetail(_message.Message):
    __slots__ = ("code", "human_safe_message", "retryable", "trace_id", "related_object_ids", "suggested_recovery")
    CODE_FIELD_NUMBER: _ClassVar[int]
    HUMAN_SAFE_MESSAGE_FIELD_NUMBER: _ClassVar[int]
    RETRYABLE_FIELD_NUMBER: _ClassVar[int]
    TRACE_ID_FIELD_NUMBER: _ClassVar[int]
    RELATED_OBJECT_IDS_FIELD_NUMBER: _ClassVar[int]
    SUGGESTED_RECOVERY_FIELD_NUMBER: _ClassVar[int]
    code: EngramErrorCode
    human_safe_message: str
    retryable: bool
    trace_id: bytes
    related_object_ids: _containers.RepeatedScalarFieldContainer[bytes]
    suggested_recovery: str
    def __init__(self, code: _Optional[_Union[EngramErrorCode, str]] = ..., human_safe_message: _Optional[str] = ..., retryable: _Optional[bool] = ..., trace_id: _Optional[bytes] = ..., related_object_ids: _Optional[_Iterable[bytes]] = ..., suggested_recovery: _Optional[str] = ...) -> None: ...

class CursorPageRequest(_message.Message):
    __slots__ = ("page_size", "cursor")
    PAGE_SIZE_FIELD_NUMBER: _ClassVar[int]
    CURSOR_FIELD_NUMBER: _ClassVar[int]
    page_size: int
    cursor: str
    def __init__(self, page_size: _Optional[int] = ..., cursor: _Optional[str] = ...) -> None: ...

class CursorPageResponse(_message.Message):
    __slots__ = ("next_cursor", "snapshot_version", "expires_at")
    NEXT_CURSOR_FIELD_NUMBER: _ClassVar[int]
    SNAPSHOT_VERSION_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    next_cursor: str
    snapshot_version: bytes
    expires_at: _timestamp_pb2.Timestamp
    def __init__(self, next_cursor: _Optional[str] = ..., snapshot_version: _Optional[bytes] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...
