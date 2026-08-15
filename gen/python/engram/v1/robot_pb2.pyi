from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class RobotObservation(_message.Message):
    __slots__ = ("observation_type", "encoding", "value", "value_sha256", "metadata")
    OBSERVATION_TYPE_FIELD_NUMBER: _ClassVar[int]
    ENCODING_FIELD_NUMBER: _ClassVar[int]
    VALUE_FIELD_NUMBER: _ClassVar[int]
    VALUE_SHA256_FIELD_NUMBER: _ClassVar[int]
    METADATA_FIELD_NUMBER: _ClassVar[int]
    observation_type: str
    encoding: str
    value: bytes
    value_sha256: bytes
    metadata: _struct_pb2.Struct
    def __init__(self, observation_type: _Optional[str] = ..., encoding: _Optional[str] = ..., value: _Optional[bytes] = ..., value_sha256: _Optional[bytes] = ..., metadata: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...
