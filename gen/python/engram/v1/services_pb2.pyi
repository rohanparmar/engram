import datetime

from engram.v1 import authorization_pb2 as _authorization_pb2
from engram.v1 import common_pb2 as _common_pb2
from engram.v1 import memory_pb2 as _memory_pb2
from engram.v1 import robot_manifest_pb2 as _robot_manifest_pb2
from engram.v1 import sync_pb2 as _sync_pb2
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

class ModelCapability(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    MODEL_CAPABILITY_UNSPECIFIED: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_EVENT_EXTRACTION: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_CLAIM_PROPOSAL: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_IDENTITY_REVIEW: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_TEMPORAL_REASONING: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_CONTRADICTION_ANALYSIS: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_VIDEO_SUMMARY: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_VERIFICATION_PLANNING: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_EMBEDDING: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_RERANKING: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_VALIDITY_ESTIMATION: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_OUTCOME_ESTIMATION: _ClassVar[ModelCapability]
    MODEL_CAPABILITY_MEMORY_COMPRESSION: _ClassVar[ModelCapability]
MODEL_CAPABILITY_UNSPECIFIED: ModelCapability
MODEL_CAPABILITY_EVENT_EXTRACTION: ModelCapability
MODEL_CAPABILITY_CLAIM_PROPOSAL: ModelCapability
MODEL_CAPABILITY_IDENTITY_REVIEW: ModelCapability
MODEL_CAPABILITY_TEMPORAL_REASONING: ModelCapability
MODEL_CAPABILITY_CONTRADICTION_ANALYSIS: ModelCapability
MODEL_CAPABILITY_VIDEO_SUMMARY: ModelCapability
MODEL_CAPABILITY_VERIFICATION_PLANNING: ModelCapability
MODEL_CAPABILITY_EMBEDDING: ModelCapability
MODEL_CAPABILITY_RERANKING: ModelCapability
MODEL_CAPABILITY_VALIDITY_ESTIMATION: ModelCapability
MODEL_CAPABILITY_OUTCOME_ESTIMATION: ModelCapability
MODEL_CAPABILITY_MEMORY_COMPRESSION: ModelCapability

class PutPolicyBundleRequest(_message.Message):
    __slots__ = ("context", "policy_bundle", "version", "signature")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    POLICY_BUNDLE_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    policy_bundle: bytes
    version: _common_pb2.ArtifactVersion
    signature: _common_pb2.Signature
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., policy_bundle: _Optional[bytes] = ..., version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ...) -> None: ...

class PutPolicyBundleResponse(_message.Message):
    __slots__ = ("accepted_version", "activated")
    ACCEPTED_VERSION_FIELD_NUMBER: _ClassVar[int]
    ACTIVATED_FIELD_NUMBER: _ClassVar[int]
    accepted_version: _common_pb2.ArtifactVersion
    activated: bool
    def __init__(self, accepted_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., activated: _Optional[bool] = ...) -> None: ...

class ModelManifest(_message.Message):
    __slots__ = ("model_id", "version", "provider", "capabilities", "modalities", "context_limits", "latency_profile", "cost_profile", "serving_protocol", "structured_output_supported", "allowed_privacy_classes", "calibration_profiles", "license", "weight_location", "allowed_roles", "content_hash")
    MODEL_ID_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    PROVIDER_FIELD_NUMBER: _ClassVar[int]
    CAPABILITIES_FIELD_NUMBER: _ClassVar[int]
    MODALITIES_FIELD_NUMBER: _ClassVar[int]
    CONTEXT_LIMITS_FIELD_NUMBER: _ClassVar[int]
    LATENCY_PROFILE_FIELD_NUMBER: _ClassVar[int]
    COST_PROFILE_FIELD_NUMBER: _ClassVar[int]
    SERVING_PROTOCOL_FIELD_NUMBER: _ClassVar[int]
    STRUCTURED_OUTPUT_SUPPORTED_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_PRIVACY_CLASSES_FIELD_NUMBER: _ClassVar[int]
    CALIBRATION_PROFILES_FIELD_NUMBER: _ClassVar[int]
    LICENSE_FIELD_NUMBER: _ClassVar[int]
    WEIGHT_LOCATION_FIELD_NUMBER: _ClassVar[int]
    ALLOWED_ROLES_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    model_id: bytes
    version: str
    provider: str
    capabilities: _containers.RepeatedScalarFieldContainer[ModelCapability]
    modalities: _containers.RepeatedScalarFieldContainer[str]
    context_limits: _struct_pb2.Struct
    latency_profile: _struct_pb2.Struct
    cost_profile: _struct_pb2.Struct
    serving_protocol: str
    structured_output_supported: bool
    allowed_privacy_classes: _containers.RepeatedScalarFieldContainer[_common_pb2.PrivacyClass]
    calibration_profiles: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    license: str
    weight_location: str
    allowed_roles: _containers.RepeatedScalarFieldContainer[str]
    content_hash: bytes
    def __init__(self, model_id: _Optional[bytes] = ..., version: _Optional[str] = ..., provider: _Optional[str] = ..., capabilities: _Optional[_Iterable[_Union[ModelCapability, str]]] = ..., modalities: _Optional[_Iterable[str]] = ..., context_limits: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., latency_profile: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., cost_profile: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., serving_protocol: _Optional[str] = ..., structured_output_supported: _Optional[bool] = ..., allowed_privacy_classes: _Optional[_Iterable[_Union[_common_pb2.PrivacyClass, str]]] = ..., calibration_profiles: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., license: _Optional[str] = ..., weight_location: _Optional[str] = ..., allowed_roles: _Optional[_Iterable[str]] = ..., content_hash: _Optional[bytes] = ...) -> None: ...

