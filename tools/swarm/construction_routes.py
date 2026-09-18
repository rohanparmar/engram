"""Offline expansion of the declared stock plan into finite named route stages.

These are qualification candidates. No simulator state is read and no effect is
applied. The original task DAG is unchanged; route occupancy still gates motion.
"""

import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PLAN = ROOT / "tests/swarm/assembly/plans/full-stock-candidate-v5.json"


def expand_routes():
    plan = json.loads(PLAN.read_bytes())
    profile = json.loads(
        (ROOT / "demo/swarm/physics/construction-service-v1/profile.json").read_bytes()
    )
    positions = {r["name"]: (*r["start_xy_m"], r["start_yaw_rad"]) for r in profile["robots"]}
    zones, parents = [], []
    zone_names = {}
    for parent in plan["parents"]:
        stages = []
        name = parent["task_name"]

        def route(robot, points, *, loaded=False, reverse=False, speed=None):
            start = positions[robot]
            expanded = []
            previous = start
            for point in points:
                if not loaded and math.dist(previous[:2], point[:2]) > 1e-9:
                    travel_heading = math.atan2(point[1] - previous[1], point[0] - previous[0])
                    turn = math.atan2(
                        math.sin(travel_heading - previous[2]),
                        math.cos(travel_heading - previous[2]),
                    )
                    if abs(turn) > math.pi / 2 + 0.01:
                        expanded.append((*previous[:2], travel_heading))
                if not loaded and math.dist(previous[:2], point[:2]) > 1e-9:
                    travel_heading = math.atan2(point[1] - previous[1], point[0] - previous[0])
                    turn = math.atan2(
                        math.sin(point[2] - travel_heading), math.cos(point[2] - travel_heading)
                    )
                    if abs(turn) > 0.01:
                        expanded.append((*point[:2], travel_heading))
                expanded.append(point)
                previous = point
            for target in expanded:
                length = math.dist(start[:2], target[:2])
                if (
                    length < 1e-9
                    and abs(
                        math.atan2(math.sin(target[2] - start[2]), math.cos(target[2] - start[2]))
                    )
                    < 1e-9
                ):
                    continue
                steps = max(1, math.ceil(length / (4.0 if loaded else 2.5)))
                for index in range(1, steps + 1):
                    xy = [start[i] + (target[i] - start[i]) * index / steps for i in (0, 1)]
                    stage = f"s{len(stages):02d}-{robot}-{'carry' if loaded else 'navigate'}"
                    heading = (
                        math.atan2(target[1] - start[1], target[0] - start[0])
                        if not loaded and index < steps
                        else target[2]
                    )
                    key = tuple(round(v, 9) for v in (*xy, heading))
                    zone = zone_names.get(key)
                    if zone is None:
                        zone = f"full-route-{len(zones):03d}"
                        zone_names[key] = zone
                        zones.append(dict(name=zone, x_m=key[0], y_m=key[1], yaw_rad=key[2]))
                    stages.append(
                        dict(
                            stage_name=stage,
                            robot_name=robot,
                            operation="loaded_transport" if loaded else "navigate",
                            zone_name=zone,
                            reverse=reverse,
                            target_xy_yaw=[*xy, heading],
                            max_duration_ticks=30000 if loaded else 5000,
                            max_speed_m_s=speed
                            if speed is not None
                            else (
                                0.10
                                if len(parent["worker_names"]) == 2
                                else 0.05
                                if reverse
                                else 0.12
                            )
                            if loaded
                            else 0.45,
                            completes_task=False,
                        )
                    )
                start = target
            positions[robot] = start

        if "part_name" not in parent:
            ax, ay, _ = plan["anchors"][name]["xyz_m"]
            previous = positions["I1"]
            route(
                "I1", [(previous[0], 5.0, 0), (ax, 5.0, math.pi / 2), (ax, ay - 1.6, math.pi / 2)]
            )
            stages.append(
                dict(
                    stage_name="inspect", robot_name="I1", operation="inspect", completes_task=True
                )
            )
        else:
            for approach in parent["pickup_robot_poses"]:
                robot = approach["robot_name"]
                x, y, yaw = approach["x_m"], approach["y_m"], approach["yaw_rad"]
                previous = positions[robot]
                # Westbound empty motion puts the installed battery bracket
                # toward the north posts. Keep the existing lower corridor
                # while crossing their X=-3 position from an eastern worksite.
                north_y = 9.5 if previous[1] > 7.5 and previous[0] > -4.5 else 9.8
                if "pickup_waypoints" in parent:
                    points = [tuple(point) for point in parent["pickup_waypoints"][robot]]
                elif name.endswith(".base") or ".tray-" in name:
                    points = (
                        [(previous[0], north_y, 0), (x, north_y, -math.pi / 2), (x, y, yaw)]
                        if previous[1] > 7.5
                        else [
                            (previous[0], 5.4, 0),
                            (-6.5, 5.4, math.pi / 2),
                            (-6.5, 9.8, math.pi),
                            (x, 9.8, -math.pi / 2),
                            (x, y, yaw),
                        ]
                    )
                elif name.endswith((".mast", ".rail", ".top-rail")):
                    points = (
                        [
                            (previous[0], north_y, math.pi),
                            (-6.5, north_y, -math.pi / 2),
                            (-6.5, 5.4, math.pi),
                            (-7.3, 5.4, -math.pi / 2),
                            (-7.3, y, math.pi),
                            (x, y, yaw),
                        ]
                        if previous[1] > 7.5
                        else [
                            (previous[0], 5.4, math.pi),
                            (-7.3, 5.4, -math.pi / 2),
                            (-7.3, y, math.pi),
                            (x, y, yaw),
                        ]
                    )
                else:
                    points = [
                        (previous[0], 5.4, math.pi),
                        (-7.3, 5.4, -math.pi / 2),
                        (-7.3, 1.6, math.pi),
                        (x, 1.6, math.pi / 2),
                        (x, y, yaw),
                    ]
                route(robot, points)
            joint = len(parent["worker_names"]) == 2
            stages.append(
                dict(
                    stage_name="pickup",
                    robot_name="A1",
                    operation="cooperative_pickup" if joint else "pickup",
                    completes_task=False,
                )
            )
            pickup = parent["pickup_robot_poses"]
            final = parent["final_robot_poses"]
            px = sum(r["x_m"] for r in pickup) / len(pickup)
            py = sum(r["y_m"] for r in pickup) / len(pickup)
            yaw = pickup[0]["yaw_rad"]
            fx = sum(r["x_m"] for r in final) / len(final)
            fy = sum(r["y_m"] for r in final) / len(final)
            heading = final[0]["yaw_rad"]
            positions["A1"] = (px, py, yaw)
            if "loaded_route" in parent:
                for waypoint in parent["loaded_route"]:
                    route(
                        "A1",
                        [tuple(waypoint["target_xy_yaw"])],
                        loaded=True,
                        reverse=waypoint["reverse"],
                        speed=waypoint["max_speed_m_s"],
                    )
            elif name.endswith(".base") or ".tray-" in name:
                route("A1", [(px, 9.8, yaw)], loaded=True, reverse=True)
                # Clear the stock at the original high turn point, then leave
                # room for the loaded rack beside the static north post at X=-3.
                transit_y = 9.5 if fx > -4.5 else 9.8
                transit = [(-6.5, transit_y, 0)] if transit_y < 9.8 else []
                route(
                    "A1",
                    [
                        (px, 9.8, 0),
                        *transit,
                        (fx, transit_y, 0),
                        (fx, transit_y, heading),
                        (fx, fy, heading),
                    ],
                    loaded=True,
                )
            elif name.endswith((".mast", ".rail", ".top-rail")):
                route("A1", [(-7.3, py, yaw)], loaded=True, reverse=True)
                route(
                    "A1",
                    [
                        (-7.3, py, math.pi / 2),
                        (-7.3, 5.4, math.pi / 2),
                        (-7.3, 5.4, 0),
                        (fx, 5.4, 0),
                        (fx, 5.4, heading),
                        (fx, fy, heading),
                    ],
                    loaded=True,
                )
            else:
                route("A1", [(px, 1.6, yaw)], loaded=True, reverse=True)
                route(
                    "A1",
                    [
                        (px, 1.6, 0),
                        (-8, 1.6, 0),
                        (-8, 1.6, math.pi / 2),
                        (-8, 5.4, math.pi / 2),
                        (-8, 5.4, 0),
                        (fx, 5.4, 0),
                        (fx, 5.4, heading),
                        (fx, fy, heading),
                    ],
                    loaded=True,
                )
            stages.append(
                dict(
                    stage_name="place",
                    robot_name="A1",
                    operation="cooperative_place" if joint else "place",
                    completes_task=True,
                )
            )
            for r in final:
                positions[r["robot_name"]] = (r["x_m"], r["y_m"], r["yaw_rad"])
        parents.append({**parent, "stages": stages})
    return {
        **plan,
        "parents": parents,
        "pickup_lateral_targets": {
            "rack-01.base": 0.25,
            "rack-02.base": 0.25,
            **{f"solar-{n:02d}.base": 0.35 for n in range(1, 5)},
        },
        "loaded_single_yaw_rate_rad_s": 0.08,
        "stow_after_release": True,
        "loaded_settle_band_alignment": True,
        "loaded_stopped_target_settling": True,
        "proximity_self_filter": True,
        "pickup_clearance_part_names": [
            "solar-01.mast",
            "solar-02.mast",
            "solar-03.mast",
            "solar-04.mast",
        ],
        "release_stow_part_names": sorted(p["part_name"] for p in parents if "part_name" in p),
    }, zones
