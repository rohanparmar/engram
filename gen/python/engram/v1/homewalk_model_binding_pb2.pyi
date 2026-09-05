from engram.v1 import services_pb2 as _services_pb2
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkModelBinding(_message.Message):
    __slots__ = ("contract_version", "manifest", "proposing_actor_id")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_FIELD_NUMBER: _ClassVar[int]
    PROPOSING_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    manifest: _services_pb2.ModelManifest
    proposing_actor_id: bytes
    def __init__(self, contract_version: _Optional[str] = ..., manifest: _Optional[_Union[_services_pb2.ModelManifest, _Mapping]] = ..., proposing_actor_id: _Optional[bytes] = ...) -> None: ...
