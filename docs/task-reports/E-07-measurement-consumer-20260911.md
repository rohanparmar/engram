# E-07 measurement consumer — 2026-09-11

Status: implementation in progress. Base: `aba1a924e17df694625fbdff3c48ac76fec6365f`.
Branch: `task/E-07-measurement-consumer-20260911`.

## Bounded objective and source requirements

The continuing user-assigned Engram completion objective authorizes this bounded
measurement explanation consumer. It advances integrated IP-M06/IP-M07 and the
scoped query/explanation portion of proposed campaign E-07; it does not mark E-07
DONE or override campaign dependencies. FR-QRY-002 retains uncertainty, conflicts,
scope, versions and lineage for action-relevant Beliefs; this slice exposes
source inputs conservatively while canonical positive qualification remains open.
The existing `HomewalkObservationMeasurement`, candidate/source/artifact contracts
and current MemoryRead/source/consent owners remain authoritative.

Contract: `specs/homewalk-demo/v1/native-measurement-explanation.md`.
The HTTP read, configured executable startup and bounded UI consumer are the
public seams under test. No Homewalk bridge, physical dispatch, locked policy,
model promotion or real-site work is included.

## Observed evidence

External working receipts: `/tmp/engram-measurement-consumer-20260911`.

- Startup01 actual executable RED: a partial measurement setting started a server,
  then the owned test child was killed. Exit101, 31.867 seconds, log SHA256
  `906f8b8a699be8b5324c89ee271f53df09ff848da785c38a67fdb2a30cbf7e01`.
  Other parallel fixture additions changed the global source snapshot; this is
  not a clean-commit receipt.
- HTTP02 and04 were harness setup failures (unregistered then incorrect fully
  qualified test selector). They are not product RED evidence. The harness
  correctly refused zero tests; selectors were corrected without weakening it.
- HTTP06 actual PostgreSQL/router RED: one test observed404 instead of200 through
  the real installed fixture. Exit1, 5.793 seconds, unchanged source, log SHA256
  `998426803fae4944ac150988aa2448af446d04001fca134549bcc86d176c07fb`.
- OpenAPI03 missing-route schema RED followed by05 GREEN: three valid examples
  preserve null and exact uint64 uncertainty; eleven invalid variants reject
  missing uncertainty, number substitution, overflow, private fields, invalid
  source ordinals and invented canonical availability.

Implementation GREEN, production-loader acceptance, independent reviews, root
format/lint/test, persistence where applicable, durable archive and merge remain
pending. No test or acceptance result is claimed before its terminal receipt.

## Impact and rollback

Additive local draft HTTP/config/UI; no migrations, EMP changes, generated-client
hand edits, new third-party packages or external copied source. The existing
workspace engram-validators dependency moves from test-only to runtime scope
without a version change, so the production DTO uses the canonical verdict and
validator version directly. Source evidence stays
immutable and current consent/source owners remain authoritative. Disable both
measurement profile variables and restart to return to identity-only operation;
no retained data is deleted. Existing repository license and notices remain.
Homewalk interoperability, browser/device evidence, positive native qualification
and separate MinIO security acceptance remain unverified.


## Consuming and startup checkpoint

Actual PostgreSQL HTTP09 passed with exact retained coordinates, null uncertainty,
all conservative reasons, unchanged canonical/import inventory and fresh withdrawal
refusal. Loader12 passed four exact-byte/scope/actor/artifact-boundary tests.
HTTP15 passed wrong-profile, wrong-SERVICE-actor, candidate substitution, selector
substitution and missing-profile cases; configured startup initially refused403.
Executable checks exposed the test-only validators dependency and a temporary
fixture-directory collision. The dependency was moved to runtime scope with its
existing version, and test directories now use unique UUIDs without serializing
tests. Executable17 passed all four identity/measurement partial/non-UTF-8 cases.

Targeted value-free probes in18/19 localized the configured read refusal to the
existing model-provenance recheck. The injected fixture had no mapping owner;
real configured startup correctly required retained model binding provenance.
The fixture now registers that binding through the existing registrar and signs
the assessment with the exact retained batch model version. An initial registrar
attempt20 refused the mismatched version. Production22 then passed the configured
loader/HTTP path with catalog INSERT revoked, unchanged canonical/import inventory,
exact profile pins and current withdrawal refusal. No production guard was weakened;
all temporary probes were removed. The result remains UNKNOWN for absent native
and model qualification; a provenance binding is not model promotion.

