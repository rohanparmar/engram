"""Original admitted service survives an API crash; no new dispatch authority claim.

The simulator and owned PostgreSQL instance stay alive. All success assertions
use the existing authenticated tools and original operation key. This does not
qualify coordinator-generation rotation, database restart or whole-stack restore.
"""

import asyncio
import json
import os
from pathlib import Path
import time

from tests.swarm.full_material.test_canonical_service import CanonicalServiceScenario


class ServiceApiRestartTest(CanonicalServiceScenario):
    async def test_inflight_service_retains_execution_and_outcome_after_api_crash(self):
        async def restart(backend, before):
            self.assertEqual(before["summary"]["latestReport"]["phase"], "ADAPTER_PHASE_STARTED")
            self.assertNotEqual(
                before["summary"].get("latestOutcome", {}).get("verdict"),
                "EFFECT_VERDICT_VERIFIED",
            )
            native = backend.native
            candidate = native.candidate["candidate_sha256"]
            old_pid = backend.child.pid
            started = time.monotonic()
            backend.child.kill()
            await asyncio.wait_for(backend.child.wait(), timeout=5)
            self.assertEqual(backend.child.returncode, -9)
            await backend.__aexit__(None, None, None)
            self.assertFalse(native.host.done(), "API crash must not reset physics")
            await backend.__aenter__()
            self.assertNotEqual(backend.child.pid, old_pid)
            self.assertIs(backend.native, native)
            self.assertEqual(backend.ready["candidate_sha256"], candidate)
            receipt = {
                "schema": "engram.swarm-demo/inflight-api-restart.v1",
                "old_api_pid": old_pid,
                "new_api_pid": backend.child.pid,
                "old_api_exit_code": -9,
                "elapsed_seconds": time.monotonic() - started,
                "candidate_sha256": candidate,
                "before": before,
                "database_restarted": False,
                "native_restarted": False,
                "new_dispatch_authority": "NOT_QUALIFIED",
            }
            evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
            (evidence / "service-api-restart.json").write_text(
                json.dumps(receipt, indent=2) + "\n"
            )
            return receipt

        await self.run_service(restart)
