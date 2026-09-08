# Persistent-memory campaign

The maintainer assigned the Engram portion of the 5 September 2026
[implementation specification](sources/IMPLEMENTATION_SPEC.md) and
[acceptance matrix](sources/ACCEPTANCE_MATRIX.md). Homewalk is on a different
computer and is outside this checkout's implementation scope.

Baseline: `86278a18dcb6c4f1537eed77cb47c3c91670dc28`, verified against remote
`main` on 5 September 2026. The checkout was clean. Open pull requests were
dependency updates, with no overlapping product implementation.

The referenced `DEMO_TASKS.jsonl`, `INTERFACES.md`, and `SOURCE_AUDIT.md` were
not supplied or found locally. The breakdown below is derived from the two
supplied documents. It is not a copy of the missing task bundle and does not
change canonical milestone statuses. The user assigned this bounded campaign,
so the canonical graph's ordinary task-selection order does not select its
scope. Required contracts, checks and human approval boundaries still apply.

## Recovered-source continuation, 5 September 2026

Current approval update: the maintainer has now supplied
[all requested campaign approvals](APPROVALS.md), including the bounded C-01
mapping/sequence. The pending-approval descriptions below are the earlier
reconciliation checkpoint; they no longer block Engram-owned C-02/C-03 work.
Actual qualification, compatibility and cross-repository acceptance evidence
must still be produced, not inferred from that approval.

The preceding missing-file statement describes the initial implementation run,
not the current inputs. The original bundle is now recovered under `sources/`.
All ten original files match their original manifest byte counts and SHA-256
digests; the two previously committed documents also retain their `5a6ad1c`
Git blob identities. Neither historical baseline nor the original source audit
has been rewritten. The supplied [continuation note](CODEX_CONTINUE_5a6ad1c.md)
and [recovery receipt](RECOVERY_VERIFICATION_5a6ad1c.json) are preserved separately.

Remote `main` and the clean local checkout were verified at
`5a6ad1c13aa30cc39367006c5d66719e2ffc5211` before the C-01 branch was created.
The earlier candidate work was subsequently pushed to `main` at the user's
request; the no-push statement below remains the historical implementation-run
receipt. No E-01/E-02/E-04/E-06/E-07 foundation is replaced by this continuation.

Read the [requirement-level reconciliation](RECONCILIATION.md),
[C-01 report](../../task-reports/C-01.md), and
[campaign sequencing proposal](../../rfcs/long-memory-demo-campaign.md) before
assigning dependent work. These supersede the earlier inferred scope inventory,
not its recorded test history. Campaign `PROPOSED` records and canonical task
statuses are unchanged. C-01's explicit mapping/sequence approval is pending;
the user's Engram-only assignment is recorded, not treated as approval of an
unseen mapping or of C-02/C-03's separately gated contracts and profiles.

`INTERFACES.md` is an original proposed checklist. C-02 owns creating the
canonical machine contracts and compatibility fixtures; absence of those
finished outputs is not a missing user input. The
[C-02/C-03 review package](CONTRACT_REVIEW.md) records the additive design,
precise compatibility decisions, required approvals and Homewalk handoff.
No cross-repository or captured-input acceptance is claimed.

The clean fixed-revision evidence gap is now closed for implementation commit
`9838568d1379bb1e730694c2ffb3a8201b03cb02`: `just fmt`, `just lint`, `just test`,
and `just memory-demo-persistence-test` all passed with unchanged HEAD and clean
worktree before/after each command, without concurrent edits. The persistence
suite ran seven cases in 29.598 seconds. Full outputs, hashes and the exact
ignored/skipped-test inventory are recorded in the
[C-01 verification receipt](evidence/9838568.json) and task report. In particular,
53 PostgreSQL cases were explicitly exercised; the opt-in official Rerun CLI
case was not. Later documentation-only review corrections do not change which
implementation revision was tested or complete any campaign acceptance.

### Approved C-02 import/review delivery

The [C-02 report](../../task-reports/C-02.md) records the first canonical
import/review contract slice at `b322ccb50b332d550abe4549a93bdec529d51fe0`:
generated four-language messages, Rust/Python pure consumers and 83 shared
synthetic wire cases. All four requested clean fixed-revision gates passed,
including seven explicit persistence tests. Exact outputs, failed attempts and
skips are indexed by the [verification receipt](evidence/b322ccb.json).

