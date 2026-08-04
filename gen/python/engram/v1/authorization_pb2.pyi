import datetime

from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import skill_ir_pb2 as _skill_ir_pb2
from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class EvaluationResult(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EVALUATION_RESULT_UNSPECIFIED: _ClassVar[EvaluationResult]
    EVALUATION_RESULT_ALLOW: _ClassVar[EvaluationResult]
    EVALUATION_RESULT_REQUIRE_INSPECTION: _ClassVar[EvaluationResult]
    EVALUATION_RESULT_REQUIRE_HUMAN: _ClassVar[EvaluationResult]
    EVALUATION_RESULT_ABSTAIN: _ClassVar[EvaluationResult]
    EVALUATION_RESULT_DENY: _ClassVar[EvaluationResult]
    EVALUATION_RESULT_ERROR: _ClassVar[EvaluationResult]

class RiskGroup(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    RISK_GROUP_UNSPECIFIED: _ClassVar[RiskGroup]
    RISK_GROUP_LOW: _ClassVar[RiskGroup]
    RISK_GROUP_MODERATE: _ClassVar[RiskGroup]
    RISK_GROUP_HIGH: _ClassVar[RiskGroup]
    RISK_GROUP_CRITICAL: _ClassVar[RiskGroup]

class ActionOutcomeStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ACTION_OUTCOME_STATUS_UNSPECIFIED: _ClassVar[ActionOutcomeStatus]
    ACTION_OUTCOME_STATUS_STARTED: _ClassVar[ActionOutcomeStatus]
    ACTION_OUTCOME_STATUS_SUCCEEDED: _ClassVar[ActionOutcomeStatus]
    ACTION_OUTCOME_STATUS_FAILED: _ClassVar[ActionOutcomeStatus]
    ACTION_OUTCOME_STATUS_CANCELLED: _ClassVar[ActionOutcomeStatus]
    ACTION_OUTCOME_STATUS_OUTCOME_UNKNOWN: _ClassVar[ActionOutcomeStatus]
EVALUATION_RESULT_UNSPECIFIED: EvaluationResult
EVALUATION_RESULT_ALLOW: EvaluationResult
EVALUATION_RESULT_REQUIRE_INSPECTION: EvaluationResult
EVALUATION_RESULT_REQUIRE_HUMAN: EvaluationResult
EVALUATION_RESULT_ABSTAIN: EvaluationResult
EVALUATION_RESULT_DENY: EvaluationResult
EVALUATION_RESULT_ERROR: EvaluationResult
RISK_GROUP_UNSPECIFIED: RiskGroup
RISK_GROUP_LOW: RiskGroup
RISK_GROUP_MODERATE: RiskGroup
RISK_GROUP_HIGH: RiskGroup
RISK_GROUP_CRITICAL: RiskGroup
ACTION_OUTCOME_STATUS_UNSPECIFIED: ActionOutcomeStatus
ACTION_OUTCOME_STATUS_STARTED: ActionOutcomeStatus
ACTION_OUTCOME_STATUS_SUCCEEDED: ActionOutcomeStatus
ACTION_OUTCOME_STATUS_FAILED: ActionOutcomeStatus
ACTION_OUTCOME_STATUS_CANCELLED: ActionOutcomeStatus
ACTION_OUTCOME_STATUS_OUTCOME_UNKNOWN: ActionOutcomeStatus

class AuthorityCondition(_message.Message):
    __slots__ = ("predicate", "comparison", "expected_value")
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    COMPARISON_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_VALUE_FIELD_NUMBER: _ClassVar[int]
    predicate: str
    comparison: str
    expected_value: _common_pb2.ScalarValue
    def __init__(self, predicate: _Optional[str] = ..., comparison: _Optional[str] = ..., expected_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ...) -> None: ...

class Authority(_message.Message):
    __slots__ = ("authority_id", "principal_id", "on_behalf_of_id", "allowed_action", "resource_id", "purpose", "site_id", "valid_time", "issued_by_actor_id", "revoked_by_actor_id", "authority_epoch", "conditions", "source_event_id")
    AUTHORITY_ID_FIELD_NUMBER: _ClassVar[int]
    PRINCIPAL_ID_FIELD_NUMBER: _ClassVar[int]
    ON_BEHALF_OF_ID_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_ACTION_FIELD_NUMBER: _ClassVar[int]
    RESOURCE_ID_FIELD_NUMBER: _ClassVar[int]
    PURPOSE_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    ISSUED_BY_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    REVOKED_BY_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    CONDITIONS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    authority_id: bytes
    principal_id: bytes
    on_behalf_of_id: bytes
    allowed_action: str
    resource_id: bytes
    purpose: str
    site_id: bytes
    valid_time: _common_pb2.TimeInterval
    issued_by_actor_id: bytes
    revoked_by_actor_id: bytes
    authority_epoch: int
    conditions: _containers.RepeatedCompositeFieldContainer[AuthorityCondition]
    source_event_id: bytes
    def __init__(self, authority_id: _Optional[bytes] = ..., principal_id: _Optional[bytes] = ..., on_behalf_of_id: _Optional[bytes] = ..., allowed_action: _Optional[str] = ..., resource_id: _Optional[bytes] = ..., purpose: _Optional[str] = ..., site_id: _Optional[bytes] = ..., valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., issued_by_actor_id: _Optional[bytes] = ..., revoked_by_actor_id: _Optional[bytes] = ..., authority_epoch: _Optional[int] = ..., conditions: _Optional[_Iterable[_Union[AuthorityCondition, _Mapping]]] = ..., source_event_id: _Optional[bytes] = ...) -> None: ...

class CandidatePhysicalEffect(_message.Message):
    __slots__ = ("effect_type", "resource_id", "expected_value", "risk_group", "context")
    EFFECT_TYPE_FIELD_NUMBER: _ClassVar[int]
    RESOURCE_ID_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_VALUE_FIELD_NUMBER: _ClassVar[int]
    RISK_GROUP_FIELD_NUMBER: _ClassVar[int]
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    effect_type: str
    resource_id: bytes
    expected_value: _common_pb2.ScalarValue
    risk_group: RiskGroup
    context: _struct_pb2.Struct
    def __init__(self, effect_type: _Optional[str] = ..., resource_id: _Optional[bytes] = ..., expected_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., risk_group: _Optional[_Union[RiskGroup, str]] = ..., context: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class ObservedPhysicalEffect(_message.Message):
    __slots__ = ("effect_type", "resource_id", "observed_value", "risk_group", "context")
    EFFECT_TYPE_FIELD_NUMBER: _ClassVar[int]
    RESOURCE_ID_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_VALUE_FIELD_NUMBER: _ClassVar[int]
    RISK_GROUP_FIELD_NUMBER: _ClassVar[int]
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    effect_type: str
    resource_id: bytes
    observed_value: _common_pb2.ScalarValue
    risk_group: RiskGroup
    context: _struct_pb2.Struct
    def __init__(self, effect_type: _Optional[str] = ..., resource_id: _Optional[bytes] = ..., observed_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., risk_group: _Optional[_Union[RiskGroup, str]] = ..., context: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class ActionProposal(_message.Message):
    __slots__ = ("action_proposal_id", "robot_id", "task_id", "skill", "parameters", "expected_effects", "supporting_belief_ids", "supporting_claim_ids", "planner_version", "created_at")
    ACTION_PROPOSAL_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    SKILL_FIELD_NUMBER: _ClassVar[int]
    PARAMETERS_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_EFFECTS_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_BELIEF_IDS_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    PLANNER_VERSION_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    action_proposal_id: bytes
    robot_id: bytes
    task_id: bytes
    skill: _skill_ir_pb2.SkillInvocation
    parameters: _struct_pb2.Struct
    expected_effects: _containers.RepeatedCompositeFieldContainer[CandidatePhysicalEffect]
    supporting_belief_ids: _containers.RepeatedScalarFieldContainer[bytes]
    supporting_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    planner_version: _common_pb2.ArtifactVersion
    created_at: _timestamp_pb2.Timestamp
    def __init__(self, action_proposal_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., task_id: _Optional[bytes] = ..., skill: _Optional[_Union[_skill_ir_pb2.SkillInvocation, _Mapping]] = ..., parameters: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., expected_effects: _Optional[_Iterable[_Union[CandidatePhysicalEffect, _Mapping]]] = ..., supporting_belief_ids: _Optional[_Iterable[bytes]] = ..., supporting_claim_ids: _Optional[_Iterable[bytes]] = ..., planner_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., created_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class ValidityEstimate(_message.Message):
    __slots__ = ("belief_id", "probability", "lower_bound", "upper_bound", "model_version")
    BELIEF_ID_FIELD_NUMBER: _ClassVar[int]
    PROBABILITY_FIELD_NUMBER: _ClassVar[int]
    LOWER_BOUND_FIELD_NUMBER: _ClassVar[int]
    UPPER_BOUND_FIELD_NUMBER: _ClassVar[int]
    MODEL_VERSION_FIELD_NUMBER: _ClassVar[int]
    belief_id: bytes
    probability: float
    lower_bound: float
    upper_bound: float
    model_version: _common_pb2.ArtifactVersion
    def __init__(self, belief_id: _Optional[bytes] = ..., probability: _Optional[float] = ..., lower_bound: _Optional[float] = ..., upper_bound: _Optional[float] = ..., model_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ...) -> None: ...

class RepairOption(_message.Message):
    __slots__ = ("repair_type", "description", "required_evidence", "skill_name", "human_required")
    REPAIR_TYPE_FIELD_NUMBER: _ClassVar[int]
    DESCRIPTION_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    SKILL_NAME_FIELD_NUMBER: _ClassVar[int]
    HUMAN_REQUIRED_FIELD_NUMBER: _ClassVar[int]
    repair_type: str
    description: str
    required_evidence: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    skill_name: str
    human_required: bool
    def __init__(self, repair_type: _Optional[str] = ..., description: _Optional[str] = ..., required_evidence: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., skill_name: _Optional[str] = ..., human_required: _Optional[bool] = ...) -> None: ...

class AuthorizationDecision(_message.Message):
    __slots__ = ("decision_id", "action_proposal_id", "policy_result", "authority_result", "memtrust_result", "final_decision", "reason_codes", "risk_group", "risk_budget", "risk_upper_bound", "validity_estimates", "required_repair_action", "repair_options", "supporting_evidence", "expires_at", "policy_version", "authority_epoch", "model_versions", "decided_at", "risk_profile_version")
    DECISION_ID_FIELD_NUMBER: _ClassVar[int]
    ACTION_PROPOSAL_ID_FIELD_NUMBER: _ClassVar[int]
    POLICY_RESULT_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_RESULT_FIELD_NUMBER: _ClassVar[int]
    MEMTRUST_RESULT_FIELD_NUMBER: _ClassVar[int]
    FINAL_DECISION_FIELD_NUMBER: _ClassVar[int]
    REASON_CODES_FIELD_NUMBER: _ClassVar[int]
    RISK_GROUP_FIELD_NUMBER: _ClassVar[int]
    RISK_BUDGET_FIELD_NUMBER: _ClassVar[int]
    RISK_UPPER_BOUND_FIELD_NUMBER: _ClassVar[int]
    VALIDITY_ESTIMATES_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_REPAIR_ACTION_FIELD_NUMBER: _ClassVar[int]
    REPAIR_OPTIONS_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    POLICY_VERSION_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    MODEL_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    DECIDED_AT_FIELD_NUMBER: _ClassVar[int]
    RISK_PROFILE_VERSION_FIELD_NUMBER: _ClassVar[int]
    decision_id: bytes
    action_proposal_id: bytes
    policy_result: EvaluationResult
    authority_result: EvaluationResult
    memtrust_result: EvaluationResult
    final_decision: _common_pb2.Decision
    reason_codes: _containers.RepeatedScalarFieldContainer[str]
    risk_group: RiskGroup
    risk_budget: float
    risk_upper_bound: float
    validity_estimates: _containers.RepeatedCompositeFieldContainer[ValidityEstimate]
    required_repair_action: str
    repair_options: _containers.RepeatedCompositeFieldContainer[RepairOption]
    supporting_evidence: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    expires_at: _timestamp_pb2.Timestamp
    policy_version: _common_pb2.ArtifactVersion
    authority_epoch: int
    model_versions: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    decided_at: _timestamp_pb2.Timestamp
    risk_profile_version: _common_pb2.ArtifactVersion
    def __init__(self, decision_id: _Optional[bytes] = ..., action_proposal_id: _Optional[bytes] = ..., policy_result: _Optional[_Union[EvaluationResult, str]] = ..., authority_result: _Optional[_Union[EvaluationResult, str]] = ..., memtrust_result: _Optional[_Union[EvaluationResult, str]] = ..., final_decision: _Optional[_Union[_common_pb2.Decision, str]] = ..., reason_codes: _Optional[_Iterable[str]] = ..., risk_group: _Optional[_Union[RiskGroup, str]] = ..., risk_budget: _Optional[float] = ..., risk_upper_bound: _Optional[float] = ..., validity_estimates: _Optional[_Iterable[_Union[ValidityEstimate, _Mapping]]] = ..., required_repair_action: _Optional[str] = ..., repair_options: _Optional[_Iterable[_Union[RepairOption, _Mapping]]] = ..., supporting_evidence: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., policy_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., authority_epoch: _Optional[int] = ..., model_versions: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., decided_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., risk_profile_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ...) -> None: ...

class AuthorizeActionRequest(_message.Message):
    __slots__ = ("context", "action_proposal", "candidate_effects", "supporting_belief_ids", "supporting_claim_ids", "current_observation_summary", "risk_profile", "latency_budget_ms", "requested_decision_expiry")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    ACTION_PROPOSAL_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_EFFECTS_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_BELIEF_IDS_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    CURRENT_OBSERVATION_SUMMARY_FIELD_NUMBER: _ClassVar[int]
    RISK_PROFILE_FIELD_NUMBER: _ClassVar[int]
    LATENCY_BUDGET_MS_FIELD_NUMBER: _ClassVar[int]
    REQUESTED_DECISION_EXPIRY_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    action_proposal: ActionProposal
    candidate_effects: _containers.RepeatedCompositeFieldContainer[CandidatePhysicalEffect]
    supporting_belief_ids: _containers.RepeatedScalarFieldContainer[bytes]
    supporting_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    current_observation_summary: _struct_pb2.Struct
    risk_profile: _common_pb2.ArtifactVersion
    latency_budget_ms: int
    requested_decision_expiry: _timestamp_pb2.Timestamp
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., action_proposal: _Optional[_Union[ActionProposal, _Mapping]] = ..., candidate_effects: _Optional[_Iterable[_Union[CandidatePhysicalEffect, _Mapping]]] = ..., supporting_belief_ids: _Optional[_Iterable[bytes]] = ..., supporting_claim_ids: _Optional[_Iterable[bytes]] = ..., current_observation_summary: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., risk_profile: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., latency_budget_ms: _Optional[int] = ..., requested_decision_expiry: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class ActionOutcome(_message.Message):
    __slots__ = ("action_outcome_id", "action_proposal_id", "authorization_decision_id", "started_at", "ended_at", "status", "observed_effects", "postcondition_evidence", "failure_codes", "human_correction", "robot_telemetry_ref")
    ACTION_OUTCOME_ID_FIELD_NUMBER: _ClassVar[int]
    ACTION_PROPOSAL_ID_FIELD_NUMBER: _ClassVar[int]
    AUTHORIZATION_DECISION_ID_FIELD_NUMBER: _ClassVar[int]
    STARTED_AT_FIELD_NUMBER: _ClassVar[int]
    ENDED_AT_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_EFFECTS_FIELD_NUMBER: _ClassVar[int]
    POSTCONDITION_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    FAILURE_CODES_FIELD_NUMBER: _ClassVar[int]
    HUMAN_CORRECTION_FIELD_NUMBER: _ClassVar[int]
    ROBOT_TELEMETRY_REF_FIELD_NUMBER: _ClassVar[int]
    action_outcome_id: bytes
    action_proposal_id: bytes
    authorization_decision_id: bytes
    started_at: _timestamp_pb2.Timestamp
    ended_at: _timestamp_pb2.Timestamp
    status: ActionOutcomeStatus
    observed_effects: _containers.RepeatedCompositeFieldContainer[ObservedPhysicalEffect]
    postcondition_evidence: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    failure_codes: _containers.RepeatedScalarFieldContainer[str]
    human_correction: str
    robot_telemetry_ref: _common_pb2.EvidenceReference
    def __init__(self, action_outcome_id: _Optional[bytes] = ..., action_proposal_id: _Optional[bytes] = ..., authorization_decision_id: _Optional[bytes] = ..., started_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., ended_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., status: _Optional[_Union[ActionOutcomeStatus, str]] = ..., observed_effects: _Optional[_Iterable[_Union[ObservedPhysicalEffect, _Mapping]]] = ..., postcondition_evidence: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., failure_codes: _Optional[_Iterable[str]] = ..., human_correction: _Optional[str] = ..., robot_telemetry_ref: _Optional[_Union[_common_pb2.EvidenceReference, _Mapping]] = ...) -> None: ...

class CommitOutcomeRequest(_message.Message):
    __slots__ = ("context", "action_outcome")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    ACTION_OUTCOME_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    action_outcome: ActionOutcome
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., action_outcome: _Optional[_Union[ActionOutcome, _Mapping]] = ...) -> None: ...

class CommitOutcomeResponse(_message.Message):
    __slots__ = ("outcome_id", "accepted_event_ids", "new_validation_job_ids", "updated_belief_ids", "training_eligible")
    OUTCOME_ID_FIELD_NUMBER: _ClassVar[int]
    ACCEPTED_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    NEW_VALIDATION_JOB_IDS_FIELD_NUMBER: _ClassVar[int]
    UPDATED_BELIEF_IDS_FIELD_NUMBER: _ClassVar[int]
    TRAINING_ELIGIBLE_FIELD_NUMBER: _ClassVar[int]
    outcome_id: bytes
    accepted_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    new_validation_job_ids: _containers.RepeatedScalarFieldContainer[bytes]
    updated_belief_ids: _containers.RepeatedScalarFieldContainer[bytes]
    training_eligible: bool
    def __init__(self, outcome_id: _Optional[bytes] = ..., accepted_event_ids: _Optional[_Iterable[bytes]] = ..., new_validation_job_ids: _Optional[_Iterable[bytes]] = ..., updated_belief_ids: _Optional[_Iterable[bytes]] = ..., training_eligible: _Optional[bool] = ...) -> None: ...
