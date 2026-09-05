import datetime

from engram.v1 import authorization_pb2 as _authorization_pb2
from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import homewalk_demo_pb2 as _homewalk_demo_pb2
from engram.v1 import memory_pb2 as _memory_pb2
from google.protobuf import duration_pb2 as _duration_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class HomewalkArtifactKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_ARTIFACT_KIND_UNSPECIFIED: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_MODEL: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_RUNTIME: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_PROMPT: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_TOOL_SCHEMA: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_SCENE: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_ROBOT_MANIFEST: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_WORLD_PROFILE: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_RECOVERY_PROFILE: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_PROCEDURE_SOURCE: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_PROCEDURE_BINDING: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_CLOCK_QUALIFICATION: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_FRAME_QUALIFICATION: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_PROJECTION: _ClassVar[HomewalkArtifactKind]
    HOMEWALK_ARTIFACT_KIND_CANDIDATE_SCHEMA: _ClassVar[HomewalkArtifactKind]

class HomewalkHashProfile(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_HASH_PROFILE_UNSPECIFIED: _ClassVar[HomewalkHashProfile]
    HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES: _ClassVar[HomewalkHashProfile]
    HOMEWALK_HASH_PROFILE_ENGRAM_SKILL_SOURCE_V0: _ClassVar[HomewalkHashProfile]
    HOMEWALK_HASH_PROFILE_ENGRAM_SKILL_BINDING_V0: _ClassVar[HomewalkHashProfile]

class HomewalkReadMode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_READ_MODE_UNSPECIFIED: _ClassVar[HomewalkReadMode]
    HOMEWALK_READ_MODE_CURRENT: _ClassVar[HomewalkReadMode]
    HOMEWALK_READ_MODE_HISTORICAL: _ClassVar[HomewalkReadMode]
    HOMEWALK_READ_MODE_DIFF: _ClassVar[HomewalkReadMode]

class HomewalkEffectVerdict(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_EFFECT_VERDICT_UNSPECIFIED: _ClassVar[HomewalkEffectVerdict]
    HOMEWALK_EFFECT_VERDICT_UNKNOWN: _ClassVar[HomewalkEffectVerdict]
    HOMEWALK_EFFECT_VERDICT_ACHIEVED: _ClassVar[HomewalkEffectVerdict]
    HOMEWALK_EFFECT_VERDICT_NOT_ACHIEVED: _ClassVar[HomewalkEffectVerdict]

class HomewalkProcedureLifecycle(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_PROCEDURE_LIFECYCLE_UNSPECIFIED: _ClassVar[HomewalkProcedureLifecycle]
    HOMEWALK_PROCEDURE_LIFECYCLE_CANDIDATE: _ClassVar[HomewalkProcedureLifecycle]
    HOMEWALK_PROCEDURE_LIFECYCLE_VALIDATING: _ClassVar[HomewalkProcedureLifecycle]
    HOMEWALK_PROCEDURE_LIFECYCLE_VALIDATED_SIM: _ClassVar[HomewalkProcedureLifecycle]
    HOMEWALK_PROCEDURE_LIFECYCLE_ACTIVE_SIM: _ClassVar[HomewalkProcedureLifecycle]
    HOMEWALK_PROCEDURE_LIFECYCLE_REJECTED: _ClassVar[HomewalkProcedureLifecycle]
    HOMEWALK_PROCEDURE_LIFECYCLE_INVALIDATED: _ClassVar[HomewalkProcedureLifecycle]

class HomewalkSimulatorOperation(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_SIMULATOR_OPERATION_UNSPECIFIED: _ClassVar[HomewalkSimulatorOperation]
    HOMEWALK_SIMULATOR_OPERATION_START_OR_GET: _ClassVar[HomewalkSimulatorOperation]
    HOMEWALK_SIMULATOR_OPERATION_GET: _ClassVar[HomewalkSimulatorOperation]
    HOMEWALK_SIMULATOR_OPERATION_CANCEL: _ClassVar[HomewalkSimulatorOperation]
    HOMEWALK_SIMULATOR_OPERATION_GET_OBSERVATIONS: _ClassVar[HomewalkSimulatorOperation]

class HomewalkDispatchPhase(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    HOMEWALK_DISPATCH_PHASE_UNSPECIFIED: _ClassVar[HomewalkDispatchPhase]
    HOMEWALK_DISPATCH_PHASE_ACCEPTED: _ClassVar[HomewalkDispatchPhase]
    HOMEWALK_DISPATCH_PHASE_DISPATCHED: _ClassVar[HomewalkDispatchPhase]
    HOMEWALK_DISPATCH_PHASE_RUNNING: _ClassVar[HomewalkDispatchPhase]
    HOMEWALK_DISPATCH_PHASE_TERMINAL: _ClassVar[HomewalkDispatchPhase]
HOMEWALK_ARTIFACT_KIND_UNSPECIFIED: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_MODEL: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_RUNTIME: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_PROMPT: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_TOOL_SCHEMA: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_SCENE: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_ROBOT_MANIFEST: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_WORLD_PROFILE: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_RECOVERY_PROFILE: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_PROCEDURE_SOURCE: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_PROCEDURE_BINDING: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_CLOCK_QUALIFICATION: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_FRAME_QUALIFICATION: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_PROJECTION: HomewalkArtifactKind
HOMEWALK_ARTIFACT_KIND_CANDIDATE_SCHEMA: HomewalkArtifactKind
HOMEWALK_HASH_PROFILE_UNSPECIFIED: HomewalkHashProfile
HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES: HomewalkHashProfile
HOMEWALK_HASH_PROFILE_ENGRAM_SKILL_SOURCE_V0: HomewalkHashProfile
HOMEWALK_HASH_PROFILE_ENGRAM_SKILL_BINDING_V0: HomewalkHashProfile
HOMEWALK_READ_MODE_UNSPECIFIED: HomewalkReadMode
HOMEWALK_READ_MODE_CURRENT: HomewalkReadMode
HOMEWALK_READ_MODE_HISTORICAL: HomewalkReadMode
HOMEWALK_READ_MODE_DIFF: HomewalkReadMode
HOMEWALK_EFFECT_VERDICT_UNSPECIFIED: HomewalkEffectVerdict
HOMEWALK_EFFECT_VERDICT_UNKNOWN: HomewalkEffectVerdict
HOMEWALK_EFFECT_VERDICT_ACHIEVED: HomewalkEffectVerdict
HOMEWALK_EFFECT_VERDICT_NOT_ACHIEVED: HomewalkEffectVerdict
HOMEWALK_PROCEDURE_LIFECYCLE_UNSPECIFIED: HomewalkProcedureLifecycle
HOMEWALK_PROCEDURE_LIFECYCLE_CANDIDATE: HomewalkProcedureLifecycle
HOMEWALK_PROCEDURE_LIFECYCLE_VALIDATING: HomewalkProcedureLifecycle
HOMEWALK_PROCEDURE_LIFECYCLE_VALIDATED_SIM: HomewalkProcedureLifecycle
HOMEWALK_PROCEDURE_LIFECYCLE_ACTIVE_SIM: HomewalkProcedureLifecycle
HOMEWALK_PROCEDURE_LIFECYCLE_REJECTED: HomewalkProcedureLifecycle
HOMEWALK_PROCEDURE_LIFECYCLE_INVALIDATED: HomewalkProcedureLifecycle
HOMEWALK_SIMULATOR_OPERATION_UNSPECIFIED: HomewalkSimulatorOperation
HOMEWALK_SIMULATOR_OPERATION_START_OR_GET: HomewalkSimulatorOperation
HOMEWALK_SIMULATOR_OPERATION_GET: HomewalkSimulatorOperation
HOMEWALK_SIMULATOR_OPERATION_CANCEL: HomewalkSimulatorOperation
HOMEWALK_SIMULATOR_OPERATION_GET_OBSERVATIONS: HomewalkSimulatorOperation
HOMEWALK_DISPATCH_PHASE_UNSPECIFIED: HomewalkDispatchPhase
HOMEWALK_DISPATCH_PHASE_ACCEPTED: HomewalkDispatchPhase
HOMEWALK_DISPATCH_PHASE_DISPATCHED: HomewalkDispatchPhase
HOMEWALK_DISPATCH_PHASE_RUNNING: HomewalkDispatchPhase
HOMEWALK_DISPATCH_PHASE_TERMINAL: HomewalkDispatchPhase

class HomewalkOperation(_message.Message):
    __slots__ = ("contract_version", "world_query", "world_read", "episode_query", "episode_read", "procedure_candidate", "procedure_validation", "procedure_activation", "procedure_read", "applicability_query", "applicability_read", "simulator_command", "simulator_receipt", "failure", "candidate_batch")
    CONTRACT_VERSION_FIELD_NUMBER: _ClassVar[int]
    WORLD_QUERY_FIELD_NUMBER: _ClassVar[int]
    WORLD_READ_FIELD_NUMBER: _ClassVar[int]
    EPISODE_QUERY_FIELD_NUMBER: _ClassVar[int]
    EPISODE_READ_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_CANDIDATE_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_VALIDATION_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_ACTIVATION_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_READ_FIELD_NUMBER: _ClassVar[int]
    APPLICABILITY_QUERY_FIELD_NUMBER: _ClassVar[int]
    APPLICABILITY_READ_FIELD_NUMBER: _ClassVar[int]
    SIMULATOR_COMMAND_FIELD_NUMBER: _ClassVar[int]
    SIMULATOR_RECEIPT_FIELD_NUMBER: _ClassVar[int]
    FAILURE_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_BATCH_FIELD_NUMBER: _ClassVar[int]
    contract_version: str
    world_query: HomewalkWorldQuery
    world_read: HomewalkWorldRead
    episode_query: HomewalkEpisodeQuery
    episode_read: HomewalkEpisodeRead
    procedure_candidate: HomewalkProcedureCandidate
    procedure_validation: HomewalkProcedureValidation
    procedure_activation: HomewalkProcedureActivation
    procedure_read: HomewalkProcedureRead
    applicability_query: HomewalkApplicabilityQuery
    applicability_read: HomewalkApplicabilityRead
    simulator_command: HomewalkSimulatorCommand
    simulator_receipt: HomewalkSimulatorReceipt
    failure: _homewalk_demo_pb2.HomewalkFailure
    candidate_batch: HomewalkCandidateBatch
    def __init__(self, contract_version: _Optional[str] = ..., world_query: _Optional[_Union[HomewalkWorldQuery, _Mapping]] = ..., world_read: _Optional[_Union[HomewalkWorldRead, _Mapping]] = ..., episode_query: _Optional[_Union[HomewalkEpisodeQuery, _Mapping]] = ..., episode_read: _Optional[_Union[HomewalkEpisodeRead, _Mapping]] = ..., procedure_candidate: _Optional[_Union[HomewalkProcedureCandidate, _Mapping]] = ..., procedure_validation: _Optional[_Union[HomewalkProcedureValidation, _Mapping]] = ..., procedure_activation: _Optional[_Union[HomewalkProcedureActivation, _Mapping]] = ..., procedure_read: _Optional[_Union[HomewalkProcedureRead, _Mapping]] = ..., applicability_query: _Optional[_Union[HomewalkApplicabilityQuery, _Mapping]] = ..., applicability_read: _Optional[_Union[HomewalkApplicabilityRead, _Mapping]] = ..., simulator_command: _Optional[_Union[HomewalkSimulatorCommand, _Mapping]] = ..., simulator_receipt: _Optional[_Union[HomewalkSimulatorReceipt, _Mapping]] = ..., failure: _Optional[_Union[_homewalk_demo_pb2.HomewalkFailure, _Mapping]] = ..., candidate_batch: _Optional[_Union[HomewalkCandidateBatch, _Mapping]] = ...) -> None: ...

class HomewalkArtifactReference(_message.Message):
    __slots__ = ("kind", "artifact", "hash_profile")
    KIND_FIELD_NUMBER: _ClassVar[int]
    ARTIFACT_FIELD_NUMBER: _ClassVar[int]
    HASH_PROFILE_FIELD_NUMBER: _ClassVar[int]
    kind: HomewalkArtifactKind
    artifact: _common_pb2.ArtifactVersion
    hash_profile: HomewalkHashProfile
    def __init__(self, kind: _Optional[_Union[HomewalkArtifactKind, str]] = ..., artifact: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., hash_profile: _Optional[_Union[HomewalkHashProfile, str]] = ...) -> None: ...

class HomewalkWorldKey(_message.Message):
    __slots__ = ("subject_entity_id", "predicate", "scope", "projection_profile")
    SUBJECT_ENTITY_ID_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_PROFILE_FIELD_NUMBER: _ClassVar[int]
    subject_entity_id: bytes
    predicate: str
    scope: _common_pb2.Scope
    projection_profile: str
    def __init__(self, subject_entity_id: _Optional[bytes] = ..., predicate: _Optional[str] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., projection_profile: _Optional[str] = ...) -> None: ...

class HomewalkWorldQuery(_message.Message):
    __slots__ = ("query", "targets", "mode", "world_at", "recorded_as_of", "before_recorded_as_of", "max_items", "max_bytes", "freshness_profile", "include_unresolved")
    QUERY_FIELD_NUMBER: _ClassVar[int]
    TARGETS_FIELD_NUMBER: _ClassVar[int]
    MODE_FIELD_NUMBER: _ClassVar[int]
    WORLD_AT_FIELD_NUMBER: _ClassVar[int]
    RECORDED_AS_OF_FIELD_NUMBER: _ClassVar[int]
    BEFORE_RECORDED_AS_OF_FIELD_NUMBER: _ClassVar[int]
    MAX_ITEMS_FIELD_NUMBER: _ClassVar[int]
    MAX_BYTES_FIELD_NUMBER: _ClassVar[int]
    FRESHNESS_PROFILE_FIELD_NUMBER: _ClassVar[int]
    INCLUDE_UNRESOLVED_FIELD_NUMBER: _ClassVar[int]
    query: _memory_pb2.QueryMemoryRequest
    targets: _containers.RepeatedCompositeFieldContainer[HomewalkWorldKey]
    mode: HomewalkReadMode
    world_at: _timestamp_pb2.Timestamp
    recorded_as_of: _timestamp_pb2.Timestamp
    before_recorded_as_of: _timestamp_pb2.Timestamp
    max_items: int
    max_bytes: int
    freshness_profile: HomewalkArtifactReference
    include_unresolved: bool
    def __init__(self, query: _Optional[_Union[_memory_pb2.QueryMemoryRequest, _Mapping]] = ..., targets: _Optional[_Iterable[_Union[HomewalkWorldKey, _Mapping]]] = ..., mode: _Optional[_Union[HomewalkReadMode, str]] = ..., world_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., recorded_as_of: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., before_recorded_as_of: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., max_items: _Optional[int] = ..., max_bytes: _Optional[int] = ..., freshness_profile: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., include_unresolved: _Optional[bool] = ...) -> None: ...

class HomewalkObservationView(_message.Message):
    __slots__ = ("source", "observed_at", "evaluated_at", "age", "clock_uncertainty", "freshness_decision", "freshness_profile", "clock_qualification", "frame_qualification", "independent_root_sha256")
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_AT_FIELD_NUMBER: _ClassVar[int]
    EVALUATED_AT_FIELD_NUMBER: _ClassVar[int]
    AGE_FIELD_NUMBER: _ClassVar[int]
    CLOCK_UNCERTAINTY_FIELD_NUMBER: _ClassVar[int]
    FRESHNESS_DECISION_FIELD_NUMBER: _ClassVar[int]
    FRESHNESS_PROFILE_FIELD_NUMBER: _ClassVar[int]
    CLOCK_QUALIFICATION_FIELD_NUMBER: _ClassVar[int]
    FRAME_QUALIFICATION_FIELD_NUMBER: _ClassVar[int]
    INDEPENDENT_ROOT_SHA256_FIELD_NUMBER: _ClassVar[int]
    source: _homewalk_demo_pb2.HomewalkSourceSelection
    observed_at: _timestamp_pb2.Timestamp
    evaluated_at: _timestamp_pb2.Timestamp
    age: _duration_pb2.Duration
    clock_uncertainty: _duration_pb2.Duration
    freshness_decision: _common_pb2.Decision
    freshness_profile: HomewalkArtifactReference
    clock_qualification: HomewalkArtifactReference
    frame_qualification: HomewalkArtifactReference
    independent_root_sha256: bytes
    def __init__(self, source: _Optional[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]] = ..., observed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., evaluated_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., age: _Optional[_Union[datetime.timedelta, _duration_pb2.Duration, _Mapping]] = ..., clock_uncertainty: _Optional[_Union[datetime.timedelta, _duration_pb2.Duration, _Mapping]] = ..., freshness_decision: _Optional[_Union[_common_pb2.Decision, str]] = ..., freshness_profile: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., clock_qualification: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., frame_qualification: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., independent_root_sha256: _Optional[bytes] = ...) -> None: ...

class HomewalkWorldItem(_message.Message):
    __slots__ = ("key", "belief", "history_id", "projection_revision", "recorded_at", "observations", "identity_alternative_ids")
    KEY_FIELD_NUMBER: _ClassVar[int]
    BELIEF_FIELD_NUMBER: _ClassVar[int]
    HISTORY_ID_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_REVISION_FIELD_NUMBER: _ClassVar[int]
    RECORDED_AT_FIELD_NUMBER: _ClassVar[int]
    OBSERVATIONS_FIELD_NUMBER: _ClassVar[int]
    IDENTITY_ALTERNATIVE_IDS_FIELD_NUMBER: _ClassVar[int]
    key: HomewalkWorldKey
    belief: _memory_pb2.Belief
    history_id: bytes
    projection_revision: int
    recorded_at: _timestamp_pb2.Timestamp
    observations: _containers.RepeatedCompositeFieldContainer[HomewalkObservationView]
    identity_alternative_ids: _containers.RepeatedScalarFieldContainer[bytes]
    def __init__(self, key: _Optional[_Union[HomewalkWorldKey, _Mapping]] = ..., belief: _Optional[_Union[_memory_pb2.Belief, _Mapping]] = ..., history_id: _Optional[bytes] = ..., projection_revision: _Optional[int] = ..., recorded_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., observations: _Optional[_Iterable[_Union[HomewalkObservationView, _Mapping]]] = ..., identity_alternative_ids: _Optional[_Iterable[bytes]] = ...) -> None: ...

class HomewalkWorldRead(_message.Message):
    __slots__ = ("request_sha256", "scope", "read_at", "items", "before_items", "snapshot_sha256", "projection", "compilation")
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    READ_AT_FIELD_NUMBER: _ClassVar[int]
    ITEMS_FIELD_NUMBER: _ClassVar[int]
    BEFORE_ITEMS_FIELD_NUMBER: _ClassVar[int]
    SNAPSHOT_SHA256_FIELD_NUMBER: _ClassVar[int]
    PROJECTION_FIELD_NUMBER: _ClassVar[int]
    COMPILATION_FIELD_NUMBER: _ClassVar[int]
    request_sha256: bytes
    scope: _common_pb2.Scope
    read_at: _timestamp_pb2.Timestamp
    items: _containers.RepeatedCompositeFieldContainer[HomewalkWorldItem]
    before_items: _containers.RepeatedCompositeFieldContainer[HomewalkWorldItem]
    snapshot_sha256: bytes
    projection: HomewalkArtifactReference
    compilation: HomewalkCompilation
    def __init__(self, request_sha256: _Optional[bytes] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., read_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., items: _Optional[_Iterable[_Union[HomewalkWorldItem, _Mapping]]] = ..., before_items: _Optional[_Iterable[_Union[HomewalkWorldItem, _Mapping]]] = ..., snapshot_sha256: _Optional[bytes] = ..., projection: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., compilation: _Optional[_Union[HomewalkCompilation, _Mapping]] = ...) -> None: ...

class HomewalkCompilation(_message.Message):
    __slots__ = ("views", "compiler", "expires_at")
    VIEWS_FIELD_NUMBER: _ClassVar[int]
    COMPILER_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    views: _containers.RepeatedCompositeFieldContainer[_memory_pb2.CompiledView]
    compiler: _common_pb2.ArtifactVersion
    expires_at: _timestamp_pb2.Timestamp
    def __init__(self, views: _Optional[_Iterable[_Union[_memory_pb2.CompiledView, _Mapping]]] = ..., compiler: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class HomewalkEpisodeQuery(_message.Message):
    __slots__ = ("episode_id",)
    EPISODE_ID_FIELD_NUMBER: _ClassVar[int]
    episode_id: bytes
    def __init__(self, episode_id: _Optional[bytes] = ...) -> None: ...

class HomewalkEpisodeStep(_message.Message):
    __slots__ = ("proposal_id", "decision_id", "execution_id", "outcome_id", "termination", "effect_verdict", "observations", "assessment_event_id", "assessment_revision", "failure", "recovery_candidate_ids")
    PROPOSAL_ID_FIELD_NUMBER: _ClassVar[int]
    DECISION_ID_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    OUTCOME_ID_FIELD_NUMBER: _ClassVar[int]
    TERMINATION_FIELD_NUMBER: _ClassVar[int]
    EFFECT_VERDICT_FIELD_NUMBER: _ClassVar[int]
    OBSERVATIONS_FIELD_NUMBER: _ClassVar[int]
    ASSESSMENT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    ASSESSMENT_REVISION_FIELD_NUMBER: _ClassVar[int]
    FAILURE_FIELD_NUMBER: _ClassVar[int]
    RECOVERY_CANDIDATE_IDS_FIELD_NUMBER: _ClassVar[int]
    proposal_id: bytes
    decision_id: bytes
    execution_id: bytes
    outcome_id: bytes
    termination: _authorization_pb2.ActionOutcomeStatus
    effect_verdict: HomewalkEffectVerdict
    observations: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    assessment_event_id: bytes
    assessment_revision: int
    failure: _homewalk_demo_pb2.HomewalkFailure
    recovery_candidate_ids: _containers.RepeatedScalarFieldContainer[bytes]
    def __init__(self, proposal_id: _Optional[bytes] = ..., decision_id: _Optional[bytes] = ..., execution_id: _Optional[bytes] = ..., outcome_id: _Optional[bytes] = ..., termination: _Optional[_Union[_authorization_pb2.ActionOutcomeStatus, str]] = ..., effect_verdict: _Optional[_Union[HomewalkEffectVerdict, str]] = ..., observations: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., assessment_event_id: _Optional[bytes] = ..., assessment_revision: _Optional[int] = ..., failure: _Optional[_Union[_homewalk_demo_pb2.HomewalkFailure, _Mapping]] = ..., recovery_candidate_ids: _Optional[_Iterable[bytes]] = ...) -> None: ...

class HomewalkEpisodeRead(_message.Message):
    __slots__ = ("episode_id", "task_id", "planner_session_id", "scope", "goal", "entity_ids", "initial_observations", "memory_snapshot_sha256", "retrieved_item_ids", "planner_artifacts", "steps", "unfinished_commitment_ids", "revision")
    EPISODE_ID_FIELD_NUMBER: _ClassVar[int]
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    PLANNER_SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    GOAL_FIELD_NUMBER: _ClassVar[int]
    ENTITY_IDS_FIELD_NUMBER: _ClassVar[int]
    INITIAL_OBSERVATIONS_FIELD_NUMBER: _ClassVar[int]
    MEMORY_SNAPSHOT_SHA256_FIELD_NUMBER: _ClassVar[int]
    RETRIEVED_ITEM_IDS_FIELD_NUMBER: _ClassVar[int]
    PLANNER_ARTIFACTS_FIELD_NUMBER: _ClassVar[int]
    STEPS_FIELD_NUMBER: _ClassVar[int]
    UNFINISHED_COMMITMENT_IDS_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    episode_id: bytes
    task_id: bytes
    planner_session_id: bytes
    scope: _common_pb2.Scope
    goal: str
    entity_ids: _containers.RepeatedScalarFieldContainer[bytes]
    initial_observations: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    memory_snapshot_sha256: _containers.RepeatedScalarFieldContainer[bytes]
    retrieved_item_ids: _containers.RepeatedScalarFieldContainer[bytes]
    planner_artifacts: _containers.RepeatedCompositeFieldContainer[HomewalkArtifactReference]
    steps: _containers.RepeatedCompositeFieldContainer[HomewalkEpisodeStep]
    unfinished_commitment_ids: _containers.RepeatedScalarFieldContainer[bytes]
    revision: int
    def __init__(self, episode_id: _Optional[bytes] = ..., task_id: _Optional[bytes] = ..., planner_session_id: _Optional[bytes] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., goal: _Optional[str] = ..., entity_ids: _Optional[_Iterable[bytes]] = ..., initial_observations: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., memory_snapshot_sha256: _Optional[_Iterable[bytes]] = ..., retrieved_item_ids: _Optional[_Iterable[bytes]] = ..., planner_artifacts: _Optional[_Iterable[_Union[HomewalkArtifactReference, _Mapping]]] = ..., steps: _Optional[_Iterable[_Union[HomewalkEpisodeStep, _Mapping]]] = ..., unfinished_commitment_ids: _Optional[_Iterable[bytes]] = ..., revision: _Optional[int] = ...) -> None: ...

class HomewalkProcedureCandidate(_message.Message):
    __slots__ = ("candidate_id", "source", "source_episode_id", "source_outcome_ids", "source_evidence")
    CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EPISODE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_OUTCOME_IDS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    candidate_id: bytes
    source: HomewalkArtifactReference
    source_episode_id: bytes
    source_outcome_ids: _containers.RepeatedScalarFieldContainer[bytes]
    source_evidence: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    def __init__(self, candidate_id: _Optional[bytes] = ..., source: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., source_episode_id: _Optional[bytes] = ..., source_outcome_ids: _Optional[_Iterable[bytes]] = ..., source_evidence: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ...) -> None: ...

class HomewalkSimulationTarget(_message.Message):
    __slots__ = ("adapter_version", "procedure", "binding", "robot_manifest", "scene", "runtime", "recovery_profile", "robot_id", "provenance")
    ADAPTER_VERSION_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_FIELD_NUMBER: _ClassVar[int]
    BINDING_FIELD_NUMBER: _ClassVar[int]
    ROBOT_MANIFEST_FIELD_NUMBER: _ClassVar[int]
    SCENE_FIELD_NUMBER: _ClassVar[int]
    RUNTIME_FIELD_NUMBER: _ClassVar[int]
    RECOVERY_PROFILE_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PROVENANCE_FIELD_NUMBER: _ClassVar[int]
    adapter_version: str
    procedure: HomewalkArtifactReference
    binding: HomewalkArtifactReference
    robot_manifest: HomewalkArtifactReference
    scene: HomewalkArtifactReference
    runtime: HomewalkArtifactReference
    recovery_profile: HomewalkArtifactReference
    robot_id: bytes
    provenance: str
    def __init__(self, adapter_version: _Optional[str] = ..., procedure: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., binding: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., robot_manifest: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., scene: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., runtime: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., recovery_profile: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., robot_id: _Optional[bytes] = ..., provenance: _Optional[str] = ...) -> None: ...

class HomewalkProcedureValidation(_message.Message):
    __slots__ = ("candidate_id", "source", "target", "execution_id", "outcome_id", "independent_observations", "effect_verdict", "failures", "evaluated_at")
    CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    TARGET_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    OUTCOME_ID_FIELD_NUMBER: _ClassVar[int]
    INDEPENDENT_OBSERVATIONS_FIELD_NUMBER: _ClassVar[int]
    EFFECT_VERDICT_FIELD_NUMBER: _ClassVar[int]
    FAILURES_FIELD_NUMBER: _ClassVar[int]
    EVALUATED_AT_FIELD_NUMBER: _ClassVar[int]
    candidate_id: bytes
    source: HomewalkArtifactReference
    target: HomewalkSimulationTarget
    execution_id: bytes
    outcome_id: bytes
    independent_observations: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    effect_verdict: HomewalkEffectVerdict
    failures: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkFailure]
    evaluated_at: _timestamp_pb2.Timestamp
    def __init__(self, candidate_id: _Optional[bytes] = ..., source: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., target: _Optional[_Union[HomewalkSimulationTarget, _Mapping]] = ..., execution_id: _Optional[bytes] = ..., outcome_id: _Optional[bytes] = ..., independent_observations: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., effect_verdict: _Optional[_Union[HomewalkEffectVerdict, str]] = ..., failures: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkFailure, _Mapping]]] = ..., evaluated_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class HomewalkProcedureActivation(_message.Message):
    __slots__ = ("candidate_id", "source", "validation_event_id", "approval_event_id", "simulation_scope", "recovery_profile")
    CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    VALIDATION_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    APPROVAL_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    SIMULATION_SCOPE_FIELD_NUMBER: _ClassVar[int]
    RECOVERY_PROFILE_FIELD_NUMBER: _ClassVar[int]
    candidate_id: bytes
    source: HomewalkArtifactReference
    validation_event_id: bytes
    approval_event_id: bytes
    simulation_scope: _common_pb2.Scope
    recovery_profile: HomewalkArtifactReference
    def __init__(self, candidate_id: _Optional[bytes] = ..., source: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., validation_event_id: _Optional[bytes] = ..., approval_event_id: _Optional[bytes] = ..., simulation_scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., recovery_profile: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ...) -> None: ...

class HomewalkProcedureRead(_message.Message):
    __slots__ = ("candidate_id", "source", "lifecycle", "validation_event_ids", "activation_event_ids", "invalidation_event_ids", "scope", "revision", "request_sha256")
    CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FIELD_NUMBER: _ClassVar[int]
    LIFECYCLE_FIELD_NUMBER: _ClassVar[int]
    VALIDATION_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    ACTIVATION_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    INVALIDATION_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    candidate_id: bytes
    source: HomewalkArtifactReference
    lifecycle: HomewalkProcedureLifecycle
    validation_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    activation_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    invalidation_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    scope: _common_pb2.Scope
    revision: int
    request_sha256: bytes
    def __init__(self, candidate_id: _Optional[bytes] = ..., source: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., lifecycle: _Optional[_Union[HomewalkProcedureLifecycle, str]] = ..., validation_event_ids: _Optional[_Iterable[bytes]] = ..., activation_event_ids: _Optional[_Iterable[bytes]] = ..., invalidation_event_ids: _Optional[_Iterable[bytes]] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., revision: _Optional[int] = ..., request_sha256: _Optional[bytes] = ...) -> None: ...

class HomewalkApplicabilityQuery(_message.Message):
    __slots__ = ("task_id", "memory_snapshot_sha256", "candidate_ids", "robot_manifest", "recovery_profile", "evaluated_at")
    TASK_ID_FIELD_NUMBER: _ClassVar[int]
    MEMORY_SNAPSHOT_SHA256_FIELD_NUMBER: _ClassVar[int]
    CANDIDATE_IDS_FIELD_NUMBER: _ClassVar[int]
    ROBOT_MANIFEST_FIELD_NUMBER: _ClassVar[int]
    RECOVERY_PROFILE_FIELD_NUMBER: _ClassVar[int]
    EVALUATED_AT_FIELD_NUMBER: _ClassVar[int]
    task_id: bytes
    memory_snapshot_sha256: bytes
    candidate_ids: _containers.RepeatedScalarFieldContainer[bytes]
    robot_manifest: HomewalkArtifactReference
    recovery_profile: HomewalkArtifactReference
    evaluated_at: _timestamp_pb2.Timestamp
    def __init__(self, task_id: _Optional[bytes] = ..., memory_snapshot_sha256: _Optional[bytes] = ..., candidate_ids: _Optional[_Iterable[bytes]] = ..., robot_manifest: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., recovery_profile: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., evaluated_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class HomewalkApplicabilityRead(_message.Message):
    __slots__ = ("request_sha256", "procedures", "unmet_conditions", "decision", "expires_at")
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    PROCEDURES_FIELD_NUMBER: _ClassVar[int]
    UNMET_CONDITIONS_FIELD_NUMBER: _ClassVar[int]
    DECISION_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_AT_FIELD_NUMBER: _ClassVar[int]
    request_sha256: bytes
    procedures: _containers.RepeatedCompositeFieldContainer[HomewalkProcedureRead]
    unmet_conditions: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkFailure]
    decision: _common_pb2.Decision
    expires_at: _timestamp_pb2.Timestamp
    def __init__(self, request_sha256: _Optional[bytes] = ..., procedures: _Optional[_Iterable[_Union[HomewalkProcedureRead, _Mapping]]] = ..., unmet_conditions: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkFailure, _Mapping]]] = ..., decision: _Optional[_Union[_common_pb2.Decision, str]] = ..., expires_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class HomewalkBoundParameter(_message.Message):
    __slots__ = ("name", "value")
    NAME_FIELD_NUMBER: _ClassVar[int]
    VALUE_FIELD_NUMBER: _ClassVar[int]
    name: str
    value: _common_pb2.ScalarValue
    def __init__(self, name: _Optional[str] = ..., value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ...) -> None: ...

