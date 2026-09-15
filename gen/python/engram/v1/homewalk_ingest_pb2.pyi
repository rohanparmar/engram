from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import homewalk_demo_pb2 as _homewalk_demo_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkCalibrationStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_CALIBRATION_STATUS_UNSPECIFIED: _ClassVar[HomewalkCalibrationStatus]
    HOMEWALK_CALIBRATION_STATUS_UNQUALIFIED: _ClassVar[HomewalkCalibrationStatus]
    HOMEWALK_CALIBRATION_STATUS_CALIBRATED: _ClassVar[HomewalkCalibrationStatus]

class HomewalkNativeDocumentRole(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_NATIVE_DOCUMENT_ROLE_UNSPECIFIED: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_ARCHIVE: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_SESSION_MANIFEST: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_PACKAGE_INDEX: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_SEAL_RECEIPT: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_PACKAGE_VERIFICATION_RECEIPT: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_HASH_TREE: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_TREE_VERIFICATION_RECEIPT: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_MANIFEST_VALIDATION_RECEIPT: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_CONSENT_RECEIPT: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_EXPORT_RECEIPT: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_PERSONAL_DEVICE_POLICY: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_PERSONAL_DEVICE_EXPORT: _ClassVar[HomewalkNativeDocumentRole]
    HOMEWALK_NATIVE_DOCUMENT_ROLE_PERSONAL_DEVICE_PRIVACY_EXPORT: _ClassVar[HomewalkNativeDocumentRole]

class HomewalkNativeAuthentication(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_NATIVE_AUTHENTICATION_UNSPECIFIED: _ClassVar[HomewalkNativeAuthentication]
    HOMEWALK_NATIVE_AUTHENTICATION_NOT_CONFIGURED: _ClassVar[HomewalkNativeAuthentication]
    HOMEWALK_NATIVE_AUTHENTICATION_VERIFIED: _ClassVar[HomewalkNativeAuthentication]

class HomewalkNativeVerificationAspect(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_NATIVE_VERIFICATION_ASPECT_UNSPECIFIED: _ClassVar[HomewalkNativeVerificationAspect]
    HOMEWALK_NATIVE_VERIFICATION_ASPECT_MANIFEST: _ClassVar[HomewalkNativeVerificationAspect]
    HOMEWALK_NATIVE_VERIFICATION_ASPECT_INDEX: _ClassVar[HomewalkNativeVerificationAspect]
    HOMEWALK_NATIVE_VERIFICATION_ASPECT_ARCHIVE_MEMBERS: _ClassVar[HomewalkNativeVerificationAspect]
    HOMEWALK_NATIVE_VERIFICATION_ASPECT_FULL_HASH_TREE: _ClassVar[HomewalkNativeVerificationAspect]
HOMEWALK_CALIBRATION_STATUS_UNSPECIFIED: HomewalkCalibrationStatus
HOMEWALK_CALIBRATION_STATUS_UNQUALIFIED: HomewalkCalibrationStatus
HOMEWALK_CALIBRATION_STATUS_CALIBRATED: HomewalkCalibrationStatus
HOMEWALK_NATIVE_DOCUMENT_ROLE_UNSPECIFIED: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_ARCHIVE: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_SESSION_MANIFEST: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_PACKAGE_INDEX: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_SEAL_RECEIPT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_PACKAGE_VERIFICATION_RECEIPT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_HASH_TREE: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_TREE_VERIFICATION_RECEIPT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_MANIFEST_VALIDATION_RECEIPT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_CONSENT_RECEIPT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_EXPORT_RECEIPT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_PERSONAL_DEVICE_POLICY: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_PERSONAL_DEVICE_EXPORT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_DOCUMENT_ROLE_PERSONAL_DEVICE_PRIVACY_EXPORT: HomewalkNativeDocumentRole
HOMEWALK_NATIVE_AUTHENTICATION_UNSPECIFIED: HomewalkNativeAuthentication
HOMEWALK_NATIVE_AUTHENTICATION_NOT_CONFIGURED: HomewalkNativeAuthentication
HOMEWALK_NATIVE_AUTHENTICATION_VERIFIED: HomewalkNativeAuthentication
HOMEWALK_NATIVE_VERIFICATION_ASPECT_UNSPECIFIED: HomewalkNativeVerificationAspect
HOMEWALK_NATIVE_VERIFICATION_ASPECT_MANIFEST: HomewalkNativeVerificationAspect
HOMEWALK_NATIVE_VERIFICATION_ASPECT_INDEX: HomewalkNativeVerificationAspect
HOMEWALK_NATIVE_VERIFICATION_ASPECT_ARCHIVE_MEMBERS: HomewalkNativeVerificationAspect
HOMEWALK_NATIVE_VERIFICATION_ASPECT_FULL_HASH_TREE: HomewalkNativeVerificationAspect

class HomewalkIdentityProbability(_message.Message):
    __slots__ = ("known_entity_id", "new_entity", "probability_ppm")
    KNOWN_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    NEW_ENTITY_FIELD_NUMBER: _ClassVar[int]
    PROBABILITY_PPM_FIELD_NUMBER: _ClassVar[int]
    known_entity_id: bytes
    new_entity: bool
    probability_ppm: int
    def __init__(self, known_entity_id: _Optional[bytes] = ..., new_entity: _Optional[bool] = ..., probability_ppm: _Optional[int] = ...) -> None: ...

class HomewalkCandidateAssessment(_message.Message):
    __slots__ = ("contract_version", "candidate_batch_event_id", "candidate_batch_sha256", "candidate_sha256", "external_candidate_id", "model_binding_event_id", "canonical_model_id", "proposer_version", "initial_confidence_ppm", "calibration_status", "calibration_domain", "calibration_profile", "calibration_evaluation_receipt", "identity_distribution", "probability_tolerance_ppm")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_BATCH_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_BATCH_SHA256_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    MODEL_BINDING_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_MODEL_ID_FIELD_NUMBER: _ClassVar[int]
    PROPOSER_VERSION_FIELD_NUMBER: _ClassVar[int]
    INITIAL_CONFIDENCE_PPM_FIELD_NUMBER: _ClassVar[int]
    CALIBRATION_STATUS_FIELD_NUMBER: _ClassVar[int]
    CALIBRATION_DOMAIN_FIELD_NUMBER: _ClassVar[int]
    CALIBRATION_PROFILE_FIELD_NUMBER: _ClassVar[int]
    CALIBRATION_EVALUATION_RECEIPT_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_DISTRIBUTION_FIELD_NUMBER: _ClassVar[int]
    PROBABILITY_TOLERANCE_PPM_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    candidate_batch_event_id: bytes
    candidate_batch_sha256: bytes
    candidate_sha256: bytes
    external_candidate_id: str
    model_binding_event_id: bytes
    canonical_model_id: bytes
    proposer_version: str
    initial_confidence_ppm: int
    calibration_status: HomewalkCalibrationStatus
    calibration_domain: str
    calibration_profile: _common_pb2.ArtifactVersion
    calibration_evaluation_receipt: _homewalk_demo_pb2.HomewalkSourceSelection
    identity_distribution: _containers.RepeatedCompositeFieldContainer[HomewalkIdentityProbability]
    probability_tolerance_ppm: int
    def __init__(self, contract_version: _Optional[str] = ..., candidate_batch_event_id: _Optional[bytes] = ..., candidate_batch_sha256: _Optional[bytes] = ..., candidate_sha256: _Optional[bytes] = ..., external_candidate_id: _Optional[str] = ..., model_binding_event_id: _Optional[bytes] = ..., canonical_model_id: _Optional[bytes] = ..., proposer_version: _Optional[str] = ..., initial_confidence_ppm: _Optional[int] = ..., calibration_status: _Optional[_Union[HomewalkCalibrationStatus, str]] = ..., calibration_domain: _Optional[str] = ..., calibration_profile: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., calibration_evaluation_receipt: _Optional[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]] = ..., identity_distribution: _Optional[_Iterable[_Union[HomewalkIdentityProbability, _Mapping]]] = ..., probability_tolerance_ppm: _Optional[int] = ...) -> None: ...

class HomewalkNativeDocument(_message.Message):
    __slots__ = ("role", "source", "exact_sha256", "byte_count")
    ROLE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    EXACT_SHA256_FIELD_NUMBER: _ClassVar[int]
    BYTE_COUNT_FIELD_NUMBER: _ClassVar[int]
    role: HomewalkNativeDocumentRole
    source: _homewalk_demo_pb2.HomewalkSourceSelection
    exact_sha256: bytes
    byte_count: int
    def __init__(self, role: _Optional[_Union[HomewalkNativeDocumentRole, str]] = ..., source: _Optional[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]] = ..., exact_sha256: _Optional[bytes] = ..., byte_count: _Optional[int] = ...) -> None: ...

class HomewalkNativeMemberBinding(_message.Message):
    __slots__ = ("source", "manifest_artifact_id", "exact_sha256", "byte_count")
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_ARTIFACT_ID_FIELD_NUMBER: _ClassVar[int]
    EXACT_SHA256_FIELD_NUMBER: _ClassVar[int]
    BYTE_COUNT_FIELD_NUMBER: _ClassVar[int]
    source: _homewalk_demo_pb2.HomewalkSourceSelection
    manifest_artifact_id: str
    exact_sha256: bytes
    byte_count: int
    def __init__(self, source: _Optional[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]] = ..., manifest_artifact_id: _Optional[str] = ..., exact_sha256: _Optional[bytes] = ..., byte_count: _Optional[int] = ...) -> None: ...

