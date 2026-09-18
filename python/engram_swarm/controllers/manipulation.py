"""Finite-force native manipulation, never canonical custody or effect verification.

The trusted World owner calls update exactly once per native tick and invalidates
its dynamics cache when this method returns True. No qpos/qvel/model-pose writes.
"""

from dataclasses import asdict, dataclass
import hashlib
import math
from pathlib import Path

import mujoco
import numpy as np

from engram_swarm.cad.types import Pose
from engram_swarm.sim.controllers import CommandStatus
from engram_swarm.sim.mechanisms import MechanismBindings, connector_name
from engram_swarm.sim.profiles import PhysicsError


@dataclass(frozen=True)
class LiftCommand:
    execution_id: str
    robot_name: str
    height_m: float
    max_duration_ticks: int


@dataclass(frozen=True)
class ManipulationCommand:
    execution_id: str
    robot_name: str
    kind: str
    part_name: str
    grasp_index: int
    destination_name: str | None
    max_duration_ticks: int
    additional_mate_names: tuple[str, ...] = ()


@dataclass(frozen=True)
class CooperativeManipulationCommand:
    execution_id: str
    robot_names: tuple[str, str]
    kind: str
    part_name: str
    grasp_indices: tuple[int, int]
    destination_name: str | None
    max_duration_ticks: int
    additional_mate_names: tuple[str, ...] = ()


@dataclass(frozen=True)
class CooperativeStatus:
    execution_id: str
    robot_names: tuple[str, str]
    phase: str
    reason: str | None
    accepted_tick: int
    updated_tick: int


@dataclass(frozen=True)
class SupportTarget:
    """Trusted approved placement, not a model-supplied pose or support claim."""

    name: str
    part_name: str
    pose: Pose
    support_geometry: str


@dataclass(frozen=True)
class MechanismObservation:
    robot_name: str
    tick: int
    joint_positions: tuple[float, ...]
    joint_velocities: tuple[float, ...]
    actuator_efforts: tuple[float, ...]
    tool_pose: Pose | None
    tool_force_n: tuple[float, ...]
    tool_torque_nm: tuple[float, ...]
    attached_part_name: str | None
    physical_effect_verified: bool = False


@dataclass
class _Execution:
    command: LiftCommand | ManipulationCommand | CooperativeManipulationCommand
    accepted_tick: int
    phase: str = "ACCEPTED"
    reason: str | None = None
    updated_tick: int = 0
    stable_since: int | None = None
    original_support: SupportTarget | None = None
    goal: Pose | None = None
    cancel_requested: bool = False
    load_share: float = 1.0
    stop_tick: int | None = None
    cooperative_id: str | None = None
    mate_name: str | None = None
    reorientation_waypoints: tuple[Pose, ...] = ()
    reorientation_index: int = 0
    reorientation_pose: Pose | None = None
    released_stow_goal: Pose | None = None
    held_goal: Pose | None = None

    def transition(self, phase, tick, reason=None):
        self.phase, self.updated_tick, self.reason = phase, tick, reason
        self.stable_since = None


