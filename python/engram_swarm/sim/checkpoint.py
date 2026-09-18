"""Versioned private World continuation, without gateway or mission authority.

Only new cuts produced here are accepted. The caller supplies the trusted content
hash and constructor; neither model configuration nor executable Python is read
from a checkpoint. V2 opts into mobile battery service; v1, docking and unrelated
unfinished manipulation still refuse servicing state.
"""

from dataclasses import fields, is_dataclass, replace
import hashlib
import json
import math
from pathlib import Path
import struct
from types import UnionType
from typing import get_args, get_origin, get_type_hints

import mujoco
import numpy as np

from engram_swarm.cad.types import Pose
from engram_swarm.controllers import manipulation, transport
from .controllers import DriveController, MotionCommand
from .energy import PackState, RobotPower
from .gateway_checkpoint import MAX_CUT_BYTES, canonical_json, implementation_identity
from .profiles import PhysicsError
from .wear import WearObservation
from .checkpoint_service import (
    MobileServiceState,
    capture as capture_service,
    rebind as rebind_service,
    validate as validate_service,
)
from engram_swarm.controllers.battery_service import ExchangeCommand, MobileBatteryService

VERSION = "engram.swarm-demo/native-continuation.v1"
MAGIC = b"EGSWCON1"
SERVICE_VERSION = "engram.swarm-demo/native-continuation.v2"
SERVICE_MAGIC = b"EGSWCON2"
_TYPES = {
    cls.__module__ + "." + cls.__name__: cls
    for cls in (
        Pose,
        DriveController,
        MotionCommand,
        PackState,
        RobotPower,
        WearObservation,
        manipulation.LiftCommand,
        manipulation.ManipulationCommand,
        manipulation.CooperativeManipulationCommand,
        manipulation.SupportTarget,
        manipulation._Execution,
        transport.LoadedTransportCommand,
        transport._Execution,
        ExchangeCommand,
        MobileServiceState,
    )
}
_ENERGY = (
    "_tick",
    "_packs",
    "_robots",
    "_last_current",
    "_service_supplied_wh",
    "_stand_supplied_wh",
)
_WEAR = ("tick", "_wear", "_usage", "_observations")
_MECHANISMS = (
    "executions",
    "active",
    "latest",
    "cooperatives",
    "cooperative_poses",
    "targets",
    "velocities",
    "last_tick",
)
_ASSEMBLY = ("stable_since", "last_sample_time", "activated", "faulted")


def _require(condition, reason):
    if not condition:
        raise PhysicsError("INVALID_CHECKPOINT", reason)


def _pack(value):
    if type(value) is np.float64:
        value = float(value)
    if value is None or type(value) in (str, bool, int):
        return value
    if type(value) is float:
        _require(math.isfinite(value), "NONFINITE_STATE")
        return value
    if is_dataclass(value):
        name = type(value).__module__ + "." + type(value).__name__
        _require(name in _TYPES, "UNSUPPORTED_STATE_TYPE")
        return {
            "type": name,
            "value": {f.name: _pack(getattr(value, f.name)) for f in fields(value)},
        }
    if isinstance(value, np.ndarray):
        _require(
            value.dtype == np.float64 and value.ndim == 1 and np.isfinite(value).all(), "ARRAY_TYPE"
        )
        return {"type": "array", "value": value.tolist()}
    if type(value) in (tuple, list, set):
        return {
            "type": type(value).__name__,
            "value": [_pack(v) for v in (sorted(value) if type(value) is set else value)],
        }
    if type(value) is dict:
        _require(all(type(k) is str for k in value), "STATE_KEYS")
        # Iteration order affects accounting snapshots and controller update order.
        return {"type": "dict", "value": [[k, _pack(v)] for k, v in value.items()]}
    raise PhysicsError("INVALID_CHECKPOINT", "UNSUPPORTED_STATE_TYPE")


