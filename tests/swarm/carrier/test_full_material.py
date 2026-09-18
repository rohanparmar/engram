"""Carrier commissioning preserves the complete canonical goal and unbound authority."""

import base64
import hashlib
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import robot_manifest_pb2
from tools.swarm.launch import new_identity
from tools.swarm.prepare_carrier_material import (
    A1_STAGES,
    APPROACH_TASK,
    PARENT,
    SCENE_DIRECTORY,
    prepare_material,
)


class FullCarrierMaterialTests(unittest.TestCase):
    def test_actual_imported_scene_matches_native_bootstrap_identity(self):
        from tools.swarm.import_assets import import_assets
        from engram_swarm.sim.bootstrap import validate_scene

        material = prepare_material(new_identity("carrier-scene-test", valid_for_seconds=1800))
        config = wire.GatewayInitialize.FromString(base64.b64decode(material["native_initialize"]))
        with tempfile.TemporaryDirectory(prefix="carrier-scene-", dir="/tmp") as directory:
            directory = Path(directory).resolve()
            settings = Path(directory) / "import.json"
            settings.write_text(
                json.dumps(
                    {
                        "workspace": str(Path(directory) / "cache"),
                        "scene_root": str(SCENE_DIRECTORY),
                        "allow_dependency_download": False,
                        "max_asset_bytes": 16_000_000,
                        "max_total_asset_bytes": 20_000_000,
                        "max_scene_extent_m": 100,
                    }
                )
            )
            imported = import_assets(SCENE_DIRECTORY / "scene-package.json", settings)
            validate_scene(
                Path(imported["asset_root"]),
                config,
                hashlib.sha256(config.SerializeToString(deterministic=True)).digest(),
            )

    def test_full_goal_has_bounded_carrier_chain_and_original_parent_completion(self):
        material = prepare_material(new_identity("carrier-material-test", valid_for_seconds=1800))

        def decode(kind, name):
            return kind.FromString(base64.b64decode(material[name]))

        catalogue = decode(wire.ConstructionPlanCatalogue, "catalogue")
        nominal = decode(wire.ConstructionPlanNominalInputs, "nominal")
        config = decode(wire.GatewayInitialize, "native_initialize")
        self.assertEqual((len(catalogue.tasks), len(catalogue.requirement_names)), (34, 96))
        self.assertEqual(len(material["tasks"]), 90)
        names = {t["task_name"] for t in material["tasks"]}
        self.assertEqual(names, {q.task_name for q in nominal.task_qualifications})
        self.assertIn(APPROACH_TASK, names)
        self.assertEqual(config.execution_profile_version, "engram.swarm-demo/execution-profile.v7")
        skills = [
            wire.SimulationSkillBinding.FromString(base64.b64decode(s)) for s in material["skills"]
        ]
        stages = [b for b in skills if b.task_name == PARENT]
        self.assertEqual(tuple(b.stage.stage_name for b in stages), A1_STAGES)
        self.assertEqual(
            [b.stage.stage_name for b in stages if b.stage.completes_task], ["install-floor"]
        )
        self.assertEqual(
            [b.stage.stage_name for b in stages if b.HasField("carrier")],
            ["fork-place", "fork-carry", "fork-retrieve"],
        )
        for b in skills:
            self.assertFalse(b.binding_sha256)
            self.assertFalse(b.manifest_sha256)
            if b.HasField("carrier"):
                self.assertFalse(b.carrier.carrier_manifest_sha256)
                self.assertEqual(b.carrier.carrier_manifest_activation_generation, 0)
        approach = next(b for b in skills if b.task_name == APPROACH_TASK)
        self.assertEqual(approach.max_duration_ticks, 5000)
        self.assertEqual(approach.request.navigate.destination_zone, "carrier-load")
        self.assertFalse(approach.HasField("stage"))
        follow = next(b for b in stages if b.stage.stage_name == "arm-follow")
        self.assertEqual(follow.max_duration_ticks, 5000)
        self.assertEqual(stages[-1].request.place.destination_name, "solar-04.base.floor-goal")
        c2 = next(m for m in material["manifests"] if m["robot_name"] == "C2")
        manifest = robot_manifest_pb2.RobotManifest.FromString(base64.b64decode(c2["manifest"]))
        self.assertIn("loaded_transport", {s.skill_name for s in manifest.skills})
        self.assertIn("C2.carrier", {s.capability_id for s in manifest.sensor_capabilities})

    @unittest.skipUnless(os.environ.get("ENGRAM_SWARM_LAUNCH_BINARY"), "compiled launcher required")
    def test_compiled_preparation_derives_carrier_authority_from_exact_manifests(self):
        identity = new_identity("carrier-compiled-material", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        identity["installed_material"] = prepare_material(identity)
        result = subprocess.run(
            [os.environ["ENGRAM_SWARM_LAUNCH_BINARY"], "prepare"],
            input=json.dumps(identity).encode(),
            capture_output=True,
            timeout=30,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        public = json.loads(result.stdout)
        config = wire.GatewayInitialize.FromString(base64.b64decode(public["native_initialize"]))
        carriers = [r.binding.carrier for r in config.skills if r.binding.HasField("carrier")]
        self.assertEqual(len(carriers), 3)
        for participant in carriers:
            self.assertEqual(len(participant.carrier_manifest_sha256), 32)
            self.assertEqual(participant.carrier_manifest_activation_generation, 1)
        self.assertEqual(len({r.binding.task_name for r in config.skills}), 90)


if __name__ == "__main__":
    unittest.main()
