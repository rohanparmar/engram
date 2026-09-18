"""Bounded physical exchange in the declared commissioned service fixture.

Native only: no authority grant, mission completion, durable restart or arbitrary
poses. Existing S1 manipulation owns every pack trajectory and grasp constraint.
"""

from dataclasses import asdict, dataclass
import math
import copy
import hashlib
from pathlib import Path
import mujoco
import numpy as np
from engram_swarm.sim.profiles import PhysicsError
from engram_swarm.sim.energy import EnergySystem
from engram_swarm.sim.batteries import commissioned_energy_profile
from .manipulation import ManipulationController, ManipulationCommand, LiftCommand


@dataclass(frozen=True)
class ExchangeCommand:
    execution_id: str
    recipient: str
    replacement_pack: str
    depleted_cradle: str


@dataclass(frozen=True)
class ExchangeStatus:
    execution_id: str | None
    phase: str
    tick: int
    reason: str | None


class BatteryService:
    bay_support_geometry = "bay-C1"

    def __init__(
        self, model, data, bindings, layout, *, energy_profile=None, manipulation=None, energy=None
    ):
        self.model, self.data, self.layout = model, data, layout
        self.manipulation = (
            manipulation
            if manipulation is not None
            else ManipulationController(model, data, bindings, destinations=layout.destinations)
        )
        self.initial_body_count = model.nbody
        model_bytes = np.empty(mujoco.mj_sizeModel(model), dtype=np.uint8)
        mujoco.mj_saveModel(model, buffer=model_bytes)
        self.model_sha256 = hashlib.sha256(model_bytes.tobytes()).hexdigest()
        self.source_sha256 = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        self.bindings_sha256 = bindings.profile_sha256
        self.energy = (
            energy
            if energy is not None
            else EnergySystem(
                model,
                energy_profile or commissioned_energy_profile(model, layout),
                run_id="battery-service-fixture",
                epoch=1,
            )
        )
        self.tick = 0
        self.command = None
        self.phase = "IDLE"
        self.reason = None
        self.accepted_tick = None
        self.journal = []
        self.old_pack_at_isolation = None
        self.replacement_before = None
        self.postcheck_measurements = {}

    def status(self):
        return ExchangeStatus(
            None if self.command is None else self.command.execution_id,
            self.phase,
            self.tick,
            self.reason,
        )

    def _transition(self, phase):
        self.phase = phase
        self.journal.append(
            {
                "sequence": len(self.journal) + 1,
                "tick": self.tick,
                "phase": phase,
                "pack_custody": {p.pack_id: p.custody for p in self.energy.snapshot().packs},
                "active_bay_latches": [
                    self.model.equality(i).name
                    for i in range(self.model.neq)
                    if self.data.eq_active[i]
                    and self.model.equality(i).name.startswith("bay-latch.")
                ],
            }
        )

    def _require(self, condition, reason):
        if not condition:
            raise PhysicsError("INVALID_BATTERY_SERVICE", reason)

    def _latch_id(self, pack):
        return self.model.equality("bay-latch.C1." + pack).id

    def connector_observation(self, pack):
        self._require(self.phase != "UNKNOWN", "RECOVERY_REQUIRED")
        self._require(pack in self.layout.packs, "UNKNOWN_PACK")
        bay = self.data.site("bay-connector.C1")
        site = self.data.site("pack-connector." + pack)
        distance = float(np.linalg.norm(bay.xpos - site.xpos))
        relative = bay.xmat.reshape(3, 3).T @ site.xmat.reshape(3, 3)
        angle = math.acos(float(np.clip((np.trace(relative) - 1) / 2, -1, 1)))
        velocity = np.zeros(6)
        mujoco.mj_objectVelocity(
            self.model,
            self.data,
            mujoco.mjtObj.mjOBJ_BODY,
            self.model.body("part." + pack).id,
            velocity,
            0,
        )
        force = self.manipulation._support_force(pack, self.bay_support_geometry)
        finite = all(math.isfinite(v) for v in (distance, angle, force, *velocity))
        return {
            "pack_id": pack,
            "tick": self.tick,
            "position_error_m": distance,
            "orientation_error_rad": angle,
            "speed_m_s": float(np.linalg.norm(velocity[3:])),
            "angular_speed_rad_s": float(np.linalg.norm(velocity[:3])),
            "contact_force_n": force,
            "aligned_contact": finite
            and distance <= 0.02
            and angle <= math.pi / 60
            and np.linalg.norm(velocity[3:]) <= 0.02
            and np.linalg.norm(velocity[:3]) <= 0.02
            and force > 0.05,
            "supported": finite and force > 4 * 9.81 * 0.5,
            "latch_active": bool(self.data.eq_active[self._latch_id(pack)]),
        }

    def recipient_supported(self):
        return (
            int(self.model.body_jntnum[self.model.body("C1.base").id]) == 0
            and int(self.model.body_parentid[self.model.body("C1.base").id]) == 0
        )

    def submit(self, command, tick=None):
        self._require(isinstance(command, ExchangeCommand), "COMMAND_TYPE")
        self._require(tick is None or tick == self.tick, "CLOCK")
        if self.command is not None:
            self._require(command == self.command, "EXECUTION_CONFLICT")
            return self.status()
        self._require(
            isinstance(command.execution_id, str) and 1 <= len(command.execution_id) <= 100,
            "EXECUTION_ID",
        )
        self._require(
            (command.recipient, command.replacement_pack, command.depleted_cradle)
            == ("C1", "pack-spare-1", "depleted-1"),
            "UNQUALIFIED_SERVICE_TUPLE",
        )
        self._require(
            self.recipient_supported(),
            "COMMISSIONING_STAND_REQUIRED",
        )
        self._require(self.connector_observation("pack-C1")["aligned_contact"], "OLD_PACK_CONTACT")
        self._require(self.data.eq_active[self._latch_id("pack-C1")], "OLD_PACK_LATCH")
        self._require("S1" not in self.manipulation.attachments, "SERVICE_TOOL_BUSY")
        self._require(
            self.energy.service_pack_compatible("C1", "pack-spare-1"), "INCOMPATIBLE_PACK"
        )
        packs = {p.pack_id: p for p in self.energy.snapshot().packs}
        self._require(
            packs["pack-spare-1"].custody == "cradle-pack-spare-1"
            and packs["pack-spare-1"].energy_wh > 50,
            "CHARGED_SPARE_REQUIRED",
        )
        self._require(
            not any(p.custody == command.depleted_cradle for p in packs.values()),
            "DEPLETED_CRADLE_OCCUPIED",
        )
        self.command = command
        self.accepted_tick = self.tick
        self.old_pack_at_isolation = asdict(packs["pack-C1"])
        if self.replacement_before is None:
            self.replacement_before = asdict(packs["pack-spare-1"])
        self.energy.isolate_for_service("C1", command.execution_id, 500)
        self._transition("ISOLATED")
        self.data.eq_active[self._latch_id("pack-C1")] = 0
        self._transition("UNLATCH_OLD")
        return self.status()

    def cancel(self, execution_id):
        self._require(
            self.command is not None and self.command.execution_id == execution_id,
            "EXECUTION_IDENTITY",
        )
        if self.phase in {"COMPLETED", "UNKNOWN"}:
            return self.status()
        self.energy.isolate_for_service("C1", self.command.execution_id, 500)
        if self.phase == "UNLATCH_OLD":
            self.reason = "CANCELLED_RECOVERY_REQUIRED"
            self.data.ctrl[:] = 0
            self._transition("UNKNOWN")
        else:
            self.manipulation.cancel(self.current, self.tick)
            self._transition("CANCELLING")
        return self.status()

    def _manip(self, suffix, kind, pack, destination=None):
        key = self.command.execution_id + ":" + suffix
        self.manipulation.submit(
            ManipulationCommand(key, "S1", kind, pack, 0, destination, 15000), self.tick
        )
        self.current = key

    def _transfer(self, pack, old, new):
        self.energy.transfer_service_pack(self.command.execution_id, "C1", pack, old, new)

    def _advance_service(self):
        self._observe_powered_postcheck()
        if self.phase in {"IDLE", "COMPLETED", "UNKNOWN"}:
            return
        self._require(self.tick - self.accepted_tick <= 70000, "SERVICE_DEADLINE")
        if self.phase == "UNLATCH_OLD":
            if (
                self.manipulation._support_force("pack-C1", self.bay_support_geometry)
                > 4 * 9.81 * 0.5
            ):
                self._manip("old-pick", "pickup", "pack-C1")
                self._transition("PICK_OLD")
            return
        if self.phase in {"CONNECTED_POSTCHECK", "POSTCHECK_RETURN"}:
            self._require(
                self.connector_observation("pack-spare-1")["aligned_contact"]
                and self.data.eq_active[self._latch_id("pack-spare-1")],
                "POSTCHECK_LATCH_LOST",
            )
        status = self.manipulation.status(self.current)
        if self.phase == "CANCELLING":
            if status.phase in {"STOPPED", "PLACED", "COMPLETED", "FAILED", "UNKNOWN"}:
                raise PhysicsError("BATTERY_SERVICE_UNCERTAIN", "CANCELLED_RECOVERY_REQUIRED")
            return
        if status.phase in {"UNKNOWN", "FAILED", "STOPPED"}:
            raise PhysicsError("BATTERY_SERVICE_UNCERTAIN", status.reason or status.phase)
        if self.phase == "PICK_OLD" and status.phase == "LIFT":
            self._transfer("pack-C1", "C1", "S1-tool")
            self._transition("OLD_ATTACHED")
        elif self.phase == "OLD_ATTACHED" and status.phase == "HELD":
            self._transition("OLD_HELD")
            self._manip("old-place", "place", "pack-C1", "depleted-1")
            self._transition("PLACE_OLD")
        elif self.phase == "PLACE_OLD" and status.phase == "RELEASE_VERIFY":
            self._transfer("pack-C1", "S1-tool", "pending-depleted-1")
            self._transition("VERIFY_OLD_STAGING")
        elif self.phase == "VERIFY_OLD_STAGING" and status.phase == "PLACED":
            self._transfer("pack-C1", "pending-depleted-1", "depleted-1")
            self._transition("OLD_STAGED")
            self._manip("new-pick", "pickup", "pack-spare-1")
            self._transition("PICK_NEW")
        elif self.phase == "PICK_NEW" and status.phase == "LIFT":
            self._transfer("pack-spare-1", "cradle-pack-spare-1", "S1-tool")
            self._transition("NEW_ATTACHED")
        elif self.phase == "NEW_ATTACHED" and status.phase == "HELD":
            self._transition("NEW_HELD")
            self._manip("new-place", "place", "pack-spare-1", "C1-replacement")
            self._transition("PLACE_NEW")
        elif self.phase == "PLACE_NEW" and status.phase == "RELEASE_VERIFY":
            self._transfer("pack-spare-1", "S1-tool", "pending-bay-C1")
            self._transition("VERIFY_NEW_PLACEMENT")
        elif self.phase == "VERIFY_NEW_PLACEMENT" and status.phase == "PLACED":
            reading = self.connector_observation("pack-spare-1")
            self._require(reading["aligned_contact"] and reading["supported"], "NEW_PACK_CONNECTOR")
            self.data.eq_active[self._latch_id("pack-spare-1")] = 1
            self._replacement_latched()
        elif self.phase == "CONNECTED_POSTCHECK" and status.phase == "COMPLETED":
            self._require(
                self.connector_observation("pack-spare-1")["aligned_contact"]
                and self.data.eq_active[self._latch_id("pack-spare-1")],
                "POSTCHECK_LATCH_LOST",
            )
            self.current = self.command.execution_id + ":lift-return"
            self.manipulation.submit(LiftCommand(self.current, "C1", 0, 4000), self.tick)
            self._transition("POSTCHECK_RETURN")
        elif self.phase == "POSTCHECK_RETURN" and status.phase == "COMPLETED":
            self._require(
                self.connector_observation("pack-spare-1")["aligned_contact"]
                and self.data.eq_active[self._latch_id("pack-spare-1")],
                "POSTCHECK_LATCH_LOST",
            )
            self._transition("COMPLETED")

    def _observe_powered_postcheck(self):
        # Evidence only: actual joint coordinates, not adapter phase as success.
        if self.phase not in {"CONNECTED_POSTCHECK", "POSTCHECK_RETURN"}:
            return
        joint = self.model.joint("C1.lift.z")
        position = float(self.data.qpos[int(joint.qposadr[0])])
        speed = abs(float(self.data.qvel[int(joint.dofadr[0])]))
        self._require(math.isfinite(position) and math.isfinite(speed), "POSTCHECK_NONFINITE")
        measured = self.postcheck_measurements
        if self.phase == "CONNECTED_POSTCHECK":
            if (
                abs(position - 0.05) <= 0.005
                and speed <= 0.02
                and self.tick > measured.get("start_tick", self.tick)
                and "peak_tick" not in measured
            ):
                measured.update(peak_position_m=position, peak_tick=self.tick)
        elif (
            abs(position) <= 0.005
            and speed <= 0.02
            and self.tick > measured.get("peak_tick", self.tick)
            and "return_tick" not in measured
        ):
            measured.update(return_position_m=position, return_tick=self.tick)

    def _replacement_latched(self):
        self._connect_replacement()

    def _connect_replacement(self):
        self._transfer("pack-spare-1", "pending-bay-C1", "C1")
        self.energy.connect_service_pack("C1", self.command.execution_id, "pack-spare-1")
        self.postcheck_measurements = {"start_tick": self.tick}
        self._transition("CONNECTED_POSTCHECK")
        self.current = self.command.execution_id + ":lift-test"
        self.manipulation.submit(LiftCommand(self.current, "C1", 0.05, 4000), self.tick)

    def step(self):
        self._require(self.phase != "UNKNOWN", "RECOVERY_REQUIRED")
        try:
            self._advance_service()
            self.manipulation.update(self.tick)
            self._advance_service()
            mujoco.mj_step(self.model, self.data)
            self.tick += 1
            self.energy.advance(self.data, end_tick=self.tick)
            mujoco.mj_forward(self.model, self.data)
        except Exception as error:
            self.reason = str(error)
            self.data.ctrl[:] = 0
            if self.command is not None:
                self.energy.isolate_for_service("C1", self.command.execution_id, 500)
            self._transition("UNKNOWN")
        return self.status()

    def checkpoint_state(self):
        specification = int(mujoco.mjtState.mjSTATE_INTEGRATION)
        state = np.empty(mujoco.mj_stateSize(self.model, specification), dtype=np.float64)
        mujoco.mj_getState(self.model, self.data, state, specification)
        return {
            "source_sha256": self.source_sha256,
            "model_mjb_sha256": self.model_sha256,
            "mechanism_profile_sha256": self.bindings_sha256,
            "energy_profile_sha256": self.energy.snapshot().profile_sha256,
            "native_state_specification": specification,
            "native_integration_state": list(map(float, state)),
            "tick": self.tick,
            "phase": self.phase,
            "command": None if self.command is None else asdict(self.command),
            "packs": {p.pack_id: asdict(p) for p in self.energy.snapshot().packs},
            "installed": self.energy.service_snapshot()["installed"],
            "service_supply_wh": sum(self.energy.service_snapshot()["supplied_wh"].values()),
            "service_energy": self.energy.service_snapshot(),
            "journal": copy.deepcopy(self.journal),
            "old_pack_at_isolation": copy.deepcopy(self.old_pack_at_isolation),
            "replacement_before": copy.deepcopy(self.replacement_before),
            "postcheck_measurements": copy.deepcopy(self.postcheck_measurements),
            "manipulation": self.manipulation.checkpoint_state(),
        }


