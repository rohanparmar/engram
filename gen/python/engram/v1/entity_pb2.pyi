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

class EntityType(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ENTITY_TYPE_UNSPECIFIED: _ClassVar[EntityType]
    ENTITY_TYPE_PERSON: _ClassVar[EntityType]
    ENTITY_TYPE_ROBOT: _ClassVar[EntityType]
    ENTITY_TYPE_OBJECT_INSTANCE: _ClassVar[EntityType]
    ENTITY_TYPE_PLACE: _ClassVar[EntityType]
    ENTITY_TYPE_CONTAINER: _ClassVar[EntityType]
    ENTITY_TYPE_DEVICE: _ClassVar[EntityType]
    ENTITY_TYPE_TASK: _ClassVar[EntityType]
    ENTITY_TYPE_SKILL: _ClassVar[EntityType]
    ENTITY_TYPE_PROCEDURE: _ClassVar[EntityType]
    ENTITY_TYPE_POLICY: _ClassVar[EntityType]
    ENTITY_TYPE_ORGANIZATION: _ClassVar[EntityType]
    ENTITY_TYPE_SITE: _ClassVar[EntityType]
    ENTITY_TYPE_EXTERNAL_SYSTEM: _ClassVar[EntityType]

class EntityStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ENTITY_STATUS_UNSPECIFIED: _ClassVar[EntityStatus]
    ENTITY_STATUS_ACTIVE: _ClassVar[EntityStatus]
    ENTITY_STATUS_UNRESOLVED: _ClassVar[EntityStatus]
    ENTITY_STATUS_MERGED: _ClassVar[EntityStatus]
    ENTITY_STATUS_SPLIT: _ClassVar[EntityStatus]
    ENTITY_STATUS_RETIRED: _ClassVar[EntityStatus]
    ENTITY_STATUS_REDACTED: _ClassVar[EntityStatus]

class AliasKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ALIAS_KIND_UNSPECIFIED: _ClassVar[AliasKind]
    ALIAS_KIND_NAME: _ClassVar[AliasKind]
    ALIAS_KIND_USER_PHRASE: _ClassVar[AliasKind]
    ALIAS_KIND_BARCODE: _ClassVar[AliasKind]
    ALIAS_KIND_RFID: _ClassVar[AliasKind]
    ALIAS_KIND_SERIAL_NUMBER: _ClassVar[AliasKind]
    ALIAS_KIND_DEVICE_ID: _ClassVar[AliasKind]
    ALIAS_KIND_EXTERNAL_SYSTEM_ID: _ClassVar[AliasKind]
    ALIAS_KIND_VISUAL_TRACK_ID: _ClassVar[AliasKind]

class IdentityHypothesisStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    IDENTITY_HYPOTHESIS_STATUS_UNSPECIFIED: _ClassVar[IdentityHypothesisStatus]
    IDENTITY_HYPOTHESIS_STATUS_UNRESOLVED: _ClassVar[IdentityHypothesisStatus]
    IDENTITY_HYPOTHESIS_STATUS_RESOLVED: _ClassVar[IdentityHypothesisStatus]
    IDENTITY_HYPOTHESIS_STATUS_REJECTED: _ClassVar[IdentityHypothesisStatus]
ENTITY_TYPE_UNSPECIFIED: EntityType
ENTITY_TYPE_PERSON: EntityType
ENTITY_TYPE_ROBOT: EntityType
ENTITY_TYPE_OBJECT_INSTANCE: EntityType
ENTITY_TYPE_PLACE: EntityType
ENTITY_TYPE_CONTAINER: EntityType
ENTITY_TYPE_DEVICE: EntityType
ENTITY_TYPE_TASK: EntityType
ENTITY_TYPE_SKILL: EntityType
ENTITY_TYPE_PROCEDURE: EntityType
ENTITY_TYPE_POLICY: EntityType
ENTITY_TYPE_ORGANIZATION: EntityType
ENTITY_TYPE_SITE: EntityType
ENTITY_TYPE_EXTERNAL_SYSTEM: EntityType
ENTITY_STATUS_UNSPECIFIED: EntityStatus
ENTITY_STATUS_ACTIVE: EntityStatus
ENTITY_STATUS_UNRESOLVED: EntityStatus
ENTITY_STATUS_MERGED: EntityStatus
ENTITY_STATUS_SPLIT: EntityStatus
ENTITY_STATUS_RETIRED: EntityStatus
ENTITY_STATUS_REDACTED: EntityStatus
ALIAS_KIND_UNSPECIFIED: AliasKind
ALIAS_KIND_NAME: AliasKind
ALIAS_KIND_USER_PHRASE: AliasKind
ALIAS_KIND_BARCODE: AliasKind
ALIAS_KIND_RFID: AliasKind
ALIAS_KIND_SERIAL_NUMBER: AliasKind
ALIAS_KIND_DEVICE_ID: AliasKind
ALIAS_KIND_EXTERNAL_SYSTEM_ID: AliasKind
ALIAS_KIND_VISUAL_TRACK_ID: AliasKind
IDENTITY_HYPOTHESIS_STATUS_UNSPECIFIED: IdentityHypothesisStatus
IDENTITY_HYPOTHESIS_STATUS_UNRESOLVED: IdentityHypothesisStatus
IDENTITY_HYPOTHESIS_STATUS_RESOLVED: IdentityHypothesisStatus
IDENTITY_HYPOTHESIS_STATUS_REJECTED: IdentityHypothesisStatus

class Entity(_message.Message):
    __slots__ = ("entity_id", "entity_type", "site_id", "canonical_name", "display_name", "status", "created_at", "retired_at", "metadata", "privacy_scope", "privacy_class")
    ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    ENTITY_TYPE_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_NAME_FIELD_NUMBER: _ClassVar[int]
    DISPLAY_NAME_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    RETIRED_AT_FIELD_NUMBER: _ClassVar[int]
    METADATA_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_SCOPE_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    entity_id: bytes
    entity_type: EntityType
    site_id: bytes
    canonical_name: str
    display_name: str
    status: EntityStatus
    created_at: _timestamp_pb2.Timestamp
    retired_at: _timestamp_pb2.Timestamp
    metadata: _struct_pb2.Struct
    privacy_scope: _common_pb2.Scope
    privacy_class: _common_pb2.PrivacyClass
    def __init__(self, entity_id: _Optional[bytes] = ..., entity_type: _Optional[_Union[EntityType, str]] = ..., site_id: _Optional[bytes] = ..., canonical_name: _Optional[str] = ..., display_name: _Optional[str] = ..., status: _Optional[_Union[EntityStatus, str]] = ..., created_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., retired_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., metadata: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., privacy_scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ...) -> None: ...

class EntityAlias(_message.Message):
    __slots__ = ("alias_id", "entity_id", "kind", "value", "scope", "valid_from", "valid_until", "source_event_id")
    ALIAS_ID_FIELD_NUMBER: _ClassVar[int]
    ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    KIND_FIELD_NUMBER: _ClassVar[int]
    VALUE_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    VALID_FROM_FIELD_NUMBER: _ClassVar[int]
    VALID_UNTIL_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    alias_id: bytes
    entity_id: bytes
    kind: AliasKind
    value: str
    scope: _common_pb2.Scope
    valid_from: _timestamp_pb2.Timestamp
    valid_until: _timestamp_pb2.Timestamp
    source_event_id: bytes
    def __init__(self, alias_id: _Optional[bytes] = ..., entity_id: _Optional[bytes] = ..., kind: _Optional[_Union[AliasKind, str]] = ..., value: _Optional[str] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., valid_from: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., valid_until: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., source_event_id: _Optional[bytes] = ...) -> None: ...

class IdentityCandidate(_message.Message):
    __slots__ = ("entity_id", "new_entity", "probability")
    ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    NEW_ENTITY_FIELD_NUMBER: _ClassVar[int]
    PROBABILITY_FIELD_NUMBER: _ClassVar[int]
    entity_id: bytes
    new_entity: bool
    probability: float
    def __init__(self, entity_id: _Optional[bytes] = ..., new_entity: _Optional[bool] = ..., probability: _Optional[float] = ...) -> None: ...

class IdentityHypothesis(_message.Message):
    __slots__ = ("hypothesis_id", "observed_entity_id", "candidates", "status", "evidence_refs", "proposed_by_actor_id", "recorded_at")
    HYPOTHESIS_ID_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    CANDIDATES_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    PROPOSED_BY_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    RECORDED_AT_FIELD_NUMBER: _ClassVar[int]
    hypothesis_id: bytes
    observed_entity_id: bytes
    candidates: _containers.RepeatedCompositeFieldContainer[IdentityCandidate]
    status: IdentityHypothesisStatus
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    proposed_by_actor_id: bytes
    recorded_at: _timestamp_pb2.Timestamp
    def __init__(self, hypothesis_id: _Optional[bytes] = ..., observed_entity_id: _Optional[bytes] = ..., candidates: _Optional[_Iterable[_Union[IdentityCandidate, _Mapping]]] = ..., status: _Optional[_Union[IdentityHypothesisStatus, str]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., proposed_by_actor_id: _Optional[bytes] = ..., recorded_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class EntityMerge(_message.Message):
    __slots__ = ("merge_id", "source_entity_ids", "target_entity_id", "evidence_refs", "actor_id", "confidence", "affected_claim_ids", "source_event_id")
    MERGE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_ENTITY_IDS_FIELD_NUMBER: _ClassVar[int]
    TARGET_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    CONFIDENCE_FIELD_NUMBER: _ClassVar[int]
    AFFECTED_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    merge_id: bytes
    source_entity_ids: _containers.RepeatedScalarFieldContainer[bytes]
    target_entity_id: bytes
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    actor_id: bytes
    confidence: float
    affected_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    source_event_id: bytes
    def __init__(self, merge_id: _Optional[bytes] = ..., source_entity_ids: _Optional[_Iterable[bytes]] = ..., target_entity_id: _Optional[bytes] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., actor_id: _Optional[bytes] = ..., confidence: _Optional[float] = ..., affected_claim_ids: _Optional[_Iterable[bytes]] = ..., source_event_id: _Optional[bytes] = ...) -> None: ...

class EntitySplit(_message.Message):
    __slots__ = ("split_id", "source_entity_id", "target_entity_ids", "evidence_refs", "actor_id", "confidence", "affected_claim_ids", "source_event_id")
    SPLIT_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    TARGET_ENTITY_IDS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    CONFIDENCE_FIELD_NUMBER: _ClassVar[int]
    AFFECTED_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    split_id: bytes
    source_entity_id: bytes
    target_entity_ids: _containers.RepeatedScalarFieldContainer[bytes]
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    actor_id: bytes
    confidence: float
    affected_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    source_event_id: bytes
    def __init__(self, split_id: _Optional[bytes] = ..., source_entity_id: _Optional[bytes] = ..., target_entity_ids: _Optional[_Iterable[bytes]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., actor_id: _Optional[bytes] = ..., confidence: _Optional[float] = ..., affected_claim_ids: _Optional[_Iterable[bytes]] = ..., source_event_id: _Optional[bytes] = ...) -> None: ...
