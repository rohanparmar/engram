"""Installed hash-bound construction/service/charging tuples; no caller paths."""

import hashlib
from pathlib import Path

from tools.swarm import import_assets as assets
from .batteries import MobileBatteryLayout
from .chargers import load_charging_layout
from .energy import load_energy_profile
from .mechanisms import Mechanisms
from .profiles import (
    FULL_CARRIER_PROFILE_SHA256,
    FULL_CARRIER_V2_PROFILE_SHA256,
    FULL_CARRIER_V3_PROFILE_SHA256,
    FULL_CARRIER_V4_PROFILE_SHA256,
    NAVIGATION_PROFILE_SHA256,
    NORTH_LOADED_PROFILE_SHA256,
    MAST_APPROACH_PROFILE_SHA256,
    PhysicsError,
    load_profile_bytes,
)

ROOT = Path(__file__).resolve().parents[3]
PROFILE_SHA256 = "8f30e020e28d65dedb31d3f529b4d499faea448dfdc556abe99d53abee1f4e26"
MANIFEST_SHA256 = "ce4a7f4fe05a6145eb5f6ffa8e28f5c077a2019c46ba1b5b0e218f66806948bc"
DIRECTORY = ROOT / "demo/swarm/physics/construction-service-v1"
FULL_V1_PROFILE_SHA256 = "019e67ca49e75d3a0057366b68b2cb54b08d5694a16f69a145a89574fa3cf7a5"
FULL_V2_PROFILE_SHA256 = "02903c6a442bd1cbfa079dbe4c8ea37eaec5f5b772b24926380ea8349c68008e"
FULL_V3_PROFILE_SHA256 = "86f466dadccd412a7217fdff074c739c93ee044521f76fd645aa969f50f84cb5"
FULL_V4_PROFILE_SHA256 = "b032312ba9335eac151ced41210acada37e0bf912fb8db7a5f3bc5e70278f693"
FULL_V5_PROFILE_SHA256 = "df6ad818f8d6192f48cf0ca8f766adedda9de2c3b748f0a20c641924c5460a31"
FULL_V6_PROFILE_SHA256 = "d7453c9596acd3e3bd496b846e8f833cb2222155c9abec228b17c1428878d5a8"
FULL_V7_PROFILE_SHA256 = "9369c56214f415e378aee1b21a4ec4b8cfc9661be5b7850fa5d9242e061887a9"
FULL_V8_PROFILE_SHA256 = "95c5e020ac6ed0d23a0d4f4ca4cd79bdba31b27c139071a55968efa7efff84d9"
FULL_V9_PROFILE_SHA256 = "60d19ac0aaf30c65e77c5437336756a5efa9c6cfb819c78a8466bc2444ae2ca9"
FULL_V10_PROFILE_SHA256 = "7efd4e7ed24536a7709468f37df0a8c385abe9c23675e7ac9e7b7a7ba3cad162"
FULL_V11_PROFILE_SHA256 = "92dbfd2ded862af1927ee02fb09abea0fe3f7b50ded9b7c3081c106fbadc7e8f"
FULL_V12_PROFILE_SHA256 = "0bfe29fbd1ca6329a5ed5b86acbd3de53c2e88431924c75aa3c262d76addedc0"
FULL_V13_PROFILE_SHA256 = "975f92296ea89d1ca49c2ca97c4c9fbf8c6ee2ac18fb9bff3d5f93781df3b6b8"
FULL_V15_PROFILE_SHA256 = "0e507a3c2b21cb79a603874db23873262fe0121b8cabec449b27d9c6bf019f30"
FULL_V16_PROFILE_SHA256 = "0b6c7e296700cb90b4d36103a30e194751dffbf17fb031ebed21e5de9acb59d8"
FULL_V17_PROFILE_SHA256 = "e1257505aba3632ee8f2d3f943c4e796eebf9aae60d2a946bc6d32025f067311"
FULL_V19_PROFILE_SHA256 = NORTH_LOADED_PROFILE_SHA256
FULL_V20_PROFILE_SHA256 = MAST_APPROACH_PROFILE_SHA256
FULL_PROFILE_SHA256 = "20f2c49637fdb16f1041fc307fbee57e14935ccc287675e602af01d4ac698416"
FULL_MANIFEST_SHA256 = "8bf91c5263667501f51e2ef4ad455dc4a37bd3fba5d8be332be84fa922136205"
FULL_DIRECTORY = ROOT / "demo/swarm/physics/construction-full-v18"
CARRIER_PROFILE_SHA256 = "f6e76b81ad42f9dd39cc0a91ed0cca5f4007612bdb5489c2630a482676dd5488"
CARRIER_BASE_PROFILE_SHA256 = "0bfe29fbd1ca6329a5ed5b86acbd3de53c2e88431924c75aa3c262d76addedc0"
CARRIER_MANIFEST_SHA256 = "7adec51d279348d53393b81f06a72d491351cce253e3884b6d9c5b129d2d2ded"
CARRIER_BALANCED_PROFILE_SHA256 = "a8a3ff9641fc7648cfd4e9d7f5c573e70927c37509e2a1b08837ebfe6c37adb8"
CARRIER_PROFILES = {
    CARRIER_PROFILE_SHA256,
    CARRIER_BALANCED_PROFILE_SHA256,
    FULL_CARRIER_PROFILE_SHA256,
    FULL_CARRIER_V2_PROFILE_SHA256,
    FULL_CARRIER_V3_PROFILE_SHA256,
    FULL_CARRIER_V4_PROFILE_SHA256,
}
FULL_PROFILES = {
    FULL_CARRIER_PROFILE_SHA256,
    FULL_CARRIER_V2_PROFILE_SHA256,
    FULL_CARRIER_V3_PROFILE_SHA256,
    FULL_CARRIER_V4_PROFILE_SHA256,
    NAVIGATION_PROFILE_SHA256,
    FULL_V1_PROFILE_SHA256,
    FULL_V2_PROFILE_SHA256,
    FULL_V3_PROFILE_SHA256,
    FULL_V4_PROFILE_SHA256,
    FULL_V5_PROFILE_SHA256,
    FULL_V6_PROFILE_SHA256,
    FULL_V7_PROFILE_SHA256,
    FULL_V8_PROFILE_SHA256,
    FULL_V9_PROFILE_SHA256,
    FULL_V10_PROFILE_SHA256,
    FULL_V11_PROFILE_SHA256,
    FULL_V12_PROFILE_SHA256,
    FULL_V13_PROFILE_SHA256,
    FULL_V15_PROFILE_SHA256,
    FULL_V16_PROFILE_SHA256,
    FULL_V17_PROFILE_SHA256,
    FULL_V19_PROFILE_SHA256,
    FULL_V20_PROFILE_SHA256,
    FULL_PROFILE_SHA256,
}
INSTALLED_TUPLES = {
    FULL_CARRIER_V4_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-carrier-v4",
        "225e3440de212c4c42bb9ecfea95d4f23c2695a85a77a16c99fbc00ab5070cc9",
    ),
    FULL_V20_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v20",
        "7bfff729db29a7a6466c2fc7d8c5f4553395fd0c7810bb661f27392683673081",
    ),
    FULL_CARRIER_V3_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-carrier-v3",
        "be1e0529dcdad6d27c68e819d9cd013b0949d7f796ca77b1d7c8e477dd05fd2a",
    ),
    FULL_V19_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v19",
        "0fb570b054371f247aa9b4b40f24904442097b65b603e20597b43c6461e215a7",
    ),
    FULL_CARRIER_V2_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-carrier-v2",
        "39003640906be3b84ed4c4df717b628322fdd459eb8e0edc55fb75503a2c93be",
    ),
    FULL_CARRIER_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-carrier-v1",
        "f6deeb4f41937358a8a53ffa1e1e67c0eedf4b41c086e68df087390220fcf650",
    ),
    CARRIER_BALANCED_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-carrier-v3",
        "e5bc8caab3fd0ebe9fc4c540e21995bdb79191a3b4d7c3abaa7abcfd58a40974",
    ),
    CARRIER_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-carrier-v2",
        CARRIER_MANIFEST_SHA256,
    ),
    NAVIGATION_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v14",
        "0ef7f4b6d20805d951fbb6018fc79d4b1a27f8d5f496a03033af99924f6571a4",
    ),
    PROFILE_SHA256: (DIRECTORY, MANIFEST_SHA256),
    FULL_V1_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v1",
        "3603082882c92ad39f5c282d318c0c89448a57764743d7296e903a571b1fa019",
    ),
    FULL_V2_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v2",
        "427612b5a55979f3c031504fef1fcf5a06f59a42a3814799b9022b7307e05341",
    ),
    FULL_V3_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v3",
        "69bc535fbaceeda07a023cbd618e0a76b54e871967d2ae9d8bd7415090bc2f3e",
    ),
    FULL_V4_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v4",
        "5ba380e07eb71ea7e66ec4b8416ab561295eaeb11e16cad6c63c9475ab6bb1b9",
    ),
    FULL_V5_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v5",
        "076dbf4acb49ff2e66a94bcef99e968f6c93f3529fbb37bf64695f42dc55f492",
    ),
    FULL_V6_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v6",
        "5a7698c93bb770437da71defb3570cf835757111c8dd4ef37d4ec0a26c7065bc",
    ),
    FULL_V7_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v7",
        "16b8c722eabaf4eda552952cd0b0cf6c1eca7e272f09b64f79a55d2f22ae4819",
    ),
    FULL_V8_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v8",
        "ac4b8cc0af0e32e50eff67c431d21b8e8a6f2a027f04ff5b828327d04894b8dd",
    ),
    FULL_V9_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v9",
        "481b8827474e69e247920f445a9ba2c157801799b7eaea534e0b10fb189193b3",
    ),
    FULL_V10_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v10",
        "b4ea8f4226803a970b80579dd9041e3b7efcc417e1f889490d2e089986ff7d1f",
    ),
    FULL_V11_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v11",
        "4e14df22ef981ca13dd7e4e1608a751cc4beb4d01844eba4dc9296fefc824907",
    ),
    FULL_V12_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v12",
        "9336465ef42173a7ed7f0f64e84c5ae965e92573c1a280996d54e8776b888e2c",
    ),
    FULL_V13_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v13",
        "08cdf605b47f44f7edc489e7a238fccac85b072abaea6abe189a09e91d1bb385",
    ),
    FULL_V15_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v15",
        "7a60be7400ef675d99f8a6da87ea0c4b0058f1869a8154777423d5918afcd5db",
    ),
    FULL_V16_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v16",
        "d46597afe2d47b4aeb82ffeb6b5f0d467acdd3554455519bd27a906bdef2258f",
    ),
    FULL_V17_PROFILE_SHA256: (
        ROOT / "demo/swarm/physics/construction-full-v17",
        "4481f60117e7948dace8730db95f59de8e436bf1f24d3c11f67be869e65fc938",
    ),
    FULL_PROFILE_SHA256: (FULL_DIRECTORY, FULL_MANIFEST_SHA256),
}