class MobileBatteryService(BatteryService):
    """One native shared World owns physics; this controller supplies bounded controls."""

    bay_support_geometry = "service-pack-shelf"

    def __init__(self, world):
        self.world = world
        super().__init__(
            world._model,
            world._data,
            world._manipulation.bindings,
            world._battery_layout,
            manipulation=world._manipulation,
            energy=world._energy,
        )
        self.config = self.layout.configuration
        self.stage = "IDLE"
        self.mobile_command = None
        self.mobile_accepted_tick = None
        self.mobile_journal = []
        self.stable_since = None
        self.linear = 0.0
        self.stand = self.model.equality("C1.service-stand").id
        self.drive = world._actuators["C1"]
        self.body = self.model.body("C1.base").id
        self.stand_actuator = (
            self.model.actuator("service-stand.lift").id
            if "stand_lift_travel_m" in self.config
            else None
        )

    def _stage(self, value):
        self.stage = value
        self.stable_since = None
        self.mobile_journal.append(
            {"tick": self.tick, "stage": value, "stand": self.stand_observation()}
        )

    def status(self):
        if self.stage == "EXCHANGE":
            status = super().status()
            return ExchangeStatus(
                status.execution_id,
                "POSTCHECK_PASSED" if status.phase == "COMPLETED" else status.phase,
                status.tick,
                status.reason,
            )
        return ExchangeStatus(
            None if self.mobile_command is None else self.mobile_command.execution_id,
            "COMPLETED" if self.stage == "RELEASED" else self.stage,
            self.tick,
            self.reason,
        )

    def submit(self, command, tick=None):
        self._require(isinstance(command, ExchangeCommand), "COMMAND_TYPE")
        if self.mobile_command is not None:
            self._require(command == self.mobile_command, "EXECUTION_CONFLICT")
            return self.status()
        self._require(
            (command.recipient, command.replacement_pack, command.depleted_cradle)
            == ("C1", "pack-spare-1", "depleted-1"),
            "UNQUALIFIED_SERVICE_TUPLE",
        )
        self._require(
            isinstance(command.execution_id, str) and 1 <= len(command.execution_id) <= 90,
            "EXECUTION_ID",
        )
        self._require(tick is None or tick == self.world.tick, "CLOCK")
        self._require(
            self.energy.service_pack_compatible("C1", "pack-spare-1"), "INCOMPATIBLE_PACK"
        )
        packs = {p.pack_id: p for p in self.energy.snapshot().packs}
        self._require(
            packs["pack-spare-1"].custody == "cradle-pack-spare-1"
            and packs["pack-spare-1"].energy_wh > 50,
            "CHARGED_SPARE_REQUIRED",
        )
        self._require(
            not any(p.custody == command.depleted_cradle for p in packs.values()),
            "DEPLETED_CRADLE_OCCUPIED",
        )
        self.tick = self.world.tick
        self.replacement_before = asdict(packs["pack-spare-1"])
        self.mobile_command = command
        self.mobile_accepted_tick = self.tick
        self.fork_key = command.execution_id + ":approach-clearance"
        self.manipulation.submit(
            LiftCommand(self.fork_key, "C1", self.config["approach_fork_height_m"], 4000), self.tick
        )
        self._stage("CLEAR_FORK")
        return self.status()

    def cancel(self, execution_id):
        self._require(
            self.mobile_command is not None and self.mobile_command.execution_id == execution_id,
            "EXECUTION_IDENTITY",
        )
        self.tick = self.world.tick
        if self.stage in {"UNKNOWN", "RELEASED"}:
            return self.status()
        if self.stage == "EXCHANGE" and self.phase not in {"UNKNOWN", "COMPLETED"}:
            super().cancel(execution_id)
            if self.phase == "UNKNOWN":
                self._stage("UNKNOWN")
        else:
            self.fail_closed("CANCELLED_RECOVERY_REQUIRED")
        return self.status()

    def stand_observation(self):
        position = self.data.body("C1.base").xpos
        target = np.asarray(self.config["recipient_target_xyz_m"])
        rotation = self.data.body("C1.base").xmat.reshape(3, 3)
        angle = math.acos(float(np.clip((np.trace(rotation) - 1) / 2, -1, 1)))
        velocity = np.zeros(6)
        mujoco.mj_objectVelocity(
            self.model, self.data, mujoco.mjtObj.mjOBJ_BODY, self.body, velocity, 0
        )
        force = sum(
            max(0.0, float(world_force[2]))
            for other, _, world_force in self.manipulation._body_contacts(self.body)
            if self.model.geom(other).name.startswith("service-stand-support")
        )
        error = float(np.linalg.norm(position - target))
        speed = float(np.linalg.norm(velocity[3:]))
        angular = float(np.linalg.norm(velocity[:3]))
        finite = all(math.isfinite(v) for v in (error, angle, force, speed, angular))
        return {
            "tick": self.tick,
            "position_error_m": error,
            "orientation_error_rad": angle,
            "speed_m_s": speed,
            "angular_speed_rad_s": angular,
            "support_force_n": force,
            "latch_active": bool(self.data.eq_active[self.stand]),
            "ready": finite
            and error <= self.config["stand_position_tolerance_m"]
            and angle <= self.config["stand_angle_tolerance_rad"]
            and speed <= self.config["stand_max_speed_m_s"]
            and angular <= 0.02
            and force >= self.config["stand_min_support_n"],
        }

    def connector_observation(self, pack):
        reading = super().connector_observation(pack)
        velocities = []
        for site in ("bay-connector.C1", "pack-connector." + pack):
            velocity = np.zeros(6)
            mujoco.mj_objectVelocity(
                self.model,
                self.data,
                mujoco.mjtObj.mjOBJ_SITE,
                self.model.site(site).id,
                velocity,
                0,
            )
            velocities.append(velocity)
        relative = velocities[1] - velocities[0]
        bay_force = sum(
            float(force[0])
            for other, force, _ in self.manipulation._body_contacts(
                self.model.body("part." + pack).id
            )
            if self.model.geom(other).name == "bay-bracket.C1"
        )
        reading["shelf_contact_force_n"] = reading["contact_force_n"]
        reading["bay_contact_force_n"] = bay_force
        if reading["latch_active"]:
            reading["contact_force_n"] = bay_force
        reading["speed_m_s"] = float(np.linalg.norm(relative[3:]))
        reading["angular_speed_rad_s"] = float(np.linalg.norm(relative[:3]))
        reading["aligned_contact"] = bool(
            np.isfinite(relative).all()
            and math.isfinite(bay_force)
            and reading["position_error_m"] <= 0.02
            and reading["orientation_error_rad"] <= math.pi / 60
            and reading["speed_m_s"] <= 0.02
            and reading["angular_speed_rad_s"] <= 0.02
            and reading["contact_force_n"] > 0.05
        )
        return reading

    def recipient_supported(self):
        observation = self.stand_observation()
        return observation["ready"] and observation["latch_active"]

    def _controls(self, departure=False):
        sample = self.world.observe("C1")
        target_x = self.config["recipient_target_xyz_m"][0] - (0.8 if departure else 0)
        delta = target_x - sample.pose.x_m
        self._require(
            abs(sample.pose.y_m - self.config["recipient_target_xyz_m"][1]) < 0.05,
            "APPROACH_LATERAL_DEVIATION",
        )
        desired = max(
            -0.08 if departure else 0, min(self.config["approach_speed_m_s"], delta * 1.2)
        )
        if abs(delta) < 0.0002:
            desired = 0
        increment = self.world.profile.max_acceleration_m_s2 * self.world.profile.dt
        self.linear += max(-increment, min(increment, desired - self.linear))
        angular = max(
            -0.3,
            min(
                0.3,
                -sample.pose.yaw_rad * 2.5
                - (sample.pose.y_m - self.config["recipient_target_xyz_m"][1])
                * (2 if not departure else -2),
            ),
        )
        r = self.world.profile.wheel_radius_m
        track = self.world.profile.track_width_m
        self.data.ctrl[list(self.drive)] = (
            (self.linear - angular * track / 2) / r,
            (self.linear + angular * track / 2) / r,
        )
        return (
            abs(delta) < (0.01 if departure else 0.0005)
            and sample.speed_m_s < 0.005
            and abs(sample.yaw_rate_rad_s) < 0.02
        )

    def before_control(self):
        self.tick = self.world.tick
        if self.stage in {"IDLE", "RELEASED", "UNKNOWN"}:
            return
        self._require(self.tick - self.mobile_accepted_tick < 100000, "MOBILE_SERVICE_DEADLINE")
        if self.phase == "COMPLETED":
            reading = self.connector_observation("pack-spare-1")
            self._require(
                reading["aligned_contact"] and reading["latch_active"],
                "REPLACEMENT_CONNECTION_LOST",
            )
        if self.stage == "CLEAR_FORK":
            status = self.manipulation.status(self.fork_key)
            self._require(status.phase not in {"FAILED", "UNKNOWN"}, "FORK_CLEARANCE_FAILED")
            if status.phase == "COMPLETED":
                self._stage("APPROACH_STAND")
        if self.stage == "APPROACH_STAND":
            parked = self._controls()
            if parked and self.stand_actuator is not None:
                self.data.ctrl[list(self.drive)] = 0
                self.linear = 0
                self._stage("DEPLOY_STAND")
        if self.stage in {"APPROACH_STAND", "DEPLOY_STAND"}:
            if self.stage == "DEPLOY_STAND":
                self.data.ctrl[self.stand_actuator] = min(
                    self.config["stand_lift_target_m"],
                    self.data.ctrl[self.stand_actuator]
                    + self.config["stand_lift_speed_m_s"] * self.world.profile.dt,
                )
            observation = self.stand_observation()
            if observation["ready"] and (
                self.stand_actuator is None
                or self.data.ctrl[self.stand_actuator] >= self.config["stand_lift_target_m"]
            ):
                self.stable_since = self.tick if self.stable_since is None else self.stable_since
                if self.tick - self.stable_since >= self.config["stand_dwell_ticks"]:
                    self.data.ctrl[list(self.drive)] = 0
                    self.linear = 0
                    self.data.eq_active[self.stand] = 1
                    self.world._forward_controls = None
                    self._stage("STAND_HELD")
            else:
                self.stable_since = None
        elif self.stage == "STAND_HELD":
            # Fresh native contacts after constraint activation are required.
            if self.recipient_supported():
                self.stable_since = self.tick if self.stable_since is None else self.stable_since
                if self.tick - self.stable_since >= self.config["stand_dwell_ticks"]:
                    super().submit(self.mobile_command, self.tick)
                    self._stage("EXCHANGE")
            else:
                self.stable_since = None
        elif self.stage == "EXCHANGE":
            self._require(
                self.data.eq_active[self.stand] and self.stand_observation()["ready"],
                "SERVICE_STAND_LOST",
            )
            self._advance_service()
            if self.phase == "COMPLETED":
                self.fork_key = self.mobile_command.execution_id + ":departure-clearance"
                self.manipulation.submit(
                    LiftCommand(self.fork_key, "C1", self.config["approach_fork_height_m"], 4000),
                    self.tick,
                )
                self._stage("DEPARTURE_CLEARANCE")
        elif self.stage == "DEPARTURE_CLEARANCE":
            self._require(
                self.data.eq_active[self.stand] and self.stand_observation()["ready"],
                "SERVICE_STAND_LOST",
            )
            status = self.manipulation.status(self.fork_key)
            self._require(status.phase not in {"FAILED", "UNKNOWN"}, "FORK_CLEARANCE_FAILED")
            if status.phase == "COMPLETED":
                self._require("S1" not in self.manipulation.attachments, "SERVICE_TOOL_NOT_CLEAR")
                self._require(
                    self.data.eq_active[self._latch_id("pack-spare-1")], "REPLACEMENT_LATCH_LOST"
                )
                self.data.eq_active[self.stand] = 0
                self.world._forward_controls = None
                self._stage("LOWER_STAND" if self.stand_actuator is not None else "DEPART_STAND")
        elif self.stage == "LOWER_STAND":
            self.data.ctrl[self.stand_actuator] = max(
                0.0,
                self.data.ctrl[self.stand_actuator]
                - self.config["stand_lift_speed_m_s"] * self.world.profile.dt,
            )
            if (
                self.data.ctrl[self.stand_actuator] == 0
                and self.stand_observation()["support_force_n"] < 1
            ):
                self._stage("DEPART_STAND")
        elif self.stage == "DEPART_STAND":
            stopped = self._controls(departure=True)
            if stopped and self.stand_observation()["support_force_n"] < 1:
                self.stable_since = self.tick if self.stable_since is None else self.stable_since
                if self.tick - self.stable_since >= 100:
                    self.data.ctrl[list(self.drive)] = 0
                    self._stage("RELEASED")
            else:
                self.stable_since = None

    def _replacement_latched(self):
        self.stable_since = None
        self._transition("LATCH_NEW")

    def _advance_service(self):
        if self.phase != "LATCH_NEW":
            return super()._advance_service()
        self._require(self.tick - self.accepted_tick <= 70000, "SERVICE_DEADLINE")
        self._require(self.data.eq_active[self._latch_id("pack-spare-1")], "NEW_PACK_LATCH_LOST")
        if self.connector_observation("pack-spare-1")["aligned_contact"]:
            self.stable_since = self.tick if self.stable_since is None else self.stable_since
            if self.tick - self.stable_since >= 100:
                self._connect_replacement()
        else:
            self.stable_since = None

    def after_control(self):
        if self.stage == "EXCHANGE":
            self._advance_service()

    def fail_closed(self, reason):
        self.reason = reason
        self.tick = self.world.tick
        self.data.ctrl[list(self.drive)] = 0
        for name in ("C1", "S1"):
            key = self.manipulation.active.get(name)
            if key is not None:
                self.manipulation.cancel(key, self.tick)
        if self.command is not None:
            self.energy.isolate_for_service("C1", self.command.execution_id, 500)
        self._stage("UNKNOWN")

    def checkpoint_state(self):
        result = super().checkpoint_state()
        result.update(
            mobile_stage=self.stage,
            mobile_journal=copy.deepcopy(self.mobile_journal),
            mobile_command=None if self.mobile_command is None else asdict(self.mobile_command),
            mobile_accepted_tick=self.mobile_accepted_tick,
            stand_stable_since=self.stable_since,
            drive_linear_setpoint=self.linear,
        )
        return result
