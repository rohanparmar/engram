import datetime

from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import homewalk_demo_pb2 as _homewalk_demo_pb2
from engram.v1 import homewalk_operations_pb2 as _homewalk_operations_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkIdentitySlot(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_IDENTITY_SLOT_UNSPECIFIED: _ClassVar[HomewalkIdentitySlot]
    HOMEWALK_IDENTITY_SLOT_SUBJECT: _ClassVar[HomewalkIdentitySlot]
    HOMEWALK_IDENTITY_SLOT_ENTITY_VALUE: _ClassVar[HomewalkIdentitySlot]

class HomewalkObservedIdentityKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_OBSERVED_IDENTITY_KIND_UNSPECIFIED: _ClassVar[HomewalkObservedIdentityKind]
    HOMEWALK_OBSERVED_IDENTITY_KIND_OBJECT: _ClassVar[HomewalkObservedIdentityKind]
    HOMEWALK_OBSERVED_IDENTITY_KIND_OBSERVED_ANCHOR: _ClassVar[HomewalkObservedIdentityKind]
HOMEWALK_IDENTITY_SLOT_UNSPECIFIED: HomewalkIdentitySlot
HOMEWALK_IDENTITY_SLOT_SUBJECT: HomewalkIdentitySlot
HOMEWALK_IDENTITY_SLOT_ENTITY_VALUE: HomewalkIdentitySlot
HOMEWALK_OBSERVED_IDENTITY_KIND_UNSPECIFIED: HomewalkObservedIdentityKind
HOMEWALK_OBSERVED_IDENTITY_KIND_OBJECT: HomewalkObservedIdentityKind
HOMEWALK_OBSERVED_IDENTITY_KIND_OBSERVED_ANCHOR: HomewalkObservedIdentityKind

class HomewalkCandidateReference(_message.Message):
    __slots__ = ("source_session_id", "source_package_sha256", "imported_revision", "candidate_batch_event_id", "candidate_batch_sha256", "external_candidate_id", "candidate_sha256")
    SOURCE_SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PACKAGE_SHA256_FIELD_NUMBER: _ClassVar[int]
    IMPORTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_BATCH_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_BATCH_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_SHA256_FIELD_NUMBER: _ClassVar[int]
    source_session_id: str
    source_package_sha256: bytes
    imported_revision: int
    candidate_batch_event_id: bytes
    candidate_batch_sha256: bytes
    external_candidate_id: str
    candidate_sha256: bytes
    def __init__(self, source_session_id: _Optional[str] = ..., source_package_sha256: _Optional[bytes] = ..., imported_revision: _Optional[int] = ..., candidate_batch_event_id: _Optional[bytes] = ..., candidate_batch_sha256: _Optional[bytes] = ..., external_candidate_id: _Optional[str] = ..., candidate_sha256: _Optional[bytes] = ...) -> None: ...

class HomewalkObservedIdentityDeclaration(_message.Message):
    __slots__ = ("contract_version", "candidate", "slot", "identity_kind", "external_identity_id", "observed_sources")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_FIELD_NUMBER: _ClassVar[int]
    SLOT_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_KIND_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_IDENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_SOURCES_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    candidate: HomewalkCandidateReference
    slot: HomewalkIdentitySlot
    identity_kind: HomewalkObservedIdentityKind
    external_identity_id: str
    observed_sources: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    def __init__(self, contract_version: _Optional[str] = ..., candidate: _Optional[_Union[HomewalkCandidateReference, _Mapping]] = ..., slot: _Optional[_Union[HomewalkIdentitySlot, str]] = ..., identity_kind: _Optional[_Union[HomewalkObservedIdentityKind, str]] = ..., external_identity_id: _Optional[str] = ..., observed_sources: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ...) -> None: ...

class HomewalkIdentityMappingEffect(_message.Message):
    __slots__ = ("contract_version", "candidate", "producer_namespace", "declaration_event_id", "assessment_event_id", "review_event_id", "slot", "identity_kind", "external_identity_id", "observed_entity_id", "identity_hypothesis_id", "decision", "identity_resolution_id", "entity_merge_id", "compensation_split_id", "supersedes_mapping_receipt_event_id")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_FIELD_NUMBER: _ClassVar[int]
    PRODUCER_NAMESPACE_FIELD_NUMBER: _ClassVar[int]
    DECLARATION_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    ASSESSMENT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    REVIEW_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    SLOT_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_KIND_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_IDENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_HYPOTHESIS_ID_FIELD_NUMBER: _ClassVar[int]
    DECISION_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_RESOLUTION_ID_FIELD_NUMBER: _ClassVar[int]
    ENTITY_MERGE_ID_FIELD_NUMBER: _ClassVar[int]
    COMPENSATION_SPLIT_ID_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDES_MAPPING_RECEIPT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    candidate: HomewalkCandidateReference
    producer_namespace: str
    declaration_event_id: bytes
    assessment_event_id: bytes
    review_event_id: bytes
    slot: HomewalkIdentitySlot
    identity_kind: HomewalkObservedIdentityKind
    external_identity_id: str
    observed_entity_id: bytes
    identity_hypothesis_id: bytes
    decision: _homewalk_demo_pb2.HomewalkReviewDecision
    identity_resolution_id: bytes
    entity_merge_id: bytes
    compensation_split_id: bytes
    supersedes_mapping_receipt_event_id: bytes
    def __init__(self, contract_version: _Optional[str] = ..., candidate: _Optional[_Union[HomewalkCandidateReference, _Mapping]] = ..., producer_namespace: _Optional[str] = ..., declaration_event_id: _Optional[bytes] = ..., assessment_event_id: _Optional[bytes] = ..., review_event_id: _Optional[bytes] = ..., slot: _Optional[_Union[HomewalkIdentitySlot, str]] = ..., identity_kind: _Optional[_Union[HomewalkObservedIdentityKind, str]] = ..., external_identity_id: _Optional[str] = ..., observed_entity_id: _Optional[bytes] = ..., identity_hypothesis_id: _Optional[bytes] = ..., decision: _Optional[_Union[_homewalk_demo_pb2.HomewalkReviewDecision, str]] = ..., identity_resolution_id: _Optional[bytes] = ..., entity_merge_id: _Optional[bytes] = ..., compensation_split_id: _Optional[bytes] = ..., supersedes_mapping_receipt_event_id: _Optional[bytes] = ...) -> None: ...

class HomewalkPredicateTeaching(_message.Message):
    __slots__ = ("contract_version", "candidate", "scope", "subject_external_id", "predicate", "external_entity_value", "canonical_entity_id", "world_valid_time", "source_evidence", "supersedes_teaching_event_id")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    SUBJECT_EXTERNAL_ID_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_ENTITY_VALUE_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    WORLD_VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDES_TEACHING_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    candidate: HomewalkCandidateReference
    scope: _common_pb2.Scope
    subject_external_id: str
    predicate: str
    external_entity_value: str
    canonical_entity_id: bytes
    world_valid_time: _common_pb2.TimeInterval
    source_evidence: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    supersedes_teaching_event_id: bytes
    def __init__(self, contract_version: _Optional[str] = ..., candidate: _Optional[_Union[HomewalkCandidateReference, _Mapping]] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., subject_external_id: _Optional[str] = ..., predicate: _Optional[str] = ..., external_entity_value: _Optional[str] = ..., canonical_entity_id: _Optional[bytes] = ..., world_valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., source_evidence: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., supersedes_teaching_event_id: _Optional[bytes] = ...) -> None: ...

class HomewalkObservationMeasurement(_message.Message):
    __slots__ = ("contract_version", "candidate", "source_evidence", "clock_qualification", "frame_qualification", "quality_profile", "source_frame", "measured_at", "measurement_valid_time", "clock_uncertainty_ns", "subject_bounds", "reference_bounds", "subject_error_bound_m", "reference_error_bound_m")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    CLOCK_QUALIFICATION_FIELD_NUMBER: _ClassVar[int]
    FRAME_QUALIFICATION_FIELD_NUMBER: _ClassVar[int]
    QUALITY_PROFILE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FRAME_FIELD_NUMBER: _ClassVar[int]
    MEASURED_AT_FIELD_NUMBER: _ClassVar[int]
    MEASUREMENT_VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    CLOCK_UNCERTAINTY_NS_FIELD_NUMBER: _ClassVar[int]
    SUBJECT_BOUNDS_FIELD_NUMBER: _ClassVar[int]
    REFERENCE_BOUNDS_FIELD_NUMBER: _ClassVar[int]
    SUBJECT_ERROR_BOUND_M_FIELD_NUMBER: _ClassVar[int]
    REFERENCE_ERROR_BOUND_M_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    candidate: HomewalkCandidateReference
    source_evidence: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    clock_qualification: _homewalk_operations_pb2.HomewalkArtifactReference
    frame_qualification: _homewalk_operations_pb2.HomewalkArtifactReference
    quality_profile: _homewalk_operations_pb2.HomewalkArtifactReference
    source_frame: str
    measured_at: _timestamp_pb2.Timestamp
    measurement_valid_time: _common_pb2.TimeInterval
    clock_uncertainty_ns: int
    subject_bounds: _common_pb2.Region3D
    reference_bounds: _common_pb2.Region3D
    subject_error_bound_m: float
    reference_error_bound_m: float
    def __init__(self, contract_version: _Optional[str] = ..., candidate: _Optional[_Union[HomewalkCandidateReference, _Mapping]] = ..., source_evidence: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., clock_qualification: _Optional[_Union[_homewalk_operations_pb2.HomewalkArtifactReference, _Mapping]] = ..., frame_qualification: _Optional[_Union[_homewalk_operations_pb2.HomewalkArtifactReference, _Mapping]] = ..., quality_profile: _Optional[_Union[_homewalk_operations_pb2.HomewalkArtifactReference, _Mapping]] = ..., source_frame: _Optional[str] = ..., measured_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., measurement_valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., clock_uncertainty_ns: _Optional[int] = ..., subject_bounds: _Optional[_Union[_common_pb2.Region3D, _Mapping]] = ..., reference_bounds: _Optional[_Union[_common_pb2.Region3D, _Mapping]] = ..., subject_error_bound_m: _Optional[float] = ..., reference_error_bound_m: _Optional[float] = ...) -> None: ...
