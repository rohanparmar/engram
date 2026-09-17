"""Actual STEP -> World composition; no command, owner Outcome or LIVE claim."""

import hashlib
import json
from pathlib import Path
import shutil
import tempfile
import unittest
import xml.etree.ElementTree as ET

import mujoco
import numpy as np

from engram_swarm.sim import MotionCommand, PhysicsError, World, load_profile
from engram_swarm.sim.construction import Construction
from tests.swarm.cad.test_design import read_step


ROOT = Path(__file__).resolve().parents[3]
EXPORT = ROOT / "demo/swarm/cad/design-v1/export"
STOCK = ROOT / "demo/swarm/physics/construction-v1/stock.json"
PROFILE = ROOT / "demo/swarm/physics/construction-v1/profile.json"
SCENE = ROOT / "demo/swarm/assets/authored-worksite-v1/scene.xml"
MANIFEST_SHA = "27a32cf8dad209083a6d983e99ec28deb75c7918c2dd15f3ad6c790d58c1d7a7"


def load_stock(raw=None, export=EXPORT):
    raw = STOCK.read_bytes() if raw is None else raw
    return Construction.load(
        export,
        manifest_sha256=MANIFEST_SHA,
        stock=raw,
        stock_sha256=hashlib.sha256(raw).hexdigest(),
    )


def make_world(construction):
    return World(
        "deterministic-construction-stock",
        profile=load_profile(PROFILE) if construction is not None else None,
        static_scene_mjcf=SCENE.read_text(),
        static_scene_sha256=hashlib.sha256(SCENE.read_bytes()).hexdigest(),
        construction=construction,
    )


class ConstructionWorldTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.construction = load_stock()

    def test_28_loose_native_bodies_fall_and_contact_in_the_one_world(self):
        construction = self.construction
        world = make_world(construction)
        before = world.snapshot()
        self.assertEqual(len(before.presentation), 49)
        names = {part.body_name for part in construction.parts}
        self.assertEqual(len(names), 28)
        self.assertEqual(
            {pose.body_name for pose in before.presentation if pose.body_name.startswith("part.")},
            names,
        )
        initial = {p.body_name: p.pose for p in before.presentation}
        final = world.step(1000)
        self.assertEqual(final.tick, 1000)
        self.assertAlmostEqual(world.sim_time_s, 2.0)
        self.assertEqual({r.tick for r in final.robots}, {1000})
        self.assertEqual(final.commands, ())
        for body in final.presentation:
            if body.body_name in names:
                with self.subTest(body=body.body_name):
                    self.assertGreater(initial[body.body_name].z_m - body.pose.z_m, 0.009)
                    self.assertLess(initial[body.body_name].z_m - body.pose.z_m, 0.012)
        native = world.evaluator_snapshot()
        self.assertIsNone(native.fault_reason)
        touching = {
            name.split(".collision.")[0]
            for contact in native.contacts
            if "floor" in contact.geometry_names and contact.normal_force_n > 0
            for name in contact.geometry_names
            if ".collision." in name
        }
        self.assertEqual(touching, names)
        np.testing.assert_allclose(native.qvel[-28 * 6 :], 0, atol=0.01)
        cut = world.checkpoint_state()
        self.assertEqual(json.loads(cut.metadata_json)["construction_sha256"], construction.sha256)

    def test_cad_step_mass_inertia_and_actual_mesh_body_transforms_agree(self):
        world = make_world(self.construction)
        meshes = {mesh.body_name: mesh for mesh in world.visual_meshes()}
        dynamics = {body.body_name: body for body in world.evaluator_snapshot().bodies}
        self.assertEqual(len(meshes), 28)
        self.assertTrue(all(item.kind != "mesh" for item in world.visual_geometry()))
        for item in self.construction.parts:
            with self.subTest(part=item.part.part_name):
                step = read_step(EXPORT / "parts" / f"{item.part.part_name}.step")
                body = dynamics[item.body_name]
                self.assertAlmostEqual(body.mass_kg, step["volume_m3"] * item.part.density_kg_m3)
                np.testing.assert_allclose(
                    (body.inertial_pose.x_m, body.inertial_pose.y_m, body.inertial_pose.z_m),
                    step["center_m"],
                    atol=1e-9,
                )
                rotation = quaternion_matrix(body.inertial_pose.quaternion_xyzw)
                native_inertia = rotation @ np.diag(body.principal_inertia_kg_m2) @ rotation.T
                np.testing.assert_allclose(
                    native_inertia,
                    step["inertia_m5"] * item.part.density_kg_m3,
                    atol=1e-8,
                )
                mesh = meshes[item.body_name]
                np.testing.assert_allclose(mesh.rgba, item.part.rgba, atol=1e-7)
                rotation = quaternion_matrix(mesh.local_pose.quaternion_xyzw)
                points = np.array(mesh.vertices_m) @ rotation.T + (
                    mesh.local_pose.x_m,
                    mesh.local_pose.y_m,
                    mesh.local_pose.z_m,
                )
                np.testing.assert_allclose(
                    points.max(0) - points.min(0), step["dimensions_m"], atol=2e-7
                )
                np.testing.assert_allclose(
                    points.min(0),
                    (-step["dimensions_m"][0] / 2, -step["dimensions_m"][1] / 2, 0),
                    atol=2e-7,
                )
                self.assertTrue(all(0 <= i < len(points) for tri in mesh.triangles for i in tri))
                self.assertLess(abs(item.collision_volume_m3 - step["volume_m3"]), 2e-7)

    def test_native_connector_and_grasp_frames_are_rigidly_attached_to_each_cad_body(self):
        world = make_world(self.construction)
        model = mujoco.MjModel.from_xml_string(world.mjcf)
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        for item in self.construction.parts:
            frames = [(f"part.{c.connector_name}", c.pose) for c in item.part.connectors]
            frames += [
                (f"{item.body_name}.grasp.{i}", pose)
                for i, pose in enumerate(item.part.grasp_frames)
            ]
            body = model.body(item.body_name)
            for name, pose in frames:
                site = model.site(name)
                self.assertEqual(int(site.bodyid[0]), body.id)
                np.testing.assert_allclose(site.pos, pose.xyz_m, atol=1e-10)
                expected = (
                    quaternion_matrix(item.pose.quaternion_xyzw) @ pose.xyz_m + item.pose.xyz_m
                )
                np.testing.assert_allclose(data.site_xpos[site.id], expected, atol=1e-9)
        self.assertEqual(model.neq, 22)
        self.assertEqual(int(data.eq_active.sum()), 0)
        self.assertEqual(
            {model.equality(i).name for i in range(model.neq)},
            {f"assembly.{mate.mate_name}" for mate in self.construction.mates},
        )

    def test_private_complete_native_cut_preserves_all_parts_in_offline_next_step(self):
        world = make_world(self.construction)
        world.step(100)
        cut = world.checkpoint_state()
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "world.mjb"
            path.write_bytes(cut.model_mjb)
            model = mujoco.MjModel.from_binary_path(str(path))
        data = mujoco.MjData(model)
        state = np.frombuffer(cut.integration_state_le_f64, dtype="<f8").copy()
        mujoco.mj_setState(model, data, state, cut.state_spec)
        mujoco.mj_forward(model, data)
        mujoco.mj_step(model, data)
        mujoco.mj_forward(model, data)
        expected = world.step().presentation
        self.assertEqual(model.nbody, 50)  # Includes MuJoCo's world body.
        for body in expected:
            np.testing.assert_allclose(
                data.xpos[model.body(body.body_name).id],
                (body.pose.x_m, body.pose.y_m, body.pose.z_m),
                atol=1e-10,
            )

    def test_world_step_matches_independent_full_native_pipeline_after_control_changes(self):
        world = make_world(self.construction)
        world.step(1000)
        cut = world.checkpoint_state()
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary) / "reference.mjb"
            path.write_bytes(cut.model_mjb)
            model = mujoco.MjModel.from_binary_path(str(path))
        data = mujoco.MjData(model)
        state = np.frombuffer(cut.integration_state_le_f64, dtype="<f8").copy()
        mujoco.mj_setState(model, data, state, cut.state_spec)
        mujoco.mj_forward(model, data)
        for name in ("C1", "C2"):
            world.submit(
                MotionCommand(
                    f"compare-{name}", name, "navigate", f"work-{name.lower()}", 5000, 0.6
                )
            )
        for tick in range(60):
            if tick == 30:
                world.cancel("compare-C1")
            frame = world.step()
            native = world.evaluator_snapshot()
            data.ctrl[:] = native.wheel_controls_rad_s
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            np.testing.assert_array_equal(data.qpos, native.qpos)
            np.testing.assert_array_equal(data.qvel, native.qvel)
            np.testing.assert_array_equal(data.qacc, native.qacc)
            np.testing.assert_array_equal(data.actuator_force, native.actuator_forces_nm)
            for sample in frame.robots:
                base = model.body(f"{sample.robot_name}.base").id
                np.testing.assert_array_equal(
                    data.xpos[base], (sample.pose.x_m, sample.pose.y_m, sample.pose.z_m)
                )
            for index, contact in enumerate(native.contacts):
                self.assertEqual(data.contact[index].dist, contact.distance_m)
                force = np.empty(6)
                mujoco.mj_contactForce(model, data, index, force)
                self.assertEqual(abs(float(force[0])), contact.normal_force_n)
        self.assertEqual(data.ncon, len(native.contacts))
        actual = world.checkpoint_state()
        mujoco.mj_getState(model, data, state, cut.state_spec)
        self.assertEqual(state.astype("<f8").tobytes(), actual.integration_state_le_f64)

    def test_construction_callback_fault_still_latches_unknown(self):
        world = make_world(self.construction)
        world.step(1000)
        world.submit(MotionCommand("callback-fault", "C1", "hold", None, 1000, 0.0))
        previous = mujoco.get_mjcb_control()
        try:

            def native_failure(_model, _data):
                raise RuntimeError("qualification native callback failure")

            mujoco.set_mjcb_control(native_failure)
            with self.assertRaises(PhysicsError) as caught:
                world.step()
            self.assertEqual(caught.exception.reason, "NATIVE_EXCEPTION")
        finally:
            mujoco.set_mjcb_control(previous)
        self.assertEqual(world.command_status("callback-fault").phase, "UNKNOWN")
        with self.assertRaises(PhysicsError):
            world.observe("C1")

    def test_native_contacts_preserve_holes_and_frame_openings(self):
        world = make_world(self.construction)
        root = ET.fromstring(world.mjcf)
        bodies = {item.part.part_name: item for item in self.construction.parts}
        probes = (
            ("solar-hole", "solar-01.base", (-0.3, -0.2, 0.002), 0.004, False),
            ("solar-solid", "solar-01.base", (-0.3, -0.16, 0.002), 0.004, True),
            ("rack-hole", "rack-01.base", (0, 0, 0.004), 0.02, False),
            ("rack-solid", "rack-01.base", (0.4, 0, 0.004), 0.005, True),
            ("frame-hole", "rack-01.side-left", (0, 0, 0.6), 0.01, False),
            ("frame-solid", "rack-01.side-left", (0, 0.335, 0.6), 0.01, True),
        )
        for name, part_name, local, radius, _ in probes:
            part = bodies[part_name]
            position = quaternion_matrix(part.pose.quaternion_xyzw) @ local + part.pose.xyz_m
            # Test-only fixed probes in a fresh exported model: no runtime qpos
            # writes or constraints. MuJoCo contact filtering ignores visual meshes.
            ET.SubElement(
                root.find("worldbody"),
                "geom",
                name=name,
                type="sphere",
                size=str(radius),
                pos=" ".join(map(str, position)),
            )
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        pairs = [set(model.geom(int(g)).name for g in contact.geom) for contact in data.contact]
        for name, part_name, _, _, expected in probes:
            found = any(
                name in pair
                and any(other.startswith(f"part.{part_name}.collision.") for other in pair)
                for pair in pairs
            )
            self.assertEqual(found, expected, name)

    def test_native_initial_contact_refuses_a_changed_static_stock_obstruction(self):
        root = ET.fromstring(SCENE.read_bytes())
        ET.SubElement(
            root.find("worldbody"),
            "geom",
            name="stock-obstruction",
            type="box",
            pos="-12.3 3.5 .04",
            size=".2 .2 .04",
            rgba=".5 .5 .5 1",
        )
        scene = ET.tostring(root, encoding="unicode")
        digest = hashlib.sha256(scene.encode()).hexdigest()
        stock = json.loads(STOCK.read_bytes())
        stock["static_scene_sha256"] = digest
        construction = load_stock(json.dumps(stock).encode())
        with self.assertRaises(PhysicsError) as caught:
            World(
                "obstructed-stock",
                profile=load_profile(PROFILE),
                static_scene_mjcf=scene,
                static_scene_sha256=digest,
                construction=construction,
            )
        self.assertEqual(caught.exception.reason, "INITIAL_PART_CONTACT")

    def test_robot_motion_and_stock_share_one_clock_and_default_g1_is_unchanged(self):
        original = make_world(None)
        self.assertEqual(
            original.model_sha256,
            "5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98",
        )
        self.assertEqual(len(original.snapshot().presentation), 21)
        self.assertEqual(original.visual_meshes(), ())
        world = make_world(self.construction)
        for name in ("C1", "C2"):
            world.submit(
                MotionCommand(f"stock-{name}", name, "navigate", f"work-{name.lower()}", 5000, 0.6)
            )
        final = world.step(4600)
        self.assertEqual(len(final.presentation), 49)
        self.assertEqual({sample.tick for sample in final.robots}, {4600})
        for name in ("C1", "C2"):
            sample = world.observe(name)
            self.assertGreater(sample.pose.x_m, 0.9)
            self.assertLess(sample.speed_m_s, 0.025)
            self.assertEqual(world.command_status(f"stock-{name}").phase, "COMPLETED")

    def test_frozen_stock_and_package_refuse_missing_mismatched_or_unsafe_inputs(self):
        original = json.loads(STOCK.read_bytes())
        for change in ("missing", "duplicate", "overlap", "height", "unknown"):
            data = json.loads(STOCK.read_bytes())
            if change == "missing":
                data["parts"].pop()
            elif change == "duplicate":
                data["parts"][1] = data["parts"][0]
            elif change == "overlap":
                data["parts"][1]["pose"] = data["parts"][0]["pose"]
            elif change == "height":
                data["parts"][0]["pose"]["xyz_m"][2] = 2
            else:
                data["effect_verified"] = True
            with self.subTest(change=change), self.assertRaises(PhysicsError):
                load_stock(json.dumps(data).encode())
        with self.assertRaises(PhysicsError):
            Construction.load(
                EXPORT,
                manifest_sha256=MANIFEST_SHA,
                stock=STOCK.read_bytes(),
                stock_sha256="0" * 64,
            )
        original["static_scene_sha256"] = "0" * 64
        with self.assertRaises(PhysicsError):
            make_world(load_stock(json.dumps(original).encode()))
        with tempfile.TemporaryDirectory() as directory:
            copied = Path(directory) / "export"
            shutil.copytree(EXPORT, copied)
            part = copied / "parts/solar-01.panel.step"
            part.write_bytes(part.read_bytes() + b"changed")
            with self.assertRaises(PhysicsError):
                load_stock(export=copied)
            part.unlink()
            with self.assertRaises(PhysicsError):
                load_stock(export=copied)
            part.symlink_to(EXPORT / "parts/solar-01.panel.step")
            with self.assertRaises(PhysicsError):
                load_stock(export=copied)


def quaternion_matrix(quaternion):
    x, y, z, w = quaternion
    return np.array(
        (
            (1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)),
            (2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)),
            (2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)),
        )
    )


if __name__ == "__main__":
    unittest.main()
