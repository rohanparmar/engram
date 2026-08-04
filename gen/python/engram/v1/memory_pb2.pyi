import datetime

from engram.v1 import claim_pb2 as _claim_pb2
from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import entity_pb2 as _entity_pb2
from engram.v1 import validation_pb2 as _validation_pb2
from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class BeliefStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    BELIEF_STATUS_UNSPECIFIED: _ClassVar[BeliefStatus]
    BELIEF_STATUS_UNKNOWN: _ClassVar[BeliefStatus]
    BELIEF_STATUS_PROVISIONAL: _ClassVar[BeliefStatus]
    BELIEF_STATUS_CORROBORATED: _ClassVar[BeliefStatus]
    BELIEF_STATUS_DISPUTED: _ClassVar[BeliefStatus]
    BELIEF_STATUS_STALE: _ClassVar[BeliefStatus]
    BELIEF_STATUS_SUPERSEDED: _ClassVar[BeliefStatus]
    BELIEF_STATUS_REDACTED: _ClassVar[BeliefStatus]

class MemoryOutputFormat(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    MEMORY_OUTPUT_FORMAT_UNSPECIFIED: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_STRUCTURED: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_TEXT: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_BEHAVIOR_TREE_BLACKBOARD: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_PDDL_FACTS: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_SPATIAL_SUBGRAPH: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_SKILL_BINDINGS: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_VLA_TOKENS: _ClassVar[MemoryOutputFormat]
    MEMORY_OUTPUT_FORMAT_HUMAN_EXPLANATION: _ClassVar[MemoryOutputFormat]

class DeletionMode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    DELETION_MODE_UNSPECIFIED: _ClassVar[DeletionMode]
    DELETION_MODE_DELETE_PAYLOAD: _ClassVar[DeletionMode]
    DELETION_MODE_CRYPTO_SHRED: _ClassVar[DeletionMode]
    DELETION_MODE_REDACT_FIELDS: _ClassVar[DeletionMode]
    DELETION_MODE_REVOKE_ACCESS: _ClassVar[DeletionMode]
    DELETION_MODE_DELETE_DERIVATIVES: _ClassVar[DeletionMode]
    DELETION_MODE_FULL_ALLOWED_SCOPE: _ClassVar[DeletionMode]

class DeletionWorkflowState(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    DELETION_WORKFLOW_STATE_UNSPECIFIED: _ClassVar[DeletionWorkflowState]
    DELETION_WORKFLOW_STATE_ACCEPTED: _ClassVar[DeletionWorkflowState]
    DELETION_WORKFLOW_STATE_BLOCKED: _ClassVar[DeletionWorkflowState]
    DELETION_WORKFLOW_STATE_IN_PROGRESS: _ClassVar[DeletionWorkflowState]
    DELETION_WORKFLOW_STATE_WAITING_FOR_REPLICA: _ClassVar[DeletionWorkflowState]
    DELETION_WORKFLOW_STATE_COMPLETED: _ClassVar[DeletionWorkflowState]
    DELETION_WORKFLOW_STATE_PARTIALLY_COMPLETED: _ClassVar[DeletionWorkflowState]
    DELETION_WORKFLOW_STATE_FAILED: _ClassVar[DeletionWorkflowState]

class CommitmentStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    COMMITMENT_STATUS_UNSPECIFIED: _ClassVar[CommitmentStatus]
    COMMITMENT_STATUS_OPEN: _ClassVar[CommitmentStatus]
    COMMITMENT_STATUS_IN_PROGRESS: _ClassVar[CommitmentStatus]
    COMMITMENT_STATUS_BLOCKED: _ClassVar[CommitmentStatus]
    COMMITMENT_STATUS_COMPLETED: _ClassVar[CommitmentStatus]
    COMMITMENT_STATUS_CANCELLED: _ClassVar[CommitmentStatus]
    COMMITMENT_STATUS_EXPIRED: _ClassVar[CommitmentStatus]
    COMMITMENT_STATUS_TRANSFERRED: _ClassVar[CommitmentStatus]
BELIEF_STATUS_UNSPECIFIED: BeliefStatus
BELIEF_STATUS_UNKNOWN: BeliefStatus
BELIEF_STATUS_PROVISIONAL: BeliefStatus
BELIEF_STATUS_CORROBORATED: BeliefStatus
BELIEF_STATUS_DISPUTED: BeliefStatus
BELIEF_STATUS_STALE: BeliefStatus
BELIEF_STATUS_SUPERSEDED: BeliefStatus
BELIEF_STATUS_REDACTED: BeliefStatus
MEMORY_OUTPUT_FORMAT_UNSPECIFIED: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_STRUCTURED: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_TEXT: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_BEHAVIOR_TREE_BLACKBOARD: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_PDDL_FACTS: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_SPATIAL_SUBGRAPH: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_SKILL_BINDINGS: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_VLA_TOKENS: MemoryOutputFormat
MEMORY_OUTPUT_FORMAT_HUMAN_EXPLANATION: MemoryOutputFormat
DELETION_MODE_UNSPECIFIED: DeletionMode
DELETION_MODE_DELETE_PAYLOAD: DeletionMode
DELETION_MODE_CRYPTO_SHRED: DeletionMode
DELETION_MODE_REDACT_FIELDS: DeletionMode
DELETION_MODE_REVOKE_ACCESS: DeletionMode
DELETION_MODE_DELETE_DERIVATIVES: DeletionMode
DELETION_MODE_FULL_ALLOWED_SCOPE: DeletionMode
DELETION_WORKFLOW_STATE_UNSPECIFIED: DeletionWorkflowState
DELETION_WORKFLOW_STATE_ACCEPTED: DeletionWorkflowState
DELETION_WORKFLOW_STATE_BLOCKED: DeletionWorkflowState
DELETION_WORKFLOW_STATE_IN_PROGRESS: DeletionWorkflowState
DELETION_WORKFLOW_STATE_WAITING_FOR_REPLICA: DeletionWorkflowState
DELETION_WORKFLOW_STATE_COMPLETED: DeletionWorkflowState
DELETION_WORKFLOW_STATE_PARTIALLY_COMPLETED: DeletionWorkflowState
DELETION_WORKFLOW_STATE_FAILED: DeletionWorkflowState
COMMITMENT_STATUS_UNSPECIFIED: CommitmentStatus
COMMITMENT_STATUS_OPEN: CommitmentStatus
COMMITMENT_STATUS_IN_PROGRESS: CommitmentStatus
COMMITMENT_STATUS_BLOCKED: CommitmentStatus
COMMITMENT_STATUS_COMPLETED: CommitmentStatus
COMMITMENT_STATUS_CANCELLED: CommitmentStatus
COMMITMENT_STATUS_EXPIRED: CommitmentStatus
COMMITMENT_STATUS_TRANSFERRED: CommitmentStatus

class RequestedEffect(_message.Message):
    __slots__ = ("resource_entity_id", "predicate", "desired_value")
    RESOURCE_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    DESIRED_VALUE_FIELD_NUMBER: _ClassVar[int]
    resource_entity_id: bytes
    predicate: str
    desired_value: _common_pb2.ScalarValue
    def __init__(self, resource_entity_id: _Optional[bytes] = ..., predicate: _Optional[str] = ..., desired_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ...) -> None: ...

class Commitment(_message.Message):
    __slots__ = ("commitment_id", "requested_by_actor_id", "assigned_to_actor_id", "beneficiary_entity_id", "purpose", "requested_effect", "deadline", "priority", "status", "created_event_id", "completion_event_id", "cancel_event_id", "scope")
    COMMITMENT_ID_FIELD_NUMBER: _ClassVar[int]
    REQUESTED_BY_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    ASSIGNED_TO_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    BENEFICIARY_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    PURPOSE_FIELD_NUMBER: _ClassVar[int]
    REQUESTED_EFFECT_FIELD_NUMBER: _ClassVar[int]
    DEADLINE_FIELD_NUMBER: _ClassVar[int]
    PRIORITY_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    CREATED_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    COMPLETION_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANCEL_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    commitment_id: bytes
    requested_by_actor_id: bytes
    assigned_to_actor_id: bytes
    beneficiary_entity_id: bytes
    purpose: str
    requested_effect: RequestedEffect
    deadline: _timestamp_pb2.Timestamp
    priority: int
    status: CommitmentStatus
    created_event_id: bytes
    completion_event_id: bytes
    cancel_event_id: bytes
    scope: _common_pb2.Scope
    def __init__(self, commitment_id: _Optional[bytes] = ..., requested_by_actor_id: _Optional[bytes] = ..., assigned_to_actor_id: _Optional[bytes] = ..., beneficiary_entity_id: _Optional[bytes] = ..., purpose: _Optional[str] = ..., requested_effect: _Optional[_Union[RequestedEffect, _Mapping]] = ..., deadline: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., priority: _Optional[int] = ..., status: _Optional[_Union[CommitmentStatus, str]] = ..., created_event_id: _Optional[bytes] = ..., completion_event_id: _Optional[bytes] = ..., cancel_event_id: _Optional[bytes] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ...) -> None: ...

class Belief(_message.Message):
    __slots__ = ("belief_id", "site_id", "subject_entity_id", "predicate", "selected_value", "alternative_values", "probability", "status", "valid_time", "computed_at", "projection_version", "adjudicator_version", "supporting_claim_ids", "contradicting_claim_ids", "independent_evidence_count", "dominant_evidence_roots", "scope", "privacy_class", "actionability_summary")
    BELIEF_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    SUBJECT_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    SELECTED_VALUE_FIELD_NUMBER: _ClassVar[int]
    ALTERNATIVE_VALUES_FIELD_NUMBER: _ClassVar[int]
    PROBABILITY_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    COMPUTED_AT_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_VERSION_FIELD_NUMBER: _ClassVar[int]
    ADJUDICATOR_VERSION_FIELD_NUMBER: _ClassVar[int]
    SUPPORTING_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    CONTRADICTING_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    INDEPENDENT_EVIDENCE_COUNT_FIELD_NUMBER: _ClassVar[int]
    DOMINANT_EVIDENCE_ROOTS_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    ACTIONABILITY_SUMMARY_FIELD_NUMBER: _ClassVar[int]
    belief_id: bytes
    site_id: bytes
    subject_entity_id: bytes
    predicate: str
    selected_value: _common_pb2.ScalarValue
    alternative_values: _containers.RepeatedCompositeFieldContainer[_common_pb2.ScalarValue]
    probability: float
    status: BeliefStatus
    valid_time: _common_pb2.TimeInterval
    computed_at: _timestamp_pb2.Timestamp
    projection_version: _common_pb2.ArtifactVersion
    adjudicator_version: _common_pb2.ArtifactVersion
    supporting_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    contradicting_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    independent_evidence_count: int
    dominant_evidence_roots: _containers.RepeatedScalarFieldContainer[bytes]
    scope: _common_pb2.Scope
    privacy_class: _common_pb2.PrivacyClass
    actionability_summary: _struct_pb2.Struct
    def __init__(self, belief_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., subject_entity_id: _Optional[bytes] = ..., predicate: _Optional[str] = ..., selected_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., alternative_values: _Optional[_Iterable[_Union[_common_pb2.ScalarValue, _Mapping]]] = ..., probability: _Optional[float] = ..., status: _Optional[_Union[BeliefStatus, str]] = ..., valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., computed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., projection_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., adjudicator_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., supporting_claim_ids: _Optional[_Iterable[bytes]] = ..., contradicting_claim_ids: _Optional[_Iterable[bytes]] = ..., independent_evidence_count: _Optional[int] = ..., dominant_evidence_roots: _Optional[_Iterable[bytes]] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., actionability_summary: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class TimeScope(_message.Message):
    __slots__ = ("world_valid_time", "recorded_as_of")
    WORLD_VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    RECORDED_AS_OF_FIELD_NUMBER: _ClassVar[int]
    world_valid_time: _common_pb2.TimeInterval
    recorded_as_of: _timestamp_pb2.Timestamp
    def __init__(self, world_valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., recorded_as_of: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class SpatialScope(_message.Message):
    __slots__ = ("place_entity_ids", "region")
    PLACE_ENTITY_IDS_FIELD_NUMBER: _ClassVar[int]
    REGION_FIELD_NUMBER: _ClassVar[int]
    place_entity_ids: _containers.RepeatedScalarFieldContainer[bytes]
    region: _common_pb2.Region3D
    def __init__(self, place_entity_ids: _Optional[_Iterable[bytes]] = ..., region: _Optional[_Union[_common_pb2.Region3D, _Mapping]] = ...) -> None: ...

class QueryMemoryRequest(_message.Message):
    __slots__ = ("context", "task_description", "task_id", "entity_hints", "time_scope", "spatial_scope", "risk_profile", "output_formats", "latency_budget_ms", "max_evidence_count", "max_token_budget", "include_disputed_claims", "include_historical_state", "privacy_context", "include_claims")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    TASK_DESCRIPTION_FIELD_NUMBER: _ClassVar[int]
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    ENTITY_HINTS_FIELD_NUMBER: _ClassVar[int]
    TIME_SCOPE_FIELD_NUMBER: _ClassVar[int]
    SPATIAL_SCOPE_FIELD_NUMBER: _ClassVar[int]
    RISK_PROFILE_FIELD_NUMBER: _ClassVar[int]
    OUTPUT_FORMATS_FIELD_NUMBER: _ClassVar[int]
    LATENCY_BUDGET_MS_FIELD_NUMBER: _ClassVar[int]
    MAX_EVIDENCE_COUNT_FIELD_NUMBER: _ClassVar[int]
    MAX_TOKEN_BUDGET_FIELD_NUMBER: _ClassVar[int]
    INCLUDE_DISPUTED_CLAIMS_FIELD_NUMBER: _ClassVar[int]
    INCLUDE_HISTORICAL_STATE_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CONTEXT_FIELD_NUMBER: _ClassVar[int]
    INCLUDE_CLAIMS_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    task_description: str
    task_id: bytes
    entity_hints: _containers.RepeatedScalarFieldContainer[bytes]
    time_scope: TimeScope
    spatial_scope: SpatialScope
    risk_profile: _common_pb2.ArtifactVersion
    output_formats: _containers.RepeatedScalarFieldContainer[MemoryOutputFormat]
    latency_budget_ms: int
    max_evidence_count: int
    max_token_budget: int
    include_disputed_claims: bool
    include_historical_state: bool
    privacy_context: _common_pb2.PrivacyContext
    include_claims: bool
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., task_description: _Optional[str] = ..., task_id: _Optional[bytes] = ..., entity_hints: _Optional[_Iterable[bytes]] = ..., time_scope: _Optional[_Union[TimeScope, _Mapping]] = ..., spatial_scope: _Optional[_Union[SpatialScope, _Mapping]] = ..., risk_profile: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., output_formats: _Optional[_Iterable[_Union[MemoryOutputFormat, str]]] = ..., latency_budget_ms: _Optional[int] = ..., max_evidence_count: _Optional[int] = ..., max_token_budget: _Optional[int] = ..., include_disputed_claims: _Optional[bool] = ..., include_historical_state: _Optional[bool] = ..., privacy_context: _Optional[_Union[_common_pb2.PrivacyContext, _Mapping]] = ..., include_claims: _Optional[bool] = ...) -> None: ...

class MemoryConflict(_message.Message):
    __slots__ = ("conflict_id", "claim_ids", "summary", "safe_resolution_options")
    CONFLICT_ID_FIELD_NUMBER: _ClassVar[int]
    CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    SUMMARY_FIELD_NUMBER: _ClassVar[int]
    SAFE_RESOLUTION_OPTIONS_FIELD_NUMBER: _ClassVar[int]
    conflict_id: bytes
    claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    summary: str
    safe_resolution_options: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, conflict_id: _Optional[bytes] = ..., claim_ids: _Optional[_Iterable[bytes]] = ..., summary: _Optional[str] = ..., safe_resolution_options: _Optional[_Iterable[str]] = ...) -> None: ...

class MemoryUnknown(_message.Message):
    __slots__ = ("subject", "predicate", "reason", "recommended_verification")
    SUBJECT_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    RECOMMENDED_VERIFICATION_FIELD_NUMBER: _ClassVar[int]
    subject: str
    predicate: str
    reason: str
    recommended_verification: str
    def __init__(self, subject: _Optional[str] = ..., predicate: _Optional[str] = ..., reason: _Optional[str] = ..., recommended_verification: _Optional[str] = ...) -> None: ...

class ScopeDecision(_message.Message):
    __slots__ = ("object_id", "included", "safe_reason")
    OBJECT_ID_FIELD_NUMBER: _ClassVar[int]
    INCLUDED_FIELD_NUMBER: _ClassVar[int]
    SAFE_REASON_FIELD_NUMBER: _ClassVar[int]
    object_id: bytes
    included: bool
    safe_reason: str
    def __init__(self, object_id: _Optional[bytes] = ..., included: _Optional[bool] = ..., safe_reason: _Optional[str] = ...) -> None: ...

class CompiledView(_message.Message):
    __slots__ = ("format", "content", "mime_type", "content_hash")
    FORMAT_FIELD_NUMBER: _ClassVar[int]
    CONTENT_FIELD_NUMBER: _ClassVar[int]
    MIME_TYPE_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    format: MemoryOutputFormat
    content: bytes
    mime_type: str
    content_hash: bytes
    def __init__(self, format: _Optional[_Union[MemoryOutputFormat, str]] = ..., content: _Optional[bytes] = ..., mime_type: _Optional[str] = ..., content_hash: _Optional[bytes] = ...) -> None: ...

class MemoryBundle(_message.Message):
    __slots__ = ("query_id", "relevant_entities", "beliefs", "claims", "evidence_citations", "conflicts", "unknowns", "scope_decisions", "compiled_views", "recommended_verification", "expires_at", "projection_version", "model_versions", "snapshot_version")
    QUERY_ID_FIELD_NUMBER: _ClassVar[int]
    RELEVANT_ENTITIES_FIELD_NUMBER: _ClassVar[int]
    BELIEFS_FIELD_NUMBER: _ClassVar[int]
    CLAIMS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_CITATIONS_FIELD_NUMBER: _ClassVar[int]
    CONFLICTS_FIELD_NUMBER: _ClassVar[int]
    UNKNOWNS_FIELD_NUMBER: _ClassVar[int]
    SCOPE_DECISIONS_FIELD_NUMBER: _ClassVar[int]
    COMPILED_VIEWS_FIELD_NUMBER: _ClassVar[int]
    RECOMMENDED_VERIFICATION_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_VERSION_FIELD_NUMBER: _ClassVar[int]
    MODEL_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    SNAPSHOT_VERSION_FIELD_NUMBER: _ClassVar[int]
    query_id: bytes
    relevant_entities: _containers.RepeatedCompositeFieldContainer[_entity_pb2.Entity]
    beliefs: _containers.RepeatedCompositeFieldContainer[Belief]
    claims: _containers.RepeatedCompositeFieldContainer[_claim_pb2.Claim]
    evidence_citations: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    conflicts: _containers.RepeatedCompositeFieldContainer[MemoryConflict]
    unknowns: _containers.RepeatedCompositeFieldContainer[MemoryUnknown]
    scope_decisions: _containers.RepeatedCompositeFieldContainer[ScopeDecision]
    compiled_views: _containers.RepeatedCompositeFieldContainer[CompiledView]
    recommended_verification: _validation_pb2.VerificationPlanningResponse
    expires_at: _timestamp_pb2.Timestamp
    projection_version: _common_pb2.ArtifactVersion
    model_versions: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    snapshot_version: bytes
    def __init__(self, query_id: _Optional[bytes] = ..., relevant_entities: _Optional[_Iterable[_Union[_entity_pb2.Entity, _Mapping]]] = ..., beliefs: _Optional[_Iterable[_Union[Belief, _Mapping]]] = ..., claims: _Optional[_Iterable[_Union[_claim_pb2.Claim, _Mapping]]] = ..., evidence_citations: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., conflicts: _Optional[_Iterable[_Union[MemoryConflict, _Mapping]]] = ..., unknowns: _Optional[_Iterable[_Union[MemoryUnknown, _Mapping]]] = ..., scope_decisions: _Optional[_Iterable[_Union[ScopeDecision, _Mapping]]] = ..., compiled_views: _Optional[_Iterable[_Union[CompiledView, _Mapping]]] = ..., recommended_verification: _Optional[_Union[_validation_pb2.VerificationPlanningResponse, _Mapping]] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., projection_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., model_versions: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., snapshot_version: _Optional[bytes] = ...) -> None: ...

class CorrectionAssertion(_message.Message):
    __slots__ = ("subject_entity_id", "predicate", "corrected_value")
    SUBJECT_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    CORRECTED_VALUE_FIELD_NUMBER: _ClassVar[int]
    subject_entity_id: bytes
    predicate: str
    corrected_value: _common_pb2.ScalarValue
    def __init__(self, subject_entity_id: _Optional[bytes] = ..., predicate: _Optional[str] = ..., corrected_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ...) -> None: ...

class CorrectMemoryRequest(_message.Message):
    __slots__ = ("context", "target_claim_ids", "target_belief_ids", "correction", "scope", "valid_time", "evidence_refs", "reason")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    TARGET_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    TARGET_BELIEF_IDS_FIELD_NUMBER: _ClassVar[int]
    CORRECTION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    target_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    target_belief_ids: _containers.RepeatedScalarFieldContainer[bytes]
    correction: CorrectionAssertion
    scope: _common_pb2.Scope
    valid_time: _common_pb2.TimeInterval
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    reason: str
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., target_claim_ids: _Optional[_Iterable[bytes]] = ..., target_belief_ids: _Optional[_Iterable[bytes]] = ..., correction: _Optional[_Union[CorrectionAssertion, _Mapping]] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., reason: _Optional[str] = ...) -> None: ...

class CorrectMemoryResponse(_message.Message):
    __slots__ = ("correction_event_id", "new_claim_ids", "superseded_claim_ids", "validation_workflow", "estimated_propagation_status")
    CORRECTION_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    NEW_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    SUPERSEDED_CLAIM_IDS_FIELD_NUMBER: _ClassVar[int]
    VALIDATION_WORKFLOW_FIELD_NUMBER: _ClassVar[int]
    ESTIMATED_PROPAGATION_STATUS_FIELD_NUMBER: _ClassVar[int]
    correction_event_id: bytes
    new_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    superseded_claim_ids: _containers.RepeatedScalarFieldContainer[bytes]
    validation_workflow: _validation_pb2.ValidationWorkflow
    estimated_propagation_status: str
    def __init__(self, correction_event_id: _Optional[bytes] = ..., new_claim_ids: _Optional[_Iterable[bytes]] = ..., superseded_claim_ids: _Optional[_Iterable[bytes]] = ..., validation_workflow: _Optional[_Union[_validation_pb2.ValidationWorkflow, _Mapping]] = ..., estimated_propagation_status: _Optional[str] = ...) -> None: ...

class ForgetRequest(_message.Message):
    __slots__ = ("context", "target_type", "target_ids", "scope", "reason", "deletion_mode", "legal_hold_acknowledgement")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    TARGET_TYPE_FIELD_NUMBER: _ClassVar[int]
    TARGET_IDS_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    DELETION_MODE_FIELD_NUMBER: _ClassVar[int]
    LEGAL_HOLD_ACKNOWLEDGEMENT_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    target_type: str
    target_ids: _containers.RepeatedScalarFieldContainer[bytes]
    scope: _common_pb2.Scope
    reason: str
    deletion_mode: DeletionMode
    legal_hold_acknowledgement: bool
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., target_type: _Optional[str] = ..., target_ids: _Optional[_Iterable[bytes]] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., reason: _Optional[str] = ..., deletion_mode: _Optional[_Union[DeletionMode, str]] = ..., legal_hold_acknowledgement: _Optional[bool] = ...) -> None: ...

