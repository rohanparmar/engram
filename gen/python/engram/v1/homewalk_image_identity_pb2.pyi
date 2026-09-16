from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import entity_pb2 as _entity_pb2
from engram.v1 import homewalk_image_teaching_pb2 as _homewalk_image_teaching_pb2
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkHumanImageIdentity(_message.Message):
    __slots__ = ("contract_version", "scope", "source_import_id", "source_import_request_sha256", "image", "entity_type", "identity")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_IMPORT_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_IMPORT_REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    IMAGE_FIELD_NUMBER: _ClassVar[int]
    ENTITY_TYPE_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    scope: _common_pb2.Scope
    source_import_id: bytes
    source_import_request_sha256: bytes
    image: _homewalk_image_teaching_pb2.HomewalkTeachingImage
    entity_type: _entity_pb2.EntityType
    identity: _homewalk_image_teaching_pb2.HomewalkImageEntityIntent
    def __init__(self, contract_version: _Optional[str] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., source_import_id: _Optional[bytes] = ..., source_import_request_sha256: _Optional[bytes] = ..., image: _Optional[_Union[_homewalk_image_teaching_pb2.HomewalkTeachingImage, _Mapping]] = ..., entity_type: _Optional[_Union[_entity_pb2.EntityType, str]] = ..., identity: _Optional[_Union[_homewalk_image_teaching_pb2.HomewalkImageEntityIntent, _Mapping]] = ...) -> None: ...
