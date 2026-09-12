from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import homewalk_demo_pb2 as _homewalk_demo_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkSourceImportPhase(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_SOURCE_IMPORT_PHASE_UNSPECIFIED: _ClassVar[HomewalkSourceImportPhase]
    HOMEWALK_SOURCE_IMPORT_PHASE_STARTED: _ClassVar[HomewalkSourceImportPhase]
    HOMEWALK_SOURCE_IMPORT_PHASE_EVIDENCE_PENDING: _ClassVar[HomewalkSourceImportPhase]
    HOMEWALK_SOURCE_IMPORT_PHASE_SOURCE_VERIFIED: _ClassVar[HomewalkSourceImportPhase]
    HOMEWALK_SOURCE_IMPORT_PHASE_QUARANTINED: _ClassVar[HomewalkSourceImportPhase]
    HOMEWALK_SOURCE_IMPORT_PHASE_FAILED: _ClassVar[HomewalkSourceImportPhase]
HOMEWALK_SOURCE_IMPORT_PHASE_UNSPECIFIED: HomewalkSourceImportPhase
HOMEWALK_SOURCE_IMPORT_PHASE_STARTED: HomewalkSourceImportPhase
HOMEWALK_SOURCE_IMPORT_PHASE_EVIDENCE_PENDING: HomewalkSourceImportPhase
HOMEWALK_SOURCE_IMPORT_PHASE_SOURCE_VERIFIED: HomewalkSourceImportPhase
HOMEWALK_SOURCE_IMPORT_PHASE_QUARANTINED: HomewalkSourceImportPhase
HOMEWALK_SOURCE_IMPORT_PHASE_FAILED: HomewalkSourceImportPhase

class HomewalkSourceImportRequest(_message.Message):
    __slots__ = ("contract_version", "source_session_id", "source_package_sha256", "source_manifest_sha256", "source_event_ids", "source_evidence", "imported_revision", "source_verification_event_id")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    SOURCE_SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PACKAGE_SHA256_FIELD_NUMBER: _ClassVar[int]
    SOURCE_MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    IMPORTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    SOURCE_VERIFICATION_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    source_session_id: str
    source_package_sha256: bytes
    source_manifest_sha256: bytes
    source_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    source_evidence: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    imported_revision: int
    source_verification_event_id: bytes
    def __init__(self, contract_version: _Optional[str] = ..., source_session_id: _Optional[str] = ..., source_package_sha256: _Optional[bytes] = ..., source_manifest_sha256: _Optional[bytes] = ..., source_event_ids: _Optional[_Iterable[bytes]] = ..., source_evidence: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., imported_revision: _Optional[int] = ..., source_verification_event_id: _Optional[bytes] = ...) -> None: ...

class HomewalkSourceImportReceipt(_message.Message):
    __slots__ = ("contract_version", "import_id", "phase", "accepted_event_ids", "verified_evidence_ids", "failure", "source_package_sha256", "request_sha256", "receipt_sha256", "scope", "receipt_revision")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    IMPORT_ID_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    ACCEPTED_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    VERIFIED_EVIDENCE_IDS_FIELD_NUMBER: _ClassVar[int]
    FAILURE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PACKAGE_SHA256_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    RECEIPT_SHA256_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    RECEIPT_REVISION_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    import_id: bytes
    phase: HomewalkSourceImportPhase
    accepted_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    verified_evidence_ids: _containers.RepeatedScalarFieldContainer[bytes]
    failure: _homewalk_demo_pb2.HomewalkFailure
    source_package_sha256: bytes
    request_sha256: bytes
    receipt_sha256: bytes
    scope: _common_pb2.Scope
    receipt_revision: int
    def __init__(self, contract_version: _Optional[str] = ..., import_id: _Optional[bytes] = ..., phase: _Optional[_Union[HomewalkSourceImportPhase, str]] = ..., accepted_event_ids: _Optional[_Iterable[bytes]] = ..., verified_evidence_ids: _Optional[_Iterable[bytes]] = ..., failure: _Optional[_Union[_homewalk_demo_pb2.HomewalkFailure, _Mapping]] = ..., source_package_sha256: _Optional[bytes] = ..., request_sha256: _Optional[bytes] = ..., receipt_sha256: _Optional[bytes] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., receipt_revision: _Optional[int] = ...) -> None: ...
