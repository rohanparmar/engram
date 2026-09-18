import datetime

from engram.v1 import authorization_pb2 as _authorization_pb2
from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import skill_ir_pb2 as _skill_ir_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class RunMode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    RUN_MODE_UNSPECIFIED: _ClassVar[RunMode]
    RUN_MODE_DETERMINISTIC: _ClassVar[RunMode]
    RUN_MODE_LIVE: _ClassVar[RunMode]
    RUN_MODE_REPLAY: _ClassVar[RunMode]

class SourceKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    SOURCE_KIND_UNSPECIFIED: _ClassVar[SourceKind]
    SOURCE_KIND_AUTHORED: _ClassVar[SourceKind]
    SOURCE_KIND_GENERATED: _ClassVar[SourceKind]
    SOURCE_KIND_MIXED_DECLARED: _ClassVar[SourceKind]

class ProcessRole(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    PROCESS_ROLE_UNSPECIFIED: _ClassVar[ProcessRole]
    PROCESS_ROLE_OPERATOR: _ClassVar[ProcessRole]
    PROCESS_ROLE_SUPERVISOR: _ClassVar[ProcessRole]
    PROCESS_ROLE_WORKER: _ClassVar[ProcessRole]
    PROCESS_ROLE_DRIVER: _ClassVar[ProcessRole]
    PROCESS_ROLE_VERIFIER: _ClassVar[ProcessRole]
    PROCESS_ROLE_PRESENTATION: _ClassVar[ProcessRole]
    PROCESS_ROLE_EVALUATOR: _ClassVar[ProcessRole]

class MissionPhase(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    MISSION_PHASE_UNSPECIFIED: _ClassVar[MissionPhase]
    MISSION_PHASE_CREATED: _ClassVar[MissionPhase]
    MISSION_PHASE_PLANNING: _ClassVar[MissionPhase]
    MISSION_PHASE_READY: _ClassVar[MissionPhase]
    MISSION_PHASE_RUNNING: _ClassVar[MissionPhase]
    MISSION_PHASE_VERIFYING: _ClassVar[MissionPhase]
    MISSION_PHASE_COMPLETE: _ClassVar[MissionPhase]
    MISSION_PHASE_PAUSED: _ClassVar[MissionPhase]
    MISSION_PHASE_RECOVERING: _ClassVar[MissionPhase]
    MISSION_PHASE_BLOCKED: _ClassVar[MissionPhase]
    MISSION_PHASE_FAILED: _ClassVar[MissionPhase]

class TaskState(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    TASK_STATE_UNSPECIFIED: _ClassVar[TaskState]
    TASK_STATE_BLOCKED: _ClassVar[TaskState]
    TASK_STATE_READY: _ClassVar[TaskState]
    TASK_STATE_RESERVED: _ClassVar[TaskState]
    TASK_STATE_RUNNING: _ClassVar[TaskState]
    TASK_STATE_VERIFYING: _ClassVar[TaskState]
    TASK_STATE_VERIFIED: _ClassVar[TaskState]
    TASK_STATE_NEEDS_REPLAN: _ClassVar[TaskState]
    TASK_STATE_FAILED: _ClassVar[TaskState]
    TASK_STATE_OUTCOME_UNKNOWN: _ClassVar[TaskState]
    TASK_STATE_TRANSFERRING: _ClassVar[TaskState]
    TASK_STATE_CANCELLED: _ClassVar[TaskState]

class WorkerLifecycle(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    WORKER_LIFECYCLE_UNSPECIFIED: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_ACTIVE: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_DERATED: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_SERVICE_REQUIRED: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_SERVICING: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_REQUALIFYING: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_RETIRED: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_HOLD: _ClassVar[WorkerLifecycle]
    WORKER_LIFECYCLE_PARKED_REPLACEMENT: _ClassVar[WorkerLifecycle]

class ErrorCode(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ERROR_CODE_UNSPECIFIED: _ClassVar[ErrorCode]
    ERROR_CODE_INVALID_ARGUMENT: _ClassVar[ErrorCode]
    ERROR_CODE_SCOPE_DENIED: _ClassVar[ErrorCode]
    ERROR_CODE_STALE_REVISION: _ClassVar[ErrorCode]
    ERROR_CODE_RESOURCE_BUSY: _ClassVar[ErrorCode]
    ERROR_CODE_CAPABILITY_MISMATCH: _ClassVar[ErrorCode]
    ERROR_CODE_ENERGY_INFEASIBLE: _ClassVar[ErrorCode]
    ERROR_CODE_HEALTH_INELIGIBLE: _ClassVar[ErrorCode]
    ERROR_CODE_EVIDENCE_UNAVAILABLE: _ClassVar[ErrorCode]
    ERROR_CODE_STALE_OBSERVATION: _ClassVar[ErrorCode]
    ERROR_CODE_UNKNOWN_EFFECT: _ClassVar[ErrorCode]
    ERROR_CODE_UNSUPPORTED_PROFILE: _ClassVar[ErrorCode]
    ERROR_CODE_DEPENDENCY_FAILED: _ClassVar[ErrorCode]
    ERROR_CODE_RATE_LIMITED: _ClassVar[ErrorCode]
    ERROR_CODE_MODEL_UNAVAILABLE: _ClassVar[ErrorCode]
    ERROR_CODE_BUDGET_EXHAUSTED: _ClassVar[ErrorCode]
    ERROR_CODE_IDEMPOTENCY_CONFLICT: _ClassVar[ErrorCode]
    ERROR_CODE_ASSET_MISSING: _ClassVar[ErrorCode]
    ERROR_CODE_PHYSICS_UNAVAILABLE: _ClassVar[ErrorCode]

class AdapterPhase(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    ADAPTER_PHASE_UNSPECIFIED: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_ACCEPTED: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_STARTED: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_CHECKPOINTED: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_STOP_REQUESTED: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_STOPPED: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_COMPLETED: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_UNKNOWN: _ClassVar[AdapterPhase]
    ADAPTER_PHASE_FAILED: _ClassVar[AdapterPhase]

class EffectVerdict(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    EFFECT_VERDICT_UNSPECIFIED: _ClassVar[EffectVerdict]
    EFFECT_VERDICT_VERIFIED: _ClassVar[EffectVerdict]
    EFFECT_VERDICT_FAILED: _ClassVar[EffectVerdict]
    EFFECT_VERDICT_UNKNOWN: _ClassVar[EffectVerdict]

class GatewayGenerationPhase(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    GATEWAY_GENERATION_PHASE_UNSPECIFIED: _ClassVar[GatewayGenerationPhase]
    GATEWAY_GENERATION_PHASE_BEGIN: _ClassVar[GatewayGenerationPhase]
    GATEWAY_GENERATION_PHASE_ACTIVATE: _ClassVar[GatewayGenerationPhase]

class GatewayRestorePhase(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    GATEWAY_RESTORE_PHASE_UNSPECIFIED: _ClassVar[GatewayRestorePhase]
    GATEWAY_RESTORE_PHASE_PREPARE: _ClassVar[GatewayRestorePhase]
    GATEWAY_RESTORE_PHASE_ACTIVATE: _ClassVar[GatewayRestorePhase]

class CommandDeliveryState(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    COMMAND_DELIVERY_STATE_UNSPECIFIED: _ClassVar[CommandDeliveryState]
    COMMAND_DELIVERY_STATE_PENDING: _ClassVar[CommandDeliveryState]
    COMMAND_DELIVERY_STATE_DISPATCHED: _ClassVar[CommandDeliveryState]
    COMMAND_DELIVERY_STATE_ACKNOWLEDGED: _ClassVar[CommandDeliveryState]
    COMMAND_DELIVERY_STATE_UNKNOWN: _ClassVar[CommandDeliveryState]
RUN_MODE_UNSPECIFIED: RunMode
RUN_MODE_DETERMINISTIC: RunMode
RUN_MODE_LIVE: RunMode
RUN_MODE_REPLAY: RunMode
SOURCE_KIND_UNSPECIFIED: SourceKind
SOURCE_KIND_AUTHORED: SourceKind
SOURCE_KIND_GENERATED: SourceKind
SOURCE_KIND_MIXED_DECLARED: SourceKind
PROCESS_ROLE_UNSPECIFIED: ProcessRole
PROCESS_ROLE_OPERATOR: ProcessRole
PROCESS_ROLE_SUPERVISOR: ProcessRole
PROCESS_ROLE_WORKER: ProcessRole
PROCESS_ROLE_DRIVER: ProcessRole
PROCESS_ROLE_VERIFIER: ProcessRole
PROCESS_ROLE_PRESENTATION: ProcessRole
PROCESS_ROLE_EVALUATOR: ProcessRole
MISSION_PHASE_UNSPECIFIED: MissionPhase
MISSION_PHASE_CREATED: MissionPhase
MISSION_PHASE_PLANNING: MissionPhase
MISSION_PHASE_READY: MissionPhase
MISSION_PHASE_RUNNING: MissionPhase
MISSION_PHASE_VERIFYING: MissionPhase
MISSION_PHASE_COMPLETE: MissionPhase
MISSION_PHASE_PAUSED: MissionPhase
MISSION_PHASE_RECOVERING: MissionPhase
MISSION_PHASE_BLOCKED: MissionPhase
MISSION_PHASE_FAILED: MissionPhase
TASK_STATE_UNSPECIFIED: TaskState
TASK_STATE_BLOCKED: TaskState
TASK_STATE_READY: TaskState
TASK_STATE_RESERVED: TaskState
TASK_STATE_RUNNING: TaskState
TASK_STATE_VERIFYING: TaskState
TASK_STATE_VERIFIED: TaskState
TASK_STATE_NEEDS_REPLAN: TaskState
TASK_STATE_FAILED: TaskState
TASK_STATE_OUTCOME_UNKNOWN: TaskState
TASK_STATE_TRANSFERRING: TaskState
TASK_STATE_CANCELLED: TaskState
WORKER_LIFECYCLE_UNSPECIFIED: WorkerLifecycle
WORKER_LIFECYCLE_ACTIVE: WorkerLifecycle
WORKER_LIFECYCLE_DERATED: WorkerLifecycle
WORKER_LIFECYCLE_SERVICE_REQUIRED: WorkerLifecycle
WORKER_LIFECYCLE_SERVICING: WorkerLifecycle
WORKER_LIFECYCLE_REQUALIFYING: WorkerLifecycle
WORKER_LIFECYCLE_RETIRED: WorkerLifecycle
WORKER_LIFECYCLE_HOLD: WorkerLifecycle
WORKER_LIFECYCLE_PARKED_REPLACEMENT: WorkerLifecycle
ERROR_CODE_UNSPECIFIED: ErrorCode
ERROR_CODE_INVALID_ARGUMENT: ErrorCode
ERROR_CODE_SCOPE_DENIED: ErrorCode
ERROR_CODE_STALE_REVISION: ErrorCode
ERROR_CODE_RESOURCE_BUSY: ErrorCode
ERROR_CODE_CAPABILITY_MISMATCH: ErrorCode
ERROR_CODE_ENERGY_INFEASIBLE: ErrorCode
ERROR_CODE_HEALTH_INELIGIBLE: ErrorCode
ERROR_CODE_EVIDENCE_UNAVAILABLE: ErrorCode
ERROR_CODE_STALE_OBSERVATION: ErrorCode
ERROR_CODE_UNKNOWN_EFFECT: ErrorCode
ERROR_CODE_UNSUPPORTED_PROFILE: ErrorCode
ERROR_CODE_DEPENDENCY_FAILED: ErrorCode
ERROR_CODE_RATE_LIMITED: ErrorCode
ERROR_CODE_MODEL_UNAVAILABLE: ErrorCode
ERROR_CODE_BUDGET_EXHAUSTED: ErrorCode
ERROR_CODE_IDEMPOTENCY_CONFLICT: ErrorCode
ERROR_CODE_ASSET_MISSING: ErrorCode
ERROR_CODE_PHYSICS_UNAVAILABLE: ErrorCode
ADAPTER_PHASE_UNSPECIFIED: AdapterPhase
ADAPTER_PHASE_ACCEPTED: AdapterPhase
ADAPTER_PHASE_STARTED: AdapterPhase
ADAPTER_PHASE_CHECKPOINTED: AdapterPhase
ADAPTER_PHASE_STOP_REQUESTED: AdapterPhase
ADAPTER_PHASE_STOPPED: AdapterPhase
ADAPTER_PHASE_COMPLETED: AdapterPhase
ADAPTER_PHASE_UNKNOWN: AdapterPhase
ADAPTER_PHASE_FAILED: AdapterPhase
EFFECT_VERDICT_UNSPECIFIED: EffectVerdict
EFFECT_VERDICT_VERIFIED: EffectVerdict
EFFECT_VERDICT_FAILED: EffectVerdict
EFFECT_VERDICT_UNKNOWN: EffectVerdict
GATEWAY_GENERATION_PHASE_UNSPECIFIED: GatewayGenerationPhase
GATEWAY_GENERATION_PHASE_BEGIN: GatewayGenerationPhase
GATEWAY_GENERATION_PHASE_ACTIVATE: GatewayGenerationPhase
GATEWAY_RESTORE_PHASE_UNSPECIFIED: GatewayRestorePhase
GATEWAY_RESTORE_PHASE_PREPARE: GatewayRestorePhase
GATEWAY_RESTORE_PHASE_ACTIVATE: GatewayRestorePhase
COMMAND_DELIVERY_STATE_UNSPECIFIED: CommandDeliveryState
COMMAND_DELIVERY_STATE_PENDING: CommandDeliveryState
COMMAND_DELIVERY_STATE_DISPATCHED: CommandDeliveryState
COMMAND_DELIVERY_STATE_ACKNOWLEDGED: CommandDeliveryState
COMMAND_DELIVERY_STATE_UNKNOWN: CommandDeliveryState

class Error(_message.Message):
    __slots__ = ("code", "retryable", "correlation_id", "reason")
    CODE_FIELD_NUMBER: _ClassVar[int]
    RETRYABLE_FIELD_NUMBER: _ClassVar[int]
    CORRELATION_ID_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    code: ErrorCode
    retryable: bool
    correlation_id: bytes
    reason: str
    def __init__(self, code: _Optional[_Union[ErrorCode, str]] = ..., retryable: _Optional[bool] = ..., correlation_id: _Optional[bytes] = ..., reason: _Optional[str] = ...) -> None: ...

class Pose(_message.Message):
    __slots__ = ("x_m", "y_m", "z_m", "qx", "qy", "qz", "qw")
    X_M_FIELD_NUMBER: _ClassVar[int]
    Y_M_FIELD_NUMBER: _ClassVar[int]
    Z_M_FIELD_NUMBER: _ClassVar[int]
    QX_FIELD_NUMBER: _ClassVar[int]
    QY_FIELD_NUMBER: _ClassVar[int]
    QZ_FIELD_NUMBER: _ClassVar[int]
    QW_FIELD_NUMBER: _ClassVar[int]
    x_m: float
    y_m: float
    z_m: float
    qx: float
    qy: float
    qz: float
    qw: float
    def __init__(self, x_m: _Optional[float] = ..., y_m: _Optional[float] = ..., z_m: _Optional[float] = ..., qx: _Optional[float] = ..., qy: _Optional[float] = ..., qz: _Optional[float] = ..., qw: _Optional[float] = ...) -> None: ...

class SimulationTime(_message.Message):
    __slots__ = ("run_id", "epoch", "tick", "dt_numerator", "dt_denominator")
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    EPOCH_FIELD_NUMBER: _ClassVar[int]
    TICK_FIELD_NUMBER: _ClassVar[int]
    DT_NUMERATOR_FIELD_NUMBER: _ClassVar[int]
    DT_DENOMINATOR_FIELD_NUMBER: _ClassVar[int]
    run_id: bytes
    epoch: int
    tick: int
    dt_numerator: int
    dt_denominator: int
    def __init__(self, run_id: _Optional[bytes] = ..., epoch: _Optional[int] = ..., tick: _Optional[int] = ..., dt_numerator: _Optional[int] = ..., dt_denominator: _Optional[int] = ...) -> None: ...

class AggregateRevision(_message.Message):
    __slots__ = ("aggregate", "revision")
    AGGREGATE_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    aggregate: str
    revision: int
    def __init__(self, aggregate: _Optional[str] = ..., revision: _Optional[int] = ...) -> None: ...

class Navigate(_message.Message):
    __slots__ = ("destination_zone",)
    DESTINATION_ZONE_FIELD_NUMBER: _ClassVar[int]
    destination_zone: str
    def __init__(self, destination_zone: _Optional[str] = ...) -> None: ...

class Park(_message.Message):
    __slots__ = ("parking_zone",)
    PARKING_ZONE_FIELD_NUMBER: _ClassVar[int]
    parking_zone: str
    def __init__(self, parking_zone: _Optional[str] = ...) -> None: ...

class Lift(_message.Message):
    __slots__ = ("target_name",)
    TARGET_NAME_FIELD_NUMBER: _ClassVar[int]
    target_name: str
    def __init__(self, target_name: _Optional[str] = ...) -> None: ...

class Pickup(_message.Message):
    __slots__ = ("part_name", "grasp_name")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    grasp_name: str
    def __init__(self, part_name: _Optional[str] = ..., grasp_name: _Optional[str] = ...) -> None: ...

class Place(_message.Message):
    __slots__ = ("part_name", "grasp_name", "destination_name")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    DESTINATION_NAME_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    grasp_name: str
    destination_name: str
    def __init__(self, part_name: _Optional[str] = ..., grasp_name: _Optional[str] = ..., destination_name: _Optional[str] = ...) -> None: ...

class CooperativePickup(_message.Message):
    __slots__ = ("part_name", "grasp_name", "partner_robot_id", "partner_grasp_name")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PARTNER_GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    grasp_name: str
    partner_robot_id: bytes
    partner_grasp_name: str
    def __init__(self, part_name: _Optional[str] = ..., grasp_name: _Optional[str] = ..., partner_robot_id: _Optional[bytes] = ..., partner_grasp_name: _Optional[str] = ...) -> None: ...

class CooperativePlace(_message.Message):
    __slots__ = ("part_name", "grasp_name", "partner_robot_id", "partner_grasp_name", "destination_name")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PARTNER_GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    DESTINATION_NAME_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    grasp_name: str
    partner_robot_id: bytes
    partner_grasp_name: str
    destination_name: str
    def __init__(self, part_name: _Optional[str] = ..., grasp_name: _Optional[str] = ..., partner_robot_id: _Optional[bytes] = ..., partner_grasp_name: _Optional[str] = ..., destination_name: _Optional[str] = ...) -> None: ...

class LoadedTransport(_message.Message):
    __slots__ = ("part_name", "grasp_name", "partner_robot_id", "partner_grasp_name", "destination_zone", "reverse")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PARTNER_GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    DESTINATION_ZONE_FIELD_NUMBER: _ClassVar[int]
    REVERSE_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    grasp_name: str
    partner_robot_id: bytes
    partner_grasp_name: str
    destination_zone: str
    reverse: bool
    def __init__(self, part_name: _Optional[str] = ..., grasp_name: _Optional[str] = ..., partner_robot_id: _Optional[bytes] = ..., partner_grasp_name: _Optional[str] = ..., destination_zone: _Optional[str] = ..., reverse: _Optional[bool] = ...) -> None: ...

class BatteryExchange(_message.Message):
    __slots__ = ("recipient_robot_id", "replacement_pack_name", "depleted_cradle_name")
    RECIPIENT_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    DEPLETED_CRADLE_NAME_FIELD_NUMBER: _ClassVar[int]
    recipient_robot_id: bytes
    replacement_pack_name: str
    depleted_cradle_name: str
    def __init__(self, recipient_robot_id: _Optional[bytes] = ..., replacement_pack_name: _Optional[str] = ..., depleted_cradle_name: _Optional[str] = ...) -> None: ...

class SkillRequest(_message.Message):
    __slots__ = ("navigate", "park", "lift", "pickup", "place", "cooperative_pickup", "cooperative_place", "loaded_transport", "battery_exchange", "inspect")
    NAVIGATE_FIELD_NUMBER: _ClassVar[int]
    PARK_FIELD_NUMBER: _ClassVar[int]
    LIFT_FIELD_NUMBER: _ClassVar[int]
    PICKUP_FIELD_NUMBER: _ClassVar[int]
    PLACE_FIELD_NUMBER: _ClassVar[int]
    COOPERATIVE_PICKUP_FIELD_NUMBER: _ClassVar[int]
    COOPERATIVE_PLACE_FIELD_NUMBER: _ClassVar[int]
    LOADED_TRANSPORT_FIELD_NUMBER: _ClassVar[int]
    BATTERY_EXCHANGE_FIELD_NUMBER: _ClassVar[int]
    INSPECT_FIELD_NUMBER: _ClassVar[int]
    navigate: Navigate
    park: Park
    lift: Lift
    pickup: Pickup
    place: Place
    cooperative_pickup: CooperativePickup
    cooperative_place: CooperativePlace
    loaded_transport: LoadedTransport
    battery_exchange: BatteryExchange
    inspect: Inspect
    def __init__(self, navigate: _Optional[_Union[Navigate, _Mapping]] = ..., park: _Optional[_Union[Park, _Mapping]] = ..., lift: _Optional[_Union[Lift, _Mapping]] = ..., pickup: _Optional[_Union[Pickup, _Mapping]] = ..., place: _Optional[_Union[Place, _Mapping]] = ..., cooperative_pickup: _Optional[_Union[CooperativePickup, _Mapping]] = ..., cooperative_place: _Optional[_Union[CooperativePlace, _Mapping]] = ..., loaded_transport: _Optional[_Union[LoadedTransport, _Mapping]] = ..., battery_exchange: _Optional[_Union[BatteryExchange, _Mapping]] = ..., inspect: _Optional[_Union[Inspect, _Mapping]] = ...) -> None: ...

class Inspect(_message.Message):
    __slots__ = ("assembly_name",)
    ASSEMBLY_NAME_FIELD_NUMBER: _ClassVar[int]
    assembly_name: str
    def __init__(self, assembly_name: _Optional[str] = ...) -> None: ...

class AssignmentIntent(_message.Message):
    __slots__ = ("task_name", "robot_id")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    robot_id: bytes
    def __init__(self, task_name: _Optional[str] = ..., robot_id: _Optional[bytes] = ...) -> None: ...

class SkillIntent(_message.Message):
    __slots__ = ("task_name", "robot_id", "request", "stage_name")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    REQUEST_FIELD_NUMBER: _ClassVar[int]
    STAGE_NAME_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    robot_id: bytes
    request: SkillRequest
    stage_name: str
    def __init__(self, task_name: _Optional[str] = ..., robot_id: _Optional[bytes] = ..., request: _Optional[_Union[SkillRequest, _Mapping]] = ..., stage_name: _Optional[str] = ...) -> None: ...

class CooperativeConsentIntent(_message.Message):
    __slots__ = ("task_name", "stage_name", "primary_robot_id", "partner_robot_id")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    STAGE_NAME_FIELD_NUMBER: _ClassVar[int]
    PRIMARY_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    stage_name: str
    primary_robot_id: bytes
    partner_robot_id: bytes
    def __init__(self, task_name: _Optional[str] = ..., stage_name: _Optional[str] = ..., primary_robot_id: _Optional[bytes] = ..., partner_robot_id: _Optional[bytes] = ...) -> None: ...

class CancelIntent(_message.Message):
    __slots__ = ("execution_id", "reason")
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    execution_id: bytes
    reason: str
    def __init__(self, execution_id: _Optional[bytes] = ..., reason: _Optional[str] = ...) -> None: ...

class WorkerIntent(_message.Message):
    __slots__ = ("schema_version", "mission_id", "idempotency_key", "expected_revisions", "assignment", "skill", "cancel", "cooperative_consent")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    MISSION_ID_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_REVISIONS_FIELD_NUMBER: _ClassVar[int]
    ASSIGNMENT_FIELD_NUMBER: _ClassVar[int]
    SKILL_FIELD_NUMBER: _ClassVar[int]
    CANCEL_FIELD_NUMBER: _ClassVar[int]
    COOPERATIVE_CONSENT_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    mission_id: bytes
    idempotency_key: str
    expected_revisions: _containers.RepeatedCompositeFieldContainer[AggregateRevision]
    assignment: AssignmentIntent
    skill: SkillIntent
    cancel: CancelIntent
    cooperative_consent: CooperativeConsentIntent
    def __init__(self, schema_version: _Optional[str] = ..., mission_id: _Optional[bytes] = ..., idempotency_key: _Optional[str] = ..., expected_revisions: _Optional[_Iterable[_Union[AggregateRevision, _Mapping]]] = ..., assignment: _Optional[_Union[AssignmentIntent, _Mapping]] = ..., skill: _Optional[_Union[SkillIntent, _Mapping]] = ..., cancel: _Optional[_Union[CancelIntent, _Mapping]] = ..., cooperative_consent: _Optional[_Union[CooperativeConsentIntent, _Mapping]] = ...) -> None: ...

class Scope(_message.Message):
    __slots__ = ("tenant_id", "site_id", "mission_id", "run_id", "purpose")
    TENANT_ID_FIELD_NUMBER: _ClassVar[int]
    SITE_ID_FIELD_NUMBER: _ClassVar[int]
    MISSION_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    PURPOSE_FIELD_NUMBER: _ClassVar[int]
    tenant_id: bytes
    site_id: bytes
    mission_id: bytes
    run_id: bytes
    purpose: str
    def __init__(self, tenant_id: _Optional[bytes] = ..., site_id: _Optional[bytes] = ..., mission_id: _Optional[bytes] = ..., run_id: _Optional[bytes] = ..., purpose: _Optional[str] = ...) -> None: ...

class Lease(_message.Message):
    __slots__ = ("lease_id", "gateway_boot_id", "coordinator_generation", "assignment_fence", "policy_epoch", "expires_monotonic_ns", "duration_ns", "resources")
    LEASE_ID_FIELD_NUMBER: _ClassVar[int]
    GATEWAY_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    COORDINATOR_GENERATION_FIELD_NUMBER: _ClassVar[int]
    ASSIGNMENT_FENCE_FIELD_NUMBER: _ClassVar[int]
    POLICY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_MONOTONIC_NS_FIELD_NUMBER: _ClassVar[int]
    DURATION_NS_FIELD_NUMBER: _ClassVar[int]
    RESOURCES_FIELD_NUMBER: _ClassVar[int]
    lease_id: bytes
    gateway_boot_id: bytes
    coordinator_generation: int
    assignment_fence: int
    policy_epoch: int
    expires_monotonic_ns: int
    duration_ns: int
    resources: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, lease_id: _Optional[bytes] = ..., gateway_boot_id: _Optional[bytes] = ..., coordinator_generation: _Optional[int] = ..., assignment_fence: _Optional[int] = ..., policy_epoch: _Optional[int] = ..., expires_monotonic_ns: _Optional[int] = ..., duration_ns: _Optional[int] = ..., resources: _Optional[_Iterable[str]] = ...) -> None: ...

class SkillCommand(_message.Message):
    __slots__ = ("schema_version", "scope", "execution_id", "decision_id", "robot_id", "run_epoch", "scene_sha256", "binding_sha256", "intent_sha256", "lease", "request", "max_duration_ticks", "max_speed_m_s", "evidence_class", "participants", "stage_name")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    DECISION_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_EPOCH_FIELD_NUMBER: _ClassVar[int]
    SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    BINDING_SHA256_FIELD_NUMBER: _ClassVar[int]
    INTENT_SHA256_FIELD_NUMBER: _ClassVar[int]
    LEASE_FIELD_NUMBER: _ClassVar[int]
    REQUEST_FIELD_NUMBER: _ClassVar[int]
    MAX_DURATION_TICKS_FIELD_NUMBER: _ClassVar[int]
    MAX_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_CLASS_FIELD_NUMBER: _ClassVar[int]
    PARTICIPANTS_FIELD_NUMBER: _ClassVar[int]
    STAGE_NAME_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    execution_id: bytes
    decision_id: bytes
    robot_id: bytes
    run_epoch: int
    scene_sha256: bytes
    binding_sha256: bytes
    intent_sha256: bytes
    lease: Lease
    request: SkillRequest
    max_duration_ticks: int
    max_speed_m_s: float
    evidence_class: str
    participants: _containers.RepeatedCompositeFieldContainer[SimulationParticipantAuthority]
    stage_name: str
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., execution_id: _Optional[bytes] = ..., decision_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., run_epoch: _Optional[int] = ..., scene_sha256: _Optional[bytes] = ..., binding_sha256: _Optional[bytes] = ..., intent_sha256: _Optional[bytes] = ..., lease: _Optional[_Union[Lease, _Mapping]] = ..., request: _Optional[_Union[SkillRequest, _Mapping]] = ..., max_duration_ticks: _Optional[int] = ..., max_speed_m_s: _Optional[float] = ..., evidence_class: _Optional[str] = ..., participants: _Optional[_Iterable[_Union[SimulationParticipantAuthority, _Mapping]]] = ..., stage_name: _Optional[str] = ...) -> None: ...

class Odometry(_message.Message):
    __slots__ = ("pose", "speed_m_s", "position_uncertainty_m", "yaw_rate_rad_s")
    POSE_FIELD_NUMBER: _ClassVar[int]
    SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    POSITION_UNCERTAINTY_M_FIELD_NUMBER: _ClassVar[int]
    YAW_RATE_RAD_S_FIELD_NUMBER: _ClassVar[int]
    pose: Pose
    speed_m_s: float
    position_uncertainty_m: float
    yaw_rate_rad_s: float
    def __init__(self, pose: _Optional[_Union[Pose, _Mapping]] = ..., speed_m_s: _Optional[float] = ..., position_uncertainty_m: _Optional[float] = ..., yaw_rate_rad_s: _Optional[float] = ...) -> None: ...

class Proximity(_message.Message):
    __slots__ = ("range_m", "max_range_m", "frame_name")
    RANGE_M_FIELD_NUMBER: _ClassVar[int]
    MAX_RANGE_M_FIELD_NUMBER: _ClassVar[int]
    FRAME_NAME_FIELD_NUMBER: _ClassVar[int]
    range_m: float
    max_range_m: float
    frame_name: str
    def __init__(self, range_m: _Optional[float] = ..., max_range_m: _Optional[float] = ..., frame_name: _Optional[str] = ...) -> None: ...

class JointReadings(_message.Message):
    __slots__ = ("joint_names", "positions", "velocities", "efforts")
    JOINT_NAMES_FIELD_NUMBER: _ClassVar[int]
    POSITIONS_FIELD_NUMBER: _ClassVar[int]
    VELOCITIES_FIELD_NUMBER: _ClassVar[int]
    EFFORTS_FIELD_NUMBER: _ClassVar[int]
    joint_names: _containers.RepeatedScalarFieldContainer[str]
    positions: _containers.RepeatedScalarFieldContainer[float]
    velocities: _containers.RepeatedScalarFieldContainer[float]
    efforts: _containers.RepeatedScalarFieldContainer[float]
    def __init__(self, joint_names: _Optional[_Iterable[str]] = ..., positions: _Optional[_Iterable[float]] = ..., velocities: _Optional[_Iterable[float]] = ..., efforts: _Optional[_Iterable[float]] = ...) -> None: ...

class ManipulationReadings(_message.Message):
    __slots__ = ("part_name", "grasp_name", "destination_name", "tool_pose", "part_pose", "position_error_m", "orientation_error_rad", "relative_speed_m_s", "part_speed_m_s", "tool_contact_force_n", "support_force_n", "support_name", "grasp_connector_active", "grasp_connector_binding_valid", "grasp_connector_force_n", "support_connector_active", "support_connector_binding_valid", "support_position_error_m", "support_orientation_error_rad", "support_contact_force_n", "support_relative_speed_m_s", "support_relative_angular_speed_rad_s", "support_observed", "support_latch_fault", "relative_angular_speed_rad_s", "part_angular_speed_rad_s", "additional_mates")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    DESTINATION_NAME_FIELD_NUMBER: _ClassVar[int]
    TOOL_POSE_FIELD_NUMBER: _ClassVar[int]
    PART_POSE_FIELD_NUMBER: _ClassVar[int]
    POSITION_ERROR_M_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_ERROR_RAD_FIELD_NUMBER: _ClassVar[int]
    RELATIVE_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    PART_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    TOOL_CONTACT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_CONNECTOR_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    GRASP_CONNECTOR_BINDING_VALID_FIELD_NUMBER: _ClassVar[int]
    GRASP_CONNECTOR_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_CONNECTOR_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_CONNECTOR_BINDING_VALID_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_POSITION_ERROR_M_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_ORIENTATION_ERROR_RAD_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_CONTACT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_RELATIVE_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_RELATIVE_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_OBSERVED_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_LATCH_FAULT_FIELD_NUMBER: _ClassVar[int]
    RELATIVE_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    PART_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    ADDITIONAL_MATES_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    grasp_name: str
    destination_name: str
    tool_pose: Pose
    part_pose: Pose
    position_error_m: float
    orientation_error_rad: float
    relative_speed_m_s: float
    part_speed_m_s: float
    tool_contact_force_n: float
    support_force_n: float
    support_name: str
    grasp_connector_active: bool
    grasp_connector_binding_valid: bool
    grasp_connector_force_n: float
    support_connector_active: bool
    support_connector_binding_valid: bool
    support_position_error_m: float
    support_orientation_error_rad: float
    support_contact_force_n: float
    support_relative_speed_m_s: float
    support_relative_angular_speed_rad_s: float
    support_observed: bool
    support_latch_fault: bool
    relative_angular_speed_rad_s: float
    part_angular_speed_rad_s: float
    additional_mates: _containers.RepeatedCompositeFieldContainer[AssemblyMateReadings]
    def __init__(self, part_name: _Optional[str] = ..., grasp_name: _Optional[str] = ..., destination_name: _Optional[str] = ..., tool_pose: _Optional[_Union[Pose, _Mapping]] = ..., part_pose: _Optional[_Union[Pose, _Mapping]] = ..., position_error_m: _Optional[float] = ..., orientation_error_rad: _Optional[float] = ..., relative_speed_m_s: _Optional[float] = ..., part_speed_m_s: _Optional[float] = ..., tool_contact_force_n: _Optional[float] = ..., support_force_n: _Optional[float] = ..., support_name: _Optional[str] = ..., grasp_connector_active: _Optional[bool] = ..., grasp_connector_binding_valid: _Optional[bool] = ..., grasp_connector_force_n: _Optional[float] = ..., support_connector_active: _Optional[bool] = ..., support_connector_binding_valid: _Optional[bool] = ..., support_position_error_m: _Optional[float] = ..., support_orientation_error_rad: _Optional[float] = ..., support_contact_force_n: _Optional[float] = ..., support_relative_speed_m_s: _Optional[float] = ..., support_relative_angular_speed_rad_s: _Optional[float] = ..., support_observed: _Optional[bool] = ..., support_latch_fault: _Optional[bool] = ..., relative_angular_speed_rad_s: _Optional[float] = ..., part_angular_speed_rad_s: _Optional[float] = ..., additional_mates: _Optional[_Iterable[_Union[AssemblyMateReadings, _Mapping]]] = ...) -> None: ...

class AssemblyMateReadings(_message.Message):
    __slots__ = ("mate_name", "connector_active", "connector_binding_valid", "position_error_m", "orientation_error_rad", "contact_force_n", "relative_speed_m_s", "relative_angular_speed_rad_s", "observed", "latch_fault")
    MATE_NAME_FIELD_NUMBER: _ClassVar[int]
    CONNECTOR_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    CONNECTOR_BINDING_VALID_FIELD_NUMBER: _ClassVar[int]
    POSITION_ERROR_M_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_ERROR_RAD_FIELD_NUMBER: _ClassVar[int]
    CONTACT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    RELATIVE_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    RELATIVE_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_FIELD_NUMBER: _ClassVar[int]
    LATCH_FAULT_FIELD_NUMBER: _ClassVar[int]
    mate_name: str
    connector_active: bool
    connector_binding_valid: bool
    position_error_m: float
    orientation_error_rad: float
    contact_force_n: float
    relative_speed_m_s: float
    relative_angular_speed_rad_s: float
    observed: bool
    latch_fault: bool
    def __init__(self, mate_name: _Optional[str] = ..., connector_active: _Optional[bool] = ..., connector_binding_valid: _Optional[bool] = ..., position_error_m: _Optional[float] = ..., orientation_error_rad: _Optional[float] = ..., contact_force_n: _Optional[float] = ..., relative_speed_m_s: _Optional[float] = ..., relative_angular_speed_rad_s: _Optional[float] = ..., observed: _Optional[bool] = ..., latch_fault: _Optional[bool] = ...) -> None: ...

class RobotObservation(_message.Message):
    __slots__ = ("schema_version", "scope", "observation_id", "execution_id", "robot_id", "sensor_name", "sample_time", "source_profile_sha256", "available", "valid_for_ticks", "evidence_sha256", "evidence_class", "odometry", "proximity", "joints", "manipulation", "battery_service", "construction_inspection", "carrier")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_ID_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    SENSOR_NAME_FIELD_NUMBER: _ClassVar[int]
    SAMPLE_TIME_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    AVAILABLE_FIELD_NUMBER: _ClassVar[int]
    VALID_FOR_TICKS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_SHA256_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_CLASS_FIELD_NUMBER: _ClassVar[int]
    ODOMETRY_FIELD_NUMBER: _ClassVar[int]
    PROXIMITY_FIELD_NUMBER: _ClassVar[int]
    JOINTS_FIELD_NUMBER: _ClassVar[int]
    MANIPULATION_FIELD_NUMBER: _ClassVar[int]
    BATTERY_SERVICE_FIELD_NUMBER: _ClassVar[int]
    CONSTRUCTION_INSPECTION_FIELD_NUMBER: _ClassVar[int]
    CARRIER_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    observation_id: bytes
    execution_id: bytes
    robot_id: bytes
    sensor_name: str
    sample_time: SimulationTime
    source_profile_sha256: bytes
    available: bool
    valid_for_ticks: int
    evidence_sha256: bytes
    evidence_class: str
    odometry: Odometry
    proximity: Proximity
    joints: JointReadings
    manipulation: ManipulationReadings
    battery_service: BatteryServiceReadings
    construction_inspection: ConstructionInspectionReadings
    carrier: CarrierReadings
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., observation_id: _Optional[bytes] = ..., execution_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., sensor_name: _Optional[str] = ..., sample_time: _Optional[_Union[SimulationTime, _Mapping]] = ..., source_profile_sha256: _Optional[bytes] = ..., available: _Optional[bool] = ..., valid_for_ticks: _Optional[int] = ..., evidence_sha256: _Optional[bytes] = ..., evidence_class: _Optional[str] = ..., odometry: _Optional[_Union[Odometry, _Mapping]] = ..., proximity: _Optional[_Union[Proximity, _Mapping]] = ..., joints: _Optional[_Union[JointReadings, _Mapping]] = ..., manipulation: _Optional[_Union[ManipulationReadings, _Mapping]] = ..., battery_service: _Optional[_Union[BatteryServiceReadings, _Mapping]] = ..., construction_inspection: _Optional[_Union[ConstructionInspectionReadings, _Mapping]] = ..., carrier: _Optional[_Union[CarrierReadings, _Mapping]] = ...) -> None: ...

class CarrierReadings(_message.Message):
    __slots__ = ("part_name", "support_target_name", "part_pose", "support_pose", "fork_contact_force_n", "lift_load_n", "relative_speed_m_s", "relative_angular_speed_rad_s", "carrier_speed_m_s", "carrier_yaw_rate_rad_s")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_TARGET_NAME_FIELD_NUMBER: _ClassVar[int]
    PART_POSE_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_POSE_FIELD_NUMBER: _ClassVar[int]
    FORK_CONTACT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    LIFT_LOAD_N_FIELD_NUMBER: _ClassVar[int]
    RELATIVE_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    RELATIVE_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    CARRIER_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    CARRIER_YAW_RATE_RAD_S_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    support_target_name: str
    part_pose: Pose
    support_pose: Pose
    fork_contact_force_n: _containers.RepeatedScalarFieldContainer[float]
    lift_load_n: float
    relative_speed_m_s: float
    relative_angular_speed_rad_s: float
    carrier_speed_m_s: float
    carrier_yaw_rate_rad_s: float
    def __init__(self, part_name: _Optional[str] = ..., support_target_name: _Optional[str] = ..., part_pose: _Optional[_Union[Pose, _Mapping]] = ..., support_pose: _Optional[_Union[Pose, _Mapping]] = ..., fork_contact_force_n: _Optional[_Iterable[float]] = ..., lift_load_n: _Optional[float] = ..., relative_speed_m_s: _Optional[float] = ..., relative_angular_speed_rad_s: _Optional[float] = ..., carrier_speed_m_s: _Optional[float] = ..., carrier_yaw_rate_rad_s: _Optional[float] = ...) -> None: ...

class AdapterReport(_message.Message):
    __slots__ = ("schema_version", "execution_id", "gateway_boot_id", "time", "report_cursor", "phase", "observation_ids", "effect_checkpoint_sha256", "error", "produced_at", "produced_monotonic_ns")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    GATEWAY_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    TIME_FIELD_NUMBER: _ClassVar[int]
    REPORT_CURSOR_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_IDS_FIELD_NUMBER: _ClassVar[int]
    EFFECT_CHECKPOINT_SHA256_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    PRODUCED_AT_FIELD_NUMBER: _ClassVar[int]
    PRODUCED_MONOTONIC_NS_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    execution_id: bytes
    gateway_boot_id: bytes
    time: SimulationTime
    report_cursor: int
    phase: AdapterPhase
    observation_ids: _containers.RepeatedScalarFieldContainer[bytes]
    effect_checkpoint_sha256: bytes
    error: Error
    produced_at: _timestamp_pb2.Timestamp
    produced_monotonic_ns: int
    def __init__(self, schema_version: _Optional[str] = ..., execution_id: _Optional[bytes] = ..., gateway_boot_id: _Optional[bytes] = ..., time: _Optional[_Union[SimulationTime, _Mapping]] = ..., report_cursor: _Optional[int] = ..., phase: _Optional[_Union[AdapterPhase, str]] = ..., observation_ids: _Optional[_Iterable[bytes]] = ..., effect_checkpoint_sha256: _Optional[bytes] = ..., error: _Optional[_Union[Error, _Mapping]] = ..., produced_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., produced_monotonic_ns: _Optional[int] = ...) -> None: ...

class VerificationResult(_message.Message):
    __slots__ = ("verification_id", "execution_id", "verdict", "predicate", "verifier_profile_sha256", "observation_ids", "evidence_sha256", "task_revision")
    VERIFICATION_ID_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    VERDICT_FIELD_NUMBER: _ClassVar[int]
    PREDICATE_FIELD_NUMBER: _ClassVar[int]
    VERIFIER_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_IDS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_SHA256_FIELD_NUMBER: _ClassVar[int]
    TASK_REVISION_FIELD_NUMBER: _ClassVar[int]
    verification_id: bytes
    execution_id: bytes
    verdict: EffectVerdict
    predicate: str
    verifier_profile_sha256: bytes
    observation_ids: _containers.RepeatedScalarFieldContainer[bytes]
    evidence_sha256: _containers.RepeatedScalarFieldContainer[bytes]
    task_revision: int
    def __init__(self, verification_id: _Optional[bytes] = ..., execution_id: _Optional[bytes] = ..., verdict: _Optional[_Union[EffectVerdict, str]] = ..., predicate: _Optional[str] = ..., verifier_profile_sha256: _Optional[bytes] = ..., observation_ids: _Optional[_Iterable[bytes]] = ..., evidence_sha256: _Optional[_Iterable[bytes]] = ..., task_revision: _Optional[int] = ...) -> None: ...

class IntentReceipt(_message.Message):
    __slots__ = ("idempotency_key", "intent_sha256", "mission_id", "revisions", "event_cursor", "execution_id", "decision_id", "error")
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    INTENT_SHA256_FIELD_NUMBER: _ClassVar[int]
    MISSION_ID_FIELD_NUMBER: _ClassVar[int]
    REVISIONS_FIELD_NUMBER: _ClassVar[int]
    EVENT_CURSOR_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    DECISION_ID_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    idempotency_key: str
    intent_sha256: bytes
    mission_id: bytes
    revisions: _containers.RepeatedCompositeFieldContainer[AggregateRevision]
    event_cursor: int
    execution_id: bytes
    decision_id: bytes
    error: Error
    def __init__(self, idempotency_key: _Optional[str] = ..., intent_sha256: _Optional[bytes] = ..., mission_id: _Optional[bytes] = ..., revisions: _Optional[_Iterable[_Union[AggregateRevision, _Mapping]]] = ..., event_cursor: _Optional[int] = ..., execution_id: _Optional[bytes] = ..., decision_id: _Optional[bytes] = ..., error: _Optional[_Union[Error, _Mapping]] = ...) -> None: ...

class MissionHistoryEvent(_message.Message):
    __slots__ = ("schema_version", "scope", "actor_id", "coordinator_generation", "idempotency_key", "request_sha256", "created", "assigned", "supervisor_replaced", "mission_sequence")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    COORDINATOR_GENERATION_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    CREATED_FIELD_NUMBER: _ClassVar[int]
    ASSIGNED_FIELD_NUMBER: _ClassVar[int]
    SUPERVISOR_REPLACED_FIELD_NUMBER: _ClassVar[int]
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    actor_id: bytes
    coordinator_generation: int
    idempotency_key: str
    request_sha256: bytes
    created: MissionCreated
    assigned: TaskAssigned
    supervisor_replaced: SupervisorReplaced
    mission_sequence: int
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., actor_id: _Optional[bytes] = ..., coordinator_generation: _Optional[int] = ..., idempotency_key: _Optional[str] = ..., request_sha256: _Optional[bytes] = ..., created: _Optional[_Union[MissionCreated, _Mapping]] = ..., assigned: _Optional[_Union[TaskAssigned, _Mapping]] = ..., supervisor_replaced: _Optional[_Union[SupervisorReplaced, _Mapping]] = ..., mission_sequence: _Optional[int] = ...) -> None: ...

class MissionCreated(_message.Message):
    __slots__ = ("goal_sha256", "design_sha256", "scene_sha256", "profile_sha256", "operator_actor_id", "supervisor_actor_id", "tasks", "robot_ids", "evidence_class")
    GOAL_SHA256_FIELD_NUMBER: _ClassVar[int]
    DESIGN_SHA256_FIELD_NUMBER: _ClassVar[int]
    SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    OPERATOR_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    SUPERVISOR_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    TASKS_FIELD_NUMBER: _ClassVar[int]
    ROBOT_IDS_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_CLASS_FIELD_NUMBER: _ClassVar[int]
    goal_sha256: bytes
    design_sha256: bytes
    scene_sha256: bytes
    profile_sha256: bytes
    operator_actor_id: bytes
    supervisor_actor_id: bytes
    tasks: _containers.RepeatedCompositeFieldContainer[MissionTaskDefinition]
    robot_ids: _containers.RepeatedScalarFieldContainer[bytes]
    evidence_class: str
    def __init__(self, goal_sha256: _Optional[bytes] = ..., design_sha256: _Optional[bytes] = ..., scene_sha256: _Optional[bytes] = ..., profile_sha256: _Optional[bytes] = ..., operator_actor_id: _Optional[bytes] = ..., supervisor_actor_id: _Optional[bytes] = ..., tasks: _Optional[_Iterable[_Union[MissionTaskDefinition, _Mapping]]] = ..., robot_ids: _Optional[_Iterable[bytes]] = ..., evidence_class: _Optional[str] = ...) -> None: ...

class MissionTaskDefinition(_message.Message):
    __slots__ = ("task_name", "resources")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    RESOURCES_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    resources: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, task_name: _Optional[str] = ..., resources: _Optional[_Iterable[str]] = ...) -> None: ...

class TaskAssigned(_message.Message):
    __slots__ = ("task_name", "robot_id", "previous_task_revision", "previous_robot_revision", "assignment_fence", "resources")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PREVIOUS_TASK_REVISION_FIELD_NUMBER: _ClassVar[int]
    PREVIOUS_ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    ASSIGNMENT_FENCE_FIELD_NUMBER: _ClassVar[int]
    RESOURCES_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    robot_id: bytes
    previous_task_revision: int
    previous_robot_revision: int
    assignment_fence: int
    resources: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, task_name: _Optional[str] = ..., robot_id: _Optional[bytes] = ..., previous_task_revision: _Optional[int] = ..., previous_robot_revision: _Optional[int] = ..., assignment_fence: _Optional[int] = ..., resources: _Optional[_Iterable[str]] = ...) -> None: ...

class SupervisorReplaced(_message.Message):
    __slots__ = ("supervisor_actor_id", "previous_generation")
    SUPERVISOR_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    PREVIOUS_GENERATION_FIELD_NUMBER: _ClassVar[int]
    supervisor_actor_id: bytes
    previous_generation: int
    def __init__(self, supervisor_actor_id: _Optional[bytes] = ..., previous_generation: _Optional[int] = ...) -> None: ...

class PresentationBody(_message.Message):
    __slots__ = ("body_name", "pose")
    BODY_NAME_FIELD_NUMBER: _ClassVar[int]
    POSE_FIELD_NUMBER: _ClassVar[int]
    body_name: str
    pose: Pose
    def __init__(self, body_name: _Optional[str] = ..., pose: _Optional[_Union[Pose, _Mapping]] = ...) -> None: ...

class PresentationEvent(_message.Message):
    __slots__ = ("cursor", "kind", "summary", "subject_name")
    CURSOR_FIELD_NUMBER: _ClassVar[int]
    KIND_FIELD_NUMBER: _ClassVar[int]
    SUMMARY_FIELD_NUMBER: _ClassVar[int]
    SUBJECT_NAME_FIELD_NUMBER: _ClassVar[int]
    cursor: int
    kind: str
    summary: str
    subject_name: str
    def __init__(self, cursor: _Optional[int] = ..., kind: _Optional[str] = ..., summary: _Optional[str] = ..., subject_name: _Optional[str] = ...) -> None: ...

class PresentationSnapshot(_message.Message):
    __slots__ = ("schema_version", "scope", "time", "mode", "scene_sha256", "cursor", "bodies", "mission_phase", "simulated_body_count", "active_robot_count", "parked_robot_count", "logical_agent_count", "active_model_calls", "source_kind", "energy_multiplier", "wear_multiplier", "events", "configuration_sha256", "presentation_sequence", "workers")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    TIME_FIELD_NUMBER: _ClassVar[int]
    MODE_FIELD_NUMBER: _ClassVar[int]
    SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    CURSOR_FIELD_NUMBER: _ClassVar[int]
    BODIES_FIELD_NUMBER: _ClassVar[int]
    MISSION_PHASE_FIELD_NUMBER: _ClassVar[int]
    SIMULATED_BODY_COUNT_FIELD_NUMBER: _ClassVar[int]
    ACTIVE_ROBOT_COUNT_FIELD_NUMBER: _ClassVar[int]
    PARKED_ROBOT_COUNT_FIELD_NUMBER: _ClassVar[int]
    LOGICAL_AGENT_COUNT_FIELD_NUMBER: _ClassVar[int]
    ACTIVE_MODEL_CALLS_FIELD_NUMBER: _ClassVar[int]
    SOURCE_KIND_FIELD_NUMBER: _ClassVar[int]
    ENERGY_MULTIPLIER_FIELD_NUMBER: _ClassVar[int]
    WEAR_MULTIPLIER_FIELD_NUMBER: _ClassVar[int]
    EVENTS_FIELD_NUMBER: _ClassVar[int]
    CONFIGURATION_SHA256_FIELD_NUMBER: _ClassVar[int]
    PRESENTATION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    WORKERS_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    time: SimulationTime
    mode: RunMode
    scene_sha256: bytes
    cursor: int
    bodies: _containers.RepeatedCompositeFieldContainer[PresentationBody]
    mission_phase: MissionPhase
    simulated_body_count: int
    active_robot_count: int
    parked_robot_count: int
    logical_agent_count: int
    active_model_calls: int
    source_kind: SourceKind
    energy_multiplier: float
    wear_multiplier: float
    events: _containers.RepeatedCompositeFieldContainer[PresentationEvent]
    configuration_sha256: bytes
    presentation_sequence: int
    workers: _containers.RepeatedCompositeFieldContainer[PresentationWorker]
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., time: _Optional[_Union[SimulationTime, _Mapping]] = ..., mode: _Optional[_Union[RunMode, str]] = ..., scene_sha256: _Optional[bytes] = ..., cursor: _Optional[int] = ..., bodies: _Optional[_Iterable[_Union[PresentationBody, _Mapping]]] = ..., mission_phase: _Optional[_Union[MissionPhase, str]] = ..., simulated_body_count: _Optional[int] = ..., active_robot_count: _Optional[int] = ..., parked_robot_count: _Optional[int] = ..., logical_agent_count: _Optional[int] = ..., active_model_calls: _Optional[int] = ..., source_kind: _Optional[_Union[SourceKind, str]] = ..., energy_multiplier: _Optional[float] = ..., wear_multiplier: _Optional[float] = ..., events: _Optional[_Iterable[_Union[PresentationEvent, _Mapping]]] = ..., configuration_sha256: _Optional[bytes] = ..., presentation_sequence: _Optional[int] = ..., workers: _Optional[_Iterable[_Union[PresentationWorker, _Mapping]]] = ...) -> None: ...

class PresentationEnergy(_message.Message):
    __slots__ = ("pack_name", "soc_fraction", "soc_error_fraction", "voltage_v", "voltage_error_v", "current_a", "current_error_a")
    PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    SOC_FRACTION_FIELD_NUMBER: _ClassVar[int]
    SOC_ERROR_FRACTION_FIELD_NUMBER: _ClassVar[int]
    VOLTAGE_V_FIELD_NUMBER: _ClassVar[int]
    VOLTAGE_ERROR_V_FIELD_NUMBER: _ClassVar[int]
    CURRENT_A_FIELD_NUMBER: _ClassVar[int]
    CURRENT_ERROR_A_FIELD_NUMBER: _ClassVar[int]
    pack_name: str
    soc_fraction: float
    soc_error_fraction: float
    voltage_v: float
    voltage_error_v: float
    current_a: float
    current_error_a: float
    def __init__(self, pack_name: _Optional[str] = ..., soc_fraction: _Optional[float] = ..., soc_error_fraction: _Optional[float] = ..., voltage_v: _Optional[float] = ..., voltage_error_v: _Optional[float] = ..., current_a: _Optional[float] = ..., current_error_a: _Optional[float] = ...) -> None: ...

class PresentationCustody(_message.Message):
    __slots__ = ("attached_part_name", "supported_part_name")
    ATTACHED_PART_NAME_FIELD_NUMBER: _ClassVar[int]
    SUPPORTED_PART_NAME_FIELD_NUMBER: _ClassVar[int]
    attached_part_name: str
    supported_part_name: str
    def __init__(self, attached_part_name: _Optional[str] = ..., supported_part_name: _Optional[str] = ...) -> None: ...

class PresentationService(_message.Message):
    __slots__ = ("execution_id", "phase", "reason")
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    execution_id: str
    phase: str
    reason: str
    def __init__(self, execution_id: _Optional[str] = ..., phase: _Optional[str] = ..., reason: _Optional[str] = ...) -> None: ...

class PresentationWorkerTelemetry(_message.Message):
    __slots__ = ("robot_id", "robot_name", "role", "parked_replacement", "energy", "custody", "service")
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_NAME_FIELD_NUMBER: _ClassVar[int]
    ROLE_FIELD_NUMBER: _ClassVar[int]
    PARKED_REPLACEMENT_FIELD_NUMBER: _ClassVar[int]
    ENERGY_FIELD_NUMBER: _ClassVar[int]
    CUSTODY_FIELD_NUMBER: _ClassVar[int]
    SERVICE_FIELD_NUMBER: _ClassVar[int]
    robot_id: bytes
    robot_name: str
    role: str
    parked_replacement: bool
    energy: PresentationEnergy
    custody: PresentationCustody
    service: PresentationService
    def __init__(self, robot_id: _Optional[bytes] = ..., robot_name: _Optional[str] = ..., role: _Optional[str] = ..., parked_replacement: _Optional[bool] = ..., energy: _Optional[_Union[PresentationEnergy, _Mapping]] = ..., custody: _Optional[_Union[PresentationCustody, _Mapping]] = ..., service: _Optional[_Union[PresentationService, _Mapping]] = ...) -> None: ...

class PresentationWorker(_message.Message):
    __slots__ = ("telemetry", "worker_actor_id", "task_name", "task_status", "task_owner_robot_id", "assignment_fence")
    TELEMETRY_FIELD_NUMBER: _ClassVar[int]
    WORKER_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    TASK_STATUS_FIELD_NUMBER: _ClassVar[int]
    TASK_OWNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ASSIGNMENT_FENCE_FIELD_NUMBER: _ClassVar[int]
    telemetry: PresentationWorkerTelemetry
    worker_actor_id: bytes
    task_name: str
    task_status: str
    task_owner_robot_id: bytes
    assignment_fence: int
    def __init__(self, telemetry: _Optional[_Union[PresentationWorkerTelemetry, _Mapping]] = ..., worker_actor_id: _Optional[bytes] = ..., task_name: _Optional[str] = ..., task_status: _Optional[str] = ..., task_owner_robot_id: _Optional[bytes] = ..., assignment_fence: _Optional[int] = ...) -> None: ...

class MissionExecutionEvent(_message.Message):
    __slots__ = ("schema_version", "scope", "actor_id", "coordinator_generation", "idempotency_key", "request_sha256", "mission_sequence", "configured", "requested", "reported", "verified", "policy_configured", "cooperative_consent")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    COORDINATOR_GENERATION_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    CONFIGURED_FIELD_NUMBER: _ClassVar[int]
    REQUESTED_FIELD_NUMBER: _ClassVar[int]
    REPORTED_FIELD_NUMBER: _ClassVar[int]
    VERIFIED_FIELD_NUMBER: _ClassVar[int]
    POLICY_CONFIGURED_FIELD_NUMBER: _ClassVar[int]
    COOPERATIVE_CONSENT_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    actor_id: bytes
    coordinator_generation: int
    idempotency_key: str
    request_sha256: bytes
    mission_sequence: int
    configured: SimulationExecutionProfile
    requested: SimulationExecutionRequested
    reported: SimulationExecutionReported
    verified: SimulationExecutionVerified
    policy_configured: SimulationCedarPolicy
    cooperative_consent: SimulationCooperativeConsent
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., actor_id: _Optional[bytes] = ..., coordinator_generation: _Optional[int] = ..., idempotency_key: _Optional[str] = ..., request_sha256: _Optional[bytes] = ..., mission_sequence: _Optional[int] = ..., configured: _Optional[_Union[SimulationExecutionProfile, _Mapping]] = ..., requested: _Optional[_Union[SimulationExecutionRequested, _Mapping]] = ..., reported: _Optional[_Union[SimulationExecutionReported, _Mapping]] = ..., verified: _Optional[_Union[SimulationExecutionVerified, _Mapping]] = ..., policy_configured: _Optional[_Union[SimulationCedarPolicy, _Mapping]] = ..., cooperative_consent: _Optional[_Union[SimulationCooperativeConsent, _Mapping]] = ...) -> None: ...

class MissionRestoreEvent(_message.Message):
    __slots__ = ("schema_version", "scope", "actor_id", "coordinator_generation", "idempotency_key", "request_sha256", "mission_sequence", "begun", "committed", "activated")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    COORDINATOR_GENERATION_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    BEGUN_FIELD_NUMBER: _ClassVar[int]
    COMMITTED_FIELD_NUMBER: _ClassVar[int]
    ACTIVATED_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    actor_id: bytes
    coordinator_generation: int
    idempotency_key: str
    request_sha256: bytes
    mission_sequence: int
    begun: SimulationRestoreBinding
    committed: SimulationRestoreCommitted
    activated: SimulationRestoreActivated
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., actor_id: _Optional[bytes] = ..., coordinator_generation: _Optional[int] = ..., idempotency_key: _Optional[str] = ..., request_sha256: _Optional[bytes] = ..., mission_sequence: _Optional[int] = ..., begun: _Optional[_Union[SimulationRestoreBinding, _Mapping]] = ..., committed: _Optional[_Union[SimulationRestoreCommitted, _Mapping]] = ..., activated: _Optional[_Union[SimulationRestoreActivated, _Mapping]] = ...) -> None: ...

class SimulationRestoreBinding(_message.Message):
    __slots__ = ("schema_version", "transition_id", "scope", "frozen_cut", "seal_sha256", "canonical_mission_sequence", "canonical_watermark_sha256", "expected_generation", "next_generation", "replacement_boot_id", "execution_profile_sha256", "expected_policy_epoch", "next_policy_epoch", "replacement_policy_sha256", "source_policy_sha256", "authority_epoch")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    TRANSITION_ID_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    FROZEN_CUT_FIELD_NUMBER: _ClassVar[int]
    SEAL_SHA256_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_WATERMARK_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_GENERATION_FIELD_NUMBER: _ClassVar[int]
    NEXT_GENERATION_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_POLICY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    NEXT_POLICY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_POLICY_SHA256_FIELD_NUMBER: _ClassVar[int]
    SOURCE_POLICY_SHA256_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    transition_id: bytes
    scope: Scope
    frozen_cut: GatewayFrozenCut
    seal_sha256: bytes
    canonical_mission_sequence: int
    canonical_watermark_sha256: bytes
    expected_generation: int
    next_generation: int
    replacement_boot_id: bytes
    execution_profile_sha256: bytes
    expected_policy_epoch: int
    next_policy_epoch: int
    replacement_policy_sha256: bytes
    source_policy_sha256: bytes
    authority_epoch: int
    def __init__(self, schema_version: _Optional[str] = ..., transition_id: _Optional[bytes] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., frozen_cut: _Optional[_Union[GatewayFrozenCut, _Mapping]] = ..., seal_sha256: _Optional[bytes] = ..., canonical_mission_sequence: _Optional[int] = ..., canonical_watermark_sha256: _Optional[bytes] = ..., expected_generation: _Optional[int] = ..., next_generation: _Optional[int] = ..., replacement_boot_id: _Optional[bytes] = ..., execution_profile_sha256: _Optional[bytes] = ..., expected_policy_epoch: _Optional[int] = ..., next_policy_epoch: _Optional[int] = ..., replacement_policy_sha256: _Optional[bytes] = ..., source_policy_sha256: _Optional[bytes] = ..., authority_epoch: _Optional[int] = ...) -> None: ...

class SimulationRestoreCommitted(_message.Message):
    __slots__ = ("binding", "replacement_policy", "prepared")
    BINDING_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_POLICY_FIELD_NUMBER: _ClassVar[int]
    PREPARED_FIELD_NUMBER: _ClassVar[int]
    binding: SimulationRestoreBinding
    replacement_policy: SimulationCedarPolicy
    prepared: GatewayRestoreState
    def __init__(self, binding: _Optional[_Union[SimulationRestoreBinding, _Mapping]] = ..., replacement_policy: _Optional[_Union[SimulationCedarPolicy, _Mapping]] = ..., prepared: _Optional[_Union[GatewayRestoreState, _Mapping]] = ...) -> None: ...

class SimulationRestoreActivated(_message.Message):
    __slots__ = ("transition_id", "activated")
    TRANSITION_ID_FIELD_NUMBER: _ClassVar[int]
    ACTIVATED_FIELD_NUMBER: _ClassVar[int]
    transition_id: bytes
    activated: GatewayRestoreState
    def __init__(self, transition_id: _Optional[bytes] = ..., activated: _Optional[_Union[GatewayRestoreState, _Mapping]] = ...) -> None: ...

class SimulationWorkerBinding(_message.Message):
    __slots__ = ("actor_id", "robot_id", "sensor_actor_id")
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    SENSOR_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    actor_id: bytes
    robot_id: bytes
    sensor_actor_id: bytes
    def __init__(self, actor_id: _Optional[bytes] = ..., robot_id: _Optional[bytes] = ..., sensor_actor_id: _Optional[bytes] = ...) -> None: ...

class SimulationLiftQualification(_message.Message):
    __slots__ = ("joint_name", "target_position_m", "position_tolerance_m", "stopped_velocity_m_s", "max_effort_n", "sensor_name", "sensor_profile_sha256")
    JOINT_NAME_FIELD_NUMBER: _ClassVar[int]
    TARGET_POSITION_M_FIELD_NUMBER: _ClassVar[int]
    POSITION_TOLERANCE_M_FIELD_NUMBER: _ClassVar[int]
    STOPPED_VELOCITY_M_S_FIELD_NUMBER: _ClassVar[int]
    MAX_EFFORT_N_FIELD_NUMBER: _ClassVar[int]
    SENSOR_NAME_FIELD_NUMBER: _ClassVar[int]
    SENSOR_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    joint_name: str
    target_position_m: float
    position_tolerance_m: float
    stopped_velocity_m_s: float
    max_effort_n: float
    sensor_name: str
    sensor_profile_sha256: bytes
    def __init__(self, joint_name: _Optional[str] = ..., target_position_m: _Optional[float] = ..., position_tolerance_m: _Optional[float] = ..., stopped_velocity_m_s: _Optional[float] = ..., max_effort_n: _Optional[float] = ..., sensor_name: _Optional[str] = ..., sensor_profile_sha256: _Optional[bytes] = ...) -> None: ...

class SimulationManipulationQualification(_message.Message):
    __slots__ = ("robot_name", "part_name", "grasp_name", "grasp_index", "destination_name", "sensor_name", "sensor_profile_sha256", "part_mass_kg", "position_tolerance_m", "orientation_tolerance_rad", "stopped_velocity_m_s", "max_tool_force_n", "min_support_force_n", "stable_duration_ticks", "stopped_angular_velocity_rad_s", "additional_mate_names", "support_target_name", "support_target_pose", "max_wall_duration_ns")
    ROBOT_NAME_FIELD_NUMBER: _ClassVar[int]
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_NAME_FIELD_NUMBER: _ClassVar[int]
    GRASP_INDEX_FIELD_NUMBER: _ClassVar[int]
    DESTINATION_NAME_FIELD_NUMBER: _ClassVar[int]
    SENSOR_NAME_FIELD_NUMBER: _ClassVar[int]
    SENSOR_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    PART_MASS_KG_FIELD_NUMBER: _ClassVar[int]
    POSITION_TOLERANCE_M_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_TOLERANCE_RAD_FIELD_NUMBER: _ClassVar[int]
    STOPPED_VELOCITY_M_S_FIELD_NUMBER: _ClassVar[int]
    MAX_TOOL_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    MIN_SUPPORT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    STABLE_DURATION_TICKS_FIELD_NUMBER: _ClassVar[int]
    STOPPED_ANGULAR_VELOCITY_RAD_S_FIELD_NUMBER: _ClassVar[int]
    ADDITIONAL_MATE_NAMES_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_TARGET_NAME_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_TARGET_POSE_FIELD_NUMBER: _ClassVar[int]
    MAX_WALL_DURATION_NS_FIELD_NUMBER: _ClassVar[int]
    robot_name: str
    part_name: str
    grasp_name: str
    grasp_index: int
    destination_name: str
    sensor_name: str
    sensor_profile_sha256: bytes
    part_mass_kg: float
    position_tolerance_m: float
    orientation_tolerance_rad: float
    stopped_velocity_m_s: float
    max_tool_force_n: float
    min_support_force_n: float
    stable_duration_ticks: int
    stopped_angular_velocity_rad_s: float
    additional_mate_names: _containers.RepeatedScalarFieldContainer[str]
    support_target_name: str
    support_target_pose: Pose
    max_wall_duration_ns: int
    def __init__(self, robot_name: _Optional[str] = ..., part_name: _Optional[str] = ..., grasp_name: _Optional[str] = ..., grasp_index: _Optional[int] = ..., destination_name: _Optional[str] = ..., sensor_name: _Optional[str] = ..., sensor_profile_sha256: _Optional[bytes] = ..., part_mass_kg: _Optional[float] = ..., position_tolerance_m: _Optional[float] = ..., orientation_tolerance_rad: _Optional[float] = ..., stopped_velocity_m_s: _Optional[float] = ..., max_tool_force_n: _Optional[float] = ..., min_support_force_n: _Optional[float] = ..., stable_duration_ticks: _Optional[int] = ..., stopped_angular_velocity_rad_s: _Optional[float] = ..., additional_mate_names: _Optional[_Iterable[str]] = ..., support_target_name: _Optional[str] = ..., support_target_pose: _Optional[_Union[Pose, _Mapping]] = ..., max_wall_duration_ns: _Optional[int] = ...) -> None: ...

class SimulationTaskStage(_message.Message):
    __slots__ = ("stage_name", "required_predecessors", "expected_predicate", "completes_task")
    STAGE_NAME_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_PREDECESSORS_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_PREDICATE_FIELD_NUMBER: _ClassVar[int]
    COMPLETES_TASK_FIELD_NUMBER: _ClassVar[int]
    stage_name: str
    required_predecessors: _containers.RepeatedScalarFieldContainer[str]
    expected_predicate: str
    completes_task: bool
    def __init__(self, stage_name: _Optional[str] = ..., required_predecessors: _Optional[_Iterable[str]] = ..., expected_predicate: _Optional[str] = ..., completes_task: _Optional[bool] = ...) -> None: ...

class SimulationCooperativeQualification(_message.Message):
    __slots__ = ("partner_robot_id", "primary", "partner", "partner_manifest_version", "partner_manifest_activation_generation", "partner_manifest_sha256")
    PARTNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PRIMARY_FIELD_NUMBER: _ClassVar[int]
    PARTNER_FIELD_NUMBER: _ClassVar[int]
    PARTNER_MANIFEST_VERSION_FIELD_NUMBER: _ClassVar[int]
    PARTNER_MANIFEST_ACTIVATION_GENERATION_FIELD_NUMBER: _ClassVar[int]
    PARTNER_MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    partner_robot_id: bytes
    primary: SimulationManipulationQualification
    partner: SimulationManipulationQualification
    partner_manifest_version: str
    partner_manifest_activation_generation: int
    partner_manifest_sha256: bytes
    def __init__(self, partner_robot_id: _Optional[bytes] = ..., primary: _Optional[_Union[SimulationManipulationQualification, _Mapping]] = ..., partner: _Optional[_Union[SimulationManipulationQualification, _Mapping]] = ..., partner_manifest_version: _Optional[str] = ..., partner_manifest_activation_generation: _Optional[int] = ..., partner_manifest_sha256: _Optional[bytes] = ...) -> None: ...

class SimulationParticipantAuthority(_message.Message):
    __slots__ = ("robot_id", "actor_id", "robot_revision", "resource_fence", "manifest_activation_generation", "manifest_sha256", "consent_event_id")
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    RESOURCE_FENCE_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_ACTIVATION_GENERATION_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    CONSENT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    robot_id: bytes
    actor_id: bytes
    robot_revision: int
    resource_fence: int
    manifest_activation_generation: int
    manifest_sha256: bytes
    consent_event_id: bytes
    def __init__(self, robot_id: _Optional[bytes] = ..., actor_id: _Optional[bytes] = ..., robot_revision: _Optional[int] = ..., resource_fence: _Optional[int] = ..., manifest_activation_generation: _Optional[int] = ..., manifest_sha256: _Optional[bytes] = ..., consent_event_id: _Optional[bytes] = ...) -> None: ...

class SimulationCooperativeConsent(_message.Message):
    __slots__ = ("intent", "binding_sha256", "assignment_fence", "policy_epoch", "partner_robot_revision", "partner_resource_fence")
    INTENT_FIELD_NUMBER: _ClassVar[int]
    BINDING_SHA256_FIELD_NUMBER: _ClassVar[int]
    ASSIGNMENT_FENCE_FIELD_NUMBER: _ClassVar[int]
    POLICY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    PARTNER_RESOURCE_FENCE_FIELD_NUMBER: _ClassVar[int]
    intent: WorkerIntent
    binding_sha256: bytes
    assignment_fence: int
    policy_epoch: int
    partner_robot_revision: int
    partner_resource_fence: int
    def __init__(self, intent: _Optional[_Union[WorkerIntent, _Mapping]] = ..., binding_sha256: _Optional[bytes] = ..., assignment_fence: _Optional[int] = ..., policy_epoch: _Optional[int] = ..., partner_robot_revision: _Optional[int] = ..., partner_resource_fence: _Optional[int] = ...) -> None: ...

class SimulationSkillBinding(_message.Message):
    __slots__ = ("task_name", "robot_id", "request", "procedure", "procedure_sha256", "binding_sha256", "manifest_version", "manifest_activation_generation", "manifest_sha256", "max_duration_ticks", "max_speed_m_s", "target_pose", "lift", "manipulation", "stage", "cooperative", "service", "inspection", "carrier")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    REQUEST_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_SHA256_FIELD_NUMBER: _ClassVar[int]
    BINDING_SHA256_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_VERSION_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_ACTIVATION_GENERATION_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    MAX_DURATION_TICKS_FIELD_NUMBER: _ClassVar[int]
    MAX_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    TARGET_POSE_FIELD_NUMBER: _ClassVar[int]
    LIFT_FIELD_NUMBER: _ClassVar[int]
    MANIPULATION_FIELD_NUMBER: _ClassVar[int]
    STAGE_FIELD_NUMBER: _ClassVar[int]
    COOPERATIVE_FIELD_NUMBER: _ClassVar[int]
    SERVICE_FIELD_NUMBER: _ClassVar[int]
    INSPECTION_FIELD_NUMBER: _ClassVar[int]
    CARRIER_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    robot_id: bytes
    request: SkillRequest
    procedure: _skill_ir_pb2.ProcedureVersion
    procedure_sha256: bytes
    binding_sha256: bytes
    manifest_version: str
    manifest_activation_generation: int
    manifest_sha256: bytes
    max_duration_ticks: int
    max_speed_m_s: float
    target_pose: Pose
    lift: SimulationLiftQualification
    manipulation: SimulationManipulationQualification
    stage: SimulationTaskStage
    cooperative: SimulationCooperativeQualification
    service: SimulationBatteryServiceQualification
    inspection: SimulationInspectionQualification
    carrier: SimulationCarrierQualification
    def __init__(self, task_name: _Optional[str] = ..., robot_id: _Optional[bytes] = ..., request: _Optional[_Union[SkillRequest, _Mapping]] = ..., procedure: _Optional[_Union[_skill_ir_pb2.ProcedureVersion, _Mapping]] = ..., procedure_sha256: _Optional[bytes] = ..., binding_sha256: _Optional[bytes] = ..., manifest_version: _Optional[str] = ..., manifest_activation_generation: _Optional[int] = ..., manifest_sha256: _Optional[bytes] = ..., max_duration_ticks: _Optional[int] = ..., max_speed_m_s: _Optional[float] = ..., target_pose: _Optional[_Union[Pose, _Mapping]] = ..., lift: _Optional[_Union[SimulationLiftQualification, _Mapping]] = ..., manipulation: _Optional[_Union[SimulationManipulationQualification, _Mapping]] = ..., stage: _Optional[_Union[SimulationTaskStage, _Mapping]] = ..., cooperative: _Optional[_Union[SimulationCooperativeQualification, _Mapping]] = ..., service: _Optional[_Union[SimulationBatteryServiceQualification, _Mapping]] = ..., inspection: _Optional[_Union[SimulationInspectionQualification, _Mapping]] = ..., carrier: _Optional[_Union[SimulationCarrierQualification, _Mapping]] = ...) -> None: ...

class SimulationCarrierQualification(_message.Message):
    __slots__ = ("carrier_robot_id", "carrier_name", "carrier_manifest_version", "carrier_manifest_activation_generation", "carrier_manifest_sha256", "support_target_name", "support_pose_relative", "fork_sensor_name", "fork_binding_sha256", "part_mass_kg", "max_position_error_m", "max_angle_error_rad", "max_relative_speed_m_s", "max_relative_angular_speed_rad_s", "stable_duration_ticks")
    CARRIER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    CARRIER_NAME_FIELD_NUMBER: _ClassVar[int]
    CARRIER_MANIFEST_VERSION_FIELD_NUMBER: _ClassVar[int]
    CARRIER_MANIFEST_ACTIVATION_GENERATION_FIELD_NUMBER: _ClassVar[int]
    CARRIER_MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_TARGET_NAME_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_POSE_RELATIVE_FIELD_NUMBER: _ClassVar[int]
    FORK_SENSOR_NAME_FIELD_NUMBER: _ClassVar[int]
    FORK_BINDING_SHA256_FIELD_NUMBER: _ClassVar[int]
    PART_MASS_KG_FIELD_NUMBER: _ClassVar[int]
    MAX_POSITION_ERROR_M_FIELD_NUMBER: _ClassVar[int]
    MAX_ANGLE_ERROR_RAD_FIELD_NUMBER: _ClassVar[int]
    MAX_RELATIVE_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    MAX_RELATIVE_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    STABLE_DURATION_TICKS_FIELD_NUMBER: _ClassVar[int]
    carrier_robot_id: bytes
    carrier_name: str
    carrier_manifest_version: str
    carrier_manifest_activation_generation: int
    carrier_manifest_sha256: bytes
    support_target_name: str
    support_pose_relative: Pose
    fork_sensor_name: str
    fork_binding_sha256: bytes
    part_mass_kg: float
    max_position_error_m: float
    max_angle_error_rad: float
    max_relative_speed_m_s: float
    max_relative_angular_speed_rad_s: float
    stable_duration_ticks: int
    def __init__(self, carrier_robot_id: _Optional[bytes] = ..., carrier_name: _Optional[str] = ..., carrier_manifest_version: _Optional[str] = ..., carrier_manifest_activation_generation: _Optional[int] = ..., carrier_manifest_sha256: _Optional[bytes] = ..., support_target_name: _Optional[str] = ..., support_pose_relative: _Optional[_Union[Pose, _Mapping]] = ..., fork_sensor_name: _Optional[str] = ..., fork_binding_sha256: _Optional[bytes] = ..., part_mass_kg: _Optional[float] = ..., max_position_error_m: _Optional[float] = ..., max_angle_error_rad: _Optional[float] = ..., max_relative_speed_m_s: _Optional[float] = ..., max_relative_angular_speed_rad_s: _Optional[float] = ..., stable_duration_ticks: _Optional[int] = ...) -> None: ...

class SimulationInspectionQualification(_message.Message):
    __slots__ = ("assembly_name", "robot_name", "sensor_name", "sensor_profile_sha256", "goal_sha256", "design_sha256", "parts", "mate_names", "position_tolerance_m", "orientation_tolerance_rad", "stopped_velocity_m_s", "stopped_angular_velocity_rad_s", "maximum_view_range_m", "stable_duration_ticks", "requirement_names")
    ASSEMBLY_NAME_FIELD_NUMBER: _ClassVar[int]
    ROBOT_NAME_FIELD_NUMBER: _ClassVar[int]
    SENSOR_NAME_FIELD_NUMBER: _ClassVar[int]
    SENSOR_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    GOAL_SHA256_FIELD_NUMBER: _ClassVar[int]
    DESIGN_SHA256_FIELD_NUMBER: _ClassVar[int]
    PARTS_FIELD_NUMBER: _ClassVar[int]
    MATE_NAMES_FIELD_NUMBER: _ClassVar[int]
    POSITION_TOLERANCE_M_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_TOLERANCE_RAD_FIELD_NUMBER: _ClassVar[int]
    STOPPED_VELOCITY_M_S_FIELD_NUMBER: _ClassVar[int]
    STOPPED_ANGULAR_VELOCITY_RAD_S_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_VIEW_RANGE_M_FIELD_NUMBER: _ClassVar[int]
    STABLE_DURATION_TICKS_FIELD_NUMBER: _ClassVar[int]
    REQUIREMENT_NAMES_FIELD_NUMBER: _ClassVar[int]
    assembly_name: str
    robot_name: str
    sensor_name: str
    sensor_profile_sha256: bytes
    goal_sha256: bytes
    design_sha256: bytes
    parts: _containers.RepeatedCompositeFieldContainer[InspectionPartTarget]
    mate_names: _containers.RepeatedScalarFieldContainer[str]
    position_tolerance_m: float
    orientation_tolerance_rad: float
    stopped_velocity_m_s: float
    stopped_angular_velocity_rad_s: float
    maximum_view_range_m: float
    stable_duration_ticks: int
    requirement_names: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, assembly_name: _Optional[str] = ..., robot_name: _Optional[str] = ..., sensor_name: _Optional[str] = ..., sensor_profile_sha256: _Optional[bytes] = ..., goal_sha256: _Optional[bytes] = ..., design_sha256: _Optional[bytes] = ..., parts: _Optional[_Iterable[_Union[InspectionPartTarget, _Mapping]]] = ..., mate_names: _Optional[_Iterable[str]] = ..., position_tolerance_m: _Optional[float] = ..., orientation_tolerance_rad: _Optional[float] = ..., stopped_velocity_m_s: _Optional[float] = ..., stopped_angular_velocity_rad_s: _Optional[float] = ..., maximum_view_range_m: _Optional[float] = ..., stable_duration_ticks: _Optional[int] = ..., requirement_names: _Optional[_Iterable[str]] = ...) -> None: ...

