"""Read-only native CAD assessment independent of manipulation controller state.

The trusted run owner supplies frozen worksite anchors. Drawing overview poses
are not runtime anchors. Native checks cannot establish operational inspection.
"""

from dataclasses import asdict, dataclass
import hashlib
import json
import math

import mujoco
import numpy as np

from engram_swarm.cad import Design
from engram_swarm.cad.types import Pose
from engram_swarm.sim.construction import DESIGN_SHA256, GOAL_SHA256, LATCH_PROFILE
from engram_swarm.sim.profiles import PhysicsError


@dataclass(frozen=True)
class RequirementResult:
    name: str
    kind: str
    status: str
    reason: str


@dataclass(frozen=True)
class NativeEvaluation:
    goal_sha256: str
    anchors_sha256: str
    simulation_time_s: float
    requirements: tuple[RequirementResult, ...]
    physical_checks_passed: bool
    audience: str = "PRIVATE_INDEPENDENT_EVALUATOR"
    operational_inspection: str = "NOT_EVALUATED"
    service_manifest_sha256: str = ""


def _rotation(pose):
    x, y, z, w = pose.quaternion_xyzw
    result = np.zeros(9)
    mujoco.mju_quat2Mat(result, np.array((w, x, y, z)))
    return result.reshape(3, 3)


def _residual(first_xyz, first_rotation, second_xyz, second_rotation):
    distance = float(np.linalg.norm(np.asarray(first_xyz) - second_xyz))
    angle = math.acos(float(np.clip((np.trace(first_rotation.T @ second_rotation) - 1) / 2, -1, 1)))
    return distance, angle


