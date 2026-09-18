"""Ideal local connector measurements, never a custody verdict or control API."""

from dataclasses import dataclass, fields
import math

import mujoco
import numpy as np

from engram_swarm.cad.types import Pose
from engram_swarm.controllers.manipulation import native_pose, pose_distance
from .mechanisms import connector_name
from .profiles import PhysicsError


@dataclass(frozen=True)
class ManipulationObservation:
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
    physical_effect_verified: bool = False


def observe_cooperative(controller, robot_names, part_name, grasp_names, destination_name=""):
    """Two independently measured bindings; neither half grants canonical custody."""
    part = controller.parts.get(part_name) if isinstance(part_name, str) else None
    if (
        not isinstance(robot_names, tuple)
        or len(robot_names) != 2
        or not all(isinstance(name, str) for name in robot_names)
        or set(robot_names) != {"A1", "L1"}
        or not isinstance(grasp_names, tuple)
        or len(grasp_names) != 2
        or not all(isinstance(name, str) for name in grasp_names)
        or len(set(grasp_names)) != 2
        or part is None
        or part.minimum_manipulators != 2
        or any(
            name not in {f"{part_name}.grasp.{i}" for i in range(len(part.grasp_frames))}
            for name in grasp_names
        )
    ):
        raise PhysicsError("INVALID_MANIPULATION", "COOPERATIVE_BINDING_REQUIRED")
    return tuple(
        observe(
            controller,
            robot,
            part_name,
            grasp_names[i],
            destination_name,
            peer=(robot_names[1 - i], grasp_names[1 - i]),
        )
        for i, robot in enumerate(robot_names)
    )


def observe_mate(controller, mate_name):
    """Fresh named connector measurements with independently checked binding."""
    sample = controller.assembly.observe(mate_name)
    mate = controller.assembly.mates[mate_name]
    model = controller.model
    eq = model.equality(f"assembly.{mate_name}")
    values = dict(
        mate_name=mate_name,
        connector_active=sample.latch_active,
        connector_binding_valid=bool(
            eq.type[0] == mujoco.mjtEq.mjEQ_WELD
            and model.eq_objtype[eq.id] == mujoco.mjtObj.mjOBJ_SITE
            and eq.obj1id[0] == model.site(f"part.{mate.support_connector_name}").id
            and eq.obj2id[0] == model.site(f"part.{mate.installed_connector_name}").id
            and not eq.active0[0]
        ),
        position_error_m=sample.position_error_m,
        orientation_error_rad=sample.orientation_error_rad,
        contact_force_n=sample.contact_force_n,
        relative_speed_m_s=sample.relative_speed_m_s,
        relative_angular_speed_rad_s=sample.relative_angular_speed_rad_s,
        observed=sample.support_observed,
        latch_fault=sample.latch_fault,
    )
    if any(isinstance(value, float) and not math.isfinite(value) for value in values.values()):
        raise PhysicsError("NATIVE_FAULT", "NONFINITE_MATE_OBSERVATION")
    return values


