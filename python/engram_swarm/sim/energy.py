"""Private native energy accounting; no planner or battery-state setters."""

from dataclasses import asdict, dataclass, replace
from functools import cached_property
from fractions import Fraction
import hashlib
import json
import math
import re

import mujoco
import numpy as np

from .profiles import PhysicsError


def _require(condition: bool, reason: str) -> None:
    if not condition:
        raise PhysicsError("INVALID_ENERGY", reason)


def _number(value, lower: float, upper: float) -> bool:
    return type(value) in (float, int) and math.isfinite(value) and lower <= value <= upper


def _name(value) -> bool:
    return isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9_.:-]{1,128}", value) is not None


@dataclass(frozen=True)
class PackSpec:
    pack_id: str
    capacity_wh: float
    health_fraction: float
    initial_energy_wh: float
    custody: str
    compatibility: str
    nominal_voltage_v: float
    initial_temperature_c: float = 25.0
    thermal_capacity_j_per_k: float = 10000.0
    cooling_w_per_k: float = 1.0
    ambient_temperature_c: float = 25.0


@dataclass(frozen=True)
class RobotPower:
    robot_name: str
    pack_id: str
    actuator_names: tuple[str, ...]
    actuator_efficiency: float
    idle_w: float
    aux_w: float
    max_tool_w: float
    connector_geom: str | None = None


@dataclass(frozen=True)
class ChargerSpec:
    charger_id: str
    connector_geom: str
    compatibility: str
    max_power_w: float
    efficiency: float
    taper_start_soc: float = 0.8
    min_temperature_c: float = 0.0
    derate_temperature_c: float = 40.0
    max_temperature_c: float = 45.0


@dataclass(frozen=True)
class PackChargePort:
    """Physical uninstalled pack connector bound to one finite charger."""

    pack_id: str
    connector_geom: str
    charger_id: str
    max_connected_speed_m_s: float = 0.02
    max_connected_angular_speed_rad_s: float = 0.05


@dataclass(frozen=True)
class ChargeConnection:
    """Trusted local controller request, never proof of physical contact."""

    charger_id: str
    robot_name: str
    power_w: float


@dataclass(frozen=True)
class TelemetryError:
    """Declared deterministic biases within public error bounds, not calibrated hardware."""

    soc_bias_fraction: float = 0.0
    soc_error_fraction: float = 0.02
    voltage_bias_v: float = 0.0
    voltage_error_v: float = 0.1
    current_bias_a: float = 0.0
    current_error_a: float = 0.1