class BlockedDeletionItem(_message.Message):
    __slots__ = ("target_id", "safe_reason")
    TARGET_ID_FIELD_NUMBER: _ClassVar[int]
    SAFE_REASON_FIELD_NUMBER: _ClassVar[int]
    target_id: bytes
    safe_reason: str
    def __init__(self, target_id: _Optional[bytes] = ..., safe_reason: _Optional[str] = ...) -> None: ...

class ForgetResponse(_message.Message):
    __slots__ = ("deletion_request_id", "accepted_scope", "blocked_items", "workflow_state", "completion_estimate")
    DELETION_REQUEST_ID_FIELD_NUMBER: _ClassVar[int]
    ACCEPTED_SCOPE_FIELD_NUMBER: _ClassVar[int]
    BLOCKED_ITEMS_FIELD_NUMBER: _ClassVar[int]
    WORKFLOW_STATE_FIELD_NUMBER: _ClassVar[int]
    COMPLETION_ESTIMATE_FIELD_NUMBER: _ClassVar[int]
    deletion_request_id: bytes
    accepted_scope: _common_pb2.Scope
    blocked_items: _containers.RepeatedCompositeFieldContainer[BlockedDeletionItem]
    workflow_state: DeletionWorkflowState
    completion_estimate: str
    def __init__(self, deletion_request_id: _Optional[bytes] = ..., accepted_scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., blocked_items: _Optional[_Iterable[_Union[BlockedDeletionItem, _Mapping]]] = ..., workflow_state: _Optional[_Union[DeletionWorkflowState, str]] = ..., completion_estimate: _Optional[str] = ...) -> None: ...
