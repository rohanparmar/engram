Canonical single-arm execution continuation — 2026-09-17

This is the coordinator-assigned SW-09/SW-10/SW-15 continuation from
54dc057c on task/SW-09-canonical-resume. The exact source is source-v1/TASKS.jsonl,
INTERFACES sections 6–9 and SIMULATION_AND_SERVICE sections 2–3 and 6,
plus FR-AUT-003 and the frozen descriptor 36 manipulation contract.
It is an unfinished qualification, not a full-demo acceptance or LIVE approval.

The actual native bridge omitted the requested private Rust-client credential
handoff. A subprocess regression reproduced the missing file after healthy
native startup; the bridge now writes it only on explicit request, with exclusive
creation and mode 0600, before exposing readiness. Credentials stay out of public
evidence and stdout. No production credential or policy activation changes.

The next actual owned-PostgreSQL attempt reached request_skill and failed
AdmissionDenied: the v3 profile requested 60 s but the legacy decision evaluator
clipped expiry to 10 s, making command duration and expiry inconsistent. There is
now an explicitly selected manipulation evaluator with a 60 s ceiling, its own
receipt hash domain and policy_logic_version. The owner selects it only for the
validated execution-profile.v3. The old evaluator, 10 s cap, receipt domain,
v1/v2 descriptors and manifests are preserved. The manipulation validator
requires the new exact logic version; its draft validator manifest records it.
No duration argument automatically selects or upgrades authority.

Observed narrow checks: subprocess bridge 1 PASS, decision 4 PASS, public profile
admission 1 PASS (including v1/v2 rejection and overlong v3 refusal). Rust formatting,
changed Python Ruff checks and targeted Clippy pass after two test-style fixes.
Root just fmt/lint/test, global manifest/ledger updates and fixed-point Standards
and Spec reviews remain coordinator-owned and are not claimed here.

The actual production gateway, driver and collector reached native pickup,
ADAPTER_PHASE_COMPLETED and canonical signed observation admission. The run
reconciles an intentionally lost acknowledgement under its original execution
ID and reopens the delivery journal. Actual gateway grants reject wrong binding,
boot, assignment fence and policy epoch. Missing evidence produces UNKNOWN and
retains unresolved custody. The bounded positive run fails correctly: held mast
angular motion repeatedly exceeds the unchanged 0.02 rad/s qualification bound,
so no complete 1000-tick stable interval is observed. A fixed polling count was
replaced with bounded repeated verification; this still does not promote success.
The physics lane is investigating grasp-connector compliance.

Additional stale-session and wrong-execution checks are present in the extended
canonical scenario; they require the final rerun with a stable physical profile
before being reported passed. Full canonical pickup/place, terminal Held/Placed
custody, resource release and replay equality remain unqualified at this point.
One earlier initialization closed at the production 3 s timeout; the next identical
setup initialized. That failure is retained; no timeout was relaxed.

All runs use an explicitly commissioned synthetic single-mast workcell and an
owned disposable PostgreSQL container. They do not qualify the full stock layout,
all parts, cooperative cargo, physical hardware, browser, model supervision or
LIVE provider behavior. No provider call was made and the LIVE budget is intact.

Development evidence is retained in evidence/canonical-manipulation-resume-20260917.tar.gz
and its adjacent SHA-256 manifest. Source checkpoint: 72afe192. Earlier working-tree
attempts are explicitly labeled; the archive does not claim they ran the final
source verbatim. Private socket credentials and hidden native checkpoints are excluded.

Continuation: mixed profile and startup deadline

The additive execution-profile.v4 composes qualified navigation, parking, lift,
and single-arm pickup/place in one frozen World. Registration requires existing
v1/v2/v3 schema registrations plus mixed_execution_schema_registrations(); its
Cedar schema is SIMULATION_CEDAR_MIXED_SCHEMA with context mapping
engram-simulation-cedar-context-v4. Only configured/policy events use v4. Physical
commands, effect history, observations and decision domains retain their
operation-specific existing versions. Legacy navigation/lift leases remain
bounded at 10 s; manipulation remains bounded at 60 s. Old v1/v2/v3 admission
rules are preserved; mixed operations never follow from duration alone.

Cold commissioned CAD construction exposed the existing 3 s server and 5 s
client startup deadlines. Initialize alone now has a 30 s operation/reply bound
on native server, Python client and Rust client. Other server operations stay at
3 s and ordinary client I/O stays at 5 s, including connection/Hello. Frame/idle
bounds and all execution/grant/lease deadlines are unchanged. A real socket,
authenticated-frame regression observes a delayed 5.2 s Initialize reply while
concurrent Observe expires at 5 s and cannot reuse its poisoned connection.
This controlled transport test does not qualify native physical behavior.

Observed native mixed-profile tests: 2 PASS in 13.392 s. They reject v3 mixed
configuration, overlong v4 lift, missing lift qualification and an 11 s lift
grant, then demonstrate actual overlapping A1 pickup/C1 lift under one clock
and original execution identities. Ambient observations correctly remain
execution-unbound. This native result alone is not canonical Outcome acceptance.