@dataclass(frozen=True)
class EnergyProfile:
    profile_id: str
    packs: tuple[PackSpec, ...]
    robots: tuple[RobotPower, ...]
    energy_multiplier: float = 1.0
    chargers: tuple[ChargerSpec, ...] = ()
    telemetry: TelemetryError = TelemetryError()
    service_stand_actuator: str | None = None
    service_stand_efficiency: float = 0.8
    service_stand_max_power_w: float = 500.0
    pack_charge_ports: tuple[PackChargePort, ...] = ()

    @cached_property
    def sha256(self) -> str:
        material = asdict(self)
        if not self.pack_charge_ports:
            material.pop("pack_charge_ports")
        if self.service_stand_actuator is None:
            for field in (
                "service_stand_actuator",
                "service_stand_efficiency",
                "service_stand_max_power_w",
            ):
                material.pop(field)
        raw = json.dumps(material, sort_keys=True, separators=(",", ":"), allow_nan=False)
        return hashlib.sha256(raw.encode()).hexdigest()

    def validate(self) -> None:
        _require(_name(self.profile_id), "PROFILE_ID")
        _require(
            self.service_stand_actuator in {None, "service-stand.lift"}, "SERVICE_STAND_BINDING"
        )
        _require(
            _number(self.service_stand_efficiency, 0.001, 1)
            and _number(self.service_stand_max_power_w, 0.001, 500),
            "SERVICE_STAND_POWER_BOUNDS",
        )
        _require(_number(self.energy_multiplier, 0.001, 1000), "ENERGY_MULTIPLIER")
        _require(isinstance(self.telemetry, TelemetryError), "TELEMETRY_TYPE")
        for bias, error, maximum in (
            (self.telemetry.soc_bias_fraction, self.telemetry.soc_error_fraction, 1),
            (self.telemetry.voltage_bias_v, self.telemetry.voltage_error_v, 1000),
            (self.telemetry.current_bias_a, self.telemetry.current_error_a, 1_000_000),
        ):
            _require(
                _number(bias, -maximum, maximum)
                and _number(error, 0, maximum)
                and abs(bias) <= error,
                "TELEMETRY_BOUNDS",
            )
        _require(type(self.packs) is tuple and 1 <= len(self.packs) <= 64, "PACK_COUNT")
        _require(type(self.robots) is tuple and 1 <= len(self.robots) <= 64, "ROBOT_COUNT")
        _require(type(self.chargers) is tuple and len(self.chargers) <= 16, "CHARGER_COUNT")
        _require(all(isinstance(c, ChargerSpec) for c in self.chargers), "CHARGER_TYPE")
        _require(all(isinstance(p, PackSpec) for p in self.packs), "PACK_TYPE")
        _require(all(isinstance(r, RobotPower) for r in self.robots), "ROBOT_TYPE")
        _require(
            type(self.pack_charge_ports) is tuple and len(self.pack_charge_ports) <= 64,
            "PACK_CHARGE_PORT_COUNT",
        )
        _require(
            all(isinstance(p, PackChargePort) for p in self.pack_charge_ports),
            "PACK_CHARGE_PORT_TYPE",
        )
        _require(
            all(_name(p.pack_id) for p in self.packs)
            and all(_name(c.charger_id) for c in self.chargers)
            and all(
                _name(value)
                for port in self.pack_charge_ports
                for value in (port.pack_id, port.charger_id, port.connector_geom)
            ),
            "PACK_CHARGER_ID",
        )
        _require(
            len({p.pack_id for p in self.pack_charge_ports}) == len(self.pack_charge_ports),
            "DUPLICATE_PACK_CHARGE_PORT",
        )
        packs = {p.pack_id: p for p in self.packs}
        chargers = {c.charger_id: c for c in self.chargers}
        for port in self.pack_charge_ports:
            _require(
                _number(port.max_connected_speed_m_s, 0.001, 0.02)
                and _number(port.max_connected_angular_speed_rad_s, 0.001, 0.05),
                "PACK_CHARGE_SPEED_BOUND",
            )
            _require(port.pack_id in packs and port.charger_id in chargers, "PACK_CHARGER_BINDING")
            _require(
                packs[port.pack_id].compatibility == chargers[port.charger_id].compatibility,
                "INCOMPATIBLE_PACK",
            )
        connectors = (
            [r.connector_geom for r in self.robots if r.connector_geom is not None]
            + [c.connector_geom for c in self.chargers]
            + [p.connector_geom for p in self.pack_charge_ports]
        )
        _require(all(_name(name) for name in connectors), "CONNECTOR_NAME")
        _require(len(set(connectors)) == len(connectors), "DUPLICATE_CONNECTOR")
        for pack in self.packs:
            _require(
                all(_name(v) for v in (pack.pack_id, pack.custody, pack.compatibility)), "PACK_ID"
            )
            _require(_number(pack.capacity_wh, 0.001, 100_000), "CAPACITY")
            _require(_number(pack.health_fraction, 0.001, 1), "HEALTH")
            _require(
                _number(pack.initial_energy_wh, 0, pack.capacity_wh * pack.health_fraction),
                "INITIAL_ENERGY",
            )
            _require(_number(pack.nominal_voltage_v, 0.1, 1000), "VOLTAGE")
            _require(
                _number(pack.initial_temperature_c, -40, 120)
                and _number(pack.ambient_temperature_c, -40, 120)
                and _number(pack.thermal_capacity_j_per_k, 1, 1e9)
                and _number(pack.cooling_w_per_k, 0, 10000),
                "THERMAL_MODEL",
            )
        packs = {p.pack_id: p for p in self.packs}
        _require(len(packs) == len(self.packs), "DUPLICATE_PACK")
        _require(len({p.custody for p in self.packs}) == len(self.packs), "DUPLICATE_CUSTODY")
        for robot in self.robots:
            _require(_name(robot.robot_name) and _name(robot.pack_id), "ROBOT_ID")
            _require(
                robot.pack_id in packs and packs[robot.pack_id].custody == robot.robot_name,
                "PACK_BINDING",
            )
            _require(
                type(robot.actuator_names) is tuple
                and 1 <= len(robot.actuator_names) <= 32
                and all(_name(n) for n in robot.actuator_names),
                "ACTUATOR_NAMES",
            )
            _require(_number(robot.actuator_efficiency, 0.001, 1), "EFFICIENCY")
            _require(
                all(_number(v, 0, 100_000) for v in (robot.idle_w, robot.aux_w, robot.max_tool_w)),
                "LOAD_BOUNDS",
            )
        _require(len({r.robot_name for r in self.robots}) == len(self.robots), "DUPLICATE_ROBOT")
        for charger in self.chargers:
            _require(
                all(
                    _name(v)
                    for v in (charger.charger_id, charger.connector_geom, charger.compatibility)
                ),
                "CHARGER_ID",
            )
            _require(
                _number(charger.max_power_w, 0.001, 100_000)
                and _number(charger.efficiency, 0.001, 1),
                "CHARGER_BOUNDS",
            )
            _require(
                _number(charger.taper_start_soc, 0, 0.99)
                and _number(charger.min_temperature_c, -40, 100)
                and _number(charger.max_temperature_c, -39, 120)
                and _number(charger.derate_temperature_c, -39, 119)
                and charger.min_temperature_c
                < charger.derate_temperature_c
                < charger.max_temperature_c,
                "CHARGE_LIMITS",
            )
        _require(
            len({c.charger_id for c in self.chargers}) == len(self.chargers), "DUPLICATE_CHARGER"
        )


