from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import homewalk_demo_pb2 as _homewalk_demo_pb2
from engram.v1 import memory_pb2 as _memory_pb2
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkImagePoint(_message.Message):
    __slots__ = ("x", "y")
    X_FIELD_NUMBER: _ClassVar[int]
    Y_FIELD_NUMBER: _ClassVar[int]
    x: float
    y: float
    def __init__(self, x: _Optional[float] = ..., y: _Optional[float] = ...) -> None: ...

class HomewalkNamedImageEntity(_message.Message):
    __slots__ = ("name", "alias_valid_time")
    NAME_FIELD_NUMBER: _ClassVar[int]
    ALIAS_VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    name: str
    alias_valid_time: _common_pb2.TimeInterval
    def __init__(self, name: _Optional[str] = ..., alias_valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ...) -> None: ...

class HomewalkImageEntityIntent(_message.Message):
    __slots__ = ("create_distinct", "select_existing_entity_id", "image_point")
    CREATE_DISTINCT_FIELD_NUMBER: _ClassVar[int]
    SELECT_EXISTING_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    IMAGE_POINT_FIELD_NUMBER: _ClassVar[int]
    create_distinct: HomewalkNamedImageEntity
    select_existing_entity_id: bytes
    image_point: HomewalkImagePoint
    def __init__(self, create_distinct: _Optional[_Union[HomewalkNamedImageEntity, _Mapping]] = ..., select_existing_entity_id: _Optional[bytes] = ..., image_point: _Optional[_Union[HomewalkImagePoint, _Mapping]] = ...) -> None: ...

class HomewalkTeachingImage(_message.Message):
    __slots__ = ("source", "message_wire_sha256", "header_wire_sha256", "pixel_payload_sha256", "width", "height")
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    MESSAGE_WIRE_SHA256_FIELD_NUMBER: _ClassVar[int]
    HEADER_WIRE_SHA256_FIELD_NUMBER: _ClassVar[int]
    PIXEL_PAYLOAD_SHA256_FIELD_NUMBER: _ClassVar[int]
    WIDTH_FIELD_NUMBER: _ClassVar[int]
    HEIGHT_FIELD_NUMBER: _ClassVar[int]
    source: _homewalk_demo_pb2.HomewalkSourceSelection
    message_wire_sha256: bytes
    header_wire_sha256: bytes
    pixel_payload_sha256: bytes
    width: int
    height: int
    def __init__(self, source: _Optional[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]] = ..., message_wire_sha256: _Optional[bytes] = ..., header_wire_sha256: _Optional[bytes] = ..., pixel_payload_sha256: _Optional[bytes] = ..., width: _Optional[int] = ..., height: _Optional[int] = ...) -> None: ...

class HomewalkHumanImageTeaching(_message.Message):
    __slots__ = ("contract_version", "scope", "source_import_id", "source_import_request_sha256", "image", "object", "place", "world_valid_time", "initial_confidence", "predicate")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_IMPORT_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_IMPORT_REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    IMAGE_FIELD_NUMBER: _ClassVar[int]
    OBJECT_FIELD_NUMBER: _ClassVar[int]
    PLACE_FIELD_NUMBER: _ClassVar[int]
    WORLD_VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    INITIAL_CONFIDENCE_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    scope: _common_pb2.Scope
    source_import_id: bytes
    source_import_request_sha256: bytes
    image: HomewalkTeachingImage
    object: HomewalkImageEntityIntent
    place: HomewalkImageEntityIntent
    world_valid_time: _common_pb2.TimeInterval
    initial_confidence: float
    predicate: str
    def __init__(self, contract_version: _Optional[str] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., source_import_id: _Optional[bytes] = ..., source_import_request_sha256: _Optional[bytes] = ..., image: _Optional[_Union[HomewalkTeachingImage, _Mapping]] = ..., object: _Optional[_Union[HomewalkImageEntityIntent, _Mapping]] = ..., place: _Optional[_Union[HomewalkImageEntityIntent, _Mapping]] = ..., world_valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., initial_confidence: _Optional[float] = ..., predicate: _Optional[str] = ...) -> None: ...

class HomewalkHumanImageCorrection(_message.Message):
    __slots__ = ("contract_version", "scope", "source_import_id", "source_import_request_sha256", "image_assertion_event_id", "target_claim_id", "correction", "world_valid_time", "initial_confidence", "reason")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_IMPORT_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_IMPORT_REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    IMAGE_ASSERTION_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    TARGET_CLAIM_ID_FIELD_NUMBER: _ClassVar[int]
    CORRECTION_FIELD_NUMBER: _ClassVar[int]
    WORLD_VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    INITIAL_CONFIDENCE_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    scope: _common_pb2.Scope
    source_import_id: bytes
    source_import_request_sha256: bytes
    image_assertion_event_id: bytes
    target_claim_id: bytes
    correction: _memory_pb2.CorrectionAssertion
    world_valid_time: _common_pb2.TimeInterval
    initial_confidence: float
    reason: str
    def __init__(self, contract_version: _Optional[str] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., source_import_id: _Optional[bytes] = ..., source_import_request_sha256: _Optional[bytes] = ..., image_assertion_event_id: _Optional[bytes] = ..., target_claim_id: _Optional[bytes] = ..., correction: _Optional[_Union[_memory_pb2.CorrectionAssertion, _Mapping]] = ..., world_valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., initial_confidence: _Optional[float] = ..., reason: _Optional[str] = ...) -> None: ...
