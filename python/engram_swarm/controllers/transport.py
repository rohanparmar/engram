"""Bounded loaded base motion; actual arms retain the original measured custody.

This trusted native interface is not canonical authorization. Named destinations
come from the installed World profile. All movement uses finite wheel actuators;
no poses, velocities, contacts or constraints are written here.
"""

from dataclasses import asdict, dataclass
import hashlib
import math
from pathlib import Path

import mujoco
import numpy as np

from engram_swarm.sim.controllers import angle_delta, approach
from engram_swarm.sim.profiles import PhysicsError


@dataclass(frozen=True)
class LoadedTransportCommand:
    execution_id: str
    robot_names: tuple[str, ...]
    part_name: str
    zone_name: str
    max_duration_ticks: int
    max_speed_m_s: float
    reverse: bool = False


@dataclass(frozen=True)
class LoadedTransportStatus:
    execution_id: str
    robot_names: tuple[str, ...]
    part_name: str
    phase: str
    reason: str | None
    accepted_tick: int
    updated_tick: int


@dataclass
class _Execution:
    command: LoadedTransportCommand
    accepted_tick: int
    updated_tick: int
    custody_keys: tuple[str, ...]
    offsets: tuple[tuple[float, float], ...]
    mounted_packs: tuple[str | None, ...]
    carrier_name: str | None = None
    phase: str = "ACCEPTED"
    reason: str | None = None
    linear: float = 0.0
    angular: float = 0.0
    stable_since: int | None = None
    aligning: bool = False
    settling: bool = False

    @property
    def terminal(self):
        return self.phase in {"COMPLETED", "STOPPED", "FAILED", "UNKNOWN"}

    def transition(self, phase, tick, reason=None):
        self.phase, self.updated_tick, self.reason = phase, tick, reason
        self.stable_since = None

    def status(self):
        return LoadedTransportStatus(
            self.command.execution_id,
            self.command.robot_names,
            self.command.part_name,
            self.phase,
            self.reason,
            self.accepted_tick,
            self.updated_tick,
        )