class ManipulationController:
    """Owns only mechanism controls and predeclared lifting-connector gates."""

    TRAJECTORY_VERSION = "engram.swarm-demo/in-grasp-reorientation.v2"
    CLEARANCE_MARGIN_M = 0.05
    ROTATION_SAMPLE_RAD = 0.02
    TRANSFER_SPEED_M_S = 0.05
    TRANSFER_SPEED_RAD_S = 0.15
    TRACKING_POSITION_M = 0.015
    TRACKING_ANGLE_RAD = 0.04

    def __init__(
        self,
        model,
        data,
        bindings: MechanismBindings,
        *,
        destinations=(),
        carrier_supports=(),
        world_profile=None,
        stow_after_release=False,
        release_stow_part_names=None,
        pickup_lateral_targets=(),
        pickup_clearance_part_names=(),
    ):
        self.model, self.data, self.bindings = model, data, bindings
        if type(stow_after_release) is not bool:
            raise PhysicsError("INVALID_MECHANISM", "RELEASE_PROFILE")
        self.stow_after_release = stow_after_release
        self.source_sha256 = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        if model.opt.timestep != bindings.dt_s:
            raise PhysicsError("INVALID_MECHANISM", "CLOCK_MISMATCH")
        self.robots = {robot.name: robot for robot in bindings.robots}
        self.parts = {part.part_name: part for part in bindings.parts}
        if release_stow_part_names is not None and (
            not stow_after_release
            or not isinstance(release_stow_part_names, tuple)
            or not 1 <= len(release_stow_part_names) <= len(self.parts)
            or any(not isinstance(name, str) for name in release_stow_part_names)
            or tuple(sorted(set(release_stow_part_names))) != release_stow_part_names
            or not set(release_stow_part_names).issubset(self.parts)
        ):
            raise PhysicsError("INVALID_MECHANISM", "RELEASE_SCOPE")
        if (
            not isinstance(pickup_lateral_targets, tuple)
            or any(
                not isinstance(row, tuple)
                or len(row) != 2
                or not isinstance(row[0], str)
                or row[0] not in self.parts
                or type(row[1]) not in (int, float)
                or not math.isfinite(row[1])
                or abs(row[1]) > 0.65
                for row in pickup_lateral_targets
            )
            or tuple(sorted(set(name for name, _ in pickup_lateral_targets)))
            != tuple(name for name, _ in pickup_lateral_targets)
        ):
            raise PhysicsError("INVALID_MECHANISM", "PICKUP_LATERAL_TARGETS")
        self.pickup_lateral_targets = dict(pickup_lateral_targets)
        if (
            not isinstance(pickup_clearance_part_names, tuple)
            or any(not isinstance(name, str) for name in pickup_clearance_part_names)
            or tuple(sorted(set(pickup_clearance_part_names))) != pickup_clearance_part_names
            or not set(pickup_clearance_part_names).issubset(self.parts)
        ):
            raise PhysicsError("INVALID_MECHANISM", "PICKUP_CLEARANCE_SCOPE")
        self.pickup_clearance_part_names = pickup_clearance_part_names
        self.release_stow_part_names = release_stow_part_names
        self.destinations = {target.name: target for target in destinations}
        if len(self.destinations) != len(destinations) or len(destinations) > 64:
            raise PhysicsError("INVALID_MECHANISM", "DESTINATION_LIMIT")
        for target in destinations:
            if target.part_name not in self.parts or not valid_pose(target.pose):
                raise PhysicsError("INVALID_MECHANISM", "DESTINATION_BINDING")
            support = model.geom(target.support_geometry)
            if model.body_rootid[support.bodyid[0]] != 0:
                raise PhysicsError("INVALID_MECHANISM", "STATIC_SUPPORT_REQUIRED")
        from .assembly import AssemblyController

        self.assembly = AssemblyController(model, data, bindings.parts, bindings.mates)
        self.executions, self.active, self.attachments = {}, {}, {}
        self.latest = {}
        self.cooperatives, self.cooperative_poses = {}, {}
        self.qadr = {
            r.name: np.array([model.joint(a.name).qposadr[0] for a in r.axes])
            for r in bindings.robots
        }
        self.dadr = {
            r.name: np.array([model.joint(a.name).dofadr[0] for a in r.axes])
            for r in bindings.robots
        }
        self.actuators = {
            r.name: np.array([model.actuator(a.name).id for a in r.axes]) for r in bindings.robots
        }
        self.targets = {r.name: data.qpos[self.qadr[r.name]].copy() for r in bindings.robots}
        self.velocities = {r.name: np.zeros(len(r.axes)) for r in bindings.robots}
        self.axis_limits = {
            r.name: tuple(
                np.array([getattr(a, key) for a in r.axes])
                for key in ("lower", "upper", "speed", "acceleration", "force", "kp", "kd")
            )
            for r in bindings.robots
        }
        from .carrier import CarrierSupports

        self.carriers = CarrierSupports(self, carrier_supports, world_profile)
        self.mechanism_geoms = {
            r.name: np.array(
                [g for g in range(model.ngeom) if model.geom(g).name.startswith(f"{r.name}.arm.")]
            )
            for r in bindings.robots
            if r.kind == "cartesian_arm"
        }
        for robot in bindings.robots:
            for axis in robot.axes:
                joint = model.joint(axis.name)
                actuator = model.actuator(axis.name)
                expected_type = (
                    mujoco.mjtJoint.mjJNT_SLIDE
                    if axis.kind == "slide"
                    else mujoco.mjtJoint.mjJNT_HINGE
                )
                if (
                    joint.type[0] != expected_type
                    or not joint.limited[0]
                    or not np.array_equal(joint.range, (axis.lower, axis.upper))
                    or actuator.trnid[0] != joint.id
                    or not actuator.forcelimited[0]
                    or not actuator.ctrllimited[0]
                    or not np.array_equal(actuator.forcerange, (-axis.force, axis.force))
                    or not np.array_equal(actuator.ctrlrange, (-axis.force, axis.force))
                    or not np.array_equal(actuator.gear, (1, 0, 0, 0, 0, 0))
                ):
                    raise PhysicsError("INVALID_MECHANISM", "NATIVE_AXIS_BINDING")
        for part in bindings.parts:
            if not math.isclose(
                float(model.body_subtreemass[model.body(f"part.{part.part_name}").id]),
                part.mass_kg,
                rel_tol=1e-9,
                abs_tol=1e-9,
            ):
                raise PhysicsError("INVALID_MECHANISM", "NATIVE_PAYLOAD_BINDING")
        self.last_tick = -1

    def submit(self, command, tick):
        self._current_tick(tick)
        if isinstance(command, CooperativeManipulationCommand):
            return self._submit_cooperative(command, tick)
        if (
            not isinstance(command, (LiftCommand, ManipulationCommand))
            or not isinstance(command.execution_id, str)
            or not 1 <= len(command.execution_id) <= 128
        ):
            raise PhysicsError("INVALID_COMMAND", "EXECUTION_ID_REQUIRED")
        if command.execution_id.startswith("__coop."):
            raise PhysicsError("INVALID_COMMAND", "RESERVED_EXECUTION_ID")
        previous = self.executions.get(command.execution_id)
        if previous is not None:
            if previous.command != command:
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            return self.status(command.execution_id)
        if len(self.executions) >= 256:
            raise PhysicsError("INVALID_COMMAND", "EXECUTION_CAPACITY")
        if not isinstance(command.robot_name, str) or (
            isinstance(command, ManipulationCommand) and not isinstance(command.part_name, str)
        ):
            raise PhysicsError("INVALID_COMMAND", "MECHANISM_OR_PART_NAME")
        robot = self.robots.get(command.robot_name)
        if robot is None:
            raise PhysicsError("INVALID_COMMAND", "UNKNOWN_MECHANISM")
        if robot.parked:
            raise PhysicsError("PARKED_REPLACEMENT", "REJOIN_NOT_IMPLEMENTED")
        if (
            type(command.max_duration_ticks) is not int
            or not 1 <= command.max_duration_ticks <= 30000
        ):
            raise PhysicsError("INVALID_COMMAND", "DURATION")
        if robot.name in self.active:
            raise PhysicsError("ROBOT_BUSY", "EXECUTION_STILL_ACTIVE")
        execution = _Execution(command, tick, updated_tick=tick)
        if isinstance(command, LiftCommand):
            if (
                robot.kind != "fork_lift"
                or type(command.height_m) not in (float, int)
                or not math.isfinite(command.height_m)
                or not robot.axes[0].lower <= command.height_m <= robot.axes[0].upper
            ):
                raise PhysicsError("INVALID_COMMAND", "LIFT_RANGE")
            if self._lift_load(robot) > robot.payload_kg * 9.81 + 1:
                raise PhysicsError("INVALID_COMMAND", "PAYLOAD_EXCEEDED")
        else:
            self._admit_manipulation(execution, robot)
        self.executions[command.execution_id] = execution
        self.active[robot.name] = command.execution_id
        self.latest[robot.name] = command.execution_id
        return self.status(command.execution_id)

    def _submit_cooperative(self, command, tick):
        if (
            not isinstance(command.execution_id, str)
            or not 1 <= len(command.execution_id) <= 128
            or command.execution_id.startswith("__coop.")
            or not isinstance(command.part_name, str)
            or command.robot_names not in (("A1", "L1"), ("L1", "A1"))
            or type(command.grasp_indices) is not tuple
            or len(command.grasp_indices) != 2
            or any(type(i) is not int for i in command.grasp_indices)
            or len(set(command.grasp_indices)) != 2
            or type(command.max_duration_ticks) is not int
            or not 1 <= command.max_duration_ticks <= 30000
        ):
            raise PhysicsError("INVALID_COMMAND", "COOPERATIVE_BINDING")
        previous = self.executions.get(command.execution_id)
        if previous is not None:
            if previous.command != command:
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            return self.status(command.execution_id)
        part = self.parts.get(command.part_name)
        if part is None or part.minimum_manipulators != 2 or len(self.executions) > 253:
            raise PhysicsError("INVALID_COMMAND", "COOPERATIVE_PART_OR_CAPACITY")
        if any(name in self.active for name in command.robot_names):
            raise PhysicsError("ROBOT_BUSY", "EXECUTION_STILL_ACTIVE")
        members = []
        for name, grasp in zip(command.robot_names, command.grasp_indices):
            key = "__coop." + hashlib.sha256(f"{command.execution_id}:{name}".encode()).hexdigest()
            single = ManipulationCommand(
                key,
                name,
                command.kind,
                command.part_name,
                grasp,
                command.destination_name,
                command.max_duration_ticks,
                command.additional_mate_names,
            )
            execution = _Execution(
                single, tick, updated_tick=tick, load_share=0.5, cooperative_id=command.execution_id
            )
            self._admit_manipulation(execution, self.robots[name])
            members.append(execution)
        # No reservation/control mutation occurs before both admissions succeed.
        self.executions[command.execution_id] = _Execution(command, tick, updated_tick=tick)
        self.cooperatives[command.execution_id] = tuple(e.command.execution_id for e in members)
        body = self.data.body(f"part.{command.part_name}")
        self.cooperative_poses[command.execution_id] = native_pose(body.xpos, body.xquat)
        for execution in members:
            self.executions[execution.command.execution_id] = execution
            self.active[execution.command.robot_name] = execution.command.execution_id
            self.latest[execution.command.robot_name] = execution.command.execution_id
        return self.status(command.execution_id)

    def _cooperative_barriers(self, tick):
        for key, member_keys in self.cooperatives.items():
            master = self.executions[key]
            members = [self.executions[k] for k in member_keys]
            robots = [self.robots[e.command.robot_name] for e in members]
            if master.phase in {"STOPPED", "PLACED", "FAILED", "UNKNOWN"}:
                continue
            if any(e.phase == "UNKNOWN" for e in members):
                reason = next(e.reason for e in members if e.phase == "UNKNOWN")
                for e, robot in zip(members, robots):
                    e.transition("UNKNOWN", tick, reason)
                    self.active[robot.name] = e.command.execution_id
                    self.targets[robot.name] = self.data.qpos[self.qadr[robot.name]].copy()
                    self.velocities[robot.name].fill(0)
                    self._actuate(robot, self.targets[robot.name])
                master.transition("UNKNOWN", tick, reason)
                continue
            if all(e.phase == "GRASP_READY" for e in members):
                # Recheck both measured contacts at the same native boundary.
                if all(
                    self._tool_at(r, e.goal, self.bindings.position_tolerance_m)
                    and self._tool_contact(r, e.command.part_name)
                    >= self.bindings.contact_force_min_n
                    and self._relative_speed(r, e.command) <= self.bindings.relative_speed_m_s
                    for r, e in zip(robots, members)
                ):
                    for r, e in zip(robots, members):
                        eq = self.model.equality(
                            connector_name(r.name, e.command.part_name, e.command.grasp_index)
                        ).id
                        self.data.eq_active[eq] = 1
                        self.attachments[r.name] = e
                        e.transition("LIFT", tick)
            if all(e.phase == "PLACE_READY" for e in members):
                for e in members:
                    e.transition("LOWER", tick)
            target_pose = None
            if all(e.phase in {"LIFT", "PLACE_APPROACH"} for e in members):
                target_pose = offset_pose(
                    members[0].original_support.pose,
                    self.bindings.cooperative_lift_clearance_m
                    if all(e.phase == "LIFT" for e in members)
                    else self.bindings.lift_clearance_m,
                )
            elif all(
                e.phase in {"LOWER", "STOP_REQUESTED", "RELEASE_READY"} for e in members
            ) and all(r.name in self.attachments for r in robots):
                target_pose = offset_pose(members[0].original_support.pose, -0.001)
            if target_pose is not None:
                current = self.cooperative_poses[key]
                if (
                    all(e.phase == "PLACE_APPROACH" and e.mate_name for e in members)
                    and current.xyz_m[2] < target_pose.xyz_m[2] - 0.005
                ):
                    # Clear the installed support height before lateral carry.
                    target_pose = Pose(
                        (current.xyz_m[0], current.xyz_m[1], target_pose.xyz_m[2]),
                        current.quaternion_xyzw,
                    )
                elif (
                    all(e.phase == "STOP_REQUESTED" for e in members)
                    and np.linalg.norm(np.array(current.xyz_m[:2]) - target_pose.xyz_m[:2]) > 0.005
                ):
                    # Return above the original support before descending.
                    target_pose = Pose(
                        (
                            target_pose.xyz_m[0],
                            target_pose.xyz_m[1],
                            max(
                                current.xyz_m[2],
                                target_pose.xyz_m[2] + self.bindings.lift_clearance_m,
                            ),
                        ),
                        target_pose.quaternion_xyzw,
                    )
                frames = [
                    self.parts[e.command.part_name].grasp_frames[e.command.grasp_index]
                    for e in members
                ]
                residuals = [
                    pose_distance(self.observe(r.name).tool_pose, compose_pose(current, frame))
                    for r, frame in zip(robots, frames)
                ]
                if all(
                    distance < 0.01 and angle < self.bindings.orientation_tolerance_rad
                    for distance, angle in residuals
                ):
                    delta = np.array(target_pose.xyz_m) - current.xyz_m
                    distance = float(np.linalg.norm(delta))
                    xyz = np.array(current.xyz_m) + delta * min(
                        1.0, 0.1 * self.bindings.dt_s / max(distance, 1e-12)
                    )
                    first, second = (
                        np.array(current.quaternion_xyzw),
                        np.array(target_pose.quaternion_xyzw),
                    )
                    if float(first @ second) < 0:
                        second = -second
                    angle = pose_distance(current, target_pose)[1]
                    ratio = min(1.0, 0.3 * self.bindings.dt_s / max(angle, 1e-12))
                    quaternion = first + (second - first) * ratio
                    quaternion /= np.linalg.norm(quaternion)
                    self.cooperative_poses[key] = Pose(
                        tuple(map(float, xyz)), tuple(map(float, quaternion))
                    )
            if all(e.phase == "RELEASE_READY" for e in members):
                if all(
                    self._support_ready(e) and self._part_speed(e.command.part_name) <= 0.02
                    for e in members
                ):
                    for r, e in zip(robots, members):
                        eq = self.model.equality(
                            connector_name(r.name, e.command.part_name, e.command.grasp_index)
                        ).id
                        self.data.eq_active[eq] = 0
                        del self.attachments[r.name]
                        e.transition("RELEASE_VERIFY", tick, e.reason)
            phases = {e.phase for e in members}
            if "FAILED" in phases and not all(e.phase == "FAILED" for e in members):
                for e in members:
                    if e.phase not in {"STOPPED", "PLACED", "FAILED"} and not e.cancel_requested:
                        self.cancel(e.command.execution_id, tick)
                        e.reason = "COOPERATIVE_PEER_FAILED"
            phase = next(iter(phases)) if len(phases) == 1 else "RUNNING"
            if phase != master.phase:
                master.transition(phase, tick, next((e.reason for e in members if e.reason), None))

    @staticmethod
    def _mate_names(execution):
        return (
            (execution.mate_name, *execution.command.additional_mate_names)
            if execution.mate_name
            else ()
        )

    def _admit_manipulation(self, execution, robot):
        command = execution.command
        extras = command.additional_mate_names
        if (
            not isinstance(extras, tuple)
            or len(extras) > 3
            or any(not isinstance(name, str) or not 1 <= len(name) <= 128 for name in extras)
            or extras != tuple(sorted(set(extras)))
            or command.destination_name in extras
            or (
                extras
                and (command.kind != "place" or command.destination_name not in self.assembly.mates)
            )
        ):
            raise PhysicsError("INVALID_COMMAND", "ADDITIONAL_MATES")
        part = self.parts.get(command.part_name)
        if part is None or robot.kind != "cartesian_arm":
            raise PhysicsError("INVALID_COMMAND", "UNSUPPORTED_GRASP")
        if part.minimum_manipulators != (2 if execution.cooperative_id else 1):
            raise PhysicsError("INVALID_COMMAND", "COOPERATIVE_LIFT_REQUIRED")
        if part.mass_kg * execution.load_share > robot.payload_kg:
            raise PhysicsError("INVALID_COMMAND", "PAYLOAD_EXCEEDED")
        if type(command.grasp_index) is not int or not 0 <= command.grasp_index < len(
            part.grasp_frames
        ):
            raise PhysicsError("INVALID_COMMAND", "UNKNOWN_GRASP")
        if command.kind == "pickup":
            if (
                command.destination_name is not None
                or robot.name in self.attachments
                or any(v.command.part_name == part.part_name for v in self.attachments.values())
            ):
                raise PhysicsError("INVALID_COMMAND", "ALREADY_ATTACHED_OR_DESTINATION")
            if any(
                isinstance(self.executions[k].command, ManipulationCommand)
                and self.executions[k].command.part_name == part.part_name
                for k in self.active.values()
            ):
                raise PhysicsError("INVALID_COMMAND", "PART_ALREADY_RESERVED")
            support = self._support(part.part_name)
            if support is None:
                raise PhysicsError("INVALID_COMMAND", "OBSERVED_SUPPORT_REQUIRED")
            body = self.data.body(f"part.{part.part_name}")
            execution.original_support = SupportTarget(
                "original-support", part.part_name, native_pose(body.xpos, body.xquat), support
            )
            execution.goal = self._part_grasp(command)
        elif command.kind == "place":
            held = self.attachments.get(robot.name)
            if held is not None and bool(held.cooperative_id) != bool(execution.cooperative_id):
                raise PhysicsError("INVALID_COMMAND", "COOPERATIVE_CUSTODY_REQUIRED")
            destination = self.destinations.get(command.destination_name)
            if command.destination_name in self.carriers.targets:
                destination = self.carriers.target(command.destination_name)
            if command.destination_name in self.assembly.mates:
                mate = self.assembly.mates[command.destination_name]
                pose = self.assembly.target(mate.mate_name, command.part_name)
                for name in (mate.mate_name, *extras):
                    other_pose = self.assembly.target(name, command.part_name)
                    other = self.assembly.mates[name]
                    if other.assembly_name != mate.assembly_name:
                        raise PhysicsError("INVALID_COMMAND", "MATE_ASSEMBLY_MISMATCH")
                    position, angle = pose_distance(pose, other_pose)
                    if position > self.assembly.POSITION_M or angle > self.assembly.ANGLE_RAD:
                        raise PhysicsError("INVALID_COMMAND", "INCONSISTENT_MATE_TARGETS")
                    if not self.assembly.supported(other.support_part_name):
                        raise PhysicsError("INVALID_COMMAND", "MATE_SUPPORT_REQUIRED")
                    if self.assembly.observe(name).latch_active:
                        raise PhysicsError("INVALID_COMMAND", "MATE_ALREADY_LATCHED")
                execution.mate_name = mate.mate_name
                destination = SupportTarget(
                    mate.mate_name, command.part_name, pose, "mate:" + mate.mate_name
                )

            if (
                held is None
                or held.command.part_name != command.part_name
                or held.command.grasp_index != command.grasp_index
                or destination is None
                or destination.part_name != part.part_name
            ):
                raise PhysicsError("INVALID_COMMAND", "HELD_PART_AND_DESTINATION_REQUIRED")
            execution.original_support = destination
            execution.goal = compose_pose(destination.pose, part.grasp_frames[command.grasp_index])
        else:
            raise PhysicsError("INVALID_COMMAND", "UNKNOWN_SKILL")
        self._workspace(robot, execution.goal)
        if command.kind == "pickup" and command.part_name in self.pickup_clearance_part_names:
            self._plan_pickup_clearance(execution, robot)
        if command.kind == "place" and not execution.cooperative_id:
            self._plan_reorientation(execution, robot)

    def _plan_pickup_clearance(self, execution, robot):
        current = self.observe(robot.name).tool_pose
        approach = normal_offset(execution.goal, 0.08)
        height = max(current.xyz_m[2], approach.xyz_m[2]) + self.bindings.lift_clearance_m
        first = Pose((*current.xyz_m[:2], height), current.quaternion_xyzw)
        second = Pose(first.xyz_m, approach.quaternion_xyzw)
        third = Pose((*approach.xyz_m[:2], height), approach.quaternion_xyzw)
        for waypoint in (first, second, third):
            self._workspace(robot, waypoint)
        execution.reorientation_waypoints = (first, second, third)
        execution.reorientation_pose = current

    def _plan_reorientation(self, execution, robot):
        current = self.observe(robot.name).tool_pose
        execution.reorientation_waypoints = ()
        execution.reorientation_index = 0
        if (
            not execution.mate_name
            and pose_distance(current, execution.goal)[1] <= self.bindings.orientation_tolerance_rad
        ):
            return
        part = self.parts[execution.command.part_name]
        frame = part.grasp_frames[execution.command.grasp_index]
        # Frozen CAD bounds are centered in X/Y with Z=0 at the part bottom.
        # All corners bound the unchanged geometry throughout the rotation.
        x, y, z = part.dimensions_m
        corners = np.array(
            [(a * x / 2, b * y / 2, c * z) for a in (-1, 1) for b in (-1, 1) for c in (0, 1)]
        )
        relative = (corners - frame.xyz_m) @ matrix(frame)
        angle = pose_distance(current, execution.goal)[1]
        count = max(1, math.ceil(angle / self.ROTATION_SAMPLE_RAD))
        radius = float(np.linalg.norm(relative, axis=1).max())
        below = max(
            -float(
                (relative @ matrix(interpolate_pose(current, execution.goal, i / count)).T)[
                    :, 2
                ].min()
            )
            for i in range(count + 1)
        ) + radius * angle / (2 * count)
        # The half-step angular bound covers the continuous sweep between samples.
        held = self.attachments[robot.name]
        source = held.original_support.pose
        destination = execution.original_support.pose
        support_z = max(
            float((corners @ matrix(pose).T)[:, 2].min()) + pose.xyz_m[2]
            for pose in (source, destination)
        )
        height = max(
            current.xyz_m[2],
            execution.goal.xyz_m[2] + self.bindings.lift_clearance_m,
            support_z + below + self.CLEARANCE_MARGIN_M,
        )
        first = Pose((current.xyz_m[0], current.xyz_m[1], height), current.quaternion_xyzw)
        second = Pose(first.xyz_m, execution.goal.quaternion_xyzw)
        third = Pose(
            (execution.goal.xyz_m[0], execution.goal.xyz_m[1], height),
            execution.goal.quaternion_xyzw,
        )
        for waypoint in (first, second, third):
            self._workspace(robot, waypoint)
        execution.reorientation_waypoints = (first, second, third)
        execution.reorientation_pose = current

    def _reorientation(self, execution, robot, tick):
        index = execution.reorientation_index
        goal = execution.reorientation_waypoints[index]
        current = execution.reorientation_pose
        actual = self.observe(robot.name).tool_pose
        distance, angle = pose_distance(current, goal)
        tracking_distance, tracking_angle = pose_distance(actual, current)
        if (
            tracking_distance < self.TRACKING_POSITION_M
            and tracking_angle < self.TRACKING_ANGLE_RAD
        ):
            fraction = min(
                1.0,
                self.TRANSFER_SPEED_M_S * self.bindings.dt_s / max(distance, 1e-12),
                self.TRANSFER_SPEED_RAD_S * self.bindings.dt_s / max(angle, 1e-12),
            )
            execution.reorientation_pose = interpolate_pose(current, goal, fraction)
        if self._stable(execution, tick, self._tool_at(robot, goal, 0.008), 50):
            execution.reorientation_index += 1
            if execution.reorientation_index == len(execution.reorientation_waypoints):
                execution.reorientation_waypoints = ()
                execution.transition(
                    "STOP_REQUESTED"
                    if execution.cancel_requested
                    else "LIFT"
                    if execution.phase in {"PICKUP_BALANCE", "PICKUP_CENTER"}
                    else "APPROACH"
                    if execution.command.kind == "pickup"
                    else "PLACE_APPROACH",
                    tick,
                    execution.reason,
                )
            else:
                prefix = (
                    "STOP"
                    if execution.cancel_requested
                    else "PICKUP"
                    if execution.command.kind == "pickup"
                    else "PLACE"
                )
                execution.transition(
                    prefix + ("_CLEARANCE", "_ROTATE", "_TRANSLATE")[execution.reorientation_index],
                    tick,
                    execution.reason,
                )
        return execution.reorientation_pose

    def _workspace(self, robot, pose):
        base = self.data.body(f"{robot.name}.base")
        point = base.xmat.reshape(3, 3).T @ (np.array(pose.xyz_m) - base.xpos)
        # Necessary workspace bound; actual IK/contacts/limits still determine
        # feasibility. Wrist offsets require margins, never a reach guarantee.
        if not (0.42 <= point[0] <= 1.5 and abs(point[1]) <= 0.65 and -0.22 <= point[2] <= 1.8):
            raise PhysicsError("INVALID_COMMAND", "UNREACHABLE_WORKSPACE")

    def fail_closed(self, tick, reason):
        """Retain uncertain custody when the containing native World faults."""
        keys = set(self.active.values()) | {
            e.command.execution_id for e in self.attachments.values()
        }
        for key in keys:
            execution = self.executions[key]
            execution.transition("UNKNOWN", tick, reason)
            self.active[execution.command.robot_name] = key
        for master, members in self.cooperatives.items():
            if any(key in keys for key in members):
                self.executions[master].transition("UNKNOWN", tick, reason)
        for ids in self.actuators.values():
            self.data.ctrl[ids] = 0

    def checkpoint_state(self):
        """Private controller export; no automatic restoration or custody claim."""
        return {
            "profile_sha256": self.bindings.profile_sha256,
            "bindings": asdict(self.bindings),
            "source_sha256": self.source_sha256,
            "release_profile": (
                "engram.swarm-demo/supported-release-stow-scoped.v3"
                if self.release_stow_part_names is not None
                else "engram.swarm-demo/supported-release-stow.v2"
                if self.stow_after_release
                else "engram.swarm-demo/supported-release.v1"
            ),
            **(
                {"release_stow_part_names": list(self.release_stow_part_names)}
                if self.release_stow_part_names is not None
                else {}
            ),
            "pickup_lateral_targets": list(self.pickup_lateral_targets.items()),
            "pickup_clearance_profile": {
                "schema_version": "engram.swarm-demo/mast-clearance.v2",
                "released_stow_x_m": 0.85,
                "part_names": list(self.pickup_clearance_part_names),
            },
            "trajectory_profile": {
                "schema_version": self.TRAJECTORY_VERSION,
                "clearance_margin_m": self.CLEARANCE_MARGIN_M,
                "rotation_sample_rad": self.ROTATION_SAMPLE_RAD,
                "linear_speed_m_s": self.TRANSFER_SPEED_M_S,
                "angular_speed_rad_s": self.TRANSFER_SPEED_RAD_S,
                "tracking_position_m": self.TRACKING_POSITION_M,
                "tracking_angle_rad": self.TRACKING_ANGLE_RAD,
                "payload_gravity": "measured COM lever moment for single-arm custody within unchanged actuator limits",
            },
            "assembly": self.assembly.checkpoint_state(),
            "executions": {key: asdict(value) for key, value in sorted(self.executions.items())},
            "active": dict(sorted(self.active.items())),
            "latest": dict(sorted(self.latest.items())),
            "cooperatives": dict(sorted(self.cooperatives.items())),
            "cooperative_poses": {
                key: asdict(value) for key, value in sorted(self.cooperative_poses.items())
            },
            "attachments": {
                name: value.command.execution_id for name, value in sorted(self.attachments.items())
            },
            "targets": {name: value.tolist() for name, value in sorted(self.targets.items())},
            "velocities": {name: value.tolist() for name, value in sorted(self.velocities.items())},
            "destinations": {
                name: asdict(value) for name, value in sorted(self.destinations.items())
            },
            "last_tick": self.last_tick,
            **(
                {"carrier_supports": self.carriers.checkpoint_state()}
                if self.carriers.targets
                else {}
            ),
        }

    def status(self, key):
        if key not in self.executions:
            raise PhysicsError("UNKNOWN_EXECUTION", "EXECUTION_NOT_ACCEPTED")
        e = self.executions[key]
        if isinstance(e.command, CooperativeManipulationCommand):
            return CooperativeStatus(
                key, e.command.robot_names, e.phase, e.reason, e.accepted_tick, e.updated_tick
            )
        return CommandStatus(
            key, e.command.robot_name, e.phase, e.reason, e.accepted_tick, e.updated_tick
        )

    def cancel(self, key, tick):
        self._current_tick(tick)
        self.status(key)
        e = self.executions[key]
        if key in self.cooperatives:
            if e.phase in {"STOPPED", "PLACED", "FAILED", "UNKNOWN"}:
                return self.status(key)
            members = self.cooperatives[key]
            if any(
                self.latest.get(self.executions[member].command.robot_name) != member
                for member in members
            ):
                raise PhysicsError("STALE_EXECUTION", "LATER_EXECUTION_ACTIVE")
            for member in members:
                self.cancel(member, tick)
            if any(self.executions[member].phase == "UNKNOWN" for member in members):
                e.transition("UNKNOWN", tick, "ASSEMBLY_EFFECT_REQUIRES_RECONCILIATION")
            else:
                e.transition("STOP_REQUESTED", tick, "CANCELLED")
            return self.status(key)
        robot = e.command.robot_name
        if e.phase in {"STOPPED", "PLACED", "FAILED", "UNKNOWN", "COMPLETED"}:
            return self.status(key)
        if self.latest.get(robot) != key:
            raise PhysicsError("STALE_EXECUTION", "LATER_EXECUTION_ACTIVE")
        e.cancel_requested = True
        e.stop_tick = tick
        e.transition("STOP_REQUESTED", tick, "CANCELLED")
        self.active[robot] = key
        self._return_to_support(e)
        return self.status(key)

    def _return_to_support(self, e):
        robot = e.command.robot_name
        if e.mate_name:
            if any(self.assembly.observe(name).latch_active for name in self._mate_names(e)):
                e.transition("UNKNOWN", e.updated_tick, "ASSEMBLY_EFFECT_REQUIRES_RECONCILIATION")
                self.targets[robot] = self.data.qpos[self.qadr[robot]].copy()
                self.velocities[robot].fill(0)
                return
            for name in self._mate_names(e):
                self.assembly.stable_since.pop(name, None)
            e.mate_name = None
        if robot in self.attachments:
            e.original_support = self.attachments[robot].original_support
            e.goal = compose_pose(
                e.original_support.pose,
                self.parts[e.command.part_name].grasp_frames[e.command.grasp_index],
            )
            if not e.cooperative_id:
                try:
                    self._plan_reorientation(e, self.robots[robot])
                except PhysicsError:
                    e.transition("UNKNOWN", e.updated_tick, "RETURN_CLEARANCE_UNREACHABLE")
                if e.reorientation_waypoints:
                    e.transition("STOP_CLEARANCE", e.updated_tick, e.reason)
        else:
            self.targets[robot] = self.data.qpos[self.qadr[robot]].copy()
            self.velocities[robot].fill(0)

    def observe(self, robot_name):
        robot = self.robots[robot_name]
        tool, force, torque = None, (), ()
        if robot.tool_site:
            site = self.model.site(robot.tool_site).id
            quaternion = np.zeros(4)
            mujoco.mju_mat2Quat(quaternion, self.data.site_xmat[site])
            tool = native_pose(self.data.site_xpos[site], quaternion)
            force = self._sensor(f"{robot_name}.arm.load")
            torque = self._sensor(f"{robot_name}.arm.moment")
        else:
            force = self._sensor(f"{robot_name}.lift.load")
            torque = self._sensor(f"{robot_name}.lift.moment")
        held = self.attachments.get(robot_name)
        return MechanismObservation(
            robot_name,
            round(float(self.data.time) / self.bindings.dt_s),
            tuple(map(float, self.data.qpos[self.qadr[robot_name]])),
            tuple(map(float, self.data.qvel[self.dadr[robot_name]])),
            tuple(map(float, self.data.actuator_force[self.actuators[robot_name]])),
            tool,
            force,
            torque,
            None if held is None else held.command.part_name,
        )

    def _sensor(self, name):
        sensor = self.model.sensor(name)
        return tuple(
            map(float, self.data.sensordata[sensor.adr[0] : sensor.adr[0] + sensor.dim[0]])
        )

    def update(self, tick, *, service_goals=None):
        self._current_tick(tick)
        if tick <= self.last_tick:
            raise PhysicsError("NATIVE_FAULT", "MECHANISM_CLOCK")
        if not all(
            np.isfinite(v).all()
            for v in (self.data.qpos, self.data.qvel, self.data.qacc, self.data.sensordata)
        ):
            self.fail_closed(tick, "NONFINITE_MECHANISM")
            raise PhysicsError("NATIVE_FAULT", "NONFINITE_MECHANISM")
        self.last_tick = tick
        before_ctrl, before_eq = self.data.ctrl.copy(), self.data.eq_active.copy()
        for robot in self.robots.values():
            target = self.targets[robot.name].copy()
            if service_goals and robot.name in service_goals:
                if robot.name in self.active or robot.name in self.attachments:
                    raise PhysicsError("ROBOT_BUSY", "SERVICE_TOOL_NOT_ISOLATED")
                goal = service_goals[robot.name]
                self._workspace(robot, goal)
                target = self._ik(robot, goal)
            key = self.active.get(robot.name)
            # HELD custody still requires monitoring while waiting for the next skill.
            monitored = self.executions[key] if key else self.attachments.get(robot.name)
            if monitored is not None:
                self._runtime_guard(monitored, robot, tick)
                if monitored.phase == "UNKNOWN":
                    self.active[robot.name] = monitored.command.execution_id
                    self._actuate(robot, self.targets[robot.name])
                    continue
            if key:
                e = self.executions[key]
                if (
                    tick - e.accepted_tick >= e.command.max_duration_ticks
                    and not e.cancel_requested
                ):
                    e.cancel_requested = True
                    e.stop_tick = tick
                    e.transition("STOP_REQUESTED", tick, "DURATION_EXCEEDED")
                    self._return_to_support(e)
                if isinstance(e.command, LiftCommand):
                    target = self._lift(e, robot, tick)
                else:
                    self._contact_guard(e, robot, tick)
                    goal = self._manipulation(e, robot, tick)
                    if goal is not None:
                        target = self._ik(robot, goal)
                if e.phase in {"COMPLETED", "HELD", "PLACED", "STOPPED", "FAILED"}:
                    self.active.pop(robot.name, None)
            self._actuate(robot, target)
        self._cooperative_barriers(tick)
        self.carriers.update()
        return not np.array_equal(before_ctrl, self.data.ctrl) or not np.array_equal(
            before_eq, self.data.eq_active
        )

    def _current_tick(self, tick):
        if (
            type(tick) is not int
            or tick < 0
            or abs(float(self.data.time) - tick * self.bindings.dt_s) > 1e-7
        ):
            raise PhysicsError("NATIVE_FAULT", "MECHANISM_CLOCK")

    def motion_fault(self, robot_name):
        """Measured motion envelope shared by skills and isolated service detents."""
        velocity = np.abs(self.data.qvel[self.dadr[robot_name]])
        speeds = self.axis_limits[robot_name][2]
        if np.any(velocity > speeds * 1.5 + 0.02):
            return "MECHANISM_OVERSPEED"
        if self.data.body(f"{robot_name}.base").xmat.reshape(3, 3)[2, 2] < math.cos(0.15):
            return "MECHANISM_BASE_TILT"
        return None

    def _runtime_guard(self, e, robot, tick):
        if e.phase == "UNKNOWN":
            return
        if e.phase == "RELEASE_STOW" and not self._released_support_stable(e):
            e.transition("UNKNOWN", tick, "RELEASED_SUPPORT_LOST")
            self.targets[robot.name] = self.data.qpos[self.qadr[robot.name]].copy()
            self.velocities[robot.name].fill(0)
            return
        if any(self.assembly.observe(name).latch_fault for name in self._mate_names(e)):
            e.transition("UNKNOWN", tick, "ASSEMBLY_LATCH_LOST")
            self.targets[robot.name] = self.data.qpos[self.qadr[robot.name]].copy()
            self.velocities[robot.name].fill(0)
            return
        reason = self.motion_fault(robot.name) or self.carriers.handoff_fault(e)
        if (
            reason is None
            and robot.kind == "fork_lift"
            and self._lift_load(robot)
            > robot.payload_kg * 9.81 * (1.0 if e.cooperative_id else 1.3) + 10
        ):
            reason = "MECHANISM_OVERLOAD"
        elif reason is None and robot.name in self.attachments:
            held = self.attachments[robot.name].command
            eq = self.model.equality(
                connector_name(robot.name, held.part_name, held.grasp_index)
            ).id
            distance, angle = pose_distance(
                self.observe(robot.name).tool_pose, self._part_grasp(held)
            )
            if (
                not self.data.eq_active[eq]
                or distance > self.bindings.position_tolerance_m
                or angle > self.bindings.orientation_tolerance_rad
            ):
                reason = "GRASP_CONSTRAINT_LOST"
            elif (
                np.linalg.norm(self._sensor(f"{robot.name}.arm.load"))
                > robot.payload_kg * 9.81 * (1.0 if e.cooperative_id else 1.3) + 10
            ):
                reason = "MECHANISM_OVERLOAD"
        if reason:
            e.transition("UNKNOWN", tick, reason)
            self.targets[robot.name] = self.data.qpos[self.qadr[robot.name]].copy()
            self.velocities[robot.name].fill(0)

    def _contact_guard(self, e, robot, tick):
        if e.phase in {"UNKNOWN", "FAILED", "STOPPED"} or e.cancel_requested:
            return
        part = self.model.body(f"part.{e.command.part_name}").id
        tool = self.model.geom(robot.tool_geom).id
        geoms = self.data.contact.geom
        indices = np.flatnonzero(np.isin(geoms, self.mechanism_geoms[robot.name]).any(axis=1))
        for i in indices:
            a, b = map(int, geoms[i])
            if (a == tool and self.model.geom_bodyid[b] == part) or (
                b == tool and self.model.geom_bodyid[a] == part
            ):
                continue
            force = np.zeros(6)
            mujoco.mj_contactForce(self.model, self.data, int(i), force)
            if force[0] <= self.bindings.contact_force_min_n:
                continue
            if robot.name in self.attachments:
                e.transition("UNKNOWN", tick, "UNEXPECTED_MECHANISM_CONTACT")
            else:
                e.cancel_requested, e.stop_tick = True, tick
                e.transition("STOP_REQUESTED", tick, "UNEXPECTED_MECHANISM_CONTACT")
            self.targets[robot.name] = self.data.qpos[self.qadr[robot.name]].copy()
            self.velocities[robot.name].fill(0)
            break

    def _lift(self, e, robot, tick):
        target = self.targets[robot.name].copy()
        if e.phase == "ACCEPTED":
            e.transition("STARTED", tick)
        if e.phase != "STOP_REQUESTED":
            target[0] = e.command.height_m
        q, v = self.data.qpos[self.qadr[robot.name]][0], self.data.qvel[self.dadr[robot.name]][0]
        if self._stable(e, tick, abs(q - target[0]) < 0.003 and abs(v) < 0.01, 100):
            phase = (
                "STOPPED"
                if e.cancel_requested and e.reason == "CANCELLED"
                else "FAILED"
                if e.cancel_requested
                else "COMPLETED"
            )
            e.transition(phase, tick, e.reason)
        return target

    @staticmethod
    def _stable(e, tick, condition, duration):
        if not condition:
            e.stable_since = None
        elif e.stable_since is None:
            e.stable_since = tick
        return e.stable_since is not None and tick - e.stable_since >= duration

    def _manipulation(self, e, robot, tick):
        if e.phase == "UNKNOWN":
            return None
        if e.cancel_requested and tick - e.stop_tick > 5000:
            e.transition("UNKNOWN", tick, "SUPPORT_NOT_REESTABLISHED")
            self.targets[robot.name] = self.data.qpos[self.qadr[robot.name]].copy()
            return None
        if e.mate_name and not e.cancel_requested:
            pose = self.assembly.target(e.mate_name, e.command.part_name)
            e.original_support = SupportTarget(
                e.mate_name, e.command.part_name, pose, "mate:" + e.mate_name
            )
            e.goal = compose_pose(
                pose, self.parts[e.command.part_name].grasp_frames[e.command.grasp_index]
            )
        if e.phase == "ACCEPTED":
            e.transition(
                ("PICKUP_CLEARANCE" if e.reorientation_waypoints else "APPROACH")
                if e.command.kind == "pickup"
                else "PLACE_CLEARANCE"
                if e.reorientation_waypoints
                else "PLACE_APPROACH",
                tick,
            )
        if e.reorientation_waypoints and e.phase in {
            "PICKUP_BALANCE",
            "PICKUP_CLEARANCE",
            "PICKUP_ROTATE",
            "PICKUP_TRANSLATE",
            "PICKUP_CENTER",
            "PLACE_CLEARANCE",
            "PLACE_ROTATE",
            "PLACE_TRANSLATE",
            "STOP_CLEARANCE",
            "STOP_ROTATE",
            "STOP_TRANSLATE",
        }:
            return self._reorientation(e, robot, tick)
        if e.phase == "STOP_REQUESTED" and robot.name not in self.attachments:
            stopped = np.linalg.norm(self.data.qvel[self.dadr[robot.name]]) < 0.01
            if self._stable(e, tick, stopped, 100):
                e.transition("STOPPED" if e.reason == "CANCELLED" else "FAILED", tick, e.reason)
            return None
        if e.phase in {"APPROACH", "PLACE_APPROACH"}:
            goal = (
                normal_offset(e.goal, 0.08)
                if e.phase == "APPROACH"
                else offset_pose(e.goal, self.bindings.lift_clearance_m)
            )
            if self._stable(e, tick, self._tool_at(robot, goal, 0.005), 25):
                e.transition(
                    "CONTACT"
                    if e.phase == "APPROACH"
                    else "PLACE_READY"
                    if e.cooperative_id
                    else "LOWER",
                    tick,
                )
            return (
                self._cooperative_goal(e)
                if e.cooperative_id and e.command.kind == "place"
                else goal
            )
        if e.phase == "CONTACT":
            goal = normal_offset(e.goal, -0.001)
            at_grasp = self._tool_at(robot, e.goal, self.bindings.position_tolerance_m)
            touching = (
                self._tool_contact(robot, e.command.part_name) >= self.bindings.contact_force_min_n
            )
            if self._stable(
                e,
                tick,
                at_grasp
                and touching
                and self._relative_speed(robot, e.command) <= self.bindings.relative_speed_m_s,
                25,
            ):
                eq = self.model.equality(
                    connector_name(robot.name, e.command.part_name, e.command.grasp_index)
                ).id
                if any(
                    v.command.part_name == e.command.part_name for v in self.attachments.values()
                ):
                    e.transition("FAILED", tick, "PART_ALREADY_ATTACHED")
                    return None
                if e.cooperative_id:
                    e.transition("GRASP_READY", tick)
                    return goal
                self.data.eq_active[eq] = 1
                self.attachments[robot.name] = e
                e.transition("LIFT", tick)
            return goal
        if e.phase == "GRASP_READY":
            return normal_offset(e.goal, -0.001)
        if e.phase == "RELEASE_READY":
            return self._cooperative_goal(e)
        if e.phase == "PLACE_READY":
            return self._cooperative_goal(e)
        if e.phase == "LIFT":
            final_goal = e.held_goal or offset_pose(
                e.goal,
                self.bindings.cooperative_lift_clearance_m
                if e.cooperative_id
                else self.bindings.lift_clearance_m,
            )
            goal = self._cooperative_goal(e) if e.cooperative_id else final_goal
            part_z = self.data.body(f"part.{e.command.part_name}").xpos[2]
            if self._stable(
                e,
                tick,
                self._tool_at(robot, final_goal, 0.008)
                and (
                    not e.cooperative_id
                    or np.linalg.norm(self._sensor(f"{robot.name}.arm.load")) > 40
                )
                and part_z - e.original_support.pose.xyz_m[2] >= 0.18
                and self._support(e.command.part_name) is None,
                100,
            ):
                if (
                    e.command.part_name in self.pickup_lateral_targets
                    or e.command.part_name in self.pickup_clearance_part_names
                ) and e.held_goal is None:
                    current = self.observe(robot.name).tool_pose
                    base = self.data.body(f"{robot.name}.base")
                    rotation = base.xmat.reshape(3, 3)
                    local = rotation.T @ (np.asarray(current.xyz_m) - base.xpos)
                    local[1] = self.pickup_lateral_targets.get(e.command.part_name, 0.0)
                    e.held_goal = Pose(
                        tuple(map(float, base.xpos + rotation @ local)), current.quaternion_xyzw
                    )
                    self._workspace(robot, e.held_goal)
                    e.reorientation_waypoints = (e.held_goal,)
                    e.reorientation_index = 0
                    e.reorientation_pose = current
                    e.transition(
                        "PICKUP_BALANCE"
                        if e.command.part_name in self.pickup_lateral_targets
                        else "PICKUP_CENTER",
                        tick,
                    )
                else:
                    e.transition("HELD", tick)
            return goal
        if e.phase in {"LOWER", "STOP_REQUESTED"}:
            goal = self._cooperative_goal(e) if e.cooperative_id else offset_pose(e.goal, -0.001)
            if e.mate_name:
                workers = (
                    self.executions[e.cooperative_id].command.robot_names
                    if e.cooperative_id
                    else (robot.name,)
                )
                for name in self._mate_names(e):
                    self.assembly.update(name, e.command.part_name, workers)
            contact_force = (
                min(self.assembly.observe(name).contact_force_n for name in self._mate_names(e))
                if e.mate_name
                else self._support_force(e.command.part_name, e.original_support.support_geometry)
            )
            if contact_force > self.bindings.contact_force_min_n:
                # Transfer actual load onto the observed support before release.
                # A connector carrying all weight is not support evidence.
                e.load_share = max(0.0, e.load_share - self.bindings.dt_s / 0.2)
            supported = self._support_ready(e)
            part = self.data.body(f"part.{e.command.part_name}")
            pose_ok = (
                pose_distance(native_pose(part.xpos, part.xquat), e.original_support.pose)[0]
                <= self.bindings.position_tolerance_m
            )
            if self._stable(
                e,
                tick,
                supported
                and pose_ok
                and self._tool_at(robot, e.goal, 0.02)
                and self._part_speed(e.command.part_name) <= 0.02,
                25,
            ):
                eq = self.model.equality(
                    connector_name(robot.name, e.command.part_name, e.command.grasp_index)
                ).id
                if e.cooperative_id:
                    e.transition("RELEASE_READY", tick, e.reason)
                    return goal
                self.data.eq_active[eq] = 0
                del self.attachments[robot.name]
                e.transition("RELEASE_VERIFY", tick, e.reason)
            return goal
        if e.phase in {"RELEASE_VERIFY", "RELEASE_STOW"}:
            goal = e.released_stow_goal or normal_offset(e.goal, 0.08)
            stable = self._released_support_stable(e)
            stow = self.stow_after_release and (
                self.release_stow_part_names is None
                or e.command.part_name in self.release_stow_part_names
            )
            if stow and not e.cancel_requested:
                stable = stable and self._tool_at(robot, goal, 0.008)
            if self._stable(e, tick, stable, self.bindings.stable_release_ticks):
                if stow and not e.cancel_requested and e.phase == "RELEASE_VERIFY":
                    # Retract only the empty tool after measured release clearance.
                    # Preserve height/orientation; avoid sweeping back through the
                    # installed part while returning inside the travel footprint.
                    current = self.observe(robot.name).tool_pose
                    base = self.data.body(f"{robot.name}.base")
                    rotation = base.xmat.reshape(3, 3)
                    local = rotation.T @ (np.asarray(current.xyz_m) - base.xpos)
                    local[0], local[1] = (
                        (0.85 if e.command.part_name in self.pickup_clearance_part_names else 0.75),
                        0.0,
                    )
                    e.released_stow_goal = Pose(
                        tuple(map(float, base.xpos + rotation @ local)), current.quaternion_xyzw
                    )
                    e.transition("RELEASE_STOW", tick)
                    return e.released_stow_goal
                e.transition(
                    "STOPPED"
                    if e.cancel_requested and e.reason == "CANCELLED"
                    else "FAILED"
                    if e.cancel_requested
                    else "PLACED",
                    tick,
                    e.reason,
                )
            return goal
        return None

    def _released_support_stable(self, execution):
        part = self.data.body(f"part.{execution.command.part_name}")
        position, angle = pose_distance(
            native_pose(part.xpos, part.xquat), execution.original_support.pose
        )
        carrier = self.carriers.for_support(
            execution.command.part_name, execution.original_support.support_geometry
        )
        return (
            self._support_ready(execution)
            and position <= 0.02
            and angle <= self.bindings.orientation_tolerance_rad
            and (
                # The carrier support check measures cargo motion relative to
                # its forks. Keep the recipient stopped while transfer settles.
                self.carriers.stationary(carrier.carrier_name)
                if carrier
                else self._part_speed(execution.command.part_name) <= 0.02
            )
        )

    def _support_ready(self, execution):
        carrier = self.carriers.for_support(
            execution.command.part_name, execution.original_support.support_geometry
        )
        if carrier:
            # Contact alone does not establish stable transfer: retain the
            # relative speed, finite pose, load and mechanism envelope too.
            return self.carriers.fault(carrier.carrier_name) is None
        if execution.mate_name:
            return all(
                sample.latch_active
                and not sample.latch_fault
                and sample.aligned
                and sample.support_observed
                for sample in (self.assembly.observe(name) for name in self._mate_names(execution))
            )
        return (
            self._support(execution.command.part_name)
            == execution.original_support.support_geometry
        )

    def _cooperative_goal(self, execution):
        frame = self.parts[execution.command.part_name].grasp_frames[execution.command.grasp_index]
        return compose_pose(self.cooperative_poses[execution.cooperative_id], frame)

    def _part_grasp(self, command):
        site = self.model.site(f"part.{command.part_name}.grasp.{command.grasp_index}").id
        q = np.zeros(4)
        mujoco.mju_mat2Quat(q, self.data.site_xmat[site])
        return native_pose(self.data.site_xpos[site], q)

    def _tool_at(self, robot, goal, position_tolerance):
        sample = self.observe(robot.name)
        distance, angle = pose_distance(sample.tool_pose, goal)
        velocity = np.zeros(6)
        mujoco.mj_objectVelocity(
            self.model,
            self.data,
            mujoco.mjtObj.mjOBJ_SITE,
            self.model.site(robot.tool_site).id,
            velocity,
            0,
        )
        return (
            distance <= position_tolerance
            and angle <= self.bindings.orientation_tolerance_rad
            and np.linalg.norm(velocity[3:]) <= 0.02
            and np.linalg.norm(velocity[:3]) <= 0.05
        )

    def _relative_speed(self, robot, command):
        first, second = np.zeros(6), np.zeros(6)
        mujoco.mj_objectVelocity(
            self.model,
            self.data,
            mujoco.mjtObj.mjOBJ_SITE,
            self.model.site(robot.tool_site).id,
            first,
            0,
        )
        mujoco.mj_objectVelocity(
            self.model,
            self.data,
            mujoco.mjtObj.mjOBJ_SITE,
            self.model.site(f"part.{command.part_name}.grasp.{command.grasp_index}").id,
            second,
            0,
        )
        return max(
            float(np.linalg.norm(first[3:] - second[3:])),
            float(np.linalg.norm(first[:3] - second[:3])),
        )

    def _part_speed(self, name):
        speed = np.zeros(6)
        mujoco.mj_objectVelocity(
            self.model,
            self.data,
            mujoco.mjtObj.mjOBJ_BODY,
            self.model.body(f"part.{name}").id,
            speed,
            0,
        )
        return max(float(np.linalg.norm(speed[3:])), float(np.linalg.norm(speed[:3])))

    def _tool_contact(self, robot, part):
        tool = self.model.geom(robot.tool_geom).id
        body = self.model.body(f"part.{part}").id
        return sum(
            float(force[0]) for other, force, _ in self._body_contacts(body) if other == tool
        )

    def _support(self, part):
        body = self.model.body(f"part.{part}").id
        weights = self._support_loads(body)
        support = max(weights, key=weights.get, default=None)
        return (
            None
            if support is None or weights[support] < self.parts[part].mass_kg * 9.81 * 0.5
            else self.model.geom(support).name
        )

    def _support_force(self, part, support):
        body = self.model.body(f"part.{part}").id
        return self._support_loads(body).get(self.model.geom(support).id, 0.0)

    def _support_loads(self, body):
        weights = {}
        for other, _, world_force in self._body_contacts(body):
            support = self.carriers.grouped_support(body, other)
            if self.model.body_rootid[self.model.geom_bodyid[other]] == 0 or support is not None:
                key = other if support is None else support
                weights[key] = weights.get(key, 0) + max(0.0, float(world_force[2]))
        return weights

    def _body_contacts(self, body):
        force = np.zeros(6)
        geoms = self.data.contact.geom
        bodies = self.model.geom_bodyid[geoms]
        for i in np.flatnonzero((bodies == body).any(axis=1)):
            contact = self.data.contact[int(i)]
            mujoco.mj_contactForce(self.model, self.data, int(i), force)
            own_first = bodies[i, 0] == body
            other = int(geoms[i, 1 if own_first else 0])
            world_force = contact.frame.reshape(3, 3).T @ force[:3] * (-1 if own_first else 1)
            yield other, force, world_force

    def _lift_load(self, robot):
        body = self.model.body(f"{robot.name}.lift").id
        return sum(max(0.0, -float(force[2])) for _, _, force in self._body_contacts(body))

    def _jacobian(self, robot):
        jacp, jacr = np.zeros((3, self.model.nv)), np.zeros((3, self.model.nv))
        mujoco.mj_jacSite(self.model, self.data, jacp, jacr, self.model.site(robot.tool_site).id)
        return jacp[:, self.dadr[robot.name]], jacr[:, self.dadr[robot.name]]

    def _ik(self, robot, goal):
        site = self.model.site(robot.tool_site).id
        jacp, jacr = self._jacobian(robot)
        current = self.data.site_xmat[site].reshape(3, 3)
        error = np.concatenate(
            (
                np.array(goal.xyz_m) - self.data.site_xpos[site],
                rotation_vector(matrix(goal) @ current.T),
            )
        )
        jac = np.vstack((jacp, jacr))
        increment = np.linalg.solve(jac.T @ jac + np.eye(len(robot.axes)) * 1e-5, jac.T @ error)
        return self.data.qpos[self.qadr[robot.name]] + increment

    def _actuate(self, robot, target):
        dt = self.bindings.dt_s
        feedforward = self.data.qfrc_bias[self.dadr[robot.name]].copy()
        if robot.kind == "fork_lift":
            feedforward[0] += self._lift_load(robot)
        held = self.attachments.get(robot.name)
        if held:
            jacp, jacr = self._jacobian(robot)
            current = self.executions.get(self.active.get(robot.name), held)
            feedforward += (
                jacp[2] * self.parts[held.command.part_name].mass_kg * 9.81 * current.load_share
            )
            if not held.cooperative_id:
                offset = (
                    self.data.body(f"part.{held.command.part_name}").xipos
                    - self.data.site(robot.tool_site).xpos
                )
                weight = np.array(
                    (
                        0.0,
                        0.0,
                        self.parts[held.command.part_name].mass_kg * 9.81 * current.load_share,
                    )
                )
                feedforward += jacr.T @ np.cross(offset, weight)
        lower, upper, speed, acceleration, force, kp, kd = self.axis_limits[robot.name]
        error = np.clip(target, lower, upper) - self.targets[robot.name]
        desired_velocity = np.clip(error * 4, -speed, speed)
        self.velocities[robot.name] += np.clip(
            desired_velocity - self.velocities[robot.name], -acceleration * dt, acceleration * dt
        )
        self.targets[robot.name] = np.clip(
            self.targets[robot.name] + self.velocities[robot.name] * dt, lower, upper
        )
        position = self.data.qpos[self.qadr[robot.name]]
        velocity = self.data.qvel[self.dadr[robot.name]]
        efforts = np.clip(
            kp * (self.targets[robot.name] - position) - kd * velocity + feedforward, -force, force
        )
        self.data.ctrl[self.actuators[robot.name]] = efforts


