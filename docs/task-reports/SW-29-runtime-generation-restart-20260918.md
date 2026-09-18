# SW-29 runtime generation restart — 2026-09-18

This bounded implementation follows SW-29 and INTERFACES section 8. It replaces
an owned API/coordinator process while retaining the same live native World,
mission, source identities, database and execution journals. It does not restore
a stopped native World or start a fresh provider conversation. Full campaign
acceptance remains open; no operative approval is created here.

The trusted private launcher retains one UUIDv7 transition bound to the original
candidate and native configuration. Recovery compares the exact existing source
policy, mission definition, signed profile/catalogue, active skill manifests and
candidate-bound creation receipt. If an approved policy hash is supplied, that
exact policy must already be admitted. Recovery creates no missing setup or policy
rows. A native BEGIN closes dispatch before canonical replacement. The canonical
replacement is fenced by the expected generation and the original transition key;
a lost receipt can be recovered without incrementing the generation twice.
Original native reports are admitted before ACTIVATE, then new tokens and tools
use the new generation. Immutable native configuration and original lease expiry
remain unchanged. A failure leaves the barrier pending for an exact retry.

Old tool-operation records retain their exact bytes and original generation.
Explicit trusted recovery mode permits read-only lookup of older original
receipts after full journal-binding validation. An absent receipt never reposts
an old intent. Old plan mutation/retry paths refuse because their complete nominal
input is not available in the operation journal. Current canonical plan/context
reads remain available. No model can select its authority generation.

## Observed development evidence

- Read-only retained reopening: actual owned database RED then GREEN, 15.164
  wrapper seconds. The first implementation's policy opener was found by Spec
  review to recreate a missing source-policy row. Its new negative reproduced
  that write (row count 1 instead of 0); the corrected existing-only opener and
  eight other provision/recovery cases passed, nine tests in 1.34 test seconds.
- Fenced replacement: actual owned database RED then GREEN, 16.512 wrapper
  seconds. Exact retry remains at generation 2; an unknown key, stale actor,
  changed expected generation/actor, invalid bound and later generation refuse.
- Actual process replacement: the original test failed with generation 1 after
  a killed API process. Implemented startup reached generation 2 and retained the
  single original native execution through COMPLETED, but canonical verification
  remained UNKNOWN in both debug and release attempts. The original observation
  gaps exceeded the unchanged 50-tick validity. The eight admitted UNKNOWN outcomes used samples with gaps up to 250 ticks;
  later native samples were more frequent. This suggests retry scheduling and
  admission latency contribute; it does not establish the root cause of the
  separate full-parent HTTP failures. Those failures are retained as failures.
- A scheduling correction waits for actual gap-free observed coverage before
  spending another legacy verification attempt after UNKNOWN. It uses only
  original sample timing/availability, not pose/effect judgments. The Hub remains
  the effect authority; the eight-attempt, 30,000-tick and native lease limits are
  unchanged. Its focused continuity test has an observed RED; qualification of
  the implementation and original process scenario is pending.
- Retained-generation tool recovery passed 32 existing/new mission/full-tool
  cases in 10.481 seconds. Missing, future-generation, mismatched, corrupt and
  noncomparable plan records refuse, with no old POST. These are synthetic HTTP
  tests, separate from actual database/native process qualification.

The current records are development attempts. Fixed source, independent final
reviews, root fmt/lint/test, full installed service restart and all skipped or
failed checks must be recorded before acceptance. Full LIVE remains 0/3 and
held-out acceptance 0/5. The existing exact G1c approval and cumulative budget
are unchanged and do not authorize a new candidate.

## Retained checkpoint evidence and final API replacement

This evidence-only checkpoint preserves the completed development attempts,
including the failed positive runtime scenarios. The public receipt is
`tests/swarm/g1/evidence/runtime-generation-development/receipt.json`.
Its four ordered, byte-identical gzip parts contain 2,935 public payloads,
including 816 original canonical Events, 614 captured source payloads, exact
commands, terminal logs, source snapshots and owned-database cleanup records.
Every payload has a SHA-256 and length in the archive manifest; the receipt also
binds each part, the joined gzip and the decoded tar. Original text and the
nested policy archive were secret-scanned before compression. Private runtime
paths, credentials, database files and checkpoint state bytes are excluded.

The validation wrapper metadata records source and dirty state separately.
Early runs started from `cb3b3b0e` with uncommitted changes; their available source
snapshots are retained as partial development provenance, not a reconstructed
complete source identity. The clean schema attempt used `7cafe5bb`; its before
and after snapshots agree, and all 114 captured paths were independently checked
against that commit. Its runtime result remains a failed qualification. The later
clean `c2372907` positive also has matching before/after snapshots; all 114
captured paths were independently checked against that exact commit.

| Check                               | Observed result                                                                                           |         Wrapper seconds |
| ----------------------------------- | --------------------------------------------------------------------------------------------------------- | ----------------------: |
| Retained candidate reopen           | RED, then one actual owned-database case PASS                                                             |         68.220 / 15.164 |
| Existing-policy-only reopen         | RED wrote one missing row; corrected nine-case suite PASS, 1.34 test seconds                              |           19.59 / 32.87 |
| Expected-generation replacement     | RED, then exact transition retry case PASS                                                                |         21.659 / 16.512 |
| Combined provision/recovery suite   | Ten actual owned-database cases PASS, 1.11 test seconds                                                   |                  18.256 |
| Continuity scheduling               | RED, then one focused test PASS                                                                           |          12.421 / 7.797 |
| Retained tool operations            | 32 loopback HTTP cases PASS, 10.481 test seconds; synthetic responses                                     | Not independently timed |
| Original process replacement        | Failed: generation remained 1                                                                             |                  20.053 |
| Implemented debug / release process | Failed: generation 2 and original native COMPLETED, canonical UNKNOWN                                     |        49.491 / 106.805 |
| Continuity-corrected process        | Failed positive runtime qualification; UNKNOWN retained                                                   |                  70.919 |
| Clean schema-reuse process          | Failed: canonical UNKNOWN at the unchanged 25-second verification wait; 30.115 test seconds               |                  66.704 |
| Subsequent legacy capture compile   | Failed E0364/E0603 visibility check before runtime test                                                   |                  22.095 |
| Legacy sampler development source   | One actual API replacement case PASS, 13.864 test seconds; later review found a cumulative-timeout defect |                  48.094 |
| Final `c2372907` API replacement    | One actual case PASS, 13.578 test seconds; original key readback and exact transition retry preserved     |                  48.080 |