class HomewalkSimulatorCommand(_message.Message):
    __slots__ = ("operation", "execution_id", "command_sha256", "idempotency_key", "proposal_id", "decision_id", "target", "parameters", "deadline", "cancellation_id", "observation_cursor")
    OPERATION_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    COMMAND_SHA256_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    PROPOSAL_ID_FIELD_NUMBER: _ClassVar[int]
    DECISION_ID_FIELD_NUMBER: _ClassVar[int]
    TARGET_FIELD_NUMBER: _ClassVar[int]
    PARAMETERS_FIELD_NUMBER: _ClassVar[int]
    DEADLINE_FIELD_NUMBER: _ClassVar[int]
    CANCELLATION_ID_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_CURSOR_FIELD_NUMBER: _ClassVar[int]
    operation: HomewalkSimulatorOperation
    execution_id: bytes
    command_sha256: bytes
    idempotency_key: str
    proposal_id: bytes
    decision_id: bytes
    target: HomewalkSimulationTarget
    parameters: _containers.RepeatedCompositeFieldContainer[HomewalkBoundParameter]
    deadline: _timestamp_pb2.Timestamp
    cancellation_id: bytes
    observation_cursor: int
    def __init__(self, operation: _Optional[_Union[HomewalkSimulatorOperation, str]] = ..., execution_id: _Optional[bytes] = ..., command_sha256: _Optional[bytes] = ..., idempotency_key: _Optional[str] = ..., proposal_id: _Optional[bytes] = ..., decision_id: _Optional[bytes] = ..., target: _Optional[_Union[HomewalkSimulationTarget, _Mapping]] = ..., parameters: _Optional[_Iterable[_Union[HomewalkBoundParameter, _Mapping]]] = ..., deadline: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., cancellation_id: _Optional[bytes] = ..., observation_cursor: _Optional[int] = ...) -> None: ...

