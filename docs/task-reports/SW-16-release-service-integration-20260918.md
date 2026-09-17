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

## Scoped v9 release checkpoint

The fresh original-start v8 route completed 49 stages and placed both rack bases
at their original targets. Rack-02 placement reached PLACED at tick 322082,
observed at 322100; both bases retained measured support with grasps released.
The next solar-base departure failed on actual A1 arm contact with parked C3 at
tick 323540. This is two completed physical parents and a retained third-parent
failure, not canonical construction progress or full-route acceptance.

The exact v7 battery failure was separately reproduced at admission tick 5780.
Global construction stow changed the battery release trajectory and led to a
one-tick loss of stand contact. Immutable v9 scopes construction stow to all 28
exact CAD part identities and records that scope in checkpoint profile v3.
Old tuples retain their behavior. An independent actual installed-v9 test,
without overrides, completed at tick 43315 in 168.343 seconds; construction stow
and its support-loss negative also passed. Physical guards, stage limits and
original target poses remain unchanged. Both review axes found no blocker.

At clean source `6a635c70`, root formatting passed in 6.694 seconds and root
lint passed in 83.613 seconds. At `cdc6d475`, installed startup passed in
70.290 wrapper seconds and headed production-browser startup passed in 37.478
seconds: 81 real native poses, 98,684 Gaussian primitives, five active/two parked
robots, exact model geometry and zero console errors. The screenshot was
visually inspected. These fixtures perform no operative activation or provider
call and close their owned services. They do not leave a running demo session.

The initial v9 narrow command named two nonexistent test modules and failed;
the corrected material, scene, scope and gateway command passed in 67.249
wrapper seconds. The first formatting invocation rejected trailing blank lines
in original policy-test logs. Their exact bytes now live in gzip archives with
both compressed and raw hashes; no evidence was trimmed. Earlier fresh native
environment attempts were stopped before tests during a sampled dyld import
stall. The qualified interpreter uses the same lock digest and native package
versions with this checkout's source; its v8 focused run passed all 13 tests.
These failed/aborted attempts and successful results are retained in
`tests/swarm/full_material/evidence/release-v9-checkpoint/`.

Full root testing at preceding `0d97a87a` ended after 3096.448 seconds with the
same pre-existing Homewalk bounded-manifest ReceiptMismatch seen on unchanged
main. The `6390b26e` and `cdc6d475` full root runs and broader native runs remain
in progress at this checkpoint. No full root PASS is claimed; downstream checks
after an early root failure are not implied to have run.

Exact successful Cedar compilation reuse and optimized unchanged SHA-256 in
local debug builds removed measured bottlenecks without caching authority or
verdicts. One original construction stage has actual canonical VERIFIED and
SUCCEEDED evidence. Its next stage still times out while replaying history;
the complete 24-stage parent remains unverified. Bounded read retries preserve
the original operation arguments, effect identity and every failed transcript.
Both independent review axes found no blocker in the cache and hashing slices.

Full canonical LIVE acceptance remains 0/3, held-out acceptance 0/5, and useful
six-worker participation remains open. The existing cumulative LIVE budget and
exact G1c approval have not been expanded or transferred to this candidate.

The earlier native suite at `8ca7e3ea` subsequently finished: 165 tests,
eight failures, 3792.345 test seconds (3796.533 wrapper seconds). Every failure
was the actual child gateway process failing to import `engram_swarm`; the
remaining 157 tests passed. The suite extends only its parent `sys.path`, which
does not reach child interpreters. The shared NativeHost test harness now gives
its child the exact checkout's absolute source and generated-binding paths,
preserving other inherited environment values. A real gateway qualification
regression explicitly clears inherited PYTHONPATH. It reproduced the import
failure before the correction; the eight affected cases are being rerun.
This changes test setup only, with no product, credential, socket or guard
change. It does not convert the original failed suite into a pass.

All nine selected actual gateway cases, including the eight earlier failures,
subsequently passed in 177.564 test seconds (179.836 wrapper seconds) with
inherited PYTHONPATH removed, including pickup/place identity,
staged predecessor checks, mixed overlapping skills and additional CAD mates.
Independent Standards and Spec review of `01f3b8d1...a3e13c6d` found no blocker.
Exact RED and GREEN logs remain in the v9 checkpoint receipt directory.
The latest checkpoint's root fmt passed at `01f3b8d1` in 7.052 seconds. Root lint
passed in 156.953 seconds with only the subsequently committed JSON formatting
and report whitespace changes present. Final scoped Ruff lint and format checks
pass for both changed harness files; root testing remains running on
the previously frozen implementation and is not reported as a full PASS.

The `6390b26e` full root run also finished: exit 101 after 3211.175 seconds on
the same Homewalk bounded-manifest ReceiptMismatch (six cases pass, one fails,
one is ignored in that binary). Its exact full output is now retained. The v9
full root run at `cdc6d475` and newer broad native run remain in progress.

The actual canonical full-v9 service subsequently passed with the exact release
binary `45653ab2...674e5`: native completion at tick 40520, canonical VERIFIED /
SUCCEEDED with 125 original observation references, service task VERIFIED, and
identical execution/Outcome on original-key retry. All 70 public calls completed
without HTTP_UNAVAILABLE; 516 admitted Events are retained. Fixture time was
177.104 seconds and unittest time 178.739 seconds. Exact current v9 Python and
identical integrated production Rust/Cargo/contracts were checked before using
the separately built immutable artifact. The evidence-only cherry-pick ledger
conflict retained both append-only entries. Full details, selected public
artifacts and both prior debug attempts are in
`SW-21-full-v9-canonical-service-20260918.md`. This closes the bounded v9 service
path; it does not close construction, full-goal, v10 or LIVE acceptance.
