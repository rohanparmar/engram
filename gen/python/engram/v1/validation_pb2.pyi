import datetime

from engram.v1 import claim_pb2 as _claim_pb2
from engram.v1 import common_pb2 as _common_pb2
from google.protobuf import struct_pb2 as _struct_pb2
from google.protobuf import timestamp_pb2 as _timestamp_pb2
from google.protobuf.internal import containers as _containers
from google.protobuf.internal import enum_type_wrapper as _enum_type_wrapper
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Iterable as _Iterable, Mapping as _Mapping
from typing import ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor

class ValidatorImplementationType(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    VALIDATOR_IMPLEMENTATION_TYPE_UNSPECIFIED: _ClassVar[ValidatorImplementationType]
    VALIDATOR_IMPLEMENTATION_TYPE_NATIVE: _ClassVar[ValidatorImplementationType]
    VALIDATOR_IMPLEMENTATION_TYPE_WASM: _ClassVar[ValidatorImplementationType]
    VALIDATOR_IMPLEMENTATION_TYPE_CONTAINER: _ClassVar[ValidatorImplementationType]
    VALIDATOR_IMPLEMENTATION_TYPE_REMOTE_SERVICE: _ClassVar[ValidatorImplementationType]
    VALIDATOR_IMPLEMENTATION_TYPE_HUMAN_WORKFLOW: _ClassVar[ValidatorImplementationType]

class ValidationRunStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    VALIDATION_RUN_STATUS_UNSPECIFIED: _ClassVar[ValidationRunStatus]
    VALIDATION_RUN_STATUS_PENDING: _ClassVar[ValidationRunStatus]
    VALIDATION_RUN_STATUS_RUNNING: _ClassVar[ValidationRunStatus]
    VALIDATION_RUN_STATUS_COMPLETED: _ClassVar[ValidationRunStatus]
    VALIDATION_RUN_STATUS_FAILED: _ClassVar[ValidationRunStatus]
    VALIDATION_RUN_STATUS_CANCELLED: _ClassVar[ValidationRunStatus]
    VALIDATION_RUN_STATUS_TIMED_OUT: _ClassVar[ValidationRunStatus]

class ValidatorVerdictKind(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    VALIDATOR_VERDICT_KIND_UNSPECIFIED: _ClassVar[ValidatorVerdictKind]
    VALIDATOR_VERDICT_KIND_SUPPORT: _ClassVar[ValidatorVerdictKind]
    VALIDATOR_VERDICT_KIND_CONTRADICT: _ClassVar[ValidatorVerdictKind]
    VALIDATOR_VERDICT_KIND_UNKNOWN: _ClassVar[ValidatorVerdictKind]
    VALIDATOR_VERDICT_KIND_ERROR: _ClassVar[ValidatorVerdictKind]

class ValidationWorkflowStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    VALIDATION_WORKFLOW_STATUS_UNSPECIFIED: _ClassVar[ValidationWorkflowStatus]
    VALIDATION_WORKFLOW_STATUS_QUEUED: _ClassVar[ValidationWorkflowStatus]
    VALIDATION_WORKFLOW_STATUS_RUNNING: _ClassVar[ValidationWorkflowStatus]
    VALIDATION_WORKFLOW_STATUS_WAITING_FOR_EVIDENCE: _ClassVar[ValidationWorkflowStatus]
    VALIDATION_WORKFLOW_STATUS_WAITING_FOR_HUMAN: _ClassVar[ValidationWorkflowStatus]
    VALIDATION_WORKFLOW_STATUS_COMPLETED: _ClassVar[ValidationWorkflowStatus]
    VALIDATION_WORKFLOW_STATUS_FAILED: _ClassVar[ValidationWorkflowStatus]
    VALIDATION_WORKFLOW_STATUS_CANCELLED: _ClassVar[ValidationWorkflowStatus]
VALIDATOR_IMPLEMENTATION_TYPE_UNSPECIFIED: ValidatorImplementationType
VALIDATOR_IMPLEMENTATION_TYPE_NATIVE: ValidatorImplementationType
VALIDATOR_IMPLEMENTATION_TYPE_WASM: ValidatorImplementationType
VALIDATOR_IMPLEMENTATION_TYPE_CONTAINER: ValidatorImplementationType
VALIDATOR_IMPLEMENTATION_TYPE_REMOTE_SERVICE: ValidatorImplementationType
VALIDATOR_IMPLEMENTATION_TYPE_HUMAN_WORKFLOW: ValidatorImplementationType
VALIDATION_RUN_STATUS_UNSPECIFIED: ValidationRunStatus
VALIDATION_RUN_STATUS_PENDING: ValidationRunStatus
VALIDATION_RUN_STATUS_RUNNING: ValidationRunStatus
VALIDATION_RUN_STATUS_COMPLETED: ValidationRunStatus
VALIDATION_RUN_STATUS_FAILED: ValidationRunStatus
VALIDATION_RUN_STATUS_CANCELLED: ValidationRunStatus
VALIDATION_RUN_STATUS_TIMED_OUT: ValidationRunStatus
VALIDATOR_VERDICT_KIND_UNSPECIFIED: ValidatorVerdictKind
VALIDATOR_VERDICT_KIND_SUPPORT: ValidatorVerdictKind
VALIDATOR_VERDICT_KIND_CONTRADICT: ValidatorVerdictKind
VALIDATOR_VERDICT_KIND_UNKNOWN: ValidatorVerdictKind
VALIDATOR_VERDICT_KIND_ERROR: ValidatorVerdictKind
VALIDATION_WORKFLOW_STATUS_UNSPECIFIED: ValidationWorkflowStatus
VALIDATION_WORKFLOW_STATUS_QUEUED: ValidationWorkflowStatus
VALIDATION_WORKFLOW_STATUS_RUNNING: ValidationWorkflowStatus
VALIDATION_WORKFLOW_STATUS_WAITING_FOR_EVIDENCE: ValidationWorkflowStatus
VALIDATION_WORKFLOW_STATUS_WAITING_FOR_HUMAN: ValidationWorkflowStatus
VALIDATION_WORKFLOW_STATUS_COMPLETED: ValidationWorkflowStatus
VALIDATION_WORKFLOW_STATUS_FAILED: ValidationWorkflowStatus
VALIDATION_WORKFLOW_STATUS_CANCELLED: ValidationWorkflowStatus

class ValidatorManifest(_message.Message):
    __slots__ = ("validator_id", "version", "implementation_type", "supported_predicates", "supported_modalities", "required_inputs", "estimated_latency_ms", "estimated_cost", "hardware_requirements", "allowed_privacy_classes", "calibration_domain", "failure_modes", "license", "manifest_hash", "signature")
    VALIDATOR_ID_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    IMPLEMENTATION_TYPE_FIELD_NUMBER: _ClassVar[int]
    SUPPORTED_PREDICATES_FIELD_NUMBER: _ClassVar[int]
    SUPPORTED_MODALITIES_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_INPUTS_FIELD_NUMBER: _ClassVar[int]
    ESTIMATED_LATENCY_MS_FIELD_NUMBER: _ClassVar[int]
    ESTIMATED_COST_FIELD_NUMBER: _ClassVar[int]
    HARDWARE_REQUIREMENTS_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_PRIVACY_CLASSES_FIELD_NUMBER: _ClassVar[int]
    CALIBRATION_DOMAIN_FIELD_NUMBER: _ClassVar[int]
    FAILURE_MODES_FIELD_NUMBER: _ClassVar[int]
    LICENSE_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_HASH_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    validator_id: bytes
    version: str
    implementation_type: ValidatorImplementationType
    supported_predicates: _containers.RepeatedScalarFieldContainer[str]
    supported_modalities: _containers.RepeatedScalarFieldContainer[str]
    required_inputs: _containers.RepeatedScalarFieldContainer[str]
    estimated_latency_ms: int
    estimated_cost: float
    hardware_requirements: _containers.RepeatedScalarFieldContainer[str]
    allowed_privacy_classes: _containers.RepeatedScalarFieldContainer[_common_pb2.PrivacyClass]
    calibration_domain: str
    failure_modes: _containers.RepeatedScalarFieldContainer[str]
    license: str
    manifest_hash: bytes
    signature: _common_pb2.Signature
    def __init__(self, validator_id: _Optional[bytes] = ..., version: _Optional[str] = ..., implementation_type: _Optional[_Union[ValidatorImplementationType, str]] = ..., supported_predicates: _Optional[_Iterable[str]] = ..., supported_modalities: _Optional[_Iterable[str]] = ..., required_inputs: _Optional[_Iterable[str]] = ..., estimated_latency_ms: _Optional[int] = ..., estimated_cost: _Optional[float] = ..., hardware_requirements: _Optional[_Iterable[str]] = ..., allowed_privacy_classes: _Optional[_Iterable[_Union[_common_pb2.PrivacyClass, str]]] = ..., calibration_domain: _Optional[str] = ..., failure_modes: _Optional[_Iterable[str]] = ..., license: _Optional[str] = ..., manifest_hash: _Optional[bytes] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ...) -> None: ...

class ValidationRun(_message.Message):
    __slots__ = ("run_id", "validator_id", "validator_version", "claim_id", "started_at", "completed_at", "input_hash", "status", "trace_id", "resource_usage")
    RUN_ID_FIELD_NUMBER: _ClassVar[int]
    VALIDATOR_ID_FIELD_NUMBER: _ClassVar[int]
    VALIDATOR_VERSION_FIELD_NUMBER: _ClassVar[int]
    CLAIM_ID_FIELD_NUMBER: _ClassVar[int]
    STARTED_AT_FIELD_NUMBER: _ClassVar[int]
    COMPLETED_AT_FIELD_NUMBER: _ClassVar[int]
    INPUT_HASH_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    TRACE_ID_FIELD_NUMBER: _ClassVar[int]
    RESOURCE_USAGE_FIELD_NUMBER: _ClassVar[int]
    run_id: bytes
    validator_id: bytes
    validator_version: str
    claim_id: bytes
    started_at: _timestamp_pb2.Timestamp
    completed_at: _timestamp_pb2.Timestamp
    input_hash: bytes
    status: ValidationRunStatus
    trace_id: bytes
    resource_usage: _common_pb2.ResourceUsage
    def __init__(self, run_id: _Optional[bytes] = ..., validator_id: _Optional[bytes] = ..., validator_version: _Optional[str] = ..., claim_id: _Optional[bytes] = ..., started_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., completed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., input_hash: _Optional[bytes] = ..., status: _Optional[_Union[ValidationRunStatus, str]] = ..., trace_id: _Optional[bytes] = ..., resource_usage: _Optional[_Union[_common_pb2.ResourceUsage, _Mapping]] = ...) -> None: ...

class ValidatorVerdict(_message.Message):
    __slots__ = ("verdict", "support_probability", "contradict_probability", "unknown_probability", "reason_codes", "evidence_refs", "dependency_refs", "recommended_verification", "calibration_profile", "signature")
    VERDICT_FIELD_NUMBER: _ClassVar[int]
    SUPPORT_PROBABILITY_FIELD_NUMBER: _ClassVar[int]
    CONTRADICT_PROBABILITY_FIELD_NUMBER: _ClassVar[int]
    UNKNOWN_PROBABILITY_FIELD_NUMBER: _ClassVar[int]
    REASON_CODES_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    DEPENDENCY_REFS_FIELD_NUMBER: _ClassVar[int]
    RECOMMENDED_VERIFICATION_FIELD_NUMBER: _ClassVar[int]
    CALIBRATION_PROFILE_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    verdict: ValidatorVerdictKind
    support_probability: float
    contradict_probability: float
    unknown_probability: float
    reason_codes: _containers.RepeatedScalarFieldContainer[str]
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    dependency_refs: _containers.RepeatedScalarFieldContainer[bytes]
    recommended_verification: str
    calibration_profile: _common_pb2.ArtifactVersion
    signature: _common_pb2.Signature
    def __init__(self, verdict: _Optional[_Union[ValidatorVerdictKind, str]] = ..., support_probability: _Optional[float] = ..., contradict_probability: _Optional[float] = ..., unknown_probability: _Optional[float] = ..., reason_codes: _Optional[_Iterable[str]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., dependency_refs: _Optional[_Iterable[bytes]] = ..., recommended_verification: _Optional[str] = ..., calibration_profile: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ...) -> None: ...

class ProposedClaim(_message.Message):
    __slots__ = ("claim", "evidence_refs", "input_hash", "prompt_hash")
    CLAIM_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    INPUT_HASH_FIELD_NUMBER: _ClassVar[int]
    PROMPT_HASH_FIELD_NUMBER: _ClassVar[int]
    claim: _claim_pb2.Claim
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    input_hash: bytes
    prompt_hash: bytes
    def __init__(self, claim: _Optional[_Union[_claim_pb2.Claim, _Mapping]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., input_hash: _Optional[bytes] = ..., prompt_hash: _Optional[bytes] = ...) -> None: ...

class ProposeClaimsRequest(_message.Message):
    __slots__ = ("context", "evidence_refs", "predicates", "scope", "latency_budget_ms")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    PREDICATES_FIELD_NUMBER: _ClassVar[int]
    SCOPE_FIELD_NUMBER: _ClassVar[int]
    LATENCY_BUDGET_MS_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    predicates: _containers.RepeatedScalarFieldContainer[str]
    scope: _common_pb2.Scope
    latency_budget_ms: int
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., predicates: _Optional[_Iterable[str]] = ..., scope: _Optional[_Union[_common_pb2.Scope, _Mapping]] = ..., latency_budget_ms: _Optional[int] = ...) -> None: ...

class ProposeClaimsResponse(_message.Message):
    __slots__ = ("proposed_claims", "proposer_version", "warnings")
    PROPOSED_CLAIMS_FIELD_NUMBER: _ClassVar[int]
    PROPOSER_VERSION_FIELD_NUMBER: _ClassVar[int]
    WARNINGS_FIELD_NUMBER: _ClassVar[int]
    proposed_claims: _containers.RepeatedCompositeFieldContainer[ProposedClaim]
    proposer_version: _common_pb2.ArtifactVersion
    warnings: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, proposed_claims: _Optional[_Iterable[_Union[ProposedClaim, _Mapping]]] = ..., proposer_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., warnings: _Optional[_Iterable[str]] = ...) -> None: ...

class ValidateClaimRequest(_message.Message):
    __slots__ = ("context", "claim", "evidence_refs", "preferred_validator_ids", "latency_budget_ms")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    CLAIM_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    PREFERRED_VALIDATOR_IDS_FIELD_NUMBER: _ClassVar[int]
    LATENCY_BUDGET_MS_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    claim: _claim_pb2.Claim
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    preferred_validator_ids: _containers.RepeatedScalarFieldContainer[bytes]
    latency_budget_ms: int
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., claim: _Optional[_Union[_claim_pb2.Claim, _Mapping]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., preferred_validator_ids: _Optional[_Iterable[bytes]] = ..., latency_budget_ms: _Optional[int] = ...) -> None: ...

class ValidateClaimResponse(_message.Message):
    __slots__ = ("run", "verdict")
    RUN_FIELD_NUMBER: _ClassVar[int]
    VERDICT_FIELD_NUMBER: _ClassVar[int]
    run: ValidationRun
    verdict: ValidatorVerdict
    def __init__(self, run: _Optional[_Union[ValidationRun, _Mapping]] = ..., verdict: _Optional[_Union[ValidatorVerdict, _Mapping]] = ...) -> None: ...

class StartDeepValidationRequest(_message.Message):
    __slots__ = ("context", "claim_id", "required_verification_modes", "deadline_ms")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    CLAIM_ID_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_VERIFICATION_MODES_FIELD_NUMBER: _ClassVar[int]
    DEADLINE_MS_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    claim_id: bytes
    required_verification_modes: _containers.RepeatedScalarFieldContainer[str]
    deadline_ms: int
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., claim_id: _Optional[bytes] = ..., required_verification_modes: _Optional[_Iterable[str]] = ..., deadline_ms: _Optional[int] = ...) -> None: ...

class GetValidationWorkflowRequest(_message.Message):
    __slots__ = ("context", "workflow_id")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    WORKFLOW_ID_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    workflow_id: bytes
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., workflow_id: _Optional[bytes] = ...) -> None: ...