The canonical v3/v4 attempt now selects explicit mechanisms-v2, SHA-256
6f758edd54b6ee45dbdb45033a34c3bea4acdb0d3866a7133ce1ec408358137f.
The separate physics commits preserve the original v1 bytes and routing. Actual
signed held-part evidence now settles angular motion, but exposes another
independent failure: tool contact 0.049951688 N is below the frozen 0.05 N
predicate despite a 30.185 N connector load. The verifier retains UNKNOWN;
the physics lane is resolving this contact margin. Full canonical pickup/place
and complete construction remain unqualified here. The earlier assertion that
no timeout was relaxed applies to the retained pre-continuation attempts only.

Qualified commissioned path — final positive continuation

The actual owned PostgreSQL runner now exits 0: two scenarios PASS, zero failed,
zero ignored, 162.83 s test time / 168.320 s full Cargo command time. Both v3 and
mixed v4 execute original pickup and place commands through the production
native gateway, driver reconciliation and signed sensor collector. Both append
canonical Held then Placed custody, release resources, reproduce the exact
mission projection through replay, and store exactly two SUCCEEDED canonical
ActionOutcomes. Missing evidence and deliberately stale sessions return UNKNOWN;
prior-execution observations refuse; incorrect binding/boot/fence/policy grants
refuse. Intentionally lost Execute acknowledgements reconcile without creating a
new execution, including after reopening the driver journal.

This acceptance uses mechanisms-v3 SHA-256
3481a3b6b409ebe1f739d32895b922ad628765098737a1ef4872c834609c2b1f,
with the unchanged verification thresholds. The finite 0.2 mm tool contact
preload is separately versioned by the physics lane; v1 and v2 remain preserved.
Exact runtime source is now 6a3b09b2 (aceb6dda plus the committed v3 fixture pin).
The public archive evidence/canonical-manipulation-qualified-20260917.tar.gz
retains exact command/exit/hash receipts, canonical admitted Events,
VerificationResults, execution profiles, original public observation preimages,
and relevant source preimages. SHA-256:
235afb628bb7fd169e0a7cfc7e6e77eb5501e86e35d2415aeb28c1ec74f3b8da.
All 7356 member digests were verified against the adjacent manifest; private
client credentials and hidden integration checkpoints are excluded. The archive
also retains the preceding v2 contact-failure attempt, labeled as earlier source.

Mixed v4 public admission: 2 PASS. Authenticated Rust deadline separation:
1 PASS in 5.20 s. Changed Python Ruff and targeted Clippy: PASS; Clippy's first
large-future test warning was corrected using Box::pin, then the same targeted
command passed. Coordinator-owned root gates and independent two-axis review
are still not claimed by this lane.

The result is canonical single-mast commissioning acceptance, not full stock
layout, cooperative handling, inspection of all frozen final requirements,
service, restart, browser, physical hardware or LIVE campaign acceptance.
Those earlier limitations remain in force; no task-wide DONE status is asserted.

## Construction-stage owner candidate (2026-09-17)

The additive `execution-profile.v5` now freezes a DAG beneath each existing
parent task. Explicit `intent.v2` stage requests and `command.v5` bind the stage
name through Cedar context, decision input, execution history and verification.
The separate stage reducer gates predecessor completion and original execution
identity. Verified pickup leaves its parent RUNNING and retains reservations;
only the frozen final supported-and-released predicate completes its parent.
Legacy v1–v4 retain their existing versions, hash domains and closure behavior.

Public admission red/green: the new staged-profile test first failed because
v5 was unsupported, then passed after explicit registration and exact predicate
validation. Current narrow results: three public manipulation admission tests
PASS; seven stage reducer tests PASS; native manipulation integration harness
compiles with three tests explicitly IGNORED outside the owned runner. Targeted
Clippy across hub, mission and that native integration target passes with
`-D warnings`. Rust formatting completed. Root fmt/lint/test and independent
review remain integration gates owned by the coordinator.

This checkpoint does not claim canonical v5 native acceptance: Python v5
routing is being integrated separately before the owned PostgreSQL/native
stage test can execute. Cooperative and loaded-transport requests already
have additive draft-37 types but still fail closed in this checkpoint. No LIVE
provider request, operative policy activation, protocol release or full CAD
acceptance was performed.

### Explicit participant fencing and multiple mates

The v5 command now includes the primary worker's actual robot resource fence,
revision, actor and manifest. Task assignment fences are per task and cannot
alone prevent a stale execution from crossing into a later parent assignment.
Replay reconstructs the same authority and dispatch checks the current robot
revision/resource ownership. Legacy command participants remain empty.

Additional mate names are explicit, sorted and unique (up to three beyond the
primary mate), only accepted for staged placement. The new observation.v4 and
its separate draft-38 registration carry actual additional mate readings; every
requested mate must independently meet the original support tolerances. Old
observation.v3 and legacy execution profiles reject these additions. The new
public admission test reproduced the legacy-admitted-extra-mate bug before the
fix, then all four manipulation admission tests passed.

