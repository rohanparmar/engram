# E-03 installed client and cold Hub process — 11 September 2026

## Read first: combined receiver and database restart candidate

The corrected installed-client/actual-Hub-process acceptance and the existing
installed-owner regression passed on clean unchanged `12c89c355ff0ecb20c13ff83731f479847937212`.
Delivered prerequisite PR216 is incorporated at `1226be191a0a277f75556ea493723afbaad52d78`.
The separate database-process extension now passed on clean unchanged876a876,
with docs-only successor e867db0 incorporated here. Actual delivered Ruff PR212
at63ad97e is also integrated. Combined final gates, explicit persistence, retained
delivery evidence and merge remain pending. Earlier entries keep their original scope.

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

## Corrected source acceptance and delivered prerequisite

Independent corrected Spec review closed SPEC-01 in source at
`12c89c355ff0ecb20c13ff83731f479847937212`, against the earlier `3130bd6` candidate,
with zero remaining findings. It did not observe runtime acceptance. The separate
corrected Standards review found no new issue and verified terminal lint12:
52.837329458 seconds, clean unchanged `12c89c3`, log SHA256
`f36936d5dcff2f09c205693d07a730a338d22add8b868fbc28bc2ab66f07ebcc`.
The original reviews and their pending states are retained; subsequent receipts
provide their own evidence rather than changing what those reviews observed.

Focused13 then ran the actual installed-client cold case and the existing
installed-owner regression on clean unchanged `12c89c3`:

```sh
env -u ENGRAM_DATABASE_TEST_IMAGE \
  ENGRAM_NATIVE_IMPORT_WHEELHOUSE=/tmp/engram-import-client-20260911/packaging/wheelhouse \
  ./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  native_startup::cold_client::native_installed_client_reconciles_after_receiver_process_restart \
  native_import_python_cli_reconciles_lost_response_and_current_authority
```

Both selections passed one test each, with zero failed or ignored tests, in
26.319566417 runner seconds. Their individual test times were 7.23 and 5.80 seconds.
Log SHA256: `228d86c01a3f49e1c69a5ba224ed73da51c88d2e9d471db9ff6441a402f2799d`.
The cold case proves persisted caller inputs, actual fresh receiving binaries,
committed-response loss/reconciliation, protected pre-import canonical state,
exact retained receipts/effects and current-authority refusals. This remains
synthetic REVIEW_PENDING evidence with the same running database; it does not
prove database/producer restart, Homewalk X-01, positive native qualification or
full E-03/E-15/R1 acceptance.

PR216 was delivered through the E-15-prefixed DCO squash
`1226be191a0a277f75556ea493723afbaad52d78`. Integration preserves its exact report
and complete ledger prefix, followed by the unique 1870-byte cold-client append.
The six merge conflicts arose from the prerequisite's squash history. Its test,
harness, generator and manifest bytes equal the original `b548fc4` prerequisite;
the corrected cold-client source and assertions are therefore preserved exactly.
Canonical regeneration verifies all 408 manifest entries without changing the
previous cold manifest. All 16 conflict-stage bodies, hashes and resolution
identities are retained under `/tmp/engram-native-cold-client-20260911/integration`.

No formatter, linter, tests, Cargo or database runtime ran during integration.
The root agent owns the serialized final integrated gates, remaining regressions,
explicit persistence and delivery review/archive. The draft PR is an intermediate
review checkpoint; no final delivery or broader task completion is claimed.


## Combined database restart and delivered Ruff integration

Fast-forward16 incorporates database restart documentation successor
`e867db035fbe775229c6c132b9de78dc5ae7ea65`, whose code freeze is
`876a8765255a6b6c36bece4b6a61348de7d4456d`. The extension's actual focused55
ran one installed-client/Hub/PostgreSQL restart case successfully with no ignores
in14.525845458 runner seconds. Changed postmaster, identical cluster/database
identity, actual public endpoint refusal while stopped, retained receipt/effects
and current refusals are preserved; both owned disposable resources were removed.
Original50 caught dynamic endpoint reassignment and remains a retained real
failure. Exact details and prior RED/GREEN controls are in the
[database restart report](E-03-native-db-restart-20260911.md). This is synthetic
graceful restart proof, not Homewalk producer/capture or power-loss durability.

Ruff PR212 actually delivered at `63ad97e40d74cbd4971b211ba617a37620c20c6a`,
with exact branch tree and M0-011 DCO squash verified. Integration17 recorded the
sole ledger conflict. Resolution18 preserves the complete delivered Ruff ledger
followed by the exact unique cold/database append after shared1226be1. Original
index stages and deterministic resolution bytes/hashes are retained externally.
Canonical generator19 verified the automatically merged410-entry manifest with
no change; no generated file was hand-edited. The integrated product/test source
remains exactly the database successor's version, with Ruff config/lock exactly
matching delivered main. No runtime, consent, authority or policy semantics were
changed by this merge.

The earlier cold14/15 formatting/lint and receiver13 runtime receipts keep their
own source/tool identities. Final combined formatting, lint, full tests and
explicit persistence follow on one frozen candidate; no standalone cold or
database full-suite result is claimed. Homewalk bridge/outbox remains with the
other laptop, and whole E-03/E-15/IP-M01/R1 acceptance is not inferred.


## Installed status view in the same restart journey

The bounded status follow-up from clean DCO d398adb is integrated before the
first full combined suite. It reads the existing verified receipt GET and
renders canonical phase, exact revision/import ID, direct effect counts and
typed failure fields. The [status report](E-15-import-status-20260911.md) records
its observed Python/package/no-run compile evidence and original failures.
Both restart journeys and the original installed-owner case now compare the
status against the caller-delivered receipt, preserve complete durable inventory
and check revoked Import refusal. Actual combined owner/receiver/database
selectors, final format/lint/full/persistence and delivery remain pending.

Merge28 recorded the sole ledger conflict; resolution29 preserves the entire
cold/storage ledger plus the exact unique status append after shared831a0a7.
Canonical product/test sources are the unchanged d398adb versions; the storage
correction remains exact b856dc2. This combines related installed import progress
and recovery acceptance into one final suite. No Homewalk bridge/outbox, new
endpoint/validator, canonical qualification or whole E-03/E-15/R1 claim is added.