@dataclass(frozen=True)
class PackState:
    pack_id: str
    custody: str
    energy_wh: float
    draw_wh: float = 0.0
    charge_input_wh: float = 0.0
    unserved_wh: float = 0.0
    charge_loss_wh: float = 0.0
    spill_wh: float = 0.0
    temperature_c: float = 25.0


@dataclass(frozen=True)
class EnergyFlow:
    pack_id: str
    demand_wh: float
    draw_wh: float
    charge_input_wh: float
    charge_loss_wh: float
    spill_wh: float
    unserved_wh: float
    before_wh: float
    after_wh: float


@dataclass(frozen=True)
class EnergySnapshot:
    run_id: str
    epoch: int
    tick: int
    packs: tuple[PackState, ...]
    profile_sha256: str
    dt_numerator: int
    dt_denominator: int
    audience: str = "PRIVATE_EVALUATOR"


@dataclass(frozen=True)
class EnergyStep:
    run_id: str
    epoch: int
    tick: int
    depleted_robots: tuple[str, ...]
    flows: tuple[EnergyFlow, ...]


@dataclass(frozen=True)
class EnergyObservation:
    """Local sensor value; canonical transport and eligibility are separate owners."""

    robot_name: str
    pack_id: str
    run_id: str
    epoch: int
    tick: int
    dt_numerator: int
    dt_denominator: int
    profile_sha256: str
    usable_capacity_wh: float
    soc_fraction: float
    soc_error_fraction: float
    voltage_v: float
    voltage_error_v: float
    current_a: float
    current_error_a: float


@dataclass(frozen=True)
class _EnergySample:
    owner: object
    end_tick: int
    forces: tuple[float, ...]
    velocities: tuple[float, ...]
    contacts: frozenset[tuple[int, int]]
    stopped_pack_ports: frozenset[str]


def _contacts(data, connector_mask=None) -> frozenset[tuple[int, int]]:
    # Validate every physical distance even when only charging connector pairs
    # matter. Native vector views avoid constructing millions of unrelated pairs.
    contacts = data.contact
    _require(bool(np.isfinite(contacts.dist).all()), "NONFINITE_CONTACT")
    active = (contacts.dist <= 0) & (contacts.efc_address >= 0)
    if connector_mask is not None:
        active &= connector_mask[contacts.geom1] & connector_mask[contacts.geom2]
    return frozenset(
        tuple(sorted((int(first), int(second))))
        for first, second in zip(contacts.geom1[active], contacts.geom2[active], strict=True)
    )


