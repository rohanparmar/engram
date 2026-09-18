# SW-15 explicit canonical carrier support

Review base `0e379b20` includes draft descriptor 0046 and the independently owned
v7 bootstrap/resource fixes. This slice implements the bounded source-v1
SW-10/SW-15/SW-18 carrier seam under SIMULATION_AND_SERVICE sections 2, 3 and 6
and INTERFACES sections 7 and 8. It remains local and SIMULATED.

Execution profile v7 and immutable history v7 explicitly opt into A1 Place onto
C2's finite forks, C2 LoadedTransport and A1 Pickup retrieval. A1 remains the
parent owner. The exact C2 manifest, consent, fork sensor, mechanism profile and
resources are checked through the existing current-authority path. Passive
Place/Pickup requires C2 sensors without inventing an arm capability; carry
requires its existing same-Procedure capability. Carrier stages cannot complete
the construction parent. Versions 1 through 6 reject carrier fields.

Canonical custody now distinguishes CarrierSupported from Held and Placed. Only
a VERIFIED exact handoff can establish C2 support; carry and retrieval require
that same frozen support qualification. A requested or UNKNOWN handoff excludes
both participants until the original execution verifies. Retrieval requires the
original A1 grasp to hold the part and the forks to be unloaded. An independent
A1 manipulation stream proves release while C2 observation v8 proves two actual
fork contacts, load, pose and separately dimensioned motion. Carry also requires
C2 odometry at the frozen destination. All streams must overlap continuously for
the frozen dwell; a missing, invalid, stale, conflicting or unsupported sample
fails the predicate. Existing signed source admission, original execution
correlation, policy evaluation and replay still decide authority.

The inspector adds a separately registered Carrier stream and signed journal
domain using the original native bytes and tick-based sequence. Only the explicit
v7 collector constructor opens it. Runtime selects the actual A1/C2 streams and
uses the existing bounded terminal capture; quotas, validity, cumulative
deadlines, leases, force and motion limits are unchanged.

## Observed component checks

Six carrier qualifier/support/custody/interval/profile tests pass, including wrong
source, lost support, gaps, exact support identity, UNKNOWN exclusion and legacy
refusals. The actual signed private-journal roundtrip and cold reopen pass. The
final Hub library run passes 156 tests with 21 pre-existing owned-DB ignores;
inspector library passes 20 tests. Strict all-test Clippy passes in 16.86 seconds.
Root formatting passes. Root lint reached its DCO check then refused the newer
nonancestor default base; an explicit recorded-base rerun is pending. Root
`just test` remains pending on the combined integration, not inferred from these
component checks. All earlier compile, fixture, formatting setup and test
failures are retained in `tests/swarm/carrier/evidence/canonical-v7/receipt.json`.

The initial qualifier RED included an invalid fixture UUID later corrected; it
is not presented as a complete physical positive. Separate support, custody and
interval RED/GREEN evidence and the final valid profile checks are retained.
The journal test has real signatures but synthetic readings. No actual native
carrier handoff, owned-DB canonical carrier Outcome, complete parent, full goal,
LIVE/provider run or whole-World restore is claimed. Native installed-energy
qualification and both fixed-point reviews remain pending. Rollback before any
activation is this isolated source slice.