def _matches(value, annotation):
    origin, args = get_origin(annotation), get_args(annotation)
    if origin is UnionType:
        return any(_matches(value, a) for a in args)
    if origin is tuple:
        return type(value) is tuple and (
            all(_matches(v, args[0]) for v in value)
            if len(args) == 2 and args[1] is Ellipsis
            else len(value) == len(args)
            and all(_matches(v, a) for v, a in zip(value, args, strict=True))
        )
    if annotation is float:
        return type(value) in (float, int) and math.isfinite(value)
    return type(value) is annotation


def _unpack(value, depth=0):
    _require(depth <= 32, "STATE_DEPTH")
    if value is None or type(value) in (str, bool, int):
        return value
    if type(value) is float:
        _require(math.isfinite(value), "NONFINITE_STATE")
        return value
    _require(type(value) is dict and set(value) == {"type", "value"}, "STATE_ENCODING")
    name, data = value["type"], value["value"]
    if name == "dict":
        _require(
            type(data) is list
            and all(type(row) is list and len(row) == 2 and type(row[0]) is str for row in data),
            "STATE_ENCODING",
        )
        _require(len({row[0] for row in data}) == len(data), "DUPLICATE_STATE_KEY")
        return {k: _unpack(v, depth + 1) for k, v in data}
    if name in ("tuple", "list", "set", "array"):
        _require(type(data) is list, "STATE_ENCODING")
        result = [_unpack(v, depth + 1) for v in data]
        if name == "array":
            _require(all(type(v) in (float, int) for v in result), "ARRAY_TYPE")
            return np.asarray(result, dtype=np.float64)
        if name == "set":
            _require(
                all(type(v) is str for v in result) and len(set(result)) == len(result), "STATE_SET"
            )
            return set(result)
        return tuple(result) if name == "tuple" else result
    _require(type(name) is str and name in _TYPES, "STATE_TYPE")
    cls = _TYPES[name]
    _require(type(data) is dict and set(data) == {f.name for f in fields(cls)}, "STATE_FIELDS")
    values = {k: _unpack(v, depth + 1) for k, v in data.items()}
    _require(
        all(_matches(values[k], t) for k, t in get_type_hints(cls).items()), "STATE_FIELD_TYPE"
    )
    return cls(**values)


def _source():
    identity = implementation_identity()
    identity["continuation_sources"] = {
        str(p.relative_to(Path(__file__).parents[1])): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in (
            Path(__file__),
            Path(__file__).with_name("wear.py"),
            Path(__file__).with_name("checkpoint_service.py"),
            Path(__file__).with_name("service_observation.py"),
            Path(__file__).parents[1] / "controllers/assembly.py",
        )
    }
    return identity


def _configuration(w):
    m = w._manipulation
    return {
        "profile": w.profile.sha256,
        "model": w.model_sha256,
        "static_scene": w.static_scene_sha256,
        "construction": w.construction_sha256,
        "run": w.run_id,
        "epoch": w.epoch,
        "sensor": w.sensor_profile_id,
        "proximity_self_filter": w._proximity_self_filter,
        "energy": None if w._energy is None else w._energy_profile.sha256,
        "wear": None if w._wear is None else w._wear.profile.sha256,
        "charging": None if w._charging is None else w._charging_layout.sha256,
        "battery": None if w._battery_layout is None else w._battery_layout.sha256,
        "transport": [
            w._loaded_single_yaw_rate_rad_s,
            w._loaded_settle_band_alignment,
            w._loaded_stopped_target_settling,
        ],
        "mechanisms": None
        if m is None
        else {
            "bindings": m.bindings.profile_sha256,
            "destinations": _pack(m.destinations),
            "carrier_targets": m.carriers.checkpoint_state()["targets"],
            "stow": m.stow_after_release,
            "release_scope": m.release_stow_part_names,
            "balance": sorted(m.pickup_lateral_targets.items()),
            "clearance": m.pickup_clearance_part_names,
        },
    }


