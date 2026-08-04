import datetime

from engram.v1 import common_pb2 as _common_pb2
from google.protobuf import duration_pb2 as _duration_pb2
from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class SkillSlotKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    SKILL_SLOT_KIND_UNSPECIFIED: _ClassVar[SkillSlotKind]
    SKILL_SLOT_KIND_SENSOR: _ClassVar[SkillSlotKind]
    SKILL_SLOT_KIND_EFFECTOR: _ClassVar[SkillSlotKind]
    SKILL_SLOT_KIND_PERCEPTION: _ClassVar[SkillSlotKind]
    SKILL_SLOT_KIND_PLANNER: _ClassVar[SkillSlotKind]
    SKILL_SLOT_KIND_VERIFICATION: _ClassVar[SkillSlotKind]
    SKILL_SLOT_KIND_HUMAN_APPROVAL: _ClassVar[SkillSlotKind]
SKILL_SLOT_KIND_UNSPECIFIED: SkillSlotKind
SKILL_SLOT_KIND_SENSOR: SkillSlotKind
SKILL_SLOT_KIND_EFFECTOR: SkillSlotKind
SKILL_SLOT_KIND_PERCEPTION: SkillSlotKind
SKILL_SLOT_KIND_PLANNER: SkillSlotKind
SKILL_SLOT_KIND_VERIFICATION: SkillSlotKind
SKILL_SLOT_KIND_HUMAN_APPROVAL: SkillSlotKind

class ProcedureParameter(_message.Message):
    __slots__ = ("name", "type_url", "required", "default_value", "description")
    NAME_FIELD_NUMBER: _ClassVar[int]
    TYPE_URL_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_FIELD_NUMBER: _ClassVar[int]
    DEFAULT_VALUE_FIELD_NUMBER: _ClassVar[int]
    DESCRIPTION_FIELD_NUMBER: _ClassVar[int]
    name: str
    type_url: str
    required: bool
    default_value: _common_pb2.ScalarValue
    description: str
    def __init__(self, name: _Optional[str] = ..., type_url: _Optional[str] = ..., required: _Optional[bool] = ..., default_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., description: _Optional[str] = ...) -> None: ...

class Condition(_message.Message):
    __slots__ = ("expression_language", "expression", "supporting_belief_ids", "supporting_claim_ids")
    EXPRESSION_LANGUAGE_FIELD_NUMBER: _ClassVar[int]
    EXPRESSION_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_BELIEF_IDS_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    expression_language: str
    expression: str
    supporting_belief_ids: _containers.RepeatedScalarFieldContainer[bytes]
    supporting_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    def __init__(self, expression_language: _Optional[str] = ..., expression: _Optional[str] = ..., supporting_belief_ids: _Optional[_Iterable[bytes]] = ..., supporting_claim_ids: _Optional[_Iterable[bytes]] = ...) -> None: ...

class DesiredEffect(_message.Message):
    __slots__ = ("predicate", "expected_value", "verification_method")
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_VALUE_FIELD_NUMBER: _ClassVar[int]
    VERIFICATION_METHOD_FIELD_NUMBER: _ClassVar[int]
    predicate: str
    expected_value: _common_pb2.ScalarValue
    verification_method: str
    def __init__(self, predicate: _Optional[str] = ..., expected_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., verification_method: _Optional[str] = ...) -> None: ...

