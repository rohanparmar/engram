import datetime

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

class CapabilityStatus(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):
    __slots__ = ()
    CAPABILITY_STATUS_UNSPECIFIED: _ClassVar[CapabilityStatus]
    CAPABILITY_STATUS_AVAILABLE: _ClassVar[CapabilityStatus]
    CAPABILITY_STATUS_DEGRADED: _ClassVar[CapabilityStatus]
    CAPABILITY_STATUS_UNAVAILABLE: _ClassVar[CapabilityStatus]
    CAPABILITY_STATUS_REVOKED: _ClassVar[CapabilityStatus]
CAPABILITY_STATUS_UNSPECIFIED: CapabilityStatus
CAPABILITY_STATUS_AVAILABLE: CapabilityStatus
CAPABILITY_STATUS_DEGRADED: CapabilityStatus
CAPABILITY_STATUS_UNAVAILABLE: CapabilityStatus
CAPABILITY_STATUS_REVOKED: CapabilityStatus

class SensorCapability(_message.Message):
    __slots__ = ("capability_id", "modality", "coordinate_frames", "limits", "maximum_privacy_class", "status")
    CAPABILITY_ID_FIELD_NUMBER: _ClassVar[int]
    MODALITY_FIELD_NUMBER: _ClassVar[int]
    COORDINATE_FRAMES_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    MAXIMUM_PRIVACY_CLASS_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    capability_id: str
    modality: str
    coordinate_frames: _containers.RepeatedScalarFieldContainer[str]
    limits: _struct_pb2.Struct
    maximum_privacy_class: _common_pb2.PrivacyClass
    status: CapabilityStatus
    def __init__(self, capability_id: _Optional[str] = ..., modality: _Optional[str] = ..., coordinate_frames: _Optional[_Iterable[str]] = ..., limits: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., maximum_privacy_class: _Optional[_Union[_common_pb2.PrivacyClass, str]] = ..., status: _Optional[_Union[CapabilityStatus, str]] = ...) -> None: ...

class EffectorCapability(_message.Message):
    __slots__ = ("capability_id", "effector_type", "coordinate_frames", "limits", "protected_effect_classes", "status")
    CAPABILITY_ID_FIELD_NUMBER: _ClassVar[int]
    EFFECTOR_TYPE_FIELD_NUMBER: _ClassVar[int]
    COORDINATE_FRAMES_FIELD_NUMBER: _ClassVar[int]
    LIMITS_FIELD_NUMBER: _ClassVar[int]
    PROTECTED_EFFECT_CLASSES_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    capability_id: str
    effector_type: str
    coordinate_frames: _containers.RepeatedScalarFieldContainer[str]
    limits: _struct_pb2.Struct
    protected_effect_classes: _containers.RepeatedScalarFieldContainer[str]
    status: CapabilityStatus
    def __init__(self, capability_id: _Optional[str] = ..., effector_type: _Optional[str] = ..., coordinate_frames: _Optional[_Iterable[str]] = ..., limits: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., protected_effect_classes: _Optional[_Iterable[str]] = ..., status: _Optional[_Union[CapabilityStatus, str]] = ...) -> None: ...

class SkillCapability(_message.Message):
    __slots__ = ("skill_name", "versions", "procedure_ids", "adapter_id", "certificate_id", "status")
    SKILL_NAME_FIELD_NUMBER: _ClassVar[int]
    VERSIONS_FIELD_NUMBER: _ClassVar[int]
    PROCEDURE_IDS_FIELD_NUMBER: _ClassVar[int]
    ADAPTER_ID_FIELD_NUMBER: _ClassVar[int]
    CERTIFICATE_ID_FIELD_NUMBER: _ClassVar[int]
    STATUS_FIELD_NUMBER: _ClassVar[int]
    skill_name: str
    versions: _containers.RepeatedScalarFieldContainer[str]
    procedure_ids: _containers.RepeatedScalarFieldContainer[bytes]
    adapter_id: str
    certificate_id: bytes
    status: CapabilityStatus
    def __init__(self, skill_name: _Optional[str] = ..., versions: _Optional[_Iterable[str]] = ..., procedure_ids: _Optional[_Iterable[bytes]] = ..., adapter_id: _Optional[str] = ..., certificate_id: _Optional[bytes] = ..., status: _Optional[_Union[CapabilityStatus, str]] = ...) -> None: ...

class CoordinateFrameDefinition(_message.Message):
    __slots__ = ("frame_id", "parent_frame_id", "transform_from_parent", "transform_evidence_id")
    FRAME_ID_FIELD_NUMBER: _ClassVar[int]
    PARENT_FRAME_ID_FIELD_NUMBER: _ClassVar[int]
    TRANSFORM_FROM_PARENT_FIELD_NUMBER: _ClassVar[int]
    TRANSFORM_EVIDENCE_ID_FIELD_NUMBER: _ClassVar[int]
    frame_id: str
    parent_frame_id: str
    transform_from_parent: _common_pb2.SpatialPose
    transform_evidence_id: bytes
    def __init__(self, frame_id: _Optional[str] = ..., parent_frame_id: _Optional[str] = ..., transform_from_parent: _Optional[_Union[_common_pb2.SpatialPose, _Mapping]] = ..., transform_evidence_id: _Optional[bytes] = ...) -> None: ...

