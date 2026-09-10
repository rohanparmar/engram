# Reviewed local slices: combined integration

Status: **integration candidate; combined gates pending**. Base main is
`b26c0c16c6a53e6982ec86f7a50441f0afe595d4` (merged PR183). This is a
maintainer-assigned integration objective, not completion of a canonical NP task.

## Included work

| PR | Reviewed input tip | Scope and existing bounded evidence |
| --- | --- | --- |
| 184 | `ed205e358e0eda541a936234de749c696a4d05a9` | OTel authenticated replay snapshots and bounded process/owned-container cleanup;43 security tests and actual400-module two-architecture generated replay passed. |
| 187 | `0cf2f10556306f7cc4e19c6ce40c66f601068053` | Maintainer-signed Hyper1.11.1 update;24 affected Edge/Inspector/gRPC/mTLS/PostgreSQL tests passed. |
| 188 | `fd9eccc229c58844d12c2aeb6fcfc2acdacdaf6e` | Current native identity report with full evidence traversal, ordered NEW/SAME reads and current-owner checks;37 new tests plus native NEW and HUMAN Claim compatibility cases passed (39 distinct). |
| 185 | `7a58c879003b323ce73d328b5a2598c8be8d48a0` | Scoped native architecture proposal only; RFC remains Draft/Pending. |
| 186 | `2b8f74f9a70a1593ab6b0e010660ad1a186fd52b` | Source-review evidence expands to139/2,513 files;2,374 remain. This is source review, not implementation percentage. |

Existing input reports and archives retain their original revision, command,
failures, qualification boundaries and independent reviews. Their narrow passes
are not substituted for the combined integration gate.

## Conflict resolution and source identity

All five manual conflicts were append-only engineering-ledger suffixes. Each
resolution preserved the complete current ledger and the exact incoming suffix
from its common ancestor. No entries were discarded or rewritten. The
[resolution archive](../campaigns/native-runtime/evidence/reviewed-slices-integration-20260910.tar.gz)
and [manifest](../campaigns/native-runtime/evidence/reviewed-slices-integration-20260910.manifest.json)
retain six byte-verified receipts, including composed-source equivalence.

At the merge checkpoint, all13 OTel,3 Hyper and27 E05 changed non-documentation paths matched their reviewed
input versions exactly. The RFC/census inputs change documentation only. The
C-02 manifest was regenerated from the combined canonical sources and verified
at331 members, preserving both the Hyper Cargo.lock hash and E05 coverage.
All integration merge commits carry DCO sign-off.

The first combined formatter exited0 but changed three Python files and the
128-review JSON manifest, so the runner stopped before lint/test rather than
certifying a changing tree. The three Python ASTs and manifest JSON values are
identical before/after; the original128 manifest bytes remain in the139 archive.
C-02 was regenerated to bind the formatted generator bytes. This formatting-only
successor is frozen separately for the complete gates. Original formatter output,
patch and structural-equivalence receipt remain in the external integration
receipts; no successful test or replay is relabeled as a new execution.

## Required combined verification

The coordinator will freeze the final candidate and retain exact clean revision,
command/environment, terminal exit, log hashes and before/after identity for
`just fmt`, `just lint`, `just test` and `just memory-demo-persistence-test`.
The full registered gate includes the new E05 cases, compatibility cases and
Hyper service tests. Separate independent integration Spec and Standards reviews
will assess composition, not repeat every unchanged author review.

The unchanged OTel authoritative replay is already bound to its reviewed runtime
bytes and is not repeated merely for ledger or documentation composition. Its
success does not qualify deployable images, aggregate security/legal scans or
full M0-011 completion. Any new implementation failure requires a real fix and
appropriate new evidence; observation timeouts do not justify restarting a live run.

The formatted candidate passed the unchanged-source formatter gate, then lint
correctly rejected its missing shared-shell input (SC1091/SC2154). The existing
lint array now explicitly includes the shared identity-case list and its E05
caller. The exact expanded ShellCheck surface passed in1.908s without suppressing
warnings. The original failure and focused correction are retained externally;
full lint/test/persistence remain pending at the corrected source revision.

The next full lint invocation reached Rust Clippy and reported seven production
style diagnostics. Imports, a similar local name, two needless borrows and an
explicit enum match are corrected. Two long transaction methods retain
function-local line-count allowances with specific atomicity/provenance reasons,
matching existing canonical Entity/Claim owners. No SQL, await, lock, branch or
transaction order changes. The failed clean-source receipt and correction patch
are retained; focused Clippy and complete gates run on a newly frozen successor.

The focused Clippy successor cleared the production diagnostics, then reported
15 diagnostics in five identity test files. Ten large future calls now use
`Box::pin`; two locals have clearer names; three ordered provenance fixture
builders have function-local line-count allowances with concrete reasons.
Assertions, SQL and concurrency scheduling remain unchanged. Rust formatting
and the 331-member C-02 regeneration passed; the original failed receipt and
exact patch are retained. Complete successor gates remain pending.

## Compatibility, safety and remaining acceptance

No new protocol, migration, generated binding, policy or model promotion is
introduced by conflict resolution. Native/model qualification remains unavailable;
current identity does not grant Claim, Belief, Authority or physical-dispatch
permission. Existing consent audit tickets remain required. The approved HUMAN
Claim path remains NEW-only. Corrupt existing normalization is an error; genuine
missing normalization remains UNKNOWN after all other selections are checked.

The native architecture proposal remains unaccepted and disabled. Publishing
its text does not approve locked decisions or public transport contracts.
Homewalk on the other laptop, real captures, actual model/physics/device profiles,
cross-repository acceptance and the full product/native task scope remain open.
No private captures, third-party weights or device actions are introduced.

Main promotion waits for the exact combined gates and review evidence. Original
branches and prior artifacts remain preserved.
