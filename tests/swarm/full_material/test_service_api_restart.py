"""Original admitted service survives an API crash, with physics and DB retained."""

from tests.swarm.full_material.service_restart_scenario import ServiceRestartScenario


class ServiceApiRestartTest(ServiceRestartScenario):
    async def test_inflight_service_retains_execution_and_outcome_after_api_crash(self):
        await self.run_service(self.crash_api)
