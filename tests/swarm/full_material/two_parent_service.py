"""Bounded public-tool service and fenced session transition for two parents."""

import asyncio
import base64
import json
import time

from engram_swarm.sim.gateway_wire import uuid7
from tools.swarm.launch import BackendRun


class ConcurrentService:
    def __init__(self, case, invoke, context, evidence):
        self.case, self.invoke, self.context, self.evidence = case, invoke, context, evidence
        self.backend = None
        self.admitted = None
        self.result = None
        self.done = False
        self.unavailable = 0
        self.reports = {}

    def record(self, summary):
        report = summary.get("latestReport")
        if report:
            key = summary["decision"]["executionId"]
            self.reports.setdefault(key, {})[report["reportCursor"]] = report

    async def replace_backend(self, backend, backends, old_admitted, old_outcome):
        case = self.case
        case.assertEqual(backend.ready["coordinator_generation"], 1)
        native, old_pid = backend.native, backend.child.pid
        candidate = native.candidate["candidate_sha256"]
        backend.child.kill()
        await asyncio.wait_for(backend.child.wait(), timeout=5)
        case.assertEqual(backend.child.returncode, -9)
        await backend.__aexit__(None, None, None)
        case.assertFalse(native.host.done(), "session replacement must retain the original World")
        transition = {"transition_id": str(uuid7()), "expected_generation": 1}
        replacement = await backends.enter_async_context(
            BackendRun(
                native,
                database_url=backend.database_url,
                setup_url=backend.setup_url,
                approved_policy_sha256=backend.approved_policy_sha256,
                live=False,
                restart=transition,
            )
        )
        case.assertNotEqual(replacement.child.pid, old_pid)
        case.assertIs(replacement.native, native)
        case.assertEqual(replacement.ready["candidate_sha256"], candidate)
        case.assertEqual(replacement.ready["coordinator_generation"], 2)
        recovered = await self.invoke(
            replacement.mission_tools("worker", robot_name="A1"),
            "retry_operation",
            {"idempotencyKey": old_admitted["operationKey"]},
        )
        case.assertEqual(
            recovered["result"]["originalReceipt"]["executionId"],
            old_admitted["receipt"]["executionId"],
        )
        case.assertEqual(
            recovered["result"]["summary"]["latestOutcome"]["outcomeId"], old_outcome["outcomeId"]
        )
        self.transition = {
            "transition": transition,
            "old_pid": old_pid,
            "new_pid": replacement.child.pid,
            "old_exit_code": -9,
            "generation": 2,
            "candidate_sha256": candidate,
            "original_execution_id": old_admitted["receipt"]["executionId"],
            "original_outcome_id": old_outcome["outcomeId"],
            "native_restarted": False,
        }
        (self.evidence / "two-parent-session-transition.json").write_text(
            json.dumps(self.transition, indent=2) + "\n"
        )
        return replacement

    async def admit(self, backend):
        self.backend = backend
        supervisor = backend.mission_tools("supervisor")
        self.primary = backend.mission_tools("worker", robot_name="S1")
        recipient = backend.mission_tools("worker", robot_name="C1")
        task = await self.context(supervisor, "supervisor", "service-battery")
        skill = task["skills"][0]
        self.case.assertFalse(skill["partnerConsentCurrent"])
        await self.invoke(
            supervisor,
            "request_assignment",
            {
                "taskName": task["taskName"],
                "taskRevision": task["taskRevision"],
                "robotRevision": skill["robotRevision"],
                "robotId": skill["robotId"],
            },
        )
        task = await self.context(recipient, "worker", "service-battery")
        skill = task["skills"][0]
        await self.invoke(
            recipient,
            "consent_cooperative",
            {
                "taskName": task["taskName"],
                "stageName": "",
                "taskRevision": task["taskRevision"],
                "robotRevision": skill["partnerRobotRevision"],
                "primaryRobotId": skill["robotId"],
            },
        )
        task = await self.context(self.primary, "worker", "service-battery")
        skill = task["skills"][0]
        self.case.assertTrue(skill["partnerConsentCurrent"])
        exchange = skill["request"]["batteryExchange"]
        self.case.assertEqual(exchange["replacementPackName"], "pack-spare-1")
        self.case.assertEqual(exchange["depletedCradleName"], "depleted-1")
        self.admitted = await self.invoke(
            self.primary,
            "request_skill",
            {
                "taskName": task["taskName"],
                "stageName": "",
                "taskRevision": task["taskRevision"],
                "robotRevision": skill["robotRevision"],
                "request": skill["request"],
            },
        )
        receipt = self.admitted["receipt"]
        self.case.assertFalse(receipt.get("error"), receipt)
        self.case.assertEqual(len(base64.b64decode(receipt["executionId"])), 16)
        self.deadline = time.monotonic() + 660
        print("concurrent service admitted", receipt["executionId"], flush=True)
        # Retain its original STARTED report before asking for the next parent.
        while not any(
            r["phase"] == "ADAPTER_PHASE_STARTED"
            for r in self.reports.get(self.admitted["receipt"]["executionId"], {}).values()
        ):
            await self.poll()
            self.case.assertFalse(self.done, "service completed before construction dispatch")
            await asyncio.sleep(1)

    async def poll(self):
        if self.admitted is None or self.done:
            return
        self.case.assertLess(
            time.monotonic(), self.deadline, "original 660-second service fixture deadline"
        )
        self.case.assertIsNone(self.backend.child.returncode, "canonical backend exited")
        execution = self.admitted["receipt"]["executionId"]
        result = await self.invoke(
            self.primary,
            "get_execution",
            {
                "selector": {"executionId": execution},
                "afterMissionSequence": "0",
                "maxItems": 1,
            },
            allow_read_timeout=True,
        )
        if result.get("error") == "HTTP_UNAVAILABLE":
            self.unavailable += 1
            self.case.assertLessEqual(self.unavailable, 8, "original service reads unavailable")
            return
        self.result = result["result"]
        summary = self.result["summary"]
        self.record(summary)
        outcome = summary.get("latestOutcome")
        phase = summary.get("latestReport", {}).get("phase")
        self.case.assertNotIn(
            phase, {"ADAPTER_PHASE_FAILED", "ADAPTER_PHASE_UNKNOWN", "ADAPTER_PHASE_STOPPED"}
        )
        if not outcome or outcome["verdict"] != "EFFECT_VERDICT_VERIFIED":
            return
        self.case.assertEqual(outcome["status"], "ACTION_OUTCOME_STATUS_SUCCEEDED")
        self.case.assertGreater(len(outcome["observationIds"]), 1)
        self.case.assertEqual(summary["decision"]["executionId"], execution)
        recovered = await self.invoke(
            self.primary, "retry_operation", {"idempotencyKey": self.admitted["operationKey"]}
        )
        self.case.assertEqual(recovered["result"]["originalReceipt"]["executionId"], execution)
        self.case.assertEqual(
            recovered["result"]["summary"]["latestOutcome"]["outcomeId"], outcome["outcomeId"]
        )
        task = await self.context(
            self.backend.mission_tools("supervisor"), "supervisor", "service-battery"
        )
        self.case.assertEqual(task["state"], "TASK_STATE_VERIFIED")
        self.done = True
        (self.evidence / "concurrent-service-result.json").write_text(
            json.dumps(
                {
                    "execution": self.result,
                    "final_task": task,
                    "operation_key": self.admitted["operationKey"],
                    "source": "original finite installed inventory",
                    "full_goal_acceptance": "NOT_RUN",
                },
                indent=2,
            )
            + "\n"
        )
        print("concurrent service VERIFIED", execution, flush=True)

    async def finish(self, completed):
        while not self.done:
            await self.poll()
            if not self.done:
                await asyncio.sleep(2)
        self.case.assertEqual(len(completed), 49)
        ids = [item["execution"]["summary"]["decision"]["executionId"] for item in completed]
        outcomes = [
            item["execution"]["summary"]["latestOutcome"]["outcomeId"] for item in completed
        ]
        self.case.assertEqual(len(set(ids)), 49)
        self.case.assertEqual(len(set(outcomes)), 49)

        def interval(execution):
            reports = list(self.reports.get(execution, {}).values())
            starts = [
                int(r["sampleTime"]["tick"])
                for r in reports
                if r["phase"] == "ADAPTER_PHASE_STARTED"
            ]
            ends = [
                int(r["sampleTime"]["tick"])
                for r in reports
                if r["phase"] == "ADAPTER_PHASE_COMPLETED"
            ]
            if not starts or not ends:
                return None
            times = {(r["sampleTime"]["runId"], r["sampleTime"]["epoch"]) for r in reports}
            self.case.assertEqual(len(times), 1)
            return min(starts), max(ends), next(iter(times))

        service_interval = interval(self.admitted["receipt"]["executionId"])
        self.case.assertIsNotNone(service_interval)
        service_start, service_end, service_time = service_interval
        overlaps = []
        for execution in ids[24:]:
            observed = interval(execution)
            if observed is None:
                continue
            start, end, construction_time = observed
            self.case.assertEqual(construction_time, service_time)
            if max(start, service_start) < min(end, service_end):
                overlaps.append(
                    {
                        "execution_id": execution,
                        "from_tick": max(start, service_start),
                        "to_tick": min(end, service_end),
                    }
                )
        self.case.assertTrue(overlaps, "useful jobs must overlap in actual report simulation time")
        (self.evidence / "canonical-two-parent-service-result.json").write_text(
            json.dumps(
                {
                    "schema": "engram.swarm-demo/canonical-two-parent-service.v1",
                    "generation": 2,
                    "parents": ["rack-01.base", "rack-02.base"],
                    "canonical_stages": 49,
                    "service": self.result,
                    "transition": self.transition,
                    "overlap": overlaps,
                    "reports": self.reports,
                    "model_calls": 0,
                    "live": False,
                    "full_goal_acceptance": "NOT_RUN",
                },
                indent=2,
            )
            + "\n"
        )