Homewalk's [exact consumer tuple](HOMEWALK_HANDOFF.json) is contract-only: no new
HTTP route is implemented, and its actual Swift/bridge acceptance is NOT_RUN.
C-02 remains partial; the [remaining source map](CONTRACT_REMAINING.md) identifies
Engram-owned world/compiler, episode, procedure and simulator contract work.
C-03 is not frozen. Approvals are recorded, so these are implementation and
qualification gaps, not requests for another schema or repeated approval.

## Engram scope and traceability

### Current delivery snapshot — 8 September 2026 local

The current native HTTP/MCAP prerequisite checkpoint is
`3efe9691bd0848f99db1f8853d0d029eab524277`. Its
[clean fixed gate](evidence/3efe969.json) passed formatting, lint, the full test
suite (162 distinct actual PostgreSQL cases), four-language Event conformance,
256 property histories and all seven explicit persistence tests. Both independent
Standards/Spec review axes and the root-only readiness followups have zero
actionable findings. The [delivery report](../../task-reports/E-03-native-gate-3efe969.md)
retains exact outputs, the earlier failed gate and every skipped check.

The [consumer tuple](HOMEWALK_HANDOFF.json) pins this implementation, descriptor14
(19 schemas) and 217 exact file identities. Optional native HTTP composition
now consumes actual original DOCUMENT/MCAP material with current consent and
final source/catalog checks, but still stops at REVIEW_PENDING. The separate
HUMAN confidence contract and native AR consistency checks are prerequisites,
not complete admission/mapping/Claim/projection effects. Binary startup, HUMAN
assertion admission, actual native mapping and a generic projection downgrade
guard are separate in-progress work, not covered by these fixed-gate results.

The [current requirement delta](REQUIREMENT_DELTA_3efe969.md) preserves complete
acceptance boundaries. Original sources/hashes, canonical statuses and accepted
migrations are unchanged. Participant consent remains distinct from capability
and physical Authority; no Homewalk/Swift/device/model/cross-repository acceptance
is inferred.

### Previous native/current-consent checkpoint — 8 September 2026 local

The current native/current-consent checkpoint is
`d757743a82e74f9d6a29dd0a88a2621a89d933a5`. Its
[clean fixed gate](evidence/d757743.json) passed formatting, lint, full tests
(including 142 actual PostgreSQL cases), four-language Event conformance,
256 property cases and all seven explicit persistence tests. Independent
Standards and Spec review closed both original Spec findings with actual
regressions; final integration and style followups have zero remaining findings.
The [delivery report](../../task-reports/E-03-native-gate-d757743.md) preserves
exact outputs, original failed attempts, skipped checks and review boundaries.

That checkpoint's historical consumer tuple pinned its exact implementation and
190 file identities. Descriptor13 and all 18 proto files were unchanged. Actual
native original-byte consistency, installation checks, current source policy,
separately credentialed participant-consent receiving and transaction-bound
withdrawal checks are implemented locally. The native Rust import owner reaches
REVIEW_PENDING only; it is not connected to startup/HTTP or complete mapping,
Claim, validator and projection stages. Participant consent is not capability
or physical Authority. Deletion requests are not payload erasure. No Homewalk,
native/device, model qualification or complete campaign acceptance is inferred.

The [24-row requirement delta](REQUIREMENT_DELTA_d757743.md) distinguishes these
tested prerequisites from remaining acceptance. C-01's original reconciliation,
original source hashes and all canonical task statuses remain unchanged.

### Previous reviewed-owner checkpoint — 6 September 2026 local

The current reviewed source/validator-owner implementation checkpoint is
`178ad3e831370f716bc693211fddca7a0652d515`. Its
[clean fixed gate](evidence/178ad3e.json) passed all eight commands: narrow checks,
formatting, lint, full tests (including 101 actual PostgreSQL cases) and seven
explicit persistence tests. Independent integrated Standards/Spec reviews plus
exact numeric-ordering/boundary remediation closure leave no actionable finding
in this delivered scope. Exact full outputs, development RED/GREEN, interrupted
attempts and review receipts are archived; skips are explicitly recorded in the
[delivery report](../../task-reports/E-03-reviewed-owner-gate-178ad3e.md).

