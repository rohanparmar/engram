# Construction release and service integration checkpoint

This bounded checkpoint follows merged PR #264 (`13211bff62fb9dab2adea2f2fc298e6f19db6cc1`). It integrates source-v1 SW-16 release controls, SW-06 native stepping and the mechanical portion of SW-23. Full campaign dependencies and acceptance remain open under the user's explicit complete-demo assignment.

## Behavior and evidence

- Released arms reach their declared empty stow through existing finite controls before reporting PLACED. Support loss, cancellation and the original deadline remain effective. Actual first-parent placement and a following navigation leg passed; paired placement passed under the existing 30,000-tick bound.
- Native dynamics reuse now compares every existing mutable input covered by the cache contract after controller hooks. Four native differential tests compare the full pipeline, contact observations, energy and wear. Short actual probes measured 1.33–1.44x throughput; this is not a whole-route benchmark.
- The isolated module workcell physically stages a worn module and installs its finite spare. Existing measured joint overspeed and base tilt guards also apply during service detents. Failure preserves UNKNOWN and held custody; mechanical completion does not confer READY or canonical capability.
- Immutable full-v7 material lowers the north-post corridor while retaining the original 28 parts, 34 construction/inspection parents, 96 requirements, starts and force/speed limits. The installed plan contains 89 tasks and 739 bindings. A retained-world diagnostic clears the post but reaches another obstruction at parked C3. C3 navigation was refused by its existing lifecycle guard. No full-v7 route acceptance is claimed.

Source reports and retained evidence are in `SW-06-native-forward-cache-20260918.md`, `SW-23-module-repair-component-20260918.md`, and `tests/swarm/full_material/evidence/`. Exact v6/v7 scene/profile JSON paths remain excluded from rewriting by Prettier because their bytes are hash-linked. Ordinary JSON and YAML remain formatted.

## Integration and review

The `world.py` cherry-pick conflict was resolved by preserving module `service_goals` while removing obsolete `changed`-based cache invalidation. Controller hooks run before cache comparison. The append-only engineering ledger conflict retained both entries.

Independent Standards and Spec reviews found no blockers for stow, native cache, finite v7 route changes and the corrected module motion guard. The guard's original Standards finding is retained with actual RED/GREEN evidence. A separate Standards review inspected conflict resolution through `67a19161`; the author of the guard correction did not review their own correction. Reviews distinguish component evidence from full-scene/canonical acceptance.

Root `just fmt` at clean `67a19161` passed in 5.573 seconds without changes. Integrated narrow checks, launcher qualification and root lint/test are pending completion. The first gateway count regression correctly failed `739 != 560`; its assertion and installed scene fixtures now bind the exact v7 material. An initial broad narrow-check invocation also named a nonexistent `tests.swarm.mechanisms.test_skills` module; that invocation cannot count as a passing suite. Its correct compatibility modules are being run separately.

The preceding checkpoint and unchanged-main baseline both reproduce the existing `homewalk_bounded_manifest::actual_bounded_artifact_endpoint_and_receipt_count_keep_legacy_ceiling` failure (`ReceiptMismatch`). No full-root PASS is claimed and no Homewalk boundary is weakened.

## Open acceptance

Canonical LIVE runs remain 0/3 and held-out runs 0/5. Six-worker useful participation, full continuous construction, canonical maintenance requalification and full-route acceptance remain open. No new LIVE call, policy activation, commissioning or cumulative-budget change is included. The original exact G1c approval is not transferred to this material. Reverting the isolated implementation commits is the rollback path; preserve journals, ledgers and prior evidence.

## Frozen integration results and follow-up

At clean `6390b26e`, root formatting PASS 6.759 s and lint PASS 88.071 s.
All 40 focused native checks PASS 143.597 s (145.465 s wrapper). Twelve
mechanism compatibility checks passed in 36.368 s. Actual v7 installed launcher
startup passed all three tests in 46.196 s. Headed production-browser startup
passed in 35.897 s: authenticated stream, 81 native poses, exact native geometry,
98,684 Gaussian primitives, five active/two parked robots and no console errors.
This is startup evidence, with no dispatch, policy activation or model call.
Exact logs/receipts and the visual packet are in
`tests/swarm/full_material/evidence/release-service-checkpoint/`.

The first integrated narrow command had both a nonexistent-module invocation
error and an obsolete expected heading. A second command had loaded that old
assertion before its correction, and also failed. The immutable first clearance
stage faces north; corrected assertions preserve the 0.06-radian tolerance and
passed separately, followed by the clean forty-test pass. All failures remain
in the evidence packet.

The reviewed terminal collector actually verified service on full-v5. Its v7
rerun failed in 175.443 s: native UNKNOWN at tick 41270 with SERVICE_STAND_LOST.
The backend then rejected the human-readable error string as an invalid machine
reason. The fault-token correction retains that old report unchanged, preserves
UNKNOWN/isolation and leaves the Rust validator strict; it does not fix physical
stand loss. Independent Spec and Standards reviews found no blocker in this
small correction. Causal native probes and exact-admission reproduction remain
separate evidence; v5 service success is not transferred to v7 or v8.

A subsequent route-only v8 candidate encodes a western approach for rack-02.base
and a lower 0.05 m/s final-leg cap, preserving its original CAD target, starts,
C3 lifecycle and 30,000-tick stage bounds. It retains 739 bindings and 89 tasks.
The retained-world diagnostic placed both base parts, but a fresh original-start
prefix is still running. Independent Standards and Spec source review passed.
Installed fixtures and exact immutable formatter exclusions now select v8.
Module-repair regressions also join the regular native component suite so future
root runs cover their measured-motion guard. Full root and native suites on this
final integration remain pending; canonical/held-out LIVE counts remain 0/3 and
0/5.
