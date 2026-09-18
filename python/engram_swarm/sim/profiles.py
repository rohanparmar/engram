"""Operator-authored, synthetic base-only qualification profile."""

from __future__ import annotations

from dataclasses import asdict, dataclass
from functools import cached_property
import hashlib
import json
import math
from pathlib import Path

# Explicit inner-position acquisition; all earlier profile digests retain v1 control.
NAVIGATION_PROFILE_SHA256 = "a1108feebc5be24e91099b13d4a8b04f57313e96bc8b0ad3534fd01abc8f5911"
RACK_BALANCED_PROFILE_SHA256 = "0b6c7e296700cb90b4d36103a30e194751dffbf17fb031ebed21e5de9acb59d8"
SECOND_RACK_BALANCED_PROFILE_SHA256 = (
    "e1257505aba3632ee8f2d3f943c4e796eebf9aae60d2a946bc6d32025f067311"
)
SOLAR_BASE_BALANCED_PROFILE_SHA256 = (
    "20f2c49637fdb16f1041fc307fbee57e14935ccc287675e602af01d4ac698416"
)
MAST_APPROACH_PROFILE_SHA256 = "db475b660c474c42c8c3b81aeb050b44b9f0d194bee26090f4ab8a6d5df508bc"
NORTH_LOADED_PROFILE_SHA256 = "de37fb31e99e2f9be6e3a56b6616a33344aa31c4a35727e880fe490b3924f9c3"
FULL_CARRIER_V2_PROFILE_SHA256 = "40314161830194d91b446040f6322a0229076d5c4e08b3a6db6a5cb634bbc37b"
FULL_CARRIER_V3_PROFILE_SHA256 = "04390f3e3744a3cd1cb0bb3268cfc190f5afb3790aa6ac2ab6905506931b89ac"
FULL_CARRIER_V4_PROFILE_SHA256 = "ea1193ff4e7eef13cdc5fe82acccf5167adb4bf41e99606af78f268a59b9277f"
FULL_CARRIER_PROFILE_SHA256 = "b13e552f438417263024ae94c38913193bd8f5da729d803406194dbff0ed8219"


class PhysicsError(ValueError):
    def __init__(self, code: str, reason: str):
        self.code = code
        self.reason = reason
        super().__init__(f"{code}: {reason}")


@dataclass(frozen=True)
class RobotProfile:
    name: str
    role: str
    chassis_mass_kg: float
    half_size_m: tuple[float, float, float]
    start_xy_m: tuple[float, float]
    start_yaw_rad: float
    parked_replacement: bool
    rgba: tuple[float, float, float, float]


@dataclass(frozen=True)
class Zone:
    name: str
    x_m: float
    y_m: float
    yaw_rad: float


@dataclass(frozen=True)
class Obstacle:
    name: str
    position_m: tuple[float, float, float]
    half_size_m: tuple[float, float, float]