class InspectionPartTarget(_message.Message):
    __slots__ = ("part_name", "target_pose", "minimum_floor_support_force_n")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    TARGET_POSE_FIELD_NUMBER: _ClassVar[int]
    MINIMUM_FLOOR_SUPPORT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    target_pose: Pose
    minimum_floor_support_force_n: float
    def __init__(self, part_name: _Optional[str] = ..., target_pose: _Optional[_Union[Pose, _Mapping]] = ..., minimum_floor_support_force_n: _Optional[float] = ...) -> None: ...

class ConstructionInspectionReadings(_message.Message):
    __slots__ = ("assembly_name", "sensor_pose", "parts", "mates")
    ASSEMBLY_NAME_FIELD_NUMBER: _ClassVar[int]
    SENSOR_POSE_FIELD_NUMBER: _ClassVar[int]
    PARTS_FIELD_NUMBER: _ClassVar[int]
    MATES_FIELD_NUMBER: _ClassVar[int]
    assembly_name: str
    sensor_pose: Pose
    parts: _containers.RepeatedCompositeFieldContainer[InspectionPartReadings]
    mates: _containers.RepeatedCompositeFieldContainer[AssemblyMateReadings]
    def __init__(self, assembly_name: _Optional[str] = ..., sensor_pose: _Optional[_Union[Pose, _Mapping]] = ..., parts: _Optional[_Iterable[_Union[InspectionPartReadings, _Mapping]]] = ..., mates: _Optional[_Iterable[_Union[AssemblyMateReadings, _Mapping]]] = ...) -> None: ...

