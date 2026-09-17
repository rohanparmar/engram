"""Bounded final docking approach; wheel setpoints only, no pose/energy writes."""

from dataclasses import dataclass
import math

from engram_swarm.sim.controllers import CommandStatus, angle_delta
from engram_swarm.sim.energy import ChargeConnection, _contacts
from engram_swarm.sim.profiles import PhysicsError


@dataclass(frozen=True)
class DockCommand:
    execution_id: str
    robot_name: str
    charger_id: str
    max_duration_ticks: int
    max_speed_m_s: float
    target_soc: float


class DockingController:
    def __init__(self, world, layout):
        self.world, self.layout = world, layout
        self.commands = {}
        self.statuses = {}
        self.active = {}
        self.stations = {s.charger_id: s for s in layout.stations}
        self.robots = {r.robot_name: r for r in world._energy_profile.robots}
        self.chargers = {
            c.charger_id: c for c in world._energy_profile.chargers if c.charger_id in self.stations
        }
        self.bindings = {
            r.robot_name: world._model.geom(r.connector_geom).id for r in self.robots.values()
        }
        self.ports = {
            c.charger_id: world._model.geom(c.connector_geom).id for c in self.chargers.values()
        }
        self.connections = ()
        self.latches = {
            (r, c): world._model.equality(f"{r}.{c}.latch").id
            for r in self.robots
            for c in self.chargers
        }

    def submit(self, command):
        if (
            not isinstance(command, DockCommand)
            or not isinstance(command.execution_id, str)
            or not 1 <= len(command.execution_id) <= 128
            or not isinstance(command.robot_name, str)
            or not isinstance(command.charger_id, str)
        ):
            raise PhysicsError("INVALID_COMMAND", "DOCK_COMMAND")
        if command.execution_id in self.commands:
            if self.commands[command.execution_id] != command:
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            return self.statuses[command.execution_id]
        if command.robot_name not in self.robots or command.charger_id not in self.stations:
            raise PhysicsError("INVALID_COMMAND", "DOCK_BINDING")
        if (
            type(command.max_duration_ticks) is not int
            or not 1 <= command.max_duration_ticks <= self.world.profile.max_command_ticks
            or type(command.max_speed_m_s) not in (int, float)
            or not math.isfinite(command.max_speed_m_s)
            or not 0 < command.max_speed_m_s <= min(0.2, self.world.profile.max_speed_m_s)
            or type(command.target_soc) not in (int, float)
            or not math.isfinite(command.target_soc)
            or not 0 < command.target_soc <= 0.99
        ):
            raise PhysicsError("INVALID_COMMAND", "DOCK_BOUNDS")
        if command.robot_name in self.active or any(
            c.charger_id == command.charger_id for c in self.active.values()
        ):
            raise PhysicsError("RESOURCE_BUSY", "DOCK_OCCUPIED")
        robot = self.robots[command.robot_name]
        pack = next(p for p in self.world._energy_profile.packs if p.pack_id == robot.pack_id)
        if pack.compatibility != self.chargers[command.charger_id].compatibility:
            raise PhysicsError("INVALID_COMMAND", "INCOMPATIBLE_PACK")
        self.commands[command.execution_id] = command
        self.active[command.robot_name] = command
        self.transition(command, "APPROACHING")
        return self.statuses[command.execution_id]

    def transition(self, command, phase, reason=None):
        previous = self.statuses.get(command.execution_id)
        self.statuses[command.execution_id] = CommandStatus(
            command.execution_id,
            command.robot_name,
            phase,
            reason,
            self.world.tick if previous is None else previous.accepted_tick,
            self.world.tick,
        )

    def latch(self, command, enabled):
        index = self.latches[(command.robot_name, command.charger_id)]
        if bool(self.world._data.eq_active[index]) != enabled:
            self.world._data.eq_active[index] = int(enabled)
            self.world._forward_controls = None

    def cancel(self, execution_id):
        command = self.commands[execution_id]
        if self.active.get(command.robot_name) != command:
            return self.statuses[execution_id]
        self.transition(command, "UNKNOWN", "CANCELLED_CONNECTION")
        self.active.pop(command.robot_name, None)
        self.latch(command, False)
        self.world._data.ctrl[list(self.world._actuators[command.robot_name])] = 0
        self.connections = tuple(c for c in self.connections if c.robot_name != command.robot_name)
        return self.statuses[execution_id]

    def contact(self, command):
        data = self.world._data
        robot = self.bindings[command.robot_name]
        station = self.ports[command.charger_id]
        if tuple(sorted((robot, station))) not in _contacts(data):
            return False
        pose = self.world.observe(command.robot_name)
        target = self.stations[command.charger_id]
        dx, dy = (float(data.geom_xpos[robot, i] - data.geom_xpos[station, i]) for i in (0, 1))
        lateral = abs(-math.sin(target.yaw_rad) * dx + math.cos(target.yaw_rad) * dy)
        return (
            abs(angle_delta(target.yaw_rad, pose.pose.yaw_rad))
            <= self.layout.alignment_tolerance_rad
            and lateral <= self.layout.lateral_tolerance_m
            and pose.speed_m_s <= self.layout.max_connected_speed_m_s
            and abs(pose.yaw_rate_rad_s) <= 0.05
        )

    def update(self):
        connections = []
        for name, command in list(self.active.items()):
            status = self.statuses[command.execution_id]
            controls = (0.0, 0.0)
            if status.phase == "UNKNOWN":
                pass
            elif self.world.tick >= status.accepted_tick + command.max_duration_ticks:
                self.transition(command, "UNKNOWN", "DOCK_DEADLINE")
            elif status.phase == "CHARGING" and (
                not self.contact(command)
                or not self.world._data.eq_active[self.latches[(name, command.charger_id)]]
            ):
                self.transition(command, "UNKNOWN", "CONNECTION_LOST")
            elif (
                status.phase == "CHARGING"
                and self.world._energy.observation(name).soc_fraction
                - self.world._energy.observation(name).soc_error_fraction
                >= command.target_soc
            ):
                self.transition(command, "COMPLETED", "CHARGE_TARGET_OBSERVED")
                del self.active[name]
                self.latch(command, False)
            else:
                pose = self.world.observe(name)
                station = self.stations[command.charger_id]
                offset = self.world._robots[name].half_size_m[0] + 0.05
                x = station.connector_position_m[0] - math.cos(station.yaw_rad) * offset
                y = station.connector_position_m[1] - math.sin(station.yaw_rad) * offset
                distance = math.hypot(x - pose.pose.x_m, y - pose.pose.y_m)
                heading = angle_delta(
                    math.atan2(y - pose.pose.y_m, x - pose.pose.x_m)
                    if distance > 0.08
                    else station.yaw_rad,
                    pose.pose.yaw_rad,
                )
                linear = (
                    min(command.max_speed_m_s, max(0.015, distance)) if abs(heading) < 0.4 else 0.0
                )
                angular = max(-0.4, min(0.4, heading * 2.0))
                robot_site = self.world._model.site(f"{name}.dock-latch").id
                dock_site = self.world._model.site(f"{command.charger_id}.dock-latch").id
                residual = (
                    float(
                        sum(
                            (
                                self.world._data.site_xpos[robot_site, i]
                                - self.world._data.site_xpos[dock_site, i]
                            )
                            ** 2
                            for i in range(3)
                        )
                    )
                    ** 0.5
                )
                if self.contact(command) and residual <= 0.005:
                    self.latch(command, True)
                    self.transition(command, "CHARGING")
                    connections.append(
                        ChargeConnection(
                            command.charger_id, name, self.chargers[command.charger_id].max_power_w
                        )
                    )
                    linear = 0.0
                    angular = 0.0
                radius = self.world.profile.wheel_radius_m
                track = self.world.profile.track_width_m
                controls = (
                    (linear - angular * track / 2) / radius,
                    (linear + angular * track / 2) / radius,
                )
            self.world._data.ctrl[list(self.world._actuators[name])] = controls
        self.connections = tuple(connections)
        return self.connections

    def end_connections(self):
        """A fresh post-forward alignment/speed check also gates this interval."""
        connected = []
        for connection in self.connections:
            command = self.active[connection.robot_name]
            if self.world._data.eq_active[
                self.latches[(connection.robot_name, connection.charger_id)]
            ] and self.contact(command):
                connected.append(connection)
            else:
                self.transition(command, "UNKNOWN", "CONNECTION_LOST")
                self.world._data.ctrl[list(self.world._actuators[command.robot_name])] = 0
                self.world._forward_controls = None
        self.connections = tuple(connected)
        return self.connections

    def fail_closed(self, reason):
        for command in self.active.values():
            self.transition(command, "UNKNOWN", reason)
        self.connections = ()
