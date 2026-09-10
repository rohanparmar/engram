# Inspector current world-memory consumption

Status: verified internal implementation checkpoint; full fixed-source gates passed. Full E-07 product acceptance remains incomplete; no main merge is claimed by this report.
Fixed base: `08c35b0b7715258440326d4ef991d5b11ed24ac1`.
Tested source: `f27579d1d3f0ac7b22aa161f4fbe00f8f95e27a6` (clean before/after both final runtime gates).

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

Receipts are retained in the durable archive below; original working receipts
remain in `/tmp/engram-e07-inspector-current-read-20260910/`.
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
recording the origin-test correction. Repository-wide `just lint`, `just test` and required persistence checks passed
on frozen source `f27579d`; exact results follow. The earlier integration's
unreproduced Pause Protocol failure remains separately recorded and unresolved.
The same case passed in final suite67 (one test,0.92s); this is a new observed
result, not a claimed root cause or fix.

This internal view is not the populated HomewalkWorldRead DTO or a public HTTP
route. Observation ownership, exact public wire budgets, qualified native
Claim/Belief effects, public explanation/evidence-open integration and remaining
E-07 product acceptance are still required. Native architecture approval remains
pending. Homewalk is on another laptop; the user authorized local work to
continue, with actual capture/device and cross-repository acceptance deferred.

## Final fixed-source gates and durable delivery

| Receipt | Exact command | Outcome | Runner seconds | Log SHA256 |
|---|---|---|---:|---|
| 60-full-lint | `./scripts/mise.sh exec -- just lint` | PASS | 84.676 | `6c545239509db57bc7df201b17e26f3a3a4ea2a0b4ddc90cd4bd1638cc96edeb` |
| 61-full-test | `./scripts/mise.sh exec -- just test` | FAIL: ambient database image override rejected by security baseline | 20.740 | `d272a2297fe84d1d285f5c59ecf7c615527dede74a76a61a6c225c56c66f18df` |
| 63-full-test-clean-environment | `./scripts/mise.sh exec -- just test` | FAIL: isolated CI fixture lacked local pinned mise cache | 26.719 | `3603cfbc2a14f86769f5485ec3a95f1e99cf4495d267147858b51654a3be8a31` |
| 66-ci-fixture-local-cache | `./scripts/mise.sh exec -- python3 tests/ci_fixture_branch_selftest.py` | PASS:4 fixture tests after exact cache seed | 14.236 | `1a54dc0f50221f160829334c6caff6cafc1cfad80a4e26e6f64584af91bc0f44` |
| 67-full-test-local-cache | `./scripts/mise.sh exec -- just test` | PASS: full foundation gate, including all8 Inspector cases, projection guards, cross-language conformance and property smoke | 1803.289 | `6fb2b61f9075b28a78d4d235b61893e87f61c1f3b671a66d8cc4e63ea9152cab` |
| 68-persistence-local-cache | `./scripts/mise.sh exec -- just memory-demo-persistence-test` | PASS:7 tests,117.372s test duration | 117.584 | `d818e8efe7d6f264bca3e9249fd3867a529d5a558d60722b190e39583b7fed21` |

Exact cache seed65 retains pinned mise SHA256
`d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`.
No dependency pin, security assertion or product behavior was weakened to fix
those test-environment failures. Both final runtime receipts prove unchanged
clean source at `f27579d`. Upstream protobuf deprecation warnings during the C++
build did not fail conformance; they remain in the full log.

The [185-member evidence archive](../campaigns/persistent-memory/evidence/e07-inspector-current-world-read-20260910.tar.gz)
and [member manifest](../campaigns/persistent-memory/evidence/e07-inspector-current-world-read-20260910.manifest.json)
retain exact logs, snapshots, independent reviews, original failures, source
corrections and merge-path audits. Archive SHA256:
`d714c08fef0e1dd763a49910408905ddc0b15c927cb3d96574e2dbaf7d03d6af`.
All original156 planned members remain byte-identical. The completed archive
contains safe regular files, every extracted member byte/hash verified. Read
`ORIGIN_RETRACTION.md` before the preserved historical invalid origin-race claims.
Local workspace paths and public synthetic material remain disclosed; the bounded
credential scan is not credential certification.

Acceptance disposition: the reviewed internal cumulative source is eligible for
integration on the independently observed final-source full gates. Preserve the
original0d88 Pause Protocol failure as unresolved reliability evidence. Do not
call it repaired or extend these fixture results to public/native/device acceptance.
Source in subsequent delivery commits is unchanged except documentation/evidence;
actual merge commits and tree identity are verified separately at delivery.

No remaining required local gate for this internal slice is skipped. Full E-07
observation/public DTO/evidence-open/qualified-memory acceptance, native architecture
approval and real Homewalk/device/cross-repository qualification remain incomplete.
The separate native-measurement consuming tracer is successor work and is not part
of the tested `f27579d` source or this checkpoint's completion claims.