class InspectionPartReadings(_message.Message):
    __slots__ = ("part_name", "pose", "speed_m_s", "angular_speed_rad_s", "floor_support_force_n", "grasp_released", "visible", "view_range_m")
    PART_NAME_FIELD_NUMBER: _ClassVar[int]
    POSE_FIELD_NUMBER: _ClassVar[int]
    SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    FLOOR_SUPPORT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    GRASP_RELEASED_FIELD_NUMBER: _ClassVar[int]
    VISIBLE_FIELD_NUMBER: _ClassVar[int]
    VIEW_RANGE_M_FIELD_NUMBER: _ClassVar[int]
    part_name: str
    pose: Pose
    speed_m_s: float
    angular_speed_rad_s: float
    floor_support_force_n: float
    grasp_released: bool
    visible: bool
    view_range_m: float
    def __init__(self, part_name: _Optional[str] = ..., pose: _Optional[_Union[Pose, _Mapping]] = ..., speed_m_s: _Optional[float] = ..., angular_speed_rad_s: _Optional[float] = ..., floor_support_force_n: _Optional[float] = ..., grasp_released: _Optional[bool] = ..., visible: _Optional[bool] = ..., view_range_m: _Optional[float] = ...) -> None: ...

class SimulationBatteryServiceQualification(_message.Message):
    __slots__ = ("recipient_robot_id", "recipient_robot_name", "service_worker_name", "old_pack_name", "replacement_pack_name", "depleted_cradle_name", "service_bay_name", "layout_sha256", "sensor_name", "sensor_profile_sha256", "position_tolerance_m", "orientation_tolerance_rad", "stopped_velocity_m_s", "stopped_angular_velocity_rad_s", "min_old_pack_support_force_n", "min_connector_contact_force_n", "postcheck_joint_name", "postcheck_min_peak_position_m", "postcheck_return_position_m", "postcheck_position_tolerance_m", "min_departure_distance_m", "stable_duration_ticks", "recipient_manifest_version", "recipient_manifest_activation_generation", "recipient_manifest_sha256", "max_wall_duration_ns")
    RECIPIENT_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_ROBOT_NAME_FIELD_NUMBER: _ClassVar[int]
    SERVICE_WORKER_NAME_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    DEPLETED_CRADLE_NAME_FIELD_NUMBER: _ClassVar[int]
    SERVICE_BAY_NAME_FIELD_NUMBER: _ClassVar[int]
    LAYOUT_SHA256_FIELD_NUMBER: _ClassVar[int]
    SENSOR_NAME_FIELD_NUMBER: _ClassVar[int]
    SENSOR_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    POSITION_TOLERANCE_M_FIELD_NUMBER: _ClassVar[int]
    ORIENTATION_TOLERANCE_RAD_FIELD_NUMBER: _ClassVar[int]
    STOPPED_VELOCITY_M_S_FIELD_NUMBER: _ClassVar[int]
    STOPPED_ANGULAR_VELOCITY_RAD_S_FIELD_NUMBER: _ClassVar[int]
    MIN_OLD_PACK_SUPPORT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    MIN_CONNECTOR_CONTACT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_JOINT_NAME_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_MIN_PEAK_POSITION_M_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_RETURN_POSITION_M_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_POSITION_TOLERANCE_M_FIELD_NUMBER: _ClassVar[int]
    MIN_DEPARTURE_DISTANCE_M_FIELD_NUMBER: _ClassVar[int]
    STABLE_DURATION_TICKS_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_MANIFEST_VERSION_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_MANIFEST_ACTIVATION_GENERATION_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    MAX_WALL_DURATION_NS_FIELD_NUMBER: _ClassVar[int]
    recipient_robot_id: bytes
    recipient_robot_name: str
    service_worker_name: str
    old_pack_name: str
    replacement_pack_name: str
    depleted_cradle_name: str
    service_bay_name: str
    layout_sha256: bytes
    sensor_name: str
    sensor_profile_sha256: bytes
    position_tolerance_m: float
    orientation_tolerance_rad: float
    stopped_velocity_m_s: float
    stopped_angular_velocity_rad_s: float
    min_old_pack_support_force_n: float
    min_connector_contact_force_n: float
    postcheck_joint_name: str
    postcheck_min_peak_position_m: float
    postcheck_return_position_m: float
    postcheck_position_tolerance_m: float
    min_departure_distance_m: float
    stable_duration_ticks: int
    recipient_manifest_version: str
    recipient_manifest_activation_generation: int
    recipient_manifest_sha256: bytes
    max_wall_duration_ns: int
    def __init__(self, recipient_robot_id: _Optional[bytes] = ..., recipient_robot_name: _Optional[str] = ..., service_worker_name: _Optional[str] = ..., old_pack_name: _Optional[str] = ..., replacement_pack_name: _Optional[str] = ..., depleted_cradle_name: _Optional[str] = ..., service_bay_name: _Optional[str] = ..., layout_sha256: _Optional[bytes] = ..., sensor_name: _Optional[str] = ..., sensor_profile_sha256: _Optional[bytes] = ..., position_tolerance_m: _Optional[float] = ..., orientation_tolerance_rad: _Optional[float] = ..., stopped_velocity_m_s: _Optional[float] = ..., stopped_angular_velocity_rad_s: _Optional[float] = ..., min_old_pack_support_force_n: _Optional[float] = ..., min_connector_contact_force_n: _Optional[float] = ..., postcheck_joint_name: _Optional[str] = ..., postcheck_min_peak_position_m: _Optional[float] = ..., postcheck_return_position_m: _Optional[float] = ..., postcheck_position_tolerance_m: _Optional[float] = ..., min_departure_distance_m: _Optional[float] = ..., stable_duration_ticks: _Optional[int] = ..., recipient_manifest_version: _Optional[str] = ..., recipient_manifest_activation_generation: _Optional[int] = ..., recipient_manifest_sha256: _Optional[bytes] = ..., max_wall_duration_ns: _Optional[int] = ...) -> None: ...

