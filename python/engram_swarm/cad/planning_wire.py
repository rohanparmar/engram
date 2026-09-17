"""Trusted native CAD inputs for the canonical owner, never a model tool.

Nominal qualification is geometry/load feasibility only. Callers resolve actual
robot UUIDs and current manifest capabilities; the owner rechecks those bindings
and prerequisites before admission. No dispatch or successful effect is implied.
"""

from collections import Counter
import hashlib
from itertools import permutations
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from .types import CadError


def planning_inputs(
    design, *, accepted_goal_sha256, trusted_capabilities, robot_bindings, stock_part_names
):
    """Freeze the entire goal and qualify each ordered worker combination.

    Return separate canonical catalogue and trusted nominal-input messages.
    A missing/invalid capability or incomplete stock refuses preparation rather
    than reducing the goal. Digests commit exact protobuf preimages with only
    their own digest field empty, matching the canonical Rust decoder.
    """
    if accepted_goal_sha256 != design.goal_sha256:
        raise CadError("GOAL_CONFLICT", "OPERATOR_REVISION_REQUIRED")
    inspection = design.inspect("design")
    capabilities = {cap.worker_name: cap for cap in trusted_capabilities}
    if (
        not 1 <= len(capabilities) <= 128
        or len(capabilities) != len(trusted_capabilities)
        or set(robot_bindings) != set(capabilities)
        or len(set(robot_bindings.values())) != len(robot_bindings)
        or Counter(stock_part_names) != Counter(part.part_name for part in inspection.parts)
    ):
        raise CadError("INVALID_ARGUMENT", "INVALID_PLANNING_BINDINGS")
    try:
        if any(UUID(bytes=value).version != 7 for value in robot_bindings.values()):
            raise ValueError("robot identity")
    except (ValueError, TypeError, AttributeError):
        raise CadError("INVALID_ARGUMENT", "INVALID_ROBOT_IDENTITY") from None
    catalogue = wire.ConstructionPlanCatalogue(
        goal_sha256=bytes.fromhex(design.goal_sha256),
        design_sha256=bytes.fromhex(design.design_sha256),
        requirement_names=sorted(item.requirement_name for item in inspection.requirements),
    )
    installed = {mate.mate_name: mate.installed_part_name for mate in inspection.mates}
    requirements = {part.part_name: [] for part in inspection.parts}
    requirements.update({assembly.assembly_name: [] for assembly in inspection.assemblies})
    predecessors = {name: set() for name in requirements}
    for item in inspection.requirements:
        element = installed[item.cad_element_name] if item.kind == "mate" else item.cad_element_name
        requirements[element].append(item.requirement_name)
    for mate in inspection.mates:
        predecessors[mate.installed_part_name].add(mate.support_part_name)
    for assembly in inspection.assemblies:
        predecessors[assembly.assembly_name].update(assembly.part_names)
    parts = {part.part_name: part for part in inspection.parts}
    nominal = wire.ConstructionPlanNominalInputs(stock_part_names=sorted(stock_part_names))
    for name, cap in sorted(capabilities.items()):
        try:
            digest = bytes.fromhex(cap.manifest_sha256)
            if len(digest) != 32 or digest == bytes(32):
                raise ValueError("manifest")
        except (ValueError, TypeError):
            raise CadError("INVALID_ARGUMENT", "INVALID_MANIFEST_BINDING") from None
        nominal.workers.add(worker_name=name, robot_id=robot_bindings[name], manifest_sha256=digest)
    combinations = 0
    for name in sorted(requirements):
        catalogue.tasks.add(
            task_name=name,
            requirement_names=sorted(requirements[name]),
            required_predecessors=sorted(predecessors[name]),
            stock_part_name=name if name in parts else "",
        )
        task = nominal.task_qualifications.add(task_name=name)
        if name in parts:
            part = parts[name]
            choices = permutations(sorted(capabilities), part.minimum_manipulators)
            for choice in choices:
                checked = design.check_manipulation(
                    name,
                    part.assembly_pose,
                    choice,
                    trusted_capabilities=tuple(trusted_capabilities),
                )
                if checked.nominally_feasible:
                    task.allowed_combinations.add(worker_names=choice)
        else:
            for worker, cap in sorted(capabilities.items()):
                if "inspection" in cap.tool_names:
                    task.allowed_combinations.add(worker_names=[worker])
        combinations += len(task.allowed_combinations)
        if not 1 <= len(task.allowed_combinations) <= 128 or combinations > 1024:
            raise CadError("INVALID_ARGUMENT", "UNQUALIFIED_OR_UNBOUNDED_PLAN")
    catalogue.catalogue_sha256 = hashlib.sha256(
        catalogue.SerializeToString(deterministic=True)
    ).digest()
    nominal.inputs_sha256 = hashlib.sha256(nominal.SerializeToString(deterministic=True)).digest()
    return catalogue, nominal