class HomewalkSimulatorReceipt(_message.Message):
    __slots__ = ("execution_id", "command_sha256", "phase", "termination", "effect_verdict", "observations", "observation_cursor", "cancellation_receipt_event_id", "outcome_id", "provenance", "failure", "receipt_revision")
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    COMMAND_SHA256_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    TERMINATION_FIELD_NUMBER: _ClassVar[int]
    EFFECT_VERDICT_FIELD_NUMBER: _ClassVar[int]
    OBSERVATIONS_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_CURSOR_FIELD_NUMBER: _ClassVar[int]
    CANCELLATION_RECEIPT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    OUTCOME_ID_FIELD_NUMBER: _ClassVar[int]
    PROVENANCE_FIELD_NUMBER: _ClassVar[int]
    FAILURE_FIELD_NUMBER: _ClassVar[int]
    RECEIPT_REVISION_FIELD_NUMBER: _ClassVar[int]
    execution_id: bytes
    command_sha256: bytes
    phase: HomewalkDispatchPhase
    termination: _authorization_pb2.ActionOutcomeStatus
    effect_verdict: HomewalkEffectVerdict
    observations: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    observation_cursor: int
    cancellation_receipt_event_id: bytes
    outcome_id: bytes
    provenance: str
    failure: _homewalk_demo_pb2.HomewalkFailure
    receipt_revision: int
    def __init__(self, execution_id: _Optional[bytes] = ..., command_sha256: _Optional[bytes] = ..., phase: _Optional[_Union[HomewalkDispatchPhase, str]] = ..., termination: _Optional[_Union[_authorization_pb2.ActionOutcomeStatus, str]] = ..., effect_verdict: _Optional[_Union[HomewalkEffectVerdict, str]] = ..., observations: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., observation_cursor: _Optional[int] = ..., cancellation_receipt_event_id: _Optional[bytes] = ..., outcome_id: _Optional[bytes] = ..., provenance: _Optional[str] = ..., failure: _Optional[_Union[_homewalk_demo_pb2.HomewalkFailure, _Mapping]] = ..., receipt_revision: _Optional[int] = ...) -> None: ...