class PutModelManifestRequest(_message.Message):
    __slots__ = ("context", "model_manifest")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    MODEL_MANIFEST_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    model_manifest: ModelManifest
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., model_manifest: _Optional[_Union[ModelManifest, _Mapping]] = ...) -> None: ...

class PutModelManifestResponse(_message.Message):
    __slots__ = ("model_id", "accepted_version")
    MODEL_ID_FIELD_NUMBER: _ClassVar[int]
    ACCEPTED_VERSION_FIELD_NUMBER: _ClassVar[int]
    model_id: bytes
    accepted_version: str
    def __init__(self, model_id: _Optional[bytes] = ..., accepted_version: _Optional[str] = ...) -> None: ...

class RiskProfile(_message.Message):
    __slots__ = ("profile_id", "version", "policy", "content_hash")
    PROFILE_ID_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    POLICY_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    profile_id: str
    version: str
    policy: _struct_pb2.Struct
    content_hash: bytes
    def __init__(self, profile_id: _Optional[str] = ..., version: _Optional[str] = ..., policy: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., content_hash: _Optional[bytes] = ...) -> None: ...

class PutRiskProfileRequest(_message.Message):
    __slots__ = ("context", "risk_profile")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    RISK_PROFILE_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    risk_profile: RiskProfile
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., risk_profile: _Optional[_Union[RiskProfile, _Mapping]] = ...) -> None: ...

class PutRiskProfileResponse(_message.Message):
    __slots__ = ("accepted_version",)
    ACCEPTED_VERSION_FIELD_NUMBER: _ClassVar[int]
    accepted_version: _common_pb2.ArtifactVersion
    def __init__(self, accepted_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ...) -> None: ...

class ListRobotsRequest(_message.Message):
    __slots__ = ("context", "page")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    PAGE_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    page: _common_pb2.CursorPageRequest
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., page: _Optional[_Union[_common_pb2.CursorPageRequest, _Mapping]] = ...) -> None: ...

class ListRobotsResponse(_message.Message):
    __slots__ = ("robots", "page")
    ROBOTS_FIELD_NUMBER: _ClassVar[int]
    PAGE_FIELD_NUMBER: _ClassVar[int]
    robots: _containers.RepeatedCompositeFieldContainer[_robot_manifest_pb2.RobotManifest]
    page: _common_pb2.CursorPageResponse
    def __init__(self, robots: _Optional[_Iterable[_Union[_robot_manifest_pb2.RobotManifest, _Mapping]]] = ..., page: _Optional[_Union[_common_pb2.CursorPageResponse, _Mapping]] = ...) -> None: ...

class GetHealthRequest(_message.Message):
    __slots__ = ("context",)
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ...) -> None: ...

class ComponentHealth(_message.Message):
    __slots__ = ("component", "status", "safe_detail")
    COMPONENT_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    SAFE_DETAIL_FIELD_NUMBER: _ClassVar[int]
    component: str
    status: str
    safe_detail: str
    def __init__(self, component: _Optional[str] = ..., status: _Optional[str] = ..., safe_detail: _Optional[str] = ...) -> None: ...

class HealthReport(_message.Message):
    __slots__ = ("status", "components", "observed_at")
    STATUS_FIELD_NUMBER: _ClassVar[int]
    COMPONENTS_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_AT_FIELD_NUMBER: _ClassVar[int]
    status: str
    components: _containers.RepeatedCompositeFieldContainer[ComponentHealth]
    observed_at: _timestamp_pb2.Timestamp
    def __init__(self, status: _Optional[str] = ..., components: _Optional[_Iterable[_Union[ComponentHealth, _Mapping]]] = ..., observed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ...) -> None: ...

