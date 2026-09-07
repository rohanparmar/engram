# C-02 — separate HUMAN teaching assertion

Status: bounded Engram contract implementation; proposed/unreleased. This is not
C-02/C-03/E-05 task acceptance, source admission or empirical qualification.
Assigned base: `d757743a82e74f9d6a29dd0a88a2621a89d933a5`; isolated branch
`task/C-02-human-teaching-assertion`. The coordinator owns independent two-axis
review and the later clean combined full test/persistence gates.

## Source and scope

Original campaign `sources/DEMO_TASKS.jsonl` C-02 assigns additive canonical
contracts/fixtures; E-05 assigns a separate signed human-review Event and says a
teacher statement can support ownership/preference. E-05 depends on E-04/C-03;
this bounded prerequisite does not mark those dependencies complete. Existing
canonical M1-004/M2-002/M2-003 source, Claim/lineage and validator/projector
requirements retain their own acceptance. `INTERFACES.md` remains the original
proposed checklist, not a finalized schema. The recorded blanket approval and
explicit bounded assignment cover contract creation, not a release or measured
qualification. Canonical task statuses and recovered source hashes are unchanged.

Canonical `NewClaim` requires a finite `[0,1]` `Probability`. Teaching v1 lacks
that field. A default of 1, borrowed MODEL confidence or identity-review inference
would invent human evidence. The [proposed RFC](../rfcs/proposed-human-teaching-assertion.md)
records the three-field additive contract and its future owner constraints.

Implemented: new `HomewalkHumanTeachingAssertion`, optional-on-wire but mandatory
explicit confidence, unchanged nested teaching validation, Rust/Python closed
consumers, one separate schema registration/validator manifest, descriptor 14,
mechanically regenerated four-language bindings and consumer manifest. Zero and
negative zero retain presence/exact bits. One private root in each old scanner
charges the whole wrapper to original depth/count/size limits before allocation.
Old roots, five/nine-entry registries and original fixtures are unchanged.

Homewalk must consume `engram.homewalk-human-teaching-assertion/v1` at descriptor
14 SHA-256 `de2d6a22152b9f6f996cd31fcaa0e3647ad9b116cf3a7a13473126c5bd4283cd`;
the source tree hash is `c9cde7df0bbe1c7d408eb3208313f5013025090fa46bcf4d4aee65d5ad14e64c`.
The complete field/version/registry lock is in
`specs/homewalk-demo/v1/human-teaching.md`. The HUMAN must sign a new complete
Event; no old Event may be wrapped, normalized or rewritten to supply the prior.
Registration is not authorization, admission or source activation.

Not implemented here: current HUMAN source/consent/capability owner, canonical
Claim/Edge writes, source-qualified validator/profile receipt, native identity
correlation, projection, HTTP or startup. `LOCAL_UNQUALIFIED`, MODEL
`PROPOSED`/`UNKNOWN`, generic-v0 starter semantics and all database contracts are
untouched. No probability provenance fields beyond the new signed source/value
are invented; actual canonical provenance must later come from admitted identity.

## Test-first evidence

Exact command output and before/after identities are retained under
`/tmp/engram-human-teaching-evidence.IomEID`. Each numbered `.json` records its
command, time, exit status, output bytes and SHA-256; corresponding `.log` is the
complete output, not an excerpt. Runs 19 onward additionally retain untracked
file hashes. Earlier missing-module REDs are explicitly not behavioral failures.

