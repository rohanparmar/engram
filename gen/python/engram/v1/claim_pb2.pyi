import datetime

from engram.v1 import common_pb2 as _common_pb2
from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class ProposerType(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    PROPOSER_TYPE_UNSPECIFIED: _ClassVar[ProposerType]
    PROPOSER_TYPE_HUMAN: _ClassVar[ProposerType]
    PROPOSER_TYPE_ROBOT: _ClassVar[ProposerType]
    PROPOSER_TYPE_MODEL: _ClassVar[ProposerType]
    PROPOSER_TYPE_SERVICE: _ClassVar[ProposerType]
    PROPOSER_TYPE_EXTERNAL_SYSTEM: _ClassVar[ProposerType]

class ClaimStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    CLAIM_STATUS_UNSPECIFIED: _ClassVar[ClaimStatus]
    CLAIM_STATUS_RAW: _ClassVar[ClaimStatus]
    CLAIM_STATUS_PROPOSED: _ClassVar[ClaimStatus]
    CLAIM_STATUS_PROVISIONAL: _ClassVar[ClaimStatus]
    CLAIM_STATUS_CORROBORATED: _ClassVar[ClaimStatus]
    CLAIM_STATUS_DISPUTED: _ClassVar[ClaimStatus]
    CLAIM_STATUS_REJECTED: _ClassVar[ClaimStatus]
    CLAIM_STATUS_STALE: _ClassVar[ClaimStatus]
    CLAIM_STATUS_SUPERSEDED: _ClassVar[ClaimStatus]
    CLAIM_STATUS_REDACTED: _ClassVar[ClaimStatus]

class ClaimEdgeType(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    CLAIM_EDGE_TYPE_UNSPECIFIED: _ClassVar[ClaimEdgeType]
    CLAIM_EDGE_TYPE_SUPPORTS: _ClassVar[ClaimEdgeType]
    CLAIM_EDGE_TYPE_CONTRADICTS: _ClassVar[ClaimEdgeType]
    CLAIM_EDGE_TYPE_SUPERSEDES: _ClassVar[ClaimEdgeType]
    CLAIM_EDGE_TYPE_DERIVED_FROM: _ClassVar[ClaimEdgeType]
    CLAIM_EDGE_TYPE_DEPENDS_ON: _ClassVar[ClaimEdgeType]
    CLAIM_EDGE_TYPE_SAME_PROPOSITION_AS: _ClassVar[ClaimEdgeType]
    CLAIM_EDGE_TYPE_NARROWS_SCOPE_OF: _ClassVar[ClaimEdgeType]
PROPOSER_TYPE_UNSPECIFIED: ProposerType
PROPOSER_TYPE_HUMAN: ProposerType
PROPOSER_TYPE_ROBOT: ProposerType
PROPOSER_TYPE_MODEL: ProposerType
PROPOSER_TYPE_SERVICE: ProposerType
PROPOSER_TYPE_EXTERNAL_SYSTEM: ProposerType
CLAIM_STATUS_UNSPECIFIED: ClaimStatus
CLAIM_STATUS_RAW: ClaimStatus
CLAIM_STATUS_PROPOSED: ClaimStatus
CLAIM_STATUS_PROVISIONAL: ClaimStatus
CLAIM_STATUS_CORROBORATED: ClaimStatus
CLAIM_STATUS_DISPUTED: ClaimStatus
CLAIM_STATUS_REJECTED: ClaimStatus
CLAIM_STATUS_STALE: ClaimStatus
CLAIM_STATUS_SUPERSEDED: ClaimStatus
CLAIM_STATUS_REDACTED: ClaimStatus
CLAIM_EDGE_TYPE_UNSPECIFIED: ClaimEdgeType
CLAIM_EDGE_TYPE_SUPPORTS: ClaimEdgeType
CLAIM_EDGE_TYPE_CONTRADICTS: ClaimEdgeType
CLAIM_EDGE_TYPE_SUPERSEDES: ClaimEdgeType
CLAIM_EDGE_TYPE_DERIVED_FROM: ClaimEdgeType
CLAIM_EDGE_TYPE_DEPENDS_ON: ClaimEdgeType
CLAIM_EDGE_TYPE_SAME_PROPOSITION_AS: ClaimEdgeType
CLAIM_EDGE_TYPE_NARROWS_SCOPE_OF: ClaimEdgeType

class Claim(_message.Message):
    __slots__ = ("claim_id", "site_id", "subject_entity_id", "predicate", "object", "unit", "valid_time", "recorded_at", "source_event_id", "proposed_by_actor_id", "proposer_type", "proposer_version", "initial_confidence", "scope", "privacy_class", "status", "metadata")
    CLAIM_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    SUBJECT_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    OBJECT_FIELD_NUMBER: _ClassVar[int]
    UNIT_FIELD_NUMBER: _ClassVar[int]
    VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    RECORDED_AT_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    PROPOSED_BY_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    PROPOSER_TYPE_FIELD_NUMBER: _ClassVar[int]
    PROPOSER_VERSION_FIELD_NUMBER: _ClassVar[int]
    INITIAL_CONFIDENCE_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    METADATA_FIELD_NUMBER: _ClassVar[int]
    claim_id: bytes
    site_id: bytes
    subject_entity_id: bytes
    predicate: str
    object: _common_pb2.ScalarValue
    unit: str
    valid_time: _common_pb2.TimeInterval
    recorded_at: _timestamp_pb2.Timestamp
    source_event_id: bytes
    proposed_by_actor_id: bytes
    proposer_type: ProposerType
    proposer_version: str
    initial_confidence: float
    scope: _common_pb2.Scope
    privacy_class: _common_pb2.PrivacyClass
    status: ClaimStatus
    metadata: _struct_pb2.Struct
    def __init__(self, claim_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., subject_entity_id: _Optional[bytes] = ..., predicate: _Optional[str] = ..., object: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., unit: _Optional[str] = ..., valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., recorded_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., source_event_id: _Optional[bytes] = ..., proposed_by_actor_id: _Optional[bytes] = ..., proposer_type: _Optional[_Union[ProposerType, str]] = ..., proposer_version: _Optional[str] = ..., initial_confidence: _Optional[float] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., status: _Optional[_Union[ClaimStatus, str]] = ..., metadata: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class ClaimEdge(_message.Message):
    __slots__ = ("edge_id", "source_claim_id", "target_claim_id", "edge_type", "source_event_id", "recorded_at", "metadata")
    EDGE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_CLAIM_ID_FIELD_NUMBER: _ClassVar[int]
    TARGET_CLAIM_ID_FIELD_NUMBER: _ClassVar[int]
    EDGE_TYPE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    RECORDED_AT_FIELD_NUMBER: _ClassVar[int]
    METADATA_FIELD_NUMBER: _ClassVar[int]
    edge_id: bytes
    source_claim_id: bytes
    target_claim_id: bytes
    edge_type: ClaimEdgeType
    source_event_id: bytes
    recorded_at: _timestamp_pb2.Timestamp
    metadata: _struct_pb2.Struct
    def __init__(self, edge_id: _Optional[bytes] = ..., source_claim_id: _Optional[bytes] = ..., target_claim_id: _Optional[bytes] = ..., edge_type: _Optional[_Union[ClaimEdgeType, str]] = ..., source_event_id: _Optional[bytes] = ..., recorded_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., metadata: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class ClaimSet(_message.Message):
    __slots__ = ("claims", "edges")
    CLAIMS_FIELD_NUMBER: _ClassVar[int]
    EDGES_FIELD_NUMBER: _ClassVar[int]
    claims: _containers.RepeatedCompositeFieldContainer[Claim]
    edges: _containers.RepeatedCompositeFieldContainer[ClaimEdge]
    def __init__(self, claims: _Optional[_Iterable[_Union[Claim, _Mapping]]] = ..., edges: _Optional[_Iterable[_Union[ClaimEdge, _Mapping]]] = ...) -> None: ...
