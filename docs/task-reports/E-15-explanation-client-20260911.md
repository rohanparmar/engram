# E-15 explanation client — 11 September 2026

Status: implementation, required runtime gates and delivery reviews complete;
PR214 merge pending. Branch `task/E-15-explanation-client-20260911` is validated
at `4cfd92762cc740994dda47a256de54c08fac3ee1`, incorporating delivered measurement
PR213 at `79ae31a124f6e14105b2b58bfd3750655b33f506`. Historical checkpoints below
retain their original pending statements; the terminal delivery section supersedes them.

## Bounded objective and authority

The user assigned continued Engram implementation and left Homewalk bridge work
to the other laptop. This slice implements the missing Engram-owned library and
fresh-process client for already implemented public import explanations. It does
not mark proposed E-15, E-07 or R1 complete. Full E-15 dependencies E-08/E-09/E-12/
E-14 are not DONE; the user-assigned bounded objective is the AGENTS.md exception,
not an assertion that the whole campaign task is ready.

Integrated PRODUCT_SPEC IP-M06/IP-M07 requires scoped explanations retaining
uncertainty, versions and revocation. The frozen persistent-memory campaign E-15
calls for typed public operations and a new shell process reading memory and
supporting evidence. This slice implements the explanation subset. Import writers,
evidence resolution, episodes, context compilation, execution and the broader
Rust CLI namespaces remain open. It is not a replacement specification or a
protocol release. No locked decision or policy rule changes.

Public seams: local draft identity/measurement HTTP reads, typed SDK operations,
shared Inspector consumer and Node CLI process. The canonical OpenAPI and
native explanation contracts remain authoritative. The new client imports no
private service/UI owners and accesses no database.

## Implementation

Extracted existing pure explanation readers and validators to
`sdk/typescript/native-source/client.js`. Inspector imports that same source through a shared local static server with an
exact SDK route. No generated browser copy is retained. DOM rendering and request
lifecycle remain in Inspector.
Type declarations describe the closed HTTP DTOs, not internal protobuf messages;
runtime validators still enforce lexical, size and correlation constraints.

The CLI accepts an explicit loopback origin/import and reads one capability from
bounded stdin, never an argv option. It prints only validated reports or fixed
machine-readable error codes. Reads retain the existing whole-response byte bound,
35-second deadline, redirect refusal and no-store behavior. No caching, retries,
canonical writes or inferred source qualification is added.

## Observed narrow evidence

External receipts: `/tmp/engram-explanation-client-20260911`.

- Public SDK import RED failed before extraction; exported operations GREEN passed.
- All 167 existing Inspector Node tests passed after extraction.
- Type fixture RED preceded declarations; pinned TypeScript 5.9.3 GREEN passed.
  It rejects numeric/absent uncertainty, canonical-availability true, private
  fields and renderer imports, and exercises identity-status narrowing.
- CLI01 RED failed because the CLI did not exist. CLI02 passed actual local HTTP
  with fresh Node processes, exact decoded fixture output, revocation refusal,
  redirect refusal, invalid/oversized bodies and invalid capability input.
- CLI03 passed all three tests in40.548 seconds, including five-second stdin and
  35-second stalled-response deadlines. CLI04 separately passed both operation
  dispatch paths after adding identity coverage.
- Offline lockfile-only resolution added an empty importer for the dependency-free
  workspace package; no dependency pin or pnpm build policy changed.

CLI HTTP evidence currently serves recorded synthetic PostgreSQL response bytes;
it is not a fresh client connected to a live configured Inspector owner. That
acceptance test is being prepared but has not run while the parent occupies the
shared PostgreSQL/Cargo runtime. No real Homewalk capture or cold-service proof is
claimed. The actual response fixture is exempted individually from formatting to
preserve its documented byte digest; its digest is asserted before the CLI tests.
Selected source formatting ran; root fmt/lint/test, manifest refresh, independent
review, persistence applicability and signed delivery remain pending.

## Compatibility, provenance and rollback

Local additive private Node package/CLI; no registry publication, new dependency,
EMP change, migration, model, physical dispatch or generated-client hand edit.
The SDK has one handwritten canonical module. SDK source is existing
repository-owned code; fixture bytes are synthetic and hash-linked to measurement
receipt21. No secrets, private captures or model weights are included. Temporary
stdin buffers are cleared, but JavaScript string erasure is not promised.

Rollback restores the former Inspector import source and removes the additive
package/CLI; retained server data and authority are unchanged. Homewalk bridge/outbox
implementation remains owned by the other Codex. Full E-15, evidence-media access,
positive native qualification, R1 cold capture and the separate MinIO security gate
remain open.


## Prepared real-owner acceptance and formatted source checks