def _supported(w, mobile_service=False):
    w._require_healthy()
    _require(w._module_layout is None, "SERVICE_STATE_UNSUPPORTED")
    _require(
        w._battery_service is None
        or mobile_service
        and type(w._battery_service) is MobileBatteryService,
        "SERVICE_STATE_UNSUPPORTED",
    )
    _require(
        w._charging is None
        or not (w._charging.commands or w._charging.active or w._charging.connections),
        "DOCKING_STATE_UNSUPPORTED",
    )
    _require(
        w._energy is None
        or not w._energy._service
        or mobile_service
        and w._battery_service is not None,
        "SERVICE_STATE_UNSUPPORTED",
    )
    _require(
        w._manipulation is None
        or not w._manipulation.active
        or mobile_service
        and w._battery_service is not None,
        "MANIPULATION_IN_FLIGHT_UNSUPPORTED",
    )
    _require(
        not any(
            f() is not None
            for f in (
                mujoco.get_mjcb_control,
                mujoco.get_mjcb_passive,
                mujoco.get_mjcb_sensor,
                mujoco.get_mjcb_contactfilter,
                mujoco.get_mjcb_act_dyn,
                mujoco.get_mjcb_act_gain,
                mujoco.get_mjcb_act_bias,
            )
        ),
        "CALLBACKS_UNSUPPORTED",
    )
    _require(w._model.nplugin == 0, "PLUGINS_UNSUPPORTED")


def _fields(obj, names):
    return {name: getattr(obj, name) for name in names}


def _runtime(w, mobile_service=False):
    m = w._manipulation
    result = {
        "tick": w.tick,
        "commands": w._commands,
        "active": {n: c.command.execution_id for n, c in w._active.items()},
        "energy": None if w._energy is None else _fields(w._energy, _ENERGY),
        "wear": None if w._wear is None else _fields(w._wear, _WEAR),
        "mechanisms": None
        if m is None
        else {
            **_fields(m, _MECHANISMS),
            "attachments": {n: e.command.execution_id for n, e in m.attachments.items()},
            "assembly": _fields(m.assembly, _ASSEMBLY),
            "claimed": m.carriers.claimed,
        },
        "transport": None
        if w._transport is None
        else _fields(w._transport, ("commands", "active")),
    }
    if mobile_service:
        result["mobile_service"] = (
            None if w._battery_service is None else capture_service(w._battery_service)
        )
        result["energy_isolation"] = {} if w._energy is None else w._energy._service
    return result


def export_world(world):
    """Capture a new complete supported native state, on its sole owner thread."""
    return _export(world, False)


def export_service_world(world):
    """Opt in to v2 mobile-service continuation; v1 still refuses servicing."""
    _require(type(world._battery_service) is MobileBatteryService, "SERVICE_STATE_REQUIRED")
    validate_service(world, capture_service(world._battery_service))
    return _export(world, True)


def _export(world, mobile_service):
    _supported(world, mobile_service)
    native = world.checkpoint_state()
    metadata = canonical_json(
        {
            "version": SERVICE_VERSION if mobile_service else VERSION,
            "configuration": _configuration(world),
            "source": _source(),
            "runtime": _pack(_runtime(world, mobile_service)),
            "state_spec": native.state_spec,
            "state_count": native.state_count,
        }
    )
    raw = (SERVICE_MAGIC if mobile_service else MAGIC) + struct.pack(
        "!QQQ", len(metadata), len(native.model_mjb), len(native.integration_state_le_f64)
    )
    raw += metadata + native.model_mjb + native.integration_state_le_f64
    _require(len(raw) <= MAX_CUT_BYTES, "CUT_SIZE")
    return raw


