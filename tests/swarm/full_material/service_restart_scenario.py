"""Shared actual service restart fixture; no new dispatch authority is granted."""

import asyncio
import json
import os
from pathlib import Path
import time

from engram_swarm.sim.gateway_wire import uuid7
from tools.swarm.launch import BackendRun
from tests.swarm.full_material.test_canonical_service import CanonicalServiceScenario


class ServiceRestartScenario(CanonicalServiceScenario):
    async def crash_api(self, backend, before, backends, *, restart_database=False):
        self.assertEqual(before["summary"]["latestReport"]["phase"], "ADAPTER_PHASE_STARTED")
        self.assertNotEqual(
            before["summary"].get("latestOutcome", {}).get("verdict"),
            "EFFECT_VERDICT_VERIFIED",
        )
        native = backend.native
        candidate = native.candidate["candidate_sha256"]
        generation = backend.ready["coordinator_generation"]
        self.assertEqual(generation, 1)
        old_pid = backend.child.pid
        started = time.monotonic()
        backend.child.kill()
        await asyncio.wait_for(backend.child.wait(), timeout=5)
        self.assertEqual(backend.child.returncode, -9)
        await backend.__aexit__(None, None, None)
        self.assertFalse(native.host.done(), "API crash must not reset physics")
        database_receipt = None
        if restart_database:
            from tests.swarm.full_material.database_restart import restart_owned_database

            database_receipt = await restart_owned_database()
        transition = {"transition_id": str(uuid7()), "expected_generation": generation}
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
        self.assertNotEqual(replacement.child.pid, old_pid)
        self.assertIs(replacement.native, native)
        self.assertEqual(replacement.ready["candidate_sha256"], candidate)
        self.assertEqual(replacement.ready["coordinator_generation"], 2)
        receipt = {
            "schema": "engram.swarm-demo/inflight-api-restart.v1",
            "old_api_pid": old_pid,
            "new_api_pid": replacement.child.pid,
            "old_api_exit_code": -9,
            "elapsed_seconds": time.monotonic() - started,
            "candidate_sha256": candidate,
            "transition": transition,
            "coordinator_generation": replacement.ready["coordinator_generation"],
            "before": before,
            "database_restarted": restart_database,
            "database_restart": database_receipt,
            "native_restarted": False,
            "new_dispatch_authority": "NOT_QUALIFIED",
        }
        evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
        (evidence / "service-api-restart.json").write_text(json.dumps(receipt, indent=2) + "\n")
        return receipt, replacement
