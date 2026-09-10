# Recovered baseline: final integrated evidence

Status: **bounded baseline gates PASS; product and campaign acceptance remain partial**.
Exact tested clean commit: `6c407c70be1c3549083e841e559d5c75e5ab3ced`.

The recovered Homewalk/native prerequisite baseline now has terminal successful
formatting, lint, full-test and persistence receipts at one unchanged clean
source revision. This additive documentation successor retains those results;
it does not claim that runtime tests were rerun at the documentation commit.

| Exact command, through `./scripts/mise.sh exec --` | Result | Elapsed seconds |
| --- | --- | ---: |
| `just fmt` | PASS, exit 0 | 3.193 |
| `just lint` | PASS, exit 0 | 413.607 |
| `just test` | PASS, exit 0 | 5,212.488 |
| `just memory-demo-persistence-test` | PASS, exit 0; all 7 cases | 134.226 |

The persistence test body reports seven cases in 133.973 seconds; 134.226 seconds
is the enclosing command receipt. Each receipt records clean `6c407c7` before
and after, exact commands, environment, output length and SHA-256. Packaging
independently matched all four retained logs to their receipts.

## Durable evidence and review chain

The [72-member archive](../campaigns/persistent-memory/evidence/recovered-baseline-6c407c7-gates-20260910.tar.gz)
retains successful gate logs/JSON, runner and environment notes, failed and
interrupted attempts, original and incremental independent Spec/Standards
reviews, final readiness audit and final Standards integration-delta review.
The [manifest](../campaigns/persistent-memory/evidence/recovered-baseline-6c407c7-gates-20260910.manifest.json)
records safe regular-file member names, lengths and hashes. Archive SHA-256:
`7fc3f499489fcacb2e3e9d54d0de6a8284cc779fd100372c2b214b91c00ec9d7`.

The review chain covers `8488338..a7d5353`, the schema-39/C-02 correction through
`1e1902c`, and the final integration/formatting/source-link delta through `6c407c7`.
It records no confirmed blocking implementation findings in that bounded scope.
Historical reviewer statements that integrated gates were pending are preserved;
the new terminal receipts discharge that delivery condition only. Earlier
source-checker reviews remain in their existing versioned archive, referenced
by archive/member hashes rather than duplicating it. Review does not establish
full product acceptance or waive branch rules.

## Recovery history and skipped boundaries

The archive preserves the original `a7d5353` environment-cache failure, its
local-cache retry, the later stale schema assertion and dependent consumer
manifest failures, the `9e93795` strict-documentation link failure, and the
intentionally interrupted first `6c407c7` test attempt. None counts as PASS.
The final test runner uses the documented exact `ENGRAM_BUILD_GIT_SHA`, clean
flag and actual commit timestamp to avoid repeated build-identity recompiles;
no assertion, isolation requirement or source behavior was weakened.

The ordinary full-test invocation of `tests/persistent_demo.py` reports one
Docker integration skip because its explicit opt-in is absent. The separate
persistence command enables that opt-in and passes all seven cases. Default
Rust ignored declarations, expected negative-fixture errors and tool platform
lock entries remain visible in the full log; this receipt does not relabel
individual unexecuted scenarios as tested. Hardware, live models, actual physics,
Homewalk consumer adoption and real-site deployment are not established by
these software gates.

## Compatibility, authority and remaining work

The baseline contains the reviewed additive migrations 0037–0039, schema
metadata 39, scoped native startup/mapping and MODEL/HUMAN PROPOSED Claim work,
projection refusal/revocation guards and the source-review prerequisite CLI.
This delivery changes none of those bytes, contracts or generated bindings.
Earlier reports remain historical snapshots; this report supplies their final
combined-gate evidence without rewriting their failure records.

The NP-GOV-01 snapshot on this branch remains 31 reviewed plans of 2,513 files;
the later 139-file source-review evidence is a separate delivery on PR 186.
Neither count is product implementation progress. Homewalk, device/model and
full campaign acceptance remain pending. The optional native-runtime RFC is
Draft/Pending, the runtime remains disabled, and no new locked architecture,
consent/retention policy, model promotion or physical effect is approved here.
No third-party weights or private capture payloads are bundled.

## Documentation successor validation

Packaging verified every archive member against its input bytes and the
existing-review reference closure. The non-documentation Git-tree inventory
is retained to prove exact equivalence to tested `6c407c7`. Narrow strict docs,
link checks and successor-equivalence receipts are retained externally in
`engram-recovered-baseline-delivery-20260910`. Runtime gates are not repeated for
this bounded additive documentation/evidence successor. PR promotion and merge
remain coordinator-owned.

Observed successor checks: links PASS; strict MkDocs build PASS in 1.61 seconds;
whitespace PASS; non-documentation equivalence PASS. Only this results paragraph
was added after those checks.
