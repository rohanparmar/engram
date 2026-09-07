# C-02 / E-03: retained consent corpus consistency

## Scope and delta

Branch `task/C-02-native-consent-corpus`, base
`2da55685a20334a029a354163055267754e7b4d1`; reviewed campaign checkpoint remains
`5a6ad1c`. The maintainer-approved bounded C-02 task creates the original proposed
contract checklist's missing consumer, not a new current-consent policy. Shared
manifest/JSON/timestamp commit `467ad6b` was integrated as `ca9bdd3`, preserving
archive/tree additions, both locked dependency edges and the full manifest union.
Only known agent-owned WIP was temporarily stashed and restored; the recovery
stash remains retained. Generated manifests were regenerated, not reconciled by
claiming stale hashes were final.

| Requirement | State at this seam | Evidence / remaining acceptance |
|---|---|---|
| C-02.I1 additive existing-contract reuse | Implemented and tested | Separate retained auxiliary envelope; no native role, Event, route or source-policy replacement. |
| C-02.I2 exact scope/content/temporal/typed errors | Implemented and tested | Closed original records, raw/self/domain hashes, original IDs, microsecond comparisons, value-free errors. |
| C-02.I3 canonical Engram consumer and pinned fixtures | Partially implemented; this consumer tested | New canonical machine schema, independent synthetic Python oracle and Rust consumer; other campaign contracts and joint Homewalk evidence remain separate. |
| C-02.A1 Rust/Python golden and negative compatibility | Partially implemented | Rust10 and Python4+1 optional schema skip; supplemental explicit Python3.14/jsonschema4.26 all5 pass. Swift and actual Homewalk NOT_RUN. |
| C-02.A2 unknown versions/critical fields fail closed | Tested for this auxiliary envelope | Missing/unknown/duplicate fields, all nested native record fields, caps and original hash guards; existing import idempotency acceptance is not replaced. |
| C-02.A3 no reconstructed signed Event | Preserved | No Event/HTTP/append changes in this slice. |
| E-03.I1/I3 source-bound staged import | Partially implemented prerequisite | Pure supplied-record consistency; no trusted current corpus authority, admission permission, journal stage advancement or Claim/projection effect. |
| E-03 acceptance / complete campaign | Not accepted | Root-owned complete native/current-authority composition, fixed full gates, persistence and independent review remain required. |

Canonical task statuses and original source bundle/baseline hashes are unchanged.
This work does not complete canonical M13-002, E-03 or C-02 merely because its
local seam passes. No genuine external blocker was used to defer current Hub
consent authority: that is separate implementation work owned by the integrator.

## Contract, behavior and provenance

Canonical files:
`config/schema/homewalk-consent-corpus-v1.schema.json`,
`specs/homewalk-demo/v1/native-consent-corpus.md`,
`specs/homewalk-demo/v1/native-consent-sources.json`,
`crates/engram-core/src/homewalk_native_consent.rs` and its private wire types.
The exact discriminator is `engram.homewalk-consent-corpus/v1`; all original
embedded records retain `schema_version: 1.0.0`. Homewalk source revision is
`fceb11b0879f276d4a7094dfaada74a9c7df1810`, with five exact inspected source hashes
retained in the source manifest. No upstream implementation or example bytes
are vendored; synthetic fixtures/schema/code are Engram-authored.

Every participant record, consent and revocation is validated before returning
an opaque corpus. Alias/participant/consent/operation/audit/head/deletion and
revocation hashes remain distinct. The evaluator returns the exact historical
native receipt but no current authorized Boolean or capability. OPTIONAL still
requires a grant. Latest effective/ID ordering, explicit zone/purpose, exclusive
consent/retention expiry and old-revocation blocking of newer grants remain native
semantics. Duplicate revocation IDs/records remain allowed where native validation
allows them; no imaginary audit-chain completeness is inferred. Retained queue
receipts do not prove erasure or legal authority.

