import datetime

from engram.v1 import authorization_pb2 as _authorization_pb2
from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import robot_pb2 as _robot_pb2
from engram.v1 import sync_pb2 as _sync_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class GenericRobotAdapterServiceRecordRequest(_message.Message):
    __slots__ = ("context", "robot_boot_id", "source_sequence", "observed_at", "clock_uncertainty_ms", "causal_parent_ids", "evidence_refs", "privacy_class", "retention_class", "observation", "outcome")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    ROBOT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_AT_FIELD_NUMBER: _ClassVar[int]
    CLOCK_UNCERTAINTY_MS_FIELD_NUMBER: _ClassVar[int]
    CAUSAL_PARENT_IDS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    RETENTION_CLASS_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_FIELD_NUMBER: _ClassVar[int]
    OUTCOME_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    robot_boot_id: bytes
    source_sequence: int
    observed_at: _timestamp_pb2.Timestamp
    clock_uncertainty_ms: int
    causal_parent_ids: _containers.RepeatedScalarFieldContainer[bytes]
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    privacy_class: _common_pb2.PrivacyClass
    retention_class: _common_pb2.RetentionClass
    observation: _robot_pb2.RobotObservation
    outcome: _authorization_pb2.ActionOutcome
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., robot_boot_id: _Optional[bytes] = ..., source_sequence: _Optional[int] = ..., observed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., clock_uncertainty_ms: _Optional[int] = ..., causal_parent_ids: _Optional[_Iterable[bytes]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., retention_class: _Optional[_Union[_common_pb2.RetentionClass, str]] = ..., observation: _Optional[_Union[_robot_pb2.RobotObservation, _Mapping]] = ..., outcome: _Optional[_Union[_authorization_pb2.ActionOutcome, _Mapping]] = ...) -> None: ...

class GenericRobotAdapterServiceRecordResponse(_message.Message):
    __slots__ = ("event_id", "content_hash", "status", "reason_code", "admission_scope")
    EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    REASON_CODE_FIELD_NUMBER: _ClassVar[int]
    ADMISSION_SCOPE_FIELD_NUMBER: _ClassVar[int]
    event_id: bytes
    content_hash: bytes
    status: _sync_pb2.EventAppendStatus
    reason_code: _sync_pb2.EventAppendReasonCode
    admission_scope: _sync_pb2.EventAdmissionScope
    def __init__(self, event_id: _Optional[bytes] = ..., content_hash: _Optional[bytes] = ..., status: _Optional[_Union[_sync_pb2.EventAppendStatus, str]] = ..., reason_code: _Optional[_Union[_sync_pb2.EventAppendReasonCode, str]] = ..., admission_scope: _Optional[_Union[_sync_pb2.EventAdmissionScope, str]] = ...) -> None: ...