class NetworkCapability(_message.Message):
    __slots__ = ("public_cloud_available", "site_network_available", "estimated_upstream_bytes_per_second", "estimated_downstream_bytes_per_second", "supported_transports")
    PUBLIC_CLOUD_AVAILABLE_FIELD_NUMBER: _ClassVar[int]
    SITE_NETWORK_AVAILABLE_FIELD_NUMBER: _ClassVar[int]
    ESTIMATED_UPSTREAM_BYTES_PER_SECOND_FIELD_NUMBER: _ClassVar[int]
    ESTIMATED_DOWNSTREAM_BYTES_PER_SECOND_FIELD_NUMBER: _ClassVar[int]
    SUPPORTED_TRANSPORTS_FIELD_NUMBER: _ClassVar[int]
    public_cloud_available: bool
    site_network_available: bool
    estimated_upstream_bytes_per_second: int
    estimated_downstream_bytes_per_second: int
    supported_transports: _containers.RepeatedScalarFieldContainer[str]
    def __init__(self, public_cloud_available: _Optional[bool] = ..., site_network_available: _Optional[bool] = ..., estimated_upstream_bytes_per_second: _Optional[int] = ..., estimated_downstream_bytes_per_second: _Optional[int] = ..., supported_transports: _Optional[_Iterable[str]] = ...) -> None: ...

class SafetyProfile(_message.Message):
    __slots__ = ("profile_id", "version", "protected_effect_classes", "hard_stop_conditions", "content_hash")
    PROFILE_ID_FIELD_NUMBER: _ClassVar[int]
    VERSION_FIELD_NUMBER: _ClassVar[int]
    PROTECTED_EFFECT_CLASSES_FIELD_NUMBER: _ClassVar[int]
    HARD_STOP_CONDITIONS_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    profile_id: str
    version: str
    protected_effect_classes: _containers.RepeatedScalarFieldContainer[str]
    hard_stop_conditions: _containers.RepeatedScalarFieldContainer[str]
    content_hash: bytes
    def __init__(self, profile_id: _Optional[str] = ..., version: _Optional[str] = ..., protected_effect_classes: _Optional[_Iterable[str]] = ..., hard_stop_conditions: _Optional[_Iterable[str]] = ..., content_hash: _Optional[bytes] = ...) -> None: ...

class RobotManifest(_message.Message):
    __slots__ = ("robot_id", "manifest_version", "embodiment_family", "software_versions", "sensor_capabilities", "effector_capabilities", "skills", "coordinate_frames", "payload_and_reach_limits", "supported_privacy_classes", "local_model_capabilities", "network_capabilities", "safety_profile", "issued_at", "signature", "content_hash")
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    MANIFEST_VERSION_FIELD_NUMBER: _ClassVar[int]
    EMBODIMENT_FAMILY_FIELD_NUMBER: _ClassVar[int]
    SOFTWARE_VERSIONS_FIELD_NUMBER: _ClassVar[int]
    SENSOR_CAPABILITIES_FIELD_NUMBER: _ClassVar[int]
    EFFECTOR_CAPABILITIES_FIELD_NUMBER: _ClassVar[int]
    SKILLS_FIELD_NUMBER: _ClassVar[int]
    COORDINATE_FRAMES_FIELD_NUMBER: _ClassVar[int]
    PAYLOAD_AND_REACH_LIMITS_FIELD_NUMBER: _ClassVar[int]
    SUPPORTED_PRIVACY_CLASSES_FIELD_NUMBER: _ClassVar[int]
    LOCAL_MODEL_CAPABILITIES_FIELD_NUMBER: _ClassVar[int]
    NETWORK_CAPABILITIES_FIELD_NUMBER: _ClassVar[int]
    SAFETY_PROFILE_FIELD_NUMBER: _ClassVar[int]
    ISSUED_AT_FIELD_NUMBER: _ClassVar[int]
    SIGNATURE_FIELD_NUMBER: _ClassVar[int]
    CONTENT_HASH_FIELD_NUMBER: _ClassVar[int]
    robot_id: bytes
    manifest_version: str
    embodiment_family: str
    software_versions: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    sensor_capabilities: _containers.RepeatedCompositeFieldContainer[SensorCapability]
    effector_capabilities: _containers.RepeatedCompositeFieldContainer[EffectorCapability]
    skills: _containers.RepeatedCompositeFieldContainer[SkillCapability]
    coordinate_frames: _containers.RepeatedCompositeFieldContainer[CoordinateFrameDefinition]
    payload_and_reach_limits: _struct_pb2.Struct
    supported_privacy_classes: _containers.RepeatedScalarFieldContainer[_common_pb2.PrivacyClass]
    local_model_capabilities: _containers.RepeatedScalarFieldContainer[str]
    network_capabilities: NetworkCapability
    safety_profile: SafetyProfile
    issued_at: _timestamp_pb2.Timestamp
    signature: _common_pb2.Signature
    content_hash: bytes
    def __init__(self, robot_id: _Optional[bytes] = ..., manifest_version: _Optional[str] = ..., embodiment_family: _Optional[str] = ..., software_versions: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., sensor_capabilities: _Optional[_Iterable[_Union[SensorCapability, _Mapping]]] = ..., effector_capabilities: _Optional[_Iterable[_Union[EffectorCapability, _Mapping]]] = ..., skills: _Optional[_Iterable[_Union[SkillCapability, _Mapping]]] = ..., coordinate_frames: _Optional[_Iterable[_Union[CoordinateFrameDefinition, _Mapping]]] = ..., payload_and_reach_limits: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., supported_privacy_classes: _Optional[_Iterable[_Union[_common_pb2.PrivacyClass, str]]] = ..., local_model_capabilities: _Optional[_Iterable[str]] = ..., network_capabilities: _Optional[_Union[NetworkCapability, _Mapping]] = ..., safety_profile: _Optional[_Union[SafetyProfile, _Mapping]] = ..., issued_at: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., signature: _Optional[_Union[_common_pb2.Signature, _Mapping]] = ..., content_hash: _Optional[bytes] = ...) -> None: ...