class NativeGoalEvaluator:
    def __init__(
        self, model, construction, anchors, *, accepted_goal_sha256, service_manifest_sha256=None
    ):
        from .service_inventory import installed_inventory

        self.service_inventory = installed_inventory(service_manifest_sha256)
        self.service_manifest_sha256 = service_manifest_sha256 or ""
        if accepted_goal_sha256 != GOAL_SHA256:
            raise PhysicsError("INVALID_EVALUATOR", "GOAL_MISMATCH")
        self.inspection = Design.load_default(accepted_goal_sha256=GOAL_SHA256).inspect("design")
        if self.inspection.reference.design_sha256 != DESIGN_SHA256:
            raise PhysicsError("INVALID_EVALUATOR", "DESIGN_MISMATCH")
        self.parts = {p.part_name: p for p in self.inspection.parts}
        if {p.part.part_name: p.part for p in construction.parts} != self.parts:
            raise PhysicsError("INVALID_EVALUATOR", "STOCK_DESIGN_MISMATCH")
        if set(anchors) != {a.assembly_name for a in self.inspection.assemblies}:
            raise PhysicsError("INVALID_EVALUATOR", "ANCHOR_INVENTORY")
        for pose in anchors.values():
            if (
                not isinstance(pose, Pose)
                or len(pose.xyz_m) != 3
                or len(pose.quaternion_xyzw) != 4
                or not all(math.isfinite(v) for v in (*pose.xyz_m, *pose.quaternion_xyzw))
                or abs(np.linalg.norm(pose.quaternion_xyzw) - 1) > 1e-9
            ):
                raise PhysicsError("INVALID_EVALUATOR", "ANCHOR_POSE")
        self.anchors = dict(anchors)
        self.anchors_sha256 = hashlib.sha256(
            json.dumps(
                {k: asdict(v) for k, v in sorted(anchors.items())},
                sort_keys=True,
                separators=(",", ":"),
                allow_nan=False,
            ).encode()
        ).hexdigest()
        self.model = model
        self.stock = {p.part.part_name: p for p in construction.parts}
        self.bodies = {model.body(i).name: i for i in range(1, model.nbody)}
        self.equalities = {model.equality(i).name: i for i in range(model.neq)}
        self._integrity_digest = None
        self._intact = {}
        self._last_time = None
        self._stable_since = {}

    def _present(self, part):
        return self._intact.get(part.part_name, False)

    def _mesh_matches(self, geom, vertices):
        if geom.type[0] != mujoco.mjtGeom.mjGEOM_MESH or geom.dataid[0] < 0:
            return False
        mesh = self.model.mesh(int(geom.dataid[0]))
        rotation = np.zeros(9)
        mujoco.mju_quat2Mat(rotation, geom.quat)
        actual = (
            self.model.mesh_vert[mesh.vertadr[0] : mesh.vertadr[0] + mesh.vertnum[0]]
            @ rotation.reshape(3, 3).T
            + geom.pos
        )
        # MuJoCo stores centered, principal-axis mesh vertices in float32.
        # Compare in the CAD body frame, retaining the 0.2 um cooking bound.
        expected = np.asarray(vertices)
        return actual.shape == expected.shape and np.allclose(actual, expected, rtol=0, atol=2e-7)

    def _part_intact(self, part):
        body = self.bodies.get("part." + part.part_name)
        if body is None:
            return False
        native = self.model.body(body)
        rotation = np.zeros(9)
        mujoco.mju_quat2Mat(rotation, native.iquat)
        rotation = rotation.reshape(3, 3)
        if (
            native.parentid[0] != 0
            or native.jntnum[0] != 1
            or self.model.jnt_type[native.jntadr[0]] != mujoco.mjtJoint.mjJNT_FREE
            or not math.isclose(float(native.mass[0]), part.mass_kg, rel_tol=0, abs_tol=1e-8)
            or not np.allclose(native.ipos, part.center_of_mass_m, rtol=0, atol=1e-9)
            or not np.allclose(
                rotation @ np.diag(native.inertia) @ rotation.T,
                part.inertia_kg_m2,
                rtol=0,
                atol=1e-8,
            )
        ):
            return False
        stock = self.stock[part.part_name]
        prefix = "part." + part.part_name
        names = {prefix + ".visual"} | {
            prefix + f".collision.{i}" for i in range(len(stock.collision_prisms))
        }
        actual_names = {
            self.model.geom(i).name
            for i in range(int(native.geomadr[0]), int(native.geomadr[0] + native.geomnum[0]))
        }
        if names != actual_names:
            return False
        visual = self.model.geom(prefix + ".visual")
        if (
            visual.bodyid[0] != body
            or visual.contype[0]
            or visual.conaffinity[0]
            or not self._mesh_matches(visual, stock.visual.vertices_m)
        ):
            return False
        for i, prism in enumerate(stock.collision_prisms):
            geom = self.model.geom(prefix + f".collision.{i}")
            if (
                geom.bodyid[0] != body
                or geom.contype[0] != 1
                or geom.conaffinity[0] != 1
                or not self._mesh_matches(geom, prism)
            ):
                return False
        for connector in part.connectors:
            try:
                site = self.model.site("part." + connector.connector_name)
            except KeyError:
                return False
            qx, qy, qz, qw = connector.pose.quaternion_xyzw
            if (
                site.bodyid[0] != body
                or not np.allclose(site.pos, connector.pose.xyz_m, rtol=0, atol=1e-9)
                or not np.allclose(site.quat, (qw, qx, qy, qz), rtol=0, atol=1e-9)
            ):
                return False
        return True

    def _check_integrity(self):
        # Native profiles are mutable (wear/service elsewhere in the same
        # model). Revalidate on model changes, never cache a name/mass verdict
        # across geometry, connector, inertia or collision-mask changes.
        digest = hashlib.sha256()
        for name in (
            "body_parentid",
            "body_jntadr",
            "body_jntnum",
            "body_geomadr",
            "body_geomnum",
            "body_mass",
            "body_ipos",
            "body_iquat",
            "body_inertia",
            "jnt_type",
            "geom_type",
            "geom_size",
            "geom_bodyid",
            "geom_dataid",
            "geom_contype",
            "geom_conaffinity",
            "geom_pos",
            "geom_quat",
            "mesh_vert",
            "mesh_vertadr",
            "mesh_vertnum",
            "site_bodyid",
            "site_pos",
            "site_quat",
        ):
            digest.update(getattr(self.model, name).tobytes())
        value = digest.digest()
        if value != self._integrity_digest:
            inventory = {n for n in self.bodies if n.startswith("part.")}
            from .service_inventory import body_signature

            exact_inventory = inventory == (
                {"part." + n for n in self.parts} | set(self.service_inventory)
            )
            exact_inventory = exact_inventory and all(
                body_signature(self.model, name) == expected
                for name, expected in self.service_inventory.items()
            )
            self._intact = {
                n: exact_inventory and self._part_intact(p) for n, p in self.parts.items()
            }
            self._integrity_digest = value

    def _posed(self, data, part):
        if not self._present(part):
            return False
        anchor = self.anchors[part.assembly_name]
        rotation = _rotation(anchor)
        target = np.asarray(anchor.xyz_m) + rotation @ part.assembly_pose.xyz_m
        body = self.bodies["part." + part.part_name]
        distance, angle = _residual(
            data.xpos[body],
            data.xmat[body].reshape(3, 3),
            target,
            rotation @ _rotation(part.assembly_pose),
        )
        return distance <= 0.02 and angle <= math.pi / 60

    def _mated(self, data, mate):
        eq = self.equalities.get("assembly." + mate.mate_name)
        if eq is None or not data.eq_active[eq]:
            return False
        if not self._present(self.parts[mate.support_part_name]) or not self._present(
            self.parts[mate.installed_part_name]
        ):
            return False
        first = self.model.site("part." + mate.support_connector_name).id
        second = self.model.site("part." + mate.installed_connector_name).id
        if (
            self.model.eq_type[eq] != mujoco.mjtEq.mjEQ_WELD
            or self.model.eq_objtype[eq] != mujoco.mjtObj.mjOBJ_SITE
            or self.model.eq_obj1id[eq] != first
            or self.model.eq_obj2id[eq] != second
            or not np.array_equal(self.model.eq_solref[eq], LATCH_PROFILE["solref"])
            or not np.array_equal(self.model.eq_solimp[eq], LATCH_PROFILE["solimp"])
            or self.model.eq_data[eq, 10] != LATCH_PROFILE["torquescale_m"]
        ):
            return False
        distance, angle = _residual(
            data.site_xpos[first],
            data.site_xmat[first].reshape(3, 3),
            data.site_xpos[second],
            data.site_xmat[second].reshape(3, 3),
        )
        return distance <= 0.02 and angle <= math.pi / 60

    def _stable_now(self, data, assembly, present, posed, mated):
        if not all(present[n] and posed[n] for n in assembly.part_names) or not all(
            mated[n] for n in assembly.mate_names
        ):
            return False
        bodies = {self.bodies["part." + n] for n in assembly.part_names}
        velocity = np.zeros(6)
        for body in bodies:
            mujoco.mj_objectVelocity(self.model, data, mujoco.mjtObj.mjOBJ_BODY, body, velocity, 0)
            if (
                not np.isfinite(velocity).all()
                or np.linalg.norm(velocity[:3]) > 0.02
                or np.linalg.norm(velocity[3:]) > 0.02
            ):
                return False
        allowed = {self.equalities["assembly." + n] for n in assembly.mate_names}
        for index in np.flatnonzero(data.eq_active):
            if index in allowed or self.model.eq_type[index] not in (
                mujoco.mjtEq.mjEQ_WELD,
                mujoco.mjtEq.mjEQ_CONNECT,
            ):
                continue
            first, second = int(self.model.eq_obj1id[index]), int(self.model.eq_obj2id[index])
            if self.model.eq_objtype[index] == mujoco.mjtObj.mjOBJ_SITE:
                first, second = (
                    int(self.model.site_bodyid[first]),
                    int(self.model.site_bodyid[second]),
                )
            if first in bodies or second in bodies:
                return False
        force = np.zeros(6)
        upward = 0.0
        for index in range(data.ncon):
            contact = data.contact[index]
            first, second = (int(self.model.geom_bodyid[g]) for g in contact.geom)
            if first in bodies and self.model.body_rootid[second] == 0:
                sign = -1
            elif second in bodies and self.model.body_rootid[first] == 0:
                sign = 1
            else:
                continue
            mujoco.mj_contactForce(self.model, data, index, force)
            upward += max(0.0, float((contact.frame.reshape(3, 3).T @ force[:3])[2]) * sign)
        return (
            math.isfinite(upward)
            and upward >= sum(self.parts[n].mass_kg for n in assembly.part_names) * 9.81 * 0.5
        )

    def sample(self, data):
        if (
            data.model is not self.model
            or not all(np.isfinite(v).all() for v in (data.qpos, data.qvel, data.xpos, data.xmat))
            or not math.isfinite(data.time)
        ):
            raise PhysicsError("INVALID_EVALUATOR", "NATIVE_STATE")
        self._check_integrity()
        present = {name: self._present(part) for name, part in self.parts.items()}
        posed = {name: self._posed(data, part) for name, part in self.parts.items()}
        mated = {m.mate_name: self._mated(data, m) for m in self.inspection.mates}
        now = float(data.time)
        if self._last_time is not None and now < self._last_time:
            raise PhysicsError("INVALID_EVALUATOR", "TIME_REGRESSION")
        if (
            self._last_time is not None
            and now > self._last_time
            and not math.isclose(
                now - self._last_time, self.model.opt.timestep, rel_tol=0, abs_tol=1e-9
            )
        ):
            self._stable_since.clear()
        stable = {}
        for assembly in self.inspection.assemblies:
            name = assembly.assembly_name
            if self._stable_now(data, assembly, present, posed, mated):
                self._stable_since.setdefault(name, now)
                stable[name] = now - self._stable_since[name] >= 2.0 - 1e-9
            else:
                self._stable_since.pop(name, None)
                stable[name] = False
        self._last_time = now
        values = {
            "part-present": present,
            "part-pose": posed,
            "mate": mated,
            "assembly-stable": stable,
        }
        results = []
        for requirement in self.inspection.requirements:
            if requirement.kind in values:
                passed = values[requirement.kind][requirement.cad_element_name]
                status, reason = ("PASS", "NATIVE_CHECK") if passed else ("FAIL", "NATIVE_CHECK")
            else:
                status, reason = "UNKNOWN", "OBSERVATION_REQUIRED"
            results.append(
                RequirementResult(requirement.requirement_name, requirement.kind, status, reason)
            )
        return NativeEvaluation(
            GOAL_SHA256,
            self.anchors_sha256,
            float(data.time),
            tuple(results),
            all(r.status == "PASS" for r in results if r.kind != "assembly-inspected"),
            service_manifest_sha256=self.service_manifest_sha256,
        )
