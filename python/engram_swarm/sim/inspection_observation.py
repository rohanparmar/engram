"""Declared ideal I1 camera and contact observations, separate from the grader.

Camera extrinsic is (0,0,1.0) metres in I1's base frame, maximum range 3 m.
Native rays must see an actual collision surface of each named part. Invisible
parts expose identity and visibility only, not hidden pose/velocity/support.
"""

import math
import mujoco
import numpy as np
from .profiles import PhysicsError


def _pose(position, quaternion):
    return dict(
        x_m=float(position[0]),
        y_m=float(position[1]),
        z_m=float(position[2]),
        qx=float(quaternion[1]),
        qy=float(quaternion[2]),
        qz=float(quaternion[3]),
        qw=float(quaternion[0]),
    )


def _released(model, data, body):
    for index in range(model.neq):
        if not data.eq_active[index] or not model.equality(index).name.startswith(
            "lift-connector."
        ):
            continue
        if model.eq_objtype[index] == mujoco.mjtObj.mjOBJ_SITE:
            bodies = [
                model.site_bodyid[model.eq_obj1id[index]],
                model.site_bodyid[model.eq_obj2id[index]],
            ]
        else:
            bodies = [model.eq_obj1id[index], model.eq_obj2id[index]]
        if body in bodies:
            return False
    return True


def observe_inspection(world, assembly_name):
    model, data = world._model, world._data
    if world._construction is None:
        raise PhysicsError("INVALID_INSPECTION", "CONSTRUCTION_REQUIRED")
    parts = sorted(
        (p.part for p in world._construction.parts if p.part.assembly_name == assembly_name),
        key=lambda p: p.part_name,
    )
    if not parts:
        raise PhysicsError("INVALID_INSPECTION", "UNKNOWN_ASSEMBLY")
    camera = model.body("I1.base").id
    origin = data.xpos[camera] + data.xmat[camera].reshape(3, 3) @ np.array((0.0, 0.0, 1.0))
    floor = model.geom("floor").id
    result = []
    for part in parts:
        body = model.body("part." + part.part_name).id
        geoms = [
            i
            for i in range(model.ngeom)
            if model.geom_bodyid[i] == body
            and model.geom(i).name.startswith("part." + part.part_name + ".collision.")
        ]
        visible = False
        distance = 3.0
        for geom in geoms:
            delta = data.geom_xpos[geom] - origin
            length = float(np.linalg.norm(delta))
            if not math.isfinite(length) or not 0 < length <= 3.0:
                continue
            hit = np.full(1, -1, dtype=np.int32)
            observed = float(
                mujoco.mj_ray(model, data, origin, delta / length, None, True, camera, hit)
            )
            if observed >= 0 and hit[0] >= 0 and model.geom_bodyid[hit[0]] == body:
                visible = True
                distance = observed
                break
        reading = dict(
            part_name=part.part_name,
            pose={},
            speed_m_s=0.0,
            angular_speed_rad_s=0.0,
            floor_support_force_n=0.0,
            grasp_released=False,
            visible=visible,
            view_range_m=distance,
        )
        if visible:
            speed = np.zeros(6)
            mujoco.mj_objectVelocity(model, data, mujoco.mjtObj.mjOBJ_BODY, body, speed, 0)
            force = 0.0
            bodies = model.geom_bodyid[data.contact.geom]
            matches = np.flatnonzero(
                ((bodies[:, 0] == body) & (data.contact.geom2 == floor))
                | ((bodies[:, 1] == body) & (data.contact.geom1 == floor))
            )
            for i in matches:
                contact = data.contact[int(i)]
                if contact.dist <= 0 and contact.efc_address >= 0:
                    value = np.zeros(6)
                    mujoco.mj_contactForce(model, data, int(i), value)
                    force += max(0.0, float(value[0]))
            reading.update(
                pose=_pose(data.xpos[body], data.xquat[body]),
                speed_m_s=float(np.linalg.norm(speed[3:])),
                angular_speed_rad_s=float(np.linalg.norm(speed[:3])),
                floor_support_force_n=force,
                grasp_released=_released(model, data, body),
            )
        result.append(reading)
    names = sorted(
        m.mate_name for m in world._construction.mates if m.assembly_name == assembly_name
    )
    return dict(
        assembly_name=assembly_name,
        sensor_pose=_pose(origin, data.xquat[camera]),
        parts=result,
        mates=[world.assembly_mate_readings(name) for name in names],
    )
