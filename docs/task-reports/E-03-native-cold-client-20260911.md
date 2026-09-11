# E-03 installed client and cold Hub process — 11 September 2026

Status: acceptance implementation in progress; no runtime result or delivery is
claimed. Branch `task/E-03-native-cold-client-20260911` starts from import-client
candidate `b548fc469de197f498ba47d35a04eb26e32f5aa0`. Its prerequisite PR216 must
complete its own delivery before this follow-up is integrated into main.

## Objective and authority

The user assigned continued Engram implementation and retained Homewalk bridge
ownership on the other laptop. This bounded Engram acceptance slice composes
existing public operations; it neither implements the producer bridge/outbox nor
marks a campaign task DONE. The frozen campaign E-03 requires exact retry after
restart and one logical effect set; E-15 requires a supported public client.
IP-M01 and A03 motivate this narrower local proof. Full E-03, E-15, A04 and X-01
retain their separate dependencies and acceptance obligations.

Sources are the frozen `docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`
E-03/E-15/H-12/X-01 records, its acceptance matrix, integrated product IP-M01,
`api/homewalk-import-v2.openapi.yaml`, canonical import/receipt protobuf and
validators, and `specs/homewalk-demo/v1/local-receiving.md` plus
`specs/homewalk-demo/v1/native-import-client.md`. Existing source-policy, current
consent, server-owned scope and authorization contracts remain unchanged.

## Existing proof and missing composition

The delivered `native_startup_process_preserves_review_pending_across_restart`
test already kills and relaunches the actual `engram-hub-local` binary, then
repeats exact imports through a direct HTTP client. PR216 separately exercises
the isolated installed Python CLI against an actual configured Hub owner, loses
a committed response, and recreates only its TCP listener. Neither result alone
proves their installed-client/fresh-binary composition.

The agreed public seams are the installed CLI's bounded stdin/files/stdout and
the actual local Hub binary's public v2 HTTP routes. The planned case retains
exact caller command, expected scope, permanent key and receipt; launches fresh
CLI processes; kills and recreates the Hub binary without fixture reseeding;
and checks exact receipt/effect preservation and current-authority refusals.
Any response-loss injection belongs only to the external test transport, after
an actual committed owner response. It must not change production admission.

## Validation and evidence

Runtime validation is NOT_RUN while the prerequisite's full suite owns the
shared database lease. Test helper reuse must preserve the earlier acceptance
case's assertions and order. No failing result is invented to label coverage of
existing correct behavior as a production bug fix. A real observed defect, if
found, requires a narrow reproduction before changing production code.

Required follow-up is the focused actual-process/installed-client case and the
existing affected owner/startup cases, repository formatting/lint/tests, applicable
explicit persistence, source/command/hash evidence and independent Standards/Spec
review. Root owns runtime serialization, harness registration, manifest generation,
this report and the engineering ledger. Exact preparation notes are external at
`/tmp/engram-native-cold-client-20260911`.

## Limits, compatibility and rollback

Synthetic source fixtures and REVIEW_PENDING receipts do not prove real Homewalk
capture, positive native semantics, completed memory or a cold producer journey.
The database remains the same running instance unless a separately owned harness
actually restarts it; database process restart is otherwise NOT_RUN. No policy,
consent/retention rule, generated binding, protocol release, model promotion or
physical dispatch is changed. The other laptop retains Homewalk task ownership.

This slice adds acceptance coverage and shared test support. Rollback removes
that additive coverage/support while preserving existing tests and public
operations; it performs no data migration or history rewrite.

## Prepared source and compilation

The shared installed-client helper now serves both the earlier configured-owner
case and the new binary-restart case. The previous acceptance body remains
byte-identical to the prerequisite. The new exact harness selector is
`native_startup::cold_client::native_installed_client_reconciles_after_receiver_process_restart`.
It is registered in the disposable PostgreSQL harness; the canonical generator
now includes the two new support/test files in its 408-file manifest.

Root01 verified and copied the already-installed pinned mise executable to this
worktree's local cache. Root02/03 created independent frozen offline Python and
JavaScript environments. Root04 cloned the terminal predecessor's dependency
cache, then removed every workspace package's compiled artifacts from the new
copy to prevent embedded paths from pointing at an older checkout. The original
cache was not modified. No dependency pin changed.

Formatting05 passed in 7.709 seconds with expected source formatting changes;
manifest06 regenerated the canonical file identities. Root07 ran
`./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_native_import --test homewalk_import_client_postgres --no-run`
and compiled both targets in 39.074 runner seconds, with the precommit source
snapshot unchanged. Log SHA-256:
`e94968cd9af88c8c9c44547452d768b4e9165acdf31053ff42ae6adf606e714b`.
This is compilation evidence only. Actual installed-client/Hub acceptance,
repository lint/tests, explicit persistence and delivery remain pending.

## Independent source review and canonical baseline correction

Signed candidate `3130bd6ff0fa5253a3c4e501cec3c7a1f00b4fe9` passed root09
`just lint` in 117.720525375 seconds on clean unchanged source; log SHA256
`61131d91aa8cc976e4ed70c4e37f5c1fec2235d29620c26a1839098d1190e402`.
Independent Standards review found no distinct defect and verified the original
acceptance-body preservation, all 408 manifest hashes and nine receipt/log pairs.
Independent Spec review found P2 SPEC-01: a post-import-only inventory could
normalize forbidden canonical writes made by the first REVIEW_PENDING import.
This was an acceptance coverage gap, not an observed production defect.

The correction captures complete row hashes before launching the first receiving
process. After its first committed receipt, Claim, Belief, entity/identity and
Homewalk identity/mapping tables must match that pre-dispatch baseline exactly.
The separate complete post-import inventory still proves retry/restart and
current-authority refusal preservation. No production behavior or original
acceptance body changes. Root10 formatting passed in 5.958339916 seconds with
expected formatting edits; root11 regenerated the canonical 408-file manifest.
Corrected source review and actual runtime acceptance remain pending.
