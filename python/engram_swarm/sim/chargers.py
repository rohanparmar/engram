"""Authored finite charging geometry. Connections are observed, never teleported."""

from dataclasses import asdict, dataclass
import hashlib
import json
import math
import xml.etree.ElementTree as ET

from .energy import EnergyProfile
from .profiles import PhysicsError, WorldProfile


@dataclass(frozen=True)
class DockStation:
    charger_id: str
    connector_position_m: tuple[float, float, float]
    yaw_rad: float = 0.0


@dataclass(frozen=True)
class ChargingLayout:
    stations: tuple[DockStation, ...]
    alignment_tolerance_rad: float = 0.06
    lateral_tolerance_m: float = 0.025
    max_connected_speed_m_s: float = 0.02
    pack_stations: tuple[DockStation, ...] = ()

    @property
    def sha256(self):
        material = asdict(self)
        if not self.pack_stations:
            material.pop("pack_stations")
        return hashlib.sha256(
            json.dumps(material, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()
        ).hexdigest()

    def compose(self, root: ET.Element, world: WorldProfile, energy: EnergyProfile):
        energy.validate()
        if (
            type(self.stations) is not tuple
            or not 1 <= len(self.stations) <= 16
            or not all(isinstance(s, DockStation) for s in self.stations)
            or len({s.charger_id for s in self.stations}) != len(self.stations)
            or type(self.pack_stations) is not tuple
            or len(self.pack_stations) > 1
            or not all(isinstance(s, DockStation) for s in self.pack_stations)
            or len({s.charger_id for s in self.stations + self.pack_stations})
            != len(self.stations) + len(self.pack_stations)
            or {s.charger_id for s in self.pack_stations}
            != {p.charger_id for p in energy.pack_charge_ports}
            or {s.charger_id for s in self.stations + self.pack_stations}
            != {c.charger_id for c in energy.chargers}
        ):
            raise PhysicsError("INVALID_CHARGER", "STATION_BINDING")
        for value, upper in (
            (self.alignment_tolerance_rad, 0.1),
            (self.lateral_tolerance_m, 0.05),
            (self.max_connected_speed_m_s, 0.05),
        ):
            if (
                type(value) not in (int, float)
                or not math.isfinite(value)
                or not 0 < value <= upper
            ):
                raise PhysicsError("INVALID_CHARGER", "CONTACT_TOLERANCE")
        equality = root.find("equality")
        if equality is None:
            equality = ET.SubElement(root, "equality")
        robots = {r.name: r for r in world.robots}
        for robot in energy.robots:
            if robot.connector_geom is None or robot.robot_name not in robots:
                raise PhysicsError("INVALID_CHARGER", "ROBOT_CONNECTOR_REQUIRED")
            body = root.find(f"./worldbody/body[@name='{robot.robot_name}.base']")
            if body is None:
                raise PhysicsError("INVALID_CHARGER", "ROBOT_BODY")
            ET.SubElement(
                body,
                "site",
                name=f"{robot.robot_name}.dock-latch",
                pos=f"{robots[robot.robot_name].half_size_m[0] + 0.025} 0 0",
                size=".001",
                rgba="0 0 0 0",
            )
            ET.SubElement(
                body,
                "geom",
                name=robot.connector_geom,
                type="sphere",
                size="0.025",
                pos=f"{robots[robot.robot_name].half_size_m[0] + 0.025} 0 0",
                mass="0.03",
                rgba="0.2 0.7 0.9 1",
                friction="0.1 0.001 0.0001",
            )
        configs = {c.charger_id: c for c in energy.chargers}
        for station in self.stations + self.pack_stations:
            if (
                type(station.connector_position_m) is not tuple
                or len(station.connector_position_m) != 3
                or not all(
                    type(v) in (int, float) and math.isfinite(v) and abs(v) <= 100
                    for v in (*station.connector_position_m, station.yaw_rad)
                )
            ):
                raise PhysicsError("INVALID_CHARGER", "STATION_POSE")
            x, y, z = station.connector_position_m
            ET.SubElement(
                root.find("worldbody"),
                "site",
                name=f"{station.charger_id}.dock-latch",
                pos=f"{x - 0.032 * math.cos(station.yaw_rad)} {y - 0.032 * math.sin(station.yaw_rad)} {z}",
                quat=f"{math.cos(station.yaw_rad / 2)} 0 0 {math.sin(station.yaw_rad / 2)}",
                size=".001",
                rgba="0 0 0 0",
            )
            for robot in energy.robots if station in self.stations else ():
                ET.SubElement(
                    equality,
                    "weld",
                    name=f"{robot.robot_name}.{station.charger_id}.latch",
                    site1=f"{robot.robot_name}.dock-latch",
                    site2=f"{station.charger_id}.dock-latch",
                    active="false",
                    solref=".01 1",
                    torquescale=".1",
                )
            ET.SubElement(
                root.find("worldbody"),
                "geom",
                name=configs[station.charger_id].connector_geom,
                type="box",
                size="0.008 0.055 0.055" if station in self.stations else "0.035 0.035 0.003",
                pos=" ".join(map(str, station.connector_position_m)),
                quat=f"{math.cos(station.yaw_rad / 2)} 0 0 {math.sin(station.yaw_rad / 2)}",
                rgba="0.95 0.7 0.15 1",
                friction="0.1 0.001 0.0001",
            )


def load_charging_layout(raw: bytes) -> ChargingLayout:
    """Decode trusted bounded layout bytes; World validates compiled bindings."""
    if type(raw) is not bytes or not 0 < len(raw) <= 65536:
        raise PhysicsError("INVALID_CHARGER", "LAYOUT_BYTE_LIMIT")

    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate key")
            result[key] = value
        return result

    def constant(_):
        raise ValueError("nonfinite number")

    try:
        values = json.loads(raw, object_pairs_hook=unique, parse_constant=constant)
        values["stations"] = tuple(
            DockStation(**dict(row, connector_position_m=tuple(row["connector_position_m"])))
            for row in values["stations"]
        )
        values["pack_stations"] = tuple(
            DockStation(**dict(row, connector_position_m=tuple(row["connector_position_m"])))
            for row in values.get("pack_stations", ())
        )
        return ChargingLayout(**values)
    except (KeyError, TypeError, ValueError, OverflowError, RecursionError) as error:
        raise PhysicsError("INVALID_CHARGER", "MALFORMED_LAYOUT") from error
