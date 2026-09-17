"""Explicit installed native tuples selected by their authenticated profile digest.

No caller path, pose or arbitrary profile is accepted. The existing model digest
binds the resulting geometry and stock poses. Original CAD/stock bytes are
separately pinned below; cooking source is retained in the native cut identity.
"""

from pathlib import Path

from tools.swarm import import_assets as assets
from .profiles import PhysicsError, load_profile

ROOT = Path(__file__).resolve().parents[3]
CONSTRUCTION_PROFILE = "6c0ca0d01f77e5fd5e466080bc863685dd8df27db88cdfd58b6f75d900eae620"
CONSTRUCTION_STOCK = "24068c7428283897abe14f329e66ac0d0a912a84f4a62bc43fe9ed856ba0203b"
CAD_MANIFEST = "27a32cf8dad209083a6d983e99ec28deb75c7918c2dd15f3ad6c790d58c1d7a7"


def registered_profile(digest: bytes):
    try:
        if digest.hex() == CONSTRUCTION_PROFILE:
            profile = load_profile(ROOT / "demo/swarm/physics/construction-v1/profile.json")
        else:
            profile = load_profile()
    except OSError:
        raise PhysicsError("UNSUPPORTED_PROFILE", "PROFILE_UNAVAILABLE") from None
    if profile.sha256 != digest.hex():
        raise PhysicsError("UNSUPPORTED_PROFILE", "PROFILE_MISMATCH")
    return profile


def registered_construction(profile):
    if profile.sha256 != CONSTRUCTION_PROFILE:
        return None
    # Import the locked CAD runtime only for this explicitly selected profile.
    from .construction import Construction

    directory = ROOT / "demo/swarm/physics/construction-v1"
    try:
        with (
            assets.directory(directory) as parent,
            assets.local_file(parent, "stock.json") as source,
        ):
            stock = source.read(65_537)
    except (OSError, assets.ImportFailure):
        raise PhysicsError("INVALID_CONSTRUCTION", "PINNED_STOCK_UNAVAILABLE") from None
    return Construction.load(
        ROOT / "demo/swarm/cad/design-v1/export",
        manifest_sha256=CAD_MANIFEST,
        stock=stock,
        stock_sha256=CONSTRUCTION_STOCK,
    )


MECHANISM_PROFILE = "3828591840edae07b9aa1b40b3964ba4bc5522a1ee3525499d60d2673e3abfb8"
LIFT_TARGETS = {"travel": 0.25, "load": 0.0}


def registered_mechanisms(digest: bytes):
    if not digest:
        return None
    if digest.hex() != MECHANISM_PROFILE:
        raise PhysicsError("UNSUPPORTED_PROFILE", "MECHANISM_PROFILE_MISMATCH")
    from .mechanisms import Mechanisms

    try:
        raw = (ROOT / "demo/swarm/robots/mechanisms-v1.json").read_bytes()
    except OSError:
        raise PhysicsError("UNSUPPORTED_PROFILE", "MECHANISM_PROFILE_UNAVAILABLE") from None
    return Mechanisms.load(raw, expected_sha256=MECHANISM_PROFILE)