@dataclass(frozen=True)
class WorldProfile:
    profile_id: str
    engine: str
    engine_version: str
    dt_numerator: int
    dt_denominator: int
    control_every_ticks: int
    pad_half_size_m: tuple[float, float]
    wheel_radius_m: float
    wheel_half_width_m: float
    wheel_mass_kg: float
    track_width_m: float
    max_speed_m_s: float
    max_yaw_rate_rad_s: float
    max_acceleration_m_s2: float
    max_yaw_acceleration_rad_s2: float
    max_wheel_speed_rad_s: float
    max_motor_torque_nm: float
    velocity_gain: float
    proximity_max_range_m: float
    clearance_m: float
    position_tolerance_m: float
    heading_tolerance_rad: float
    stopped_speed_m_s: float
    stopped_yaw_rate_rad_s: float
    settle_ticks: int
    max_command_ticks: int
    max_stop_ticks: int
    max_measured_speed_m_s: float
    max_measured_angular_speed_rad_s: float
    robots: tuple[RobotProfile, ...]
    zones: tuple[Zone, ...]
    obstacles: tuple[Obstacle, ...]

    @cached_property
    def sha256(self) -> str:
        canonical = json.dumps(asdict(self), sort_keys=True, separators=(",", ":"), allow_nan=False)
        return hashlib.sha256(canonical.encode()).hexdigest()

    @property
    def dt(self) -> float:
        return self.dt_numerator / self.dt_denominator

    def validate(self) -> None:
        def require(condition: bool, reason: str) -> None:
            if not condition:
                raise PhysicsError("INVALID_PROFILE", reason)

        def finite(value) -> bool:
            return type(value) in {float, int} and math.isfinite(value)

        def vector(values, size: int, positive: bool = False) -> bool:
            return (
                isinstance(values, tuple)
                and len(values) == size
                and all(finite(v) and (not positive or v > 0) for v in values)
            )

        require(isinstance(self.profile_id, str) and bool(self.profile_id), "PROFILE_ID_REQUIRED")
        require(self.engine == "mujoco" and self.engine_version == "3.13.0", "UNQUALIFIED_ENGINE")
        require(
            type(self.dt_numerator) is int
            and type(self.dt_denominator) is int
            and self.dt_numerator == 1
            and self.dt_denominator == 500,
            "UNQUALIFIED_TIMESTEP",
        )
        require(
            type(self.control_every_ticks) is int and self.control_every_ticks == 10,
            "UNQUALIFIED_CONTROL_RATE",
        )
        require(
            type(self.settle_ticks) is int and 100 <= self.settle_ticks <= 1000,
            "INVALID_SETTLE_WINDOW",
        )
        require(
            type(self.max_command_ticks) is int and 1 <= self.max_command_ticks <= 30000,
            "INVALID_COMMAND_BOUND",
        )
        require(
            type(self.max_stop_ticks) is int and self.settle_ticks < self.max_stop_ticks <= 2500,
            "INVALID_STOP_BOUND",
        )
        require(
            finite(self.max_measured_speed_m_s)
            and self.max_speed_m_s <= self.max_measured_speed_m_s <= 1.3,
            "INVALID_TRANSIENT_SPEED_BOUND",
        )
        require(
            finite(self.max_measured_angular_speed_rad_s)
            and self.max_yaw_rate_rad_s <= self.max_measured_angular_speed_rad_s <= 2.4,
            "INVALID_TRANSIENT_ANGULAR_BOUND",
        )
        for name in (
            "wheel_radius_m",
            "wheel_half_width_m",
            "wheel_mass_kg",
            "track_width_m",
            "max_speed_m_s",
            "max_yaw_rate_rad_s",
            "max_acceleration_m_s2",
            "max_yaw_acceleration_rad_s2",
            "max_wheel_speed_rad_s",
            "max_motor_torque_nm",
            "velocity_gain",
            "proximity_max_range_m",
            "clearance_m",
            "position_tolerance_m",
            "heading_tolerance_rad",
            "stopped_speed_m_s",
            "stopped_yaw_rate_rad_s",
        ):
            value = getattr(self, name)
            require(finite(value) and 0 < value <= 1000, f"INVALID_{name.upper()}")
        require(vector(self.pad_half_size_m, 2, True), "INVALID_PAD")
        require(
            self.wheel_radius_m < 0.20 and self.wheel_half_width_m < self.track_width_m / 2,
            "INVALID_WHEEL_GEOMETRY",
        )
        require(
            (self.max_speed_m_s + self.max_yaw_rate_rad_s * self.track_width_m / 2)
            / self.wheel_radius_m
            <= self.max_wheel_speed_rad_s,
            "INCONSISTENT_VELOCITY_LIMITS",
        )
        require(
            self.max_speed_m_s <= 0.65 and self.max_yaw_rate_rad_s <= 0.8, "UNQUALIFIED_BASE_SPEED"
        )
        require(
            isinstance(self.robots, tuple)
            and len(self.robots) == 7
            and all(isinstance(r, RobotProfile) for r in self.robots),
            "SEVEN_ROBOTS_REQUIRED",
        )
        require(
            {r.name for r in self.robots} == {"C1", "C2", "C3", "A1", "L1", "I1", "S1"},
            "ROBOT_IDENTITIES_REQUIRED",
        )
        for robot in self.robots:
            require(
                finite(robot.chassis_mass_kg) and 0 < robot.chassis_mass_kg <= 1000, "INVALID_MASS"
            )
            require(
                vector(robot.half_size_m, 3, True)
                and robot.half_size_m[2] < 0.18
                and robot.half_size_m[1] < self.track_width_m / 2 - self.wheel_half_width_m,
                "INVALID_CHASSIS_GEOMETRY",
            )
            require(
                vector(robot.start_xy_m, 2) and finite(robot.start_yaw_rad), "INVALID_START_POSE"
            )
            require(vector(robot.rgba, 4) and all(0 <= c <= 1 for c in robot.rgba), "INVALID_COLOR")
            require(
                type(robot.parked_replacement) is bool
                and robot.parked_replacement == (robot.name == "C3"),
                "C3_MUST_REMAIN_PARKED",
            )
            require(
                all(
                    abs(v) + math.hypot(*robot.half_size_m[:2]) + self.clearance_m < bound
                    for v, bound in zip(robot.start_xy_m, self.pad_half_size_m)
                ),
                "START_OUTSIDE_PAD",
            )
        require(
            isinstance(self.zones, tuple)
            and self.zones
            and all(isinstance(z, Zone) for z in self.zones),
            "ZONES_REQUIRED",
        )
        require(len({z.name for z in self.zones}) == len(self.zones), "DUPLICATE_ZONE")
        for zone in self.zones:
            require(
                isinstance(zone.name, str)
                and bool(zone.name)
                and all(finite(v) for v in (zone.x_m, zone.y_m, zone.yaw_rad)),
                "INVALID_ZONE",
            )
            margin = max(math.hypot(*r.half_size_m[:2]) for r in self.robots) + self.clearance_m
            require(
                all(
                    abs(v) + margin < bound
                    for v, bound in zip((zone.x_m, zone.y_m), self.pad_half_size_m)
                ),
                "ZONE_OUTSIDE_PAD",
            )
        require(
            isinstance(self.obstacles, tuple)
            and all(isinstance(o, Obstacle) for o in self.obstacles),
            "INVALID_OBSTACLES",
        )
        require(len({o.name for o in self.obstacles}) == len(self.obstacles), "DUPLICATE_OBSTACLE")
        for obstacle in self.obstacles:
            require(
                isinstance(obstacle.name, str)
                and bool(obstacle.name)
                and obstacle.name != "authored-pad"
                and "." not in obstacle.name,
                "INVALID_OBSTACLE_NAME",
            )
            require(
                vector(obstacle.position_m, 3) and vector(obstacle.half_size_m, 3, True),
                "INVALID_OBSTACLE_GEOMETRY",
            )