class EnergySystem:
    def __init__(self, model, profile: EnergyProfile, *, run_id: str, epoch: int):
        profile.validate()
        _require(_name(run_id) and type(epoch) is int and 1 <= epoch < 2**64, "CLOCK_IDENTITY")
        _require(_number(float(model.opt.timestep), 1e-6, 0.1), "TIMESTEP")
        self._dt = float(model.opt.timestep)
        self._model = model
        self._profile = profile
        self._run_id = run_id
        self._epoch = epoch
        self._tick = 0
        self._dt_fraction = Fraction(str(self._dt))
        self._last_current = {r.robot_name: 0.0 for r in profile.robots}
        self._outputs = {}
        self._connectors = {}
        for item in (*profile.robots, *profile.chargers, *profile.pack_charge_ports):
            if item.connector_geom is None:
                continue
            geom = mujoco.mj_name2id(model, mujoco.mjtObj.mjOBJ_GEOM, item.connector_geom)
            _require(geom >= 0, "CONNECTOR_BINDING")
            self._connectors[item.connector_geom] = geom
        self._connector_mask = np.zeros(model.ngeom, dtype=bool)
        self._connector_mask[list(self._connectors.values())] = True
        for port in profile.pack_charge_ports:
            geom = self._connectors[port.connector_geom]
            body = int(model.geom_bodyid[geom])
            _require(
                model.body(body).name == "part." + port.pack_id
                and model.body_rootid[body] == body
                and model.body_mass[body] > 0,
                "PACK_CHARGER_BODY_BINDING",
            )
        owned = set()
        for robot in profile.robots:
            outputs = []
            for name in robot.actuator_names:
                actuator = mujoco.mj_name2id(model, mujoco.mjtObj.mjOBJ_ACTUATOR, name)
                _require(actuator >= 0 and actuator not in owned, "ACTUATOR_BINDING")
                owned.add(actuator)
                _require(
                    model.actuator_outnum[actuator] == 1
                    and model.actuator_ctrlnum[actuator] == 1
                    and model.actuator_trntype[actuator] == mujoco.mjtTrn.mjTRN_JOINT,
                    "UNSUPPORTED_TRANSMISSION",
                )
                joint = int(model.actuator_trnid[actuator, 0])
                _require(
                    int(model.jnt_type[joint])
                    in (int(mujoco.mjtJoint.mjJNT_HINGE), int(mujoco.mjtJoint.mjJNT_SLIDE))
                    and not model.jnt_actfrclimited[joint]
                    and not model.jnt_actgravcomp[joint],
                    "UNSUPPORTED_JOINT_FORCE_MAPPING",
                )
                outputs.append(int(model.actuator_outadr[actuator]))
            self._outputs[robot.robot_name] = tuple(outputs)
        self._stand_output = None
        self._stand_supplied_wh = 0.0
        if profile.service_stand_actuator is not None:
            stand = mujoco.mj_name2id(
                model, mujoco.mjtObj.mjOBJ_ACTUATOR, profile.service_stand_actuator
            )
            _require(stand >= 0 and stand not in owned, "SERVICE_STAND_BINDING")
            joint = int(model.actuator_trnid[stand, 0])
            _require(
                model.actuator_trntype[stand] == mujoco.mjtTrn.mjTRN_JOINT
                and model.actuator_outnum[stand] == 1
                and model.actuator_ctrlnum[stand] == 1
                and model.joint(joint).name == "service-stand.lift"
                and model.jnt_type[joint] == mujoco.mjtJoint.mjJNT_SLIDE
                and model.body(int(model.jnt_bodyid[joint])).name == "service-stand"
                and not model.jnt_actfrclimited[joint]
                and not model.jnt_actgravcomp[joint],
                "SERVICE_STAND_BINDING",
            )
            self._stand_output = int(model.actuator_outadr[stand])
            owned.add(stand)
        _require(len(owned) == model.nactuator, "UNACCOUNTED_ACTUATOR")
        self._packs = {
            pack.pack_id: PackState(
                pack.pack_id,
                pack.custody,
                pack.initial_energy_wh,
                temperature_c=pack.initial_temperature_c,
            )
            for pack in profile.packs
        }
        self._specs = {p.pack_id: p for p in profile.packs}
        self._robots = {r.robot_name: r for r in profile.robots}
        self._chargers = {c.charger_id: c for c in profile.chargers}
        self._service = {}
        self._service_supplied_wh = {r.robot_name: 0.0 for r in profile.robots}

    def isolate_for_service(self, robot_name, operation_id, supply_limit_w):
        """Trusted native service owner only; caller proves physical stand/isolation."""
        _require(robot_name in self._robots and _name(operation_id), "SERVICE_IDENTITY")
        _require(_number(supply_limit_w, 1, 10000), "SERVICE_SUPPLY_BOUND")
        request = (operation_id, float(supply_limit_w))
        _require(
            robot_name not in self._service or self._service[robot_name] == request,
            "SERVICE_CONFLICT",
        )
        self._service[robot_name] = request

    def transfer_service_pack(
        self, operation_id, robot_name, pack_id, expected_custody, new_custody
    ):
        """Commit observed custody only, retaining all numerical pack history."""
        _require(
            robot_name in self._service and self._service[robot_name][0] == operation_id,
            "SERVICE_REQUIRED",
        )
        _require(pack_id in self._packs and _name(new_custody), "PACK_BINDING")
        pack = self._packs[pack_id]
        _require(pack.custody == expected_custody, "CUSTODY_CHANGED")
        _require(
            not any(
                p.pack_id != pack_id and p.custody == new_custody for p in self._packs.values()
            ),
            "CUSTODY_OCCUPIED",
        )
        _require(new_custody not in self._robots or new_custody == robot_name, "UNRELATED_ROBOT")
        _require(
            not any(
                r.pack_id == pack_id and r.robot_name != robot_name for r in self._robots.values()
            ),
            "UNRELATED_INSTALLED_PACK",
        )
        self._packs[pack_id] = replace(pack, custody=new_custody)

    def service_pack_compatible(self, robot_name, pack_id):
        _require(robot_name in self._robots and pack_id in self._specs, "PACK_BINDING")
        installed = self._specs[self._robots[robot_name].pack_id]
        candidate = self._specs[pack_id]
        return (
            candidate.compatibility == installed.compatibility
            and candidate.nominal_voltage_v == installed.nominal_voltage_v
        )

    def connect_service_pack(self, robot_name, operation_id, pack_id):
        """Caller has observed physical latch; reconnect for postcheck, no energy reset."""
        _require(
            robot_name in self._service and self._service[robot_name][0] == operation_id,
            "SERVICE_REQUIRED",
        )
        _require(
            pack_id in self._packs and self._packs[pack_id].custody == robot_name,
            "INSTALLED_CUSTODY",
        )
        robot = self._robots[robot_name]
        _require(
            self.service_pack_compatible(robot_name, pack_id)
            and self._packs[pack_id].energy_wh > 0,
            "PACK_COMPATIBILITY_OR_DEPLETED",
        )
        self._robots[robot_name] = replace(robot, pack_id=pack_id)
        del self._service[robot_name]

    def service_snapshot(self):
        """Private cut; external supply is separately integrated, never pack charge."""
        return {
            "isolated": dict(self._service),
            "supplied_wh": dict(self._service_supplied_wh),
            "stand_supplied_wh": self._stand_supplied_wh,
            "installed": {r.robot_name: r.pack_id for r in self._robots.values()},
        }

    def sample_step(self, data, *, end_tick: int) -> _EnergySample:
        """Capture matched step work/start contacts before the existing final forward."""
        _require(
            data.model is self._model and type(end_tick) is int and end_tick == self._tick + 1,
            "SAMPLE_IDENTITY",
        )
        _require(
            math.isclose(data.time, end_tick * self._dt, rel_tol=1e-8, abs_tol=1e-9),
            "NATIVE_TIME_MISMATCH",
        )
        return _EnergySample(
            self,
            end_tick,
            tuple(map(float, data.actuator_force)),
            tuple(map(float, data.actuator_velocity)),
            _contacts(data, self._connector_mask),
            self._stopped_pack_ports(data),
        )

    def _stopped_pack_ports(self, data):
        stopped = set()
        for port in self._profile.pack_charge_ports:
            body = int(self._model.geom_bodyid[self._connectors[port.connector_geom]])
            velocity = data.cvel[body]
            angular = math.sqrt(sum(float(v) ** 2 for v in velocity[:3]))
            linear = math.sqrt(sum(float(v) ** 2 for v in velocity[3:]))
            if (
                linear <= port.max_connected_speed_m_s
                and angular <= port.max_connected_angular_speed_rad_s
            ):
                stopped.add(port.pack_id)
        return frozenset(stopped)

    def advance(
        self,
        data,
        *,
        end_tick: int,
        tool_loads=None,
        connections: tuple[ChargeConnection, ...] = (),
        sample: _EnergySample | None = None,
    ) -> EnergyStep:
        _require(
            type(end_tick) is int and end_tick == self._tick + 1 and end_tick < 2**64,
            "NONCONSECUTIVE_TICK",
        )
        _require(
            data.model is self._model and float(self._model.opt.timestep) == self._dt,
            "NATIVE_MODEL_CHANGED",
        )
        _require(
            math.isfinite(data.time)
            and math.isclose(data.time, end_tick * self._dt, rel_tol=1e-8, abs_tol=1e-9),
            "NATIVE_TIME_MISMATCH",
        )
        loads = {} if tool_loads is None else tool_loads
        _require(isinstance(loads, dict) and set(loads) <= set(self._outputs), "TOOL_LOAD_BINDING")
        _require(
            type(connections) is tuple and len(connections) <= len(self._chargers),
            "CONNECTION_COUNT",
        )
        if sample is not None:
            _require(
                isinstance(sample, _EnergySample)
                and sample.owner is self
                and sample.end_tick == end_tick,
                "SAMPLE_IDENTITY",
            )
        forces = data.actuator_force if sample is None else sample.forces
        velocities = data.actuator_velocity if sample is None else sample.velocities
        charge = {}
        end_contacts = _contacts(data, self._connector_mask)
        used_chargers = set()
        for connection in connections:
            _require(isinstance(connection, ChargeConnection), "CONNECTION_TYPE")
            _require(_name(connection.robot_name) and _name(connection.charger_id), "CONNECTION_ID")
            _require(
                connection.robot_name in self._robots and connection.charger_id in self._chargers,
                "CONNECTION_BINDING",
            )
            _require(connection.robot_name not in self._service, "ISOLATED_CHARGE_DENIED")
            robot = self._robots[connection.robot_name]
            charger = self._chargers[connection.charger_id]
            _require(robot.connector_geom is not None, "CONNECTOR_NOT_MODELED")
            _require(
                robot.pack_id not in charge and charger.charger_id not in used_chargers,
                "CONNECTION_EXCLUSIVE",
            )
            _require(
                charger.compatibility == self._specs[robot.pack_id].compatibility,
                "INCOMPATIBLE_PACK",
            )
            _require(_number(connection.power_w, 0, charger.max_power_w), "CHARGE_POWER_BOUNDS")
            used_chargers.add(charger.charger_id)
            _require(sample is not None, "CHARGING_REQUIRES_STEP_SAMPLE")
            pair = tuple(
                sorted(
                    (
                        self._connectors[robot.connector_geom],
                        self._connectors[charger.connector_geom],
                    )
                )
            )
            contacting = pair in sample.contacts and pair in end_contacts
            charge[robot.pack_id] = self._charging_power(
                robot.pack_id, charger, connection.power_w, contacting
            )
        # One physical pack at a time per finite charger; installed packs cannot
        # draw from this path. Both native contact boundaries must agree.
        spare_candidates = {}
        installed = {robot.pack_id for robot in self._robots.values()}
        end_stopped = self._stopped_pack_ports(data)
        for port in self._profile.pack_charge_ports:
            if port.pack_id in installed or port.charger_id in used_chargers:
                continue
            charger = self._chargers[port.charger_id]
            pair = tuple(
                sorted(
                    (
                        self._connectors[port.connector_geom],
                        self._connectors[charger.connector_geom],
                    )
                )
            )
            if (
                sample is not None
                and pair in sample.contacts
                and pair in end_contacts
                and port.pack_id in sample.stopped_pack_ports
                and port.pack_id in end_stopped
            ):
                spare_candidates.setdefault(port.charger_id, []).append(port.pack_id)
        for charger_id, packs in spare_candidates.items():
            if len(packs) == 1:
                charger = self._chargers[charger_id]
                charge[packs[0]] = self._charging_power(
                    packs[0], charger, charger.max_power_w, True
                )
        stand_supplied = self._stand_supplied_wh
        if self._stand_output is not None:
            i = self._stand_output
            _require(
                math.isfinite(float(forces[i])) and math.isfinite(float(velocities[i])),
                "NONFINITE_STAND_ACTUATOR",
            )
            power = (
                max(float(forces[i]) * float(velocities[i]), 0.0)
                / self._profile.service_stand_efficiency
            )
            _require(
                _number(power, 0, self._profile.service_stand_max_power_w),
                "SERVICE_STAND_SUPPLY_EXCEEDED",
            )
            stand_supplied += power * self._dt * self._profile.energy_multiplier / 3600
            _require(math.isfinite(stand_supplied), "NONFINITE_STAND_ENERGY")
        next_packs = dict(self._packs)
        next_service = dict(self._service_supplied_wh)
        next_current = {}
        flows = []
        scale = self._dt * self._profile.energy_multiplier / 3600
        for robot in self._robots.values():
            pack = self._packs[robot.pack_id]
            tool_w = loads.get(robot.robot_name, 0.0)
            _require(_number(tool_w, 0, robot.max_tool_w), "TOOL_LOAD_BOUNDS")
            _require(
                all(
                    math.isfinite(float(forces[i])) and math.isfinite(float(velocities[i]))
                    for i in self._outputs[robot.robot_name]
                ),
                "NONFINITE_ACTUATOR",
            )
            mechanical = sum(
                max(float(forces[i]) * float(velocities[i]), 0.0)
                for i in self._outputs[robot.robot_name]
            )
            draw = (
                robot.idle_w + robot.aux_w + tool_w + mechanical / robot.actuator_efficiency
            ) * scale
            _require(math.isfinite(draw), "NONFINITE_DRAW")
            if robot.robot_name in self._service:
                _require(
                    draw <= self._service[robot.robot_name][1] * scale, "SERVICE_SUPPLY_EXCEEDED"
                )
                next_service[robot.robot_name] += draw
                _require(math.isfinite(next_service[robot.robot_name]), "NONFINITE_SERVICE_ENERGY")
                next_current[robot.robot_name] = 0.0
                flows.append(
                    EnergyFlow(pack.pack_id, 0, 0, 0, 0, 0, 0, pack.energy_wh, pack.energy_wh)
                )
                continue
            power, efficiency = charge.get(robot.pack_id, (0.0, 1.0))
            next_packs[robot.pack_id], flow = self._integrate_pack(
                pack, draw, power, efficiency, scale
            )
            flows.append(flow)
            # Signed pack current: positive discharge. The accelerated multiplier
            # is already in the energy flow; voltage is the declared nominal model.
            next_current[robot.robot_name] = (
                (flow.draw_wh - (flow.charge_input_wh - flow.charge_loss_wh) + flow.spill_wh)
                * 3600
                / self._dt
                / self._specs[robot.pack_id].nominal_voltage_v
            )
            _require(math.isfinite(next_current[robot.robot_name]), "NONFINITE_CURRENT")
        for pack_id in set(charge) - installed:
            power, efficiency = charge[pack_id]
            next_packs[pack_id], flow = self._integrate_pack(
                self._packs[pack_id], 0.0, power, efficiency, scale
            )
            flows.append(flow)
        self._stand_supplied_wh = stand_supplied
        self._service_supplied_wh = next_service
        self._packs = next_packs
        self._last_current = next_current
        self._tick = end_tick
        return EnergyStep(
            self._run_id,
            self._epoch,
            end_tick,
            tuple(
                r.robot_name
                for r in self._robots.values()
                if r.robot_name not in self._service and self._packs[r.pack_id].energy_wh == 0
            ),
            tuple(flows),
        )

    def _charging_power(self, pack_id, charger, requested_power, contacting):
        state = self._packs[pack_id]
        spec = self._specs[pack_id]
        soc = state.energy_wh / (spec.capacity_wh * spec.health_fraction)
        taper = min(1.0, max(0.0, (1 - soc) / (1 - charger.taper_start_soc)))
        cooling_fraction = min(
            1.0,
            spec.cooling_w_per_k
            * self._dt
            * self._profile.energy_multiplier
            / spec.thermal_capacity_j_per_k,
        )
        passive_temperature = (
            state.temperature_c
            + (spec.ambient_temperature_c - state.temperature_c) * cooling_fraction
        )
        upper_temperature = max(state.temperature_c, passive_temperature)
        thermal = min(
            1.0,
            max(
                0.0,
                (charger.max_temperature_c - upper_temperature)
                / (charger.max_temperature_c - charger.derate_temperature_c),
            ),
        )
        if min(state.temperature_c, passive_temperature) < charger.min_temperature_c:
            thermal = 0.0
        power = requested_power * taper * thermal if contacting else 0.0
        # Conservatively reject power that would cross the thermal ceiling
        # within this accelerated energy interval; cooling cannot grant power.
        if charger.efficiency < 1:
            headroom = (
                max(0.0, charger.max_temperature_c - upper_temperature)
                * spec.thermal_capacity_j_per_k
            )
            power = min(
                power,
                headroom / ((1 - charger.efficiency) * self._dt * self._profile.energy_multiplier),
            )
        return power, charger.efficiency

    def _integrate_pack(self, pack, draw, power, efficiency, scale):
        incoming = power * scale
        stored = efficiency * incoming
        loss = incoming - stored
        capacity = self._specs[pack.pack_id].capacity_wh * self._specs[pack.pack_id].health_fraction
        raw = pack.energy_wh + stored - draw
        energy = min(capacity, max(0.0, raw))
        supplied = min(pack.energy_wh + stored, draw)
        unserved = draw - supplied
        spill = max(0.0, raw - capacity)
        totals = (
            energy,
            pack.draw_wh + supplied,
            pack.charge_input_wh + incoming,
            pack.unserved_wh + unserved,
            pack.charge_loss_wh + loss,
            pack.spill_wh + spill,
        )
        _require(all(math.isfinite(value) for value in totals), "NONFINITE_ENERGY")
        spec = self._specs[pack.pack_id]
        cooling_fraction = min(
            1.0,
            spec.cooling_w_per_k
            * self._dt
            * self._profile.energy_multiplier
            / spec.thermal_capacity_j_per_k,
        )
        temperature = (
            pack.temperature_c
            + (spec.ambient_temperature_c - pack.temperature_c) * cooling_fraction
            + loss * 3600 / spec.thermal_capacity_j_per_k
        )
        _require(math.isfinite(temperature), "NONFINITE_TEMPERATURE")
        updated = PackState(pack.pack_id, pack.custody, *totals, temperature)
        flow = EnergyFlow(
            pack.pack_id,
            draw,
            supplied,
            incoming,
            loss,
            spill,
            unserved,
            pack.energy_wh,
            energy,
        )
        return updated, flow

    def snapshot(self) -> EnergySnapshot:
        return EnergySnapshot(
            self._run_id,
            self._epoch,
            self._tick,
            tuple(self._packs.values()),
            self._profile.sha256,
            self._dt_fraction.numerator,
            self._dt_fraction.denominator,
        )

    def observation(self, robot_name: str) -> EnergyObservation:
        _require(robot_name in self._robots, "ROBOT_BINDING")
        _require(robot_name not in self._service, "ISOLATED_PACK_TELEMETRY_UNAVAILABLE")
        robot = self._robots[robot_name]
        pack = self._specs[robot.pack_id]
        state = self._packs[robot.pack_id]
        error = self._profile.telemetry
        capacity = pack.capacity_wh * pack.health_fraction
        return EnergyObservation(
            robot_name,
            pack.pack_id,
            self._run_id,
            self._epoch,
            self._tick,
            self._dt_fraction.numerator,
            self._dt_fraction.denominator,
            self._profile.sha256,
            capacity,
            min(1.0, max(0.0, state.energy_wh / capacity + error.soc_bias_fraction)),
            error.soc_error_fraction,
            pack.nominal_voltage_v + error.voltage_bias_v,
            error.voltage_error_v,
            self._last_current[robot_name] + error.current_bias_a,
            error.current_error_a,
        )


