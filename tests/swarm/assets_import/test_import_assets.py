"""Public local-import CLI contract; fixtures are original authored test data."""

import hashlib
import json
from pathlib import Path
import subprocess
import struct
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[3]
IMPORTER = ROOT / "tools/swarm/import_assets.py"


class AssetImportTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(dir=Path(tempfile.gettempdir()).resolve())
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.source = self.root / "source"
        self.source.mkdir()
        self.workspace = self.root / "workspace"
        self.config = self.root / "run-config.json"
        self.config.write_text(
            json.dumps(
                {
                    "workspace": str(self.workspace),
                    "scene_root": str(self.source),
                    "allow_dependency_download": True,
                    "max_asset_bytes": 1024 * 1024,
                    "max_total_asset_bytes": 2 * 1024 * 1024,
                    "max_scene_extent_m": 50,
                }
            )
        )
        self.manifest = {
            "schema_version": "engram.swarm-demo/scene.v1",
            "asset_schema_version": "engram.swarm-demo/asset.v1",
            "scene_id": "authored-import-test",
            "source_kind": "AUTHORED",
            "units": "m",
            "up_axis": "Z",
            "assets": [],
            "physics_recipe_path": "scene.xml",
            "view_from_scene": {
                "position_m": [0, 0, 0],
                "quaternion_xyzw": [-0.7071067811865475, 0, 0, 0.7071067811865476],
            },
            "work_zones": [
                {
                    "id": "pad",
                    "center": {"position_m": [0, 0, 0], "quaternion_xyzw": [0, 0, 0, 1]},
                    "half_extents_m": [2, 3, 0.1],
                }
            ],
            "evidence_class": "PREPARED_SIMULATION_ASSET",
        }
        self.add_asset(
            "RIGHTS.txt",
            b"Original test data by Engram contributors. Apache-2.0.\n",
            "RIGHTS_DOCUMENT",
        )
        self.add_asset(
            "scene.xml",
            b'<mujoco><worldbody><geom type="plane" size="2 3 .1"/></worldbody></mujoco>\n',
            "PHYSICS_RECIPE",
        )

    def add_asset(self, path, content, kind):
        target = self.source / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(content)
        entry = {
            "path": path,
            "sha256": hashlib.sha256(content).hexdigest(),
            "size_bytes": len(content),
            "provenance": "AUTHORED",
            "kind": kind,
            "license_note": "Original test fixture; not a full prepared worksite.",
            "rights": {
                "status": "PERMITTED",
                "holder": "Engram contributors",
                "license_id": "Apache-2.0",
                "redistribution_allowed": True,
                "evidence_path": "RIGHTS.txt",
            },
        }
        self.manifest["assets"].append(entry)
        return entry

    def invoke(self, raw_manifest=None):
        manifest_path = self.source / "scene-package.json"
        manifest_path.write_text(
            raw_manifest if raw_manifest is not None else json.dumps(self.manifest)
        )
        return subprocess.run(
            [sys.executable, str(IMPORTER), str(manifest_path), str(self.config)],
            capture_output=True,
            text=True,
            check=False,
        )

    def test_import_publishes_exact_local_bytes_and_repeats_idempotently(self):
        first = self.invoke()
        self.assertEqual(first.returncode, 0, first.stderr)
        receipt = json.loads(first.stdout)
        self.assertEqual(receipt["status"], "IMPORTED")
        cache = Path(receipt["asset_root"])
        self.assertEqual(cache.parent, self.workspace / "assets")
        self.assertEqual(
            (cache / "scene.xml").read_bytes(), (self.source / "scene.xml").read_bytes()
        )
        second = self.invoke()
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(json.loads(second.stdout)["scene_hash"], receipt["scene_hash"])

    def assert_blocked(self, reason):
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertEqual(json.loads(result.stdout)["error"]["reason"], reason)
        if (self.workspace / "assets").exists():
            self.assertFalse(any(p.is_dir() for p in (self.workspace / "assets").iterdir()))

    def test_unknown_rights_cannot_publish_even_with_a_license_note(self):
        self.manifest["assets"][1]["rights"]["status"] = "UNKNOWN"
        self.assert_blocked("ASSET_RIGHTS_UNRESOLVED")

    def test_nonunit_quaternion_is_not_a_coordinate_transform(self):
        self.manifest["work_zones"][0]["center"]["quaternion_xyzw"] = [0, 0, 0, 0]
        self.assert_blocked("COORDINATE_TRANSFORM_INVALID")

    def test_mujoco_recipe_cannot_load_unlisted_or_network_assets(self):
        self.manifest["assets"].pop()
        self.add_asset(
            "scene.xml",
            b'<mujoco><include file="https://example.invalid/remote.xml"/></mujoco>',
            "PHYSICS_RECIPE",
        )
        self.assert_blocked("ASSET_REFERENCE_UNSAFE")

    def add_glb(self, content):
        content = json.dumps({"asset": {"version": "2.0"}, **content}).encode()
        content += b" " * (-len(content) % 4)
        glb = struct.pack("<4sII", b"glTF", 2, 20 + len(content))
        glb += struct.pack("<I4s", len(content), b"JSON") + content
        self.add_asset("model.glb", glb, "MESH_GLB")

    def test_glb_cannot_load_an_external_texture(self):
        self.add_glb({"images": [{"uri": "https://example.invalid/texture.png"}]})
        self.assert_blocked("ASSET_REFERENCE_UNSAFE")

    def test_glb_negative_scale_cannot_change_scene_handedness(self):
        self.add_glb({"nodes": [{"scale": [-1, 1, 1]}]})
        self.assert_blocked("COORDINATE_TRANSFORM_INVALID")

    def test_rotated_work_zone_must_fit_configured_spatial_bound(self):
        zone = self.manifest["work_zones"][0]
        zone["center"]["position_m"] = [47, 0, 0]
        zone["center"]["quaternion_xyzw"] = [0, 0, 0.3826834323650898, 0.9238795325112867]
        self.assert_blocked("SCENE_EXTENT_EXCEEDED")

    def test_splat_version_is_explicitly_supported(self):
        metadata = json.dumps(
            {"version": 99, "type": "gsplat", "count": 0, "allChunkBytes": 0, "chunks": []}
        ).encode()
        self.add_asset(
            "scene.rad", b"RAD0" + struct.pack("<I", len(metadata)) + metadata, "SPLAT_RAD"
        )
        self.assert_blocked("ASSET_FORMAT_UNSUPPORTED")

    def test_duplicate_json_keys_are_not_silently_reinterpreted(self):
        raw = json.dumps(self.manifest).replace('"up_axis": "Z"', '"up_axis": "Y", "up_axis": "Z"')
        result = self.invoke(raw)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertEqual(json.loads(result.stdout)["error"]["reason"], "INVALID_JSON")

    def test_executable_suffix_cannot_be_disguised_as_rights_evidence(self):
        self.add_asset("postinstall.sh", b"#!/bin/sh\nprintf unwanted\n", "RIGHTS_DOCUMENT")
        self.assert_blocked("ASSET_FORMAT_UNSUPPORTED")

    def test_physics_recipe_must_name_a_listed_recipe(self):
        self.manifest["physics_recipe_path"] = "missing.xml"
        self.assert_blocked("PHYSICS_RECIPE_MISSING")

    def test_extra_cache_file_is_a_conflict_and_is_never_overwritten(self):
        first = self.invoke()
        self.assertEqual(first.returncode, 0, first.stdout)
        cache = Path(json.loads(first.stdout)["asset_root"])
        extra = cache / "unlisted.txt"
        extra.write_bytes(b"do not overwrite")
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertEqual(json.loads(result.stdout)["error"]["reason"], "CACHE_CONFLICT")
        self.assertEqual(extra.read_bytes(), b"do not overwrite")

    def test_changed_bytes_never_publish_and_remove_partial_stage(self):
        (self.source / "scene.xml").write_bytes(b"?" * self.manifest["assets"][1]["size_bytes"])
        self.assert_blocked("ASSET_DIGEST_MISMATCH")

    def test_declared_byte_limits_are_enforced_before_copy(self):
        config = json.loads(self.config.read_text())
        config["max_total_asset_bytes"] = 1
        self.config.write_text(json.dumps(config))
        self.assert_blocked("ASSET_SIZE_LIMIT")

    def test_source_file_symlink_cannot_escape_cache(self):
        target = self.root / "outside.xml"
        (self.source / "scene.xml").rename(target)
        (self.source / "scene.xml").symlink_to(target)
        self.assert_blocked("LOCAL_INPUT_UNAVAILABLE")

    def test_symlink_ancestor_in_scene_root_is_refused(self):
        alias = self.root / "alias"
        alias.symlink_to(self.root, target_is_directory=True)
        config = json.loads(self.config.read_text())
        config["scene_root"] = str(alias / "source")
        self.config.write_text(json.dumps(config))
        self.assert_blocked("LOCAL_INPUT_UNAVAILABLE")

    def test_symlink_ancestor_in_workspace_cannot_redirect_writes(self):
        outside = self.root / "outside"
        outside.mkdir()
        alias = self.root / "alias"
        alias.symlink_to(outside, target_is_directory=True)
        config = json.loads(self.config.read_text())
        config["workspace"] = str(alias / "workspace")
        self.config.write_text(json.dumps(config))
        self.assert_blocked("LOCAL_INPUT_UNAVAILABLE")
        self.assertEqual(list(outside.iterdir()), [])

    def test_parent_path_is_not_a_local_asset(self):
        self.manifest["assets"][1]["path"] = "../scene.xml"
        self.assert_blocked("SCENE_SCHEMA_INVALID")

    def test_y_up_cannot_replace_canonical_scene_axes(self):
        self.manifest["up_axis"] = "Y"
        self.assert_blocked("SCENE_SCHEMA_INVALID")

    def test_missing_local_file_is_not_fetched_from_informational_url(self):
        self.manifest["assets"][1]["source_url"] = "https://example.invalid/scene.xml"
        (self.source / "scene.xml").unlink()
        self.assert_blocked("LOCAL_INPUT_UNAVAILABLE")

    def test_gltf_extensions_are_explicitly_refused(self):
        self.add_glb({"extensionsRequired": ["KHR_draco_mesh_compression"]})
        self.assert_blocked("ASSET_FORMAT_UNSUPPORTED")

    def test_rights_assertion_requires_local_hashed_evidence(self):
        self.manifest["assets"][1]["rights"]["evidence_path"] = "unlisted-license.txt"
        self.assert_blocked("ASSET_RIGHTS_EVIDENCE_MISSING")

    def test_nonfinite_json_does_not_enter_manifest(self):
        self.manifest["work_zones"][0]["half_extents_m"][0] = float("inf")
        self.assert_blocked("INVALID_JSON")

    def test_asset_names_cannot_collide_on_case_insensitive_filesystems(self):
        self.add_asset("Scene.xml", b"<mujoco/>", "PHYSICS_RECIPE")
        self.assert_blocked("ASSET_PATH_CONFLICT")

    def test_json_sidecar_cannot_hide_a_runtime_url(self):
        self.add_asset(
            "navmesh.json", b'{"tiles": [{"uri": "https://example.invalid/nav"}]}', "NAVIGATION"
        )
        self.assert_blocked("ASSET_REFERENCE_UNSAFE")

    def test_oversized_json_integer_produces_a_typed_failure(self):
        self.manifest["view_from_scene"]["position_m"][0] = 10**400
        self.assert_blocked("INVALID_JSON")


if __name__ == "__main__":
    unittest.main()
