"""Component-only physical module exchange; never manifest/canonical authority.

Named poses are compiled workcell detents. All movement uses existing finite
actuators; connector changes require fresh support and measured alignment.
"""

from dataclasses import dataclass
import math
import mujoco
import numpy as np
from engram_swarm.cad.types import Pose
from engram_swarm.sim.module_layout import OLD, SPARE, MODULES, POSITIONS, axis
from engram_swarm.sim.profiles import PhysicsError
from .manipulation import ManipulationCommand, pose_distance
from engram_swarm.sim.mechanisms import connector_name


@dataclass(frozen=True)
class RepairCommand:
    execution_id: str
    recipient: str = "A1"
    replacement_module: str = SPARE


class ModuleService:
    def __init__(self, model, data, manipulation):
        self.model, self.data, self.arm = model, data, manipulation
        self.command = None
        self.phase = "IDLE"
        self.reason = None
        self.tick = 0
        self.started = None
        self.since = None
        self.current = None
        self.journal = []
        self.goals = {}
        self.motion_seen = False
        self.postcheck = {}

    def require(self, condition, reason):
        if not condition:
            raise PhysicsError("INVALID_MODULE_SERVICE", reason)

    def latch(self, module):
        return self.model.equality("module-coupler.A1." + module).id

    def supported(self, module, support):
        return self.arm._support_force(module, support) >= 9.81 * 0.5

    def aligned(self, module, *, stopped=True):
        a, b = self.data.site("A1.arm.connector"), self.data.site("module." + module + ".coupler")
        distance = float(np.linalg.norm(a.xpos - b.xpos))
        angle = math.acos(
            float(np.clip((np.trace(a.xmat.reshape(3, 3).T @ b.xmat.reshape(3, 3)) - 1) / 2, -1, 1))
        )
        return (
            distance <= 0.02
            and angle <= math.pi / 60
            and (not stopped or self.arm._part_speed(module) <= 0.02)
        )

    def transition(self, phase):
        self.phase, self.since = phase, None
        self.journal.append({"tick": self.tick, "phase": phase})

    def stable(self, condition, ticks=100):
        self.since = (self.tick if self.since is None else self.since) if condition else None
        return self.since is not None and self.tick - self.since >= ticks

    def reading(self):
        installed = [n for n in MODULES if self.data.eq_active[self.latch(n)]]
        return dict(
            phase=self.phase,
            reason=self.reason,
            tick=self.tick,
            installed_module=installed[0] if len(installed) == 1 else "",
            spare_module=SPARE
            if self.supported(SPARE, "module-spare-1")
            and not self.data.eq_active[self.latch(SPARE)]
            else "",
            replacement_module=SPARE,
            old_supported=self.supported(OLD, "module-depleted-1"),
            replacement_supported=self.supported(SPARE, "module-stand-A1"),
            replacement_aligned=self.aligned(SPARE),
            replacement_latched=bool(self.data.eq_active[self.latch(SPARE)]),
            service_grasp_active=bool(
                self.data.eq_active[self.model.equality(connector_name("S1", SPARE, 0)).id]
            ),
            module_count=len(MODULES),
            maximum_module_mass_kg=max(
                float(self.model.body_subtreemass[self.model.body("part." + n).id]) for n in MODULES
            ),
            postcheck=dict(self.postcheck),
            journal=list(self.journal),
        )

    def submit(self, command, tick):
        self.require(isinstance(command, RepairCommand), "COMMAND_TYPE")
        if self.command is not None:
            self.require(command == self.command, "EXECUTION_CONFLICT")
            return self.reading()
        self.require(
            isinstance(command.execution_id, str) and 1 <= len(command.execution_id) <= 80,
            "EXECUTION_ID",
        )
        self.require(
            (command.recipient, command.replacement_module) == ("A1", SPARE), "UNQUALIFIED_MODULE"
        )
        self.require(not self.arm.active and not self.arm.attachments, "TOOLS_BUSY")
        self.require(
            bool(self.data.eq_active[self.latch(OLD)])
            and not self.data.eq_active[self.latch(SPARE)],
            "ORIGINAL_LATCH",
        )
        self.require(
            self.aligned(OLD) and self.supported(OLD, "module-stand-A1"), "ORIGINAL_SUPPORT"
        )
        self.require(self.supported(SPARE, "module-spare-1"), "SPARE_SUPPORT")
        self.command, self.tick, self.started = command, tick, tick
        # Supported isolation precedes physical release; no module state is reset.
        self.data.ctrl[self.model.actuator(axis(OLD)).id] = 0
        self.data.eq_active[self.latch(OLD)] = 0
        self.transition("RETREAT_RECIPIENT")
        return self.reading()

    def fail_closed(self, reason):
        self.reason = reason
        self.goals = {}
        self.arm.fail_closed(self.tick, reason)
        for name in ("A1", "S1"):
            self.arm.targets[name] = self.data.qpos[self.arm.qadr[name]].copy()
            self.arm.velocities[name].fill(0)
        for module in MODULES:
            self.data.ctrl[self.model.actuator(axis(module)).id] = 0
        self.transition("UNKNOWN")

    def cancel(self, execution_id):
        self.require(
            self.command is not None and self.command.execution_id == execution_id,
            "EXECUTION_IDENTITY",
        )
        if self.phase not in {"COMPLETED", "UNKNOWN"}:
            self.fail_closed("CANCELLED_RECOVERY_REQUIRED")
        return self.reading()

    def manip(self, suffix, kind, module, destination=None):
        self.current = self.command.execution_id + ":" + suffix
        self.arm.submit(
            ManipulationCommand(self.current, "S1", kind, module, 0, destination, 15000), self.tick
        )

    def service_contact_guard(self):
        names = ("A1", "S1") if "S1" in self.goals else ("A1",)
        force = np.zeros(6)
        for name in names:
            geoms = self.arm.mechanism_geoms[name]
            tool = self.model.geom(self.arm.robots[name].tool_geom).id
            modules = MODULES if name == "A1" else (SPARE,)
            allowed = {self.model.geom("module." + n + ".casing").id for n in modules}
            for i, contact in enumerate(self.data.contact):
                a, b = map(int, contact.geom)
                if a not in geoms and b not in geoms:
                    continue
                if (a == tool and b in allowed) or (b == tool and a in allowed):
                    continue
                mujoco.mj_contactForce(self.model, self.data, i, force)
                self.require(
                    force[0] <= self.arm.bindings.contact_force_min_n, "SERVICE_UNEXPECTED_CONTACT"
                )

    def before_control(self, tick):
        self.tick = tick
        if self.phase in {"IDLE", "COMPLETED", "UNKNOWN"}:
            return
        self.require(tick - self.started <= 70000, "SERVICE_DEADLINE")
        for name in ("A1", "S1"):
            reason = self.arm.motion_fault(name)
            self.require(reason is None, reason)
        self.service_contact_guard()
        if self.phase in {"RETREAT_RECIPIENT", "RETURN_RECIPIENT", "RETURN_ABOVE", "CLEAR_SERVICE"}:
            self.require(tick - self.journal[-1]["tick"] <= 5000, "TOOL_DETENT_TIMEOUT")
        high = Pose((POSITIONS[OLD][0] + 0.55, POSITIONS[OLD][1], 1.4))
        home = Pose((POSITIONS[OLD][0], POSITIONS[OLD][1], 1.18))
        if self.phase == "RETREAT_RECIPIENT":
            self.require(self.supported(OLD, "module-stand-A1"), "ISOLATED_SUPPORT_LOST")
            self.goals = {"A1": high}
            if self.stable(pose_distance(self.arm.observe("A1").tool_pose, high)[0] < 0.008):
                self.manip("old-pick", "pickup", OLD)
                self.transition("PICK_OLD")
            return
        if self.phase in {"PICK_OLD", "STAGE_OLD", "PICK_SPARE", "INSTALL_SPARE"}:
            status = self.arm.status(self.current)
            self.require(
                status.phase not in {"FAILED", "UNKNOWN", "STOPPED"},
                "MANIPULATION_" + str(status.reason),
            )
            if self.phase == "PICK_OLD" and status.phase == "HELD":
                self.manip("old-stage", "place", OLD, "module-depleted-1")
                self.transition("STAGE_OLD")
            elif self.phase == "STAGE_OLD" and status.phase == "PLACED":
                self.require(self.supported(OLD, "module-depleted-1"), "OLD_MODULE_NOT_STAGED")
                self.manip("spare-pick", "pickup", SPARE)
                self.transition("PICK_SPARE")
            elif self.phase == "PICK_SPARE" and status.phase == "HELD":
                self.manip("spare-install", "place", SPARE, "module-install-A1")
                self.transition("INSTALL_SPARE")
            elif self.phase == "INSTALL_SPARE" and status.phase == "PLACED":
                self.transition("CLEAR_SERVICE")
            return
        self.require(self.supported(OLD, "module-depleted-1"), "OLD_SUPPORT_LOST")
        self.require(self.supported(SPARE, "module-stand-A1"), "REPLACEMENT_SUPPORT_LOST")
        clear = Pose((1.17, 1.55, 1.4))
        if self.phase == "CLEAR_SERVICE":
            self.goals = {"A1": high, "S1": clear}
            if self.stable(pose_distance(self.arm.observe("S1").tool_pose, clear)[0] < 0.008):
                self.transition("RETURN_ABOVE")
            return
        if self.phase == "RETURN_ABOVE":
            above = Pose((POSITIONS[OLD][0], POSITIONS[OLD][1], 1.4))
            self.goals = {"A1": above, "S1": clear}
            if self.stable(pose_distance(self.arm.observe("A1").tool_pose, above)[0] < 0.008):
                self.transition("RETURN_RECIPIENT")
            return
        if self.phase == "RETURN_RECIPIENT":
            self.goals = {"A1": home, "S1": clear}
            if self.stable(
                self.aligned(SPARE)
                and self.arm._tool_contact(self.arm.robots["A1"], SPARE) > 0.05
                and pose_distance(self.arm.observe("A1").tool_pose, home)[0] < 0.008
            ):
                self.data.eq_active[self.latch(SPARE)] = 1
                self.transition("SETTLE_COUPLER")
            return
        if self.phase == "SETTLE_COUPLER":
            self.require(
                self.data.eq_active[self.latch(SPARE)] and self.aligned(SPARE, stopped=False),
                "COUPLER_ALIGNMENT_LOST",
            )
            self.require(tick - self.journal[-1]["tick"] <= 2500, "COUPLER_DWELL_TIMEOUT")
            if self.stable(self.aligned(SPARE), 100):
                self.transition("POSTCHECK")
            return
        if self.phase == "POSTCHECK":
            self.require(
                self.data.eq_active[self.latch(SPARE)] and self.aligned(SPARE, stopped=False),
                "POSTCHECK_LATCH_LOST",
            )
            joint = self.model.joint(axis(SPARE)).id
            position = float(self.data.qpos[self.model.jnt_qposadr[joint]])
            actuator = self.model.actuator(axis(SPARE)).id
            self.data.ctrl[actuator] = 20
            self.motion_seen |= position >= 0.003
            finger = self.model.geom("module." + SPARE + ".finger").id
            load = self.model.geom("module-diagnostic-load").id
            force = np.zeros(6)
            total = 0.0
            for i, c in enumerate(self.data.contact):
                if set(c.geom) == {finger, load} and c.dist <= 0 and c.efc_address >= 0:
                    mujoco.mj_contactForce(self.model, self.data, i, force)
                    total += max(0.0, float(force[0]))
            self.postcheck = dict(
                tick=tick,
                position_m=position,
                effort_n=float(self.data.actuator_force[actuator]),
                load_n=total,
                motion_seen=self.motion_seen,
            )
            if self.stable(
                self.aligned(SPARE)
                and self.motion_seen
                and total >= 12
                and abs(float(self.data.qvel[self.model.jnt_dofadr[joint]])) <= 0.01,
                250,
            ):
                self.data.ctrl[actuator] = 0
                self.transition("COMPLETED")
            elif tick - self.journal[-1]["tick"] > 3000:
                self.fail_closed("POSTCHECK_LOAD_FAILED")