Runtime22: 12.512 seconds, source unchanged, log SHA256
`11f6ca0e722db08106724699a43d5f1d7f05644d97e9a38bb71483a1bd474846`.
Per-run complete source hashes/bodies and original failures remain in working
receipts; these intermediate results are not a frozen final-commit gate.

## Browser and wire consumption

Receipt21 exported the actual synthetic HTTP response (3969 bytes), SHA256
`bb408798ff4b628fd54631bc020726f61cd915d9264ca9cef830e6ef75244eaf`.
Those bytes validate against the closed OpenAPI schema and were replayed in a
separate Chrome session against the actual Inspector page served on localhost.
Observed UNKNOWN, complete reason codes, null uncertainty rendered unavailable,
separate signed/installed artifact references, and clearing on import changes.
The screenshot, snapshots, zero-error console report and source hashes are in
`browser-replay-receipt.json`. The browser and static server were stopped afterward.
This was recorded-response browser replay, not a browser connected to a live
PostgreSQL owner or Homewalk device. No end-to-end capture qualification is inferred.
The skill wrapper lacked its CLI executable; an existing cached Playwright CLI
0.1.17 was used directly without repository dependency changes.

UI focused RED/GREEN corrections enforce canonical UTC nanosecond times, positive
import revisions and bounded reason codes. All 167 Inspector Node tests passed,
with zero skips; a valid signed/installed artifact mismatch still renders UNKNOWN.
Final source formatting, lint, full tests, independent delivery review and merge
remain pending.


The [desktop replay screenshot](../campaigns/persistent-memory/evidence/measurement-consumer-browser-replay-20260911.png)
records the actual UI rendered from receipt21 bytes. Receipt23 passed both the
same-payload/distinct-Event and missing-input cases in 16.283 seconds, unchanged
source. Receipt24 `just fmt` passed in 6.117 seconds and applied formatting; it is
not an unchanged-source validation receipt. Final gates remain pending.


Final-gate receipt25 stopped before schema validation because the bare interpreter
lacked the already-pinned conformance `jsonschema` dependency. The new schema check
now runs through the existing frozen conformance/docs environment in both lint
and tests. No dependency pin or requirement was removed.


## Post-review response budget and lint corrections

Independent Spec review found no blocking implementation issue. Standards review
requested actual server evidence for the 1 MiB whole-response guard. The added
public HTTP cases exercise bounded success and 240 retained measurement Events
with large, valid fields. Required provenance Events also count toward the 256
source limit; the initial 250-Event fixture stopped at its admission-bound assertion
(receipt30). This setup failure did not exercise or establish the response guard.
Receipt32 passed both real PostgreSQL/HTTP cases in 30.606 seconds with unchanged
source, log SHA256 `aba30bd7b368baccfe43956d1d013392553773e86a332097a29d71102770f745`.
The oversized case returns generic 413 with no-store/Vary and preserves canonical
and import inventory. Bounded success retains the full source explanation.

Mutation receipt31 deliberately raised only the response threshold to 2 MiB.
The same oversized test failed with actual200 versus expected413, proving the
1 MiB guard is load-bearing. It ran 21.087 seconds; log SHA256
`ee9dc7e9b567ddff8ccaf4fc78ba8e3cc70258f5e6526f2f4ea1a28091a014f1`.
The driver restored the original exact source SHA256
`509ec975d75737af6af30c8346e2167a2f39cf79e90acd573898b404822bfb62`.
No production threshold change remains. Original setup failures28/29/30 are kept.

Lint26/27 exposed internal type naming, duplicated fixture inclusion and bounded
startup/test function lint issues. Internal names and shared test helper visibility
were corrected; ordered setup helpers retain narrow, reasoned lint allowances.
No wire contract or global lint rule changed. Receipt33 just fmt passed in3.435
seconds and applied formatting. Final lint/full tests/persistence remain pending.
The checkout-local ignored mise cache was populated from an existing binary and
verified against the repository SHA256 pin before the isolated full-suite fixtures.

Receipt34 `just lint` passed in67.811 seconds with unchanged before/after source;
log SHA256 `c715132159dced32540c55dd7164f0ca15640c1d746d5eeb12c2b5ddb11cbad1`.
Independent post-fix Standards and Spec reviews each report zero open findings.
The response-budget coverage finding is closed; full tests, persistence, durable
delivery evidence and merge remain pending.