class ServicePackAccounting(_message.Message):
    __slots__ = ("pack_name", "energy_wh", "draw_wh", "charge_input_wh", "charge_loss_wh", "spill_wh", "unserved_wh")
    PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    ENERGY_WH_FIELD_NUMBER: _ClassVar[int]
    DRAW_WH_FIELD_NUMBER: _ClassVar[int]
    CHARGE_INPUT_WH_FIELD_NUMBER: _ClassVar[int]
    CHARGE_LOSS_WH_FIELD_NUMBER: _ClassVar[int]
    SPILL_WH_FIELD_NUMBER: _ClassVar[int]
    UNSERVED_WH_FIELD_NUMBER: _ClassVar[int]
    pack_name: str
    energy_wh: float
    draw_wh: float
    charge_input_wh: float
    charge_loss_wh: float
    spill_wh: float
    unserved_wh: float
    def __init__(self, pack_name: _Optional[str] = ..., energy_wh: _Optional[float] = ..., draw_wh: _Optional[float] = ..., charge_input_wh: _Optional[float] = ..., charge_loss_wh: _Optional[float] = ..., spill_wh: _Optional[float] = ..., unserved_wh: _Optional[float] = ...) -> None: ...

class BatteryServiceReadings(_message.Message):
    __slots__ = ("recipient_robot_id", "old_pack_name", "replacement_pack_name", "depleted_cradle_name", "service_bay_name", "old_pack_cradle_binding_valid", "old_pack_support_force_n", "old_pack_position_error_m", "old_pack_orientation_error_rad", "old_pack_speed_m_s", "old_pack_angular_speed_rad_s", "old_pack_grasp_connector_active", "old_pack_bay_connector_active", "replacement_bay_binding_valid", "replacement_bay_latch_active", "replacement_contact_force_n", "replacement_position_error_m", "replacement_orientation_error_rad", "replacement_relative_speed_m_s", "replacement_relative_angular_speed_rad_s", "replacement_grasp_connector_active", "stand_latch_active", "recipient_departure_distance_m", "recipient_speed_m_s", "recipient_angular_speed_rad_s", "postcheck_joint_name", "postcheck_start_tick", "postcheck_peak_tick", "postcheck_return_tick", "postcheck_peak_position_m", "postcheck_return_position_m", "postcheck_joint_speed_m_s", "old_pack_at_isolation", "old_pack_current", "replacement_before", "replacement_current", "installed_pack_name", "recipient_isolated")
    RECIPIENT_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    DEPLETED_CRADLE_NAME_FIELD_NUMBER: _ClassVar[int]
    SERVICE_BAY_NAME_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_CRADLE_BINDING_VALID_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_SUPPORT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_POSITION_ERROR_M_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_ORIENTATION_ERROR_RAD_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_GRASP_CONNECTOR_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_BAY_CONNECTOR_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_BAY_BINDING_VALID_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_BAY_LATCH_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_CONTACT_FORCE_N_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_POSITION_ERROR_M_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_ORIENTATION_ERROR_RAD_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_RELATIVE_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_RELATIVE_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_GRASP_CONNECTOR_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    STAND_LATCH_ACTIVE_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_DEPARTURE_DISTANCE_M_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_ANGULAR_SPEED_RAD_S_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_JOINT_NAME_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_START_TICK_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_PEAK_TICK_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_RETURN_TICK_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_PEAK_POSITION_M_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_RETURN_POSITION_M_FIELD_NUMBER: _ClassVar[int]
    POSTCHECK_JOINT_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_AT_ISOLATION_FIELD_NUMBER: _ClassVar[int]
    OLD_PACK_CURRENT_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_BEFORE_FIELD_NUMBER: _ClassVar[int]
    REPLACEMENT_CURRENT_FIELD_NUMBER: _ClassVar[int]
    INSTALLED_PACK_NAME_FIELD_NUMBER: _ClassVar[int]
    RECIPIENT_ISOLATED_FIELD_NUMBER: _ClassVar[int]
    recipient_robot_id: bytes
    old_pack_name: str
    replacement_pack_name: str
    depleted_cradle_name: str
    service_bay_name: str
    old_pack_cradle_binding_valid: bool
    old_pack_support_force_n: float
    old_pack_position_error_m: float
    old_pack_orientation_error_rad: float
    old_pack_speed_m_s: float
    old_pack_angular_speed_rad_s: float
    old_pack_grasp_connector_active: bool
    old_pack_bay_connector_active: bool
    replacement_bay_binding_valid: bool
    replacement_bay_latch_active: bool
    replacement_contact_force_n: float
    replacement_position_error_m: float
    replacement_orientation_error_rad: float
    replacement_relative_speed_m_s: float
    replacement_relative_angular_speed_rad_s: float
    replacement_grasp_connector_active: bool
    stand_latch_active: bool
    recipient_departure_distance_m: float
    recipient_speed_m_s: float
    recipient_angular_speed_rad_s: float
    postcheck_joint_name: str
    postcheck_start_tick: int
    postcheck_peak_tick: int
    postcheck_return_tick: int
    postcheck_peak_position_m: float
    postcheck_return_position_m: float
    postcheck_joint_speed_m_s: float
    old_pack_at_isolation: ServicePackAccounting
    old_pack_current: ServicePackAccounting
    replacement_before: ServicePackAccounting
    replacement_current: ServicePackAccounting
    installed_pack_name: str
    recipient_isolated: bool
    def __init__(self, recipient_robot_id: _Optional[bytes] = ..., old_pack_name: _Optional[str] = ..., replacement_pack_name: _Optional[str] = ..., depleted_cradle_name: _Optional[str] = ..., service_bay_name: _Optional[str] = ..., old_pack_cradle_binding_valid: _Optional[bool] = ..., old_pack_support_force_n: _Optional[float] = ..., old_pack_position_error_m: _Optional[float] = ..., old_pack_orientation_error_rad: _Optional[float] = ..., old_pack_speed_m_s: _Optional[float] = ..., old_pack_angular_speed_rad_s: _Optional[float] = ..., old_pack_grasp_connector_active: _Optional[bool] = ..., old_pack_bay_connector_active: _Optional[bool] = ..., replacement_bay_binding_valid: _Optional[bool] = ..., replacement_bay_latch_active: _Optional[bool] = ..., replacement_contact_force_n: _Optional[float] = ..., replacement_position_error_m: _Optional[float] = ..., replacement_orientation_error_rad: _Optional[float] = ..., replacement_relative_speed_m_s: _Optional[float] = ..., replacement_relative_angular_speed_rad_s: _Optional[float] = ..., replacement_grasp_connector_active: _Optional[bool] = ..., stand_latch_active: _Optional[bool] = ..., recipient_departure_distance_m: _Optional[float] = ..., recipient_speed_m_s: _Optional[float] = ..., recipient_angular_speed_rad_s: _Optional[float] = ..., postcheck_joint_name: _Optional[str] = ..., postcheck_start_tick: _Optional[int] = ..., postcheck_peak_tick: _Optional[int] = ..., postcheck_return_tick: _Optional[int] = ..., postcheck_peak_position_m: _Optional[float] = ..., postcheck_return_position_m: _Optional[float] = ..., postcheck_joint_speed_m_s: _Optional[float] = ..., old_pack_at_isolation: _Optional[_Union[ServicePackAccounting, _Mapping]] = ..., old_pack_current: _Optional[_Union[ServicePackAccounting, _Mapping]] = ..., replacement_before: _Optional[_Union[ServicePackAccounting, _Mapping]] = ..., replacement_current: _Optional[_Union[ServicePackAccounting, _Mapping]] = ..., installed_pack_name: _Optional[str] = ..., recipient_isolated: _Optional[bool] = ...) -> None: ...

