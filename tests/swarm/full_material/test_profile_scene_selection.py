"""Requested registered full profiles bind their actual imported scene package."""

import base64
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim.bootstrap import validate_scene
from engram_swarm.sim.composition import (
    FULL_PROFILE_SHA256,
    FULL_V12_PROFILE_SHA256,
    FULL_V15_PROFILE_SHA256,
    FULL_V16_PROFILE_SHA256,
    FULL_V17_PROFILE_SHA256,
    FULL_V19_PROFILE_SHA256,
    FULL_V20_PROFILE_SHA256,
    INSTALLED_TUPLES,
    NAVIGATION_PROFILE_SHA256,
)
from tools.swarm.import_assets import import_assets
from tools.swarm.launch import new_identity
from tools.swarm.prepare_construction import ROOT, prepare_material


class RequestedProfileSceneTests(unittest.TestCase):
    def test_actual_imports_match_each_requested_registered_full_profile(self):
        for digest in (
            FULL_V12_PROFILE_SHA256,
            NAVIGATION_PROFILE_SHA256,
            FULL_V15_PROFILE_SHA256,
            FULL_V16_PROFILE_SHA256,
            FULL_V17_PROFILE_SHA256,
            FULL_V19_PROFILE_SHA256,
            FULL_V20_PROFILE_SHA256,
            FULL_PROFILE_SHA256,
        ):
            with self.subTest(profile=digest), tempfile.TemporaryDirectory() as temporary:
                directory = Path(temporary).resolve()
                scene_name = INSTALLED_TUPLES[digest][0].name.replace(
                    "construction-full-", "construction-full-worksite-"
                )
                source = ROOT / "demo/swarm/assets" / scene_name
                settings = directory / "import.json"
                settings.write_text(
                    json.dumps(
                        {
                            "workspace": str(directory / "cache"),
                            "scene_root": str(source),
                            "allow_dependency_download": False,
                            "max_asset_bytes": 16 * 1024**2,
                            "max_total_asset_bytes": 32 * 1024**2,
                            "max_scene_extent_m": 100,
                        }
                    )
                )
                imported = import_assets(source / "scene-package.json", settings)
                material = prepare_material(
                    new_identity("requested-scene", valid_for_seconds=1800), profile_sha256=digest
                )
                config = wire.GatewayInitialize.FromString(
                    base64.b64decode(material["native_initialize"])
                )
                actual = validate_scene(
                    Path(imported["asset_root"]),
                    config,
                    hashlib.sha256(config.SerializeToString(deterministic=True)).digest(),
                )
                self.assertEqual(actual.sha256, digest)