## Terminal validation and retained delivery evidence

Implementation candidate `84ce30983c42f8095e0361840452319c77db0130` passed the complete
`env -u ENGRAM_DATABASE_TEST_IMAGE ./scripts/mise.sh exec -- just test` gate
(receipt35,2101.647 seconds). Before and after were that same clean commit. Raw log
SHA256: `a3e30a4bfa19528232b6bd2dd0216b58f5d0f7459ae6cd7a5ab98bc10d81e14d`.
The terminal log records Foundation completion, four-language conformance and the
256-case seeded property smoke PASS. Earlier phase summaries alone were not used
as a substitute for this terminal result.

Explicit `env -u ENGRAM_DATABASE_TEST_IMAGE ./scripts/mise.sh exec -- just memory-demo-persistence-test`
then passed all seven tests (receipt36,87.067 runner seconds;86.839 test seconds),
again clean/unchanged candidate. Raw log SHA256:
`12a5c61c2abf5b1c97f9c8e8f20f99559aa38fd2eab3545231db84ee635a0799`.

Lint34 was an unchanged dirty-source PASS, not a clean84ce309 run. Every implementation,
gate and machine-contract byte matches the candidate. Exactly two subsequent
append-only documentation changes—the task report and engineering ledger—are pinned
by old/new hashes and retained bodies in the archive. No broader equivalence or
clean-lint claim is made. Final delivery document validation remains separately
recorded below when observed.

The [evidence archive](../campaigns/persistent-memory/evidence/engram-native-measurement-consumer-validation-20260911.tar.gz)
and [member manifest](../campaigns/persistent-memory/evidence/engram-native-measurement-consumer-validation-20260911.manifest.json)
retain completed command receipts/raw failures, source bodies, both review axes,
browser replay artifacts, four-language outputs, property receipts and the verified
implementation Git bundle. All306 regular members were read back byte-for-byte;
archive SHA256 `8e30614a334b72a67307fa6f71bf11018b7a940354c52be98c83c74a8640aa10`.
The bundle requires prerequisite `aba1a924e17df694625fbdff3c48ac76fec6365f`.

Four historical intermediate dirty-file bodies are unavailable; their path/hash/receipt
pairs remain explicitly listed in `final/historical-reconstruction.json`. Final
committed code is reconstructible. Sampled before/after equality is not continuous
source monitoring. `working/full-suite-skip-lines.json` indexes every raw line mentioning
ignored/skipped cases, including aggregate summaries. Some general-run ignored DB
cases ran earlier through explicit harness selectors; unobserved cases are not counted
as executed. Raw logs preserve exact dispositions rather than inventing one total.
An initial archive attempt stopped before creation because derived skip metadata used
a runner-style key; the source-log key was clarified without changing any test evidence.

Independent implementation Spec and Standards reviews have zero open findings; the
response-budget finding is closed by actual HTTP and mutation evidence. This successor
adds only documentation and evidence. Final delivery review/merge remain pending.
These local synthetic/recorded tests do not close full E-07/R1, actual Homewalk capture,
positive native/model qualification, physical dispatch or the separate MinIO security
gate. Homewalk bridge ownership remains with the other laptop.


Delivery documentation validation37 passed repository link checks, documentation
self-tests and strict MkDocs in3.343 seconds with unchanged source. Its
[receipt](../campaigns/persistent-memory/evidence/engram-native-measurement-consumer-delivery-docs-20260911.json)
and [raw log](../campaigns/persistent-memory/evidence/engram-native-measurement-consumer-delivery-docs-20260911.log)
postdate the immutable runtime archive. Log SHA256:
`cbdcfc8c2146ce181724496af8979f8778a231bfcaaeeaeed043451391ef0500`.
This validates delivery documentation, not additional runtime/native acceptance.


Final delivery reviews of successor6000ae3 report zero open
[Spec findings](../campaigns/persistent-memory/evidence/engram-native-measurement-delivery-spec-review-20260911.md)
and zero open
[Standards findings](../campaigns/persistent-memory/evidence/engram-native-measurement-delivery-standards-review-20260911.md).
Both verified all306 archive members and the terminal receipts; assembler authorship
is disclosed in Standards, with independent member verification by Spec and the
coordinator. This final append retains those exact reviews without runtime changes.
