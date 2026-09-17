"""Ideal chassis rays exclude the robot's own articulated subtree.

MuJoCo's bodyexclude omits only one exact body. The normal native ray stays the
fast path; a self-link hit needs the nearest visible foreign geometry instead.
Native intersection functions retain real meshes and primitive shapes. No model
or data arrays are changed while sensing.
"""

import math

import mujoco
import numpy as np

from .profiles import PhysicsError


def external_ray(model, data, origin, direction, own_root, maximum):
    # Match native ray_eliminate: a material's alpha overrides the geom alpha.
    visible = model.geom_rgba[:, 3] != 0
    material = np.flatnonzero(model.geom_matid >= 0)
    visible[material] = model.mat_rgba[model.geom_matid[material], 3] != 0
    # The initial native ray consumes visible self geometry too. Validate its
    # inputs before either the native fast path or the foreign-only fallback.
    if (
        not np.isfinite(origin).all()
        or not np.isfinite(direction).all()
        or not np.isfinite(data.geom_xpos[visible]).all()
        or not np.isfinite(data.geom_xmat[visible]).all()
        or not np.isfinite(model.geom_rbound[visible]).all()
        or not np.isfinite(model.geom_size[visible]).all()
    ):
        raise PhysicsError("INVALID_SENSOR", "NONFINITE_RAY_GEOMETRY")
    hit = np.array([-1], dtype=np.int32)
    distance = mujoco.mj_ray(model, data, origin, direction, None, True, own_root, hit)
    if not math.isfinite(distance):
        raise PhysicsError("INVALID_SENSOR", "NONFINITE_RAY")
    roots = model.body_rootid[model.geom_bodyid]
    if hit[0] < 0 or roots[int(hit[0])] != own_root:
        return distance
    foreign = visible & (roots != own_root)
    # Conservative range-only broadphase; exact native intersections choose hits.
    nearby = np.linalg.norm(data.geom_xpos - origin, axis=1) - model.geom_rbound <= maximum + 1e-9
    nearby |= model.geom_type == mujoco.mjtGeom.mjGEOM_PLANE
    nearest = -1.0
    for index in np.flatnonzero(foreign & nearby):
        geom = int(index)
        kind = int(model.geom_type[geom])
        if kind == mujoco.mjtGeom.mjGEOM_MESH:
            value = mujoco.mj_rayMesh(model, data, geom, origin, direction)
        elif kind == mujoco.mjtGeom.mjGEOM_HFIELD:
            value = mujoco.mj_rayHfield(model, data, geom, origin, direction)
        elif kind in (
            mujoco.mjtGeom.mjGEOM_PLANE,
            mujoco.mjtGeom.mjGEOM_SPHERE,
            mujoco.mjtGeom.mjGEOM_CAPSULE,
            mujoco.mjtGeom.mjGEOM_ELLIPSOID,
            mujoco.mjtGeom.mjGEOM_CYLINDER,
            mujoco.mjtGeom.mjGEOM_BOX,
        ):
            value = mujoco.mju_rayGeom(
                data.geom_xpos[geom],
                data.geom_xmat[geom],
                model.geom_size[geom],
                origin,
                direction,
                kind,
            )
        else:
            raise PhysicsError("INVALID_SENSOR", "UNSUPPORTED_RAY_GEOMETRY")
        if not math.isfinite(value):
            raise PhysicsError("INVALID_SENSOR", "NONFINITE_RAY")
        if value >= 0 and (nearest < 0 or value < nearest):
            nearest = value
    return nearest
