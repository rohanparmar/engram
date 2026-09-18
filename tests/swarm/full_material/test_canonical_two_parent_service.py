"""Original parents, fenced fresh session, and concurrent finite battery service."""

from tests.swarm.full_material.test_canonical_first_parent import CanonicalConstructionScenario


class CanonicalTwoParentServiceTest(CanonicalConstructionScenario):
    async def test_original_two_parents_and_service_keep_canonical_identities(self):
        await self.run_original_parents(two_parent_service=True)
