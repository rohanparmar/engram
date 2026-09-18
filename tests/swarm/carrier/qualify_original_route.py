"""Original-start physical component; preceding construction remains unqualified.

The additional public A1 entry command reaches the unchanged solar04 approach
from the original spawn. It does not fabricate the preceding five placements or
their canonical task completion. Run with -i to retain a failed World paused.
"""

import argparse
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import subprocess
import time

from engram_swarm.controllers.manipulation import ManipulationCommand
from engram_swarm.controllers.transport import LoadedTransportCommand
from engram_swarm.sim import World
from engram_swarm.sim.composition import construction_service_components, installed_full_routes
from tools.swarm.prepare_full_carrier import (
    PARENT,
    PROFILE_SHA256,
    V2_PROFILE_SHA256,
    V3_PROFILE_SHA256,
    V4_PROFILE_SHA256,
)
from tests.swarm.carrier.test_handoff import finish_mechanism, finish_transport
from tests.swarm.full_material.qualify_route import NativeRouteQualification


def sources():
    paths = subprocess.check_output(
        [
            "git",
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "python/engram_swarm",
            "tests/swarm",
            "tools/swarm",
            "proto",
            "gen",
            "demo/swarm/physics",
            "demo/swarm/assets",
        ],
        text=True,
    ).splitlines()
    return {p: hashlib.sha256(Path(p).read_bytes()).hexdigest() for p in paths if Path(p).is_file()}


class OriginalCarrierRoute(NativeRouteQualification):
    def __init__(self, output, profile_sha256=PROFILE_SHA256):
        self.output = output
        output.mkdir(parents=True, exist_ok=False)
        self.world = World(
            "original-start-carrier-component",
            **construction_service_components(bytes.fromhex(profile_sha256)),
        )
        self.routes = installed_full_routes(profile_sha256)
        self.parent = next(p for p in self.routes["parents"] if p["task_name"] == PARENT)
        self.completed = []
        self.frame()

    def stage(self, parent, stage):
        name = stage["stage_name"]
        if name == "fork-place":
            for approach in self.routes["carrier_approach"]:
                super().stage(dict(task_name="approach-C2-carrier"), approach)
        if name in {"fork-place", "fork-retrieve"}:
            place = name == "fork-place"
            finish_mechanism(
                self.world,
                ManipulationCommand(
                    name,
                    "A1",
                    "place" if place else "pickup",
                    PARENT,
                    0,
                    "C2-base-support" if place else None,
                    stage["max_duration_ticks"],
                ),
                "PLACED" if place else "HELD",
            )
            print("carrier measured", self.world.carrier_observation("C2"), flush=True)
        elif name == "fork-carry":
            finish_transport(
                self.world,
                LoadedTransportCommand(
                    name,
                    ("C2",),
                    PARENT,
                    stage["zone_name"],
                    stage["max_duration_ticks"],
                    stage["max_speed_m_s"],
                    stage["reverse"],
                ),
            )
        else:
            super().stage(parent, stage)
        self.completed.append(name)

    def component(self):
        self.world.advance(500)
        super().stage(
            dict(task_name="component-entry"),
            dict(
                stage_name="A1-north",
                robot_name="A1",
                operation="navigate",
                zone_name="full-route-000",
                max_duration_ticks=5000,
                max_speed_m_s=0.45,
            ),
        )
        for stage in self.parent["stages"]:
            self.stage(self.parent, stage)
        self.frame()
        print("NATIVE_COMPONENT_COMPLETE", self.world.tick, self.completed, flush=True)
        print("final support", self.world.mechanism_observation("A1"), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    versions = parser.add_mutually_exclusive_group()
    versions.add_argument("--v2", action="store_true")
    versions.add_argument("--v3", action="store_true")
    versions.add_argument("--v4", action="store_true")
    args = parser.parse_args()
    selected_profile = (
        V4_PROFILE_SHA256
        if args.v4
        else V3_PROFILE_SHA256
        if args.v3
        else V2_PROFILE_SHA256
        if args.v2
        else PROFILE_SHA256
    )
    before = sources()
    started = time.monotonic()
    campaign = OriginalCarrierRoute(args.output.resolve(), selected_profile)
    receipt = dict(
        source_head=subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        source_status=subprocess.check_output(["git", "status", "--short"], text=True),
        source_before=before,
        profile_sha256=selected_profile,
        classification="ORIGINAL_START_COMPONENT_WITH_PUBLIC_ENTRY_AND_WITHOUT_PRECEDING_PLACEMENTS",
        canonical="NOT_RUN",
        full_goal="NOT_COMPLETE",
        experimental_overrides={},
    )
    (campaign.output / "source.json").write_text(json.dumps(receipt, indent=2) + "\n")
    try:
        campaign.component()
        receipt["result"] = "NATIVE_COMPONENT_COMPLETE"
    except Exception as error:
        receipt.update(result="FAILED", error_type=type(error).__name__, error=str(error))
        print("NATIVE_COMPONENT_FAILED", campaign.world.tick, repr(error), flush=True)
    finally:
        receipt.update(
            source_after=sources(),
            wall_seconds=time.monotonic() - started,
            final_tick=campaign.world.tick,
            completed=campaign.completed,
            final_A1=asdict(campaign.world.observe("A1")),
            final_C2=asdict(campaign.world.observe("C2")),
        )
        receipt["source_before_after_equal"] = before == receipt["source_after"]
        (campaign.output / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
        print("PAUSED", campaign.world.tick, receipt["result"], flush=True)
