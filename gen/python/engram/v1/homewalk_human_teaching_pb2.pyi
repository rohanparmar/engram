from engram.v1 import homewalk_review_inputs_pb2 as _homewalk_review_inputs_pb2
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkHumanTeachingAssertion(_message.Message):
    __slots__ = ("contract_version", "teaching", "initial_confidence")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    TEACHING_FIELD_NUMBER: _ClassVar[int]
    INITIAL_CONFIDENCE_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    teaching: _homewalk_review_inputs_pb2.HomewalkPredicateTeaching
    initial_confidence: float
    def __init__(self, contract_version: _Optional[str] = ..., teaching: _Optional[_Union[_homewalk_review_inputs_pb2.HomewalkPredicateTeaching, _Mapping]] = ..., initial_confidence: _Optional[float] = ...) -> None: ...