def load_energy_profile(raw: bytes) -> EnergyProfile:
    """Decode caller-supplied profile bytes; no I/O, network or implicit default."""
    _require(type(raw) is bytes and 0 < len(raw) <= 65536, "PROFILE_BYTE_LIMIT")

    def unique(pairs):
        result = {}
        for key, value in pairs:
            _require(key not in result, "DUPLICATE_JSON_KEY")
            result[key] = value
        return result

    def constant(_):
        raise PhysicsError("INVALID_ENERGY", "NONFINITE_JSON")

    try:
        values = json.loads(raw, object_pairs_hook=unique, parse_constant=constant)
        for name, cls in (("packs", PackSpec), ("robots", RobotPower), ("chargers", ChargerSpec)):
            rows = values[name]
            if name == "robots":
                rows = [dict(row, actuator_names=tuple(row["actuator_names"])) for row in rows]
            values[name] = tuple(cls(**row) for row in rows)
        values["pack_charge_ports"] = tuple(
            PackChargePort(**row) for row in values.get("pack_charge_ports", ())
        )
        values["telemetry"] = TelemetryError(**values["telemetry"])
        profile = EnergyProfile(**values)
        profile.validate()
        return profile
    except (KeyError, TypeError, ValueError, OverflowError, RecursionError) as error:
        if isinstance(error, PhysicsError):
            raise
        raise PhysicsError("INVALID_ENERGY", "MALFORMED_PROFILE") from error