class SimulationVerificationProfile(_message.Message):
    __slots__ = ("verifier_profile_sha256", "position_tolerance_m", "heading_tolerance_rad", "stopped_speed_m_s", "stopped_yaw_rate_rad_s", "stopped_duration_ticks", "max_observation_age_ticks", "max_position_uncertainty_m")
    VERIFIER_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    POSITION_TOLERANCE_M_FIELD_NUMBER: _ClassVar[int]
    HEADING_TOLERANCE_RAD_FIELD_NUMBER: _ClassVar[int]
    STOPPED_SPEED_M_S_FIELD_NUMBER: _ClassVar[int]
    STOPPED_YAW_RATE_RAD_S_FIELD_NUMBER: _ClassVar[int]
    STOPPED_DURATION_TICKS_FIELD_NUMBER: _ClassVar[int]
    MAX_OBSERVATION_AGE_TICKS_FIELD_NUMBER: _ClassVar[int]
    MAX_POSITION_UNCERTAINTY_M_FIELD_NUMBER: _ClassVar[int]
    verifier_profile_sha256: bytes
    position_tolerance_m: float
    heading_tolerance_rad: float
    stopped_speed_m_s: float
    stopped_yaw_rate_rad_s: float
    stopped_duration_ticks: int
    max_observation_age_ticks: int
    max_position_uncertainty_m: float
    def __init__(self, verifier_profile_sha256: _Optional[bytes] = ..., position_tolerance_m: _Optional[float] = ..., heading_tolerance_rad: _Optional[float] = ..., stopped_speed_m_s: _Optional[float] = ..., stopped_yaw_rate_rad_s: _Optional[float] = ..., stopped_duration_ticks: _Optional[int] = ..., max_observation_age_ticks: _Optional[int] = ..., max_position_uncertainty_m: _Optional[float] = ...) -> None: ...

