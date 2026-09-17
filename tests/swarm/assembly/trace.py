"""Optional restricted native trace for assembly qualification, never agent input."""

from dataclasses import asdict
import gzip
import hashlib
import json
import os
from pathlib import Path
import mujoco
import numpy as np


def retain(mode, model, data, controller, xml=None):
    directory = os.environ.get("ENGRAM_SWARM_ASSEMBLY_TRACE_DIR")
    if not directory:
        return
    root = Path(directory)
    root.mkdir(parents=True, exist_ok=True)
    if xml is not None:
        with gzip.open(root / f"{mode}.model.xml.gz", "wb") as stream:
            stream.write(xml.encode())
        (root / f"{mode}.model.json").write_text(
            json.dumps(
                {
                    "model_sha256": hashlib.sha256(xml.encode()).hexdigest(),
                    "mechanisms": asdict(controller.bindings),
                    "classification": "original CAD geometry in explicit precompile commissioning layout",
                },
                indent=2,
            )
            + "\n"
        )
    contacts = []
    bodies = model.geom_bodyid[data.contact.geom]
    wanted = {model.body(f"part.solar-01.{name}").id for name in ("base", "mast", "rail", "panel")}
    for index in np.flatnonzero(np.isin(bodies, list(wanted)).any(axis=1)):
        contact = data.contact[int(index)]
        force = np.zeros(6)
        mujoco.mj_contactForce(model, data, int(index), force)
        contacts.append(
            {
                "geometries": [model.geom(int(g)).name for g in contact.geom],
                "position": contact.pos.tolist(),
                "frame": contact.frame.tolist(),
                "force": force.tolist(),
            }
        )
    record = {
        "time_s": float(data.time),
        "qpos": data.qpos.tolist(),
        "qvel": data.qvel.tolist(),
        "qacc": data.qacc.tolist(),
        "ctrl": data.ctrl.tolist(),
        "actuator_force": data.actuator_force.tolist(),
        "eq_active": data.eq_active.tolist(),
        "contacts_scope": "all contacts involving four original solar-01 bodies",
        "contacts": contacts,
        "controller": controller.checkpoint_state(),
    }
    with gzip.open(root / f"{mode}.jsonl.gz", "at") as stream:
        stream.write(json.dumps(record, allow_nan=False) + "\n")