def _read(directory, name, digest, limit=65536):
    try:
        with assets.directory(directory) as parent, assets.local_file(parent, name) as source:
            raw = source.read(limit + 1)
    except (OSError, assets.ImportFailure):
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_MATERIAL_UNAVAILABLE") from None
    if len(raw) > limit or hashlib.sha256(raw).hexdigest() != digest:
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_MATERIAL_MISMATCH")
    return raw


def construction_service_components(profile_digest: bytes):
    """Return trusted World constructor inputs for an exact installed tuple.

    Original CAD stock poses/shapes remain unchanged. These inputs contain no
    command, execution grant, verified effect or hidden preassembled result.
    """
    if not isinstance(profile_digest, bytes) or profile_digest.hex() not in INSTALLED_TUPLES:
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_PROFILE_MISMATCH")
    directory, manifest_digest = INSTALLED_TUPLES[profile_digest.hex()]
    manifest = assets.strict_json(_read(directory, "manifest.json", manifest_digest))
    raw = {
        name: _read(directory, name, manifest["files"][name])
        for name in ("profile.json", "stock.json", "battery.json", "energy.json", "charging.json")
    }
    profile = load_profile_bytes(raw["profile.json"])
    if profile.sha256 != profile_digest.hex():
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_PROFILE_MISMATCH")
    scene = _read(
        ROOT / "demo/swarm/assets/authored-worksite-v1", "scene.xml", manifest["scene_sha256"]
    )
    mechanism = _read(
        ROOT / "demo/swarm/robots",
        "mechanisms-v4.json"
        if profile.sha256 in FULL_PROFILES | CARRIER_PROFILES
        else "mechanisms-v3.json",
        manifest["mechanisms_sha256"],
    )
    from .construction import Construction

    construction = Construction.load(
        ROOT / "demo/swarm/cad/design-v1/export",
        manifest_sha256=manifest["cad_manifest_sha256"],
        stock=raw["stock.json"],
        stock_sha256=manifest["files"]["stock.json"],
    )
    components = dict(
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

    if profile.sha256 in CARRIER_PROFILES:
        from engram_swarm.cad.types import Pose
        from engram_swarm.controllers.carrier import CarrierSupportTarget

        target = assets.strict_json(
            _read(directory, "carrier.json", manifest["files"]["carrier.json"])
        )
        components["carrier_supports"] = (
            CarrierSupportTarget(
                target["name"],
                target["carrier_name"],
                target["part_name"],
                Pose(tuple(target["pose"]["xyz_m"]), tuple(target["pose"]["quaternion_xyzw"])),
            ),
        )
        from engram_swarm.controllers.manipulation import SupportTarget

        floors = assets.strict_json(
            _read(directory, "floor-targets.json", manifest["files"]["floor-targets.json"])
        )
        components["support_targets"] = tuple(
            SupportTarget(
                row["name"],
                row["part_name"],
                Pose(tuple(row["pose"]["xyz_m"]), tuple(row["pose"]["quaternion_xyzw"])),
                "floor",
            )
            for row in floors
        )
        components["loaded_single_yaw_rate_rad_s"] = 0.08
        components["stow_after_release"] = True
        components["release_stow_part_names"] = (target["part_name"],)
        if profile.sha256 == CARRIER_BALANCED_PROFILE_SHA256:
            lateral = assets.strict_json(
                _read(
                    directory, "pickup-trajectory.json", manifest["files"]["pickup-trajectory.json"]
                )
            )
            components["pickup_lateral_targets"] = tuple(sorted(lateral.items()))
    if profile.sha256 in FULL_PROFILES:
        from engram_swarm.cad.types import Pose
        from engram_swarm.controllers.manipulation import SupportTarget

        routes = installed_full_routes(profile.sha256)
        components["loaded_single_yaw_rate_rad_s"] = routes.get(
            "loaded_single_yaw_rate_rad_s", 0.15
        )
        components["loaded_settle_band_alignment"] = routes.get(
            "loaded_settle_band_alignment", False
        )
        components["loaded_stopped_target_settling"] = routes.get(
            "loaded_stopped_target_settling", False
        )
        if "pickup_lateral_targets" in routes:
            components["pickup_lateral_targets"] = tuple(
                sorted(routes["pickup_lateral_targets"].items())
            )
        components["stow_after_release"] = routes.get("stow_after_release", False)
        components["proximity_self_filter"] = routes.get("proximity_self_filter", False)
        if "pickup_clearance_part_names" in routes:
            names = routes["pickup_clearance_part_names"]
            if names != ["solar-01.mast", "solar-02.mast", "solar-03.mast", "solar-04.mast"]:
                raise PhysicsError("UNSUPPORTED_PROFILE", "CONSTRUCTION_PICKUP_SCOPE")
            components["pickup_clearance_part_names"] = tuple(names)
        if "release_stow_part_names" in routes:
            names = routes["release_stow_part_names"]
            expected = sorted(part.part.part_name for part in construction.parts)
            if names != expected:
                raise PhysicsError("UNSUPPORTED_PROFILE", "CONSTRUCTION_RELEASE_SCOPE")
            components["release_stow_part_names"] = tuple(names)
        components["support_targets"] = tuple(
            SupportTarget(
                parent["destination_name"],
                parent["part_name"],
                Pose(
                    tuple(parent["target_pose"]["xyz_m"]),
                    tuple(parent["target_pose"]["quaternion_xyzw"]),
                ),
                "floor",
            )
            for parent in routes["parents"]
            if parent.get("part_name", "").endswith(".base")
        )
    return components


def installed_full_routes(profile_digest=FULL_PROFILE_SHA256):
    if profile_digest not in FULL_PROFILES:
        raise PhysicsError("UNSUPPORTED_PROFILE", "COMPOSITION_PROFILE_MISMATCH")
    directory, digest = INSTALLED_TUPLES[profile_digest]
    manifest = assets.strict_json(_read(directory, "manifest.json", digest))
    return assets.strict_json(
        _read(directory, "routes.json", manifest["files"]["routes.json"], 1048576)
    )
