"""Read-only named service observations from actual compiled contacts and state."""

import math
import mujoco
import numpy as np
from .batteries import mounted_pack_binding


def _velocity(model, data, kind, identity):
    value = np.zeros(6)
    mujoco.mj_objectVelocity(model, data, kind, identity, value, 0)
    return value


def _contact_force(model, data, first, second):
    contacts = data.contact
    matches = np.flatnonzero(
        ((contacts.geom1 == first) & (contacts.geom2 == second))
        | ((contacts.geom1 == second) & (contacts.geom2 == first))
    )
    total = 0.0
    for i in matches:
        c = contacts[int(i)]
        if c.dist <= 0 and c.efc_address >= 0:
            force = np.zeros(6)
            mujoco.mj_contactForce(model, data, int(i), force)
            total += max(0.0, float(force[0]))
    return total


def _attached(model, data, body, *, bay):
    for index in range(model.neq):
        if not data.eq_active[index]:
            continue
        name = model.equality(index).name
        if (name.startswith("bay-latch.")) != bay:
            continue
        if model.eq_type[index] != mujoco.mjtEq.mjEQ_WELD:
            continue
        if model.eq_objtype[index] == mujoco.mjtObj.mjOBJ_SITE:
            bodies = (
                model.site_bodyid[model.eq_obj1id[index]],
                model.site_bodyid[model.eq_obj2id[index]],
            )
        else:
            bodies = (model.eq_obj1id[index], model.eq_obj2id[index])
        if body in bodies:
            return True
    return False


def _accounting(value):
    if value is None:
        return None
    return {
        "pack_name": value["pack_id"],
        **{
            name: value[name]
            for name in (
                "energy_wh",
                "draw_wh",
                "charge_input_wh",
                "charge_loss_wh",
                "spill_wh",
                "unserved_wh",
            )
        },
    }


def observe_service(service):
    from dataclasses import asdict

    service._require(service.mobile_command is not None, "SERVICE_NOT_STARTED")
    service._require(service.stage != "UNKNOWN", "RECOVERY_REQUIRED")
    model, data = service.model, service.data
    old_name, new_name = "pack-C1", "pack-spare-1"
    old, new = (model.body("part." + p).id for p in (old_name, new_name))
    support = model.geom("depleted-1").id
    casing = model.geom("pack-geom." + old_name).id
    destination = next(d for d in service.layout.destinations if d.name == "depleted-1")
    target = np.asarray(destination.pose.xyz_m)
    expected_quat = np.asarray(destination.pose.quaternion_xyzw)[[3, 0, 1, 2]]
    angle = 2 * math.acos(float(np.clip(abs(np.dot(data.xquat[old], expected_quat)), 0, 1)))
    velocity = _velocity(model, data, mujoco.mjtObj.mjOBJ_BODY, old)
    recipient = model.body("C1.base").id
    recipient_velocity = _velocity(model, data, mujoco.mjtObj.mjOBJ_BODY, recipient)
    connector = service.connector_observation(new_name)
    packs = {p.pack_id: asdict(p) for p in service.energy.snapshot().packs}
    inventory = service.energy.service_snapshot()
    measured = service.postcheck_measurements
    joint = model.joint("C1.lift.z")
    return {
        "old_pack_name": old_name,
        "replacement_pack_name": new_name,
        "depleted_cradle_name": "depleted-1",
        "service_bay_name": "service-bay-1",
        "old_pack_cradle_binding_valid": bool(
            model.geom_bodyid[support] == 0
            and model.geom_bodyid[casing] == old
            and model.body_rootid[old] == old
            and destination.part_name == old_name
            and destination.support_geometry == "depleted-1"
            and packs[old_name]["custody"] == "depleted-1"
        ),
        "old_pack_support_force_n": _contact_force(model, data, casing, support),
        "old_pack_position_error_m": float(np.linalg.norm(data.xpos[old] - target)),
        "old_pack_orientation_error_rad": angle,
        "old_pack_speed_m_s": float(np.linalg.norm(velocity[3:])),
        "old_pack_angular_speed_rad_s": float(np.linalg.norm(velocity[:3])),
        "old_pack_grasp_connector_active": _attached(model, data, old, bay=False),
        "old_pack_bay_connector_active": _attached(model, data, old, bay=True),
        "replacement_bay_binding_valid": bool(
            inventory["installed"].get("C1") == new_name
            and packs[new_name]["custody"] == "C1"
            and mounted_pack_binding(model, data, "C1", new_name) is not None
        ),
        "replacement_bay_latch_active": connector["latch_active"],
        "replacement_contact_force_n": connector["bay_contact_force_n"],
        "replacement_position_error_m": connector["position_error_m"],
        "replacement_orientation_error_rad": connector["orientation_error_rad"],
        "replacement_relative_speed_m_s": connector["speed_m_s"],
        "replacement_relative_angular_speed_rad_s": connector["angular_speed_rad_s"],
        "replacement_grasp_connector_active": _attached(model, data, new, bay=False),
        "stand_latch_active": bool(data.eq_active[service.stand]),
        "recipient_departure_distance_m": float(
            np.linalg.norm(
                data.xpos[recipient][:2] - np.asarray(service.config["recipient_target_xyz_m"][:2])
            )
        ),
        "recipient_speed_m_s": float(np.linalg.norm(recipient_velocity[3:])),
        "recipient_angular_speed_rad_s": float(np.linalg.norm(recipient_velocity[:3])),
        "postcheck_joint_name": "C1.lift.z",
        "postcheck_start_tick": measured.get("start_tick", 0),
        "postcheck_peak_tick": measured.get("peak_tick", 0),
        "postcheck_return_tick": measured.get("return_tick", 0),
        "postcheck_peak_position_m": measured.get("peak_position_m", 0.0),
        "postcheck_return_position_m": measured.get("return_position_m", 0.0),
        "postcheck_joint_speed_m_s": abs(float(data.qvel[int(joint.dofadr[0])])),
        "old_pack_at_isolation": _accounting(service.old_pack_at_isolation),
        "old_pack_current": _accounting(packs[old_name]),
        "replacement_before": _accounting(service.replacement_before),
        "replacement_current": _accounting(packs[new_name]),
        "installed_pack_name": inventory["installed"].get("C1", ""),
        "recipient_isolated": "C1" in inventory["isolated"],
    }
