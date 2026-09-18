# Installed floor support observations

The clean integrated full-v11 run at `c02e006e` verified 23 of the original
24 `rack-01.base` stages, then admitted final placement and exited with
`InvalidStoredState`. Its 1,084 admitted Events, original retries, stack samples
and NOT_VERIFIED parent are retained by `7f9d70f5`; no final requirement credit
is claimed. The last native observation preceded placement admission and no
floor-version observation was emitted.

The exact public `World.manipulation_observation` call for the already installed
`rack-01.base.floor-goal` reproduced `NAMED_DESTINATION_REQUIRED`. Command
admission supported an installed `SupportTarget`, while observation recognized
only assembly mates. This was an observation-path omission, independent of the
earlier read timeout failures.

The observer now resolves an exact installed support target for the same part,
reads contact force on its declared static support geometry, and reports the
measured part pose residual and velocity. Support remains measured against the
original half-weight threshold. The two connector fields stay false: a floor
target has no assembly latch. Existing assembly-mate precedence and observation
behavior remain. Unknown, arbitrary and other-part target names refuse.

SW-10 requires public tool/connector and load evidence and forbids adapter text
from awarding success. `SIMULATION_AND_SERVICE.md` sections 3 and 6 preserve
actual support, stable release and UNKNOWN semantics. No controller, pose,
contact, constraint, force, speed, lease, deadline, verifier or policy changed.
`manipulation_observations.py` was already part of the complete native
implementation identity; changed observer bytes create a different source cut.
Compatibility with a checkpoint made by the previous source is not claimed.

## Observed checks

- Public original full World: RED `NAMED_DESTINATION_REQUIRED`, 1.341 seconds;
  GREEN across all six targets, 2.894 seconds. Before contact, support is zero;
  after native gravity settling it is measured. Stock still far from its goal
  reports a large pose residual and never a verified effect.
- Authenticated native Initialize/Observe and exact original CAS hash/bytes,
  plus those public World checks: two PASS, 10.213 seconds. The unchanged
  legacy Python v1/v2 decoder correctly refuses this explicit v5 payload.
- Two actual CAD pickup/placement cases, including released arm stow, and
  three existing grasp/assembly observation cases: five PASS, 171.192 seconds.
  These are native physical component results, not canonical Outcomes.
- The final formatted source passed the direct support-loss negative and
  authenticated/public observation checks: three PASS, 55.963 seconds. Losing
  actual contact reports zero force and preserves the controller UNKNOWN.

An initial gateway test incorrectly called the legacy v1/v2 decoder expecting
v5 acceptance; that test failure is retained and corrected to assert refusal.
The product decoder was not changed. Scoped Ruff and diff checks pass. Exact
logs and source hashes are under
`tests/swarm/full_material/evidence/installed-floor-observations/receipt.json`.
Both fixed review axes, integration root gates and a fresh complete canonical
first-parent run remain required; the previous failed run is never upgraded.