class SkillSlot(_message.Message):
    __slots__ = ("slot_name", "kind", "required_capabilities", "compatible_skill_names", "binding_constraints")
    SLOT_NAME_FIELD_NUMBER: _ClassVar[int]
    KIND_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_CAPABILITIES_FIELD_NUMBER: _ClassVar[int]
    COMPATIBLE_SKILL_NAMES_FIELD_NUMBER: _ClassVar[int]
    BINDING_CONSTRAINTS_FIELD_NUMBER: _ClassVar[int]
    slot_name: str
    kind: SkillSlotKind
    required_capabilities: _containers.RepeatedScalarFieldContainer[str]
    compatible_skill_names: _containers.RepeatedScalarFieldContainer[str]
    binding_constraints: _struct_pb2.Struct
    def __init__(self, slot_name: _Optional[str] = ..., kind: _Optional[_Union[SkillSlotKind, str]] = ..., required_capabilities: _Optional[_Iterable[str]] = ..., compatible_skill_names: _Optional[_Iterable[str]] = ..., binding_constraints: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class ProcedureCheckpoint(_message.Message):
    __slots__ = ("checkpoint_id", "description", "required_conditions", "expected_effects", "authorization_recheck_required")
    CHECKPOINT_ID_FIELD_NUMBER: _ClassVar[int]
    DESCRIPTION_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_CONDITIONS_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_EFFECTS_FIELD_NUMBER: _ClassVar[int]
    AUTHORIZATION_RECHECK_REQUIRED_FIELD_NUMBER: _ClassVar[int]
    checkpoint_id: str
    description: str
    required_conditions: _containers.RepeatedCompositeFieldContainer[Condition]
    expected_effects: _containers.RepeatedCompositeFieldContainer[DesiredEffect]
    authorization_recheck_required: bool
    def __init__(self, checkpoint_id: _Optional[str] = ..., description: _Optional[str] = ..., required_conditions: _Optional[_Iterable[_Union[Condition, _Mapping]]] = ..., expected_effects: _Optional[_Iterable[_Union[DesiredEffect, _Mapping]]] = ..., authorization_recheck_required: _Optional[bool] = ...) -> None: ...

class FailureRecovery(_message.Message):
    __slots__ = ("failure_codes", "recovery_procedure_ref", "human_escalation_required", "safe_stop_required")
    FAILURE_CODES_FIELD_NUMBER: _ClassVar[int]
    RECOVERY_PROCEDURE_REF_FIELD_NUMBER: _ClassVar[int]
    HUMAN_ESCALATION_REQUIRED_FIELD_NUMBER: _ClassVar[int]
    SAFE_STOP_REQUIRED_FIELD_NUMBER: _ClassVar[int]
    failure_codes: _containers.RepeatedScalarFieldContainer[str]
    recovery_procedure_ref: str
    human_escalation_required: bool
    safe_stop_required: bool
    def __init__(self, failure_codes: _Optional[_Iterable[str]] = ..., recovery_procedure_ref: _Optional[str] = ..., human_escalation_required: _Optional[bool] = ..., safe_stop_required: _Optional[bool] = ...) -> None: ...

class EmbodimentRequirement(_message.Message):
    __slots__ = ("capability", "minimum", "maximum", "unit")
    CAPABILITY_FIELD_NUMBER: _ClassVar[int]
    MINIMUM_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_FIELD_NUMBER: _ClassVar[int]
    UNIT_FIELD_NUMBER: _ClassVar[int]
    capability: str
    minimum: _common_pb2.ScalarValue
    maximum: _common_pb2.ScalarValue
    unit: str
    def __init__(self, capability: _Optional[str] = ..., minimum: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., maximum: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., unit: _Optional[str] = ...) -> None: ...

class ProcedureVersion(_message.Message):
    __slots__ = ("procedure_id", "version", "goal", "parameters", "preconditions", "desired_effects", "constraints", "skill_slots", "checkpoints", "failure_recovery", "embodiment_requirements", "demonstration_refs", "source_outcome_ids", "success_statistics", "validity_conditions", "supersedes_procedure_version_id", "content_hash")
    PROCEDURE_ID_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    GOAL_FIELD_NUMBER: _ClassVar[int]
    PARAMETERS_FIELD_NUMBER: _ClassVar[int]
    PRECONDITIONS_FIELD_NUMBER: _ClassVar[int]
    DESIRED_EFFECTS_FIELD_NUMBER: _ClassVar[int]
    CONSTRAINTS_FIELD_NUMBER: _ClassVar[int]
    SKILL_SLOTS_FIELD_NUMBER: _ClassVar[int]
    CHECKPOINTS_FIELD_NUMBER: _ClassVar[int]
    FAILURE_RECOVERY_FIELD_NUMBER: _ClassVar[int]
    EMBODIMENT_REQUIREMENTS_FIELD_NUMBER: _ClassVar[int]
    DEMONSTRATION_REFS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_OUTCOME_IDS_FIELD_NUMBER: _ClassVar[int]
    SUCCESS_STATISTICS_FIELD_NUMBER: _ClassVar[int]
    VALIDITY_CONDITIONS_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDES_PROCEDURE_VERSION_ID_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    procedure_id: bytes
    version: str
    goal: str
    parameters: _containers.RepeatedCompositeFieldContainer[ProcedureParameter]
    preconditions: _containers.RepeatedCompositeFieldContainer[Condition]
    desired_effects: _containers.RepeatedCompositeFieldContainer[DesiredEffect]
    constraints: _containers.RepeatedCompositeFieldContainer[Condition]
    skill_slots: _containers.RepeatedCompositeFieldContainer[SkillSlot]
    checkpoints: _containers.RepeatedCompositeFieldContainer[ProcedureCheckpoint]
    failure_recovery: _containers.RepeatedCompositeFieldContainer[FailureRecovery]
    embodiment_requirements: _containers.RepeatedCompositeFieldContainer[EmbodimentRequirement]
    demonstration_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    source_outcome_ids: _containers.RepeatedScalarFieldContainer[bytes]
    success_statistics: _struct_pb2.Struct
    validity_conditions: _containers.RepeatedCompositeFieldContainer[Condition]
    supersedes_procedure_version_id: bytes
    content_hash: bytes
    def __init__(self, procedure_id: _Optional[bytes] = ..., version: _Optional[str] = ..., goal: _Optional[str] = ..., parameters: _Optional[_Iterable[_Union[ProcedureParameter, _Mapping]]] = ..., preconditions: _Optional[_Iterable[_Union[Condition, _Mapping]]] = ..., desired_effects: _Optional[_Iterable[_Union[DesiredEffect, _Mapping]]] = ..., constraints: _Optional[_Iterable[_Union[Condition, _Mapping]]] = ..., skill_slots: _Optional[_Iterable[_Union[SkillSlot, _Mapping]]] = ..., checkpoints: _Optional[_Iterable[_Union[ProcedureCheckpoint, _Mapping]]] = ..., failure_recovery: _Optional[_Iterable[_Union[FailureRecovery, _Mapping]]] = ..., embodiment_requirements: _Optional[_Iterable[_Union[EmbodimentRequirement, _Mapping]]] = ..., demonstration_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., source_outcome_ids: _Optional[_Iterable[bytes]] = ..., success_statistics: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., validity_conditions: _Optional[_Iterable[_Union[Condition, _Mapping]]] = ..., supersedes_procedure_version_id: _Optional[bytes] = ..., content_hash: _Optional[bytes] = ...) -> None: ...

class SkillInvocation(_message.Message):
    __slots__ = ("skill_invocation_id", "procedure_id", "procedure_version", "skill_name", "parameters", "timeout")
    SKILL_INVOCATION_ID_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_ID_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_VERSION_FIELD_NUMBER: _ClassVar[int]
    SKILL_NAME_FIELD_NUMBER: _ClassVar[int]
    PARAMETERS_FIELD_NUMBER: _ClassVar[int]
    TIMEOUT_FIELD_NUMBER: _ClassVar[int]
    skill_invocation_id: bytes
    procedure_id: bytes
    procedure_version: str
    skill_name: str
    parameters: _struct_pb2.Struct
    timeout: _duration_pb2.Duration
    def __init__(self, skill_invocation_id: _Optional[bytes] = ..., procedure_id: _Optional[bytes] = ..., procedure_version: _Optional[str] = ..., skill_name: _Optional[str] = ..., parameters: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., timeout: _Optional[_Union[datetime.timedelta, _duration_pb2.Duration, _Mapping]] = ...) -> None: ...
