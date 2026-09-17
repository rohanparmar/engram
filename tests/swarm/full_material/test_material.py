"""Offline complete construction material: exact sources, no physical effects."""

import base64
import hashlib
import json
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import robot_manifest_pb2
from tools.swarm.launch import new_identity


class FullMaterialTests(unittest.TestCase):
    def test_all_original_parents_requirements_and_stock_are_preserved(self):
        from tools.swarm.prepare_construction import prepare_material
        from engram_swarm.sim.composition import FULL_PROFILE_SHA256

        identity = new_identity("offline-full-material", valid_for_seconds=3600)
        material = prepare_material(identity)
        self.assertEqual(material["schema_version"], "engram.swarm-demo/installed-run-material.v1")
        config = wire.GatewayInitialize.FromString(base64.b64decode(material["native_initialize"]))
        self.assertFalse(config.skills)
        self.assertEqual(config.source_profile_sha256.hex(), FULL_PROFILE_SHA256)
        self.assertEqual(len(config.robots), 7)
        catalogue = wire.ConstructionPlanCatalogue.FromString(
            base64.b64decode(material["catalogue"])
        )
        nominal = wire.ConstructionPlanNominalInputs.FromString(
            base64.b64decode(material["nominal"])
        )
        self.assertEqual(
            [w.worker_name for w in nominal.workers],
            sorted(w.worker_name for w in nominal.workers),
        )
        self.assertEqual(
            [t.task_name for t in nominal.task_qualifications],
            sorted(t.task_name for t in nominal.task_qualifications),
        )
        digest = nominal.inputs_sha256
        nominal.ClearField("inputs_sha256")
        self.assertEqual(
            hashlib.sha256(nominal.SerializeToString(deterministic=True)).digest(), digest
        )
        service = next(t for t in nominal.task_qualifications if t.task_name == "service-battery")
        self.assertEqual(list(service.allowed_combinations[0].worker_names), ["S1", "C1"])
        self.assertEqual(len(catalogue.tasks), 34)
        self.assertEqual(len(catalogue.requirement_names), 96)
        self.assertEqual(
            hashlib.sha256(base64.b64decode(material["goal_preimage"])).digest(),
            catalogue.goal_sha256,
        )
        self.assertEqual(
            hashlib.sha256(base64.b64decode(material["design_preimage"])).digest(),
            catalogue.design_sha256,
        )
        self.assertEqual(
            {t["task_name"] for t in material["tasks"]},
            {t.task_name for t in catalogue.tasks} | set(catalogue.ancillary_task_names),
        )
        self.assertIn("service-battery", catalogue.ancillary_task_names)
        self.assertTrue(any(n.startswith("approach-L1-") for n in catalogue.ancillary_task_names))
        bindings = [
            wire.SimulationSkillBinding.FromString(base64.b64decode(raw))
            for raw in material["skills"]
        ]
        manifests = [
            robot_manifest_pb2.RobotManifest.FromString(base64.b64decode(m["manifest"]))
            for m in material["manifests"]
        ]
        manifest_by_robot = {m.robot_id: m for m in manifests}
        manifest_by_name = {
            item["robot_name"]: manifest
            for item, manifest in zip(material["manifests"], manifests, strict=True)
        }
        for name in ("C1", "C2", "C3"):
            manifest = manifest_by_name[name]
            sensor = next(
                (
                    s
                    for s in manifest.sensor_capabilities
                    if s.capability_id == name + ".lift.joints"
                ),
                None,
            )
            self.assertIsNotNone(sensor, name)
            self.assertEqual(sensor.modality, "joints")
            self.assertEqual(sensor.status, robot_manifest_pb2.CAPABILITY_STATUS_AVAILABLE)
            self.assertEqual(list(sensor.coordinate_frames), [name + ".lift"])
            self.assertIn(name + ".lift", {f.frame_id for f in manifest.coordinate_frames})
            self.assertEqual(
                sensor.limits.fields["sensor_profile_sha256"].string_value,
                config.mechanisms_profile_sha256.hex(),
            )
        for task in material["tasks"]:
            self.assertFalse(any(r.startswith(("robot.", "task.")) for r in task["resources"]))
        for binding in bindings:
            operation = binding.request.WhichOneof("operation")
            self.assertEqual(len(binding.procedure.skill_slots), 1)
            self.assertEqual(
                list(binding.procedure.skill_slots[0].compatible_skill_names), [operation]
            )
            skill = next(
                s for s in manifest_by_robot[binding.robot_id].skills if s.skill_name == operation
            )
            self.assertIn(binding.procedure.version, skill.versions)
        resources = {t["task_name"]: set(t["resources"]) for t in material["tasks"]}
        for binding in bindings:
            if binding.HasField("inspection"):
                self.assertTrue(
                    {"mate." + n for n in binding.inspection.mate_names}
                    <= resources[binding.task_name]
                )
        for binding in bindings:
            if binding.task_name in catalogue.ancillary_task_names:
                self.assertFalse(binding.HasField("stage"))
        self.assertEqual(
            set(catalogue.ancillary_task_names), {t.task_name for t in catalogue.ancillary_tasks}
        )
        panel = next(t for t in catalogue.tasks if t.task_name == "solar-01.panel")
        self.assertIn("solar-01.rail", panel.required_predecessors)
        self.assertTrue(any(n.startswith("approach-L1-") for n in panel.required_predecessors))
        for binding in bindings:
            qualifiers = (
                [binding.manipulation]
                if binding.HasField("manipulation")
                else [binding.cooperative.primary, binding.cooperative.partner]
                if binding.HasField("cooperative")
                else []
            )
            for qualifier in qualifiers:
                self.assertEqual(qualifier.max_wall_duration_ns, 180000000000)
                if qualifier.support_target_name:
                    self.assertGreaterEqual(
                        qualifier.min_support_force_n, qualifier.part_mass_kg * 9.81 / 2
                    )
        self.assertNotIn("seed", json.dumps(material))
        self.assertEqual(len(material["manifests"]), 7)
