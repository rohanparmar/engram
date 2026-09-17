"""Filtered charging contacts match the complete physical contact set."""

import unittest
import numpy as np
from engram_swarm.sim.energy import _contacts
from engram_swarm.sim.profiles import PhysicsError
from tests.swarm.composition.test_world import make_world


class ChargingContactSamplingTests(unittest.TestCase):
    def test_registered_subset_preserves_all_finite_contact_checks(self):
        world = make_world()
        world.advance(500)
        data = world._data
        mask = np.zeros(world._model.ngeom, dtype=bool)
        for geom in world._energy._connectors.values():
            mask[geom] = True
        full = frozenset(
            tuple(sorted((int(c.geom1), int(c.geom2))))
            for c in data.contact
            if c.dist <= 0 and c.efc_address >= 0
        )
        expected = frozenset(p for p in full if mask[p[0]] and mask[p[1]])
        self.assertTrue(expected)
        self.assertGreater(len(full), 100)
        self.assertEqual(_contacts(data, mask), expected)
        unrelated = next(c for c in data.contact if not mask[c.geom1])
        prior = unrelated.dist
        try:
            unrelated.dist = float("nan")
            with self.assertRaisesRegex(PhysicsError, "NONFINITE_CONTACT"):
                _contacts(data, mask)
        finally:
            unrelated.dist = prior