class ValidationWorkflow(_message.Message):
    __slots__ = ("workflow_id", "claim_id", "status", "runs", "pending_requirements", "created_at", "updated_at", "error")
    WORKFLOW_ID_FIELD_NUMBER: _ClassVar[int]
    CLAIM_ID_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    RUNS_FIELD_NUMBER: _ClassVar[int]
    PENDING_REQUIREMENTS_FIELD_NUMBER: _ClassVar[int]
    CREATED_AT_FIELD_NUMBER: _ClassVar[int]
    UPDATED_AT_FIELD_NUMBER: _ClassVar[int]
    ERROR_FIELD_NUMBER: _ClassVar[int]
    workflow_id: bytes
    claim_id: bytes
    status: ValidationWorkflowStatus
    runs: _containers.RepeatedCompositeFieldContainer[ValidationRun]
    pending_requirements: _containers.RepeatedScalarFieldContainer[str]
    created_at: _timestamp_pb2.Timestamp
    updated_at: _timestamp_pb2.Timestamp
    error: _common_pb2.ErrorDetail
    def __init__(self, workflow_id: _Optional[bytes] = ..., claim_id: _Optional[bytes] = ..., status: _Optional[_Union[ValidationWorkflowStatus, str]] = ..., runs: _Optional[_Iterable[_Union[ValidationRun, _Mapping]]] = ..., pending_requirements: _Optional[_Iterable[str]] = ..., created_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., updated_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., error: _Optional[_Union[_common_pb2.ErrorDetail, _Mapping]] = ...) -> None: ...

