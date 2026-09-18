"""Single-thread native world owner, private acceptance journal and public sensors."""

from __future__ import annotations

from concurrent.futures import Future
from dataclasses import dataclass, replace
import base64
import hashlib
import importlib
import math
import os
from pathlib import Path
import queue
import re
import sqlite3
import stat
import threading
import time
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import ContractError, NAME, _scope, _skill, _uuid, decode_command_wire

from .controllers import MotionCommand
from . import gateway_carrier
from .gateway_checkpoint import (
    MAX_CUT_BYTES,
    MAX_EVIDENCE_BYTES,
    atomic_cas,
    encode_cut,
    implementation_identity,
    private_directory,
    read_cut,
)
from .gateway_wire import canonical, uuid7
from .gateway_generation import GenerationAuthority
from .profiles import PhysicsError
from .native_material import (
    registered_construction,
    registered_profile,
    registered_mechanisms,
    LIFT_TARGETS,
)
from .world import World
from . import gateway_manipulation, gateway_construction, gateway_service, gateway_inspection
from .native_material import MANIPULATION_PROFILE


class Denied(ValueError):
    def __init__(self, code: int, reason: str):
        self.code, self.reason = code, reason


def require(condition, reason="INVALID_ARGUMENT", code=wire.ERROR_CODE_INVALID_ARGUMENT):
    if not condition:
        raise Denied(code, reason)


def private_file(path: Path) -> None:
    try:
        fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    except FileExistsError:
        info = path.lstat()
        require(
            stat.S_ISREG(info.st_mode)
            and info.st_uid == os.geteuid()
            and stat.S_IMODE(info.st_mode) == 0o600
            and info.st_nlink == 1,
            "PRIVATE_FILE_REQUIRED",
        )
    else:
        os.close(fd)


TERMINAL = {wire.ADAPTER_PHASE_COMPLETED, wire.ADAPTER_PHASE_STOPPED, wire.ADAPTER_PHASE_FAILED}


@dataclass
class GrantRecord:
    command: object
    request_id: bytes
    actor_id: bytes
    revoked: str = ""
    accepted: bool = False
    submitted: bool = False
    report: object = None
    stop_reason: str = ""
    uncertain: bool = False
    native_accepted_tick: int | None = None


