# E-15 explanation client — 11 September 2026

Status: implementation in progress, not delivered. Branch
`task/E-15-explanation-client-20260911` is stacked on measurement candidate
`84ce30983c42f8095e0361840452319c77db0130`. Parent PR213 is still draft; this
candidate cannot be merged before its prerequisite is delivered.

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