| Evidence | Observed result | Output SHA-256 |
| --- | --- | --- |
| `05-confidence-guard-red` | Six genuine failed assertions: absent, NaN, ±infinity and outside both bounds were accepted | `64318b11595b4b25374fae7b0a74d502d5e97e99e9ecdda1d1894c39925e3117` |
| `06-confidence-guard-green` | Explicit-presence/finite/bounded guard; two Python tests pass | `301360ab8386c02c95884a2f70359e0169b83f90abc940ab0e23d06e548e4570` |
| `15-cross-wrapper-budgets-red` | Three genuine public validator failures: caller depth, aggregate count and absolute aggregate cap | `750c1e3879fa938173dc41390a21088b7d6350e7645b896039acfb3023276bfb` |
| `16-cross-wrapper-budgets-green` | Shared pre-allocation root scanner; five new and three old Rust tests pass | `62ad7fe5783de433ed1ca774bc1947eb3a073d3852834407e497d7963444cf5f` |
| `22-all-python-locked` | All 87 Homewalk Python tests pass, no skips | `02115262f5f80a5da3ea17842be2fa86c4e27057b685ea6cfd7433a95d221744` |
| `26-strict-all-target-clippy` | Workspace/all-target locked Clippy with `-D warnings` passes | `4df908c92bc77b2191ff531da488ff295cda4b052ef5f25f0a83d43a8aef73e2` |
| `27-proto-check-dirty` | Full protobuf lint/build/bindings/idempotence/breaking/negative gate passes | `01595bb25ac61bd875593da853a44163498d8dcea8d70898fc644a22e089c237` |
| `28-rust-final-contracts` | Five new and three original Rust tests pass; new registration checks every fixture | `b5b796305aa70ff4e5a884fe9c5c0cf03993544d90a06b2244f646d6397c3301` |
| `29-core-doc-tests` | All 11 existing core compile-fail doctests pass; no new doctests are claimed | `81aebd92ba8335c1b3fc4fbdd6ef1a344dfffc015115e1f8a07c059f21a49633` |
| `33-original-byte-preservation` | 468 original files preserved; recovered manifest byte lengths/hashes verified | `216d7820ccb2b13414af2f628d45ae871d284798d3b3e707eec5888ddb8cad8e` |
| `35-explicit-migration-history` | Supported explicit assigned-base history check passes | `db5d0b2df4dbd43f3435cf98d8bf5bd768916991a1649ae84bcb226fa458deaf` |
| `36-final-format` | Final `just fmt` passes | `256613e6c903669499d1d17eb0172608b259292d9b45ac33421367d1f2b8e3c7` |
| `38-final-python` | Refreshed manifest and final 87-test locked Homewalk suite pass, no skips | `19ca050c26bb90a064049ac284b9813e7697578d9369d972a7ae3103b9a55f2d` |

The 37-case synthetic corpus is independent raw-wire construction, not generated
serialization. It covers exact confidence bits, both teaching predicates, nested
scope/time/candidate paths, unknown/missing/duplicate/malformed/noncanonical wire,
256/257-byte nested identifiers and a 4097-field hostile wrapper. Public Rust
tests prove old teaching requires 25 fields/three levels while its wrapper needs
28 fields/four levels; nested Scope validity requires five levels. Caller budgets
cannot reset through the nested teaching or raise absolute caps. These are shape
tests, not actual HUMAN signatures, calibration, native runtime or model results.

Development failures remain retained: run 09 found an incorrectly ordered positive
test fixture (fixed the independent writer, not the decoder); run 17 used an
incomplete ambient Python environment and stale manifest (two import errors,
one hash failure, seven skips; superseded by locked run 22); run 23 found two
scanner pattern-style Clippy warnings (fixed without suppressions); run 24 found
a strict documentation-site link warning. Runs 31/32/34 exposed moving
`origin/main` as a non-ancestor DCO/migration base. DCO accepts its explicit
assigned-base option; the canonical database gate intentionally ignores an
environment-controlled migration base. Full `just lint` therefore remains a
comparison-base/preparation failure on this old-base lane. The migration checker
is run separately with its supported explicit `d757743` argument; no shared ref
or guard is changed. Combined lint remains coordinator-owned after integration.
The fail-fast lint's later migration self-tests, Compose/reset checks and
telemetry/conformance lint were NOT RUN in those failed invocations.
These failed invocations are not passing evidence or new production defects.

`just fmt` passed in run 18; later Rust formatting passed in runs 20/25. Run 27
explicitly allowed a dirty generated tree while proving two generation passes
byte-identical; that run does not claim a clean committed generator check.
The full repository `just test` and persistence integration are NOT RUN in this
isolated lane by coordinator assignment, not inferred from narrow tests. The
static OpenAPI check reports PyYAML unavailable; the locked Homewalk suite has
no skips. Homewalk/Swift, native/device, real-site/legal, empirical qualification
and release checks remain NOT RUN. Independent Standards and Spec reviews are
pending; the author does not certify this change as accepted.