class ModelInferenceRequest(_message.Message):
    __slots__ = ("context", "capability", "privacy_class", "must_run_locally", "latency_budget_ms", "cost_budget", "input_evidence_refs", "structured_output_schema", "prompt_template_version", "preferred_model_families", "excluded_model_families", "cache_policy")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    CAPABILITY_FIELD_NUMBER: _ClassVar[int]
    PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    MUST_RUN_LOCALLY_FIELD_NUMBER: _ClassVar[int]
    LATENCY_BUDGET_MS_FIELD_NUMBER: _ClassVar[int]
    COST_BUDGET_FIELD_NUMBER: _ClassVar[int]
    INPUT_EVIDENCE_REFS_FIELD_NUMBER: _ClassVar[int]
    STRUCTURED_OUTPUT_SCHEMA_FIELD_NUMBER: _ClassVar[int]
    PROMPT_TEMPLATE_VERSION_FIELD_NUMBER: _ClassVar[int]
    PREFERRED_MODEL_FAMILIES_FIELD_NUMBER: _ClassVar[int]
    EXCLUDED_MODEL_FAMILIES_FIELD_NUMBER: _ClassVar[int]
    CACHE_POLICY_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    capability: ModelCapability
    privacy_class: _common_pb2.PrivacyClass
    must_run_locally: bool
    latency_budget_ms: int
    cost_budget: float
    input_evidence_refs: _containers.RepeatedCompositeFieldContainer[_common_pb2.EvidenceReference]
    structured_output_schema: bytes
    prompt_template_version: str
    preferred_model_families: _containers.RepeatedScalarFieldContainer[str]
    excluded_model_families: _containers.RepeatedScalarFieldContainer[str]
    cache_policy: str
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., capability: _Optional[_Union[ModelCapability, str]] = ..., privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., must_run_locally: _Optional[bool] = ..., latency_budget_ms: _Optional[int] = ..., cost_budget: _Optional[float] = ..., input_evidence_refs: _Optional[_Iterable[_Union[_common_pb2.EvidenceReference, _Mapping]]] = ..., structured_output_schema: _Optional[bytes] = ..., prompt_template_version: _Optional[str] = ..., preferred_model_families: _Optional[_Iterable[str]] = ..., excluded_model_families: _Optional[_Iterable[str]] = ..., cache_policy: _Optional[str] = ...) -> None: ...

class ModelInferenceResponse(_message.Message):
    __slots__ = ("model_version", "output", "schema_valid", "input_hash", "prompt_hash", "latency_ms", "usage", "cache_hit", "safety_flags")
    MODEL_VERSION_FIELD_NUMBER: _ClassVar[int]
    OUTPUT_FIELD_NUMBER: _ClassVar[int]
    SCHEMA_VALID_FIELD_NUMBER: _ClassVar[int]
    INPUT_HASH_FIELD_NUMBER: _ClassVar[int]
    PROMPT_HASH_FIELD_NUMBER: _ClassVar[int]
    LATENCY_MS_FIELD_NUMBER: _ClassVar[int]
    USAGE_FIELD_NUMBER: _ClassVar[int]
    CACHE_HIT_FIELD_NUMBER: _ClassVar[int]
    SAFETY_FLAGS_FIELD_NUMBER: _ClassVar[int]
    model_version: _common_pb2.ArtifactVersion
    output: bytes
    schema_valid: bool
    input_hash: bytes
    prompt_hash: bytes
    latency_ms: int
    usage: _common_pb2.ResourceUsage
    cache_hit: bool
    safety_flags: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, model_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., output: _Optional[bytes] = ..., schema_valid: _Optional[bool] = ..., input_hash: _Optional[bytes] = ..., prompt_hash: _Optional[bytes] = ..., latency_ms: _Optional[int] = ..., usage: _Optional[_Union[_common_pb2.ResourceUsage, _Mapping]] = ..., cache_hit: _Optional[bool] = ..., safety_flags: _Optional[_Iterable[str]] = ...) -> None: ...

class BatchModelInferenceRequest(_message.Message):
    __slots__ = ("context", "requests")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    REQUESTS_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    requests: _containers.RepeatedCompositeFieldContainer[ModelInferenceRequest]
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., requests: _Optional[_Iterable[_Union[ModelInferenceRequest, _Mapping]]] = ...) -> None: ...

class BatchModelInferenceResponse(_message.Message):
    __slots__ = ("responses",)
    RESPONSES_FIELD_NUMBER: _ClassVar[int]
    responses: _containers.RepeatedCompositeFieldContainer[ModelInferenceResponse]
    def __init__(self, responses: _Optional[_Iterable[_Union[ModelInferenceResponse, _Mapping]]] = ...) -> None: ...

class GetModelHealthRequest(_message.Message):
    __slots__ = ("context", "model_id", "model_version")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    MODEL_ID_FIELD_NUMBER: _ClassVar[int]
    MODEL_VERSION_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    model_id: bytes
    model_version: str
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., model_id: _Optional[bytes] = ..., model_version: _Optional[str] = ...) -> None: ...

class ModelHealth(_message.Message):
    __slots__ = ("model_id", "model_version", "status", "observed_at", "safe_warnings")
    MODEL_ID_FIELD_NUMBER: _ClassVar[int]
    MODEL_VERSION_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    OBSERVED_AT_FIELD_NUMBER: _ClassVar[int]
    SAFE_WARNINGS_FIELD_NUMBER: _ClassVar[int]
    model_id: bytes
    model_version: str
    status: str
    observed_at: _timestamp_pb2.Timestamp
    safe_warnings: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, model_id: _Optional[bytes] = ..., model_version: _Optional[str] = ..., status: _Optional[str] = ..., observed_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., safe_warnings: _Optional[_Iterable[str]] = ...) -> None: ...
