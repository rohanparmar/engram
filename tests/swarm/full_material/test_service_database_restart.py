"""Same admitted service across API crash and owned PostgreSQL restart."""

from tests.swarm.full_material.service_restart_scenario import ServiceRestartScenario


class ServiceDatabaseRestartTest(ServiceRestartScenario):
    async def test_inflight_service_retains_outcome_after_database_and_api_restart(self):
        async def restart(backend, before, backends):
            return await self.crash_api(backend, before, backends, restart_database=True)

        await self.run_service(restart)
