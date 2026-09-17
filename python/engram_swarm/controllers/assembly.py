"""Prototype CAD latch v1: measured gates replace thread-level bolt simulation.

Only accepted CAD connector pairs are composed beforehand. The trusted manipulation
controller requests a mate by name; there are no runtime pose or weld arguments.
These ideal native connector measurements are not independent effect verification.
"""

from dataclasses import dataclass, asdict
import hashlib
import math
from pathlib import Path
import mujoco
import numpy as np

from engram_swarm.sim.profiles import PhysicsError
from engram_swarm.sim.construction import LATCH_PROFILE
from .manipulation import native_pose, matrix, compose_pose, pose_distance


@dataclass(frozen=True)
class MateObservation:
    mate_name: str
    support_part_name: str
    installed_part_name: str
    position_error_m: float
    orientation_error_rad: float
    relative_speed_m_s: float
    relative_angular_speed_rad_s: float
    contact_force_n: float
    aligned: bool
    contact: bool
    support_observed: bool
    latch_active: bool
    latch_fault: bool
    physical_effect_verified: bool = False


class AssemblyController:
    POSITION_M = 0.02
    ANGLE_RAD = math.pi / 60
    SPEED_M_S = 0.02
    CONTACT_N = 0.05
    DWELL_S = 0.25
    VERSION = LATCH_PROFILE["schema_version"]

    def __init__(self, model, data, parts, mates):
        self.model, self.data = model, data
        self.parts = {getattr(p, "part", p).part_name: getattr(p, "part", p) for p in parts}
        self.mates = {m.mate_name: m for m in mates}
        self.stable_since = {}
        self.last_sample_time = {}
        self.activated = set()
        self.faulted = set()
        self.source_sha256 = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        for mate in mates:
            eq = model.equality(f"assembly.{mate.mate_name}")
            if (
                eq.type[0] != mujoco.mjtEq.mjEQ_WELD
                or model.eq_objtype[eq.id] != mujoco.mjtObj.mjOBJ_SITE
                or eq.obj1id[0] != model.site(f"part.{mate.support_connector_name}").id
                or eq.obj2id[0] != model.site(f"part.{mate.installed_connector_name}").id
                or bool(eq.active0[0])
                or not np.array_equal(eq.solref, LATCH_PROFILE["solref"])
                or not np.array_equal(eq.solimp, LATCH_PROFILE["solimp"])
                or eq.data[10] != LATCH_PROFILE["torquescale_m"]
            ):
                raise PhysicsError("INVALID_ASSEMBLY", "LATCH_BINDING")

    def _mate(self, name):
        if not isinstance(name, str) or not 1 <= len(name) <= 128 or name not in self.mates:
            raise PhysicsError("INVALID_ASSEMBLY", "UNKNOWN_MATE")
        return self.mates[name]

    def target(self, name, part_name):
        mate = self._mate(name)
        if part_name != mate.installed_part_name:
            raise PhysicsError("INVALID_ASSEMBLY", "MATE_PART_MISMATCH")
        support = self._site_pose(mate.support_connector_name)
        local = next(
            c.pose
            for c in self.parts[part_name].connectors
            if c.connector_name == mate.installed_connector_name
        )
        rotation = matrix(local).T
        quaternion = np.zeros(4)
        mujoco.mju_mat2Quat(quaternion, rotation.reshape(9))
        inverse = native_pose(-rotation @ local.xyz_m, quaternion)
        return compose_pose(support, inverse)

    def _site_pose(self, name):
        site = self.data.site(f"part.{name}")
        quaternion = np.zeros(4)
        mujoco.mju_mat2Quat(quaternion, site.xmat)
        return native_pose(site.xpos, quaternion)

    def _contact_force(self, first, second):
        total = 0.0
        force = np.zeros(6)
        bodies = self.model.geom_bodyid[self.data.contact.geom]
        indices = np.flatnonzero((bodies == first).any(axis=1) & (bodies == second).any(axis=1))
        for index in indices:
            mujoco.mj_contactForce(self.model, self.data, int(index), force)
            total += max(0.0, float(force[0]))
        return total

    def supported(self, name, visited=()):
        if name in visited:
            return False
        body = self.model.body(f"part.{name}").id
        force = np.zeros(6)
        upward = 0.0
        contacts = self.model.geom_bodyid[self.data.contact.geom]
        for index in np.flatnonzero((contacts == body).any(axis=1)):
            contact = self.data.contact[int(index)]
            bodies = contacts[index]
            own_first = bodies[0] == body
            other = bodies[1 if own_first else 0]
            if self.model.body_rootid[other] == 0:
                mujoco.mj_contactForce(self.model, self.data, int(index), force)
                vector = contact.frame.reshape(3, 3).T @ force[:3] * (-1 if own_first else 1)
                upward += max(0.0, float(vector[2]))
        if upward >= self.parts[name].mass_kg * 9.81 * 0.5:
            return True
        return any(
            m.installed_part_name == name
            and m.mate_name in self.activated
            and m.mate_name not in self.faulted
            and self._aligned(m)
            and self.data.eq_active[self.model.equality(f"assembly.{m.mate_name}").id]
            and self.supported(m.support_part_name, (*visited, name))
            for m in self.mates.values()
        )

    def _aligned(self, mate):
        distance, angle = pose_distance(
            self._site_pose(mate.support_connector_name),
            self._site_pose(mate.installed_connector_name),
        )
        return distance <= self.POSITION_M and angle <= self.ANGLE_RAD

    def observe(self, name):
        mate = self._mate(name)
        distance, angle = pose_distance(
            self._site_pose(mate.support_connector_name),
            self._site_pose(mate.installed_connector_name),
        )
        velocities = []
        for connector in (mate.support_connector_name, mate.installed_connector_name):
            velocity = np.zeros(6)
            mujoco.mj_objectVelocity(
                self.model,
                self.data,
                mujoco.mjtObj.mjOBJ_SITE,
                self.model.site(f"part.{connector}").id,
                velocity,
                0,
            )
            velocities.append(velocity)
        relative = velocities[0] - velocities[1]
        speed = float(np.linalg.norm(relative[3:]))
        angular_speed = float(np.linalg.norm(relative[:3]))
        force = self._contact_force(
            self.model.body(f"part.{mate.support_part_name}").id,
            self.model.body(f"part.{mate.installed_part_name}").id,
        )
        active = bool(self.data.eq_active[self.model.equality(f"assembly.{name}").id])
        if active and name not in self.activated:
            self.faulted.add(name)
        if name in self.activated and (
            not active or distance > self.POSITION_M or angle > self.ANGLE_RAD
        ):
            self.faulted.add(name)
        return MateObservation(
            name,
            mate.support_part_name,
            mate.installed_part_name,
            distance,
            angle,
            speed,
            angular_speed,
            force,
            distance <= self.POSITION_M and angle <= self.ANGLE_RAD,
            force >= self.CONTACT_N,
            self.supported(mate.support_part_name),
            active,
            name in self.faulted,
        )

    def update(self, name, part_name, workers):
        self.target(name, part_name)
        part = self.parts[part_name]
        if (part.minimum_manipulators == 2 and workers not in (("A1", "L1"), ("L1", "A1"))) or (
            part.minimum_manipulators == 1 and workers not in (("A1",), ("L1",), ("S1",))
        ):
            raise PhysicsError("INVALID_ASSEMBLY", "MATE_WORKERS")
        if part.mass_kg > sum(5 if w == "S1" else 10 for w in workers):
            raise PhysicsError("INVALID_ASSEMBLY", "MATE_PAYLOAD")
        now = float(self.data.time)
        previous = self.last_sample_time.get(name)
        if previous is None or not 0 <= now - previous <= self.model.opt.timestep * 1.01:
            self.stable_since.pop(name, None)
        self.last_sample_time[name] = now
        observed = self.observe(name)
        eligible = (
            not observed.latch_fault
            and observed.aligned
            and observed.contact
            and observed.support_observed
            and observed.relative_speed_m_s <= self.SPEED_M_S
            and observed.relative_angular_speed_rad_s <= self.SPEED_M_S
        )
        if not eligible:
            self.stable_since.pop(name, None)
            return False
        self.stable_since.setdefault(name, float(self.data.time))
        if not observed.latch_active and self.data.time - self.stable_since[name] >= self.DWELL_S:
            self.data.eq_active[self.model.equality(f"assembly.{name}").id] = 1
            self.activated.add(name)
            return True
        return False

    def checkpoint_state(self):
        observations = [asdict(self.observe(name)) for name in sorted(self.mates)]
        profile = {
            **LATCH_PROFILE,
            "position_m": self.POSITION_M,
            "orientation_rad": self.ANGLE_RAD,
            "relative_speed_m_s": self.SPEED_M_S,
            "relative_angular_speed_rad_s": self.SPEED_M_S,
            "contact_force_n": self.CONTACT_N,
            "dwell_s": self.DWELL_S,
            "stable_release_s": 2.0,
            "mechanical_abstraction": "Predeclared compliant CAD site-pair welds replace thread-level bolting; no arbitrary runtime weld or pose arguments",
        }
        return {
            "profile": profile,
            "source_sha256": self.source_sha256,
            "stable_since": dict(self.stable_since),
            "last_sample_time": dict(self.last_sample_time),
            "activated": sorted(self.activated),
            "faulted": sorted(self.faulted),
            "observations": observations,
        }
