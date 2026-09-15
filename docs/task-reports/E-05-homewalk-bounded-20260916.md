# E-05 — bounded original Homewalk receiver and evidence

The bounded receiver accepts the separately pinned Homewalk 22ba9d8 export,
retains its original bytes and lineage, and exposes attributed HUMAN teaching
through the installed public memory/evidence clients. The user-assigned
integration slice overrides scheduling priority only; E-05 and canonical
milestone acceptance remain open.

## Scope and accepted boundaries

The existing [personal-policy approval](../campaigns/persistent-memory/APPROVALS.md)
allows participant consent NOT_REQUIRED for the installed personal scope.
Source authentication, controller/read permissions, retention, revocation and
explicit HUMAN teaching confirmation remain required. Startup creates none of
these prerequisites. No model-derived proposal becomes an accepted Belief.

The executable shared contract remains
[local receiving](https://github.com/rohanparmar/engram/blob/e8275909731b686a27c2ec4f39d704d98a686bef/specs/homewalk-demo/v1/local-receiving.md#personal-bounded-22ba9d8-receiving-v9)
and [public clients](https://github.com/rohanparmar/engram/blob/e8275909731b686a27c2ec4f39d704d98a686bef/specs/homewalk-demo/v1/native-import-client.md#personal-bounded-22ba9d8-source-pair).
The new selection is receiving/v9, installation/v7, document manifest/v2,
source assertion/v7 and evidence/v3. Personal source-import/v2, HUMAN
teaching/v2 and correction/history/v1 keep their owners and semantics.
The source admission route is
`/v1/homewalk/source-verifications/personal-bounded-22ba9d8`.
Evidence resources retain their `/v2/homewalk/source-imports/.../evidence/...`
URI and explicitly select evidence/v3 in both header and response metadata.
Legacy versions and limits do not change; mismatched selections fail closed.

| Input | Exact identity |
| --- | --- |
| Producer | `22ba9d8782713267f78d9e222faa77fe8a51889e` |
| Manifest validator/policy implementation | `ba71580688d9a646d18f4684c08a93c5e6209bb9` |
| Original publication | `0f2c467dbc9fcc6bf07713539d5d3b7e6e3866e6` |
| Archive, 508,680,740 bytes | `d633d5559cfa45ab67600edd14e32bdc80e86980bb6a56c74b882cfc8976c802` |
| Manifest, 11,057,239 bytes | `58d3771713206bde0e3340e8325085095634a0802f41055cb45b93ac77352907` |
| Original MCAP, 155,779,484 bytes | `4a927558c139511e7178ea436a1d836b56b5ef5b05285464b5904720de2516ef` |

The export contains 21,805 manifest artifacts, 21,629 inventory paths,
21,628 distinct original digests, 171 acquisition groups and two lineage roots.
The bounded owner validates complete archive/group closure and exact original
content; multiple groups do not manufacture independent observations. Archive
input is capped at 1 GiB and source MCAP at 512 MiB. Selected evidence remains
64 MiB / 256 messages. Tighter operator limits still apply.

## Runtime repair and provenance

The original end-to-end fixture first exposed the unchanged evidence/v2
64 MiB original-file metadata limit. A separately selected evidence/v3 represents
the larger original while preserving all selected-body/message limits.
Public Python/CLI and private fresh-tool context opt into it explicitly.
No automatic upgrade, cached answer or credential fallback is added.

The next failure was a 35-second SDK deadline. A temporary diagnostic measured
about 15 seconds each for its query and metadata stages. It was removed after
measurement. Validated index lookups now reuse the existing exact path accessor.
Five busy SHA-256 owners use already-locked sha2 0.11.0, whose default AArch64
backend supports SHA2 instructions and software fallback. No forced CPU flag,
optional assembly dependency or package-version addition is introduced.
Hexadecimal adaptation preserves two lowercase digits per byte, including zeros;
all hashed bytes, framing and comparisons remain unchanged. The local source
audit verified 173 source files against seven lock-checksummed crate archives
(MIT OR Apache-2.0). This establishes provenance, not hardware qualification,
cryptographic certification or a general speed guarantee.

The configured original journey now completes inside unchanged 20-second
material, 30-second receiver and 35-second SDK deadlines. Tests use opt-level 2
with debug information disabled, jobs=1, and no target CPU override. The first
successful SDK read then exposed a test-only 64 KiB decoded-chunk limit; its
reader now applies the existing 64 MiB selected-evidence bound.

## Validation record

All receipts below are local, tied to an exact source fingerprint before and
after execution, and include complete log hashes. Work began from merged
`3476491a5fd08eb527d0bcc88672045865f4f577` in the single canonical worktree.
Component results on earlier working snapshots remain component evidence,
not substitutes for final root validation.

| Check | Observed result |
| --- | --- |
| Core bounded/native component stage | 84 passed, 9 explicitly ignored; six original-input cases separately passed |
| Runtime checkpoint/journal compatibility | 3 passed |
| Complete original material and malformed input stage | 5 passed |
| Bounded startup/mixed profile and byte-boundary refusals | 2 passed |
| Configured original import, HUMAN teaching, cold receiver, installed public query/evidence and revocation | 1 passed, 73.25 test seconds / 91.165 total |
| Dedicated PostgreSQL restart and retained teaching/evidence | 1 passed, 74.25 test seconds / 178.922 total |
| Public SDK, CLI, fresh-tool and owned-resource checks | 49 passed, 44.867 test seconds / 45.048 total |
| Dedicated bounded correction/history database restart | 1 passed, 182.61 test seconds / 192.82 total |
| Final `just fmt`, `just lint`, `just test` and integrated review | Pending on final source |

The final working-source core regression repeated 84 passes with nine explicit
ignores; all six original-input cases passed separately, followed by five Hub
original/malformed cases. The first root lint attempt stopped in the isolated
package check's parent test host because bare managed Python lacked
`jsonschema`; the conformance environment already contains the locked dependency.
GitHub Actions remains disabled at the maintainer's request. Local validation
is still required; no hosted result is claimed.

Clean checkpoint `bc016904ef1789a5fa8439045327748e33103d5f` exposed a missing
Hub dependency edge in the separate fuzz-workspace lock during root lint. Cargo
regenerated that lock offline, adding the existing sha2 0.11.0 edge with zero
new package versions; all 276 package identities/checksums are unchanged.
Locked offline fuzz metadata then passed. The follow-up records that lock in
the canonical manifest and preserves the failed root receipt.

The next clean root lint run cleared strict documentation after two shared
contract links were pinned to immutable source URLs. Its all-targets Rust check
then exposed a stale unit-test projection call and fixture lint failures not
covered by the earlier focused runtime commands. The call now selects the same
legacy source limits explicitly. Test futures are boxed where required, borrowed
limits remain borrowed, and oversized fixture/test setup is separated without
removing assertions or changing budgets. Production preflight reuses the
installed profile, and both import paths share their unchanged evidence-ID
collection/sort/deduplication. The formatted workspace/all-targets Clippy check
passed in 19.122 seconds; final clean root gates still follow this repair.
All attempts remain under
`bounded-clippy-profile-refactor*`. Narrow manifest/seal tests passed (21 cases,
two original-input ignores), as did the 256/257-message evidence-projection test.

Configured receipts reside under
`/Users/rohanparmar/Documents/Codex/engram-validation-20260915/homewalk-bounded-22ba9d8/configured-receiver-3476491a`.
`receiver-sha-backend3.json` has log SHA-256
`420b24eb24cd4c2dc91c3ab0f749c641a78ea6ffd49bdf9b209a1c06a805d155`;
`bounded-database-teaching.json` has
`47c73edb0363500bbc4edccda6d92d69a5f1ccee5a1f2dcce4bf834c124f7daa`;
`bounded-public-clients.json` has
`7a1e8d33642a15350992f3bff696f80083ae0f76d9dbcd0f535b376aa4506c08`.
`bounded-database-history.json` has log SHA-256
`4bb776ccb891c54653465eef2a62efdb99bc830eeedfa1fda47ebfff44ecf072`.
Failed compile, version, deadline and test-parser receipts remain retained.
The test harness confirms each dedicated restart by observing the stopped
owned container, refused database connection, later changed server start time,
and unchanged database system identity. Cleanup removes only its owned container
and volume. The 90 preexisting Docker volumes remain; no new worktree is used.

## Acceptance boundary

The bytes are a real producer-authored synthetic fixture. Engram provisioning,
actors and HUMAN assertions are synthetic test inputs; this is not phone capture
or a user teaching. The source uncertainty remains the original unbounded
`18446744073709551615` nanoseconds, never zero. No empirical clock/frame/quality
or model reports were supplied. LOOP-B qualified physical observations and the
Homewalk-owned producer-to-memory acceptance runner remain open. Inspector
identity-reader/v1 retains its separate 64 MiB source limit.

Independent SHA-delta review found zero documented Standards violations and
zero Spec defects. One low-priority duplication heuristic was retained with an
explicit disposition: tiny private encoders avoid adding a dependency from
archive/tree owners to the material owner or introducing a general module.
The full integrated review found zero documented Standards violations and one
Spec wording issue, which was corrected to identify the selected profile's
limits. Review of the subsequent lint repair and final root evidence remain
required before delivery.