def _put(obj, values, names):
    _require(type(values) is dict and set(values) == set(names), "STATE_FIELDS")
    for key in names:
        old, new = getattr(obj, key), values[key]
        _require(type(old) is type(new), "STATE_FIELD_TYPE")
        if type(old) is dict and old:
            _require(set(old) == set(new), "STATE_BINDINGS")
            for name, value in old.items():
                _require(type(new[name]) is type(value), "STATE_FIELD_TYPE")
                if isinstance(value, np.ndarray):
                    _require(new[name].shape == value.shape, "STATE_ARRAY_SHAPE")
        setattr(obj, key, values[key])


def _history(entries, cls, tick, mobile_service=False):
    _require(type(entries) is dict, "COMMAND_STATE")
    for key, execution in entries.items():
        _require(type(execution) is cls and key == execution.command.execution_id, "COMMAND_STATE")
        _require(
            0 <= execution.accepted_tick <= tick
            and (
                execution.updated_tick is None
                or execution.accepted_tick <= execution.updated_tick <= tick
            ),
            "COMMAND_CLOCK",
        )
        _require(
            execution.phase
            in {
                "ACCEPTED",
                "STARTED",
                "STOP_REQUESTED",
                "COMPLETED",
                "STOPPED",
                "FAILED",
                "UNKNOWN",
                "HELD",
                "PLACED",
            }
            or mobile_service
            and cls is manipulation._Execution
            and execution.phase
            in {
                "APPROACH",
                "CONTACT",
                "LIFT",
                "LOWER",
                "PLACE_APPROACH",
                "RELEASE_VERIFY",
                "RELEASE_STOW",
                "PLACE_CLEARANCE",
                "PLACE_ROTATE",
                "PLACE_TRANSLATE",
                "STOP_CLEARANCE",
                "STOP_ROTATE",
                "STOP_TRANSLATE",
            },
            "COMMAND_PHASE",
        )


def _validate_accounting(w):
    if w._energy is not None:
        e = w._energy
        original_robots = {r.robot_name: r for r in w._energy_profile.robots}
        _require(
            e._stand_supplied_wh >= 0 and all(v >= 0 for v in e._service_supplied_wh.values()),
            "ENERGY_STATE",
        )
        for key, pack in e._packs.items():
            _require(
                pack.pack_id == key
                and 0
                <= pack.energy_wh
                <= e._specs[key].capacity_wh * e._specs[key].health_fraction,
                "ENERGY_STATE",
            )
            _require(
                all(
                    getattr(pack, name) >= 0
                    for name in (
                        "draw_wh",
                        "charge_input_wh",
                        "unserved_wh",
                        "charge_loss_wh",
                        "spill_wh",
                    )
                ),
                "ENERGY_STATE",
            )
        for name, robot in e._robots.items():
            _require(
                robot.robot_name == name
                and robot == replace(original_robots[name], pack_id=robot.pack_id)
                and robot.pack_id in e._packs
                and (e._packs[robot.pack_id].custody == name or name in e._service),
                "INSTALLED_PACK_STATE",
            )
            if w._battery_layout is not None and name not in e._service:
                _require(bool(w.mounted_pack_bodies(name)), "INSTALLED_PACK_STATE")
    if w._wear is not None:
        wear = w._wear
        _require(all(v >= 0 for v in wear._usage.values()), "WEAR_STATE")
        _require(set(wear._observations) <= set(wear._wear), "WEAR_STATE")
        _require(
            all(
                type(v) is WearObservation and v.module_id == key and v.tick == w.tick
                for key, v in wear._observations.items()
            ),
            "WEAR_STATE",
        )


def _model_bytes(model):
    buffer = np.empty(mujoco.mj_sizeModel(model), dtype=np.uint8)
    mujoco.mj_saveModel(model, buffer=buffer)
    return buffer.tobytes()


