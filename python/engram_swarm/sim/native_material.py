"""Explicit installed native tuples selected by their authenticated profile digest.

No caller path, pose or arbitrary profile is accepted. The existing model digest
binds the resulting geometry and stock poses. Original CAD/stock bytes are
separately pinned below; cooking source is retained in the native cut identity.
"""

from pathlib import Path

from tools.swarm import import_assets as assets
from .profiles import PhysicsError, load_profile

ROOT = Path(__file__).resolve().parents[3]
MANIPULATION_PROFILE = "d81cbd58ad54cf25e560660a2b0d788cc7ac862faa308624f08260596d060f98"
MANIPULATION_STOCK = "04ccfdea8d9b8aa03b68f516c0df9b6a62c163ba6d9f948c2cad425c3ef7c88c"
CONSTRUCTION_PROFILE = "6c0ca0d01f77e5fd5e466080bc863685dd8df27db88cdfd58b6f75d900eae620"
CONSTRUCTION_STOCK = "24068c7428283897abe14f329e66ac0d0a912a84f4a62bc43fe9ed856ba0203b"
CAD_MANIFEST = "27a32cf8dad209083a6d983e99ec28deb75c7918c2dd15f3ad6c790d58c1d7a7"


def registered_profile(digest: bytes):
    from .composition import INSTALLED_TUPLES

    try:
        if digest.hex() in INSTALLED_TUPLES:
            profile = load_profile(INSTALLED_TUPLES[digest.hex()][0] / "profile.json")
        elif digest.hex() == MANIPULATION_PROFILE:
            profile = load_profile(
                ROOT / "demo/swarm/physics/manipulation-commissioning-v1/profile.json"
            )
        elif digest.hex() == CONSTRUCTION_PROFILE:
            profile = load_profile(ROOT / "demo/swarm/physics/construction-v1/profile.json")
        else:
            profile = load_profile()
    except OSError:
        raise PhysicsError("UNSUPPORTED_PROFILE", "PROFILE_UNAVAILABLE") from None
    if profile.sha256 != digest.hex():
        raise PhysicsError("UNSUPPORTED_PROFILE", "PROFILE_MISMATCH")
    return profile


def registered_construction(profile):
    from .composition import INSTALLED_TUPLES, construction_service_components

    if profile.sha256 in INSTALLED_TUPLES:
        return construction_service_components(bytes.fromhex(profile.sha256))["construction"]
    if profile.sha256 == MANIPULATION_PROFILE:
        return registered_manipulation_construction(profile)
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


MECHANISM_PROFILE = "3481a3b6b409ebe1f739d32895b922ad628765098737a1ef4872c834609c2b1f"
MECHANISM_PROFILE_V2 = "6f758edd54b6ee45dbdb45033a34c3bea4acdb0d3866a7133ce1ec408358137f"
LEGACY_MECHANISM_PROFILE = "e1055f863c2f16b607360e159743d39ad8ebebb8a29d6d90fb3039153210bc98"
MECHANISM_PROFILE_V4 = "b631e54bd9f3a9076e566456174d5561056c9acfda397e24901e2b3e219ced8f"
LIFT_TARGETS = {"travel": 0.25, "load": 0.0}


def registered_mechanisms(digest: bytes):
    if not digest:
        return None
    if digest.hex() not in {
        MECHANISM_PROFILE,
        MECHANISM_PROFILE_V2,
        MECHANISM_PROFILE_V4,
        LEGACY_MECHANISM_PROFILE,
    }:
        raise PhysicsError("UNSUPPORTED_PROFILE", "MECHANISM_PROFILE_MISMATCH")
    from .mechanisms import Mechanisms

    try:
        version = {
            LEGACY_MECHANISM_PROFILE: "v1",
            MECHANISM_PROFILE_V2: "v2",
            MECHANISM_PROFILE: "v3",
            MECHANISM_PROFILE_V4: "v4",
        }[digest.hex()]
        raw = (ROOT / f"demo/swarm/robots/mechanisms-{version}.json").read_bytes()
    except OSError:
        raise PhysicsError("UNSUPPORTED_PROFILE", "MECHANISM_PROFILE_UNAVAILABLE") from None
    return Mechanisms.load(raw, expected_sha256=digest.hex())


def registered_manipulation_construction(profile):
    """One immutable offline workcell; default loose stock qualification is unchanged."""
    from dataclasses import replace
    import hashlib
    import json
    from engram_swarm.cad.types import Pose

    if profile.sha256 != MANIPULATION_PROFILE:
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMMISSIONING_PROFILE_MISMATCH")
    original = registered_construction(registered_profile(bytes.fromhex(CONSTRUCTION_PROFILE)))
    directory = ROOT / "demo/swarm/physics/manipulation-commissioning-v1"
    try:
        with (
            assets.directory(directory) as parent,
            assets.local_file(parent, "commissioning.json") as source,
        ):
            raw = source.read(16385)
        if hashlib.sha256(raw).hexdigest() != MANIPULATION_STOCK:
            raise PhysicsError("INVALID_CONSTRUCTION", "COMMISSIONING_DIGEST_MISMATCH")
        configuration = assets.strict_json(raw)
        if configuration["source_stock_sha256"] != original.stock_sha256:
            raise PhysicsError("INVALID_CONSTRUCTION", "COMMISSIONING_SOURCE_MISMATCH")
        poses = {
            item["part_name"]: Pose(tuple(item["xyz_m"]), tuple(item["quaternion_xyzw"]))
            for item in configuration["placements"]
        }
        source = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        digest = hashlib.sha256(
            json.dumps(
                {
                    "version": "manipulation-commissioning.v1",
                    "original": original.sha256,
                    "profile": profile.sha256,
                    "placements": MANIPULATION_STOCK,
                    "source": source,
                },
                sort_keys=True,
                separators=(",", ":"),
            ).encode()
        ).hexdigest()
        return replace(
            original,
            parts=tuple(
                replace(part, pose=poses[part.part.part_name])
                if part.part.part_name in poses
                else part
                for part in original.parts
            ),
            sha256=digest,
            stock_sha256=MANIPULATION_STOCK,
            source_profile_sha256=profile.sha256,
            source_sha256=source,
        )
    except (OSError, assets.ImportFailure, KeyError, TypeError):
        raise PhysicsError("INVALID_CONSTRUCTION", "COMMISSIONING_UNAVAILABLE") from None
