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
[local receiving](https://github.com/rohanparmar/engram/blob/c2001dec69fa75a5976705e9ea5c19fa7bd651e0/specs/homewalk-demo/v1/local-receiving.md#personal-bounded-22ba9d8-receiving-v9)
and [public clients](https://github.com/rohanparmar/engram/blob/c2001dec69fa75a5976705e9ea5c19fa7bd651e0/specs/homewalk-demo/v1/native-import-client.md#personal-bounded-22ba9d8-source-pair).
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
| Clean `c2001dec` root `just fmt` | PASS, 4.312 seconds |
| Clean `c2001dec` root `just lint` | PASS, 78.084 seconds |
| Clean `c2001dec` root `just test` | PASS, 4,625.992 seconds |
| Clean `c2001dec` fresh conversational consumers, exact evidence and revoked read | PASS, 238.49 test seconds / 249.786 total |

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
passed in 19.122 seconds; the clean root gates subsequently passed this repair.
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

### Final runtime and fresh-consumer proof

The tested runtime and private SDK source is clean
`c2001dec69fa75a5976705e9ea5c19fa7bd651e0`. Its source fingerprint stayed unchanged
through all three root gates and the fresh-consumer run. Root commands used the
locked CI, docs and conformance environment:

```sh
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just fmt
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just lint
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test
```

Exact environment and owned optimized target are retained in the three
`bounded-stack-*-c2001dec-retry1-20260915-config.json` files. Root log SHA-256s are:

| Gate | Log SHA-256 |
| --- | --- |
| Format | `11c6956aa5705ca315e108a89a2ee752fec6981fe10ee80148b5ea9a7a04de96` |
| Lint | `47e4ea4a17acd73c4575896ef728d4ad1a7925d89d8050c18f47109d9dc5bbc1` |
| Test | `580d71e639120b1687047a647595488a294185e7946a85ab72b7a7390c481b7a` |

`root-gates-c2001dec-summary.json` independently verifies the terminal receipts
and log hashes. The root test includes cross-language golden conformance and
256 fixed-seed property cases. Its owned-resource observer captured 57 containers
and 57 volumes; the cleanup verifier found all absent. The pre-run set of 90
volumes was restored exactly.

The explicit skip audit is `root-gates-c2001dec-skip-review.md` and its complete
JSON inventory. Among 651 Rust ignored registrations in the aggregate run,
497 had earlier same-target passes, four had earlier passes split by test
stdout, and 137 were shared-source Inspector registrations covered by their
canonical Hub cases. Thirteen were not selected in that root invocation.
The separate fresh run below covers the bounded receiver-only selector.
Ten omitted legacy 3def/29ff original-input cases then passed on clean unchanged
`c2001dec` in 8.855 seconds, through these focused commands in the same environment:

```sh
cargo test --locked -p engram-core --test homewalk_personal_access --test homewalk_personal_manifest_validation --test homewalk_personal_material -- --ignored
cargo test --locked -p engram-hub --test homewalk_personal_app_source_material -- --ignored
```

`legacy-original-completion-c2001dec.json` retains the command/configuration
receipt; its log SHA-256 is
`76db5ea9f3c6d8f27670b4cc42d08dec3c1542f6f7009e06d9639b49b238b684`.
The remaining opt-in checks are explicitly NOT_RUN:

- `pinned_original_example_allows_same_byte_input_path_collision`: requires the
  explicit read-only upstream example, which is not vendored.
- `projected_mcap_is_accepted_by_configured_rerun_cli`: requires
  `ENGRAM_TEST_RERUN_BIN` pointing to official Rerun 0.36.0.
- `tests/persistent_demo.py::PersistentProfileTests.test_real_services_restart_without_replacing_owned_state`:
  its `ENGRAM_PERSISTENT_DEMO_INTEGRATION=1` opt-in was not enabled. The separate
  Homewalk receiver/database restart proofs do not relabel this demo check.

The fresh proof ran the exact selector
`native_startup::source_import::image_teaching::personal::personal_bounded_original_teaching_reopens_after_receiver_restart`
through `bash tests/site-ledger/postgres.sh` in the same locked environment,
with `ENGRAM_MEMORY_CONSUMER_CONTROL` pointing to its private owned directory.
`bounded-fresh-consumer-c2001dec-retry2-config.json` retains the complete command
and explicit original-input paths. Both conversational agents started with
`fork_turns: none`; their prompts contained the object question and fixed public
tools, without the answer, returned IDs, private source or earlier conversation.
Independent invocation journals preserve all four actual tool outputs.

The authorized agent queried by name and returned ID, then retrieved evidence.
Its answer preserved HUMAN attribution, PROPOSED status, zero initial confidence,
unbounded uncertainty and absence of independent observation. The selected MCAP
was 1,098,712 bytes, SHA-256
`c84f80e04bb3c33d5f084278de79ed9c8d85b3ba3f4518e5c2516126d39bb59b`.
Independent parsing matched its one message to the original MCAP, including
channel, sequence, log/publish times and payload hash. Parent review compared
the delivered answer against the complete public outputs before completion.

After evidence and memory revocation, the second fresh agent received only an
HTTP 403, returned no protected teaching facts and created no new evidence file.
The runtime also retained denial after its subsequent cold reopen. The two
parent-validated phases completed at 122.10 and 42.48 seconds inside unchanged
180-second checkpoints. The run finished with one pass and no ignored cases;
log SHA-256 is
`d8822d3fe3b2c0100182ffc8c507ac4069b3d76711ead2902171342f00cd0ed4`.
Its container, volume and temporary context/scope/launcher files were removed.
`fresh-bounded-c2001dec-retry2/outcome.json` indexes the exact prompts, spawn
records, audits, answer reviews, selected bytes, package and cleanup evidence.

The first two fresh attempts remain FAIL: parent launch/review orchestration
missed the fixed completion deadline despite grounded answers. Their revoked
phases were NOT_RUN and no late completion nonce was sent. The successful retry
started each agent before its prompt became ready and used a prepared manual
review recorder. The five reviewed harness files, source and deadlines stayed
unchanged. Earlier failures remain alongside the successful receipt.

The installed private Python 3.12 package in that successful run matched the
advertised clean-source artifacts byte for byte:

| Artifact | Bytes | SHA-256 |
| --- | --- | --- |
| `engram_native_import_client-0.1.0.dev0-py3-none-any.whl` | 190,775 | `48a4cd98b00553c7e9fe75e338949a64469e370b414bd2eadb8cf2da85c39f06` |
| `engram_native_import_client-0.1.0.dev0.tar.gz` | 145,002 | `f0c72fbb9eec934aa1ffc9e0ef64f66398f841bf0ebf25a5f38eb1d7f2a63384` |

Artifacts remain under `sdk-c2001dec/dist/`; embedded provenance identifies the
clean runtime above. The final evidence-only documentation commit does not
replace this tested runtime/package identity. Nothing was uploaded to a registry.

## Acceptance boundary

The bytes are a real producer-authored synthetic fixture. Engram provisioning,
actors and HUMAN assertions are synthetic test inputs; this is not phone capture
or a user teaching. The source uncertainty remains the original unbounded
`18446744073709551615` nanoseconds, never zero. No empirical clock/frame/quality
or model reports were supplied. LOOP-B qualified physical observations and the
Homewalk-owned producer-to-memory acceptance runner remain open. Engram's positive
native/model qualification and qualified-observation read composition also still
require implementation for this source. The evaluator unconditionally emits
`NativeQualificationUnavailable` and `ModelQualificationUnavailable`; supplying
reports alone will not enable LOOP-B. This bounded teaching delivery does not
close that implementation work. Inspector
identity-reader/v1 serves its legacy verified-import identity/teaching path and
retains a separate 64 MiB source limit. It does not compose personal source-import
memory; the bounded journey uses Hub public memory/evidence APIs and the SDK.

The reviewed Homewalk handoff at main
`91e0b91ba069d676f5f817addf5cdaf2f6fdab85`, publication
`3b721be147877b895b996bab50b1954de9785152`, reports a Stop/RoomPlan clock-window
repair and synthetic checks. Its
[published outcome](https://github.com/rohanparmar/Homewalk/blob/3b721be147877b895b996bab50b1954de9785152/reports/engram-stop-finalization/20260915/qualified-quality-summary.json)
marks physical capture after that repair NOT_RUN. The scoped published handoff
establishes no new attended export or matched empirical qualification reports;
it does not replace the explicitly supported 22ba9d8/ba715806 pair.

The producer's reported 26,948 private-backup files are not an inspected completed
inventory. Both its
[producer](https://github.com/rohanparmar/Homewalk/blob/91e0b91ba069d676f5f817addf5cdaf2f6fdab85/apps/ios-capture/HomeWalkCapture/Export/Seal.swift#L15-L33)
and inventory schema still cap original paths at 24,000. If all reported files
are eligible paths, both sides reject that count. A completed exact inventory
and coupled byte/member/tree totals are needed before a coordinated successor;
raising only Engram's limit or adopting the new producer implicitly cannot fix
that mismatch. This assessment did not inspect private capture files.

Independent SHA-delta review found zero documented Standards violations and
zero Spec defects. One low-priority duplication heuristic was retained with an
explicit disposition: tiny private encoders avoid adding a dependency from
archive/tree owners to the material owner or introducing a general module.
The full integrated review found zero documented Standards violations and one
Spec wording issue, which was corrected to identify the selected profile's
limits. Separate reviews of `e8275909...c2001dec` found zero Standards violations
or new heuristics and zero Spec findings. Both axes also cleared the fresh
consumer harness after independent invocation journals and actual parent answer
review replaced permissive completion checks. Runtime results above supply the
execution evidence that those structural reviews could not establish.