class HomewalkWorldCandidate(_message.Message):
    __slots__ = ("external_candidate_id", "subject_external_id", "predicate", "external_entity_value", "canonical_value", "world_valid_time", "source_evidence", "clock_qualification", "frame_qualification", "quality_profile", "source_frame", "uncertainty_ppm")
    EXTERNAL_CANDIDATE_ID_FIELD_NUMBER: _ClassVar[int]
    SUBJECT_EXTERNAL_ID_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    EXTERNAL_ENTITY_VALUE_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_VALUE_FIELD_NUMBER: _ClassVar[int]
    WORLD_VALID_TIME_FIELD_NUMBER: _ClassVar[int]
    SOURCE_EVIDENCE_FIELD_NUMBER: _ClassVar[int]
    CLOCK_QUALIFICATION_FIELD_NUMBER: _ClassVar[int]
    FRAME_QUALIFICATION_FIELD_NUMBER: _ClassVar[int]
    QUALITY_PROFILE_FIELD_NUMBER: _ClassVar[int]
    SOURCE_FRAME_FIELD_NUMBER: _ClassVar[int]
    UNCERTAINTY_PPM_FIELD_NUMBER: _ClassVar[int]
    external_candidate_id: str
    subject_external_id: str
    predicate: str
    external_entity_value: str
    canonical_value: _common_pb2.ScalarValue
    world_valid_time: _common_pb2.TimeInterval
    source_evidence: _containers.RepeatedCompositeFieldContainer[_homewalk_demo_pb2.HomewalkSourceSelection]
    clock_qualification: HomewalkArtifactReference
    frame_qualification: HomewalkArtifactReference
    quality_profile: HomewalkArtifactReference
    source_frame: str
    uncertainty_ppm: int
    def __init__(self, external_candidate_id: _Optional[str] = ..., subject_external_id: _Optional[str] = ..., predicate: _Optional[str] = ..., external_entity_value: _Optional[str] = ..., canonical_value: _Optional[_Union[_common_pb2.ScalarValue, _Mapping]] = ..., world_valid_time: _Optional[_Union[_common_pb2.TimeInterval, _Mapping]] = ..., source_evidence: _Optional[_Iterable[_Union[_homewalk_demo_pb2.HomewalkSourceSelection, _Mapping]]] = ..., clock_qualification: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., frame_qualification: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., quality_profile: _Optional[_Union[HomewalkArtifactReference, _Mapping]] = ..., source_frame: _Optional[str] = ..., uncertainty_ppm: _Optional[int] = ...) -> None: ...

