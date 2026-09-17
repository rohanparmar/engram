"""Wake bounded model contexts from canonical work; never synthesize task effects."""

from __future__ import annotations

import asyncio
import base64
import json
import math

from .codex import ToolCall


class FleetError(ValueError):
    """Stable scheduler failure; retained canonical work remains authoritative."""


def _worker_actionable(task, robot):
    if task["state"] not in {
        "TASK_STATE_RESERVED",
        "TASK_STATE_RUNNING",
        "TASK_STATE_OUTCOME_UNKNOWN",
    }:
        return False
    stages = task.get("stages", [])
    if not stages:
        for skill in task.get("skills", []):
            partner = skill.get("partnerRobotId", "")
            if partner and "batteryExchange" in skill.get("request", {}):
                if task["state"] == "TASK_STATE_OUTCOME_UNKNOWN":
                    return robot in {partner, task["assignedRobotId"]}
                if task["state"] == "TASK_STATE_RUNNING":
                    return False
                return robot == (
                    task["assignedRobotId"]
                    if skill.get("partnerConsentCurrent", False)
                    else partner
                )
        return task["assignedRobotId"] == robot and task["state"] != "TASK_STATE_RUNNING"
    verified = {s["definition"]["stageName"] for s in stages if s["status"] == "VERIFIED"}
    for stage in stages:
        if stage["status"] == "UNKNOWN" and robot in {
            stage["primaryRobotId"],
            stage.get("partnerRobotId", ""),
        }:
            return True
        if stage["status"] != "READY" or not set(
            stage["definition"].get("requiredPredecessors", [])
        ).issubset(verified):
            continue
        partner = stage.get("partnerRobotId", "")
        if partner and not stage.get("partnerConsentCurrent", False):
            if robot == partner:
                return True
        elif robot == stage["primaryRobotId"]:
            return True
    return False


async def _context(supervisor, sequence):
    tool = next(tool for tool in supervisor.tools() if tool.name == "get_mission_context")
    tasks, after, expected = [], "", "0"
    for page in range(128):
        result = await tool.handler(
            ToolCall(
                "fleet-reader",
                str(sequence),
                str(page),
                {
                    "afterTaskName": after,
                    "expectedMissionSequence": expected,
                    "maxTasks": 32,
                },
            )
        )
        if result.get("error") == "ERROR_CODE_STALE_REVISION":
            raise FleetError("CONTEXT_CHANGED")
        if "error" in result or "context" not in result:
            raise FleetError("CONTEXT_UNAVAILABLE")
        context = result["context"]
        if expected != "0" and context["missionSequence"] != expected:
            raise FleetError("CONTEXT_CHANGED")
        expected = context["missionSequence"]
        tasks.extend(context["tasks"])
        if len(tasks) > 128 or len({task["taskName"] for task in tasks}) != len(tasks):
            raise FleetError("INVALID_CONTEXT")
        if not context["hasMore"]:
            return expected, tasks
        if context["nextTaskName"] <= after:
            raise FleetError("INVALID_CONTEXT")
        after = context["nextTaskName"]
    raise FleetError("INVALID_CONTEXT")


async def run_fleet(
    *,
    goal,
    driver,
    supervisor,
    workers,
    max_seconds,
    record_receipt,
    activity,
    poll_seconds=0.5,
    max_turns=128,
):
    """Run scoped model proposals with at most four simultaneous provider calls.

    The driver owns LIVE authentication and budget enforcement. This scheduler
    also accepts the explicit local provider fixture; it never switches modes.
    Operational task verification only permits the independent final evaluation
    to begin. It is not itself full CAD/demo acceptance.
    """
    if (
        not isinstance(goal, str)
        or not 1 <= len(goal.encode()) <= 16000
        or not workers
        or len(workers) > 128
        or type(max_seconds) not in (int, float)
        or not math.isfinite(max_seconds)
        or max_seconds <= 0
        or type(poll_seconds) not in (int, float)
        or not 0 < poll_seconds <= 1
        or type(max_turns) is not int
        or not 1 <= max_turns <= 1024
    ):
        raise FleetError("INVALID_CONFIGURATION")
    slots = asyncio.Semaphore(4)
    running, woken = {}, {}
    active, turns, reads = 0, 0, 0

    async def reason(role, adapter):
        nonlocal active
        async with slots:
            active += 1
            try:
                activity(active)
                result = await driver.run(
                    goal=goal
                    + "\nRead current Engram context before proposing work. Use only current scoped tasks, skills and revisions. A receipt or model statement does not establish verified success.",
                    role=role,
                    tools=adapter.tools(),
                )
                record_receipt(
                    {"role": role, "receipt": result.receipt, "final_text": result.final_text}
                )
            except BaseException as error:
                if getattr(error, "receipt", None) is not None:
                    record_receipt({"role": role, "receipt": error.receipt})
                raise
            finally:
                active -= 1
                activity(active)

    def wake(key, role, adapter, tasks):
        nonlocal turns
        trigger = json.dumps(tasks, sort_keys=True, separators=(",", ":"))
        if key in running or woken.get(key) == trigger:
            return
        if turns >= max_turns:
            raise FleetError("MODEL_TURN_LIMIT")
        woken[key] = trigger
        turns += 1
        running[key] = asyncio.create_task(reason(role, adapter))

    try:
        async with asyncio.timeout(max_seconds):
            while True:
                for key, task in list(running.items()):
                    if task.done():
                        del running[key]
                        task.result()
                reads += 1
                try:
                    sequence, tasks = await _context(supervisor, reads)
                except FleetError as error:
                    if str(error) != "CONTEXT_CHANGED":
                        raise
                    await asyncio.sleep(poll_seconds)
                    continue
                if not tasks:
                    raise FleetError("EMPTY_MISSION")
                if all(task["state"] == "TASK_STATE_VERIFIED" for task in tasks):
                    if running:
                        await asyncio.gather(*running.values())
                        running.clear()
                        continue
                    return {
                        "operational_tasks_verified": True,
                        "verified_task_count": len(tasks),
                        "mission_sequence": sequence,
                        "model_turns": turns,
                        "final_goal_acceptance": "NOT_EVALUATED",
                    }
                supervisor_states = {
                    "TASK_STATE_READY",
                    "TASK_STATE_NEEDS_REPLAN",
                    "TASK_STATE_FAILED",
                    "TASK_STATE_BLOCKED",
                }
                actionable = [task for task in tasks if task["state"] in supervisor_states]
                if actionable:
                    wake("supervisor", "supervisor", supervisor, actionable)
                for robot, adapter in workers.items():
                    assigned = [
                        task
                        for task in tasks
                        if _worker_actionable(task, base64.b64encode(robot).decode())
                    ]
                    if assigned:
                        wake(robot, "worker_" + robot.hex(), adapter, assigned)
                if not running and all(
                    task["state"]
                    in supervisor_states
                    | {
                        "TASK_STATE_RESERVED",
                        "TASK_STATE_OUTCOME_UNKNOWN",
                        "TASK_STATE_VERIFIED",
                    }
                    for task in tasks
                ):
                    raise FleetError("MODEL_NO_PROGRESS")
                await asyncio.sleep(poll_seconds)
    except TimeoutError:
        raise FleetError("RUN_DEADLINE") from None
    finally:
        for task in running.values():
            task.cancel()
        await asyncio.gather(*running.values(), return_exceptions=True)