def _model_compatible(w, model, state):
    # Wear force ranges are the only mutable model parameters in this slice.
    # Normalize those exact rows solely for comparing every other compiled byte.
    ranges = model.actuator_forcerange.copy()
    try:
        if w._wear is not None:
            for module in w._wear.profile.modules:
                wear = state["wear"]["_wear"][module.module_id]
                _require(
                    type(wear) in (int, float) and module.initial_wear <= wear <= 1, "WEAR_STATE"
                )
                fraction = 1 - (1 - module.minimum_force_fraction) * wear
                for actuator, bounds in w._wear._bindings[module.module_id]:
                    _require(
                        np.array_equal(ranges[actuator], np.asarray(bounds) * fraction),
                        "WEAR_MODEL_STATE",
                    )
                    model.actuator_forcerange[actuator] = w._model.actuator_forcerange[actuator]
        _require(_model_bytes(model) == _model_bytes(w._model), "MODEL_CONFIGURATION")
    finally:
        model.actuator_forcerange[:] = ranges


def _bind(w, state, model, data, mobile_service=False):
    _require(set(state) == set(_runtime(w, mobile_service)), "STATE_FIELDS")
    _require(type(state["tick"]) is int and 0 <= state["tick"] < 2**64, "STATE_TICK")
    w._model, w._data, w.tick = model, data, state["tick"]
    _history(state["commands"], DriveController, w.tick)
    w._commands = state["commands"]
    w._active = {n: w._commands[key] for n, key in state["active"].items()}
    _require(
        all(n in w._robots and c.command.robot_name == n for n, c in w._active.items()),
        "ACTIVE_BINDING",
    )
    if w._energy is not None:
        w._energy._model = model
        _put(w._energy, state["energy"], _ENERGY)
        _require(w._energy._tick == w.tick, "ENERGY_CLOCK")
    else:
        _require(state["energy"] is None, "ENERGY_CONFIGURATION")
    if w._wear is not None:
        w._wear.model = model
        _put(w._wear, state["wear"], _WEAR)
        _require(w._wear.tick == w.tick, "WEAR_CLOCK")
    else:
        _require(state["wear"] is None, "WEAR_CONFIGURATION")
    m, ms = w._manipulation, state["mechanisms"]
    if m is not None:
        _require(
            set(ms) == set(_MECHANISMS) | {"attachments", "assembly", "claimed"}, "MECHANISM_FIELDS"
        )
        m.model, m.data = model, data
        _history(ms["executions"], manipulation._Execution, w.tick, mobile_service)
        _put(m, {k: ms[k] for k in _MECHANISMS}, _MECHANISMS)
        m.attachments = {n: m.executions[key] for n, key in ms["attachments"].items()}
        _require(
            all(
                n in m.robots
                and (
                    e.phase == "HELD"
                    or mobile_service
                    and n == "S1"
                    and e.command.part_name in {"pack-C1", "pack-spare-1"}
                )
                and e.command.part_name in m.parts
                for n, e in m.attachments.items()
            ),
            "ATTACHMENT_STATE",
        )
        m.assembly.model, m.assembly.data = model, data
        _put(m.assembly, ms["assembly"], _ASSEMBLY)
        _require(
            all(set(getattr(m.assembly, name)) <= set(m.assembly.mates) for name in _ASSEMBLY),
            "ASSEMBLY_STATE",
        )
        _require(
            type(ms["claimed"]) is set
            and ms["claimed"] <= {t.carrier_name for t in m.carriers.targets.values()},
            "CARRIER_STATE",
        )
        m.carriers.claimed = ms["claimed"]
    else:
        _require(ms is None, "MECHANISM_CONFIGURATION")
    if state["transport"] is not None:
        w._transport = transport.LoadedTransport(
            w,
            w._loaded_single_yaw_rate_rad_s,
            settle_band_alignment=w._loaded_settle_band_alignment,
            stopped_target_settling=w._loaded_stopped_target_settling,
        )
        _history(state["transport"]["commands"], transport._Execution, w.tick)
        _put(w._transport, state["transport"], ("commands", "active"))
        _require(
            all(
                n in w._robots and n in w._transport.commands[key].command.robot_names
                for n, key in w._transport.active.items()
            ),
            "ACTIVE_BINDING",
        )
    w._forward_controls = w._forward_state = None
    if mobile_service:
        _require(
            w._energy is not None and w._manipulation is not None and w._battery_layout is not None,
            "SERVICE_CONFIGURATION",
        )
        _require(type(state["energy_isolation"]) is dict, "SERVICE_ISOLATION")
        w._energy._service = state["energy_isolation"]
        rebind_service(w, state["mobile_service"])