class RegisterRobotRequest(_message.Message):
    __slots__ = ("context", "robot_manifest", "adapter_version", "site_assignment_id", "attestation", "public_key", "requested_protocol_version")
    CONTEXT_FIELD_NUMBER: _ClassVar[int]
    ROBOT_MANIFEST_FIELD_NUMBER: _ClassVar[int]
    ADAPTER_VERSION_FIELD_NUMBER: _ClassVar[int]
    SITE_ASSIGNMENT_ID_FIELD_NUMBER: _ClassVar[int]
    ATTESTATION_FIELD_NUMBER: _ClassVar[int]
    PUBLIC_KEY_FIELD_NUMBER: _ClassVar[int]
    REQUESTED_PROTOCOL_VERSION_FIELD_NUMBER: _ClassVar[int]
    context: _common_pb2.RequestContext
    robot_manifest: RobotManifest
    adapter_version: str
    site_assignment_id: bytes
    attestation: bytes
    public_key: bytes
    requested_protocol_version: str
    def __init__(self, context: _Optional[_Union[_common_pb2.RequestContext, _Mapping]] = ..., robot_manifest: _Optional[_Union[RobotManifest, _Mapping]] = ..., adapter_version: _Optional[str] = ..., site_assignment_id: _Optional[bytes] = ..., attestation: _Optional[bytes] = ..., public_key: _Optional[bytes] = ..., requested_protocol_version: _Optional[str] = ...) -> None: ...

class RegisterRobotResponse(_message.Message):
    __slots__ = ("robot_id", "accepted_protocol_version", "site_configuration", "policy_bundle_version", "risk_profile_version", "model_package_references", "sync_cursor", "server_time", "server_clock_uncertainty_ms")
    ROBOT_ID_FIELD_NUMBER: _ClassVar[int]
    ACCEPTED_PROTOCOL_VERSION_FIELD_NUMBER: _ClassVar[int]
    SITE_CONFIGURATION_FIELD_NUMBER: _ClassVar[int]
    POLICY_BUNDLE_VERSION_FIELD_NUMBER: _ClassVar[int]
    RISK_PROFILE_VERSION_FIELD_NUMBER: _ClassVar[int]
    MODEL_PACKAGE_REFERENCES_FIELD_NUMBER: _ClassVar[int]
    SYNC_CURSOR_FIELD_NUMBER: _ClassVar[int]
    SERVER_TIME_FIELD_NUMBER: _ClassVar[int]
    SERVER_CLOCK_UNCERTAINTY_MS_FIELD_NUMBER: _ClassVar[int]
    robot_id: bytes
    accepted_protocol_version: str
    site_configuration: _struct_pb2.Struct
    policy_bundle_version: _common_pb2.ArtifactVersion
    risk_profile_version: _common_pb2.ArtifactVersion
    model_package_references: _containers.RepeatedCompositeFieldContainer[_common_pb2.ArtifactVersion]
    sync_cursor: bytes
    server_time: _timestamp_pb2.Timestamp
    server_clock_uncertainty_ms: int
    def __init__(self, robot_id: _Optional[bytes] = ..., accepted_protocol_version: _Optional[str] = ..., site_configuration: _Optional[_Union[_struct_pb2.Struct, _Mapping]] = ..., policy_bundle_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., risk_profile_version: _Optional[_Union[_common_pb2.ArtifactVersion, _Mapping]] = ..., model_package_references: _Optional[_Iterable[_Union[_common_pb2.ArtifactVersion, _Mapping]]] = ..., sync_cursor: _Optional[bytes] = ..., server_time: _Optional[_Union[datetime.datetime, _timestamp_pb2.Timestamp, _Mapping]] = ..., server_clock_uncertainty_ms: _Optional[int] = ...) -> None: ...
