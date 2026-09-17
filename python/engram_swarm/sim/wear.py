"""Synthetic usage-driven native force derating. Ground wear is private.

The bounded slice uses alpha*(max(abs(force)/baseline_force))**p*dt.
Impact and thermal coefficients are explicitly zero: neither is modeled here.
No wall clock, repair setter, eligibility decision or future failure schedule.
"""

from dataclasses import asdict, dataclass
import hashlib
import json
import math
import re

import mujoco
import numpy as np
from .profiles import PhysicsError


def require(condition, reason):
    if not condition:
        raise PhysicsError("INVALID_WEAR", reason)


def number(value, lower, upper):
    return type(value) in (float, int) and math.isfinite(value) and lower <= value <= upper


def name(value):
    return isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9_.:-]{1,128}", value) is not None


@dataclass(frozen=True)
class ModuleSpec:
    module_id: str
    robot_name: str
    actuator_names: tuple[str, ...]
    initial_wear: float
    alpha_per_second: float
    effort_exponent: float
    minimum_force_fraction: float


@dataclass(frozen=True)
class WearProfile:
    profile_id: str
    modules: tuple[ModuleSpec, ...]

    def validate(self):
        require(name(self.profile_id), "PROFILE_ID")
        require(type(self.modules) is tuple and 1 <= len(self.modules) <= 64, "MODULES")
        ids, actuators = set(), set()
        for module in self.modules:
            require(isinstance(module, ModuleSpec), "MODULE_TYPE")
            require(name(module.module_id) and name(module.robot_name), "MODULE_ID")
            require(module.module_id not in ids, "DUPLICATE_MODULE")
            ids.add(module.module_id)
            require(
                type(module.actuator_names) is tuple and 1 <= len(module.actuator_names) <= 32,
                "ACTUATORS",
            )
            for actuator in module.actuator_names:
                require(
                    name(actuator) and actuator not in actuators, "DUPLICATE_OR_INVALID_ACTUATOR"
                )
                actuators.add(actuator)
            require(number(module.initial_wear, 0, 1), "INITIAL_WEAR")
            require(number(module.alpha_per_second, 0, 10), "ALPHA")
            require(number(module.effort_exponent, 1, 4), "EXPONENT")
            require(number(module.minimum_force_fraction, 0.001, 1), "MINIMUM_FORCE")

    @classmethod
    def load(cls, raw: bytes, *, expected_sha256: str):
        require(hashlib.sha256(raw).hexdigest() == expected_sha256, "PROFILE_DIGEST")
        try:
            value = json.loads(raw)
            require(set(value) == {"profile_id", "modules"}, "PROFILE_FIELDS")
            modules = []
            for entry in value["modules"]:
                entry = dict(entry)
                entry["actuator_names"] = tuple(entry["actuator_names"])
                modules.append(ModuleSpec(**entry))
            profile = cls(value["profile_id"], tuple(modules))
            profile.validate()
            return profile
        except (KeyError, TypeError, ValueError) as error:
            raise PhysicsError("INVALID_WEAR", "PROFILE_ENCODING") from error

    @property
    def sha256(self):
        self.validate()
        return hashlib.sha256(
            json.dumps(
                asdict(self), sort_keys=True, separators=(",", ":"), allow_nan=False
            ).encode()
        ).hexdigest()


@dataclass(frozen=True)
class WearObservation:
    """Measured symptoms only. Effort/velocity are native actuator coordinates.

    Units are N and m/s for slides; Nm and rad/s for hinges (unit gear only).
    No ground wear, derating fraction, service threshold or prognosis exposed.
    """

    module_id: str
    robot_name: str
    tick: int
    actuator_names: tuple[str, ...]
    effort: tuple[float, ...]
    velocity: tuple[float, ...]


