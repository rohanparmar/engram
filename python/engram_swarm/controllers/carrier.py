"""Explicit friction-supported cargo on finite forks, never grasp/canonical custody.

Only named original parts and measured native fork contacts enter this component.
It writes no poses, velocities, contacts, constraints, or model parameters.
"""

from dataclasses import asdict, dataclass
import hashlib
from pathlib import Path

import mujoco
import numpy as np

from engram_swarm.cad.types import Pose
from engram_swarm.sim.profiles import PhysicsError


@dataclass(frozen=True)
class CarrierSupportTarget:
    name: str
    carrier_name: str
    part_name: str
    pose: Pose  # Relative to the base at zero lift; measured lift travel is added.


class CarrierSupports:
    def __init__(self, manipulation, targets, profile):
        from .manipulation import valid_pose

        self.m = manipulation
        self.profile = profile
        self._require(
            isinstance(targets, tuple)
            and all(isinstance(t, CarrierSupportTarget) for t in targets),
            "TARGET_TYPE",
        )
        self.targets = {t.name: t for t in targets}
        self._require(not targets or profile is not None, "WORLD_PROFILE_REQUIRED")
        self.claimed = set()
        self.forks = {}
        self.source_sha256 = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        self._require(len(self.targets) == len(targets) <= 8, "TARGET_LIMIT")
        self._require(
            not self.targets.keys() & (self.m.destinations.keys() | self.m.assembly.mates.keys()),
            "TARGET_CONFLICT",
        )
        self._require(
            len({t.carrier_name for t in targets}) == len(targets), "ONE_PART_PER_CARRIER"
        )
        self._require(len({t.part_name for t in targets}) == len(targets), "ONE_CARRIER_PER_PART")
        for t in targets:
            r, p = self.m.robots.get(t.carrier_name), self.m.parts.get(t.part_name)
            self._require(
                isinstance(t, CarrierSupportTarget)
                and isinstance(t.name, str)
                and 1 <= len(t.name) <= 128
                and r is not None
                and r.kind == "fork_lift"
                and not r.parked
                and p is not None
                and p.minimum_manipulators == 1
                and p.mass_kg <= r.payload_kg
                and valid_pose(t.pose),
                "TARGET_BINDING",
            )
            ids = tuple(self.m.model.geom(f"{r.name}.fork.{side}").id for side in (-1, 1))
            self._require(
                all(self.m.model.geom_type[g] == mujoco.mjtGeom.mjGEOM_BOX for g in ids),
                "FINITE_FORKS_REQUIRED",
            )
            self.forks[r.name] = ids
            # The target bottom and COM must lie over the finite, unchanged
            # native fork tops, rather than accepting arbitrary moving support.
            from .manipulation import matrix

            pose = self.target(t.name).pose
            rotation = self.m.data.body(r.name + ".lift").xmat.reshape(3, 3)
            origin = self.m.data.body(r.name + ".lift").xpos
            local_bottom = rotation.T @ (np.asarray(pose.xyz_m) - origin)
            centers = self.m.model.geom_pos[list(ids)]
            half = self.m.model.geom_size[list(ids)]
            low, high = (centers - half).min(axis=0), (centers + half).max(axis=0)
            com = rotation.T @ (np.asarray(pose.xyz_m) + matrix(pose) @ p.center_of_mass_m - origin)
            self._require(
                abs(local_bottom[2] - high[2]) < 0.002
                and all(low[i] + 0.02 < com[i] < high[i] - 0.02 for i in (0, 1))
                and matrix(pose)[2, 2] > 0.999,
                "FINITE_SUPPORT_TARGET",
            )

    @staticmethod
    def _require(condition, reason):
        if not condition:
            raise PhysicsError("INVALID_CARRIER_SUPPORT", reason)

    def for_part(self, part):
        return next((t for t in self.targets.values() if t.part_name == part), None)

    def for_carrier(self, name):
        return next((t for t in self.targets.values() if t.carrier_name == name), None)

    def for_support(self, part, geometry):
        target = self.for_part(part)
        if target and geometry == self.m.model.geom(self.forks[target.carrier_name][0]).name:
            return target
        return None

    def target(self, name):
        from .manipulation import SupportTarget, compose_pose, native_pose

        t = self.targets[name]
        body = self.m.data.body(f"{t.carrier_name}.base")
        height = float(self.m.data.qpos[self.m.qadr[t.carrier_name]][0])
        local = Pose(
            (t.pose.xyz_m[0], t.pose.xyz_m[1], t.pose.xyz_m[2] + height), t.pose.quaternion_xyzw
        )
        pose = compose_pose(native_pose(body.xpos, body.xquat), local)
        return SupportTarget(
            t.name, t.part_name, pose, self.m.model.geom(self.forks[t.carrier_name][0]).name
        )

    def grouped_support(self, body, geom):
        for t in self.targets.values():
            if (
                body == self.m.model.body("part." + t.part_name).id
                and geom in self.forks[t.carrier_name]
            ):
                return self.forks[t.carrier_name][0]
        return None

    def observation(self, name):
        from .manipulation import native_pose, pose_distance

        t = self.for_carrier(name)
        self._require(t is not None, "CARRIER_BINDING_REQUIRED")
        body = self.m.data.body("part." + t.part_name)
        part_pose, support_pose = native_pose(body.xpos, body.xquat), self.target(t.name).pose
        distance, angle = pose_distance(part_pose, support_pose)
        force = self.m._support_force(t.part_name, self.m.model.geom(self.forks[name][0]).name)
        load = self.m._lift_load(self.m.robots[name])
        velocities = []
        for body_name in ("part." + t.part_name, name + ".lift"):
            velocity = np.zeros(6)
            mujoco.mj_objectVelocity(
                self.m.model,
                self.m.data,
                mujoco.mjtObj.mjOBJ_BODY,
                self.m.model.body(body_name).id,
                velocity,
                0,
            )
            velocities.append(velocity)
        # Compare point velocities at the cargo COM, including carrier rotation.
        lift = self.m.data.body(name + ".lift")
        relative = (
            velocities[0][3:]
            - velocities[1][3:]
            - np.cross(velocities[1][:3], body.xipos - lift.xipos)
        )
        per_fork = {g: 0.0 for g in self.forks[name]}
        for geom, _, world_force in self.m._body_contacts(body.id):
            if geom in per_fork:
                per_fork[geom] += max(0.0, float(world_force[2]))
        supported = force >= self.m.parts[t.part_name].mass_kg * 9.81 * 0.5 and all(
            value >= self.m.parts[t.part_name].mass_kg * 9.81 * 0.1 for value in per_fork.values()
        )
        base_velocity = np.zeros(6)
        mujoco.mj_objectVelocity(
            self.m.model,
            self.m.data,
            mujoco.mjtObj.mjOBJ_BODY,
            self.m.model.body(name + ".base").id,
            base_velocity,
            0,
        )
        return dict(
            part_name=t.part_name,
            support_target_name=t.name,
            part_pose=part_pose,
            support_pose=support_pose,
            fork_contact_force_n=tuple(per_fork.values()),
            supported=supported,
            support_force_n=force,
            lift_load_n=load,
            position_error_m=distance,
            angle_error_rad=angle,
            relative_speed_m_s=float(np.linalg.norm(relative)),
            relative_angular_speed_rad_s=float(
                np.linalg.norm(velocities[0][:3] - velocities[1][:3])
            ),
            carrier_speed_m_s=float(np.linalg.norm(base_velocity[3:])),
            carrier_yaw_rate_rad_s=abs(float(base_velocity[2])),
            occupied=name in self.claimed,
            physical_effect_verified=False,
        )

    def fault(self, name):
        r = self.observation(name)
        motion_fault = self.m.motion_fault(name)
        if motion_fault:
            return motion_fault
        if r["lift_load_n"] > self.m.robots[name].payload_kg * 9.81:
            return "CARRIER_OVERLOAD"
        if not r["supported"]:
            return "CARRIER_SUPPORT_LOST"
        if (
            r["position_error_m"] > 0.02
            or r["angle_error_rad"] > 0.04
            or r["relative_speed_m_s"] > self.m.bindings.relative_speed_m_s
        ):
            return "CARRIER_CARGO_SLIP"
        return None

    def handoff_carrier(self, command):
        t = self.for_part(getattr(command, "part_name", None))
        if t and (
            getattr(command, "destination_name", None) == t.name or t.carrier_name in self.claimed
        ):
            return t.carrier_name
        return None

    def stationary(self, name):
        """Use the world's separate measured navigation-stop units and limits."""
        body = self.m.model.body(name + ".base").id
        velocity = np.zeros(6)
        mujoco.mj_objectVelocity(
            self.m.model, self.m.data, mujoco.mjtObj.mjOBJ_BODY, body, velocity, 0
        )
        return (
            np.isfinite(velocity).all()
            and np.linalg.norm(velocity[3:]) <= self.profile.stopped_speed_m_s
            and abs(velocity[2]) <= self.profile.stopped_yaw_rate_rad_s
        )

    def handoff_fault(self, execution):
        from .manipulation import pose_distance

        name = self.handoff_carrier(execution.command)
        if name is None or execution.phase in {"HELD", "PLACED", "STOPPED", "FAILED", "UNKNOWN"}:
            return None
        target = self.for_carrier(name)
        distance, angle = pose_distance(
            self.target(target.name).pose, execution.original_support.pose
        )
        if (
            not self.stationary(name)
            or distance > 0.02
            or angle > 0.04
            or self.m.motion_fault(name)
        ):
            return "CARRIER_HANDOFF_MOVED"
        return None

    def exclusion(self, name):
        if name in self.claimed or (
            self.for_carrier(name) and self.m._lift_load(self.m.robots[name]) > 1
        ):
            raise PhysicsError("ROBOT_BUSY", "CARRIER_CARGO_OR_HANDOFF_ACTIVE")

    def update(self):
        # Clear the physical occupancy only after an actual arm has lifted the
        # exact part; an UNKNOWN/drop does not silently free the carrier.
        for name in tuple(self.claimed):
            t = self.for_carrier(name)
            if (
                any(
                    e.phase == "HELD" and e.command.part_name == t.part_name
                    for e in self.m.attachments.values()
                )
                and not self.observation(name)["supported"]
            ):
                # A place in progress still owns the fork destination.
                if not any(
                    getattr(self.m.executions[k].command, "destination_name", None) == t.name
                    for k in self.m.active.values()
                ):
                    self.claimed.remove(name)

    def checkpoint_state(self):
        return dict(
            version="engram.swarm-demo/carrier-support.v1",
            source_sha256=self.source_sha256,
            targets={name: asdict(t) for name, t in sorted(self.targets.items())},
            claimed=sorted(self.claimed),
        )