class LoadedTransport:
    VERSION = "engram.swarm-demo/loaded-transport.v3"
    MAX_SPEED = 0.12
    MAX_YAW_RATE = 0.15
    ACCELERATION = 0.05
    YAW_ACCELERATION = 0.08
    POSITION_TOLERANCE = 0.02
    ANGLE_TOLERANCE = 0.025

    def __init__(
        self,
        world,
        single_yaw_rate_rad_s=0.15,
        *,
        settle_band_alignment=False,
        stopped_target_settling=False,
    ):
        self.world = world
        self._require(type(settle_band_alignment) is bool, "INVALID_ALIGNMENT_PROFILE")
        self.settle_band_alignment = settle_band_alignment
        self._require(type(stopped_target_settling) is bool, "INVALID_SETTLING_PROFILE")
        self.stopped_target_settling = stopped_target_settling
        self._require(
            type(single_yaw_rate_rad_s) in {int, float}
            and math.isfinite(single_yaw_rate_rad_s)
            and 0 < single_yaw_rate_rad_s <= self.MAX_YAW_RATE,
            "INVALID_SINGLE_YAW_LIMIT",
        )
        self.single_yaw_rate_rad_s = single_yaw_rate_rad_s
        self._require(
            not world._model.opt.disableflags & int(mujoco.mjtDisableBit.mjDSBL_NATIVECCD),
            "NATIVE_CCD_REQUIRED",
        )
        self.commands, self.active = {}, {}

    @staticmethod
    def _require(condition, reason):
        if not condition:
            raise PhysicsError("INVALID_LOADED_TRANSPORT", reason)

    def exclusion(self, robot_name, execution_id):
        if execution_id in self.commands:
            raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
        key = self.active.get(robot_name)
        if key is not None:
            raise PhysicsError("ROBOT_BUSY", "LOADED_TRANSPORT_ACTIVE")

    def submit(self, command):
        w = self.world
        self._require(isinstance(command, LoadedTransportCommand), "COMMAND_TYPE")
        self._require(
            isinstance(command.execution_id, str) and 1 <= len(command.execution_id) <= 128,
            "EXECUTION_ID",
        )
        previous = self.commands.get(command.execution_id)
        if previous is not None:
            self._require(previous.command == command, "EXECUTION_CONFLICT")
            return previous.status()
        self._require(
            isinstance(command.robot_names, tuple)
            and 1 <= len(command.robot_names) <= 2
            and all(isinstance(n, str) for n in command.robot_names)
            and len(set(command.robot_names)) == len(command.robot_names),
            "WORKER_NAMES",
        )
        self._require(
            isinstance(command.part_name, str)
            and isinstance(command.zone_name, str)
            and command.zone_name in w._zones,
            "NAMED_PART_AND_ZONE",
        )
        self._require(
            type(command.max_duration_ticks) is int
            and 1 <= command.max_duration_ticks <= w.profile.max_command_ticks,
            "DURATION_BOUND",
        )
        self._require(
            type(command.max_speed_m_s) in {int, float}
            and math.isfinite(command.max_speed_m_s)
            and 0 < command.max_speed_m_s <= min(self.MAX_SPEED, w.profile.max_speed_m_s)
            and type(command.reverse) is bool,
            "SPEED_BOUND",
        )
        manipulation = w._mechanisms_required()
        self._require(
            command.execution_id not in w._commands
            and command.execution_id not in manipulation.executions
            and (w._charging is None or command.execution_id not in w._charging.commands),
            "EXECUTION_CONFLICT",
        )
        held, samples = [], []
        carrier = manipulation.carriers.for_part(command.part_name)
        carrier = carrier if carrier and command.robot_names == (carrier.carrier_name,) else None
        for name in command.robot_names:
            w._service_exclusion(name, command.execution_id)
            self.exclusion(name, command.execution_id)
            drive = w._active.get(name)
            self._require(not drive or drive.terminal, "DRIVE_ACTIVE")
            self._require(w._charging is None or name not in w._charging.active, "DOCK_ACTIVE")
            custody = manipulation.attachments.get(name)
            if carrier is not None:
                self._require(name in manipulation.carriers.claimed, "CARRIER_OCCUPANCY_REQUIRED")
                self._require(
                    not any(
                        getattr(manipulation.executions[k].command, "part_name", None)
                        == command.part_name
                        for k in manipulation.active.values()
                    ),
                    "CARRIER_HANDOFF_ACTIVE",
                )
                fault = manipulation.carriers.fault(name)
                self._require(fault is None, fault or "CARRIER_SUPPORT_REQUIRED")
            self._require(
                carrier is not None
                or (
                    custody is not None
                    and custody.phase == "HELD"
                    and custody.command.part_name == command.part_name
                    and name not in manipulation.active
                ),
                "OBSERVED_HELD_CUSTODY_REQUIRED",
            )
            sample = w.observe(name)
            self._require(
                sample.speed_m_s <= 0.02 and abs(sample.yaw_rate_rad_s) <= 0.02,
                "STOPPED_BASE_REQUIRED",
            )
            if custody is not None:
                held.append(custody)
            samples.append(sample)
        owners = {
            name
            for name, e in manipulation.attachments.items()
            if e.command.part_name == command.part_name
        }
        self._require(
            owners == (set() if carrier else set(command.robot_names)), "ALL_CUSTODIANS_REQUIRED"
        )
        if len(held) == 2:
            self._require(
                set(command.robot_names) == {"A1", "L1"}
                and held[0].cooperative_id
                and held[0].cooperative_id == held[1].cooperative_id,
                "JOINT_CUSTODY_REQUIRED",
            )
        center, yaw = self._formation(samples)
        offsets = tuple(
            tuple(self._rotation(-yaw) @ (np.array((s.pose.x_m, s.pose.y_m)) - center))
            for s in samples
        )
        self._require(
            all(abs(angle_delta(yaw, s.pose.yaw_rad)) <= 0.025 for s in samples),
            "ALIGNED_FORMATION_REQUIRED",
        )
        e = _Execution(
            command,
            w.tick,
            w.tick,
            tuple(v.command.execution_id for v in held),
            offsets,
            tuple(w.expected_mounted_pack(name) for name in command.robot_names),
            carrier_name=carrier.carrier_name if carrier else None,
        )
        self._require(
            all(
                pack is None or w.mounted_pack_bodies(name)
                for name, pack in zip(command.robot_names, e.mounted_packs)
            ),
            "MOUNTED_PACK_REQUIRED",
        )
        zone = w._zones[command.zone_name]
        e.aligning = (
            float(np.linalg.norm(np.array((zone.x_m, zone.y_m)) - center))
            <= self.POSITION_TOLERANCE
        )
        self.commands[command.execution_id] = e
        for name in command.robot_names:
            self.active[name] = command.execution_id
        return e.status()

    def status(self, key):
        if key not in self.commands:
            raise PhysicsError("UNKNOWN_EXECUTION", "EXECUTION_NOT_ACCEPTED")
        return self.commands[key].status()

    def cancel(self, key):
        self.status(key)
        e = self.commands[key]
        if not e.terminal and e.phase != "STOP_REQUESTED":
            e.transition("STOP_REQUESTED", self.world.tick, "CANCELLED_CUSTODY_RETAINED")
        return e.status()

    @staticmethod
    def _rotation(angle):
        c, s = math.cos(angle), math.sin(angle)
        return np.array(((c, -s), (s, c)))

    @staticmethod
    def _formation(samples):
        return np.mean([(s.pose.x_m, s.pose.y_m) for s in samples], axis=0), math.atan2(
            sum(math.sin(s.pose.yaw_rad) for s in samples),
            sum(math.cos(s.pose.yaw_rad) for s in samples),
        )

    def _contact_reason(self, e):
        w = self.world
        m = w._model
        d = w._data
        part = m.body("part." + e.command.part_name).id
        robot_roots = {w._body_ids[n] for n in e.command.robot_names}
        roots = (
            robot_roots
            | {part}
            | {body for name in e.command.robot_names for body in w.mounted_pack_bodies(name)}
        )
        internal = {
            pair for name in e.command.robot_names for pair in w.mounted_pack_contacts(name)
        }
        tools = (
            set(w._manipulation.carriers.forks[e.carrier_name])
            if e.carrier_name
            else {m.geom(w._manipulation.robots[n].tool_geom).id for n in e.command.robot_names}
        )
        geoms = d.contact.geom
        bodies = m.geom_bodyid[geoms]
        contact_roots = m.body_rootid[bodies]
        # Only owned contacts enter Python; unrelated stock/floor contacts have
        # identical semantics and need no per-contact object conversion.
        for i in np.flatnonzero(np.isin(contact_roots, list(roots)).any(axis=1)):
            a, b = map(int, geoms[i])
            ba, bb = map(int, bodies[i])
            if tuple(sorted((a, b))) in internal:
                continue
            if (a == w._floor_id and m.body_rootid[bb] in robot_roots) or (
                b == w._floor_id and m.body_rootid[ba] in robot_roots
            ):
                continue
            if (a in tools and bb == part) or (b in tools and ba == part):
                continue
            force = np.zeros(6)
            mujoco.mj_contactForce(m, d, int(i), force)
            if force[0] > 0.05:
                return "LOADED_CONTACT_DETECTED"
        return None

    def _clearance(self, e, center, yaw, linear, angular):
        """Declared ideal 0.5 m surface proximity over the actual loaded footprint.

        MuJoCo's native signed geometry distance includes mesh interiors and the
        segment between closest surface points. Centerline rays miss obstacles
        between a cargo mesh's vertices. Only a local stopping margin is returned;
        no remote object pose/identity is exposed to agents or planners.
        """
        w, maximum = self.world, 0.5
        m, d = w._model, w._data
        roots = {w._body_ids[n] for n in e.command.robot_names}
        roots.add(m.body("part." + e.command.part_name).id)
        roots.update(body for name in e.command.robot_names for body in w.mounted_pack_bodies(name))
        collision = (m.geom_contype != 0) | (m.geom_conaffinity != 0)
        owned = np.isin(m.body_rootid[m.geom_bodyid], list(roots))
        others = np.flatnonzero(collision & ~owned)
        others = others[others != w._floor_id]
        minimum = math.inf
        for geom in np.flatnonzero(collision & owned):
            xy = d.geom_xpos[geom, :2] - center
            velocity = linear * np.array((math.cos(yaw), math.sin(yaw))) + angular * np.array(
                (-xy[1], xy[0])
            )
            if np.linalg.norm(velocity) < 1e-6:
                continue
            distances = np.linalg.norm(d.geom_xpos[others] - d.geom_xpos[geom], axis=1)
            candidates = others[distances <= maximum + m.geom_rbound[geom] + m.geom_rbound[others]]
            for other in candidates:
                segment = np.zeros(6)
                distance = mujoco.mj_geomDistance(m, d, int(geom), int(other), maximum, segment)
                if distance >= maximum:
                    continue
                closing = float((segment[3:5] - segment[:2]) @ velocity)
                if closing <= 1e-7 and distance > 0:
                    continue
                stop_distance = linear**2 / (2 * self.ACCELERATION) + float(
                    np.linalg.norm(xy)
                ) * angular**2 / (2 * self.YAW_ACCELERATION)
                minimum = min(minimum, distance - stop_distance)
        return minimum

    def _stop(self, e, reason, unknown=False):
        if e.terminal:
            return
        e.transition("UNKNOWN" if unknown else "STOP_REQUESTED", self.world.tick, reason)
        if unknown:
            for name in e.command.robot_names:
                self.world._data.ctrl[list(self.world._actuators[name])] = 0
            e.linear = e.angular = 0.0

    def update(self):
        w = self.world
        manipulation = w._manipulation
        for e in self.commands.values():
            if e.terminal:
                continue
            if e.phase == "ACCEPTED":
                e.transition("STARTED", w.tick)
            if e.carrier_name:
                reason = manipulation.carriers.fault(e.carrier_name)
                if reason:
                    self._stop(e, reason, True)
            for name, key in zip(e.command.robot_names, e.custody_keys):
                held = manipulation.attachments.get(name)
                if held is None or held.command.execution_id != key or held.phase != "HELD":
                    self._stop(e, "LOADED_CUSTODY_LOST", True)
                    break
            if e.terminal:
                continue
            if any(
                w.expected_mounted_pack(name) != pack
                or (pack is not None and not w.mounted_pack_bodies(name))
                for name, pack in zip(e.command.robot_names, e.mounted_packs)
            ):
                self._stop(e, "MOUNTED_PACK_LOST", True)
                continue
            reason = self._contact_reason(e)
            if reason:
                self._stop(e, reason, True)
                continue
            if (
                w.tick >= e.accepted_tick + e.command.max_duration_ticks
                and e.phase != "STOP_REQUESTED"
            ):
                self._stop(e, "DEADLINE_EXCEEDED")
            if e.phase == "STOP_REQUESTED" and w.tick - e.updated_tick >= w.profile.max_stop_ticks:
                self._stop(e, "LOADED_STOP_TIMEOUT", True)
                continue
            if w.tick % w.profile.control_every_ticks:
                continue
            samples = [w.observe(n) for n in e.command.robot_names]
            center, yaw = self._formation(samples)
            rotation = self._rotation(yaw)
            errors = [
                rotation.T @ (center + rotation @ offset - np.array((s.pose.x_m, s.pose.y_m)))
                for s, offset in zip(samples, e.offsets)
            ]
            if any(
                np.linalg.norm(error) > 0.03 or abs(angle_delta(yaw, s.pose.yaw_rad)) > 0.04
                for error, s in zip(errors, samples)
            ):
                self._stop(e, "LOADED_FORMATION_LOST", True)
                continue
            zone = w._zones[e.command.zone_name]
            delta = np.array((zone.x_m, zone.y_m)) - center
            distance = float(np.linalg.norm(delta))
            # Once the center reaches the inner arrival band, keep the requested
            # final heading even if traction causes small drift during rotation.
            # The wider acceptance band is still checked on every settled sample.
            e.aligning = e.aligning or distance <= (0.015 if self.settle_band_alignment else 0.005)
            heading = angle_delta(
                zone.yaw_rad
                if e.aligning
                else math.atan2(delta[1], delta[0]) + (math.pi if e.command.reverse else 0),
                yaw,
            )
            linear = (
                0.0
                if e.aligning or abs(heading) > 0.2
                else min(e.command.max_speed_m_s, distance * 0.8) * (-1 if e.command.reverse else 1)
            )
            if e.aligning and distance > 0.005:
                projection = float(delta @ np.array((math.cos(yaw), math.sin(yaw))))
                linear = max(-0.01, min(0.01, projection * 0.5))
            yaw_limit = (
                self.single_yaw_rate_rad_s if len(e.command.robot_names) == 1 else self.MAX_YAW_RATE
            )
            angular = max(-yaw_limit, min(yaw_limit, heading * 1.5))
            at_target = distance <= self.POSITION_TOLERANCE
            at_target = at_target and abs(heading) <= self.ANGLE_TOLERANCE
            # Brake inside the acceptance band, then hold while still inside it.
            # Braking exactly at its outer edge chatters under finite traction:
            # a tiny drift restarts motion before the command can reach zero.
            stopped = all(s.speed_m_s <= 0.02 and abs(s.yaw_rate_rad_s) <= 0.02 for s in samples)
            e.settling = at_target and (
                e.settling
                or distance <= 0.015
                or (self.stopped_target_settling and e.aligning and stopped)
            )
            if e.aligning and e.settling:
                linear = 0.0
                angular = 0.0
            if e.phase == "STOP_REQUESTED":
                linear = angular = 0.0
                at_target = True
            clearance = self._clearance(e, center, yaw, linear, angular)
            if clearance < 0.04:
                self._stop(e, "LOADED_OBSTACLE_DETECTED")
                linear = angular = 0.0
                at_target = True
            dt = w.profile.dt * w.profile.control_every_ticks
            e.linear = approach(e.linear, linear, self.ACCELERATION * dt)
            e.angular = approach(e.angular, angular, self.YAW_ACCELERATION * dt)
            if at_target and stopped and abs(e.linear) < 1e-8 and abs(e.angular) < 1e-8:
                e.stable_since = w.tick if e.stable_since is None else e.stable_since
                if w.tick - e.stable_since >= w.profile.settle_ticks:
                    e.transition(
                        "COMPLETED"
                        if e.phase != "STOP_REQUESTED"
                        else "STOPPED"
                        if e.reason == "CANCELLED_CUSTODY_RETAINED"
                        else "FAILED",
                        w.tick,
                        e.reason,
                    )
                    for name in e.command.robot_names:
                        self.active.pop(name, None)
                        w._data.ctrl[list(w._actuators[name])] = 0
                    continue
            else:
                e.stable_since = None
            for s, offset, error in zip(samples, e.offsets, errors):
                v = max(
                    -e.command.max_speed_m_s,
                    min(
                        e.command.max_speed_m_s, e.linear - e.angular * offset[1] + float(error[0])
                    ),
                )
                omega = max(
                    -yaw_limit,
                    min(yaw_limit, e.angular + angle_delta(yaw, s.pose.yaw_rad) * 1.5),
                )
                half = omega * w.profile.track_width_m / 2
                w._data.ctrl[list(w._actuators[s.robot_name])] = np.clip(
                    np.array((v - half, v + half)) / w.profile.wheel_radius_m,
                    -w.profile.max_wheel_speed_rad_s,
                    w.profile.max_wheel_speed_rad_s,
                )

    def fail_closed(self, reason):
        for e in self.commands.values():
            self._stop(e, reason, True)

    def checkpoint_state(self):
        return {
            "version": "engram.swarm-demo/loaded-transport.v5"
            if self.stopped_target_settling
            else "engram.swarm-demo/loaded-transport.v4"
            if self.settle_band_alignment
            else self.VERSION,
            "alignment_entry_m": 0.015 if self.settle_band_alignment else 0.005,
            "stopped_target_settling": self.stopped_target_settling,
            "sensor_profile_id": "engram.swarm.ideal-loaded-surface-proximity.v1",
            "proximity_range_m": 0.5,
            "source_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            "limits": {
                "max_speed_m_s": self.MAX_SPEED,
                "max_yaw_rate_rad_s": self.MAX_YAW_RATE,
                "single_yaw_rate_rad_s": self.single_yaw_rate_rad_s,
                "acceleration_m_s2": self.ACCELERATION,
                "yaw_acceleration_rad_s2": self.YAW_ACCELERATION,
            },
            "executions": {key: asdict(value) for key, value in sorted(self.commands.items())},
            "active": dict(sorted(self.active.items())),
        }
