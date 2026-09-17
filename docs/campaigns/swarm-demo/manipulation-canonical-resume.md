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