Registered `inspector::world_tests::native::measured::inspector_native_measurement_cli_pinned_startup_consumes_current_owner`
in the existing PostgreSQL harness. It reuses production profile installation and
genuine retained model-binding provenance, serves an actual ephemeral loopback
Inspector, starts fresh public CLI processes and checks current withdrawal and
unchanged canonical/import inventory. It remains NOT_RUN until the parent releases
the shared runtime. TCP/Node child lifetimes and output are bounded in the fixture.

Root receipt01 selected a nonexistent Inspector test filename and did not run tests;
this setup error is preserved. Corrected receipt02 runs the complete Inspector Node
suite and passes with unchanged source. Receipt03 verifies exact generated SDK bytes;
receipt04 passes the TypeScript declaration fixture. These are narrow checks, not
root fmt/lint/test or configured-owner acceptance. The earlier generated-artifact check is historical evidence of the superseded
packaging approach. The exact recorded fixture remains hash-verifiable.


## Early review corrections

Early Spec review found one issue and Standards found three: inherited identity
validation was not closed; temporary-buffer cleanup omitted the joined/overflow
buffers; generated browser placement conflicted with CONTRIBUTING. CLI06 reproduces
the identity problem through a real process, accepting a response with private extra
data before the fix. Identity validation is being tightened against OpenAPI with
hostile SDK and CLI cases. The CLI now clears its joined and over-limit read buffers;
no guarantee about JavaScript strings or runtime-internal buffers is made.

The superseded browser generation script/copy have been retained externally with
prior receipts and removed from the candidate. A shared standard-library UI server
maps one exact SDK URL to the same handwritten canonical module imported by Node.
Both existing launchers use it; no root-directory serving or convention waiver is
introduced. Shared-server/launcher tests are narrow acceptance, separate from the
prepared real Inspector/CLI test and remaining full delivery gates.


Identity closure now has14 hostile SDK tests and all167 Inspector tests passing;
root receipt05 passes fresh CLI/invalid-input/hostile-identity cases with unchanged
source in1.048 seconds. Its log SHA256 is
`9006f3fa58045a6be24a3f5810ec98e0c08955acaaf2f37f3bb242deb9e0a6a0`.
The three early Standards findings are corrected. Subsequent review identified the
remaining event-ledger launcher; it now uses the shared server too. Actual HTTP
checks cover entities/events/claims and canonical SDK delivery; existing event-ledger
contracts (five), ownership contracts (12) and persistent checks (seven, one explicit
integration skip) pass. This does not replace full persistence or the real-owner CLI
case. Reviews must confirm closure on the frozen candidate before delivery.

Root receipt07 `just fmt` passed in9.626 seconds and applied formatting. Adding the
first SDK TypeScript declarations activates the existing broad UI formatter; resulting
HTML/CSS and test formatting is retained as formatter-only change, not new behavior.
No formatter rule was weakened. The exact recorded HTTP body remains individually
excluded and hash-checked. Offline frozen Node environment receipt06 passed without
source changes. A manifest refresh initially saw stale entries from the discarded
uncommitted generated-copy approach; restoring its committed input and regenerating
from the current canonical additions removes those entries without hand-editing hashes.
Root lint/full tests and real-owner execution remain pending the shared runtime lease.


## Configured-owner acceptance and delivered prerequisite integration

Real PostgreSQL/TCP/CLI receipt09 passed on clean8730e90 in46.684 seconds,
unchanged source, log SHA256
`233167978ff247f3949a7d3a45788cf1314d47b088e090faee06fe1fbfb87a0c`.
Two fresh CLI processes consume the genuinely configured owner; a fresh process
refuses after actual current withdrawal. Canonical/import inventory is unchanged.
Exact report fields are compared; only JSON's equivalent integer/float spelling
is normalized for the eight declared floating geometry/error fields. This is
synthetic configured-owner evidence, not a real capture or server cold restart.

Clean8730e90 `just lint` passed in133.444 seconds (receipt10), log SHA256
`4262f790ba694ff102c622f1eb51b53d687d2047d8959be3ebb190981e9969b7`.
Offline private-package pack/install and its installed bin/exports passed with
unchanged source. Package includes synthetic test fixtures; no private artifact
was found. The local file tarball ingestion is reported as downloaded1 by pnpm;
no registry/network dependency retrieval was required under --offline.

Measurement PR213 is now merged at79ae31a124f6e14105b2b58bfd3750655b33f506.
Integration into this client branch conflicts only in the concurrent ledger append.
Resolution retains the entire delivered main ledger as a byte-identical prefix,
then the exact client append. No runtime or contract conflict exists. The merge
resolution gates will run before the DCO merge commit; their source state must be
reported as a frozen resolved merge, not a clean committed candidate. Full client
suite and explicit persistence remain pending. No broader E-15/R1 completion follows.


