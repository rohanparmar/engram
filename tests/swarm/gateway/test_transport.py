"""Actual local process tests; no mock world, socket, journal or native engine."""

from __future__ import annotations

import base64
import hashlib
import json
import os
from pathlib import Path
import secrets
import socket
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import skill_ir_pb2
from engram_swarm.sim.transport import GatewayClient, GatewayError, uuid7
from engram_swarm.sim.gateway_wire import authenticated_bytes


def latest_reports(reports):
    return list({report.execution_id: report for report in reports}.values())


class NativeHost:
    def __init__(self, directory: str, *, actor_ids=None, native_args=()):
        self.directory = Path(directory).resolve()
        self.keys = {
            role: secrets.token_bytes(32) for role in ("operator", "driver", "presentation")
        }
        self.actor_ids = actor_ids or {role: uuid7() for role in self.keys}
        bootstrap = {
            "schema_version": "engram.swarm-demo/gateway-bootstrap.v1",
            "private_dir": str(self.directory),
            "credentials": [
                {
                    "name": role,
                    "role": role.upper(),
                    "actor_id": str(self.actor_ids[role]),
                    "secret_hex": key.hex(),
                }
                for role, key in self.keys.items()
            ],
        }
        read_fd, write_fd = os.pipe()
        root = Path(__file__).resolve().parents[3]
        environment = dict(os.environ)
        environment["PYTHONPATH"] = os.pathsep.join(
            [str(root), str(root / "python"), str(root / "gen/python")]
            + ([environment["PYTHONPATH"]] if environment.get("PYTHONPATH") else [])
        )
        self.process = subprocess.Popen(
            [
                sys.executable,
                "-B",
                "-m",
                "engram_swarm.sim.transport",
                "--bootstrap-fd",
                str(read_fd),
                *native_args,
            ],
            env=environment,
            pass_fds=(read_fd,),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        os.close(read_fd)
        with os.fdopen(write_fd, "wb") as stream:
            stream.write(json.dumps(bootstrap).encode())
        deadline = time.monotonic() + 15
        while not (self.directory / "gateway.sock").exists():
            if self.process.poll() is not None:
                stdout, stderr = self.process.communicate()
                raise AssertionError(
                    f"host exited {self.process.returncode}: {stdout!r} {stderr!r}"
                )
            if time.monotonic() > deadline:
                self.stop()
                raise AssertionError("host socket readiness timed out")
            time.sleep(0.02)

    def client(self, role="operator"):
        return GatewayClient(self.directory / "gateway.sock", role, self.keys[role])

    def configuration(self):
        robots = {name: uuid7().bytes for name in ("C1", "C2", "C3", "A1", "L1", "I1", "S1")}
        scope = wire.Scope(
            tenant_id=uuid7().bytes,
            site_id=uuid7().bytes,
            mission_id=uuid7().bytes,
            run_id=uuid7().bytes,
            purpose="transport-qualification",
        )
        scene = (Path(__file__).parent / "static-scene.xml").read_bytes()
        config = wire.GatewayInitialize(
            scope=scope,
            run_epoch=1,
            scene_sha256=hashlib.sha256(b"DECLARED-TRANSPORT-TEST").digest(),
            source_profile_sha256=bytes.fromhex(
                "652557cecd867388de21a7b643735a9b4299c20373e9b873630c3af5690a3973"
            ),
            model_sha256=bytes.fromhex(
                "b894a2a0c27683aa1d3901853e2a1ce75a38b5a16f2737ca49d9a05eb963f5f9"
            ),
            static_scene_sha256=hashlib.sha256(scene).digest(),
            static_scene_mjcf=scene,
            coordinator_generation=1,
            policy_epoch=1,
            max_lease_duration_ns=60_000_000_000,
        )
        for name, robot_id in robots.items():
            config.robots.add(robot_id=robot_id, robot_name=name, assignment_fence=1)
        for name, y in (("C1", -2.0), ("C2", 0.0)):
            task, zone = f"move-{name.lower()}", f"work-{name.lower()}"
            procedure = skill_ir_pb2.ProcedureVersion(
                procedure_id=uuid7().bytes, version="1", goal="Transport fixture motion"
            )
            binding = wire.SimulationSkillBinding(
                task_name=task,
                robot_id=robots[name],
                request=wire.SkillRequest(navigate=wire.Navigate(destination_zone=zone)),
                procedure=procedure,
                procedure_sha256=hashlib.sha256(
                    procedure.SerializeToString(deterministic=True)
                ).digest(),
                binding_sha256=hashlib.sha256(f"declared-test-binding:{name}".encode()).digest(),
                manifest_version="transport-test.v1",
                manifest_activation_generation=1,
                manifest_sha256=hashlib.sha256(f"declared-test-manifest:{name}".encode()).digest(),
                max_duration_ticks=10_000,
                max_speed_m_s=0.4,
                target_pose=wire.Pose(x_m=1, y_m=y, qw=1),
            )
            resources = sorted(
                [f"task.{task}", f"robot.{UUID(bytes=robots[name])}", f"zone.{zone}"]
            )
            config.skills.add(binding=binding, resources=resources)
        self.config, self.robots = config, robots
        return config

    def command(self, name, boot_id, duration_ns=8_000_000_000):
        rule = next(
            rule for rule in self.config.skills if rule.binding.robot_id == self.robots[name]
        )
        with self.client() as clock_client:
            now = clock_client.hello.gateway_monotonic_ns
        return wire.SkillCommand(
            schema_version="engram.swarm-demo/command.v1",
            scope=self.config.scope,
            execution_id=uuid7().bytes,
            decision_id=uuid7().bytes,
            robot_id=self.robots[name],
            run_epoch=1,
            scene_sha256=self.config.scene_sha256,
            binding_sha256=rule.binding.binding_sha256,
            intent_sha256=hashlib.sha256(b"declared-test-intent").digest(),
            lease=wire.Lease(
                lease_id=uuid7().bytes,
                gateway_boot_id=boot_id,
                coordinator_generation=1,
                assignment_fence=1,
                policy_epoch=1,
                expires_monotonic_ns=now + duration_ns,
                duration_ns=duration_ns,
                resources=rule.resources,
            ),
            request=rule.binding.request,
            max_duration_ticks=rule.binding.max_duration_ticks,
            max_speed_m_s=rule.binding.max_speed_m_s,
            evidence_class="SIMULATED",
        )

    def stop(self):
        if self.process.poll() is None:
            self.process.terminate()
        stdout, stderr = self.process.communicate(timeout=10)
        if stdout or stderr:
            raise AssertionError(f"host unexpected output: {stdout!r} {stderr!r}")


class NativeGatewayTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="swarm-gw-", dir="/tmp")
        self.host = NativeHost(self.temp.name)

    def tearDown(self):
        self.host.stop()
        self.temp.cleanup()

    def test_current_status_matches_native_sample_and_is_absent_without_a_world(self):
        config = self.host.configuration()
        observe = wire.GatewayObserve(robot_ids=[self.host.robots["C1"]])
        with (
            self.host.client() as owner,
            self.host.client("driver") as driver,
            self.host.client("presentation") as viewer,
        ):
            self.assertFalse(owner.hello.HasField("status"))
            self.assertFalse(driver.hello.HasField("status"))
            unavailable = driver.request("observe", observe)
            self.assertEqual(unavailable.error.reason, "INITIALIZE_REQUIRED")
            self.assertFalse(unavailable.HasField("status"))
            ready = owner.request("initialize", config)
            self.assertTrue(ready.HasField("status"))
            self.assertEqual(ready.status.configuration_sha256, ready.ready.configuration_sha256)
            self.assertFalse(ready.status.dispatch_fault)
            self.assertEqual(ready.status.time.run_id, config.scope.run_id)
            self.assertEqual(ready.status.time.epoch, config.run_epoch)
            self.assertEqual(ready.status.time.tick, 0)
            self.assertEqual(ready.status.time.dt_numerator, 1)
            self.assertEqual(ready.status.time.dt_denominator, 500)
            self.assertGreater(ready.gateway_monotonic_ns, owner.hello.gateway_monotonic_ns)

            first = driver.request("observe", observe)
            time.sleep(0.1)
            later = driver.request("observe", observe)
            for reply in (first, later):
                self.assertEqual(
                    reply.status.configuration_sha256, ready.status.configuration_sha256
                )
                self.assertFalse(reply.status.dispatch_fault)
                for sample in reply.observations.observations:
                    self.assertEqual(reply.status.time, sample.sample_time)
            self.assertGreater(later.gateway_monotonic_ns, first.gateway_monotonic_ns)
            self.assertGreater(later.status.time.tick, first.status.time.tick)
            shown = viewer.request("presentation", wire.GatewayPresentation())
            self.assertEqual(shown.status.time, shown.presentation.time)
            self.assertGreaterEqual(shown.status.time.tick, later.status.time.tick)
            denied = driver.request("observe", wire.GatewayObserve(robot_ids=[uuid7().bytes]))
            self.assertEqual(denied.WhichOneof("result"), "error")
            self.assertTrue(denied.HasField("status"))
            self.assertFalse(denied.status.dispatch_fault)
            self.assertEqual(denied.status.time.run_id, config.scope.run_id)
            self.assertGreaterEqual(denied.status.time.tick, shown.status.time.tick)
            with self.host.client() as fresh:
                self.assertEqual(fresh.boot_id, owner.boot_id)
                self.assertTrue(fresh.hello.hello.initialized)
                self.assertFalse(fresh.hello.HasField("status"))

    def test_initialized_native_world_advances_without_network_and_separates_presentation(self):
        config = self.host.configuration()
        with (
            self.host.client() as owner,
            self.host.client("driver") as driver,
            self.host.client("presentation") as viewer,
        ):
            ready = owner.request("initialize", config)
            self.assertEqual(ready.WhichOneof("result"), "ready")
            self.assertEqual(
                ready.ready.configuration_sha256,
                hashlib.sha256(config.SerializeToString(deterministic=True)).digest(),
            )
            observe = wire.GatewayObserve(robot_ids=[self.host.robots["C1"]])
            before = driver.request("observe", observe)
            self.assertEqual(before.WhichOneof("result"), "observations")
            self.assertEqual(len(before.observations.observations), 4)
            time.sleep(0.16)
            after = driver.request("observe", observe)
            first, later = before.observations.observations[0], after.observations.observations[0]
            self.assertGreaterEqual(later.sample_time.tick - first.sample_time.tick, 40)
            self.assertEqual(later.sample_time.run_id, config.scope.run_id)
            self.assertEqual(later.source_profile_sha256, config.source_profile_sha256)
            self.assertEqual(later.execution_id, b"")
            self.assertEqual(later.sample_time.dt_denominator, 500)
            self.assertEqual(
                driver.request("presentation", wire.GatewayPresentation()).error.code,
                wire.ERROR_CODE_SCOPE_DENIED,
            )
            shown = viewer.request("presentation", wire.GatewayPresentation()).presentation
            self.assertEqual(len(shown.bodies), 21)
            self.assertEqual(shown.time.run_id, later.sample_time.run_id)
            self.assertGreaterEqual(shown.time.tick, later.sample_time.tick)
            again = owner.request("initialize", config)
            self.assertEqual(again.ready, ready.ready)
            latest = driver.request("observe", observe).observations.observations[0]
            self.assertGreaterEqual(latest.sample_time.tick, shown.time.tick)
            self.assertEqual(
                viewer.request("observe", observe).error.code, wire.ERROR_CODE_SCOPE_DENIED
            )
            evidence = self.host.directory / "evidence" / (later.evidence_sha256.hex() + ".pb")
            self.assertEqual(hashlib.sha256(evidence.read_bytes()).digest(), later.evidence_sha256)
            preimage = wire.RobotObservation.FromString(evidence.read_bytes())
            self.assertEqual(preimage.odometry, later.odometry)
            self.assertEqual(preimage.evidence_sha256, b"")

    def test_two_original_commands_move_in_one_world_and_cancel_after_measured_stop(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            self.assertEqual(
                owner.request("initialize", self.host.configuration()).WhichOneof("result"), "ready"
            )
            commands = [self.host.command(name, owner.boot_id) for name in ("C1", "C2")]
            observed = wire.GatewayObserve(robot_ids=[c.robot_id for c in commands])
            start = driver.request("observe", observed).observations.observations
            for command in commands:
                grant = owner.request("grant", wire.GatewayGrant(command=command))
                self.assertEqual(grant.WhichOneof("result"), "grant")
                self.assertEqual(grant.grant, command)
                accepted = driver.request("execute", command).reports.reports[-1]
                self.assertEqual(accepted.phase, wire.ADAPTER_PHASE_ACCEPTED)
                self.assertEqual(accepted.execution_id, command.execution_id)
            time.sleep(1.4)
            moving = driver.request("observe", observed).observations.observations
            odometry = [o for o in moving if o.WhichOneof("reading") == "odometry"]
            self.assertEqual(len({o.sample_time.tick for o in moving}), 1)
            for sample, original, command in zip(odometry, [start[0], start[4]], commands):
                self.assertGreater(sample.odometry.pose.x_m - original.odometry.pose.x_m, 0.2)
                self.assertGreater(sample.odometry.speed_m_s, 0.15)
                self.assertEqual(sample.execution_id, command.execution_id)
            active = driver.request(
                "reconcile", wire.GatewayReconcile(execution_ids=[c.execution_id for c in commands])
            )
            self.assertEqual(
                [r.phase for r in latest_reports(active.reports.reports)],
                [wire.ADAPTER_PHASE_STARTED] * 2,
            )
            for command in commands:
                cancelled = driver.request(
                    "cancel", wire.GatewayCancel(execution_id=command.execution_id)
                )
                self.assertEqual(
                    cancelled.reports.reports[-1].phase, wire.ADAPTER_PHASE_STOP_REQUESTED
                )
            deadline = time.monotonic() + 4
            while True:
                reports = driver.request(
                    "reconcile",
                    wire.GatewayReconcile(execution_ids=[c.execution_id for c in commands]),
                ).reports.reports
                reports = latest_reports(reports)
                if all(r.phase == wire.ADAPTER_PHASE_STOPPED for r in reports):
                    break
                self.assertLess(time.monotonic(), deadline)
                time.sleep(0.04)
            stopped = driver.request("observe", observed).observations.observations
            self.assertTrue(
                all(o.odometry.speed_m_s <= 0.025 for o in stopped if o.HasField("odometry"))
            )
            self.assertEqual([r.execution_id for r in reports], [c.execution_id for c in commands])
            self.assertEqual(len({r.gateway_boot_id for r in reports}), 1)
            history = driver.request(
                "reconcile",
                wire.GatewayReconcile(execution_ids=[c.execution_id for c in commands]),
            ).reports.reports
            self.assertEqual(len(history), 8)
            for previous, current in zip(history, history[1:]):
                self.assertLess(previous.report_cursor, current.report_cursor)
                self.assertLess(previous.produced_monotonic_ns, current.produced_monotonic_ns)
                self.assertLessEqual(
                    previous.produced_at.ToNanoseconds(), current.produced_at.ToNanoseconds()
                )

    def test_operator_revokes_active_and_pending_leases_before_further_control(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            owner.request("initialize", self.host.configuration())
            first, pending = [self.host.command(name, owner.boot_id) for name in ("C1", "C2")]
            for command in (first, pending):
                self.assertEqual(
                    owner.request("grant", wire.GatewayGrant(command=command)).grant, command
                )
            self.assertEqual(
                driver.request("execute", first).reports.reports[-1].phase,
                wire.ADAPTER_PHASE_ACCEPTED,
            )
            time.sleep(0.7)
            revoke = wire.GatewayRevoke(
                lease_ids=[first.lease.lease_id, pending.lease.lease_id], reason="AUTHORITY_REVOKED"
            )
            self.assertEqual(
                driver.request("revoke", revoke).error.code, wire.ERROR_CODE_SCOPE_DENIED
            )
            result = owner.request("revoke", revoke)
            self.assertEqual(result.WhichOneof("result"), "reports")
            self.assertEqual(
                [r.phase for r in result.reports.reports], [wire.ADAPTER_PHASE_STOP_REQUESTED]
            )
            self.assertEqual(
                driver.request("execute", pending).error.code, wire.ERROR_CODE_SCOPE_DENIED
            )
            self.assertEqual(
                driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[pending.execution_id])
                ).error.code,
                wire.ERROR_CODE_UNKNOWN_EFFECT,
            )
            deadline = time.monotonic() + 3
            while True:
                report = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[first.execution_id])
                ).reports.reports[-1]
                if report.phase == wire.ADAPTER_PHASE_STOPPED:
                    break
                self.assertLess(time.monotonic(), deadline)
                time.sleep(0.04)
            self.assertEqual(report.error.reason, "LEASE_REVOKED")
            replay = owner.request("revoke", revoke).reports.reports[-1]
            self.assertEqual(replay.report_cursor, report.report_cursor)
            observed = driver.request(
                "observe", wire.GatewayObserve(robot_ids=[pending.robot_id])
            ).observations.observations[0]
            self.assertEqual(observed.execution_id, b"")
            self.assertLess(abs(observed.odometry.pose.x_m + 3.0), 0.001)
            self.assertLess(observed.odometry.speed_m_s, 0.025)

    def test_response_loss_reconciles_original_identity_without_duplicate_control(self):
        with self.host.client() as owner:
            owner.request("initialize", self.host.configuration())
            command = self.host.command("C1", owner.boot_id)
            request_id = uuid7().bytes
            original = owner.request(
                "grant", wire.GatewayGrant(command=command), request_id=request_id
            )
            driver = self.host.client("driver")
            frame = driver.frame("execute", command)
            driver.socket.sendall(authenticated_bytes(frame, self.host.keys["driver"]))
            driver.close()  # Deliberately never read the accepted response.
            time.sleep(0.25)
            with self.host.client("driver") as recovered:
                report = recovered.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                ).reports.reports[-1]
                self.assertEqual(report.phase, wire.ADAPTER_PHASE_STARTED)
                retry = recovered.request("execute", command).reports.reports[-1]
                self.assertEqual(retry.report_cursor, report.report_cursor)
                self.assertEqual(retry.execution_id, command.execution_id)
                self.assertEqual(
                    owner.request(
                        "grant", wire.GatewayGrant(command=command), request_id=request_id
                    ).grant,
                    original.grant,
                )
                changed = wire.SkillCommand()
                changed.CopyFrom(command)
                changed.max_speed_m_s /= 2
                self.assertEqual(
                    recovered.request("execute", changed).error.code,
                    wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
                )
                self.assertEqual(
                    owner.request(
                        "grant", wire.GatewayGrant(command=changed), request_id=request_id
                    ).error.code,
                    wire.ERROR_CODE_IDEMPOTENCY_CONFLICT,
                )
                self.assertEqual(
                    recovered.request(
                        "reconcile", wire.GatewayReconcile(execution_ids=[uuid7().bytes])
                    ).error.code,
                    wire.ERROR_CODE_UNKNOWN_EFFECT,
                )
                recovered.request("cancel", wire.GatewayCancel(execution_id=command.execution_id))

    def test_wrong_scope_binding_fence_and_deadline_never_accept_motion(self):
        with (
            self.host.client() as owner,
            self.host.client("driver") as driver,
            self.host.client("presentation") as viewer,
        ):
            config = self.host.configuration()
            wrong_profile = wire.GatewayInitialize()
            wrong_profile.CopyFrom(config)
            wrong_profile.source_profile_sha256 = b"x" * 32
            self.assertEqual(
                owner.request("initialize", wrong_profile).error.code,
                wire.ERROR_CODE_UNSUPPORTED_PROFILE,
            )
            wrong_target = wire.GatewayInitialize()
            wrong_target.CopyFrom(config)
            wrong_target.skills[0].binding.target_pose.x_m += 1
            self.assertEqual(
                owner.request("initialize", wrong_target).error.code,
                wire.ERROR_CODE_UNSUPPORTED_PROFILE,
            )
            self.assertEqual(
                driver.request("initialize", config).error.code, wire.ERROR_CODE_SCOPE_DENIED
            )
            owner.request("initialize", config)
            command = self.host.command("C1", owner.boot_id)
            self.assertEqual(
                driver.request("grant", wire.GatewayGrant(command=command)).error.code,
                wire.ERROR_CODE_SCOPE_DENIED,
            )
            self.assertEqual(
                viewer.request("execute", command).error.code, wire.ERROR_CODE_SCOPE_DENIED
            )
            self.assertEqual(
                driver.request("execute", command).error.code, wire.ERROR_CODE_SCOPE_DENIED
            )
            for field, value in [
                ("run_epoch", 2),
                ("scene_sha256", b"x" * 32),
                ("binding_sha256", b"x" * 32),
                ("robot_id", uuid7().bytes),
            ]:
                bad = wire.SkillCommand()
                bad.CopyFrom(command)
                setattr(bad, field, value)
                self.assertEqual(
                    owner.request("grant", wire.GatewayGrant(command=bad)).error.code,
                    wire.ERROR_CODE_SCOPE_DENIED,
                    field,
                )
            for field, value in [
                ("gateway_boot_id", uuid7().bytes),
                ("assignment_fence", 2),
                ("coordinator_generation", 2),
                ("policy_epoch", 2),
                ("expires_monotonic_ns", command.lease.expires_monotonic_ns + 60_000_000_000),
            ]:
                bad = wire.SkillCommand()
                bad.CopyFrom(command)
                setattr(bad.lease, field, value)
                self.assertEqual(
                    owner.request("grant", wire.GatewayGrant(command=bad)).error.code,
                    wire.ERROR_CODE_SCOPE_DENIED,
                    field,
                )
            bad = wire.SkillCommand()
            bad.CopyFrom(command)
            bad.scope.site_id = uuid7().bytes
            self.assertEqual(
                owner.request("grant", wire.GatewayGrant(command=bad)).error.code,
                wire.ERROR_CODE_SCOPE_DENIED,
            )
            bad.CopyFrom(command)
            bad.lease.resources.append("zone.unapproved")
            bad.lease.resources.sort()
            self.assertEqual(
                owner.request("grant", wire.GatewayGrant(command=bad)).error.code,
                wire.ERROR_CODE_SCOPE_DENIED,
            )
            stale = self.host.command("C1", owner.boot_id, duration_ns=30_000_000)
            time.sleep(0.06)
            self.assertEqual(
                owner.request("grant", wire.GatewayGrant(command=stale)).error.code,
                wire.ERROR_CODE_SCOPE_DENIED,
            )
            reading = driver.request(
                "observe", wire.GatewayObserve(robot_ids=[command.robot_id])
            ).observations.observations[0]
            self.assertEqual(reading.execution_id, b"")
            self.assertLess(abs(reading.odometry.pose.x_m + 3), 0.001)

    def test_malformed_and_replayed_sessions_cannot_block_native_clock(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            owner.request("initialize", self.host.configuration())
            observe = wire.GatewayObserve(robot_ids=[self.host.robots["C1"]])
            tick = driver.request("observe", observe).observations.observations[0].sample_time.tick
            partial = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
            partial.connect(str(self.host.directory / "gateway.sock"))
            partial.sendall(b"\0")
            try:
                time.sleep(0.16)
                self.assertGreater(
                    driver.request("observe", observe)
                    .observations.observations[0]
                    .sample_time.tick,
                    tick + 30,
                )
                for payload in [
                    struct.pack("!I", 0),
                    struct.pack("!I", 1_048_577),
                    struct.pack("!I", 1) + b"\xff",
                ]:
                    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as bad:
                        bad.settimeout(1)
                        bad.connect(str(self.host.directory / "gateway.sock"))
                        bad.sendall(payload)
                        self.assertEqual(bad.recv(1), b"")
                with self.assertRaises((GatewayError, OSError)):
                    GatewayClient(self.host.directory / "gateway.sock", "driver", b"z" * 32)
                with self.host.client("driver") as replayed:
                    recorded = driver.frame("observe", observe)
                    replayed.socket.sendall(authenticated_bytes(recorded, self.host.keys["driver"]))
                    self.assertEqual(replayed.socket.recv(1), b"")
                partial.settimeout(4)
                self.assertEqual(partial.recv(1), b"")
            finally:
                partial.close()

    def test_lease_expires_and_stops_without_a_model_or_network_roundtrip(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            owner.request("initialize", self.host.configuration())
            command = self.host.command("C1", owner.boot_id, duration_ns=400_000_000)
            owner.request("grant", wire.GatewayGrant(command=command))
            self.assertEqual(
                driver.request("execute", command).reports.reports[-1].phase,
                wire.ADAPTER_PHASE_ACCEPTED,
            )
            time.sleep(1.3)
            report = driver.request(
                "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
            ).reports.reports[-1]
            self.assertEqual(report.phase, wire.ADAPTER_PHASE_STOPPED)
            self.assertEqual(report.error.reason, "LEASE_EXPIRED")
            self.assertEqual(
                owner.request(
                    "grant", wire.GatewayGrant(command=command)
                ).grant.lease.expires_monotonic_ns,
                command.lease.expires_monotonic_ns,
            )
            sample = driver.request(
                "observe", wire.GatewayObserve(robot_ids=[command.robot_id])
            ).observations.observations[0]
            self.assertLessEqual(sample.odometry.speed_m_s, 0.025)

    def test_crashed_host_reconciles_unfinished_original_as_unknown_and_refuses_reset(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            config = self.host.configuration()
            owner.request("initialize", config)
            command = self.host.command("C1", owner.boot_id)
            owner.request("grant", wire.GatewayGrant(command=command))
            driver.request("execute", command)
            time.sleep(0.2)
            old_boot = owner.boot_id
            original = driver.request(
                "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
            ).reports.reports
        self.host.process.kill()
        self.assertEqual(self.host.process.communicate(timeout=5), (b"", b""))
        (
            self.host.directory / "gateway.sock"
        ).unlink()  # Only this test's known killed process socket.
        before_restart_utc_ns = time.time_ns()
        self.host = NativeHost(self.temp.name)
        with self.host.client() as restarted, self.host.client("driver") as driver:
            self.assertNotEqual(restarted.boot_id, old_boot)
            self.assertFalse(restarted.hello.hello.initialized)
            report = driver.request(
                "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
            )
            self.assertEqual(report.WhichOneof("result"), "reports")
            self.assertFalse(report.HasField("status"))  # Journal recovery is not a restored world.
            self.assertEqual(report.reports.reports[-1].phase, wire.ADAPTER_PHASE_UNKNOWN)
            self.assertEqual(report.reports.reports[-1].execution_id, command.execution_id)
            self.assertEqual(report.reports.reports[:-1], original)
            unknown = report.reports.reports[-1]
            self.assertEqual(unknown.gateway_boot_id, restarted.boot_id)
            self.assertGreater(unknown.produced_monotonic_ns, 0)
            self.assertLess(unknown.produced_monotonic_ns, restarted.hello.gateway_monotonic_ns)
            self.assertGreaterEqual(unknown.produced_at.ToNanoseconds(), before_restart_utc_ns)
            self.assertLessEqual(unknown.produced_at.ToNanoseconds(), time.time_ns())
            self.assertEqual(
                driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                ).reports.reports,
                report.reports.reports,
            )
            self.assertEqual(
                restarted.request("initialize", config).error.code, wire.ERROR_CODE_UNKNOWN_EFFECT
            )
            self.assertNotEqual(driver.request("execute", command).WhichOneof("result"), "grant")

    def test_operator_shutdown_waits_for_native_stopping(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            owner.request("initialize", self.host.configuration())
            command = self.host.command("C1", owner.boot_id)
            owner.request("grant", wire.GatewayGrant(command=command))
            driver.request("execute", command)
            time.sleep(0.5)
            self.assertEqual(
                driver.request("shutdown", wire.GatewayShutdown()).error.code,
                wire.ERROR_CODE_SCOPE_DENIED,
            )
            start = time.monotonic()
            shutdown = owner.request("shutdown", wire.GatewayShutdown())
            self.assertEqual(shutdown.WhichOneof("result"), "ack")
            self.assertTrue(shutdown.HasField("status"))
            self.assertTrue(shutdown.status.dispatch_fault)
            self.assertEqual(shutdown.status.time.run_id, command.scope.run_id)
            self.host.process.wait(timeout=7)
            self.assertGreater(time.monotonic() - start, 0.2)
            self.assertEqual(self.host.process.returncode, 0)

    def test_terminal_report_references_a_complete_durable_cut_at_its_exact_tick(self):
        before_utc_ns = time.time_ns()
        with self.host.client() as owner, self.host.client("driver") as driver:
            config = self.host.configuration()
            rule = config.skills[0]
            rule.binding.request.CopyFrom(wire.SkillRequest(park=wire.Park(parking_zone="park-c1")))
            rule.binding.target_pose.x_m = -3
            rule.resources[:] = sorted(
                [
                    f"task.{rule.binding.task_name}",
                    f"robot.{UUID(bytes=rule.binding.robot_id)}",
                    "zone.park-c1",
                ]
            )
            owner.request("initialize", config)
            command = self.host.command("C1", owner.boot_id)
            owner.request("grant", wire.GatewayGrant(command=command))
            driver.request("execute", command)
            deadline = time.monotonic() + 3
            while True:
                report = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                ).reports.reports[-1]
                if report.phase in {wire.ADAPTER_PHASE_COMPLETED, wire.ADAPTER_PHASE_UNKNOWN}:
                    break
                self.assertLess(time.monotonic(), deadline)
                time.sleep(0.04)
            self.assertEqual(report.phase, wire.ADAPTER_PHASE_COMPLETED)
            self.assertEqual(len(report.effect_checkpoint_sha256), 32)
            blob = (
                self.host.directory
                / "checkpoints"
                / (report.effect_checkpoint_sha256.hex() + ".bin")
            ).read_bytes()
            self.assertLessEqual(len(blob), 64 * 1024 * 1024)
            self.assertEqual(hashlib.sha256(blob).digest(), report.effect_checkpoint_sha256)
            self.assertEqual(blob[:8], b"EGSWCUT1")
            manifest_len, model_len, state_len = struct.unpack("!QQQ", blob[8:32])
            self.assertEqual(len(blob), 32 + manifest_len + model_len + state_len)
            manifest = json.loads(blob[32 : 32 + manifest_len])
            self.assertTrue(report.HasField("produced_at"))
            preimage = wire.AdapterReport.FromString(
                base64.b64decode(manifest["gateway"]["terminal_report_preimage_base64"])
            )
            self.assertEqual(preimage.produced_at, report.produced_at)
            self.assertEqual(preimage.produced_monotonic_ns, report.produced_monotonic_ns)
            self.assertFalse(preimage.effect_checkpoint_sha256)
            self.assertEqual(manifest["world"]["tick"], report.time.tick)
            self.assertEqual(manifest["gateway"]["terminal_report_cursor"], report.report_cursor)
            self.assertEqual(manifest["gateway"]["boot_id"], str(UUID(bytes=owner.boot_id)))
            self.assertEqual(
                manifest["world"]["profile_sha256"], config.source_profile_sha256.hex()
            )
            self.assertEqual(
                manifest["gateway"]["commands"][0]["execution_id"],
                str(UUID(bytes=command.execution_id)),
            )
            self.assertEqual(
                manifest["gateway"]["commands"][0]["command_sha256"],
                hashlib.sha256(command.SerializeToString(deterministic=True)).hexdigest(),
            )
            model = blob[32 + manifest_len : 32 + manifest_len + model_len]
            self.assertEqual(hashlib.sha256(model).hexdigest(), manifest["model_mjb_sha256"])
            self.assertEqual(
                hashlib.sha256(blob[-state_len:]).hexdigest(), manifest["integration_state_sha256"]
            )
            self.assertTrue(manifest["implementation_sha256"])
            self.assertEqual(driver.request("execute", command).reports.reports[-1], report)
            history_reply = driver.request(
                "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
            )
            history = history_reply.reports.reports
            after_utc_ns = time.time_ns()
            self.assertEqual(
                [r.phase for r in history],
                [
                    wire.ADAPTER_PHASE_ACCEPTED,
                    wire.ADAPTER_PHASE_STARTED,
                    wire.ADAPTER_PHASE_COMPLETED,
                ],
            )
            self.assertEqual(
                sorted(r.report_cursor for r in history), [r.report_cursor for r in history]
            )
            last_monotonic = owner.hello.gateway_monotonic_ns
            last_utc = before_utc_ns
            for retained in history:
                self.assertTrue(retained.HasField("produced_at"))
                self.assertGreater(retained.produced_monotonic_ns, last_monotonic)
                self.assertLessEqual(
                    retained.produced_monotonic_ns, history_reply.gateway_monotonic_ns
                )
                self.assertGreaterEqual(retained.produced_at.ToNanoseconds(), last_utc)
                self.assertLessEqual(retained.produced_at.ToNanoseconds(), after_utc_ns)
                last_monotonic = retained.produced_monotonic_ns
                last_utc = retained.produced_at.ToNanoseconds()
            self.assertEqual(driver.request("execute", command).reports.reports, history)
            # Losing the private cut cannot leave a usable successful latest report.
            checkpoint = (
                self.host.directory
                / "checkpoints"
                / (report.effect_checkpoint_sha256.hex() + ".bin")
            )
            checkpoint.unlink()  # Deliberate loss of this test's own artifact.
            missing = driver.request(
                "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
            ).reports.reports
            self.assertEqual(missing[-1].phase, wire.ADAPTER_PHASE_UNKNOWN)
            self.assertEqual(missing[-1].error.reason, "CHECKPOINT_UNAVAILABLE")
            self.assertEqual(missing[-1].effect_checkpoint_sha256, b"")
            self.assertEqual(missing[:-1], history)
            self.assertEqual(driver.request("execute", command).reports.reports, missing)

    def test_checkpoint_write_failure_is_unknown_and_stops_other_active_motion(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            initialized = owner.request("initialize", self.host.configuration())
            self.assertFalse(initialized.status.dispatch_fault)
            commands = [self.host.command(name, owner.boot_id) for name in ("C1", "C2")]
            for command in commands:
                owner.request("grant", wire.GatewayGrant(command=command))
                driver.request("execute", command)
            time.sleep(0.6)
            checkpoints = self.host.directory / "checkpoints"
            checkpoints.rmdir()  # Empty fixture directory; replace it with a real OS write failure.
            checkpoints.write_bytes(b"deliberate-test-storage-failure")
            driver.request("cancel", wire.GatewayCancel(execution_id=commands[0].execution_id))
            deadline = time.monotonic() + 4
            request = wire.GatewayReconcile(execution_ids=[c.execution_id for c in commands])
            while True:
                current = driver.request("reconcile", request)
                reports = latest_reports(current.reports.reports)
                if len(reports) == 2 and all(
                    r.phase == wire.ADAPTER_PHASE_UNKNOWN for r in reports
                ):
                    break
                self.assertLess(time.monotonic(), deadline)
                time.sleep(0.04)
            self.assertTrue(all(r.error.reason == "CHECKPOINT_UNAVAILABLE" for r in reports))
            self.assertTrue(all(not r.effect_checkpoint_sha256 for r in reports))
            self.assertTrue(current.HasField("status"))
            self.assertTrue(current.status.dispatch_fault)
            observed_reply = driver.request(
                "observe", wire.GatewayObserve(robot_ids=[c.robot_id for c in commands])
            )
            self.assertEqual(observed_reply.WhichOneof("result"), "observations")
            self.assertTrue(observed_reply.status.dispatch_fault)
            self.assertEqual(
                observed_reply.status.configuration_sha256,
                initialized.ready.configuration_sha256,
            )
            self.assertGreater(observed_reply.gateway_monotonic_ns, current.gateway_monotonic_ns)
            observed = observed_reply.observations.observations
            self.assertTrue(all(o.sample_time == observed_reply.status.time for o in observed))
            self.assertTrue(
                all(o.odometry.speed_m_s <= 0.025 for o in observed if o.HasField("odometry"))
            )
            for command, report in zip(commands, reports):
                self.assertEqual(driver.request("execute", command).reports.reports[-1], report)
            another = self.host.command("C1", owner.boot_id)
            denied = owner.request("grant", wire.GatewayGrant(command=another))
            self.assertEqual(denied.error.code, wire.ERROR_CODE_UNKNOWN_EFFECT)
            self.assertTrue(denied.status.dispatch_fault)
            time.sleep(0.1)
            self.assertEqual(
                latest_reports(driver.request("reconcile", request).reports.reports), reports
            )

    def test_completed_grant_releases_native_slot_without_extending_or_waiting_for_its_lease(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            config = self.host.configuration()
            rule = config.skills[0]
            rule.binding.request.CopyFrom(wire.SkillRequest(park=wire.Park(parking_zone="park-c1")))
            rule.binding.target_pose.x_m = -3
            rule.resources[:] = sorted(
                [
                    f"task.{rule.binding.task_name}",
                    f"robot.{UUID(bytes=rule.binding.robot_id)}",
                    "zone.park-c1",
                ]
            )
            owner.request("initialize", config)
            command = self.host.command("C1", owner.boot_id)
            owner.request("grant", wire.GatewayGrant(command=command))
            busy = self.host.command("C1", owner.boot_id)
            self.assertEqual(
                owner.request("grant", wire.GatewayGrant(command=busy)).error.code,
                wire.ERROR_CODE_RESOURCE_BUSY,
            )
            driver.request("execute", command)
            deadline = time.monotonic() + 3
            while True:
                report = driver.request(
                    "reconcile", wire.GatewayReconcile(execution_ids=[command.execution_id])
                ).reports.reports[-1]
                if report.phase == wire.ADAPTER_PHASE_COMPLETED:
                    break
                self.assertLess(time.monotonic(), deadline)
                time.sleep(0.04)
            another = self.host.command("C1", owner.boot_id)
            self.assertLess(owner.hello.gateway_monotonic_ns, command.lease.expires_monotonic_ns)
            granted = owner.request("grant", wire.GatewayGrant(command=another))
            self.assertEqual(granted.WhichOneof("result"), "grant")
            self.assertEqual(granted.grant, another)
            self.assertEqual(
                driver.request("execute", another).reports.reports[-1].phase,
                wire.ADAPTER_PHASE_ACCEPTED,
            )

    def test_unavailable_public_evidence_is_a_typed_error_and_native_clock_keeps_advancing(self):
        with (
            self.host.client() as owner,
            self.host.client("driver") as driver,
            self.host.client("presentation") as viewer,
        ):
            owner.request("initialize", self.host.configuration())
            evidence = self.host.directory / "evidence"
            evidence.rmdir()
            evidence.write_bytes(b"deliberate-test-evidence-failure")
            before = viewer.request(
                "presentation", wire.GatewayPresentation()
            ).presentation.time.tick
            result = driver.request(
                "observe", wire.GatewayObserve(robot_ids=[self.host.robots["C1"]])
            )
            self.assertEqual(result.error.code, wire.ERROR_CODE_EVIDENCE_UNAVAILABLE)
            self.assertEqual(result.error.reason, "EVIDENCE_UNAVAILABLE")
            time.sleep(0.1)
            after = viewer.request(
                "presentation", wire.GatewayPresentation()
            ).presentation.time.tick
            self.assertGreater(after, before)

    def test_authenticated_hello_uses_a_fresh_boot_and_session(self):
        with self.host.client() as owner, self.host.client("driver") as driver:
            self.assertEqual(owner.hello.hello.adapter_id, "engram-sim/mujoco-swarm-v1")
            self.assertFalse(owner.hello.hello.initialized)
            self.assertEqual(owner.boot_id, driver.boot_id)
            self.assertNotEqual(owner.session_nonce, driver.session_nonce)
            self.assertEqual(len(owner.boot_id), 16)
            self.assertEqual(len(owner.session_nonce), 32)
            self.assertGreater(owner.hello.gateway_monotonic_ns, 0)
        self.assertEqual((self.host.directory / "gateway.sock").stat().st_mode & 0o777, 0o600)


class NativeCheckpointTests(unittest.TestCase):
    def test_export_refuses_nonfinite_state_without_mutating_controls_or_fault_latch(self):
        import numpy as np
        from engram_swarm.sim import World
        from engram_swarm.sim.profiles import PhysicsError

        world = World(str(uuid7()))
        world._data.ctrl[:] = 1.0
        world._data.qvel[0] = float("nan")  # Offline invalid-state probe only.
        before = world._data.ctrl.copy()
        with self.assertRaises(PhysicsError):
            world.checkpoint_state()
        np.testing.assert_array_equal(world._data.ctrl, before)
        self.assertIsNone(world._fault_reason)

    def test_private_cas_propagates_fsync_failure_and_refuses_symlinks(self):
        from unittest.mock import patch
        from engram_swarm.sim.gateway_checkpoint import atomic_cas, read_cas

        with tempfile.TemporaryDirectory(prefix="swarm-cas-", dir="/tmp") as name:
            directory = Path(name).resolve() / "checkpoints"
            data = b"bounded-private-native-test-artifact"
            with patch(
                "engram_swarm.sim.gateway_checkpoint.os.fsync",
                side_effect=OSError("injected fsync failure"),
            ):
                with self.assertRaises(OSError):
                    atomic_cas(directory, data, ".bin", 1024)
            self.assertEqual(list(directory.iterdir()), [])
            # A parent-directory sync failure may leave an orphan object but
            # must still fail publication to the caller.
            real_fsync = os.fsync
            count = 0

            def fail_second_sync(fd):
                nonlocal count
                count += 1
                if count == 2:
                    raise OSError("injected directory fsync failure")
                real_fsync(fd)

            with patch(
                "engram_swarm.sim.gateway_checkpoint.os.fsync", side_effect=fail_second_sync
            ):
                with self.assertRaises(OSError):
                    atomic_cas(directory, data, ".bin", 1024)
            digest = atomic_cas(directory, data, ".bin", 1024)
            self.assertEqual(read_cas(directory, digest, ".bin", 1024), data)
            self.assertEqual(atomic_cas(directory, data, ".bin", 1024), digest)
            path = directory / (digest.hex() + ".bin")
            path.unlink()
            outside = Path(name).resolve() / "unrelated"
            outside.write_bytes(b"not-a-cut")
            path.symlink_to(outside)
            with self.assertRaises(OSError):
                atomic_cas(directory, data, ".bin", 1024)
            self.assertEqual(outside.read_bytes(), b"not-a-cut")

    def test_private_integration_export_reloads_and_advances_like_the_original_native_world(self):
        import mujoco
        import numpy as np
        from engram_swarm.sim import MotionCommand, World

        world = World(str(uuid7()))
        execution = str(uuid7())
        world.submit(MotionCommand(execution, "C1", "navigate", "work-c1", 10_000, 0.4))
        world.step(251)  # Next tick is between controller updates.
        cut = world.checkpoint_state()
        metadata = json.loads(cut.metadata_json)
        self.assertEqual(metadata["tick"], 251)
        self.assertEqual(metadata["active_executions"]["C1"], execution)
        self.assertEqual(metadata["controllers"][0]["command"]["execution_id"], execution)
        self.assertGreater(metadata["controllers"][0]["linear_setpoint"], 0)
        self.assertEqual(cut.state_spec, int(mujoco.mjtState.mjSTATE_INTEGRATION))
        copied_model = mujoco.MjModel.from_binary_path("model.mjb", {"model.mjb": cut.model_mjb})
        copied_data = mujoco.MjData(copied_model)
        state = np.frombuffer(cut.integration_state_le_f64, dtype="<f8").copy()
        self.assertEqual(len(state), mujoco.mj_stateSize(copied_model, cut.state_spec))
        mujoco.mj_setState(copied_model, copied_data, state, cut.state_spec)
        mujoco.mj_forward(copied_model, copied_data)
        self.assertAlmostEqual(copied_data.time, 251 / 500, places=12)
        self.assertGreater(float(np.max(np.abs(copied_data.ctrl))), 0)
        mujoco.mj_step(copied_model, copied_data)
        mujoco.mj_forward(copied_model, copied_data)
        world.step(1)
        expected = np.frombuffer(world.checkpoint_state().integration_state_le_f64, dtype="<f8")
        actual = np.empty_like(expected)
        mujoco.mj_getState(copied_model, copied_data, actual, cut.state_spec)
        np.testing.assert_allclose(actual, expected, rtol=0, atol=1e-12)


if __name__ == "__main__":
    unittest.main()
