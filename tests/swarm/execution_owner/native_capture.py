"""Independent native World producer for the PostgreSQL evidence seam tests."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402
from engram_swarm.contracts import decode_command_wire  # noqa: E402
from engram_swarm.sim import MotionCommand, World  # noqa: E402

SCENE = '<mujoco model="execution-owner-qualification"><option timestep="0.002" gravity="0 0 -9.81"/><worldbody><geom name="floor" type="box" pos="0 0 -0.15" size="15 11 0.15" rgba="0.3 0.3 0.3 1"/><geom name="authored-barrier" type="box" pos="2.5 -2 0.6" size="0.15 0.7 0.6" rgba="0.7 0.2 0.2 1"/></worldbody></mujoco>'
SCENE_SHA = hashlib.sha256(SCENE.encode()).hexdigest()


def identifier():
    raw = bytearray(uuid.uuid4().bytes)
    raw[:6] = (time.time_ns() // 1_000_000).to_bytes(6, "big")
    raw[6] = (raw[6] & 15) | 0x70
    return bytes(raw)


def world(run_id):
    return World(run_id, static_scene_mjcf=SCENE, static_scene_sha256=SCENE_SHA)


def main():
    if sys.argv[1] == "metadata":
        native = world("metadata-only")
        print(
            json.dumps(
                {
                    "scene_sha256": SCENE_SHA,
                    "profile_sha256": native.profile.sha256,
                    "model_sha256": native.model_sha256,
                    "scene": SCENE,
                }
            )
        )
        return
    command = decode_command_wire(Path(sys.argv[1]).read_bytes())
    # This direct-World negative fixture has its own boot-relative clock. The
    # positive qualification uses the authenticated transport's actual clock.
    clock_origin = time.monotonic_ns()

    def clock():
        return 100 + time.monotonic_ns() - clock_origin

    output = Path(sys.argv[2])
    evidence = output / "evidence"
    evidence.mkdir(parents=True, exist_ok=True, mode=0o700)
    native = world(str(uuid.UUID(bytes=command.scope.run_id)))
    assert bytes.fromhex(SCENE_SHA) == command.scene_sha256
    native.step(250)
    operation = command.request.WhichOneof("operation")
    zone = getattr(command.request, operation)
    zone_name = zone.parking_zone if operation == "park" else zone.destination_zone
    execution = str(uuid.UUID(bytes=command.execution_id))
    native.submit(
        MotionCommand(
            execution, "C1", operation, zone_name, command.max_duration_ticks, command.max_speed_m_s
        )
    )
    native.step(1)
    started = native.command_status(execution)
    assert started.phase == "STARTED"
    reports = []

    def capture_report(status):
        produced_at = time.time_ns()
        report = wire.AdapterReport(
            schema_version="engram.swarm-demo/adapter-report.v1",
            execution_id=command.execution_id,
            gateway_boot_id=command.lease.gateway_boot_id,
            time=wire.SimulationTime(
                run_id=command.scope.run_id,
                epoch=native.epoch,
                tick=status.updated_tick,
                dt_numerator=1,
                dt_denominator=500,
            ),
            report_cursor=len(reports) + 1,
            phase=wire.AdapterPhase.Value("ADAPTER_PHASE_" + status.phase),
            produced_monotonic_ns=clock(),
        )
        report.produced_at.FromNanoseconds(produced_at)
        name = f"report-{len(reports) + 1}.pb"
        (output / name).write_bytes(report.SerializeToString(deterministic=True))
        reports.append({"path": name, "observed_unix_ns": time.time_ns()})

    capture_report(started)
    observations = []
    for _ in range(30):
        native.step(10)
        sample = native.observe("C1")
        pose = sample.pose
        observed = wire.RobotObservation(
            schema_version="engram.swarm-demo/observation.v1",
            scope=command.scope,
            observation_id=identifier(),
            execution_id=command.execution_id,
            robot_id=command.robot_id,
            sensor_name="C1.odometry",
            sample_time=wire.SimulationTime(
                run_id=command.scope.run_id,
                epoch=sample.epoch,
                tick=sample.tick,
                dt_numerator=1,
                dt_denominator=500,
            ),
            source_profile_sha256=bytes.fromhex(sample.source_profile_sha256),
            available=True,
            valid_for_ticks=250,
            evidence_class="SIMULATED",
            odometry=wire.Odometry(
                pose=wire.Pose(
                    x_m=pose.x_m,
                    y_m=pose.y_m,
                    z_m=pose.z_m,
                    qx=pose.quaternion_xyzw[0],
                    qy=pose.quaternion_xyzw[1],
                    qz=pose.quaternion_xyzw[2],
                    qw=pose.quaternion_xyzw[3],
                ),
                speed_m_s=sample.speed_m_s,
                position_uncertainty_m=0,
                yaw_rate_rad_s=sample.yaw_rate_rad_s,
            ),
        )
        preimage = observed.SerializeToString(deterministic=True)
        digest = hashlib.sha256(preimage).digest()
        (evidence / f"{digest.hex()}.pb").write_bytes(preimage)
        observed.evidence_sha256 = digest
        name = f"{observed.observation_id.hex()}.observation.pb"
        (output / name).write_bytes(observed.SerializeToString(deterministic=True))
        observations.append(name)
        status = native.command_status(execution)
        if status.phase == "COMPLETED" and len(reports) == 1:
            capture_report(status)
    status = native.command_status(execution)
    (output / "capture.json").write_text(
        json.dumps(
            {
                "engine": "mujoco",
                "engine_version": native.profile.engine_version,
                "phase": status.phase,
                "tick": native.tick,
                "monotonic_ns": clock(),
                "observations": observations,
                "reports": reports,
                "model_sha256": native.model_sha256,
                "scene_sha256": SCENE_SHA,
                "profile_sha256": native.profile.sha256,
            },
            indent=2,
        )
        + "\n"
    )
    print(
        json.dumps({"phase": status.phase, "tick": native.tick, "observations": len(observations)})
    )


if __name__ == "__main__":
    main()