During pre-commit merge validation, receipt13 lint stopped at DCO ancestry because
origin/main79ae31a is not yet an ancestor of HEAD8730e90. This is the expected
uncommitted-merge topology, not an unsigned commit. Subsequent pre-commit gates use
the supported explicit `DCO_BASE_REF=84ce30983c42f8095e0361840452319c77db0130`
(the actual common ancestor). Incoming main contribution commits were separately
checked against that same base. No DCO requirement or checker was changed.

Merge formatter11 changed only the presentation of an existing delivered receipt.
Decoded JSON was identical; exact delivered bytes were restored and that single
immutable receipt path was added to the formatter exclusions. Formatter12 then
passed in3.968 seconds with unchanged source. The literal source fixture exclusion
remains separate; no general evidence-directory or source-code bypass was added.


Receipt14 with explicit DCO base passed DCO and documentation, then stopped at the
migration gate's independent requirement that current origin/main be an ancestor of
HEAD. Both pre-commit attempts are retained as topology/setup failures, not product
RED evidence. The resolved merge must therefore be committed before the repository's
normal gates can validate it. The DCO merge commit will precede the final default-base
lint/full test run; no migration or ancestry checker is changed or bypassed. This
supersedes the planned pre-commit gate ordering above. Runtime sources remain identical
to tested8730e90; only delivered documentation/evidence and the resolved ledger append
are integrated, plus the exact immutable-receipt formatter exclusion.


## Terminal integrated validation and evidence retention

The DCO prerequisite merge is committed as
`4cfd92762cc740994dda47a256de54c08fac3ee1`; default `just lint` receipt15
passed in 55.729 seconds on clean, unchanged source, log SHA256
`e7e3c1dfdf6ff661e4444e39fcd729d4a19fdd450f3b0ffc9d36d5e558da2578`.
The runtime implementation remains identical to reviewed8730e90.

Full `just test` receipt20 passed in 1817.453880541 seconds on clean, unchanged
4cfd927, log SHA256
`95663fcec8813b07462451ad5554ed11b8f570276715497868e30b7f86d9b261`.
The terminal log includes four-language conformance and successful property report
verification. Explicit `just memory-demo-persistence-test` receipt21 passed all
seven tests, with no skips, in 124.441399792 runner seconds (124.137 test seconds),
also on clean, unchanged4cfd927. Its log SHA256 is
`5af01e3e8a54781a2b88f41bdc9b6e7ed0e13ab4c5cfbd6ee43b0b926bc6ee42`.
Both commands use `env -u ENGRAM_DATABASE_TEST_IMAGE ./scripts/mise.sh exec --`
before `just`; exact environment, commands and source receipts are retained.

Full16 remains a failed attempt: exit1 after 2188.584502250 seconds, log SHA256
`6adee151e6890a9c45ca72e66626bf1bba63f1a43e934a08edac8c8a7d557130`.
The reused property binary embedded another checkout's compile-time manifest root,
so it wrote its passing report outside the active SDK checkout. Narrow17 reproduced
the misplaced output; package-only cache repair18 and narrow19 passed before the
complete20 rerun. No source, property validator, migration, ancestry or DCO guard
was weakened. The precise internal Cargo freshness decision is not established.
Future relocated/concurrent work uses checkout-specific build targets; the failed
attempts and stale dependency information remain evidence rather than being erased.

The retained
[validation archive](../campaigns/persistent-memory/evidence/engram-native-source-sdk-validation-20260911.tar.gz)
and its
[member manifest](../campaigns/persistent-memory/evidence/engram-native-source-sdk-validation-20260911.manifest.json)
contain 242 independently read-back verified members. Archive SHA256:
`0f3346145529098b1e2c5b94ba2cf6cbc8d0468ea5865f9b2409b43deff18964`.
The manifest records zero historical missing source bodies. One stale compiled
property executable remains external under its recorded hash and location;
its dependency information and misplaced report/log are archived. A bounded
credential-pattern scan is not universal secret-proof certification.

These terminal receipts supersede earlier pending gate status without rewriting
its history. Final documentation checks, delivery review and PR214 merge remain
pending. Installed-bin qualification proves packaging/executability; successful
network reads used the direct fresh-process Node CLI. Synthetic configured-owner
acceptance does not establish real Homewalk capture, server cold restart, positive
native qualification, broader E-15/R1 completion or the MinIO security gate. The
Homewalk producer bridge remains owned by the other laptop.

## Final delivery review

Final documentation check23 passed on unchanged delivery files in2.816seconds,
log SHA256`e694fa6647714053cb1cf8f61fa7807cf581f634ba186e7f187e6d608b7a71b1`.
Independent delivery Spec and Standards reviews found zero remaining blockers;
the stale opening prerequisite status was corrected. Their exact reports and
documentation receipt/log are retained alongside the archive. The raw skip index
contains1087 matching log lines, not1087 distinct skipped tests. Only PR214 merge
remains for this bounded delivery; broader product acceptance remains open.
