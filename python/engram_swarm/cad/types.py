"""SI, Z-up, xyzw design data. Names here are local references, never actor IDs."""

from dataclasses import dataclass


class CadError(ValueError):
    def __init__(self, code: str, reason: str):
        self.code = code
        self.reason = reason
        super().__init__(f"{code}: {reason}")


@dataclass(frozen=True)
class Pose:
    xyz_m: tuple[float, float, float] = (0.0, 0.0, 0.0)
    quaternion_xyzw: tuple[float, float, float, float] = (0.0, 0.0, 0.0, 1.0)


@dataclass(frozen=True)
class CadReference:
    design_sha256: str
    goal_sha256: str
    cad_element_name: str


@dataclass(frozen=True)
class Connector:
    connector_name: str
    part_name: str
    pose: Pose


@dataclass(frozen=True)
class Part:
    part_name: str
    assembly_name: str
    template_name: str
    dimensions_m: tuple[float, float, float]
    volume_m3: float
    density_kg_m3: float
    mass_kg: float
    center_of_mass_m: tuple[float, float, float]
    inertia_kg_m2: tuple[tuple[float, float, float], ...]
    material_model: str
    assembly_pose: Pose
    connectors: tuple[Connector, ...]
    grasp_frames: tuple[Pose, ...]
    minimum_manipulators: int
    rgba: tuple[float, float, float, float]


@dataclass(frozen=True)
class Assembly:
    assembly_name: str
    part_names: tuple[str, ...]
    mate_names: tuple[str, ...]
    overview_pose: Pose


@dataclass(frozen=True)
class Mate:
    mate_name: str
    assembly_name: str
    support_part_name: str
    installed_part_name: str
    support_connector_name: str
    installed_connector_name: str


@dataclass(frozen=True)
class Tolerances:
    position_m: float
    orientation_rad: float
    relative_speed_m_s: float
    stable_after_release_s: float
    non_mate_clearance_m: float
    geometric_contact_m: float
    max_overlap_m3: float


@dataclass(frozen=True)
class Requirement:
    requirement_name: str
    kind: str
    cad_element_name: str


@dataclass(frozen=True)
class FrozenGoal:
    design_sha256: str
    requirements: tuple[Requirement, ...]


@dataclass(frozen=True)
class Inspection:
    reference: CadReference
    assemblies: tuple[Assembly, ...]
    parts: tuple[Part, ...]
    mates: tuple[Mate, ...]
    requirements: tuple[Requirement, ...]
    tolerances: Tolerances


@dataclass(frozen=True)
class Artifact:
    relative_path: str
    cad_element_name: str
    media_type: str
    sha256: str
    bytes: int


@dataclass(frozen=True)
class PackageExport:
    reference: CadReference
    manifest_sha256: str
    artifacts: tuple[Artifact, ...]


@dataclass(frozen=True)
class RenderedView:
    reference: CadReference
    view_name: str
    media_type: str
    svg: str


@dataclass(frozen=True)
class MateCheck:
    reference: CadReference
    position_error_m: float
    orientation_error_rad: float
    surface_distance_m: float
    overlap_m3: float
    geometric_contact: bool
    geometrically_feasible: bool
    physical_effect_verified: bool = False


@dataclass(frozen=True)
class PlacedPart:
    part_name: str
    pose: Pose


@dataclass(frozen=True)
class PairClearance:
    first_part_name: str
    second_part_name: str
    distance_m: float
    overlap_m3: float
    required_clearance_m: float
    geometrically_clear: bool


@dataclass(frozen=True)
class ClearanceCheck:
    reference: CadReference
    pairs: tuple[PairClearance, ...]
    geometrically_clear: bool


@dataclass(frozen=True)
class WorkerCapability:
    """Trusted nominal workcell binding, never a model-supplied capability grant.

    workspace_pose and the requested part pose must use one frame. A trusted
    adapter resolves worker_name to canonical identity/current Robot Manifest.
    Reach is a spherical necessary condition, not IK/trajectory qualification.
    """

    worker_name: str
    manifest_sha256: str
    tool_names: tuple[str, ...]
    manipulation_payload_kg: float
    reach_m: float
    workspace_pose: Pose
    cooperative_lift: bool


@dataclass(frozen=True)
class ManipulationCheck:
    reference: CadReference
    worker_names: tuple[str, ...]
    manifest_sha256: tuple[str, ...]
    nominal_load_per_worker_kg: float
    nominally_feasible: bool
    issues: tuple[str, ...]
    physical_effect_verified: bool = False


@dataclass(frozen=True)
class PlanTask:
    task_name: str
    cad_element_name: str
    requirement_names: tuple[str, ...]
    depends_on: tuple[str, ...]
    worker_names: tuple[str, ...]


@dataclass(frozen=True)
class PlanProposal:
    goal_sha256: str
    tasks: tuple[PlanTask, ...]


@dataclass(frozen=True)
class PlanCheck:
    reference: CadReference
    nominally_feasible: bool
    issues: tuple[str, ...]
    topological_task_names: tuple[str, ...]
    covered_requirement_names: tuple[str, ...]
    physical_effect_verified: bool = False