A pure atomic partner reservation transition now retains both robot resources
through UNKNOWN/intermediate stages and releases both on final verification;
all five public reservation tests pass, including stale/no-mutation and UNKNOWN
retention. An authenticated canonical consent owner/replay seam is present, but
cooperative skill qualification is still disabled until the following slice.
Targeted Clippy with warnings denied passes. These are local contract/reducer
checks; actual staged/multi-mate/cooperative native canonical evidence remains
pending. No operative policy was activated.

## Staged parent acceptance, 2026-09-17

Source `fa4b46e5` passed the actual isolated PostgreSQL/native acceptance
`stages_keep_parent_running_until_verified_placement`: 1 passed, 0 failed,
76.83 seconds. This commissioned single-mast run produced two canonical
SUCCEEDED Outcomes from signed physical observations. Pickup kept the immutable
`install-mast` parent RUNNING and retained its asset reservation; placement alone
completed the parent and released reservations. Rebuilding the admitted history
matched the live snapshot. Missing evidence remained UNKNOWN, prior-execution
observations were refused, and original-ID transport reconciliation was retained.

The first staged request exposed a receipt-decoder bug: the admitted v5 history
was decoded with the legacy manipulation Cedar schema. The fix selects the
schema from the exact admitted history version, preserving old version behavior.
The gateway's v5 authenticated operator may advance a positive assignment fence;
the stale-capability negative now supplies zero instead of treating a valid
monotonic advance as an error. The earlier rejection logs are retained.

Receipts, public evidence preimages, signed sensor/report journals and canonical
Events are retained in
[evidence archive](evidence/canonical-staged-manipulation-20260917.tar.gz) with
[per-file hashes](evidence/canonical-staged-manipulation-20260917.json).
Archive SHA-256: `83fb3422c3ce8b627a6f7cb7cdb2a8a3b45f7945c5eaa5de58032128bd3ce8f9`.
Private credential handoff, gateway database and hidden native checkpoints are
excluded. This does not qualify cooperative carrying, multi-mate assembly,
battery service, the complete CAD plan or a LIVE provider run. Integrated root
fmt/lint/test and fixed-point review remain the coordinator's gates.

## Explicit full-contract v6 qualification — 2026-09-18

Actual owned PostgreSQL/native run at `44dee581`: **1 passed, 0 failed,
94.23 seconds**. It reused the commissioned original single-mast physical tuple
under explicit execution-profile.v6; this is not full 28-part construction,
cooperative manipulation, battery service, provider/LIVE or campaign acceptance.

The original pickup and place retained their execution identities through lost
acknowledgment and journal reopening. Missing/stale readings remained UNKNOWN;
prior-execution readings and invalid binding/boot/stale fence/policy were refused.
Pickup retained HELD custody and the running parent; placement alone closed the
parent with two canonical SUCCEEDED Outcomes total. A completed intermediate
stage did not hide the later request on the next driver-work page. Both stages
replayed identically, each using 36 actual signed observations.

Startup attempt 1 exposed an unrelated unfinished Inspect bootstrap match; the
isolated qualification explicitly refuses that unsupported entrypoint. Attempt 2
exposed the commissioned-world startup guard omitting v6; root fixed the explicit
allowlist. Attempt 3 exposed a fixture expecting higher operator-granted fences
to be rejected, despite the new version's explicit monotonic authority semantics.
The negative now uses the stale lower fence for v5/v6 and preserves legacy
v3/v4 exact-fence behavior. Attempt 4 passed; all preceding failures are retained.

[Public evidence archive](evidence/canonical-full-contract-manipulation-20260918.tar.gz)
and [exact hashes](evidence/canonical-full-contract-manipulation-20260918.json)
contain signed journals, public observation preimages, canonical events, command
and profile protobufs, and run receipts. Private credentials, SQLite databases,
and native checkpoint arrays are excluded. Owned database cleanup passed.

### V6 current-context and atomic-publication rerun

The follow-up actual run at `33aa5bc2` passed **1 test, 0 failures, 99.75 seconds**
after atomic index publication and bounded current-stage context landed. The
supervisor's actual owner read showed only pickup initially, then only place plus
the exact VERIFIED pickup predecessor. The same native custody/negative/replay
and page2 checks passed; pickup used 71 signed observations and place used 36.
Owned database cleanup passed. This run does not exercise the >255-observation
canonical index branch; its interruption/tamper guarantees have focused tests.

[Public context-rerun evidence](evidence/canonical-full-context-manipulation-20260918.tar.gz)
and [exact hashes](evidence/canonical-full-context-manipulation-20260918.json)
retain the new signed original evidence separately from the previous successful
run. Full original 28-part world/34-parent/96-requirement, peer/service, public
HTTP material, LIVE, and campaign acceptance remain separate obligations.
