# SW-32 interactive concept extension — 2026-09-18

## Bounded objective

The user chose an interactive sandbox with scenario controls, and confirmed the
World Labs environment is not downloaded yet: prepare its import. The
[concept contract](../campaigns/swarm-demo/concept-demo.md) records the behavior.
This continues the isolated concept delivered in PR290/main ac42e38f, not the
original SW-32 authoritative cockpit or physical/LIVE acceptance campaign.

## Implementation and boundaries

A deterministic local scenario model owns selection, dependency order, worker
reservations, holds, detours, stepping and completion. Native browser controls
connect its snapshots to robot/part poses, selected CAD targets, assignments,
component counts and illustrative coordination messages. Default is paused.
The original guided sequence remains available. Scenario reset and mode switches
retain the imported environment and its alignment in the same renderer instance.

No backend, policy, machine contract, generated binding, canonical data, dependency
or World Labs asset changes. No model or robot dispatch occurs. The original CAD
and pinned Spark/Three.js dependencies are reused. Procedural code is original;
no reference project code/assets or weights are redistributed. Local world import
is prepared; successful alignment of the user's future asset is NOT_RUN.

Inspection and service motion are illustrative support activity. Completion counts
selected construction parts, not qualified inspection or physical outcomes.
Removing this extension returns the separate concept to guided playback; the
existing authoritative viewer is unchanged.

## Development validation

- Model work followed red/green behavior checks. Nine new tests cover dependency
  and exclusive reservations, worker holds, lane incidents, detour continuity
  metadata, scope/swap/reset, invalid time inputs and defensive snapshots.
- All 22 viewer tests pass after integration. Production TypeScript/Vite build
  passes; existing large Spark bundle warning remains.
- Headed Chrome on Apple M5 Max Metal verified actual rendered poses: blocked
  cargo holds while east work progresses; detour starts at the same part/robot
  position; offline assembler/inspector poses freeze; CAD toggle preserves the
  sandbox pose; selected scope hides other parts; all 28 final solids reach
  their CAD targets.
- UI interaction, import-reset regression, independent Standards/Spec review and
  frozen root gates are pending. No final pass is inferred from the focused checks.

## Frozen delivery results

Implementation: `3af93b5d551cc907336ac6110e7dd4976ed0131f`, based on main
`ac42e38fb3e5a45173485c818ce8c39f966e8312`. Evidence/handoff additions are in the
separate delivery branch; no source tree under qualification was mutated.

| Check | Observed result |
| --- | --- |
| `pnpm --dir ui/swarm test` | PASS, 22/22 |
| `pnpm --dir ui/swarm run concept:build` | PASS, TypeScript/Vite |
| `just fmt` | PASS, 7.240156s |
| `just lint` | PASS, 100.440343s |
| `just test` | FAIL, exit1, 246.636712s |
| `python3 tests/swarm/scope_guard.py` | FAIL, protected Homewalk path mismatch |

The full test's 250-case Python group has249 passes and the existing generated
manifest digest failure at `test_c02_contract.ImportContractTest.test_contract_manifest_and_binary_http_projection`.
Actual digest960bcab20383d8c9ea277e22cf0fa86698303fbfef59f155747d9432fee1ee99 differs
from expectedc1d488b7cc0e16d4a3cafcb9764baa3155d2f9b7d6f30a9656e6c79b392b21b1
for `gen/manifest.sha256`. The same nine-case narrow reproduction fails on clean
main ac42e38f. Scope guard fails on the same base at
`crates/engram-core/tests/homewalk_bounded_manifest.rs`. Neither protected input
changed here. Remaining fail-fast root commands are NOT_RUN; no full pass claimed.
Earlier clean56d243ff fmt/lint passed; its full test failed at the same baseline.
All attempts are retained rather than overwritten.

Headed browser interaction passes: paused default;16/16 solar,12/12 racks and28/28
full completion; swap + blocked west assignment independent of courier identity;
all six availability controls; detour release; live4x playback; guided seeking;
independent mode state; desktop and390px mobile without horizontal overflow.
Private cached RAD+GLB import, all alignment controls, scenario reset and mode
changes preserve the imported world with zero external requests and zero page
errors. The future user asset remains NOT_RUN. Reference assets/screenshots are
excluded from the delivery packet. A separate renderer harness emitted Spark's
Worker terminate at teardown; all its pose assertions passed. Public UI/import
checks emitted no errors, with the existing Three.Clock deprecation warning.

### Standards

Independent frozen review: zero hard or blocking findings. Two low-priority
heuristics remain: main infers task holds from English worker status strings, and
the panel duplicates small Config/Route/Worker type definitions. The source stays
within the concept boundary and every contribution commit carries DCO sign-off.

### Spec

Review found one low-severity discrepancy: paused/stepped scenes retained the
caption Your scenario is running. Final3af93b5d uses Work follows your scenario;
the reviewer rechecked the actual paused UI at00:08/2parts and closed the finding.
No remaining missing requirements, scope creep or incorrect behavior was found.
The Spec reviewer authored the isolated panel, and independently inspected the
model/main/world integration; that authorship limitation is disclosed.

Standards:0 hard findings,2 low-priority heuristics. Spec:0 remaining findings.

The [retained evidence packet](../campaigns/swarm-demo/evidence/sandbox-20260918.tar.gz)
contains scripts/results, original-grid screenshots, both frozen gate rounds,
baseline reproduction and per-file hashes. SHA-256: `20dd11a4a64606a8dc9441fdaf0060c9e77c7c1e42de1330e562d9d2f93fba37`.
This is the user's authorized concept delivery with baseline failures disclosed;
it does not complete physical/LIVE or full Engram acceptance.