The receiver still needs authenticated/current/complete record and revocation
coverage, scope/purpose/zone and freshness/epoch policy, attestation evidence,
and commit-time reevaluation. Self-consistency cannot establish those facts.
Debug/error text does not disclose source aliases or IDs. Explicit receipt/ID
getters remain protected source data. No dispatch, identity allocation, evidence
read, private SQL, package qualification or source-policy grant is performed.

## Observed execution and exact outputs

Development evidence directory:
`/tmp/engram-native-consent-evidence.RsKYqD/`. Each normal command has its full
`.log` and `.json` receipt with exact command, HEAD/status before and after,
timestamps, exit code, byte count and SHA-256. These are development observations,
not a clean fixed implementation gate. A clean signed narrow rerun and portable
archive are handed to the root integrator separately.

- Public RED: `01-public-red`, `cargo test --locked -p engram-core --test
  homewalk_native_consent`, expected E0432 missing public module, exit101;
  SHA `582caa7087715c08194f117aac1ab4d30ff82a6d589d6ac4fc048e6dcf266cf9`.
- Shared-helper pending build: `08`, exit101 for the two missing shared modules;
  explicitly not a behavioral failure. `09` after the signed merge passed
  manifest7/AR10, with one explicit read-only native example ignored.
- Consent public GREEN: `11`, all10 tests pass, SHA
  `4c5949261d947bed41504e2dc0583752d59bd2895b06e77885c9d97b4dc05d4d`.
  This covers 31 historical decisions, 29 actual collection endpoint recipes,
  12 numeric/signed-zero cases, 10 independently rehashed-outer integrity cases,
  the complete 64MiB receiving ceiling/one-over, required/unknown/duplicate field
  checks, authority/scope/order/retention/time controls and redacted diagnostics.
- `15`–`24`: ten actual guard mutations produced test failures, not compile
  errors: participants64, consents4096, revocations4096, zones256, lineage128,
  exclusive expiry, old-revocation/new-grant semantics, normalized UTC year
  bound, receiving64MiB cap, latest-grant selection. Every guard was restored;
  restored implementation SHA
  `21f9111be19691fbb3465b0714b5f6a0418186dca209b3584081a31a3d403380`.
- `25`, `just fmt`, PASS. `28`, full `cargo test --locked -p engram-core`,
  235 tests plus7 compile-fail docs PASS, one manifest example ignored;
  SHA `642b146dcb70c6b52173b0bc3270aaff3d0163d9d233b48a06d91fe7ce23f3cf`.
- `29`, pinned Python3.12, 4 PASS/1 optional jsonschema SKIP; `30`, explicit
  system Python3.14/jsonschema4.26, 5 PASS. `32`, core all-target Clippy with
  `-D warnings`, PASS after private wire naming and test helper extraction.
- `12`/`13`/`27` retain resolved Clippy failures, not omitted failed attempts.
  `31` retains manifest drift after the test helper edit; final regeneration
  is required before signing. `04` was a logger setup failure using a nonexistent
  `/opt/homebrew/bin/python3`, before a normal receipt could be written; its
  traceback and empty attempted log are retained. The actual explicit Python
  executable is `/Library/Frameworks/Python.framework/Versions/3.14/bin/python3`.

## Skips and pending independent gates

`26`, `just lint`, failed after successful Hub fuzz build at the existing
M0-011 container receipt history check: source commit
`0f7db102ff509a89478af6d43a5577ac8606c639` was unavailable to `git cat-file -t`.
Exact full log SHA:
`04785c8d978e294ba47a1fe9e5af438894900640764dfd3070d959317f3503c4`.
The inherited unused private native-reader warnings are retained, not suppressed.
Later lint stages were NOT_RUN in that failed invocation. Its PyYAML-unavailable
bounded OpenAPI fallback is explicit. Missing historical objects must be recovered
through normal repository provenance; no sentinel/history check was weakened.