def observe(controller, robot_name, part_name, grasp_name, destination_name="", *, peer=None):
    """Read actual compiled sites, constraints, contacts and solver load at one tick.

    No attachment dictionary is consulted. Equality force is the norm of the
    three translational weld rows, in N, not its scaled angular residual rows.
    https://mujoco.readthedocs.io/en/stable/computation/#equality
    """
    if not all(
        isinstance(n, str) and len(n) <= 128
        for n in (robot_name, part_name, grasp_name, destination_name)
    ):
        raise PhysicsError("INVALID_MANIPULATION", "NAMED_BINDING_REQUIRED")
    robot = controller.robots.get(robot_name)
    part = controller.parts.get(part_name)
    if (
        robot is None
        or part is None
        or robot.tool_site is None
        or part.minimum_manipulators != (1 if peer is None else 2)
    ):
        raise PhysicsError("INVALID_MANIPULATION", "SINGLE_ARM_BINDING_REQUIRED")
    names = [f"{part_name}.grasp.{i}" for i in range(len(part.grasp_frames))]
    if grasp_name not in names:
        raise PhysicsError("INVALID_MANIPULATION", "NAMED_GRASP_REQUIRED")
    model, data = controller.model, controller.data
    index = names.index(grasp_name)
    tool = model.site(robot.tool_site).id
    grasp = model.site(f"part.{grasp_name}").id
    body = model.body(f"part.{part_name}").id

    def site_pose(site):
        quaternion = np.zeros(4)
        mujoco.mju_mat2Quat(quaternion, data.site_xmat[site])
        return native_pose(data.site_xpos[site], quaternion)

    def velocity(kind, object_id):
        result = np.zeros(6)
        mujoco.mj_objectVelocity(model, data, kind, object_id, result, 0)
        return result

    def binding(name, first, second):
        eq = model.equality(name)
        return eq, bool(
            eq.type[0] == mujoco.mjtEq.mjEQ_WELD
            and model.eq_objtype[eq.id] == mujoco.mjtObj.mjOBJ_SITE
            and eq.obj1id[0] == first
            and eq.obj2id[0] == second
            and not eq.active0[0]
        )

    eq, valid = binding(connector_name(robot_name, part_name, index), tool, grasp)
    active = bool(data.eq_active[eq.id])
    rows = np.flatnonzero(
        (data.efc_type == mujoco.mjtConstraint.mjCNSTR_EQUALITY) & (data.efc_id == eq.id)
    )
    force = float(np.linalg.norm(data.efc_force[rows[:3]])) if active and len(rows) == 6 else 0.0
    other_grasps = [
        i
        for i in range(model.neq)
        if model.equality(i).name.startswith("lift-connector.")
        and model.eq_objtype[i] == mujoco.mjtObj.mjOBJ_SITE
        and model.site_bodyid[model.eq_obj2id[i]] == body
        and i != eq.id
        and bool(data.eq_active[i])
    ]
    permitted = set()
    if peer is not None:
        peer_robot, peer_grasp = peer
        peer_eq, peer_valid = binding(
            connector_name(peer_robot, part_name, names.index(peer_grasp)),
            model.site(controller.robots[peer_robot].tool_site).id,
            model.site(f"part.{peer_grasp}").id,
        )
        permitted.add(peer_eq.id)
        valid = valid and peer_valid and bool(data.eq_active[peer_eq.id]) == active
    valid = valid and not (set(other_grasps) - permitted) and (not active or len(rows) == 6)
    tool_pose = site_pose(tool)
    error, angle = pose_distance(tool_pose, site_pose(grasp))
    relative = velocity(mujoco.mjtObj.mjOBJ_SITE, tool) - velocity(mujoco.mjtObj.mjOBJ_SITE, grasp)
    part_velocity = velocity(mujoco.mjtObj.mjOBJ_BODY, body)
    support_loads = controller._support_loads(body)
    support = max(support_loads, key=support_loads.get, default=None)
    support_force = 0.0 if support is None else float(support_loads[support])
    support_name = "" if support is None else model.geom(support).name
    support_values = (
        False,
        False,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        support_force >= part.mass_kg * 9.81 * 0.5,
        False,
    )
    if (
        destination_name in controller.destinations
        and destination_name not in controller.assembly.mates
    ):
        target = controller.destinations[destination_name]
        if target.part_name != part_name:
            raise PhysicsError("INVALID_MANIPULATION", "NAMED_DESTINATION_REQUIRED")
        support = model.geom(target.support_geometry).id
        support_force = float(support_loads.get(support, 0.0))
        support_name = target.support_geometry if support_force > 0.0 else ""
        target_error, target_angle = pose_distance(
            native_pose(data.xpos[body], data.xquat[body]), target.pose
        )
        # An installed static support has measured contact and target residuals,
        # but no assembly connector. Keep both latch fields explicitly false.
        support_values = (
            False,
            False,
            target_error,
            target_angle,
            support_force,
            float(np.linalg.norm(part_velocity[3:])),
            float(np.linalg.norm(part_velocity[:3])),
            support_force >= part.mass_kg * 9.81 * 0.5,
            False,
        )
    elif destination_name in controller.carriers.targets:
        target = controller.carriers.targets[destination_name]
        if target.part_name != part_name:
            raise PhysicsError("INVALID_MANIPULATION", "NAMED_DESTINATION_REQUIRED")
        sample = controller.carriers.observation(target.carrier_name)
        support_values = (
            False,
            False,
            sample["position_error_m"],
            sample["angle_error_rad"],
            sample["support_force_n"],
            sample["relative_speed_m_s"],
            sample["relative_angular_speed_rad_s"],
            sample["supported"],
            False,
        )
    elif destination_name:
        mate = controller.assembly.mates.get(destination_name)
        if mate is None or mate.installed_part_name != part_name:
            raise PhysicsError("INVALID_MANIPULATION", "NAMED_DESTINATION_REQUIRED")
        sample = controller.assembly.observe(destination_name)
        support_eq, support_valid = binding(
            f"assembly.{destination_name}",
            model.site(f"part.{mate.support_connector_name}").id,
            model.site(f"part.{mate.installed_connector_name}").id,
        )
        support_name = mate.support_part_name
        support_values = (
            bool(data.eq_active[support_eq.id]),
            support_valid,
            sample.position_error_m,
            sample.orientation_error_rad,
            sample.contact_force_n,
            sample.relative_speed_m_s,
            sample.relative_angular_speed_rad_s,
            sample.support_observed,
            sample.latch_fault,
        )
    result = ManipulationObservation(
        part_name,
        grasp_name,
        destination_name,
        tool_pose,
        native_pose(data.xpos[body], data.xquat[body]),
        error,
        angle,
        float(np.linalg.norm(relative[3:])),
        float(np.linalg.norm(part_velocity[3:])),
        controller._tool_contact(robot, part_name),
        support_force,
        support_name,
        active,
        valid,
        force,
        *support_values,
        float(np.linalg.norm(relative[:3])),
        float(np.linalg.norm(part_velocity[:3])),
    )
    if any(
        not math.isfinite(value)
        for field in fields(result)
        if isinstance(value := getattr(result, field.name), float)
    ):
        raise PhysicsError("NATIVE_FAULT", "NONFINITE_MANIPULATION_OBSERVATION")
    return result