The preserved tool receipt also retains both test-first failures: the missing
trusted recovery argument, and the old-plan POST / changed assignment receipt
checks. These remain distinct from actual canonical database and native evidence.
The missing-policy archive retains its exact original source files and failure;
the successful existing-only opener does not erase that initial write defect.

Root fmt passed on the recorded development sources in 11.635 and 6.554 seconds.
Clean `ea71d46c` root lint failed after 153.412 seconds because the fenced-retry
test exceeded the existing function-length rule. The subsequent `939a3ed8`
test-only table reduction preserves all seven rejection argument tuples and
row-count assertions; it also requires recovery of the exact original tool key
after VERIFIED. Its formatter passed in 7.034 seconds. That assertion was not
reached by the schema attempt, and the table change is not a lint PASS claim.

Independent Standards and Spec reviews closed the runtime components, with
separate reviewers for contributed tool and existing-policy helpers. The replay
and receipt-schema performance slices also have both review axes; their limited
benchmarks do not establish runtime latency resolution. The first sampler
implementation restarted its timeout on each batch; Standards review identified
that regression. Final `c2372907` reuses one per-execution deadline before capture
and after admission. Its actual clean process test passes: the killed API is
replaced at generation 2, the single original execution becomes canonically
VERIFIED, the original generation-1 tool key resolves to the identical execution,
and a fresh process retrying the same transition remains at generation 2 with
one native transition. This is API replacement with the same live native World.

The cumulative-deadline fault regression and corrected final-source lint/full-root
gates remain pending. Database restart, installed service restart, complete World restoration,
fresh provider conversation and full mission acceptance remain open. No new
LIVE call, operative policy activation or budget change occurred in this slice.

## Same-volume database and API replacement

Clean `85f4b31f5ee992126c82e0181dccb6e52e5db054` passed the actual
combined G1 process/database restart case: 15.210 test seconds, 52.120 wrapper
seconds. The fixture kills the API after native acceptance, restarts only the
inspected fixture-owned PostgreSQL container by its immutable ID, and verifies
that its container, image and volume description are unchanged. The actual
`docker restart --time 5` completed in 0.376 seconds and `pg_isready` succeeded.
The same native World stayed live. The replacement reached generation 2, the
single original execution became canonically VERIFIED, its generation-1 tool key
returned the identical execution, and a fresh process retrying the exact
transition remained at generation 2 with one native transition.

The public packet is
`tests/swarm/g1/evidence/runtime-database-restart/receipt.json`: 313 public
payloads, 72 original canonical Events, command/cleanup logs and 115 captured
source paths. Before/after snapshots agree and every captured file was checked
against `85f4b31f`. All payload, compressed archive and decoded-tar hashes and
lengths are retained; original text was secret-scanned before compression.
Private credentials, database files and checkpoint state bytes are excluded.

The three-file fixture change has an independent Standards review with no
blocker. It uses per-command timeouts and finite readiness attempts, without
claiming the older service fixture's separate 30-second restart budget. This is
actual G1 API/database recovery while physics remains alive. The cumulative
terminal-timeout fault regression, final combined root gates, installed full
service recovery, fresh provider conversation, whole-World restoration and full
mission acceptance remain separate. Earlier failures and the API-only pass are
retained at their original sources. No LIVE or operative approval changed.

## Final focused gates and retained deadline fault

The terminal-capture fault regression is now retained in
`SW-29-terminal-capture-deadline-20260918.md` (source `5639ddca`, integrated
as `9cd6994e`). Both independent review axes closed without a blocker. The
original signed Observe replies are delayed by the fixture: old `bbae7c06`
remains alive beyond the 80-second outer deadline, while corrected `c2372907`
exits with terminal evidence timeout and preserves the original native COMPLETED
execution as canonical UNKNOWN. The 60-second bound starts at terminal capture,
not process startup. This supersedes the earlier pending fault-regression status.

Clean `ca262f53` root lint passed in 108.445 seconds after extracting the
unchanged operator fields into a test helper. The preceding clean `7f5f7754`
lint failed in 119.330 seconds on the 108-line test; its full root test never
started. The corrected bootstrap ran 10 tests successfully in 32.168 wrapper
seconds, and root fmt passed in 6.635 seconds. Those last two receipts retain
their original dirty `30f4f36f` metadata; the committed helper source is included
for comparison, without relabeling the runs as clean. Exact logs and hashes are
in `tests/swarm/g1/evidence/runtime-final-gates/receipt.json`.

The database packet received independent payload/source/hash verification:
313 payloads and 115 exact before/after source paths matched `85f4b31f`. Both
evidence review axes are closed. Final combined root fmt/lint/test, complete
mission and LIVE acceptance, installed full-service recovery, fresh provider
conversation and whole-World restoration remain open. No policy was activated
and no new LIVE budget was consumed.