That checkpoint's historical consumer tuple pinned its implementation, descriptor13
(18 proto files) and 58 exact file hashes. Four additive v2 HTTP source, review,
import and import-read routes now execute beside four unchanged v1 routes.
Original five/nine-entry retained receipts, version-specific journal domains,
signed HUMAN teaching and SERVICE measurements, real MCAP normalization/root
deduplication and conservative source-bound numerical checks are implemented.
Native qualification, actual external mappings, reviewed Claim/projection
completion and Homewalk acceptance remain absent. No actor/key is provisioned
and no whole campaign task is accepted. Separate native reader/index/AR/archive/
tree development is outside this checkpoint and these test results.

The preceding parallel-prerequisite checkpoint was
`094122a57bf0f542dd22ab4647af7afd664ccc27`. Its
[historical clean gate](evidence/094122a.json) passed all 13 commands, 73
PostgreSQL cases and seven persistence tests. Its descriptor12/46-file tuple
introduced local model registration, canonical identity transaction prerequisites
and retained review resolution, but did not yet route v2 imports or qualify
source-bound measurements. That evidence remains tied to its own revision.

The preceding E-02 assertion-admission checkpoint was
`6aa34c06640e638674c1fdc20dcae83a8dd12d3e`; its
[clean full gate](evidence/6aa34c0.json) retains the historical 66 PostgreSQL and
seven persistence passes. Its descriptor11/37-file tuple did not include the
new local model, identity-transaction or source-review prerequisites.

The preceding C-02 pure-contract implementation was
`ad3fed62ee0d9eb8b8a8ff19fcad7ad175223fd2`; its independent
[clean full gate](evidence/ad3fed6.json) remains retained. Its historical tuple
did not support assertion admission. The later 6aa34c0, 094122a and current178ad3e tuples
supersede it for their respective additive implementations.

The previous main implementation checkpoint was
`b1568e504cc94ea53508eac37de5d59c53619c7f`, the reviewed
MCAP source-byte import stage. Its [clean fixed gate](evidence/b1568e5.json) passed
formatting, lint, full tests and explicit persistence, with exact outputs/skips.
Its historical handoff pinned that revision, operations v2 plus
import/review/identity/simulator v1, descriptor 10 and exact file hashes; the
ad3fed6, 6aa34c0, 094122a and current178ad3e tuples supersede it for newer additive slices.
The older contract-only descriptions above are delivery history, not the current
route inventory. Native package/Claim/projection completion is still absent.

Of 17 Engram campaign tasks, E-01 through E-07 have working partial slices;
E-08 through E-17 still require their campaign implementation and acceptance.
E-05 now supplies signed teaching, source-bound numerical checks and real media
roots, but not native/model/identity qualification or a complete reviewed Claim
lifecycle. This is not a completion percentage:
none of those slices is
equated with complete task acceptance. C-01's original 304-row reconciliation
is retained; current requirement deltas live in the task reports, including
[E-02](../../task-reports/E-02.md), [E-03](../../task-reports/E-03.md), the
[historical 094122a delta](REQUIREMENT_DELTA_094122a.md), the historical
[178ad3e delta](REQUIREMENT_DELTA_178ad3e.md), and the current
[24-row E-02–E-05 delta](REQUIREMENT_DELTA_3efe969.md) and
[delivery report](../../task-reports/E-03-native-gate-3efe969.md).
Engram-owned C-02 contracts and C-03 conservative profiles have advanced beyond
the early slice, but joint compatibility and actual qualification remain open.
Homewalk/device/model/simulator and cross-repository acceptance are NOT_RUN.

The maintainer-authorized [parallel execution record](PARALLEL_EXECUTION.md)
assigns three isolated implementation lanes and coordinator-owned integration,
review and fixed-revision gates. It does not change these acceptance statuses.

Next dependency work remains native/reviewed E-03 import, E-04 external mappings,
remaining E-05 source-bound validators, E-06/E-07 integration and E-08 freshness
compilation.
The E-03 source-byte continuation has its own verification boundary; the clean
b1568e5 evidence must not be cited as testing later implementation revisions.