class SimulationExecutionProfile(_message.Message):
    __slots__ = ("schema_version", "scene_sha256", "physics_profile_sha256", "driver_actor_id", "verifier_actor_id", "gateway_boot_id", "run_epoch", "authority_grant_id", "authority_epoch", "max_lease_duration_ns", "workers", "skills", "verification")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    PHYSICS_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    DRIVER_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    VERIFIER_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    GATEWAY_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    RUN_EPOCH_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_GRANT_ID_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    MAX_LEASE_DURATION_NS_FIELD_NUMBER: _ClassVar[int]
    WORKERS_FIELD_NUMBER: _ClassVar[int]
    SKILLS_FIELD_NUMBER: _ClassVar[int]
    VERIFICATION_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scene_sha256: bytes
    physics_profile_sha256: bytes
    driver_actor_id: bytes
    verifier_actor_id: bytes
    gateway_boot_id: bytes
    run_epoch: int
    authority_grant_id: bytes
    authority_epoch: int
    max_lease_duration_ns: int
    workers: _containers.RepeatedCompositeFieldContainer[SimulationWorkerBinding]
    skills: _containers.RepeatedCompositeFieldContainer[SimulationSkillBinding]
    verification: SimulationVerificationProfile
    def __init__(self, schema_version: _Optional[str] = ..., scene_sha256: _Optional[bytes] = ..., physics_profile_sha256: _Optional[bytes] = ..., driver_actor_id: _Optional[bytes] = ..., verifier_actor_id: _Optional[bytes] = ..., gateway_boot_id: _Optional[bytes] = ..., run_epoch: _Optional[int] = ..., authority_grant_id: _Optional[bytes] = ..., authority_epoch: _Optional[int] = ..., max_lease_duration_ns: _Optional[int] = ..., workers: _Optional[_Iterable[_Union[SimulationWorkerBinding, _Mapping]]] = ..., skills: _Optional[_Iterable[_Union[SimulationSkillBinding, _Mapping]]] = ..., verification: _Optional[_Union[SimulationVerificationProfile, _Mapping]] = ...) -> None: ...

class SimulationResourceFence(_message.Message):
    __slots__ = ("resource_name", "fence")
    RESOURCE_NAME_FIELD_NUMBER: _ClassVar[int]
    FENCE_FIELD_NUMBER: _ClassVar[int]
    resource_name: str
    fence: int
    def __init__(self, resource_name: _Optional[str] = ..., fence: _Optional[int] = ...) -> None: ...

class SimulationDecisionSnapshot(_message.Message):
    __slots__ = ("execution_profile_sha256", "authenticated_actor_id", "task_name", "task_revision", "robot_revision", "assignment_fence", "resource_fences", "manifest_activation_generation", "manifest_sha256", "authority_grant_id", "authority_epoch", "gateway_monotonic_ns", "expires_monotonic_ns", "policy_logic_version", "current_state_sha256", "run_tick", "policy_evaluation", "stage_name", "participants", "execution_profile_version")
    EXECUTION_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    AUTHENTICATED_ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    TASK_REVISION_FIELD_NUMBER: _ClassVar[int]
    ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    ASSIGNMENT_FENCE_FIELD_NUMBER: _ClassVar[int]
    RESOURCE_FENCES_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_ACTIVATION_GENERATION_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_GRANT_ID_FIELD_NUMBER: _ClassVar[int]
    AUTHORITY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    GATEWAY_MONOTONIC_NS_FIELD_NUMBER: _ClassVar[int]
    EXPIRES_MONOTONIC_NS_FIELD_NUMBER: _ClassVar[int]
    POLICY_LOGIC_VERSION_FIELD_NUMBER: _ClassVar[int]
    CURRENT_STATE_SHA256_FIELD_NUMBER: _ClassVar[int]
    RUN_TICK_FIELD_NUMBER: _ClassVar[int]
    POLICY_EVALUATION_FIELD_NUMBER: _ClassVar[int]
    STAGE_NAME_FIELD_NUMBER: _ClassVar[int]
    PARTICIPANTS_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_PROFILE_VERSION_FIELD_NUMBER: _ClassVar[int]
    execution_profile_sha256: bytes
    authenticated_actor_id: bytes
    task_name: str
    task_revision: int
    robot_revision: int
    assignment_fence: int
    resource_fences: _containers.RepeatedCompositeFieldContainer[SimulationResourceFence]
    manifest_activation_generation: int
    manifest_sha256: bytes
    authority_grant_id: bytes
    authority_epoch: int
    gateway_monotonic_ns: int
    expires_monotonic_ns: int
    policy_logic_version: str
    current_state_sha256: bytes
    run_tick: int
    policy_evaluation: SimulationCedarEvaluation
    stage_name: str
    participants: _containers.RepeatedCompositeFieldContainer[SimulationParticipantAuthority]
    execution_profile_version: str
    def __init__(self, execution_profile_sha256: _Optional[bytes] = ..., authenticated_actor_id: _Optional[bytes] = ..., task_name: _Optional[str] = ..., task_revision: _Optional[int] = ..., robot_revision: _Optional[int] = ..., assignment_fence: _Optional[int] = ..., resource_fences: _Optional[_Iterable[_Union[SimulationResourceFence, _Mapping]]] = ..., manifest_activation_generation: _Optional[int] = ..., manifest_sha256: _Optional[bytes] = ..., authority_grant_id: _Optional[bytes] = ..., authority_epoch: _Optional[int] = ..., gateway_monotonic_ns: _Optional[int] = ..., expires_monotonic_ns: _Optional[int] = ..., policy_logic_version: _Optional[str] = ..., current_state_sha256: _Optional[bytes] = ..., run_tick: _Optional[int] = ..., policy_evaluation: _Optional[_Union[SimulationCedarEvaluation, _Mapping]] = ..., stage_name: _Optional[str] = ..., participants: _Optional[_Iterable[_Union[SimulationParticipantAuthority, _Mapping]]] = ..., execution_profile_version: _Optional[str] = ...) -> None: ...

class SimulationCedarPolicy(_message.Message):
    __slots__ = ("schema_version", "policy_epoch", "execution_profile_sha256", "cedar_schema_json", "cedar_policy_text", "engine_version", "context_mapping_version", "policy_name", "policy_version")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    POLICY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    CEDAR_SCHEMA_JSON_FIELD_NUMBER: _ClassVar[int]
    CEDAR_POLICY_TEXT_FIELD_NUMBER: _ClassVar[int]
    ENGINE_VERSION_FIELD_NUMBER: _ClassVar[int]
    CONTEXT_MAPPING_VERSION_FIELD_NUMBER: _ClassVar[int]
    POLICY_NAME_FIELD_NUMBER: _ClassVar[int]
    POLICY_VERSION_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    policy_epoch: int
    execution_profile_sha256: bytes
    cedar_schema_json: bytes
    cedar_policy_text: str
    engine_version: str
    context_mapping_version: str
    policy_name: str
    policy_version: str
    def __init__(self, schema_version: _Optional[str] = ..., policy_epoch: _Optional[int] = ..., execution_profile_sha256: _Optional[bytes] = ..., cedar_schema_json: _Optional[bytes] = ..., cedar_policy_text: _Optional[str] = ..., engine_version: _Optional[str] = ..., context_mapping_version: _Optional[str] = ..., policy_name: _Optional[str] = ..., policy_version: _Optional[str] = ...) -> None: ...

class SimulationCedarEvaluation(_message.Message):
    __slots__ = ("policy_epoch", "policy_bundle_sha256", "request_json", "request_sha256", "result", "reason_policy_ids")
    POLICY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    POLICY_BUNDLE_SHA256_FIELD_NUMBER: _ClassVar[int]
    REQUEST_JSON_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    RESULT_FIELD_NUMBER: _ClassVar[int]
    REASON_POLICY_IDS_FIELD_NUMBER: _ClassVar[int]
    policy_epoch: int
    policy_bundle_sha256: bytes
    request_json: bytes
    request_sha256: bytes
    result: _authorization_pb2.EvaluationResult
    reason_policy_ids: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, policy_epoch: _Optional[int] = ..., policy_bundle_sha256: _Optional[bytes] = ..., request_json: _Optional[bytes] = ..., request_sha256: _Optional[bytes] = ..., result: _Optional[_Union[_authorization_pb2.EvaluationResult, str]] = ..., reason_policy_ids: _Optional[_Iterable[str]] = ...) -> None: ...

class SimulationExecutionRequested(_message.Message):
    __slots__ = ("intent", "proposal", "decision", "input", "command", "decision_input_blake3")
    INTENT_FIELD_NUMBER: _ClassVar[int]
    PROPOSAL_FIELD_NUMBER: _ClassVar[int]
    DECISION_FIELD_NUMBER: _ClassVar[int]
    INPUT_FIELD_NUMBER: _ClassVar[int]
    COMMAND_FIELD_NUMBER: _ClassVar[int]
    DECISION_INPUT_BLAKE3_FIELD_NUMBER: _ClassVar[int]
    intent: WorkerIntent
    proposal: _authorization_pb2.ActionProposal
    decision: _authorization_pb2.AuthorizationDecision
    input: SimulationDecisionSnapshot
    command: SkillCommand
    decision_input_blake3: bytes
    def __init__(self, intent: _Optional[_Union[WorkerIntent, _Mapping]] = ..., proposal: _Optional[_Union[_authorization_pb2.ActionProposal, _Mapping]] = ..., decision: _Optional[_Union[_authorization_pb2.AuthorizationDecision, _Mapping]] = ..., input: _Optional[_Union[SimulationDecisionSnapshot, _Mapping]] = ..., command: _Optional[_Union[SkillCommand, _Mapping]] = ..., decision_input_blake3: _Optional[bytes] = ...) -> None: ...

class SimulationExecutionReported(_message.Message):
    __slots__ = ("report", "report_event_id")
    REPORT_FIELD_NUMBER: _ClassVar[int]
    REPORT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    report: AdapterReport
    report_event_id: bytes
    def __init__(self, report: _Optional[_Union[AdapterReport, _Mapping]] = ..., report_event_id: _Optional[bytes] = ...) -> None: ...

class SimulationExecutionVerified(_message.Message):
    __slots__ = ("verification", "outcome", "outcome_event_id", "observation_event_ids", "stage_name", "execution_profile_version")
    VERIFICATION_FIELD_NUMBER: _ClassVar[int]
    OUTCOME_FIELD_NUMBER: _ClassVar[int]
    OUTCOME_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_EVENT_IDS_FIELD_NUMBER: _ClassVar[int]
    STAGE_NAME_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_PROFILE_VERSION_FIELD_NUMBER: _ClassVar[int]
    verification: VerificationResult
    outcome: _authorization_pb2.ActionOutcome
    outcome_event_id: bytes
    observation_event_ids: _containers.RepeatedScalarFieldContainer[bytes]
    stage_name: str
    execution_profile_version: str
    def __init__(self, verification: _Optional[_Union[VerificationResult, _Mapping]] = ..., outcome: _Optional[_Union[_authorization_pb2.ActionOutcome, _Mapping]] = ..., outcome_event_id: _Optional[bytes] = ..., observation_event_ids: _Optional[_Iterable[bytes]] = ..., stage_name: _Optional[str] = ..., execution_profile_version: _Optional[str] = ...) -> None: ...

class GatewayFrame(_message.Message):
    __slots__ = ("schema_version", "credential_name", "sequence", "request_id", "gateway_boot_id", "session_nonce", "authentication_tag", "hello", "initialize", "grant", "execute", "observe", "cancel", "reconcile", "presentation", "shutdown", "reply", "revoke", "generation_transition", "freeze", "restore_transition")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    CREDENTIAL_NAME_FIELD_NUMBER: _ClassVar[int]
    SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    REQUEST_ID_FIELD_NUMBER: _ClassVar[int]
    GATEWAY_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    SESSION_NONCE_FIELD_NUMBER: _ClassVar[int]
    AUTHENTICATION_TAG_FIELD_NUMBER: _ClassVar[int]
    HELLO_FIELD_NUMBER: _ClassVar[int]
    INITIALIZE_FIELD_NUMBER: _ClassVar[int]
    GRANT_FIELD_NUMBER: _ClassVar[int]
    EXECUTE_FIELD_NUMBER: _ClassVar[int]
    OBSERVE_FIELD_NUMBER: _ClassVar[int]
    CANCEL_FIELD_NUMBER: _ClassVar[int]
    RECONCILE_FIELD_NUMBER: _ClassVar[int]
    PRESENTATION_FIELD_NUMBER: _ClassVar[int]
    SHUTDOWN_FIELD_NUMBER: _ClassVar[int]
    REPLY_FIELD_NUMBER: _ClassVar[int]
    REVOKE_FIELD_NUMBER: _ClassVar[int]
    GENERATION_TRANSITION_FIELD_NUMBER: _ClassVar[int]
    FREEZE_FIELD_NUMBER: _ClassVar[int]
    RESTORE_TRANSITION_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    credential_name: str
    sequence: int
    request_id: bytes
    gateway_boot_id: bytes
    session_nonce: bytes
    authentication_tag: bytes
    hello: GatewayHello
    initialize: GatewayInitialize
    grant: GatewayGrant
    execute: SkillCommand
    observe: GatewayObserve
    cancel: GatewayCancel
    reconcile: GatewayReconcile
    presentation: GatewayPresentation
    shutdown: GatewayShutdown
    reply: GatewayReply
    revoke: GatewayRevoke
    generation_transition: GatewayGenerationTransition
    freeze: GatewayFreeze
    restore_transition: GatewayRestoreTransition
    def __init__(self, schema_version: _Optional[str] = ..., credential_name: _Optional[str] = ..., sequence: _Optional[int] = ..., request_id: _Optional[bytes] = ..., gateway_boot_id: _Optional[bytes] = ..., session_nonce: _Optional[bytes] = ..., authentication_tag: _Optional[bytes] = ..., hello: _Optional[_Union[GatewayHello, _Mapping]] = ..., initialize: _Optional[_Union[GatewayInitialize, _Mapping]] = ..., grant: _Optional[_Union[GatewayGrant, _Mapping]] = ..., execute: _Optional[_Union[SkillCommand, _Mapping]] = ..., observe: _Optional[_Union[GatewayObserve, _Mapping]] = ..., cancel: _Optional[_Union[GatewayCancel, _Mapping]] = ..., reconcile: _Optional[_Union[GatewayReconcile, _Mapping]] = ..., presentation: _Optional[_Union[GatewayPresentation, _Mapping]] = ..., shutdown: _Optional[_Union[GatewayShutdown, _Mapping]] = ..., reply: _Optional[_Union[GatewayReply, _Mapping]] = ..., revoke: _Optional[_Union[GatewayRevoke, _Mapping]] = ..., generation_transition: _Optional[_Union[GatewayGenerationTransition, _Mapping]] = ..., freeze: _Optional[_Union[GatewayFreeze, _Mapping]] = ..., restore_transition: _Optional[_Union[GatewayRestoreTransition, _Mapping]] = ...) -> None: ...

class GatewayHello(_message.Message):
    __slots__ = ("client_nonce",)
    CLIENT_NONCE_FIELD_NUMBER: _ClassVar[int]
    client_nonce: bytes
    def __init__(self, client_nonce: _Optional[bytes] = ...) -> None: ...

class GatewayRobotBinding(_message.Message):
    __slots__ = ("robot_id", "robot_name", "assignment_fence")
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_NAME_FIELD_NUMBER: _ClassVar[int]
    ASSIGNMENT_FENCE_FIELD_NUMBER: _ClassVar[int]
    robot_id: bytes
    robot_name: str
    assignment_fence: int
    def __init__(self, robot_id: _Optional[bytes] = ..., robot_name: _Optional[str] = ..., assignment_fence: _Optional[int] = ...) -> None: ...

class GatewaySkillBinding(_message.Message):
    __slots__ = ("binding", "resources")
    BINDING_FIELD_NUMBER: _ClassVar[int]
    RESOURCES_FIELD_NUMBER: _ClassVar[int]
    binding: SimulationSkillBinding
    resources: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, binding: _Optional[_Union[SimulationSkillBinding, _Mapping]] = ..., resources: _Optional[_Iterable[str]] = ...) -> None: ...

class GatewayInitialize(_message.Message):
    __slots__ = ("scope", "run_epoch", "scene_sha256", "source_profile_sha256", "model_sha256", "static_scene_sha256", "static_scene_mjcf", "coordinator_generation", "policy_epoch", "robots", "skills", "max_lease_duration_ns", "mechanisms_profile_sha256", "execution_profile_version")
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    RUN_EPOCH_FIELD_NUMBER: _ClassVar[int]
    SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    SOURCE_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    MODEL_SHA256_FIELD_NUMBER: _ClassVar[int]
    STATIC_SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    STATIC_SCENE_MJCF_FIELD_NUMBER: _ClassVar[int]
    COORDINATOR_GENERATION_FIELD_NUMBER: _ClassVar[int]
    POLICY_EPOCH_FIELD_NUMBER: _ClassVar[int]
    ROBOTS_FIELD_NUMBER: _ClassVar[int]
    SKILLS_FIELD_NUMBER: _ClassVar[int]
    MAX_LEASE_DURATION_NS_FIELD_NUMBER: _ClassVar[int]
    MECHANISMS_PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_PROFILE_VERSION_FIELD_NUMBER: _ClassVar[int]
    scope: Scope
    run_epoch: int
    scene_sha256: bytes
    source_profile_sha256: bytes
    model_sha256: bytes
    static_scene_sha256: bytes
    static_scene_mjcf: bytes
    coordinator_generation: int
    policy_epoch: int
    robots: _containers.RepeatedCompositeFieldContainer[GatewayRobotBinding]
    skills: _containers.RepeatedCompositeFieldContainer[GatewaySkillBinding]
    max_lease_duration_ns: int
    mechanisms_profile_sha256: bytes
    execution_profile_version: str
    def __init__(self, scope: _Optional[_Union[Scope, _Mapping]] = ..., run_epoch: _Optional[int] = ..., scene_sha256: _Optional[bytes] = ..., source_profile_sha256: _Optional[bytes] = ..., model_sha256: _Optional[bytes] = ..., static_scene_sha256: _Optional[bytes] = ..., static_scene_mjcf: _Optional[bytes] = ..., coordinator_generation: _Optional[int] = ..., policy_epoch: _Optional[int] = ..., robots: _Optional[_Iterable[_Union[GatewayRobotBinding, _Mapping]]] = ..., skills: _Optional[_Iterable[_Union[GatewaySkillBinding, _Mapping]]] = ..., max_lease_duration_ns: _Optional[int] = ..., mechanisms_profile_sha256: _Optional[bytes] = ..., execution_profile_version: _Optional[str] = ...) -> None: ...

class GatewayGrant(_message.Message):
    __slots__ = ("command",)
    COMMAND_FIELD_NUMBER: _ClassVar[int]
    command: SkillCommand
    def __init__(self, command: _Optional[_Union[SkillCommand, _Mapping]] = ...) -> None: ...

class GatewayObserve(_message.Message):
    __slots__ = ("robot_ids",)
    ROBOT_IDS_FIELD_NUMBER: _ClassVar[int]
    robot_ids: _containers.RepeatedScalarFieldContainer[bytes]
    def __init__(self, robot_ids: _Optional[_Iterable[bytes]] = ...) -> None: ...

class GatewayCancel(_message.Message):
    __slots__ = ("execution_id",)
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    execution_id: bytes
    def __init__(self, execution_id: _Optional[bytes] = ...) -> None: ...

