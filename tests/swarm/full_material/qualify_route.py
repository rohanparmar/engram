"""Native original-stock route qualification; no host, policy, model or success owner.

Run with Python -i to retain the actual World for diagnosis after a stopped route.
Every route stage is submitted through a public bounded World command. This is
physical feasibility evidence; canonical verification remains a separate gate.
"""

import argparse
from dataclasses import asdict
import json
from pathlib import Path
import time

from engram_swarm.controllers.manipulation import (
    CooperativeManipulationCommand,
    ManipulationCommand,
)
from engram_swarm.controllers.transport import LoadedTransportCommand
from engram_swarm.sim import MotionCommand, World
from engram_swarm.sim.composition import (
    FULL_PROFILE_SHA256,
    construction_service_components,
    installed_full_routes,
)


class NativeRouteQualification:
    def __init__(self, output):
        self.output = output
        output.mkdir(parents=True, exist_ok=False)
        self.world = World(
            "full-native-route-qualification",
            **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256)),
        )
        self.parents = installed_full_routes()["parents"]
        self.completed = []
        self.frame()

    def frame(self):
        w = self.world
        frame = dict(
            profile_sha256=w.profile.sha256,
            model_sha256=w.model_sha256,
            epoch=w.epoch,
            tick=w.tick,
            dt_numerator=w.profile.dt_numerator,
            dt_denominator=w.profile.dt_denominator,
            bodies=[asdict(p) for p in w.presentation_poses()],
        )
        with (self.output / "presentation.jsonl").open("a") as stream:
            stream.write(json.dumps(frame, sort_keys=True, allow_nan=False) + "\n")

    def stage(self, parent, stage):
        w = self.world
        execution = parent["task_name"] + "-" + stage["stage_name"]
        op = stage["operation"]
        if op == "inspect":
            reading = w.construction_inspection_reading(parent["task_name"])
            print("inspection reading", reading, flush=True)
            if not all(p["visible"] for p in reading["parts"]):
                raise AssertionError("DECLARED_INSPECTION_PART_NOT_VISIBLE")
            return
        if op == "navigate":
            w.submit(
                MotionCommand(
                    execution,
                    stage["robot_name"],
                    "park",
                    stage["zone_name"],
                    stage["max_duration_ticks"],
                    stage["max_speed_m_s"],
                )
            )
            status = w.command_status
            success = {"COMPLETED"}
        elif op == "loaded_transport":
            w.submit_transport(
                LoadedTransportCommand(
                    execution,
                    tuple(parent["worker_names"]),
                    parent["part_name"],
                    stage["zone_name"],
                    stage["max_duration_ticks"],
                    stage["max_speed_m_s"],
                    stage["reverse"],
                )
            )
            status = w.transport_status
            success = {"COMPLETED"}
        else:
            kind = op.removeprefix("cooperative_")
            destination = parent["destination_name"] if kind == "place" else None
            extras = tuple(parent["additional_mate_names"]) if kind == "place" else ()
            command = (
                CooperativeManipulationCommand(
                    execution,
                    tuple(parent["worker_names"]),
                    kind,
                    parent["part_name"],
                    (0, 1),
                    destination,
                    30000,
                    extras,
                )
                if op.startswith("cooperative_")
                else ManipulationCommand(
                    execution, "A1", kind, parent["part_name"], 0, destination, 30000, extras
                )
            )
            w.submit_mechanism(command)
            status = w.mechanism_status
            success = {"HELD"} if kind == "pickup" else {"PLACED"}
        start = time.monotonic()
        print("stage start", execution, w.tick, flush=True)
        for _ in range((stage.get("max_duration_ticks", 30000) + 500) // 100):
            w.advance(100)
            if status(execution).phase in success | {"UNKNOWN", "FAILED", "STOPPED"}:
                break
        print(
            "stage terminal",
            status(execution),
            "wall_s",
            time.monotonic() - start,
            w.observe(stage["robot_name"]),
            flush=True,
        )
        if status(execution).phase not in success:
            raise AssertionError(status(execution))

    def run(self, count):
        self.world.advance(500)
        for parent in self.parents[:count]:
            print("parent begin", parent["task_name"], self.world.tick, flush=True)
            for stage in parent["stages"]:
                self.stage(parent, stage)
            self.completed.append(parent["task_name"])
            self.frame()
            print("parent native complete", parent["task_name"], self.world.tick, flush=True)
        print("NATIVE_ROUTE_COMPONENT_COMPLETE", self.completed, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--parents", type=int, default=34, choices=range(1, 35))
    args = parser.parse_args()
    campaign = NativeRouteQualification(args.output.resolve())
    campaign.run(args.parents)
