from engram.v1 import common_pb2 as _common_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkReviewDecision(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_REVIEW_DECISION_UNSPECIFIED: _ClassVar[HomewalkReviewDecision]
    HOMEWALK_REVIEW_DECISION_CONFIRM_NEW: _ClassVar[HomewalkReviewDecision]
    HOMEWALK_REVIEW_DECISION_CONFIRM_SAME: _ClassVar[HomewalkReviewDecision]
    HOMEWALK_REVIEW_DECISION_REJECT: _ClassVar[HomewalkReviewDecision]
    HOMEWALK_REVIEW_DECISION_UNRESOLVED: _ClassVar[HomewalkReviewDecision]

class HomewalkImportPhase(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_IMPORT_PHASE_UNSPECIFIED: _ClassVar[HomewalkImportPhase]
    HOMEWALK_IMPORT_PHASE_STARTED: _ClassVar[HomewalkImportPhase]
    HOMEWALK_IMPORT_PHASE_EVIDENCE_PENDING: _ClassVar[HomewalkImportPhase]
    HOMEWALK_IMPORT_PHASE_REVIEW_PENDING: _ClassVar[HomewalkImportPhase]
    HOMEWALK_IMPORT_PHASE_READY_TO_PROJECT: _ClassVar[HomewalkImportPhase]
    HOMEWALK_IMPORT_PHASE_COMPLETE: _ClassVar[HomewalkImportPhase]
    HOMEWALK_IMPORT_PHASE_QUARANTINED: _ClassVar[HomewalkImportPhase]
    HOMEWALK_IMPORT_PHASE_FAILED: _ClassVar[HomewalkImportPhase]

class HomewalkFailureReason(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_FAILURE_REASON_UNSPECIFIED: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_REVOKED_CONSENT: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_SCOPE_MISMATCH: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_DIGEST_CONFLICT: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_MISSING_EVIDENCE: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_AMBIGUOUS_IDENTITY: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_UNQUALIFIED_GEOMETRY: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_STALE_PRECONDITION: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_INCOMPATIBLE_ROBOT: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_EXPIRED_DECISION: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_OUTCOME_UNKNOWN: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_MODEL_UNAVAILABLE: _ClassVar[HomewalkFailureReason]
    HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE: _ClassVar[HomewalkFailureReason]
HOMEWALK_REVIEW_DECISION_UNSPECIFIED: HomewalkReviewDecision
HOMEWALK_REVIEW_DECISION_CONFIRM_NEW: HomewalkReviewDecision
HOMEWALK_REVIEW_DECISION_CONFIRM_SAME: HomewalkReviewDecision
HOMEWALK_REVIEW_DECISION_REJECT: HomewalkReviewDecision
HOMEWALK_REVIEW_DECISION_UNRESOLVED: HomewalkReviewDecision
HOMEWALK_IMPORT_PHASE_UNSPECIFIED: HomewalkImportPhase
HOMEWALK_IMPORT_PHASE_STARTED: HomewalkImportPhase
HOMEWALK_IMPORT_PHASE_EVIDENCE_PENDING: HomewalkImportPhase
HOMEWALK_IMPORT_PHASE_REVIEW_PENDING: HomewalkImportPhase
HOMEWALK_IMPORT_PHASE_READY_TO_PROJECT: HomewalkImportPhase
HOMEWALK_IMPORT_PHASE_COMPLETE: HomewalkImportPhase
HOMEWALK_IMPORT_PHASE_QUARANTINED: HomewalkImportPhase
HOMEWALK_IMPORT_PHASE_FAILED: HomewalkImportPhase
HOMEWALK_FAILURE_REASON_UNSPECIFIED: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_REVOKED_CONSENT: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_SCOPE_MISMATCH: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_DIGEST_CONFLICT: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_MISSING_EVIDENCE: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_AMBIGUOUS_IDENTITY: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_UNQUALIFIED_GEOMETRY: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_STALE_PRECONDITION: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_INCOMPATIBLE_ROBOT: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_EXPIRED_DECISION: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_OUTCOME_UNKNOWN: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_MODEL_UNAVAILABLE: HomewalkFailureReason
HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE: HomewalkFailureReason

class HomewalkSourceSelection(_message.Message):
    __slots__ = ("event_id", "evidence_ref_ordinal")
    EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REF_ORDINAL_FIELD_NUMBER: _ClassVar[int]
    event_id: bytes
    evidence_ref_ordinal: int
    def __init__(self, event_id: _Optional[bytes] = ..., evidence_ref_ordinal: _Optional[int] = ...) -> None: ...

class HomewalkImportRequest(_message.Message):
    __slots__ = ("contract_version", "source_session_id", "source_package_sha256", "source_manifest_sha256", "source_event_ids", "source_evidence", "reviewed_candidate_batch_sha256", "review_receipt_event_ids", "external_identity_mapping_version", "imported_revision")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    SOURCE_SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PACKAGE_SHA256_FIELD_NUMBER: _ClassVar[int]
    SOURCE_MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    REVIEWED_CANDIDATE_BATCH_SHA256_FIELD_NUMBER: _ClassVar[int]
    REVIEW_RECEIPT_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_IDENTITY_MAPPING_VERSION_FIELD_NUMBER: _ClassVar[int]
    IMPORTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    source_session_id: str
    source_package_sha256: bytes
    source_manifest_sha256: bytes
    source_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    source_evidence: _containers.RepeatedCompositeFieldContainer[HomewalkSourceSelection]
    reviewed_candidate_batch_sha256: bytes
    review_receipt_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    external_identity_mapping_version: str
    imported_revision: int
    def __init__(self, contract_version: _Optional[str] = ..., source_session_id: _Optional[str] = ..., source_package_sha256: _Optional[bytes] = ..., source_manifest_sha256: _Optional[bytes] = ..., source_event_ids: _Optional[_Iterable[bytes]] = ..., source_evidence: _Optional[_Iterable[_Union[HomewalkSourceSelection, _Mapping]]] = ..., reviewed_candidate_batch_sha256: _Optional[bytes] = ..., review_receipt_event_ids: _Optional[_Iterable[bytes]] = ..., external_identity_mapping_version: _Optional[str] = ..., imported_revision: _Optional[int] = ...) -> None: ...

class HomewalkReviewReceipt(_message.Message):
    __slots__ = ("contract_version", "source_session_id", "source_package_sha256", "reviewed_candidate_batch_sha256", "candidate_sha256", "external_candidate_id", "imported_revision", "source_evidence", "decision", "target_entity_id", "alternative_entity_ids", "supersedes_review_event_id")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    SOURCE_SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PACKAGE_SHA256_FIELD_NUMBER: _ClassVar[int]
    REVIEWED_CANDIDATE_BATCH_SHA256_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    IMPORTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    DECISION_FIELD_NUMBER: _ClassVar[int]
    TARGET_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    ALTERNATIVE_ENTITY_IDS_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDES_REVIEW_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    source_session_id: str
    source_package_sha256: bytes
    reviewed_candidate_batch_sha256: bytes
    candidate_sha256: bytes
    external_candidate_id: str
    imported_revision: int
    source_evidence: _containers.RepeatedCompositeFieldContainer[HomewalkSourceSelection]
    decision: HomewalkReviewDecision
    target_entity_id: bytes
    alternative_entity_ids: _containers.RepeatedScalarFieldContainer[bytes]
    supersedes_review_event_id: bytes
    def __init__(self, contract_version: _Optional[str] = ..., source_session_id: _Optional[str] = ..., source_package_sha256: _Optional[bytes] = ..., reviewed_candidate_batch_sha256: _Optional[bytes] = ..., candidate_sha256: _Optional[bytes] = ..., external_candidate_id: _Optional[str] = ..., imported_revision: _Optional[int] = ..., source_evidence: _Optional[_Iterable[_Union[HomewalkSourceSelection, _Mapping]]] = ..., decision: _Optional[_Union[HomewalkReviewDecision, str]] = ..., target_entity_id: _Optional[bytes] = ..., alternative_entity_ids: _Optional[_Iterable[bytes]] = ..., supersedes_review_event_id: _Optional[bytes] = ...) -> None: ...

class HomewalkEntityMapping(_message.Message):
    __slots__ = ("mapping_version", "producer_namespace", "external_candidate_id", "observed_entity_id", "identity_hypothesis_id", "resolution", "alternative_entity_ids", "source_event_ids", "review_event_ids", "mapping_receipt_event_id", "supersedes_mapping_receipt_event_id")
    MAPPING_VERSION_FIELD_NUMBER: _ClassVar[int]
    PRODUCER_NAMESPACE_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_HYPOTHESIS_ID_FIELD_NUMBER: _ClassVar[int]
    RESOLUTION_FIELD_NUMBER: _ClassVar[int]
    ALTERNATIVE_ENTITY_IDS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    REVIEW_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    MAPPING_RECEIPT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDES_MAPPING_RECEIPT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    mapping_version: str
    producer_namespace: str
    external_candidate_id: str
    observed_entity_id: bytes
    identity_hypothesis_id: bytes
    resolution: HomewalkReviewDecision
    alternative_entity_ids: _containers.RepeatedScalarFieldContainer[bytes]
    source_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    review_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    mapping_receipt_event_id: bytes
    supersedes_mapping_receipt_event_id: bytes
    def __init__(self, mapping_version: _Optional[str] = ..., producer_namespace: _Optional[str] = ..., external_candidate_id: _Optional[str] = ..., observed_entity_id: _Optional[bytes] = ..., identity_hypothesis_id: _Optional[bytes] = ..., resolution: _Optional[_Union[HomewalkReviewDecision, str]] = ..., alternative_entity_ids: _Optional[_Iterable[bytes]] = ..., source_event_ids: _Optional[_Iterable[bytes]] = ..., review_event_ids: _Optional[_Iterable[bytes]] = ..., mapping_receipt_event_id: _Optional[bytes] = ..., supersedes_mapping_receipt_event_id: _Optional[bytes] = ...) -> None: ...

class HomewalkImportReceipt(_message.Message):
    __slots__ = ("contract_version", "import_id", "phase", "accepted_event_ids", "verified_evidence_ids", "entity_mappings", "claim_ids", "projection_receipt_ids", "failure", "source_package_sha256", "request_sha256", "receipt_sha256", "scope", "receipt_revision")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    IMPORT_ID_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    ACCEPTED_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    VERIFIED_EVIDENCE_IDS_FIELD_NUMBER: _ClassVar[int]
    ENTITY_MAPPINGS_FIELD_NUMBER: _ClassVar[int]
    CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_RECEIPT_IDS_FIELD_NUMBER: _ClassVar[int]
    FAILURE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PACKAGE_SHA256_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    RECEIPT_SHA256_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    RECEIPT_REVISION_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    import_id: bytes
    phase: HomewalkImportPhase
    accepted_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    verified_evidence_ids: _containers.RepeatedScalarFieldContainer[bytes]
    entity_mappings: _containers.RepeatedCompositeFieldContainer[HomewalkEntityMapping]
    claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    projection_receipt_ids: _containers.RepeatedScalarFieldContainer[bytes]
    failure: HomewalkFailure
    source_package_sha256: bytes
    request_sha256: bytes
    receipt_sha256: bytes
    scope: _common_pb2.Scope
    receipt_revision: int
    def __init__(self, contract_version: _Optional[str] = ..., import_id: _Optional[bytes] = ..., phase: _Optional[_Union[HomewalkImportPhase, str]] = ..., accepted_event_ids: _Optional[_Iterable[bytes]] = ..., verified_evidence_ids: _Optional[_Iterable[bytes]] = ..., entity_mappings: _Optional[_Iterable[_Union[HomewalkEntityMapping, _Mapping]]] = ..., claim_ids: _Optional[_Iterable[bytes]] = ..., projection_receipt_ids: _Optional[_Iterable[bytes]] = ..., failure: _Optional[_Union[HomewalkFailure, _Mapping]] = ..., source_package_sha256: _Optional[bytes] = ..., request_sha256: _Optional[bytes] = ..., receipt_sha256: _Optional[bytes] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., receipt_revision: _Optional[int] = ...) -> None: ...

class HomewalkFailure(_message.Message):
    __slots__ = ("code", "reason", "retryable")
    CODE_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    RETRYABLE_FIELD_NUMBER: _ClassVar[int]
    code: _common_pb2.EngramErrorCode
    reason: HomewalkFailureReason
    retryable: bool
    def __init__(self, code: _Optional[_Union[_common_pb2.EngramErrorCode, str]] = ..., reason: _Optional[_Union[HomewalkFailureReason, str]] = ..., retryable: _Optional[bool] = ...) -> None: ...