Root owns fresh independent Standards and Spec review, combined fixed `just fmt`,
`just lint`, `just test`, explicit persistence integration, exact release lock and
GitHub delivery. This isolated pure-consumer lane does not repeat or borrow that
full gate. Homewalk/Swift/device/current-consent authority, producer-native
execution, downstream qualified Claims and cross-repository acceptance are
NOT_RUN here. The exact signed Engram implementation plus schema/fixture file
hashes must accompany Homewalk's future consumer lock.

## Standards review remediation: explicit present versions

The independent Standards review of fixed integration
`3958f612ee5b737c95191296391881fb952d3209` identified a P2 **test/evidence gap**:
the prior missing-field negatives did not exercise present-but-unsupported
version comparisons. This bounded remediation uses new isolated branch
`task/C-02-consent-version-evidence`, based exactly on that reviewed revision.
It does not rewrite the original `b458916` evidence or claim an observed
production defect. Canonical source/task status and production code are unchanged.

The public `decode_consent_corpus` regression covers all seven version fields:
the auxiliary `contract_version`, and each participant/consent/revocation
`schema_version` and native named record-version field. Each has nine cases:
supported string, unsupported string, empty string, number, Boolean, null,
array, object and missing field. The 63 recipes contain seven valid controls,
14 exact `UnsupportedVersion` results and 42 exact `InvalidRecord` shape results.
The actual unsupported strings are auxiliary `engram.homewalk-consent-corpus/v2`
and embedded `2.0.0`; supported constants remain unchanged.

Independent Python regenerates every self/domain hash and downstream
participant→consent→revocation binding. Rust reconstructs the complete corpus,
matches Python's exact canonical byte length and SHA-256, then asserts the exact
public result. Thus rejection is not accidentally satisfied by stale hashes.
The actual schema validator consumes the same valid and invalid corpora; raw
corpus recipes keep the fixture addition small without omitting complete bytes
from the runtime test. No production encoder is used for test expectations.

Exact development output directory:
`/tmp/engram-consent-version-evidence.qbDj8f/`. Every command has its unabridged
log and receipt with command, times, SHA/byte size, Git HEAD and dirty/clean status.
`02` is genuine runtime RED after replacing only the envelope version predicate
with `true`; `04` is GREEN after restoring it. `05`–`10` independently bypass
each native schema/record comparison by passing the supported constant instead
of just that field. All seven mutations fail at the intended unsupported case,
with actual `Ok(())` versus expected `Err(UnsupportedVersion)`, not a compiler
error or unrelated hash error. Each mutation is restored immediately; the
production file remains exactly SHA-256
`21f9111be19691fbb3465b0714b5f6a0418186dca209b3584081a31a3d403380`.
The supplement's portable archive retains all RED and restored GREEN outputs.

The initial explicit Python3.14/jsonschema run (`03`) passes all six tests,
including schema acceptance/rejection for all 63 version cases. Restored public
tests (`12`) pass all eleven; strict all-target core Clippy (`13`), Python Ruff
(`17`) and 118-file generated-manifest regeneration (`16`) pass. Pinned Python
(`14`) passes five with one explicit optional-schema skip; explicit system
schema (`15`) passes all six. An optional direct `.venv/bin/python -m mkdocs`
attempt (`18`) fails because the default group does not install MkDocs. The
documented `scripts/docs.sh links` wrapper (`19`) uses the existing locked docs
group; the failed direct invocation is retained rather than relabeled as a
source defect. No dependency pin changes are needed.

Final narrow
public tests, all-target Clippy, formatting, pinned Python, explicit system
schema and generated-manifest results are recorded separately on the clean
signed checkpoint. The full combined `just lint`, `just test` and explicit
persistence integration are **NOT_RUN in this remediation lane**, because root
is already running the combined fixed gate. Supplemental schema execution does
not hide the optional jsonschema skip in the pinned environment. Root owns
fresh independent finding closure; this author does not self-certify closure.
No current consent authority, Homewalk/Swift/device execution, cross-repository
or complete campaign-task acceptance is inferred from this local regression.