def restore_world(raw, expected_sha256, factory):
    """Return a separate World only after identity, format and native checks.

    This local continuation retains the simulation run/epoch and original command
    identities. It does not create a gateway boot, lease, fence or DB watermark.
    """
    _require(type(raw) is bytes and 32 <= len(raw) <= MAX_CUT_BYTES, "CUT_SIZE")
    _require(
        type(expected_sha256) is bytes
        and len(expected_sha256) == 32
        and hashlib.sha256(raw).digest() == expected_sha256,
        "CUT_HASH",
    )
    _require(raw[:8] in {MAGIC, SERVICE_MAGIC}, "CUT_VERSION")
    mobile_service = raw[:8] == SERVICE_MAGIC
    sizes = struct.unpack("!QQQ", raw[8:32])
    _require(all(s > 0 for s in sizes) and 32 + sum(sizes) == len(raw), "CUT_LENGTHS")
    try:
        end = 32 + sizes[0]
        manifest = json.loads(raw[32:end])
        _require(canonical_json(manifest) == raw[32:end], "CANONICAL_MANIFEST")
        _require(
            set(manifest)
            == {"version", "configuration", "source", "runtime", "state_spec", "state_count"},
            "MANIFEST_FIELDS",
        )
        _require(
            manifest["version"] == (SERVICE_VERSION if mobile_service else VERSION)
            and manifest["source"] == _source(),
            "INCOMPATIBLE_SOURCE",
        )
        w = factory()
        _require(w.tick == 0 and not w._commands, "FRESH_CONSTRUCTOR_REQUIRED")
        _supported(w, mobile_service)
        _require(
            canonical_json(manifest["configuration"]) == canonical_json(_configuration(w)),
            "INCOMPATIBLE_CONFIGURATION",
        )
        model = mujoco.MjModel.from_binary_path(
            "continuation.mjb", {"continuation.mjb": raw[end : end + sizes[1]]}
        )
        specification = int(mujoco.mjtState.mjSTATE_INTEGRATION)
        count = mujoco.mj_stateSize(model, specification)
        _require(
            manifest["state_spec"] == specification
            and manifest["state_count"] == count
            and sizes[2] == count * 8,
            "STATE_SIZE",
        )
        _require(
            (model.nq, model.nv, model.nu, model.nbody, model.ngeom, model.neq)
            == (
                w._model.nq,
                w._model.nv,
                w._model.nu,
                w._model.nbody,
                w._model.ngeom,
                w._model.neq,
            ),
            "MODEL_LAYOUT",
        )
        vector = np.frombuffer(raw[end + sizes[1] :], dtype="<f8")
        _require(np.isfinite(vector).all(), "NONFINITE_STATE")
        data = mujoco.MjData(model)
        mujoco.mj_setState(model, data, vector, specification)
        state = _unpack(manifest["runtime"])
        _model_compatible(w, model, state)
        _bind(w, state, model, data, mobile_service)
        _require(abs(data.time - w.tick * w.profile.dt) < 1e-7, "NATIVE_CLOCK")
        mujoco.mj_forward(model, data)
        w._check_native_state()
        _validate_accounting(w)
        _supported(w, mobile_service)
        return w
    except PhysicsError:
        raise
    except (
        ValueError,
        TypeError,
        KeyError,
        IndexError,
        AttributeError,
        RecursionError,
        OverflowError,
    ) as error:
        raise PhysicsError("INVALID_CHECKPOINT", "CUT_ENCODING") from error