def valid_pose(pose):
    return (
        isinstance(pose, Pose)
        and len(pose.xyz_m) == 3
        and len(pose.quaternion_xyzw) == 4
        and all(math.isfinite(v) for v in (*pose.xyz_m, *pose.quaternion_xyzw))
        and abs(sum(v * v for v in pose.quaternion_xyzw) - 1) < 1e-8
    )


def native_pose(position, quaternion_wxyz):
    w, x, y, z = map(float, quaternion_wxyz)
    return Pose(tuple(map(float, position)), (x, y, z, w))


def matrix(pose):
    x, y, z, w = pose.quaternion_xyzw
    result = np.zeros(9)
    mujoco.mju_quat2Mat(result, np.array((w, x, y, z)))
    return result.reshape(3, 3)


def rotation_vector(rotation):
    q, vector = np.zeros(4), np.zeros(3)
    mujoco.mju_mat2Quat(q, rotation.reshape(9))
    if q[0] < 0:
        q *= -1
    mujoco.mju_quat2Vel(vector, q, 1)
    return vector


def pose_distance(first, second):
    return float(np.linalg.norm(np.array(first.xyz_m) - second.xyz_m)), float(
        np.linalg.norm(rotation_vector(matrix(first) @ matrix(second).T))
    )


def compose_pose(parent, child):
    xyz = np.array(parent.xyz_m) + matrix(parent) @ child.xyz_m
    q = np.zeros(4)
    mujoco.mju_mat2Quat(q, (matrix(parent) @ matrix(child)).reshape(9))
    return native_pose(xyz, q)