class HomewalkSourceVerification(_message.Message):
    __slots__ = ("contract_version", "native_profile", "verifier_artifact", "source_session_id", "imported_revision", "archive_sha256", "archive_byte_count", "documents", "manifest_self_sha256", "index_self_sha256", "logical_root_sha256", "content_merkle_root_sha256", "final_merkle_root_sha256", "tree_sha256", "seal_receipt_sha256", "verification_receipt_sha256", "authentication", "members", "verified_aspects", "export_policy")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    NATIVE_PROFILE_FIELD_NUMBER: _ClassVar[int]
    VERIFIER_ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    SOURCE_SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    IMPORTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    ARCHIVE_SHA256_FIELD_NUMBER: _ClassVar[int]
    ARCHIVE_BYTE_COUNT_FIELD_NUMBER: _ClassVar[int]
    DOCUMENTS_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_SELF_SHA256_FIELD_NUMBER: _ClassVar[int]
    INDEX_SELF_SHA256_FIELD_NUMBER: _ClassVar[int]
    LOGICAL_ROOT_SHA256_FIELD_NUMBER: _ClassVar[int]
    CONTENT_MERKLE_ROOT_SHA256_FIELD_NUMBER: _ClassVar[int]
    FINAL_MERKLE_ROOT_SHA256_FIELD_NUMBER: _ClassVar[int]
    TREE_SHA256_FIELD_NUMBER: _ClassVar[int]
    SEAL_RECEIPT_SHA256_FIELD_NUMBER: _ClassVar[int]
    VERIFICATION_RECEIPT_SHA256_FIELD_NUMBER: _ClassVar[int]
    AUTHENTICATION_FIELD_NUMBER: _ClassVar[int]
    MEMBERS_FIELD_NUMBER: _ClassVar[int]
    VERIFIED_ASPECTS_FIELD_NUMBER: _ClassVar[int]
    EXPORT_POLICY_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    native_profile: str
    verifier_artifact: _common_pb2.ArtifactVersion
    source_session_id: str
    imported_revision: int
    archive_sha256: bytes
    archive_byte_count: int
    documents: _containers.RepeatedCompositeFieldContainer[HomewalkNativeDocument]
    manifest_self_sha256: bytes
    index_self_sha256: bytes
    logical_root_sha256: bytes
    content_merkle_root_sha256: bytes
    final_merkle_root_sha256: bytes
    tree_sha256: bytes
    seal_receipt_sha256: bytes
    verification_receipt_sha256: bytes
    authentication: HomewalkNativeAuthentication
    members: _containers.RepeatedCompositeFieldContainer[HomewalkNativeMemberBinding]
    verified_aspects: _containers.RepeatedScalarFieldContainer[HomewalkNativeVerificationAspect]
    export_policy: _common_pb2.ArtifactVersion
    def __init__(self, contract_version: _Optional[str] = ..., native_profile: _Optional[str] = ..., verifier_artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., source_session_id: _Optional[str] = ..., imported_revision: _Optional[int] = ..., archive_sha256: _Optional[bytes] = ..., archive_byte_count: _Optional[int] = ..., documents: _Optional[_Iterable[_Union[HomewalkNativeDocument, _Mapping]]] = ..., manifest_self_sha256: _Optional[bytes] = ..., index_self_sha256: _Optional[bytes] = ..., logical_root_sha256: _Optional[bytes] = ..., content_merkle_root_sha256: _Optional[bytes] = ..., final_merkle_root_sha256: _Optional[bytes] = ..., tree_sha256: _Optional[bytes] = ..., seal_receipt_sha256: _Optional[bytes] = ..., verification_receipt_sha256: _Optional[bytes] = ..., authentication: _Optional[_Union[HomewalkNativeAuthentication, str]] = ..., members: _Optional[_Iterable[_Union[HomewalkNativeMemberBinding, _Mapping]]] = ..., verified_aspects: _Optional[_Iterable[_Union[HomewalkNativeVerificationAspect, str]]] = ..., export_policy: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ...) -> None: ...

class HomewalkVerifiedImportRequest(_message.Message):
    __slots__ = ("contract_version", "import_request", "source_verification_event_id", "candidate_batch_event_id", "candidate_assessment_event_ids")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    IMPORT_REQUEST_FIELD_NUMBER: _ClassVar[int]
    SOURCE_VERIFICATION_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_BATCH_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_ASSESSMENT_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    import_request: _homewalk_demo_pb2.HomewalkImportRequest
    source_verification_event_id: bytes
    candidate_batch_event_id: bytes
    candidate_assessment_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    def __init__(self, contract_version: _Optional[str] = ..., import_request: _Optional[_Union[_homewalk_demo_pb2.HomewalkImportRequest, _Mapping]] = ..., source_verification_event_id: _Optional[bytes] = ..., candidate_batch_event_id: _Optional[bytes] = ..., candidate_assessment_event_ids: _Optional[_Iterable[bytes]] = ...) -> None: ...