| Campaign work | Canonical task surfaces | Acceptance |
|---|---|---|
| E-01 persistent runtime | M0-008, M1-011 | A04, A18, A20 |
| E-02 source admission | M1-002/006, M3-009 | A01–03, A15 |
| E-03 reviewed import | M1-004/006, M2-002/003, M4-007 | A02–04 |
| E-04 external identity mapping | M2-001/010, M5-004 | A03, A13 |
| E-05 reviewed validation | M2-002/003/005, M5-003/005/006/008 | A02, A07, A13 |
| E-06 world projection | M2-006/007, M5-005/006/007/010 | A02, A07 |
| E-07 temporal scoped reads | M2-004, M6-001/002/003 | A02, A04, A08 |
| E-08 compilation and freshness | M6-005/006/007/008/009/010 | A02, A08, A12 |
| E-09 episode/commitment views | M8-010/012, M9-008/009, M10-006 | A10–11 |
| E-10 procedure registry | M10-001/002 | A09–10 |
| E-11 applicability/binding | M10-003/004, M6-006, M7-006 | A10, A16 |
| E-12 recovery lifecycle | M10-006/007, M9-008/009 | A09–10 |
| E-13 simulator adapter | M10-004/005/006 | A09, A11, A16 |
| E-14 observed-effect verification | M8-010/012, M10-005/006 | A09, A11–12 |
| E-15 public SDK/CLI | M1-006/007, M6-011, M12-002 | A03–04, A10 |
| E-16 Inspector | M1-009, M2-009, M6-011, M10-008 | A19 |
| E-17 revocation propagation | M6-001/006, M7-005/006/010, M13-002/003 | A12, A19 |

M0-008 is DONE. The other mapped canonical tasks remain TODO in the graph;
existing source frequently represents tested bounded Draft implementations.
Source presence, exercised behavior, and formal acceptance remain distinct.

## Historical initial implementation checkpoint

This campaign is **not implemented in full**. The initial checkpoint described
below predates recovery of the original bundle; the current delivery inventory
above supersedes its missing-bundle and missing-code statements. That initial
branch contained these reviewable candidate slices:

| Task | Implemented here | Remaining boundary |
|---|---|---|
| E-01 | Persistent local runtime, private profiles, owned state, restart/reset checks | Captured/live mode qualification |
| E-02 | Exact pinned source policy shared by ingress transports | Reviewed producer/source and lifecycle integration |
| E-04 | Canonical hypothesis exact retry, concurrency and current visibility | External bindings and reviewed-import reconciliation |
| E-06 | Seven closed typed profiles, canonical persistence and cold replay | Actual source/frame/clock/review validation |
| E-07 | Internal complete-key exact-time reader with canonical replay verification | Public query/Inspector, source age, identity and lifecycle composition |

E-03 staged reviewed import, E-05 reviewed observation validators and E-08–E-17
campaign extensions are still outstanding. Existing execution/identity/Inspector
fixtures are reusable foundations, not implementations of those campaign tasks.
Detailed observed evidence and limitations are in the corresponding
`docs/task-reports/E-*.md` reports and append-only engineering ledger.

The missing task bundle defines the proposed dependency order, file-level work
and cross-repository checklist. Internal candidate work above does not replace
it or freeze C-03. Before implementing the exact public bridge and simulator
contracts, obtain that bundle and the agreed source/runtime/capability profiles,
or have the maintainer explicitly review a replacement Draft contract. Actual
Homewalk/device/model/simulator evidence remains outside this checkout.

### Verified checkpoint, 5 September 2026

Implementation head: `188b63c`; this checkpoint's subsequent changes are
documentation only. All contribution commits carry DCO sign-off. No branch was
pushed, pull request opened or merge performed by this campaign run.

- `just fmt`: PASS.
- `just lint`: PASS, including a final rerun at implementation head 188b63c.
- `just test`: PASS, ending with `Foundation test gate completed.` This run
  began at a3a4ffe while E-07 review remediation was developed; it is not an
  immutable-head receipt. Final changed-surface verification is the 188b63c
  projection-engine 56-test run and expanded PostgreSQL case (1.60 seconds).
- `just memory-demo-persistence-test`: PASS, seven tests in 29.366 seconds at
  the final implementation head, including actual process/database restart.
- OpenAPI runtime conformance: PASS, also rerun explicitly with the managed
  venv. Lint's dependency-free Python path reports PyYAML unavailable, but the
  runtime gate executes the full YAML-backed check.
- Standards and Spec fixed-slice reviews: no remaining actionable findings
  after remediation. These reviews cover the declared candidate slices, not
  the unimplemented E-03/E-05/E-08–E-17 campaign requirements.