class GatewayReconcile(_message.Message):
    __slots__ = ("execution_ids",)
    EXECUTION_IDS_FIELD_NUMBER: _ClassVar[int]
    execution_ids: _containers.RepeatedScalarFieldContainer[bytes]
    def __init__(self, execution_ids: _Optional[_Iterable[bytes]] = ...) -> None: ...

class GatewayRevoke(_message.Message):
    __slots__ = ("lease_ids", "reason")
    LEASE_IDS_FIELD_NUMBER: _ClassVar[int]
    REASON_FIELD_NUMBER: _ClassVar[int]
    lease_ids: _containers.RepeatedScalarFieldContainer[bytes]
    reason: str
    def __init__(self, lease_ids: _Optional[_Iterable[bytes]] = ..., reason: _Optional[str] = ...) -> None: ...

class GatewayPresentation(_message.Message):
    __slots__ = ()
    def __init__(self) -> None: ...

class GatewayShutdown(_message.Message):
    __slots__ = ()
    def __init__(self) -> None: ...

class GatewayExecutionReconciliation(_message.Message):
    __slots__ = ("execution_id", "report_cursor", "report_sha256")
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    REPORT_CURSOR_FIELD_NUMBER: _ClassVar[int]
    REPORT_SHA256_FIELD_NUMBER: _ClassVar[int]
    execution_id: bytes
    report_cursor: int
    report_sha256: bytes
    def __init__(self, execution_id: _Optional[bytes] = ..., report_cursor: _Optional[int] = ..., report_sha256: _Optional[bytes] = ...) -> None: ...

class GatewayGenerationTransition(_message.Message):
    __slots__ = ("transition_id", "configuration_sha256", "expected_generation", "next_generation", "phase", "reconciled")
    TRANSITION_ID_FIELD_NUMBER: _ClassVar[int]
    CONFIGURATION_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_GENERATION_FIELD_NUMBER: _ClassVar[int]
    NEXT_GENERATION_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    RECONCILED_FIELD_NUMBER: _ClassVar[int]
    transition_id: bytes
    configuration_sha256: bytes
    expected_generation: int
    next_generation: int
    phase: GatewayGenerationPhase
    reconciled: _containers.RepeatedCompositeFieldContainer[GatewayExecutionReconciliation]
    def __init__(self, transition_id: _Optional[bytes] = ..., configuration_sha256: _Optional[bytes] = ..., expected_generation: _Optional[int] = ..., next_generation: _Optional[int] = ..., phase: _Optional[_Union[GatewayGenerationPhase, str]] = ..., reconciled: _Optional[_Iterable[_Union[GatewayExecutionReconciliation, _Mapping]]] = ...) -> None: ...

class GatewayGenerationState(_message.Message):
    __slots__ = ("transition_id", "current_generation", "dispatch_blocked", "required_reconciliation")
    TRANSITION_ID_FIELD_NUMBER: _ClassVar[int]
    CURRENT_GENERATION_FIELD_NUMBER: _ClassVar[int]
    DISPATCH_BLOCKED_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_RECONCILIATION_FIELD_NUMBER: _ClassVar[int]
    transition_id: bytes
    current_generation: int
    dispatch_blocked: bool
    required_reconciliation: _containers.RepeatedCompositeFieldContainer[GatewayExecutionReconciliation]
    def __init__(self, transition_id: _Optional[bytes] = ..., current_generation: _Optional[int] = ..., dispatch_blocked: _Optional[bool] = ..., required_reconciliation: _Optional[_Iterable[_Union[GatewayExecutionReconciliation, _Mapping]]] = ...) -> None: ...

class GatewayFreeze(_message.Message):
    __slots__ = ("checkpoint_id", "configuration_sha256", "expected_generation")
    CHECKPOINT_ID_FIELD_NUMBER: _ClassVar[int]
    CONFIGURATION_SHA256_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_GENERATION_FIELD_NUMBER: _ClassVar[int]
    checkpoint_id: bytes
    configuration_sha256: bytes
    expected_generation: int
    def __init__(self, checkpoint_id: _Optional[bytes] = ..., configuration_sha256: _Optional[bytes] = ..., expected_generation: _Optional[int] = ...) -> None: ...

class GatewayFrozenCut(_message.Message):
    __slots__ = ("checkpoint_id", "cut_sha256", "original_boot_id", "configuration_sha256", "time", "reports", "report_cursor")
    CHECKPOINT_ID_FIELD_NUMBER: _ClassVar[int]
    CUT_SHA256_FIELD_NUMBER: _ClassVar[int]
    ORIGINAL_BOOT_ID_FIELD_NUMBER: _ClassVar[int]
    CONFIGURATION_SHA256_FIELD_NUMBER: _ClassVar[int]
    TIME_FIELD_NUMBER: _ClassVar[int]
    REPORTS_FIELD_NUMBER: _ClassVar[int]
    REPORT_CURSOR_FIELD_NUMBER: _ClassVar[int]
    checkpoint_id: bytes
    cut_sha256: bytes
    original_boot_id: bytes
    configuration_sha256: bytes
    time: SimulationTime
    reports: _containers.RepeatedCompositeFieldContainer[GatewayExecutionReconciliation]
    report_cursor: int
    def __init__(self, checkpoint_id: _Optional[bytes] = ..., cut_sha256: _Optional[bytes] = ..., original_boot_id: _Optional[bytes] = ..., configuration_sha256: _Optional[bytes] = ..., time: _Optional[_Union[SimulationTime, _Mapping]] = ..., reports: _Optional[_Iterable[_Union[GatewayExecutionReconciliation, _Mapping]]] = ..., report_cursor: _Optional[int] = ...) -> None: ...

class GatewayRestoreTransition(_message.Message):
    __slots__ = ("binding", "phase", "canonical_commit_event_id", "canonical_commit_event_sha256")
    BINDING_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_COMMIT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_COMMIT_EVENT_SHA256_FIELD_NUMBER: _ClassVar[int]
    binding: SimulationRestoreBinding
    phase: GatewayRestorePhase
    canonical_commit_event_id: bytes
    canonical_commit_event_sha256: bytes
    def __init__(self, binding: _Optional[_Union[SimulationRestoreBinding, _Mapping]] = ..., phase: _Optional[_Union[GatewayRestorePhase, str]] = ..., canonical_commit_event_id: _Optional[bytes] = ..., canonical_commit_event_sha256: _Optional[bytes] = ...) -> None: ...

class GatewayRestoreState(_message.Message):
    __slots__ = ("transition_id", "binding_sha256", "phase", "dispatch_blocked", "canonical_commit_event_id", "canonical_commit_event_sha256")
    TRANSITION_ID_FIELD_NUMBER: _ClassVar[int]
    BINDING_SHA256_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    DISPATCH_BLOCKED_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_COMMIT_EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    CANONICAL_COMMIT_EVENT_SHA256_FIELD_NUMBER: _ClassVar[int]
    transition_id: bytes
    binding_sha256: bytes
    phase: GatewayRestorePhase
    dispatch_blocked: bool
    canonical_commit_event_id: bytes
    canonical_commit_event_sha256: bytes
    def __init__(self, transition_id: _Optional[bytes] = ..., binding_sha256: _Optional[bytes] = ..., phase: _Optional[_Union[GatewayRestorePhase, str]] = ..., dispatch_blocked: _Optional[bool] = ..., canonical_commit_event_id: _Optional[bytes] = ..., canonical_commit_event_sha256: _Optional[bytes] = ...) -> None: ...

class GatewayReply(_message.Message):
    __slots__ = ("gateway_monotonic_ns", "hello", "ready", "grant", "reports", "observations", "presentation", "error", "ack", "generation", "frozen_cut", "restored", "status")
    GATEWAY_MONOTONIC_NS_FIELD_NUMBER: _ClassVar[int]
    HELLO_FIELD_NUMBER: _ClassVar[int]
    READY_FIELD_NUMBER: _ClassVar[int]
    GRANT_FIELD_NUMBER: _ClassVar[int]
    REPORTS_FIELD_NUMBER: _ClassVar[int]
    OBSERVATIONS_FIELD_NUMBER: _ClassVar[int]
    PRESENTATION_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    ACK_FIELD_NUMBER: _ClassVar[int]
    GENERATION_FIELD_NUMBER: _ClassVar[int]
    FROZEN_CUT_FIELD_NUMBER: _ClassVar[int]
    RESTORED_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    gateway_monotonic_ns: int
    hello: GatewayHelloReply
    ready: GatewayReady
    grant: SkillCommand
    reports: GatewayReports
    observations: GatewayObservations
    presentation: GatewayPresentationFrame
    error: Error
    ack: GatewayAck
    generation: GatewayGenerationState
    frozen_cut: GatewayFrozenCut
    restored: GatewayRestoreState
    status: GatewayStatus
    def __init__(self, gateway_monotonic_ns: _Optional[int] = ..., hello: _Optional[_Union[GatewayHelloReply, _Mapping]] = ..., ready: _Optional[_Union[GatewayReady, _Mapping]] = ..., grant: _Optional[_Union[SkillCommand, _Mapping]] = ..., reports: _Optional[_Union[GatewayReports, _Mapping]] = ..., observations: _Optional[_Union[GatewayObservations, _Mapping]] = ..., presentation: _Optional[_Union[GatewayPresentationFrame, _Mapping]] = ..., error: _Optional[_Union[Error, _Mapping]] = ..., ack: _Optional[_Union[GatewayAck, _Mapping]] = ..., generation: _Optional[_Union[GatewayGenerationState, _Mapping]] = ..., frozen_cut: _Optional[_Union[GatewayFrozenCut, _Mapping]] = ..., restored: _Optional[_Union[GatewayRestoreState, _Mapping]] = ..., status: _Optional[_Union[GatewayStatus, _Mapping]] = ...) -> None: ...

class GatewayStatus(_message.Message):
    __slots__ = ("time", "dispatch_fault", "configuration_sha256")
    TIME_FIELD_NUMBER: _ClassVar[int]
    DISPATCH_FAULT_FIELD_NUMBER: _ClassVar[int]
    CONFIGURATION_SHA256_FIELD_NUMBER: _ClassVar[int]
    time: SimulationTime
    dispatch_fault: bool
    configuration_sha256: bytes
    def __init__(self, time: _Optional[_Union[SimulationTime, _Mapping]] = ..., dispatch_fault: _Optional[bool] = ..., configuration_sha256: _Optional[bytes] = ...) -> None: ...

class GatewayHelloReply(_message.Message):
    __slots__ = ("client_nonce", "adapter_id", "initialized", "configuration_sha256")
    CLIENT_NONCE_FIELD_NUMBER: _ClassVar[int]
    ADAPTER_ID_FIELD_NUMBER: _ClassVar[int]
    INITIALIZED_FIELD_NUMBER: _ClassVar[int]
    CONFIGURATION_SHA256_FIELD_NUMBER: _ClassVar[int]
    client_nonce: bytes
    adapter_id: str
    initialized: bool
    configuration_sha256: bytes
    def __init__(self, client_nonce: _Optional[bytes] = ..., adapter_id: _Optional[str] = ..., initialized: _Optional[bool] = ..., configuration_sha256: _Optional[bytes] = ...) -> None: ...

class GatewayReady(_message.Message):
    __slots__ = ("configuration_sha256",)
    CONFIGURATION_SHA256_FIELD_NUMBER: _ClassVar[int]
    configuration_sha256: bytes
    def __init__(self, configuration_sha256: _Optional[bytes] = ...) -> None: ...

class GatewayReports(_message.Message):
    __slots__ = ("reports",)
    REPORTS_FIELD_NUMBER: _ClassVar[int]
    reports: _containers.RepeatedCompositeFieldContainer[AdapterReport]
    def __init__(self, reports: _Optional[_Iterable[_Union[AdapterReport, _Mapping]]] = ...) -> None: ...

class GatewayObservations(_message.Message):
    __slots__ = ("observations",)
    OBSERVATIONS_FIELD_NUMBER: _ClassVar[int]
    observations: _containers.RepeatedCompositeFieldContainer[RobotObservation]
    def __init__(self, observations: _Optional[_Iterable[_Union[RobotObservation, _Mapping]]] = ...) -> None: ...

class GatewayPresentationFrame(_message.Message):
    __slots__ = ("time", "scene_sha256", "bodies", "workers")
    TIME_FIELD_NUMBER: _ClassVar[int]
    SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    BODIES_FIELD_NUMBER: _ClassVar[int]
    WORKERS_FIELD_NUMBER: _ClassVar[int]
    time: SimulationTime
    scene_sha256: bytes
    bodies: _containers.RepeatedCompositeFieldContainer[PresentationBody]
    workers: _containers.RepeatedCompositeFieldContainer[PresentationWorkerTelemetry]
    def __init__(self, time: _Optional[_Union[SimulationTime, _Mapping]] = ..., scene_sha256: _Optional[bytes] = ..., bodies: _Optional[_Iterable[_Union[PresentationBody, _Mapping]]] = ..., workers: _Optional[_Iterable[_Union[PresentationWorkerTelemetry, _Mapping]]] = ...) -> None: ...

class GatewayAck(_message.Message):
    __slots__ = ()
    def __init__(self) -> None: ...

class MissionContextRequest(_message.Message):
    __slots__ = ("mission_id", "after_task_name", "expected_mission_sequence", "max_tasks", "max_response_bytes")
    MISSION_ID_FIELD_NUMBER: _ClassVar[int]
    AFTER_TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    MAX_TASKS_FIELD_NUMBER: _ClassVar[int]
    MAX_RESPONSE_BYTES_FIELD_NUMBER: _ClassVar[int]
    mission_id: bytes
    after_task_name: str
    expected_mission_sequence: int
    max_tasks: int
    max_response_bytes: int
    def __init__(self, mission_id: _Optional[bytes] = ..., after_task_name: _Optional[str] = ..., expected_mission_sequence: _Optional[int] = ..., max_tasks: _Optional[int] = ..., max_response_bytes: _Optional[int] = ...) -> None: ...

class MissionContext(_message.Message):
    __slots__ = ("schema_version", "scope", "goal_sha256", "design_sha256", "scene_sha256", "profile_sha256", "mission_sequence", "coordinator_generation", "tasks", "next_task_name", "has_more", "evidence_class")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    GOAL_SHA256_FIELD_NUMBER: _ClassVar[int]
    DESIGN_SHA256_FIELD_NUMBER: _ClassVar[int]
    SCENE_SHA256_FIELD_NUMBER: _ClassVar[int]
    PROFILE_SHA256_FIELD_NUMBER: _ClassVar[int]
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    COORDINATOR_GENERATION_FIELD_NUMBER: _ClassVar[int]
    TASKS_FIELD_NUMBER: _ClassVar[int]
    NEXT_TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    HAS_MORE_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_CLASS_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    goal_sha256: bytes
    design_sha256: bytes
    scene_sha256: bytes
    profile_sha256: bytes
    mission_sequence: int
    coordinator_generation: int
    tasks: _containers.RepeatedCompositeFieldContainer[MissionTaskContext]
    next_task_name: str
    has_more: bool
    evidence_class: str
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., goal_sha256: _Optional[bytes] = ..., design_sha256: _Optional[bytes] = ..., scene_sha256: _Optional[bytes] = ..., profile_sha256: _Optional[bytes] = ..., mission_sequence: _Optional[int] = ..., coordinator_generation: _Optional[int] = ..., tasks: _Optional[_Iterable[_Union[MissionTaskContext, _Mapping]]] = ..., next_task_name: _Optional[str] = ..., has_more: _Optional[bool] = ..., evidence_class: _Optional[str] = ...) -> None: ...

class MissionTaskContext(_message.Message):
    __slots__ = ("task_name", "state", "task_revision", "assigned_robot_id", "skills", "resources", "latest_execution", "stages")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    STATE_FIELD_NUMBER: _ClassVar[int]
    TASK_REVISION_FIELD_NUMBER: _ClassVar[int]
    ASSIGNED_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    SKILLS_FIELD_NUMBER: _ClassVar[int]
    RESOURCES_FIELD_NUMBER: _ClassVar[int]
    LATEST_EXECUTION_FIELD_NUMBER: _ClassVar[int]
    STAGES_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    state: TaskState
    task_revision: int
    assigned_robot_id: bytes
    skills: _containers.RepeatedCompositeFieldContainer[MissionTaskSkill]
    resources: _containers.RepeatedCompositeFieldContainer[MissionTaskResource]
    latest_execution: MissionExecutionSummary
    stages: _containers.RepeatedCompositeFieldContainer[MissionTaskStageContext]
    def __init__(self, task_name: _Optional[str] = ..., state: _Optional[_Union[TaskState, str]] = ..., task_revision: _Optional[int] = ..., assigned_robot_id: _Optional[bytes] = ..., skills: _Optional[_Iterable[_Union[MissionTaskSkill, _Mapping]]] = ..., resources: _Optional[_Iterable[_Union[MissionTaskResource, _Mapping]]] = ..., latest_execution: _Optional[_Union[MissionExecutionSummary, _Mapping]] = ..., stages: _Optional[_Iterable[_Union[MissionTaskStageContext, _Mapping]]] = ...) -> None: ...

class MissionTaskStageContext(_message.Message):
    __slots__ = ("definition", "status", "execution_id", "revision", "primary_robot_id", "partner_robot_id", "partner_consent_current", "primary_robot_revision", "partner_robot_revision")
    DEFINITION_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    PRIMARY_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PARTNER_CONSENT_CURRENT_FIELD_NUMBER: _ClassVar[int]
    PRIMARY_ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    definition: SimulationTaskStage
    status: str
    execution_id: bytes
    revision: int
    primary_robot_id: bytes
    partner_robot_id: bytes
    partner_consent_current: bool
    primary_robot_revision: int
    partner_robot_revision: int
    def __init__(self, definition: _Optional[_Union[SimulationTaskStage, _Mapping]] = ..., status: _Optional[str] = ..., execution_id: _Optional[bytes] = ..., revision: _Optional[int] = ..., primary_robot_id: _Optional[bytes] = ..., partner_robot_id: _Optional[bytes] = ..., partner_consent_current: _Optional[bool] = ..., primary_robot_revision: _Optional[int] = ..., partner_robot_revision: _Optional[int] = ...) -> None: ...

class MissionTaskSkill(_message.Message):
    __slots__ = ("robot_id", "robot_revision", "request", "robot_available", "stage_name", "partner_robot_id", "partner_robot_revision", "partner_consent_current")
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    REQUEST_FIELD_NUMBER: _ClassVar[int]
    ROBOT_AVAILABLE_FIELD_NUMBER: _ClassVar[int]
    STAGE_NAME_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    PARTNER_ROBOT_REVISION_FIELD_NUMBER: _ClassVar[int]
    PARTNER_CONSENT_CURRENT_FIELD_NUMBER: _ClassVar[int]
    robot_id: bytes
    robot_revision: int
    request: SkillRequest
    robot_available: bool
    stage_name: str
    partner_robot_id: bytes
    partner_robot_revision: int
    partner_consent_current: bool
    def __init__(self, robot_id: _Optional[bytes] = ..., robot_revision: _Optional[int] = ..., request: _Optional[_Union[SkillRequest, _Mapping]] = ..., robot_available: _Optional[bool] = ..., stage_name: _Optional[str] = ..., partner_robot_id: _Optional[bytes] = ..., partner_robot_revision: _Optional[int] = ..., partner_consent_current: _Optional[bool] = ...) -> None: ...

class MissionTaskResource(_message.Message):
    __slots__ = ("resource_name", "available", "held_by_task")
    RESOURCE_NAME_FIELD_NUMBER: _ClassVar[int]
    AVAILABLE_FIELD_NUMBER: _ClassVar[int]
    HELD_BY_TASK_FIELD_NUMBER: _ClassVar[int]
    resource_name: str
    available: bool
    held_by_task: bool
    def __init__(self, resource_name: _Optional[str] = ..., available: _Optional[bool] = ..., held_by_task: _Optional[bool] = ...) -> None: ...