class WearSystem:
    def __init__(self, model, profile: WearProfile):
        require(isinstance(profile, WearProfile), "PROFILE_TYPE")
        profile.validate()
        self.model, self.profile, self.tick = model, profile, 0
        self._bindings, self._wear, self._usage, self._observations = {}, {}, {}, {}
        # Validate the entire binding before any native mutation.
        for module in profile.modules:
            bound = []
            for actuator_name in module.actuator_names:
                try:
                    actuator = model.actuator(actuator_name).id
                    root = model.body(f"{module.robot_name}.base").id
                except KeyError as error:
                    raise PhysicsError("INVALID_WEAR", "NATIVE_BINDING") from error
                require(
                    int(model.actuator_trntype[actuator]) == int(mujoco.mjtTrn.mjTRN_JOINT),
                    "JOINT_TRANSMISSION",
                )
                joint = int(model.actuator_trnid[actuator, 0])
                require(model.body_rootid[int(model.jnt_bodyid[joint])] == root, "ROBOT_BINDING")
                require(
                    int(model.jnt_type[joint])
                    in (int(mujoco.mjtJoint.mjJNT_SLIDE), int(mujoco.mjtJoint.mjJNT_HINGE)),
                    "JOINT_TYPE",
                )
                require(
                    np.array_equal(model.actuator_gear[actuator], [1, 0, 0, 0, 0, 0]),
                    "UNIT_GEAR_REQUIRED",
                )
                bounds = tuple(map(float, model.actuator_forcerange[actuator]))
                require(
                    bool(model.actuator_forcelimited[actuator])
                    and number(-bounds[0], 0.000001, 1e6)
                    and number(bounds[1], 0.000001, 1e6),
                    "FORCE_BOUND",
                )
                bound.append((actuator, bounds))
            self._bindings[module.module_id] = bound
            self._wear[module.module_id] = module.initial_wear
            self._usage[module.module_id] = 0.0
        require(number(float(model.opt.timestep), 0.000001, 1), "TIMESTEP")
        self._apply()

    def _apply(self):
        for module in self.profile.modules:
            fraction = 1 - (1 - module.minimum_force_fraction) * self._wear[module.module_id]
            for actuator, bounds in self._bindings[module.module_id]:
                self.model.actuator_forcerange[actuator] = np.asarray(bounds) * fraction

    def advance(self, data, *, end_tick):
        """Once per completed native step, before mj_forward recomputes forces."""
        require(type(end_tick) is int and end_tick == self.tick + 1, "STEP_ORDER")
        require(
            math.isfinite(float(data.time))
            and abs(data.time - end_tick * self.model.opt.timestep) < 1e-7,
            "NATIVE_TIME",
        )
        updates = []
        for module in self.profile.modules:
            bound = self._bindings[module.module_id]
            efforts = tuple(float(data.actuator_force[i]) for i, _ in bound)
            velocities = tuple(float(data.actuator_velocity[i]) for i, _ in bound)
            require(all(math.isfinite(v) for v in efforts + velocities), "NONFINITE_SAMPLE")
            for (i, _), effort in zip(bound, efforts, strict=True):
                lo, hi = self.model.actuator_forcerange[i]
                require(lo - 1e-8 <= effort <= hi + 1e-8, "EFFORT_OUT_OF_BOUND")
            usage = (
                max(
                    abs(e) / (b[1] if e >= 0 else -b[0])
                    for (_, b), e in zip(bound, efforts, strict=True)
                )
                ** module.effort_exponent
                * self.model.opt.timestep
            )
            updates.append((module, efforts, velocities, usage))
        require(
            all(math.isfinite(self._usage[m.module_id] + u) for m, _, _, u in updates),
            "NONFINITE_ACCUMULATION",
        )
        for module, efforts, velocities, usage in updates:
            key = module.module_id
            self._usage[key] += usage
            self._wear[key] = min(1.0, self._wear[key] + module.alpha_per_second * usage)
            self._observations[key] = WearObservation(
                key, module.robot_name, end_tick, module.actuator_names, efforts, velocities
            )
        self.tick = end_tick
        self._apply()

    def observation(self, module_id):
        require(module_id in self._observations, "UNKNOWN_MODULE")
        return self._observations[module_id]

    def checkpoint_state(self):
        """Private source state, paired with the mutable native MJB in World cuts."""
        return {
            "profile": asdict(self.profile),
            "profile_sha256": self.profile.sha256,
            "tick": self.tick,
            "modules": [
                {
                    "module_id": m.module_id,
                    "wear": self._wear[m.module_id],
                    "effort_seconds": self._usage[m.module_id],
                    "baseline_force_ranges": [list(b) for _, b in self._bindings[m.module_id]],
                    "current_force_ranges": [
                        list(map(float, self.model.actuator_forcerange[i]))
                        for i, _ in self._bindings[m.module_id]
                    ],
                }
                for m in self.profile.modules
            ],
        }