Commands use `scripts/mise.sh` and the managed venv PATH, with Python bytecode
writes disabled. The routine profile test skips its opt-in Docker case; the
explicit seven-case command above covers it. Cargo marks disposable PostgreSQL
cases ignored in its ordinary unit pass; the site-ledger harness executes them
separately. No real Homewalk capture, fresh planner/model, reconstructed scene,
simulator transfer, revocation-race or 40-triple benchmark acceptance is claimed.
Those product cases remain NOT_RUN, not fixture PASS.

The combined lint/test log is retained locally at
`/var/folders/1f/gg52xqbs755b3k4spgjxvmgh0000gn/T/engram-campaign-gates.atm8YEFtZ1`,
SHA-256 `8a0cbe368e4ce0b0b83c90473a7638c70bc4bc4ecc643b164885a3b7ee977b40`.
Earlier failed/changing-tree runs remain described in the ledger; this later
success does not retroactively turn them into passing receipts.

## Persistent local runtime

```sh
just memory-demo init
just memory-demo up
just memory-demo status
just memory-demo down
just memory-demo up
just memory-demo restart
```

`init` creates `.engram-demo/` once with private permissions, random identities
and local credentials. It refuses to replace existing state. `up` builds the
actual local Hub and Inspector API, starts a separately owned PostgreSQL
container and named volume, applies the canonical migration runner using the
dedicated migrator image, and serves the existing Inspector. Startup creates
only tenant/site/actor installation metadata. It does not seed Events, Entities,
Claims, Beliefs, policies, procedures or outcomes.

The default listeners are Inspector UI `http://127.0.0.1:18080`, Hub HTTP
`http://127.0.0.1:18081`, Inspector API `http://127.0.0.1:18082` and Hub gRPC
`127.0.0.1:15051`. Configure the API address and private memory capability in
the existing Inspector controls. Credentials are in the private profile file;
do not copy that file or raw home evidence into commits or run reports.

`down` stops the application processes and database, preserving the named
database volume, local SQLite state, evidence directory and profile. `restart`
uses the same identities and data. Use `--state-dir /absolute/new/path` before
the command for an isolated profile; the parent must exist. Its four `ports`
may be adjusted in the private profile before startup. Remote Docker endpoints
and reused resources with different ownership labels are rejected.

Before first startup, an operator may add a `source_policy` object to the private
profile with `path` (absolute regular-file path) and `sha256` (64 lowercase hex
digits over its exact bytes). The actual Hub checks the bounded file, digest,
schema and registered sources; all ingress transports share one immutable
snapshot. Its digest is included in the runtime receipt. Ambient source-policy
environment variables are deliberately ignored by this profile. Invalid
configured input never falls back to the fixture policy. This does not activate
production authority or qualify a Homewalk producer. Once the database has
recorded a candidate, changing its bytes is rejected by the existing append-once
policy lifecycle; there is no implicit rotation command.

`reset` requires `--confirm-profile-id` with the exact current ID. It stops the
profile, moves its directory to a sibling `.retired-<profile-id>` archive, and
creates new identities. The old stopped database container and named volume
are retained for recovery; reset does not reclaim disk space or implement
privacy deletion. Recover by stopping the new profile and restoring the
archived directory to its original path. Do not delete a retained archive
without also inventorying its matching database volume.

The current profile is explicitly `fixture-ci` and `LOCAL_DEVELOPMENT_ONLY`.
Captured/live/physical modes fail with `BLOCKED` before creating state. E-01
does not qualify Homewalk source admission, implement capture ingestion, run a
model, or enable a robot adapter. Those are separate campaign requirements.

## Evidence boundaries

`just memory-demo-test` runs local profile checks. The opt-in
`just memory-demo-persistence-test` starts the actual runtimes and database on
throwaway state, creates an arbitrary synthetic Entity through the existing Hub
operator interface, and reads it through the Inspector before and after a full
application/database stop. It also checks retained file bytes and identities.
This is an Engram persistence check, not A04's final captured-memory acceptance.

Real capture, fresh model sessions, reconstructed-home qualification, actual
Homewalk simulator dynamics, robot A/B integration, isolated interventions and
the 40-triple comparison remain cross-system acceptance requirements. Engram
fixtures cannot establish them. Every final result must distinguish contract
checks from real-input and empirical claims.
