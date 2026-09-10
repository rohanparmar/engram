# Inspector current world-memory consumption

Status: reviewed internal source checkpoint; full fixed-source gates and delivery pending. No merge or full E-07 acceptance claimed.
Fixed base: `08c35b0b7715258440326d4ef991d5b11ed24ac1`.

## Behavior implemented so far

The existing Inspector data owner can consume canonical current, exact recorded-time,
and atomic before/after world reads under a server-installed MemoryRead owner.
Installation fixes the complete scope and expected grant subject; a Model subject
may differ from the database operator. An installation without an owner reports
unavailability. Caller selectors cannot replace the scope or supply authority.

The read buffers its complete response, reopens exact admitted source material,
and checks current authorization before releasing it. The operation deadline
includes waiting for the Inspector owner mutex. Canonical key/input/output byte
accounting is an internal retained-material bound, not a claim about total RAM
or a serialized public response. Missing projections retain their canonical
meaning and do not fabricate observation time or source qualification.

Native candidate imports are reopened under MemoryRead through the existing
source preparation and recheck machinery. All receiver-bound preparation finishes
before the outer consent locks. Historical source grants retain Import/Review
semantics, and all existing Import callers retain preparation followed by recheck.
The read path does not reconcile, normalize or append canonical truth. Existing
consent-access auditing remains distinct from canonical writes.

## Observed focused evidence

Receipts currently live in `/tmp/engram-e07-inspector-current-read-20260910/`.
These are local disposable PostgreSQL fixtures, not captured Homewalk, model,
physics or device qualification. Tests ran with the pinned database image
`sha256:7b03c974aff38e7dfbdb4544b0f07e584d97b26c862fa8eb8285f75154853998`.
The root runner records complete changed-source hashes before and after each
execution; the successful receipts below have identical source snapshots.

| Receipt | Observed result | Meaning |
|---|---|---|
| 03-green-postgres | 1 test passed | Missing projection still needs current MemoryRead; revocation denies it. |
| 14-populated-registry-green | 1 test passed | Actual legacy projection is readable by a current Model subject; revoked access is denied. |
| 18-populated-modes | 2 tests passed | Exact history/diff and half-open world time; subject, operator, secret, privacy and registry substitution refusals. |
| 21-native-owner-green | 1 test passed | Real REVIEW_PENDING native candidate allows missing read with current consent and denies after actual withdrawal. |
| 22-native-import-regression | 1 test passed | Existing native import retains verified stage across retry and reopen. |
| 24-populated-integrity | 1 test passed | Corrupt retained admission receipt leaves canonical replay control readable but denies whole Inspector response; restoration succeeds. |
| 27-native-no-write | 1 existing test strengthened and passed | All engram table rows unchanged around successful and denied native reads, excluding permitted consent-read audit rows. |
| 25-grant-expiry | 1 test passed | Read reaches observed canonical database gate while grant live; actual expiry then forces AccessDenied and discards buffered projection. |
| 32-shared-session | 1 test passed | Two actual retained import revisions share one consent session; combined read completes without deadlock, withdrawal denies both, and canonical/import state remains unchanged. |

The eight distinct Inspector cases above and separate existing Import regression
are not the full task's acceptance. The 27-native-no-write repetition strengthens the existing native case and is not another distinct test. The origin-insertion experiment was removed after its premise was disproved: duplicate admission explicitly preserves absent attribution. Its original fixture failures and later successful read are retained externally; none proves a product safety defect. The pre-existing unattributed duplicate-admission regression covers this behavior. Earlier compilation failures, the populated
AccessDenied and database failures, and the native AccessDenied RED remain in
separate original receipts. The legacy fixture now installs its original exact
schema registry; production does not waive the retained registry hash.

| Recent receipt | Runner seconds | Exact log SHA256 |
|---|---:|---|
| 21-native-owner-green | 22.844 | `fde81fbf3da5a09c6e7cabedaccef3d0233ffb862af7ea471447ff89b111f074` |
| 22-native-import-regression | 34.752 | `2299417b2828d1be4b17e2508818da92ec8fa9fe393ee216066c2ae99b27e4ab` |
| 24-populated-integrity | 5.227 | `c906b30f439988d7bb2e6e7d380d11a6044b160cd7784f8826ce9cc03f3b18e0` |
| 25-grant-expiry | 11.549 | `1c16c58dba4597b078e8f12e61429968d367758994c558343f9c08a9b965311d` |
| 27-native-no-write | 11.104 | `829a4169a9fa47434080c11f63546c8b0ed9b5911c791e0cd3cbd9cc24c15df6` |
| 32-shared-session | 11.323 | `1ce24fade4675bef92c3ea969d72e63bf57e49d0d58161bd30060ccd831c7996` |
| 50-format-inspector-lint-fix | 3.257 | `68d4c7a63dce1c23135e33ae6a7d6615cd7799d1f09c43f34a042b69d721322c` |
| 53-focused-clippy | 8.490 | `006bf5c0b7112eb7616402205d5e2b9cdc9193d8a2005d5d30a2f9ac50e920ba` |

Formatting first stopped on a shared node_modules link that pnpm would not replace noninteractively. The link was removed and this worktree received its own frozen dependencies from the local cache. Original format and subsequent Clippy style failures remain separately retained; fixes do not alter authorization or enable public transport.

## Remaining work and review boundary

Native shared-session preparation, no-canonical-write behavior and in-flight
MemoryRead expiry are observed above.
In-flight native consent withdrawal remains a separate evidence boundary. The focused
native review found historical grant and no-canonical-write source boundaries
preserved; that review does not replace runtime coverage.

Review corrected earlier proposed locking requirements: a canonical RR read
may be a valid snapshot even if Entity state changes later. Direct source
inspection also disproved the claimed duplicate-admission origin writer:
`bind_source` only inserts attribution for a newly Accepted Event, and explicitly
preserves absence on Duplicate. The invalid race experiment and its alternate
fixture are removed; original failed receipts remain preserved. No speculative
origin/Entity locks or duplicate graph traversal have been added.

Final formatting (`just fmt`), canonical manifest generation/verification of
340 files, and focused Hub/Inspector all-targets Clippy passed in receipts
50–53. Both source review axes found no remaining material source defect after
recording the origin-test correction. Repository-wide `just lint`, `just test`,
required persistence checks and durable final evidence delivery remain pending. The earlier integration's
unreproduced Pause Protocol failure remains separately recorded and unresolved;
its diagnostic successes are not a replacement full-gate pass.

This internal view is not the populated HomewalkWorldRead DTO or a public HTTP
route. Observation ownership, exact public wire budgets, qualified native
Claim/Belief effects, public explanation/evidence-open integration and remaining
E-07 product acceptance are still required. Native architecture approval remains
pending. Homewalk is on another laptop; the user authorized local work to
continue, with actual capture/device and cross-repository acceptance deferred.
