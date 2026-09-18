"""Bounded differential-drive control; outputs wheel velocity setpoints only."""

from __future__ import annotations

from dataclasses import dataclass
import math
from typing import TYPE_CHECKING

from .profiles import (
    FULL_CARRIER_PROFILE_SHA256,
    FULL_CARRIER_V2_PROFILE_SHA256,
    FULL_CARRIER_V3_PROFILE_SHA256,
    FULL_CARRIER_V4_PROFILE_SHA256,
    NAVIGATION_PROFILE_SHA256,
    RACK_BALANCED_PROFILE_SHA256,
    SECOND_RACK_BALANCED_PROFILE_SHA256,
    SOLAR_BASE_BALANCED_PROFILE_SHA256,
    NORTH_LOADED_PROFILE_SHA256,
    MAST_APPROACH_PROFILE_SHA256,
    WorldProfile,
    Zone,
)

if TYPE_CHECKING:
    from .world import RobotSample


@dataclass(frozen=True)
class MotionCommand:
    execution_id: str
    robot_name: str
    kind: str
    zone_name: str | None
    max_duration_ticks: int
    max_speed_m_s: float


@dataclass(frozen=True)
class CommandStatus:
    execution_id: str
    robot_name: str
    phase: str
    reason: str | None
    accepted_tick: int
    updated_tick: int


def angle_delta(target: float, actual: float) -> float:
    return math.atan2(math.sin(target - actual), math.cos(target - actual))


def approach(current: float, target: float, maximum_change: float) -> float:
    return current + max(-maximum_change, min(maximum_change, target - current))


@dataclass
class DriveController:
    command: MotionCommand
    accepted_tick: int
    phase: str = "ACCEPTED"
    reason: str | None = None
    linear_setpoint: float = 0.0
    angular_setpoint: float = 0.0
    position_acquired: bool = False
    stable_since_tick: int | None = None
    updated_tick: int | None = None

    @property
    def terminal(self) -> bool:
        return self.phase in {"COMPLETED", "STOPPED", "FAILED", "UNKNOWN"}

    def transition(self, phase: str, tick: int, reason: str | None = None) -> None:
        self.phase, self.updated_tick, self.reason = phase, tick, reason
        self.stable_since_tick = None

    def cancel(self, tick: int) -> CommandStatus:
        self.request_stop(tick, "CANCELLED")
        return self.status()

    def request_stop(self, tick: int, reason: str) -> None:
        if not self.terminal and self.phase != "STOP_REQUESTED":
            self.transition("STOP_REQUESTED", tick, reason)

    def update(
        self, sample: RobotSample, zone: Zone | None, profile: WorldProfile, tick: int
    ) -> tuple[float, float]:
        if self.phase == "ACCEPTED":
            self.transition("STARTED", tick)
        linear = angular = 0.0
        at_target = self.command.kind == "hold"
        if zone is not None and self.phase == "STARTED":
            distance = math.hypot(zone.x_m - sample.pose.x_m, zone.y_m - sample.pose.y_m)
            at_target = distance <= profile.position_tolerance_m
            if self.command.kind == "park" and profile.sha256 in {
                NAVIGATION_PROFILE_SHA256,
                RACK_BALANCED_PROFILE_SHA256,
                SECOND_RACK_BALANCED_PROFILE_SHA256,
                SOLAR_BASE_BALANCED_PROFILE_SHA256,
                NORTH_LOADED_PROFILE_SHA256,
                MAST_APPROACH_PROFILE_SHA256,
                FULL_CARRIER_PROFILE_SHA256,
                FULL_CARRIER_V2_PROFILE_SHA256,
                FULL_CARRIER_V3_PROFILE_SHA256,
                FULL_CARRIER_V4_PROFILE_SHA256,
            }:
                # Leave room for turn-induced drift. Reacquire position if the
                # original bound is crossed; final acceptance keeps that bound.
                if not at_target:
                    self.position_acquired = False
                elif distance <= profile.position_tolerance_m / 2:
                    self.position_acquired = True
                at_target = at_target and self.position_acquired
            heading = angle_delta(
                math.atan2(zone.y_m - sample.pose.y_m, zone.x_m - sample.pose.x_m),
                sample.pose.yaw_rad,
            )
            if not at_target:
                angular = max(
                    -profile.max_yaw_rate_rad_s, min(profile.max_yaw_rate_rad_s, heading * 2.5)
                )
                if abs(heading) < 0.65:
                    linear = min(self.command.max_speed_m_s, distance * 1.2) * max(
                        0.0, math.cos(heading)
                    )
            elif self.command.kind == "park":
                heading = angle_delta(zone.yaw_rad, sample.pose.yaw_rad)
                at_target = abs(heading) <= profile.heading_tolerance_rad
                angular = (
                    0.0
                    if at_target
                    else max(
                        -profile.max_yaw_rate_rad_s, min(profile.max_yaw_rate_rad_s, heading * 2.5)
                    )
                )
        stopping_distance = sample.speed_m_s**2 / (2 * profile.max_acceleration_m_s2)
        robot = next(robot for robot in profile.robots if robot.name == self.command.robot_name)
        if (
            linear > 0
            and min(reading.range_m for reading in sample.proximity)
            <= robot.half_size_m[0] + profile.clearance_m + stopping_distance
        ):
            self.request_stop(tick, "OBSTACLE_DETECTED")
        if sample.non_support_contact_count:
            self.request_stop(tick, "CONTACT_DETECTED")
        if self.phase == "STOP_REQUESTED":
            at_target = True
        if (
            at_target
            and sample.speed_m_s <= profile.stopped_speed_m_s
            and abs(sample.yaw_rate_rad_s) <= profile.stopped_yaw_rate_rad_s
            and abs(self.linear_setpoint) < 1e-8
            and abs(self.angular_setpoint) < 1e-8
        ):
            if self.stable_since_tick is None:
                self.stable_since_tick = tick
        else:
            self.stable_since_tick = None
        if (
            self.stable_since_tick is not None
            and tick - self.stable_since_tick >= profile.settle_ticks
            and not self.terminal
        ):
            phase = "COMPLETED"
            if self.phase == "STOP_REQUESTED":
                phase = "STOPPED" if self.reason == "CANCELLED" else "FAILED"
            self.transition(phase, tick, self.reason)
        if self.terminal or self.phase == "STOP_REQUESTED":
            linear = angular = 0.0
        dt = profile.dt * profile.control_every_ticks
        self.linear_setpoint = approach(
            self.linear_setpoint, linear, profile.max_acceleration_m_s2 * dt
        )
        self.angular_setpoint = approach(
            self.angular_setpoint, angular, profile.max_yaw_acceleration_rad_s2 * dt
        )
        half_turn = self.angular_setpoint * profile.track_width_m / 2
        limit = profile.max_wheel_speed_rad_s
        return tuple(
            max(-limit, min(limit, speed / profile.wheel_radius_m))
            for speed in (self.linear_setpoint - half_turn, self.linear_setpoint + half_turn)
        )

    def status(self) -> CommandStatus:
        return CommandStatus(
            self.command.execution_id,
            self.command.robot_name,
            self.phase,
            self.reason,
            self.accepted_tick,
            self.accepted_tick if self.updated_tick is None else self.updated_tick,
        )
