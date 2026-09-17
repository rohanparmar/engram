"""Explicit installed offline workcell; no test monkeypatch or runtime pose edit."""

import hashlib

from engram_swarm.sim import World
from engram_swarm.sim.native_material import (
    MANIPULATION_PROFILE,
    MECHANISM_PROFILE,
    registered_construction,
    registered_mechanisms,
    registered_profile,
)
from tests.swarm.physics.test_construction import SCENE


def commissioned_world():
    profile = registered_profile(bytes.fromhex(MANIPULATION_PROFILE))
    return World(
        "single-mast-commissioning",
        profile=profile,
        construction=registered_construction(profile),
        mechanisms=registered_mechanisms(bytes.fromhex(MECHANISM_PROFILE)),
        static_scene_mjcf=SCENE.read_text(),
        static_scene_sha256=hashlib.sha256(SCENE.read_bytes()).hexdigest(),
    )