def offset_pose(pose, height):
    return Pose((pose.xyz_m[0], pose.xyz_m[1], pose.xyz_m[2] + height), pose.quaternion_xyzw)


def normal_offset(pose, distance):
    """Approach the grasp along its own outward normal, including side frames."""
    xyz = np.array(pose.xyz_m) + matrix(pose)[:, 2] * distance
    return Pose(tuple(map(float, xyz)), pose.quaternion_xyzw)


def interpolate_pose(first, second, fraction):
    """Shortest quaternion arc; interpolation drives actuators, never native poses."""
    q1, q2 = np.array(first.quaternion_xyzw), np.array(second.quaternion_xyzw)
    dot = float(q1 @ q2)
    if dot < 0:
        q2, dot = -q2, -dot
    angle = math.acos(min(1.0, max(-1.0, dot)))
    if angle < 1e-8:
        quaternion = q1 + (q2 - q1) * fraction
    else:
        quaternion = (
            math.sin((1 - fraction) * angle) * q1 + math.sin(fraction * angle) * q2
        ) / math.sin(angle)
    quaternion /= np.linalg.norm(quaternion)
    xyz = np.array(first.xyz_m) + (np.array(second.xyz_m) - first.xyz_m) * fraction
    return Pose(tuple(map(float, xyz)), tuple(map(float, quaternion)))
