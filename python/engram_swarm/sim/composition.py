"""One installed, hash-bound construction/service/charging tuple; no caller paths."""

import hashlib
from pathlib import Path

from tools.swarm import import_assets as assets
from .batteries import MobileBatteryLayout
from .chargers import load_charging_layout
from .energy import load_energy_profile
from .mechanisms import Mechanisms
from .profiles import PhysicsError, load_profile_bytes

ROOT = Path(__file__).resolve().parents[3]
PROFILE_SHA256 = "8f30e020e28d65dedb31d3f529b4d499faea448dfdc556abe99d53abee1f4e26"
MANIFEST_SHA256 = "ce4a7f4fe05a6145eb5f6ffa8e28f5c077a2019c46ba1b5b0e218f66806948bc"
DIRECTORY = ROOT / "demo/swarm/physics/construction-service-v1"


def _read(directory, name, digest):
    try:
        with assets.directory(directory) as parent, assets.local_file(parent, name) as source:
            raw = source.read(65537)
    except (OSError, assets.ImportFailure):
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_MATERIAL_UNAVAILABLE") from None
    if len(raw) > 65536 or hashlib.sha256(raw).hexdigest() != digest:
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_MATERIAL_MISMATCH")
    return raw


def construction_service_components(profile_digest: bytes):
    """Return trusted World constructor inputs for the one exact installed tuple.

    Original CAD stock poses/shapes remain unchanged. These inputs contain no
    command, execution grant, verified effect or hidden preassembled result.
    """
    if not isinstance(profile_digest, bytes) or profile_digest.hex() != PROFILE_SHA256:
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_PROFILE_MISMATCH")
    manifest = assets.strict_json(_read(DIRECTORY, "manifest.json", MANIFEST_SHA256))
    raw = {
        name: _read(DIRECTORY, name, manifest["files"][name])
        for name in ("profile.json", "stock.json", "battery.json", "energy.json", "charging.json")
    }
    profile = load_profile_bytes(raw["profile.json"])
    if profile.sha256 != PROFILE_SHA256:
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_PROFILE_MISMATCH")
    scene = _read(
        ROOT / "demo/swarm/assets/authored-worksite-v1", "scene.xml", manifest["scene_sha256"]
    )
    mechanism = _read(
        ROOT / "demo/swarm/robots", "mechanisms-v3.json", manifest["mechanisms_sha256"]
    )
    from .construction import Construction

    construction = Construction.load(
        ROOT / "demo/swarm/cad/design-v1/export",
        manifest_sha256=manifest["cad_manifest_sha256"],
        stock=raw["stock.json"],
        stock_sha256=manifest["files"]["stock.json"],
    )
    return dict(
        profile=profile,
        static_scene_mjcf=scene.decode(),
        static_scene_sha256=manifest["scene_sha256"],
        construction=construction,
        mechanisms=Mechanisms.load(mechanism, expected_sha256=manifest["mechanisms_sha256"]),
        battery_layout=MobileBatteryLayout.load(
            raw["battery.json"], expected_sha256=manifest["files"]["battery.json"]
        ),
        energy_profile=load_energy_profile(raw["energy.json"]),
        charging_layout=load_charging_layout(raw["charging.json"]),
    )