class GetValidatorManifestRequest(_message.Message):
    __slots__ = ("context",)
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ...) -> None: ...

class ValidatorRequest(_message.Message):
    __slots__ = ("context", "claim", "evidence_refs", "allowed_memory_context")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    CLAIM_FIELD_NUMBER: _ClassVar[int]
    EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_MEMORY_CONTEXT_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    claim: _claim_pb2.Claim
    evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    allowed_memory_context: _struct_pb2.Struct
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., claim: _Optional[_Union[_claim_pb2.Claim, _Mapping]] = ..., evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., allowed_memory_context: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ...) -> None: ...

class ValidatorResult(_message.Message):
    __slots__ = ("run", "verdict")
    RUN_FIELD_NUMBER: _ClassVar[int]
    VERDICT_FIELD_NUMBER: _ClassVar[int]
    run: ValidationRun
    verdict: ValidatorVerdict
    def __init__(self, run: _Optional[_Union[ValidationRun, _Mapping]] = ..., verdict: _Optional[_Union[ValidatorVerdict, _Mapping]] = ...) -> None: ...

class VerificationPlanningRequest(_message.Message):
    __slots__ = ("context", "claim", "current_verdict", "available_sensors", "available_skills")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    CLAIM_FIELD_NUMBER: _ClassVar[int]
    CURRENT_VERDICT_FIELD_NUMBER: _ClassVar[int]
    AVAILABLE_SENSORS_FIELD_NUMBER: _ClassVar[int]
    AVAILABLE_SKILLS_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    claim: _claim_pb2.Claim
    current_verdict: ValidatorVerdict
    available_sensors: _containers.RepeatedScalarFieldContainer[str]
    available_skills: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., claim: _Optional[_Union[_claim_pb2.Claim, _Mapping]] = ..., current_verdict: _Optional[_Union[ValidatorVerdict, _Mapping]] = ..., available_sensors: _Optional[_Iterable[str]] = ..., available_skills: _Optional[_Iterable[str]] = ...) -> None: ...

class VerificationPlanningResponse(_message.Message):
    __slots__ = ("recommended_steps", "required_modalities", "estimated_latency_ms", "estimated_cost")
    RECOMMENDED_STEPS_FIELD_NUMBER: _ClassVar[int]
    REQUIRED_MODALITIES_FIELD_NUMBER: _ClassVar[int]
    ESTIMATED_LATENCY_MS_FIELD_NUMBER: _ClassVar[int]
    ESTIMATED_COST_FIELD_NUMBER: _ClassVar[int]
    recommended_steps: _containers.RepeatedScalarFieldContainer[str]
    required_modalities: _containers.RepeatedScalarFieldContainer[str]
    estimated_latency_ms: int
    estimated_cost: float
    def __init__(self, recommended_steps: _Optional[_Iterable[str]] = ..., required_modalities: _Optional[_Iterable[str]] = ..., estimated_latency_ms: _Optional[int] = ..., estimated_cost: _Optional[float] = ...) -> None: ...