class MissionDecisionContext(_message.Message):
    __slots__ = ("proposal_id", "decision_id", "execution_id", "final_decision", "reason_codes")
    PROPOSAL_ID_FIELD_NUMBER: _ClassVar[int]
    DECISION_ID_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    FINAL_DECISION_FIELD_NUMBER: _ClassVar[int]
    REASON_CODES_FIELD_NUMBER: _ClassVar[int]
    proposal_id: bytes
    decision_id: bytes
    execution_id: bytes
    final_decision: _common_pb2.Decision
    reason_codes: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, proposal_id: _Optional[bytes] = ..., decision_id: _Optional[bytes] = ..., execution_id: _Optional[bytes] = ..., final_decision: _Optional[_Union[_common_pb2.Decision, str]] = ..., reason_codes: _Optional[_Iterable[str]] = ...) -> None: ...

class MissionReportContext(_message.Message):
    __slots__ = ("report_cursor", "phase", "sample_time", "produced_at")
    REPORT_CURSOR_FIELD_NUMBER: _ClassVar[int]
    PHASE_FIELD_NUMBER: _ClassVar[int]
    SAMPLE_TIME_FIELD_NUMBER: _ClassVar[int]
    PRODUCED_AT_FIELD_NUMBER: _ClassVar[int]
    report_cursor: int
    phase: AdapterPhase
    sample_time: SimulationTime
    produced_at: _timestamp_pb2.Timestamp
    def __init__(self, report_cursor: _Optional[int] = ..., phase: _Optional[_Union[AdapterPhase, str]] = ..., sample_time: _Optional[_Union[SimulationTime, _Mapping]] = ..., produced_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class MissionOutcomeContext(_message.Message):
    __slots__ = ("outcome_id", "verification_id", "status", "verdict", "failure_codes", "started_at", "ended_at", "observation_ids", "task_revision")
    OUTCOME_ID_FIELD_NUMBER: _ClassVar[int]
    VERIFICATION_ID_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    VERDICT_FIELD_NUMBER: _ClassVar[int]
    FAILURE_CODES_FIELD_NUMBER: _ClassVar[int]
    STARTED_AT_FIELD_NUMBER: _ClassVar[int]
    ENDED_AT_FIELD_NUMBER: _ClassVar[int]
    OBSERVATION_IDS_FIELD_NUMBER: _ClassVar[int]
    TASK_REVISION_FIELD_NUMBER: _ClassVar[int]
    outcome_id: bytes
    verification_id: bytes
    status: _authorization_pb2.ActionOutcomeStatus
    verdict: EffectVerdict
    failure_codes: _containers.RepeatedScalarFieldContainer[str]
    started_at: _timestamp_pb2.Timestamp
    ended_at: _timestamp_pb2.Timestamp
    observation_ids: _containers.RepeatedScalarFieldContainer[bytes]
    task_revision: int
    def __init__(self, outcome_id: _Optional[bytes] = ..., verification_id: _Optional[bytes] = ..., status: _Optional[_Union[_authorization_pb2.ActionOutcomeStatus, str]] = ..., verdict: _Optional[_Union[EffectVerdict, str]] = ..., failure_codes: _Optional[_Iterable[str]] = ..., started_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., ended_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., observation_ids: _Optional[_Iterable[bytes]] = ..., task_revision: _Optional[int] = ...) -> None: ...

class MissionExecutionSummary(_message.Message):
    __slots__ = ("decision", "command_delivery", "latest_report", "latest_outcome")
    DECISION_FIELD_NUMBER: _ClassVar[int]
    COMMAND_DELIVERY_FIELD_NUMBER: _ClassVar[int]
    LATEST_REPORT_FIELD_NUMBER: _ClassVar[int]
    LATEST_OUTCOME_FIELD_NUMBER: _ClassVar[int]
    decision: MissionDecisionContext
    command_delivery: CommandDeliveryState
    latest_report: MissionReportContext
    latest_outcome: MissionOutcomeContext
    def __init__(self, decision: _Optional[_Union[MissionDecisionContext, _Mapping]] = ..., command_delivery: _Optional[_Union[CommandDeliveryState, str]] = ..., latest_report: _Optional[_Union[MissionReportContext, _Mapping]] = ..., latest_outcome: _Optional[_Union[MissionOutcomeContext, _Mapping]] = ...) -> None: ...

class MissionExecutionEntry(_message.Message):
    __slots__ = ("mission_sequence", "event_id", "decision", "report", "outcome")
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    EVENT_ID_FIELD_NUMBER: _ClassVar[int]
    DECISION_FIELD_NUMBER: _ClassVar[int]
    REPORT_FIELD_NUMBER: _ClassVar[int]
    OUTCOME_FIELD_NUMBER: _ClassVar[int]
    mission_sequence: int
    event_id: bytes
    decision: MissionDecisionContext
    report: MissionReportContext
    outcome: MissionOutcomeContext
    def __init__(self, mission_sequence: _Optional[int] = ..., event_id: _Optional[bytes] = ..., decision: _Optional[_Union[MissionDecisionContext, _Mapping]] = ..., report: _Optional[_Union[MissionReportContext, _Mapping]] = ..., outcome: _Optional[_Union[MissionOutcomeContext, _Mapping]] = ...) -> None: ...

class MissionResultRequest(_message.Message):
    __slots__ = ("mission_id", "idempotency_key", "execution_id", "after_mission_sequence", "max_items", "max_response_bytes")
    MISSION_ID_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    EXECUTION_ID_FIELD_NUMBER: _ClassVar[int]
    AFTER_MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    MAX_ITEMS_FIELD_NUMBER: _ClassVar[int]
    MAX_RESPONSE_BYTES_FIELD_NUMBER: _ClassVar[int]
    mission_id: bytes
    idempotency_key: str
    execution_id: bytes
    after_mission_sequence: int
    max_items: int
    max_response_bytes: int
    def __init__(self, mission_id: _Optional[bytes] = ..., idempotency_key: _Optional[str] = ..., execution_id: _Optional[bytes] = ..., after_mission_sequence: _Optional[int] = ..., max_items: _Optional[int] = ..., max_response_bytes: _Optional[int] = ...) -> None: ...

class MissionResult(_message.Message):
    __slots__ = ("schema_version", "scope", "mission_sequence", "original_receipt", "summary", "history", "next_after_mission_sequence", "has_more", "found", "original_intent")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    ORIGINAL_RECEIPT_FIELD_NUMBER: _ClassVar[int]
    SUMMARY_FIELD_NUMBER: _ClassVar[int]
    HISTORY_FIELD_NUMBER: _ClassVar[int]
    NEXT_AFTER_MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    HAS_MORE_FIELD_NUMBER: _ClassVar[int]
    FOUND_FIELD_NUMBER: _ClassVar[int]
    ORIGINAL_INTENT_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    mission_sequence: int
    original_receipt: IntentReceipt
    summary: MissionExecutionSummary
    history: _containers.RepeatedCompositeFieldContainer[MissionExecutionEntry]
    next_after_mission_sequence: int
    has_more: bool
    found: bool
    original_intent: WorkerIntent
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., mission_sequence: _Optional[int] = ..., original_receipt: _Optional[_Union[IntentReceipt, _Mapping]] = ..., summary: _Optional[_Union[MissionExecutionSummary, _Mapping]] = ..., history: _Optional[_Iterable[_Union[MissionExecutionEntry, _Mapping]]] = ..., next_after_mission_sequence: _Optional[int] = ..., has_more: _Optional[bool] = ..., found: _Optional[bool] = ..., original_intent: _Optional[_Union[WorkerIntent, _Mapping]] = ...) -> None: ...

class ConstructionPlanCatalogue(_message.Message):
    __slots__ = ("catalogue_sha256", "goal_sha256", "design_sha256", "requirement_names", "tasks", "ancillary_task_names", "ancillary_tasks")
    CATALOGUE_SHA256_FIELD_NUMBER: _ClassVar[int]
    GOAL_SHA256_FIELD_NUMBER: _ClassVar[int]
    DESIGN_SHA256_FIELD_NUMBER: _ClassVar[int]
    REQUIREMENT_NAMES_FIELD_NUMBER: _ClassVar[int]
    TASKS_FIELD_NUMBER: _ClassVar[int]
    ANCILLARY_TASK_NAMES_FIELD_NUMBER: _ClassVar[int]
    ANCILLARY_TASKS_FIELD_NUMBER: _ClassVar[int]
    catalogue_sha256: bytes
    goal_sha256: bytes
    design_sha256: bytes
    requirement_names: _containers.RepeatedScalarFieldContainer[str]
    tasks: _containers.RepeatedCompositeFieldContainer[ConstructionPlanTaskDefinition]
    ancillary_task_names: _containers.RepeatedScalarFieldContainer[str]
    ancillary_tasks: _containers.RepeatedCompositeFieldContainer[ConstructionPlanAncillaryTaskDefinition]
    def __init__(self, catalogue_sha256: _Optional[bytes] = ..., goal_sha256: _Optional[bytes] = ..., design_sha256: _Optional[bytes] = ..., requirement_names: _Optional[_Iterable[str]] = ..., tasks: _Optional[_Iterable[_Union[ConstructionPlanTaskDefinition, _Mapping]]] = ..., ancillary_task_names: _Optional[_Iterable[str]] = ..., ancillary_tasks: _Optional[_Iterable[_Union[ConstructionPlanAncillaryTaskDefinition, _Mapping]]] = ...) -> None: ...

class ConstructionPlanAncillaryTaskDefinition(_message.Message):
    __slots__ = ("task_name", "required_predecessors")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_PREDECESSORS_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    required_predecessors: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, task_name: _Optional[str] = ..., required_predecessors: _Optional[_Iterable[str]] = ...) -> None: ...

class ConstructionPlanTaskDefinition(_message.Message):
    __slots__ = ("task_name", "requirement_names", "required_predecessors", "stock_part_name")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    REQUIREMENT_NAMES_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_PREDECESSORS_FIELD_NUMBER: _ClassVar[int]
    STOCK_PART_NAME_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    requirement_names: _containers.RepeatedScalarFieldContainer[str]
    required_predecessors: _containers.RepeatedScalarFieldContainer[str]
    stock_part_name: str
    def __init__(self, task_name: _Optional[str] = ..., requirement_names: _Optional[_Iterable[str]] = ..., required_predecessors: _Optional[_Iterable[str]] = ..., stock_part_name: _Optional[str] = ...) -> None: ...

class ConstructionPlanNode(_message.Message):
    __slots__ = ("task_name", "depends_on", "preferred_worker_names")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    DEPENDS_ON_FIELD_NUMBER: _ClassVar[int]
    PREFERRED_WORKER_NAMES_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    depends_on: _containers.RepeatedScalarFieldContainer[str]
    preferred_worker_names: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, task_name: _Optional[str] = ..., depends_on: _Optional[_Iterable[str]] = ..., preferred_worker_names: _Optional[_Iterable[str]] = ...) -> None: ...

class ConstructionPlanIntent(_message.Message):
    __slots__ = ("schema_version", "mission_id", "idempotency_key", "expected_revision", "nodes")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    MISSION_ID_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    NODES_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    mission_id: bytes
    idempotency_key: str
    expected_revision: int
    nodes: _containers.RepeatedCompositeFieldContainer[ConstructionPlanNode]
    def __init__(self, schema_version: _Optional[str] = ..., mission_id: _Optional[bytes] = ..., idempotency_key: _Optional[str] = ..., expected_revision: _Optional[int] = ..., nodes: _Optional[_Iterable[_Union[ConstructionPlanNode, _Mapping]]] = ...) -> None: ...

class ConstructionPlanWorkerBinding(_message.Message):
    __slots__ = ("worker_name", "robot_id", "manifest_sha256")
    WORKER_NAME_FIELD_NUMBER: _ClassVar[int]
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    worker_name: str
    robot_id: bytes
    manifest_sha256: bytes
    def __init__(self, worker_name: _Optional[str] = ..., robot_id: _Optional[bytes] = ..., manifest_sha256: _Optional[bytes] = ...) -> None: ...

class ConstructionPlanWorkerCombination(_message.Message):
    __slots__ = ("worker_names",)
    WORKER_NAMES_FIELD_NUMBER: _ClassVar[int]
    worker_names: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, worker_names: _Optional[_Iterable[str]] = ...) -> None: ...

class ConstructionPlanTaskQualification(_message.Message):
    __slots__ = ("task_name", "allowed_combinations")
    TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_COMBINATIONS_FIELD_NUMBER: _ClassVar[int]
    task_name: str
    allowed_combinations: _containers.RepeatedCompositeFieldContainer[ConstructionPlanWorkerCombination]
    def __init__(self, task_name: _Optional[str] = ..., allowed_combinations: _Optional[_Iterable[_Union[ConstructionPlanWorkerCombination, _Mapping]]] = ...) -> None: ...

class ConstructionPlanNominalInputs(_message.Message):
    __slots__ = ("inputs_sha256", "workers", "stock_part_names", "task_qualifications")
    INPUTS_SHA256_FIELD_NUMBER: _ClassVar[int]
    WORKERS_FIELD_NUMBER: _ClassVar[int]
    STOCK_PART_NAMES_FIELD_NUMBER: _ClassVar[int]
    TASK_QUALIFICATIONS_FIELD_NUMBER: _ClassVar[int]
    inputs_sha256: bytes
    workers: _containers.RepeatedCompositeFieldContainer[ConstructionPlanWorkerBinding]
    stock_part_names: _containers.RepeatedScalarFieldContainer[str]
    task_qualifications: _containers.RepeatedCompositeFieldContainer[ConstructionPlanTaskQualification]
    def __init__(self, inputs_sha256: _Optional[bytes] = ..., workers: _Optional[_Iterable[_Union[ConstructionPlanWorkerBinding, _Mapping]]] = ..., stock_part_names: _Optional[_Iterable[str]] = ..., task_qualifications: _Optional[_Iterable[_Union[ConstructionPlanTaskQualification, _Mapping]]] = ...) -> None: ...

class ConstructionPlanAccepted(_message.Message):
    __slots__ = ("catalogue_sha256", "previous_revision", "revision", "nodes", "nominal_inputs")
    CATALOGUE_SHA256_FIELD_NUMBER: _ClassVar[int]
    PREVIOUS_REVISION_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    NODES_FIELD_NUMBER: _ClassVar[int]
    NOMINAL_INPUTS_FIELD_NUMBER: _ClassVar[int]
    catalogue_sha256: bytes
    previous_revision: int
    revision: int
    nodes: _containers.RepeatedCompositeFieldContainer[ConstructionPlanNode]
    nominal_inputs: ConstructionPlanNominalInputs
    def __init__(self, catalogue_sha256: _Optional[bytes] = ..., previous_revision: _Optional[int] = ..., revision: _Optional[int] = ..., nodes: _Optional[_Iterable[_Union[ConstructionPlanNode, _Mapping]]] = ..., nominal_inputs: _Optional[_Union[ConstructionPlanNominalInputs, _Mapping]] = ...) -> None: ...

class MissionPlanHistoryEvent(_message.Message):
    __slots__ = ("schema_version", "scope", "mission_sequence", "coordinator_generation", "actor_id", "idempotency_key", "request_sha256", "catalogue_frozen", "plan_accepted")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    COORDINATOR_GENERATION_FIELD_NUMBER: _ClassVar[int]
    ACTOR_ID_FIELD_NUMBER: _ClassVar[int]
    IDEMPOTENCY_KEY_FIELD_NUMBER: _ClassVar[int]
    REQUEST_SHA256_FIELD_NUMBER: _ClassVar[int]
    CATALOGUE_FROZEN_FIELD_NUMBER: _ClassVar[int]
    PLAN_ACCEPTED_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    mission_sequence: int
    coordinator_generation: int
    actor_id: bytes
    idempotency_key: str
    request_sha256: bytes
    catalogue_frozen: ConstructionPlanCatalogue
    plan_accepted: ConstructionPlanAccepted
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., mission_sequence: _Optional[int] = ..., coordinator_generation: _Optional[int] = ..., actor_id: _Optional[bytes] = ..., idempotency_key: _Optional[str] = ..., request_sha256: _Optional[bytes] = ..., catalogue_frozen: _Optional[_Union[ConstructionPlanCatalogue, _Mapping]] = ..., plan_accepted: _Optional[_Union[ConstructionPlanAccepted, _Mapping]] = ...) -> None: ...

class ConstructionPlanContextRequest(_message.Message):
    __slots__ = ("mission_id", "expected_revision", "after_task_name", "max_nodes")
    MISSION_ID_FIELD_NUMBER: _ClassVar[int]
    EXPECTED_REVISION_FIELD_NUMBER: _ClassVar[int]
    AFTER_TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    MAX_NODES_FIELD_NUMBER: _ClassVar[int]
    mission_id: bytes
    expected_revision: int
    after_task_name: str
    max_nodes: int
    def __init__(self, mission_id: _Optional[bytes] = ..., expected_revision: _Optional[int] = ..., after_task_name: _Optional[str] = ..., max_nodes: _Optional[int] = ...) -> None: ...

class ConstructionPlanContext(_message.Message):
    __slots__ = ("schema_version", "scope", "mission_sequence", "catalogue_sha256", "goal_sha256", "design_sha256", "revision", "required_count", "task_count", "nodes", "next_task_name", "has_more")
    SCHEMA_VERSION_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    MISSION_SEQUENCE_FIELD_NUMBER: _ClassVar[int]
    CATALOGUE_SHA256_FIELD_NUMBER: _ClassVar[int]
    GOAL_SHA256_FIELD_NUMBER: _ClassVar[int]
    DESIGN_SHA256_FIELD_NUMBER: _ClassVar[int]
    REVISION_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_COUNT_FIELD_NUMBER: _ClassVar[int]
    TASK_COUNT_FIELD_NUMBER: _ClassVar[int]
    NODES_FIELD_NUMBER: _ClassVar[int]
    NEXT_TASK_NAME_FIELD_NUMBER: _ClassVar[int]
    HAS_MORE_FIELD_NUMBER: _ClassVar[int]
    schema_version: str
    scope: Scope
    mission_sequence: int
    catalogue_sha256: bytes
    goal_sha256: bytes
    design_sha256: bytes
    revision: int
    required_count: int
    task_count: int
    nodes: _containers.RepeatedCompositeFieldContainer[ConstructionPlanNode]
    next_task_name: str
    has_more: bool
    def __init__(self, schema_version: _Optional[str] = ..., scope: _Optional[_Union[Scope, _Mapping]] = ..., mission_sequence: _Optional[int] = ..., catalogue_sha256: _Optional[bytes] = ..., goal_sha256: _Optional[bytes] = ..., design_sha256: _Optional[bytes] = ..., revision: _Optional[int] = ..., required_count: _Optional[int] = ..., task_count: _Optional[int] = ..., nodes: _Optional[_Iterable[_Union[ConstructionPlanNode, _Mapping]]] = ..., next_task_name: _Optional[str] = ..., has_more: _Optional[bool] = ...) -> None: ...

class ConstructionPlanCandidate(_message.Message):
    __slots__ = ("scope", "intent_sha256", "proposed_plan")
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    INTENT_SHA256_FIELD_NUMBER: _ClassVar[int]
    PROPOSED_PLAN_FIELD_NUMBER: _ClassVar[int]
    scope: Scope
    intent_sha256: bytes
    proposed_plan: ConstructionPlanAccepted
    def __init__(self, scope: _Optional[_Union[Scope, _Mapping]] = ..., intent_sha256: _Optional[bytes] = ..., proposed_plan: _Optional[_Union[ConstructionPlanAccepted, _Mapping]] = ...) -> None: ...