class NativeOwner:
    """All World methods and SQLite transactions execute on this one thread."""

    def __init__(
        self, directory: Path, boot_id: bytes, clock, *, continuation_cuts=False, restore=None
    ):
        self.directory, self.boot_id, self.clock = directory, boot_id, clock
        self.continuation_cuts, self.restoration = continuation_cuts, restore
        self.frozen = restore is not None
        self.freeze_request = self.frozen_cut = None
        self.requests = queue.Queue(maxsize=32)
        self.quit = threading.Event()
        self.stopping = threading.Event()
        self.shutdown_recorded = False
        self.ready = threading.Event()
        self.configuration_sha256 = b""
        self.world = None
        self.failure = None
        self.dispatch_fault = False
        self.fault_stops_requested = False
        self.implementation = implementation_identity()
        # Load the qualified CAD/VTK toolchain on the calling thread before the
        # bounded owner startup. CAD source bytes are part of the frozen goal.
        importlib.import_module("engram_swarm.cad")
        if restore is not None:
            # Prepare trusted codec imports before the bounded owner startup.
            importlib.import_module(".gateway_continuation", __package__)
        self.thread = threading.Thread(target=self.run, name="swarm-native-owner", daemon=True)
        self.thread.start()
        if not self.ready.wait(5) or self.failure:
            raise RuntimeError("NATIVE_OWNER_START_FAILED")

    def submit(self, role, actor, request):
        result = Future()
        try:
            self.requests.put_nowait((role, actor, request, result))
        except queue.Full:
            result.set_result(
                wire.GatewayReply(
                    error=wire.Error(
                        code=wire.ERROR_CODE_RATE_LIMITED,
                        reason="REQUEST_QUEUE_FULL",
                        correlation_id=request.request_id,
                    )
                )
            )
        return result

    def close(self):
        self.stopping.set()
        self.thread.join(timeout=7)
        if self.thread.is_alive():
            self.quit.set()
            self.thread.join(timeout=1)

    def run(self):
        connection = None
        try:
            path = self.directory / "gateway.sqlite3"
            if self.frozen:
                require(path.exists(), "RESTORE_DATABASE_REQUIRED")
            private_file(path)
            connection = self.db = (
                sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)
                if self.frozen
                else sqlite3.connect(path)
            )
            self.db.execute("PRAGMA journal_mode=DELETE")
            self.db.execute("PRAGMA synchronous=EXTRA")
            self.db.execute("PRAGMA fullfsync=ON")
            require(self.db.execute("PRAGMA synchronous").fetchone() == (3,), "JOURNAL_DURABILITY")
            if self.frozen:
                # One read snapshot stays pinned; no concurrent writer may move
                # the retained gateway journal underneath this frozen World.
                self.db.execute("BEGIN")
                from .gateway_continuation import check_database_size

                check_database_size(self.db)
            self.db.execute(
                "CREATE TABLE IF NOT EXISTS configuration (singleton INTEGER PRIMARY KEY CHECK(singleton=1), boot BLOB NOT NULL, bytes BLOB NOT NULL)"
            )
            self.old_configuration = self.db.execute("SELECT bytes FROM configuration").fetchone()
            self.generation = GenerationAuthority(self.db, require)
            from .gateway_restore import initialize as initialize_restore

            initialize_restore(self.db)
            self.db.execute(
                "CREATE TABLE IF NOT EXISTS grants (execution BLOB PRIMARY KEY, lease BLOB UNIQUE NOT NULL, request BLOB UNIQUE NOT NULL, command BLOB NOT NULL, actor BLOB NOT NULL, revoked TEXT NOT NULL, accepted INTEGER NOT NULL)"
            )
            self.db.execute(
                "CREATE TABLE IF NOT EXISTS reports (cursor INTEGER PRIMARY KEY AUTOINCREMENT, execution BLOB NOT NULL, bytes BLOB)"
            )
            self.evidence, self.checkpoints = (
                self.directory / "evidence",
                self.directory / "checkpoints",
            )
            private_directory(self.evidence)
            private_directory(self.checkpoints)
            self.grants = {}
            for row in self.db.execute(
                "SELECT execution, request, command, actor, revoked, accepted FROM grants"
            ):
                execution, request_id, encoded, actor, revoked, accepted = row
                last = self.db.execute(
                    "SELECT bytes FROM reports WHERE execution=? ORDER BY cursor DESC LIMIT 1",
                    (execution,),
                ).fetchone()
                self.grants[execution] = GrantRecord(
                    decode_command_wire(encoded),
                    request_id,
                    actor,
                    revoked,
                    bool(accepted),
                    report=wire.AdapterReport.FromString(last[0]) if last else None,
                )
            if self.frozen:
                from .gateway_continuation import restore

                restore(self, *self.restoration)
            for record in () if self.frozen else self.grants.values():
                if record.accepted:
                    require(record.report is not None, "INVALID_JOURNAL")
                    # No complete native restore is implemented. An unfinished
                    # accepted effect cannot become a fresh successful world.
                    if record.report.phase == wire.ADAPTER_PHASE_UNKNOWN:
                        record.uncertain = True
                    elif record.report.phase not in TERMINAL:
                        self.publish(
                            record,
                            "UNKNOWN",
                            record.report.time.tick,
                            "BOOT_CHANGED_RESTORE_REQUIRED",
                        )
                    else:
                        self.check_retained_cut(record)
            self.evidence_bytes = sum(p.lstat().st_size for p in self.evidence.iterdir())
            self.checkpoint_bytes = sum(p.lstat().st_size for p in self.checkpoints.iterdir())
            self.ready.set()
            deadline = time.monotonic()
            while not self.quit.is_set():
                for _ in range(4):
                    try:
                        role, actor, request, future = self.requests.get_nowait()
                    except queue.Empty:
                        break
                    try:
                        reply = self.apply(role, actor, request)
                    except Denied as error:
                        reply = wire.GatewayReply(
                            error=wire.Error(
                                code=error.code,
                                reason=error.reason,
                                correlation_id=request.request_id,
                            )
                        )
                    except (ContractError, ValueError, TypeError, UnicodeError):
                        reply = wire.GatewayReply(
                            error=wire.Error(
                                code=wire.ERROR_CODE_INVALID_ARGUMENT,
                                reason="INVALID_ARGUMENT",
                                correlation_id=request.request_id,
                            )
                        )
                    if self.world is not None:
                        reply.status.CopyFrom(
                            wire.GatewayStatus(
                                time=self.simulation_time(self.world.tick),
                                dispatch_fault=self.dispatch_fault
                                or bool(self.generation.pending)
                                or self.failure is not None
                                or self.stopping.is_set()
                                or self.frozen,
                                configuration_sha256=self.configuration_sha256,
                            )
                        )
                    reply.gateway_monotonic_ns = self.clock()
                    if not future.done():
                        future.set_result(reply)
                if self.frozen:
                    if self.stopping.is_set():
                        self.quit.set()
                    self.quit.wait(0.02)
                    continue
                if self.stopping.is_set() and not self.shutdown_recorded:
                    with self.db:
                        self.db.execute("UPDATE grants SET revoked='HOST_SHUTDOWN'")
                    for record in self.grants.values():
                        record.revoked = "HOST_SHUTDOWN"
                        if record.accepted:
                            self.cancel(record, "HOST_SHUTDOWN")
                    self.shutdown_recorded = True
                if self.dispatch_fault and not self.fault_stops_requested:
                    for record in self.grants.values():
                        if record.submitted:
                            # Request stopping even when public outcome is UNKNOWN.
                            self.native_status(record, cancel=True)
                            record.stop_reason = "CHECKPOINT_UNAVAILABLE"
                    self.fault_stops_requested = True
                if self.world is not None and self.failure is None:
                    try:
                        self.expire()
                        self.world.advance(self.world.profile.control_every_ticks)
                        self.refresh()
                    except PhysicsError:
                        self.failure = "PHYSICS_FAULT"
                        self.refresh()
                if self.stopping.is_set() and (
                    self.failure is not None
                    or all(
                        not r.accepted
                        or not r.submitted
                        or self.native_status(r).phase in {"COMPLETED", "STOPPED", "FAILED"}
                        for r in self.grants.values()
                    )
                ):
                    self.quit.set()
                deadline += 0.02
                delay = deadline - time.monotonic()
                if delay < -0.1:
                    deadline = time.monotonic()
                self.quit.wait(max(0, delay))
        except Exception:
            self.failure = "NATIVE_OWNER_FAILURE"
            self.ready.set()
        finally:
            if getattr(self, "db", connection) is not connection:
                self.db.close()
            if connection is not None:
                connection.close()

    def apply(self, role, actor, request):
        operation = request.WhichOneof("payload")
        allowed = {
            "OPERATOR": {
                "initialize",
                "grant",
                "revoke",
                "shutdown",
                "generation_transition",
                "freeze",
                "restore_transition",
            },
            "DRIVER": {"observe", "execute", "cancel", "reconcile"},
            "PRESENTATION": {"presentation"},
        }
        require(operation in allowed[role], "ROLE_METHOD_DENIED", wire.ERROR_CODE_SCOPE_DENIED)
        require(
            not self.frozen
            or operation
            in {"reconcile", "presentation", "initialize", "freeze", "restore_transition"},
            "RESTORE_FROZEN",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        if operation == "shutdown":
            self.stopping.set()
            return wire.GatewayReply(ack=wire.GatewayAck())
        if operation == "reconcile":
            ids = request.reconcile.execution_ids
            require(1 <= len(ids) <= 32 and len(set(ids)) == len(ids))
            return self.history([self.execution(identifier) for identifier in ids])
        if operation == "execute" and request.execute.execution_id in self.grants:
            record = self.grants[request.execute.execution_id]
            if record.accepted:
                return self.execute(request.execute)
        if operation in {"initialize", "grant", "execute"}:
            require(not self.stopping.is_set(), "HOST_SHUTTING_DOWN", wire.ERROR_CODE_SCOPE_DENIED)
            require(
                not self.dispatch_fault, "CHECKPOINT_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT
            )
        if operation == "initialize":
            return self.initialize(request.initialize)
        if operation == "generation_transition" and self.world is None:
            return self.generation.retained(self, request.generation_transition, actor)
        require(self.world is not None, "INITIALIZE_REQUIRED", wire.ERROR_CODE_DEPENDENCY_FAILED)
        require(self.failure is None, "PHYSICS_UNAVAILABLE", wire.ERROR_CODE_PHYSICS_UNAVAILABLE)
        if operation == "restore_transition":
            from .gateway_restore import transition

            require(not self.stopping.is_set(), "HOST_SHUTTING_DOWN", wire.ERROR_CODE_SCOPE_DENIED)
            require(
                not self.dispatch_fault, "CHECKPOINT_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT
            )
            return transition(self, request.restore_transition, actor, require)
        if operation == "freeze":
            from .gateway_continuation import freeze

            require(not self.stopping.is_set(), "HOST_SHUTTING_DOWN", wire.ERROR_CODE_SCOPE_DENIED)
            return freeze(self, request.freeze, actor, require)
        if operation == "generation_transition":
            require(not self.stopping.is_set(), "HOST_SHUTTING_DOWN", wire.ERROR_CODE_SCOPE_DENIED)
            return self.generation.transition(self, request.generation_transition, actor)
        if operation == "observe":
            return self.observe(request.observe)
        if operation == "revoke":
            return self.revoke(request.revoke)
        if operation == "grant":
            return self.grant(request.grant.command, request.request_id, actor)
        if operation == "execute":
            return self.execute(request.execute)
        if operation == "cancel":
            record = self.execution(request.cancel.execution_id)
            return self.reports([self.cancel(record)])
        result = wire.GatewayPresentationFrame(
            time=self.simulation_time(self.world.tick), scene_sha256=self.config.scene_sha256
        )
        for body in self.world.presentation_poses():
            result.bodies.add(body_name=body.body_name, pose=self.pose(body.pose))
        from .gateway_presentation import workers

        result.workers.extend(workers(self, require))
        return wire.GatewayReply(presentation=result)

    def initialize(self, config):
        encoded = canonical(config)
        digest = hashlib.sha256(encoded).digest()
        if self.world is not None:
            require(
                digest == self.configuration_sha256,
                "CONFIGURATION_CHANGED",
                wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
            )
            return wire.GatewayReply(ready=wire.GatewayReady(configuration_sha256=digest))
        require(self.old_configuration is None, "RESTORE_REQUIRED", wire.ERROR_CODE_UNKNOWN_EFFECT)
        world, robots, skills, digest = self.prepare_configuration(config)
        with self.db:
            self.db.execute("INSERT INTO configuration VALUES (1,?,?)", (self.boot_id, encoded))
            self.generation.initialize(config.coordinator_generation, digest)
        self.config, self.robots, self.skills = config, robots, skills
        self.world, self.configuration_sha256 = world, digest
        return wire.GatewayReply(ready=wire.GatewayReady(configuration_sha256=digest))

    def prepare_configuration(self, config):
        """Validate trusted installed inputs without writing or publishing a World."""
        _scope(config.scope)
        try:
            profile = registered_profile(config.source_profile_sha256)
        except PhysicsError:
            raise Denied(wire.ERROR_CODE_UNSUPPORTED_PROFILE, "PROFILE_MISMATCH") from None
        require(
            config.run_epoch > 0 and config.coordinator_generation > 0 and config.policy_epoch > 0
        )
        require(
            all(
                len(value) == 32
                for value in (
                    config.scene_sha256,
                    config.source_profile_sha256,
                    config.model_sha256,
                    config.static_scene_sha256,
                )
            )
        )
        require(
            config.source_profile_sha256.hex() == profile.sha256,
            "PROFILE_MISMATCH",
            wire.ERROR_CODE_UNSUPPORTED_PROFILE,
        )
        require(
            0
            < config.max_lease_duration_ns
            <= (
                600_000_000_000
                if config.execution_profile_version in gateway_construction.FULL_PROFILES
                else profile.max_command_ticks
                * profile.dt_numerator
                * 1_000_000_000
                // profile.dt_denominator
            )
        )
        require(
            config.execution_profile_version
            in {
                "",
                gateway_manipulation.PROFILE,
                gateway_manipulation.MIXED_PROFILE,
                gateway_construction.PROFILE,
                gateway_construction.FULL_PROFILE,
                gateway_carrier.PROFILE,
            },
            "EXECUTION_PROFILE_VERSION",
        )
        if profile.sha256 == MANIPULATION_PROFILE:
            require(
                config.execution_profile_version
                in {
                    gateway_manipulation.PROFILE,
                    gateway_manipulation.MIXED_PROFILE,
                    gateway_construction.PROFILE,
                    gateway_construction.FULL_PROFILE,
                    gateway_carrier.PROFILE,
                },
                "COMMISSIONING_V3_REQUIRED",
            )
        if config.execution_profile_version == gateway_manipulation.PROFILE:
            require(config.max_lease_duration_ns <= 60_000_000_000, "MANIPULATION_LEASE_BOUND")
            require(
                all(
                    r.binding.request.WhichOneof("operation") in {"pickup", "place"}
                    for r in config.skills
                ),
                "MANIPULATION_ONLY_PROFILE",
            )
        require(len(config.robots) == 7 and len({r.robot_id for r in config.robots}) == 7)
        require({r.robot_name for r in config.robots} == {r.name for r in profile.robots})
        robots = {}
        for robot in config.robots:
            _uuid(robot.robot_id)
            require(robot.assignment_fence > 0)
            if config.execution_profile_version in gateway_construction.PROFILES:
                require(robot.assignment_fence == 1, "FRESH_CONSTRUCTION_FENCE_REQUIRED")
            robots[robot.robot_id] = robot
        require(
            1
            <= len(config.skills)
            <= (
                1024
                if config.execution_profile_version in gateway_construction.FULL_PROFILES
                else 512
                if config.execution_profile_version == gateway_construction.PROFILE
                else 64
            )
        )
        construction = registered_construction(profile)
        mechanisms = registered_mechanisms(config.mechanisms_profile_sha256)
        skills, zones = {}, {z.name: z for z in profile.zones}
        for rule in config.skills:
            binding = rule.binding
            require(
                not binding.HasField("carrier")
                or config.execution_profile_version == "engram.swarm-demo/execution-profile.v7",
                "CARRIER_PROFILE_REQUIRED",
            )
            construction_profile = config.execution_profile_version in gateway_construction.PROFILES
            full = config.execution_profile_version in gateway_construction.FULL_PROFILES
            _skill(binding.request, construction=construction_profile, full=full)
            kind = binding.request.WhichOneof("operation")
            require(
                not binding.HasField("carrier") or kind in gateway_carrier.OPERATIONS,
                "CARRIER_OPERATION_REQUIRED",
            )
            require(
                full or not binding.HasField("service") and not binding.HasField("inspection"),
                "FULL_PROFILE_REQUIRED",
            )
            require(
                kind == "battery_exchange" or not binding.HasField("service"),
                "SERVICE_QUALIFICATION_ON_OTHER_OPERATION",
            )
            require(
                kind == "inspect" or not binding.HasField("inspection"),
                "INSPECTION_QUALIFICATION_ON_OTHER_OPERATION",
            )
            require(
                construction_profile
                or not binding.HasField("stage")
                and not binding.HasField("cooperative"),
                "STAGED_PROFILE_REQUIRED",
            )
            require(NAME.fullmatch(binding.task_name) is not None)
            require(
                binding.robot_id in robots and robots[binding.robot_id].robot_name != "C3",
                "CAPABILITY_MISMATCH",
                wire.ERROR_CODE_CAPABILITY_MISMATCH,
            )
            require(
                all(
                    len(d) == 32
                    for d in (
                        binding.binding_sha256,
                        binding.procedure_sha256,
                        binding.manifest_sha256,
                    )
                )
            )
            _uuid(binding.procedure.procedure_id)
            require(
                NAME.fullmatch(binding.procedure.version) is not None
                and NAME.fullmatch(binding.manifest_version) is not None
            )
            require(
                binding.procedure_sha256 == hashlib.sha256(canonical(binding.procedure)).digest(),
                "PROCEDURE_DIGEST_MISMATCH",
            )
            require(binding.manifest_activation_generation > 0)
            require(
                0
                < binding.max_duration_ticks
                <= (100000 if full and kind == "battery_exchange" else profile.max_command_ticks)
            )
            require(
                math.isfinite(binding.max_speed_m_s)
                and 0 < binding.max_speed_m_s <= profile.max_speed_m_s
            )
            kind = binding.request.WhichOneof("operation")
            if config.execution_profile_version in {
                gateway_manipulation.MIXED_PROFILE,
                gateway_construction.PROFILE,
                gateway_construction.FULL_PROFILE,
                gateway_carrier.PROFILE,
            }:
                require(
                    binding.max_duration_ticks
                    <= (
                        100000
                        if kind == "battery_exchange" and full
                        else 30000
                        if kind in gateway_construction.MANIPULATION or kind == "inspect"
                        else 5000
                    ),
                    "MIXED_OPERATION_LEASE_BOUND",
                )
                if kind == "lift":
                    require(binding.HasField("lift"), "QUALIFIED_LIFT_REQUIRED")
            require(
                kind in gateway_construction.MANIPULATION or not binding.HasField("manipulation"),
                "MANIPULATION_QUALIFICATION_ON_LEGACY",
            )
            extra_resources = (
                gateway_inspection.qualify(config, construction, binding, robots, require)
                if kind == "inspect" and full
                else gateway_service.qualify(config, binding, robots, require)
                if kind == "battery_exchange" and full
                else gateway_construction.qualify(
                    config, construction, mechanisms, binding, robots, require
                )
                if construction_profile
                else set()
            )
            zone_name = None
            if kind in {"battery_exchange", "inspect"} and full:
                pass  # Exact installed service tuple was qualified above.
            elif construction_profile and kind in gateway_construction.MANIPULATION:
                if kind == "loaded_transport":
                    require(
                        binding.request.loaded_transport.destination_zone in zones,
                        "NATIVE_ZONE_NOT_BOUND",
                    )
            elif kind in {"pickup", "place"}:
                gateway_manipulation.qualify(
                    config,
                    construction,
                    mechanisms,
                    binding,
                    robots[binding.robot_id].robot_name,
                    require,
                )
            elif kind == "lift":
                require(bool(config.mechanisms_profile_sha256), "MECHANISM_PROFILE_REQUIRED")
                require(
                    robots[binding.robot_id].robot_name in {"C1", "C2"}, "LIFT_CAPABILITY_REQUIRED"
                )
                require(binding.request.lift.target_name in LIFT_TARGETS, "LIFT_TARGET_NOT_BOUND")
                if binding.HasField("lift"):
                    qualification = binding.lift
                    robot_name = robots[binding.robot_id].robot_name
                    require(not binding.HasField("target_pose"), "LIFT_POSE_NOT_ALLOWED")
                    require(
                        qualification.joint_name == f"{robot_name}.lift.z"
                        and qualification.sensor_name == f"{robot_name}.lift.joints"
                        and qualification.sensor_profile_sha256 == config.mechanisms_profile_sha256
                        and qualification.target_position_m
                        == LIFT_TARGETS[binding.request.lift.target_name],
                        "LIFT_QUALIFICATION_BINDING",
                    )
                    require(
                        all(
                            math.isfinite(value) and 0 < value <= upper
                            for value, upper in (
                                (qualification.position_tolerance_m, 0.005),
                                (qualification.stopped_velocity_m_s, 0.02),
                                (qualification.max_effort_n, 600.0),
                                (binding.max_speed_m_s, 0.15),
                            )
                        ),
                        "LIFT_QUALIFICATION_BOUNDS",
                    )
            else:
                require(not binding.HasField("lift"), "LIFT_QUALIFICATION_ON_DRIVE")
                zone_name = (
                    binding.request.navigate.destination_zone
                    if kind == "navigate"
                    else binding.request.park.parking_zone
                )
                require(
                    zone_name in zones, "NATIVE_ZONE_NOT_BOUND", wire.ERROR_CODE_UNSUPPORTED_PROFILE
                )
                zone, pose = zones[zone_name], binding.target_pose
                values = (pose.x_m, pose.y_m, pose.z_m, pose.qx, pose.qy, pose.qz, pose.qw)
                require(all(math.isfinite(v) for v in values))
                require(
                    abs(pose.x_m - zone.x_m) < 1e-8
                    and abs(pose.y_m - zone.y_m) < 1e-8
                    and abs(sum(v * v for v in values[3:]) - 1) < 1e-8
                    and abs(
                        abs(
                            pose.qz * math.sin(zone.yaw_rad / 2)
                            + pose.qw * math.cos(zone.yaw_rad / 2)
                        )
                        - 1
                    )
                    < 1e-8,
                    "NATIVE_TARGET_MISMATCH",
                    wire.ERROR_CODE_UNSUPPORTED_PROFILE,
                )
            require(binding.binding_sha256 not in skills and 1 <= len(rule.resources) <= 64)
            require(
                list(rule.resources) == sorted(set(rule.resources))
                and all(NAME.fullmatch(name) is not None for name in rule.resources)
            )
            required = {
                f"task.{binding.task_name}",
                f"robot.{UUID(bytes=binding.robot_id)}",
                (
                    f"zone.{zone_name}"
                    if zone_name is not None
                    else f"mechanism.{robots[binding.robot_id].robot_name}.lift"
                ),
            }
            if kind in {"pickup", "place"}:
                required.discard(f"mechanism.{robots[binding.robot_id].robot_name}.lift")
                required.update(
                    {
                        f"mechanism.{robots[binding.robot_id].robot_name}.arm",
                        f"asset.{binding.manipulation.part_name}",
                    }
                )
                if kind == "place":
                    q = binding.manipulation
                    required.add(
                        f"support.{binding.carrier.support_target_name}"
                        if binding.HasField("carrier")
                        else f"support.{q.support_target_name}"
                        if q.support_target_name
                        else f"mate.{q.destination_name}"
                    )
            if construction_profile and kind in gateway_construction.MANIPULATION | {
                "battery_exchange",
                "inspect",
            }:
                required.discard(f"mechanism.{robots[binding.robot_id].robot_name}.lift")
            required.update(extra_resources)
            require(required <= set(rule.resources), "TASK_ROBOT_ZONE_RESOURCES_REQUIRED")
            skills[binding.binding_sha256] = rule
        components = dict(
            profile=profile,
            static_scene_mjcf=config.static_scene_mjcf.decode(),
            static_scene_sha256=config.static_scene_sha256.hex(),
            construction=construction,
            mechanisms=mechanisms,
        )
        from .composition import (
            INSTALLED_TUPLES,
            FULL_PROFILE_SHA256,
            CARRIER_PROFILES,
            NAVIGATION_PROFILE_SHA256,
            FULL_V12_PROFILE_SHA256,
            FULL_V13_PROFILE_SHA256,
            FULL_V15_PROFILE_SHA256,
            FULL_V16_PROFILE_SHA256,
            FULL_V17_PROFILE_SHA256,
            FULL_V19_PROFILE_SHA256,
            FULL_V20_PROFILE_SHA256,
            construction_service_components,
        )

        if profile.sha256 in INSTALLED_TUPLES:
            require(
                profile.sha256 not in CARRIER_PROFILES
                or config.execution_profile_version == gateway_carrier.PROFILE,
                "CARRIER_PROFILE_REQUIRED",
            )
            require(
                config.execution_profile_version in gateway_construction.PROFILES
                and (
                    profile.sha256
                    not in {
                        FULL_V12_PROFILE_SHA256,
                        FULL_V13_PROFILE_SHA256,
                        FULL_V15_PROFILE_SHA256,
                        FULL_V16_PROFILE_SHA256,
                        FULL_V17_PROFILE_SHA256,
                        FULL_V19_PROFILE_SHA256,
                        FULL_V20_PROFILE_SHA256,
                        FULL_PROFILE_SHA256,
                        NAVIGATION_PROFILE_SHA256,
                    }
                    or config.execution_profile_version in gateway_construction.FULL_PROFILES
                ),
                "COMBINED_EXECUTION_PROFILE_REQUIRED",
            )
            installed = construction_service_components(config.source_profile_sha256)
            require(
                installed["static_scene_mjcf"] == components["static_scene_mjcf"]
                and installed["static_scene_sha256"] == components["static_scene_sha256"]
                and installed["mechanisms"].sha256 == config.mechanisms_profile_sha256.hex(),
                "COMBINED_MATERIAL_BINDING",
            )
            components = installed
        world = World(str(UUID(bytes=config.scope.run_id)), config.run_epoch, **components)
        require(
            world.model_sha256 == config.model_sha256.hex(),
            "MODEL_DIGEST_MISMATCH",
            wire.ERROR_CODE_UNSUPPORTED_PROFILE,
        )
        return world, robots, skills, hashlib.sha256(canonical(config)).digest()

    def revoke(self, request):
        require(
            1 <= len(request.lease_ids) <= 32
            and len(set(request.lease_ids)) == len(request.lease_ids)
        )
        require(
            re.fullmatch(r"[A-Z][A-Z0-9_]{0,63}", request.reason) is not None,
            "REVOKE_REASON_REQUIRED",
        )
        records = []
        for lease_id in request.lease_ids:
            _uuid(lease_id)
            record = next(
                (r for r in self.grants.values() if r.command.lease.lease_id == lease_id), None
            )
            require(record is not None, "LEASE_NOT_FOUND", wire.ERROR_CODE_UNKNOWN_EFFECT)
            records.append(record)
        # Atomic all-or-none revocation reaches storage before any cancel/control.
        with self.db:
            for record in records:
                self.db.execute(
                    "UPDATE grants SET revoked=? WHERE execution=?",
                    (request.reason, record.command.execution_id),
                )
        reports = []
        for record in records:
            record.revoked = request.reason
            if record.accepted:
                reports.append(self.cancel(record, "LEASE_REVOKED"))
        return self.reports(reports)

    def checked_command(self, command, *, current=True, advancement=False):
        if current:
            require(
                not self.generation.pending,
                "GENERATION_TRANSITION_PENDING",
                wire.ERROR_CODE_SCOPE_DENIED,
            )
        command = decode_command_wire(canonical(command))
        require(
            command.scope == self.config.scope
            and command.run_epoch == self.config.run_epoch
            and command.scene_sha256 == self.config.scene_sha256,
            "COMMAND_SCOPE",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        robot = self.robots.get(command.robot_id)
        rule = self.skills.get(command.binding_sha256)
        require(
            robot is not None
            and rule is not None
            and rule.binding.robot_id == command.robot_id
            and command.request == rule.binding.request,
            "BINDING_SCOPE",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        construction_profile = (
            self.config.execution_profile_version in gateway_construction.PROFILES
        )
        expected_version = (
            gateway_carrier.COMMAND
            if self.config.execution_profile_version == gateway_carrier.PROFILE
            else gateway_construction.FULL_COMMAND
            if self.config.execution_profile_version in gateway_construction.FULL_PROFILES
            else gateway_construction.COMMAND
            if construction_profile
            else (
                gateway_manipulation.COMMAND
                if command.request.WhichOneof("operation") in {"pickup", "place"}
                else "engram.swarm-demo/command.v1"
            )
        )
        require(command.schema_version == expected_version, "COMMAND_PROFILE_VERSION")
        if construction_profile and current:
            gateway_construction.check_authority(
                self, command, rule, require, advancement=advancement
            )
        lease = command.lease
        if self.config.execution_profile_version in {
            gateway_manipulation.MIXED_PROFILE,
            gateway_construction.PROFILE,
            gateway_construction.FULL_PROFILE,
            gateway_carrier.PROFILE,
        }:
            require(
                lease.duration_ns
                <= (
                    rule.binding.service.max_wall_duration_ns
                    if command.request.WhichOneof("operation") == "battery_exchange"
                    else gateway_construction.qualification(
                        rule.binding, command.robot_id
                    ).max_wall_duration_ns
                    if self.config.execution_profile_version in gateway_construction.FULL_PROFILES
                    and command.request.WhichOneof("operation") in gateway_construction.MANIPULATION
                    else 60_000_000_000
                    if command.request.WhichOneof("operation")
                    in gateway_construction.MANIPULATION | {"inspect"}
                    else 30_000_000_000
                    if self.config.execution_profile_version in gateway_construction.FULL_PROFILES
                    and command.request.WhichOneof("operation") in {"navigate", "park"}
                    else 10_000_000_000
                ),
                "MIXED_OPERATION_LEASE_BOUND",
            )
        require(
            lease.gateway_boot_id == self.boot_id
            and (not current or lease.coordinator_generation == self.generation.current)
            and lease.policy_epoch == self.config.policy_epoch
            and (construction_profile or lease.assignment_fence == robot.assignment_fence),
            "STALE_AUTHORITY",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        require(
            list(lease.resources) == list(rule.resources),
            "RESOURCE_SCOPE",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        require(
            command.max_duration_ticks <= rule.binding.max_duration_ticks
            and command.max_speed_m_s <= rule.binding.max_speed_m_s,
            "COMMAND_BOUND",
            wire.ERROR_CODE_CAPABILITY_MISMATCH,
        )
        require(
            lease.duration_ns <= self.config.max_lease_duration_ns,
            "LEASE_BOUND",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        if current:
            now = self.clock()
            require(
                now < lease.expires_monotonic_ns <= now + lease.duration_ns,
                "LEASE_EXPIRED_OR_EXTENDED",
                wire.ERROR_CODE_SCOPE_DENIED,
            )
        return command

    def grant(self, command, request_id, actor):
        encoded = canonical(command)
        previous = self.grants.get(command.execution_id)
        same_request = next((r for r in self.grants.values() if r.request_id == request_id), None)
        for old in (previous, same_request):
            if old is not None:
                require(
                    encoded == canonical(old.command) and actor == old.actor_id,
                    "GRANT_IDENTITY_CHANGED",
                    wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
                )
                self.checked_command(command, current=False)
                return wire.GatewayReply(grant=old.command)
        command = self.checked_command(command, advancement=True)
        require(len(self.grants) < 4096, "JOURNAL_CAPACITY", wire.ERROR_CODE_RATE_LIMITED)
        require(
            all(r.command.lease.lease_id != command.lease.lease_id for r in self.grants.values()),
            "LEASE_IDENTITY_CHANGED",
            wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
        )
        for old in self.grants.values():
            if not set(command.lease.resources) & set(old.command.lease.resources):
                continue
            if old.accepted:
                self.check_retained_cut(old)
            active = old.accepted and old.report.phase not in TERMINAL
            reserved = (
                not old.accepted
                and not old.revoked
                and old.command.lease.expires_monotonic_ns > self.clock()
            )
            require(
                not (active or reserved),
                "RESOURCE_BUSY",
                wire.ERROR_CODE_RESOURCE_BUSY,
            )
        with self.db:
            self.db.execute(
                "INSERT INTO grants VALUES (?,?,?,?,?,?,0)",
                (command.execution_id, command.lease.lease_id, request_id, encoded, actor, ""),
            )
        self.grants[command.execution_id] = GrantRecord(command, request_id, actor)
        return wire.GatewayReply(grant=command)

    def execute(self, command):
        decode_command_wire(canonical(command))
        record = self.grants.get(command.execution_id)
        require(record is not None, "GRANT_REQUIRED", wire.ERROR_CODE_SCOPE_DENIED)
        require(
            canonical(record.command) == canonical(command),
            "EXECUTION_PAYLOAD_CHANGED",
            wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
        )
        if record.accepted:
            return self.history([record])
        self.checked_command(command)
        require(not record.revoked, "LEASE_REVOKED", wire.ERROR_CODE_SCOPE_DENIED)
        # Acceptance is fsynced before controls. An accepted uncertain execution
        # is never submitted again, including if a reply is lost.
        with self.db:
            self.db.execute(
                "UPDATE grants SET accepted=1 WHERE execution=?", (command.execution_id,)
            )
            report = self.publish(record, "ACCEPTED", self.world.tick)
        record.accepted = True
        record.native_accepted_tick = self.world.tick
        if self.clock() >= command.lease.expires_monotonic_ns:
            report = self.publish(record, "FAILED", self.world.tick, "LEASE_EXPIRED_BEFORE_CONTROL")
        else:
            kind = command.request.WhichOneof("operation")
            try:
                if kind == "inspect":
                    pass  # Read-only sensing; canonical verification decides the effect.
                elif kind == "battery_exchange":
                    gateway_service.submit(self, command)
                elif kind in {"cooperative_pickup", "cooperative_place", "loaded_transport"}:
                    gateway_construction.submit(self, command)
                elif kind in {"pickup", "place"}:
                    from engram_swarm.controllers.manipulation import ManipulationCommand

                    q = self.skills[command.binding_sha256].binding.manipulation
                    self.world.submit_mechanism(
                        ManipulationCommand(
                            str(UUID(bytes=command.execution_id)),
                            q.robot_name,
                            kind,
                            q.part_name,
                            q.grasp_index,
                            q.destination_name or None,
                            command.max_duration_ticks,
                            tuple(q.additional_mate_names),
                        )
                    )
                elif kind == "lift":
                    from engram_swarm.controllers.manipulation import LiftCommand

                    self.world.submit_mechanism(
                        LiftCommand(
                            str(UUID(bytes=command.execution_id)),
                            self.robots[command.robot_id].robot_name,
                            LIFT_TARGETS[command.request.lift.target_name],
                            command.max_duration_ticks,
                        )
                    )
                else:
                    zone = (
                        command.request.navigate.destination_zone
                        if kind == "navigate"
                        else command.request.park.parking_zone
                    )
                    self.world.submit(
                        MotionCommand(
                            str(UUID(bytes=command.execution_id)),
                            self.robots[command.robot_id].robot_name,
                            "park"
                            if kind == "navigate"
                            and self.config.execution_profile_version
                            == gateway_construction.FULL_PROFILE
                            else kind,
                            zone,
                            command.max_duration_ticks,
                            command.max_speed_m_s,
                        )
                    )
                record.submitted = True
            except PhysicsError:
                report = self.publish(
                    record, "UNKNOWN", self.world.tick, "NATIVE_SUBMISSION_UNCERTAIN"
                )
        return self.reports([report])

    def execution(self, execution_id):
        _uuid(execution_id)
        record = self.grants.get(execution_id)
        require(
            record is not None and record.accepted,
            "EXECUTION_NOT_ACCEPTED",
            wire.ERROR_CODE_UNKNOWN_EFFECT,
        )
        return record

    @staticmethod
    def reports(reports):
        return wire.GatewayReply(reports=wire.GatewayReports(reports=reports))

    def check_retained_cut(self, record):
        if record.report.phase in TERMINAL:
            try:
                read_cut(self.checkpoints, record.report.effect_checkpoint_sha256)
            except OSError:
                require(not self.frozen, "CHECKPOINT_UNAVAILABLE", wire.ERROR_CODE_UNKNOWN_EFFECT)
                self.dispatch_fault = True
                self.publish(record, "UNKNOWN", record.report.time.tick, "CHECKPOINT_UNAVAILABLE")

    def history(self, records):
        for record in records:
            self.check_retained_cut(record)
        ids = [record.command.execution_id for record in records]
        # A command has only a bounded monotone phase history. Never truncate a
        # required STARTED report silently or invent a new execution on overflow.
        query = (
            "SELECT bytes FROM reports WHERE execution IN ("
            + ",".join("?" for _ in ids)
            + ") ORDER BY cursor LIMIT 513"
        )
        rows = self.db.execute(query, ids).fetchall()
        require(
            len(rows) <= 512 and all(row[0] for row in rows),
            "REPORT_HISTORY_UNAVAILABLE",
            wire.ERROR_CODE_EVIDENCE_UNAVAILABLE,
        )
        result = self.reports([wire.AdapterReport.FromString(row[0]) for row in rows])
        require(
            len(canonical(result)) <= 1_000_000,
            "REPORT_HISTORY_UNAVAILABLE",
            wire.ERROR_CODE_EVIDENCE_UNAVAILABLE,
        )
        return result

    def terminal_cut(self, report):
        if self.continuation_cuts:
            from .gateway_continuation import encode

            cut = encode(self, report)
            if self.checkpoint_bytes + len(cut) > 512 * 1024 * 1024:
                raise OSError("CHECKPOINT_CAPACITY")
            digest = atomic_cas(self.checkpoints, cut, ".bin", MAX_CUT_BYTES)
            self.checkpoint_bytes += len(cut)
            return digest
        encoded_config = canonical(self.config)
        commands = []
        for identifier, record in sorted(self.grants.items()):
            encoded = canonical(record.command)
            commands.append(
                {
                    "execution_id": str(UUID(bytes=identifier)),
                    "command_sha256": hashlib.sha256(encoded).hexdigest(),
                    "command_protobuf_base64": base64.b64encode(encoded).decode(),
                    "grant_request_id": str(UUID(bytes=record.request_id)),
                    "grant_actor_id": str(UUID(bytes=record.actor_id)),
                    "accepted": record.accepted,
                    "submitted": record.submitted,
                    "native_accepted_tick": record.native_accepted_tick,
                    "revoked": record.revoked,
                    "uncertain": record.uncertain,
                    "stop_reason": record.stop_reason,
                    "last_report_protobuf_base64": base64.b64encode(
                        canonical(record.report)
                    ).decode()
                    if record.report
                    else None,
                }
            )
        gateway = {
            "boot_id": str(UUID(bytes=self.boot_id)),
            "configuration_sha256": self.configuration_sha256.hex(),
            "configuration_protobuf_base64": base64.b64encode(encoded_config).decode(),
            "commands": commands,
            "coordinator_authority": self.generation.snapshot(),
            "prior_report_cursor": report.report_cursor - 1,
            "terminal_report_cursor": report.report_cursor,
            "terminal_report_preimage_base64": base64.b64encode(canonical(report)).decode(),
            "unaccepted_network_requests": "NOT_EFFECTFUL_NOT_RESUMABLE",
            "restore_support": "EXPORT_ONLY_NO_RUNTIME_RESTORE",
            "wire_descriptor_sha256": hashlib.sha256(wire.DESCRIPTOR.serialized_pb).hexdigest(),
        }
        cut = encode_cut(
            self.world.checkpoint_state(),
            gateway,
            self.implementation,
            compressed=self.config.execution_profile_version in gateway_construction.FULL_PROFILES,
        )
        if self.checkpoint_bytes + len(cut) > 512 * 1024 * 1024:
            raise OSError("CHECKPOINT_CAPACITY")
        digest = atomic_cas(self.checkpoints, cut, ".bin", MAX_CUT_BYTES)
        self.checkpoint_bytes += len(cut)
        return digest

    def publish(self, record, phase, tick, reason=""):
        # Actual report-production observations, never derived from native ticks.
        produced_at_ns = time.time_ns()
        produced_monotonic_ns = self.clock()
        with self.db:
            cursor = self.db.execute(
                "INSERT INTO reports(execution) VALUES (?)", (record.command.execution_id,)
            ).lastrowid
            terminal = getattr(wire, "ADAPTER_PHASE_" + phase) in TERMINAL
            if terminal and self.world is not None:
                tick = self.world.tick  # Exact cut tick, not an earlier controller transition.
            report = wire.AdapterReport(
                schema_version="engram.swarm-demo/adapter-report.v1",
                execution_id=record.command.execution_id,
                gateway_boot_id=self.boot_id,
                time=self.simulation_time(tick) if self.world is not None else record.report.time,
                report_cursor=cursor,
                phase=getattr(wire, "ADAPTER_PHASE_" + phase),
                produced_monotonic_ns=produced_monotonic_ns,
            )
            report.produced_at.FromNanoseconds(produced_at_ns)
            if reason:
                report.error.CopyFrom(
                    wire.Error(
                        code=wire.ERROR_CODE_UNKNOWN_EFFECT,
                        correlation_id=uuid7().bytes,
                        reason=reason,
                    )
                )
            if terminal:
                try:
                    report.effect_checkpoint_sha256 = self.terminal_cut(report)
                except (OSError, ValueError, PhysicsError):
                    self.dispatch_fault = True
                    report.phase = wire.ADAPTER_PHASE_UNKNOWN
                    report.ClearField("effect_checkpoint_sha256")
                    report.error.CopyFrom(
                        wire.Error(
                            code=wire.ERROR_CODE_UNKNOWN_EFFECT,
                            correlation_id=uuid7().bytes,
                            reason="CHECKPOINT_UNAVAILABLE",
                        )
                    )
            self.db.execute(
                "UPDATE reports SET bytes=? WHERE cursor=?", (canonical(report), cursor)
            )
        record.report = report
        if report.phase == wire.ADAPTER_PHASE_UNKNOWN:
            record.uncertain = True
        return report

    def native_status(self, record, *, cancel=False):
        execution = str(UUID(bytes=record.command.execution_id))
        kind = record.command.request.WhichOneof("operation")
        if kind == "battery_exchange":
            return gateway_service.status(self, record, cancel=cancel)
        if kind == "inspect":
            return gateway_inspection.status(self, record, cancel=cancel)
        if kind == "loaded_transport":
            return (
                self.world.cancel_transport(execution)
                if cancel
                else self.world.transport_status(execution)
            )
        if kind in {"lift", "pickup", "place", "cooperative_pickup", "cooperative_place"}:
            status = (
                self.world.cancel_mechanism(execution)
                if cancel
                else self.world.mechanism_status(execution)
            )
            if kind in {"pickup", "place", "cooperative_pickup", "cooperative_place"}:
                phase = status.phase
                if phase in {"HELD", "PLACED"}:
                    phase = "COMPLETED"
                elif phase.startswith("STOP_"):
                    phase = "STOP_REQUESTED"
                elif phase not in {"ACCEPTED", "STARTED", "STOPPED", "UNKNOWN", "FAILED"}:
                    phase = "STARTED"
                status = replace(status, phase=phase)
            return status
        return self.world.cancel(execution) if cancel else self.world.command_status(execution)

    def cancel(self, record, reason=""):
        if (
            record.submitted
            and record.report.phase not in TERMINAL
            and record.report.phase != wire.ADAPTER_PHASE_UNKNOWN
        ):
            status = self.native_status(record, cancel=True)
            record.stop_reason = reason
            if record.report.phase != getattr(wire, "ADAPTER_PHASE_" + status.phase):
                return self.publish(record, status.phase, status.updated_tick, reason)
        return record.report

    def expire(self):
        for record in self.grants.values():
            if (
                record.accepted
                and record.submitted
                and record.report.phase not in TERMINAL
                and record.report.phase != wire.ADAPTER_PHASE_STOP_REQUESTED
                and self.clock() >= record.command.lease.expires_monotonic_ns
            ):
                self.cancel(record, "LEASE_EXPIRED")

    def refresh(self):
        for record in self.grants.values():
            if record.submitted and not record.uncertain:
                status = self.native_status(record)
                if record.report.phase != getattr(wire, "ADAPTER_PHASE_" + status.phase):
                    reason = record.stop_reason or (
                        status.reason if status.reason != "CANCELLED" else ""
                    )
                    self.publish(record, status.phase, status.updated_tick, reason)

    def simulation_time(self, tick):
        return wire.SimulationTime(
            run_id=self.config.scope.run_id,
            epoch=self.config.run_epoch,
            tick=tick,
            dt_numerator=self.world.profile.dt_numerator,
            dt_denominator=self.world.profile.dt_denominator,
        )

    @staticmethod
    def pose(value):
        x, y, z, w = value.quaternion_xyzw
        return wire.Pose(x_m=value.x_m, y_m=value.y_m, z_m=value.z_m, qx=x, qy=y, qz=z, qw=w)

    def observe(self, request):
        require(
            1 <= len(request.robot_ids) <= 7
            and len(set(request.robot_ids)) == len(request.robot_ids)
        )
        require(
            all(robot in self.robots for robot in request.robot_ids),
            "ROBOT_SCOPE",
            wire.ERROR_CODE_SCOPE_DENIED,
        )
        observed = []
        for robot_id in request.robot_ids:
            sample = self.world.observe(self.robots[robot_id].robot_name)
            common = dict(
                schema_version="engram.swarm-demo/observation.v1",
                scope=self.config.scope,
                robot_id=robot_id,
                sample_time=self.simulation_time(sample.tick),
                source_profile_sha256=bytes.fromhex(sample.source_profile_sha256),
                available=True,
                valid_for_ticks=50,
                evidence_class="SIMULATED",
            )
            if sample.execution_id:
                common["execution_id"] = UUID(sample.execution_id).bytes
            observed.append(
                wire.RobotObservation(
                    **common,
                    observation_id=uuid7().bytes,
                    sensor_name=f"{sample.robot_name}.odometry",
                    odometry=wire.Odometry(
                        pose=self.pose(sample.pose),
                        speed_m_s=sample.speed_m_s,
                        position_uncertainty_m=0,
                        yaw_rate_rad_s=sample.yaw_rate_rad_s,
                    ),
                )
            )
            if self.config.mechanisms_profile_sha256 and sample.robot_name in {"C1", "C2", "C3"}:
                measured = self.world.mechanism_observation(sample.robot_name)
                joint_common = dict(common)
                joint_common.pop("execution_id", None)
                joint_common["source_profile_sha256"] = self.config.mechanisms_profile_sha256
                if (
                    self.config.execution_profile_version in gateway_construction.FULL_PROFILES
                    or any(
                        r.binding.robot_id == robot_id and r.binding.HasField("lift")
                        for r in self.config.skills
                    )
                ):
                    joint_common["schema_version"] = "engram.swarm-demo/observation.v2"
                candidates = [
                    r
                    for r in self.grants.values()
                    if r.submitted
                    and r.command.robot_id == robot_id
                    and r.command.request.WhichOneof("operation") == "lift"
                ]
                if candidates:
                    joint_common["execution_id"] = candidates[-1].command.execution_id
                observed.append(
                    wire.RobotObservation(
                        **joint_common,
                        observation_id=uuid7().bytes,
                        sensor_name=f"{sample.robot_name}.lift.joints",
                        joints=wire.JointReadings(
                            joint_names=[f"{sample.robot_name}.lift.z"],
                            positions=measured.joint_positions,
                            velocities=measured.joint_velocities,
                            efforts=measured.actuator_efforts,
                        ),
                    )
                )
            manipulation = gateway_manipulation.observation(self, robot_id, common)
            if manipulation is not None:
                observed.append(manipulation)
            service = gateway_service.observation(self, robot_id, common)
            if service is not None:
                observed.append(service)
            carrier = gateway_carrier.observation(self, robot_id, common)
            if carrier is not None:
                observed.append(carrier)
            inspection = gateway_inspection.observation(self, robot_id, common)
            if inspection is not None:
                observed.append(inspection)
            for reading in sample.proximity:
                observed.append(
                    wire.RobotObservation(
                        **common,
                        observation_id=uuid7().bytes,
                        sensor_name=reading.frame_name,
                        proximity=wire.Proximity(
                            range_m=reading.range_m,
                            max_range_m=reading.max_range_m,
                            frame_name=reading.frame_name,
                        ),
                    )
                )
        preimages = [canonical(sample) for sample in observed]
        require(
            self.evidence_bytes + sum(map(len, preimages)) <= 128 * 1024 * 1024,
            "EVIDENCE_CAPACITY",
            wire.ERROR_CODE_EVIDENCE_UNAVAILABLE,
        )
        for sample, preimage in zip(observed, preimages):
            try:
                sample.evidence_sha256 = atomic_cas(
                    self.evidence, preimage, ".pb", MAX_EVIDENCE_BYTES
                )
            except OSError:
                raise Denied(wire.ERROR_CODE_EVIDENCE_UNAVAILABLE, "EVIDENCE_UNAVAILABLE") from None
            self.evidence_bytes += len(preimage)
        return wire.GatewayReply(observations=wire.GatewayObservations(observations=observed))
