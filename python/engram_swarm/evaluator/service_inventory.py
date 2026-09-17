"""Exact declared auxiliary bodies for independent construction inventory checks."""

import hashlib

import mujoco

from engram_swarm.sim.profiles import PhysicsError


def body_signature(model, name):
    """Compiled shape, mass, inertia and connector identity, excluding world pose."""
    try:
        body = model.body(name)
        if (
            body.parentid[0] != 0
            or body.jntnum[0] != 1
            or model.jnt_type[body.jntadr[0]] != mujoco.mjtJoint.mjJNT_FREE
        ):
            return None
        digest = hashlib.sha256()
        for field in ("mass", "ipos", "iquat", "inertia"):
            digest.update(getattr(body, field).tobytes())
        geoms = sorted(
            (
                model.geom(i)
                for i in range(int(body.geomadr[0]), int(body.geomadr[0] + body.geomnum[0]))
            ),
            key=lambda geom: geom.name,
        )
        for geom in geoms:
            if geom.bodyid[0] != body.id:
                return None
            digest.update(geom.name.encode() + b"\0")
            for field in ("type", "size", "pos", "quat", "contype", "conaffinity"):
                digest.update(getattr(geom, field).tobytes())
        sites = sorted(
            (model.site(i) for i in range(model.nsite) if model.site_bodyid[i] == body.id),
            key=lambda site: site.name,
        )
        for site in sites:
            digest.update(site.name.encode() + b"\0")
            digest.update(site.pos.tobytes())
            digest.update(site.quat.tobytes())
        return digest.digest()
    except KeyError:
        return None


def installed_inventory(manifest_sha256):
    if manifest_sha256 is None:
        return {}
    from engram_swarm.sim.composition import (
        MANIFEST_SHA256,
        PROFILE_SHA256,
        construction_service_components,
    )
    from engram_swarm.sim.world import World

    if manifest_sha256 != MANIFEST_SHA256:
        raise PhysicsError("INVALID_EVALUATOR", "SERVICE_MANIFEST_MISMATCH")
    components = construction_service_components(bytes.fromhex(PROFILE_SHA256))
    # Recompile declared source material, never use the evaluated world's
    # current geometry, custody or motion as the expected result.
    reference = World("independent-service-inventory", **components)
    names = ["part." + name for name in components["battery_layout"].packs]
    result = {name: body_signature(reference._model, name) for name in names}
    if len(result) != 10 or any(value is None for value in result.values()):
        raise PhysicsError("INVALID_EVALUATOR", "SERVICE_INVENTORY_MISMATCH")
    return result