def _unique_keys(pairs):
    values = {}
    for key, value in pairs:
        if key in values:
            raise PhysicsError("INVALID_PROFILE", "DUPLICATE_JSON_KEY")
        values[key] = value
    return values


def load_profile(path: str | Path | None = None) -> WorldProfile:
    if path is None:
        path = Path(__file__).resolve().parents[3] / "demo/swarm/physics/g1-profile.json"
    return load_profile_bytes(Path(path).read_bytes())


def load_profile_bytes(raw: bytes) -> WorldProfile:
    """Decode already hash-checked installed bytes without a second file read."""
    if type(raw) is not bytes or not 0 < len(raw) <= 65536:
        raise PhysicsError("INVALID_PROFILE", "PROFILE_BYTE_LIMIT")
    try:
        values = json.loads(raw, object_pairs_hook=_unique_keys)
        for group, cls in (("robots", RobotProfile), ("zones", Zone), ("obstacles", Obstacle)):
            values[group] = tuple(
                cls(**{k: tuple(v) if isinstance(v, list) else v for k, v in row.items()})
                for row in values[group]
            )
        values["pad_half_size_m"] = tuple(values["pad_half_size_m"])
        profile = WorldProfile(**values)
    except (KeyError, TypeError, ValueError) as error:
        raise PhysicsError("INVALID_PROFILE", "MALFORMED_PROFILE") from error
    profile.validate()
    return profile