class HomewalkCandidateBatch(_message.Message):
    __slots__ = ("source_session_id", "source_package_sha256", "imported_revision", "candidates", "model_artifacts", "model_input_sha256")
    SOURCE_SESSION_ID_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PACKAGE_SHA256_FIELD_NUMBER: _ClassVar[int]
    IMPORTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    CANDIDATES_FIELD_NUMBER: _ClassVar[int]
    MODEL_ARTIFACTS_FIELD_NUMBER: _ClassVar[int]
    MODEL_INPUT_SHA256_FIELD_NUMBER: _ClassVar[int]
    source_session_id: str
    source_package_sha256: bytes
    imported_revision: int
    candidates: _containers.RepeatedCompositeFieldContainer[HomewalkWorldCandidate]
    model_artifacts: _containers.RepeatedCompositeFieldContainer[HomewalkArtifactReference]
    model_input_sha256: bytes
    def __init__(self, source_session_id: _Optional[str] = ..., source_package_sha256: _Optional[bytes] = ..., imported_revision: _Optional[int] = ..., candidates: _Optional[_Iterable[_Union[HomewalkWorldCandidate, _Mapping]]] = ..., model_artifacts: _Optional[_Iterable[_Union[HomewalkArtifactReference, _Mapping]]] = ..., model_input_sha256: _Optional[bytes] = ...) -> None: ...
