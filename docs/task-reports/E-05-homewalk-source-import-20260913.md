# E-05 source-only aa9 import

Status: implemented and independently reviewed. Focused pure/client,
configured-process and material lifecycle checks pass; both review axes have zero
unresolved findings. Full fmt, lint and test pass at the tested source pin
`641d4a6093f39629aa179766905bde639c09fbec`.
Base: `82436c62e849cb189fab655db55cb3b3537de35f` (PR225).
The user assigned this bounded vertical integration slice independently of
campaign dependency order. Joint LOOP-A/LOOP-B remain NOT_RUN.

## Change and invariant boundary

Actual HUMAN capture must not fabricate a MODEL candidate or assessment to retain
native evidence. Dedicated `engram.homewalk-source-import/v1` request/receipt
messages bind the complete original aa9 source closure and have their own hash
domains. SOURCE_VERIFIED describes verified original material and current consent
at that attempt. Old semantic receipt fields and phase values are reserved, not
reinterpreted. The original v1/v2 import contracts remain unchanged.

The new public POST/GET `/v1/homewalk/source-imports` uses canonical source
admission, current capabilities/policy, existing permanent-key/session locks and
receipt journal. Additive migration 0040 permits only the new contract and exact
request hash domain; no RLS, write guards, default, receipt phase or scope rule is
weakened. Private shared source resolution separates original evidence from the
unchanged mandatory v2 MODEL/review correlation. Existing material I/O and error
mapping are shared without invoking identity, Claim or qualification effects.

Explicit aa9 material, installation v2 and consent authority v2 preserve the
original fceb paths. Profile identity is derived from the exact admitted outer
Event tuple, not a caller-selected string. Mixed installation/authority pairs
are refused before evidence-reader construction. Consent authority bytes have a
distinct enrollment hash; no old enrollment is migrated or automatically signed.
All original material/privacy/export/consent checks and authentication modes
remain required. Final source, grant, installation time and consent checks remain
inside the transaction, including failed attempts and terminal quarantine retry.

Public Python and installed CLI expose explicit source-submit/source-receipt/
source-status operations. Exact wire, domain hash, scoped response validation,
private capability stdin and outcome-unknown reconciliation are preserved. GET
is historical metadata under current Import authority/policy, not a renewed
evidence access grant. The public native evidence reader still requires v2;
source-only evidence, candidate-free image identity/teaching, participant-consent
operator composition and positive observation/history remain subsequent work.

Canonical generation: new protobuf and draft baseline 0016 (descriptor SHA-256
`88ee16ab623387e47bda1ad4b60a5f5919189a635d6dcae593412eac4b9874e5`); pinned
`just proto` regenerated Rust/Python/C++/TypeScript and generated inventory.
No generated files were hand-edited. New manifest/consent source inventories pin
aa9 with the ten unchanged audited upstream file hashes. No upstream source or
fixture archive is vendored; synthetic variants are labeled as such.

## Observed development evidence

| Check | Observed result |
| --- | --- |
| Rust/Python source request/receipt | RED missing module/functions; GREEN three corpus tests in each language over independently generated 28 request, 8 assertion and 18 receipt vectors |
| Explicit material profile | RED missing entry point; GREEN 11 material tests including original profile, aa9 pair and unchanged whole-material negative corpus |
| Installation/authority profiles | RED missing constructors; GREEN two new profile tests and five original installation tests |
| First actual PostgreSQL owner | PASS 1.33 s; no MODEL/HUMAN payloads or Claims, exact retry/store reopen, cross-version key conflict and revoked GET/POST |
| Python client/CLI | RED missing public method; GREEN 22 combined new/original client and CLI tests, 37.921 s |
| Source/profile schema | PASS five tests, 0.027 s, with explicit docs/conformance dependencies |
| Latest affected all-target Clippy | PASS, 6.73 s, `/tmp/engram-source-import-clippy-7.log` |
| Configured source-only receiver/client | PASS at 4be824e: installed CLI with lost-response retry/cold receiver restart, 15.11 s; legacy/mixed startup refusal, 4.10 s; owner retry/reopen/revocation, 7.18 s |
| Missing/corrupt material and withdrawal | Initial withdrawal failed Conflict after all 11 missing-material retries and corruption/quarantine assertions passed. Corrected synthetic predecessor head; unchanged lifecycle assertions PASS, 8.04 s |
| Current policy before input | RED: 400 instead of 403. GREEN: POST/GET deny before body polling, direct owner denies before malformed key/command, and import/key/receipt inventories remain empty; 0.51 s |
| Full fmt / lint / test | PASS at tested 641d4a6; full test terminated with Foundation test gate completed, including 379 site-ledger and 35 projection-guard cases, four-language conformance and property smoke |
| Standards / Spec review | Both independently closed at 641d4a6 with zero unresolved findings. Earlier P2 policy denial order / omitted documented HTTP 415 and stale inventory hashes are corrected |

Configured-process results are in `/tmp/engram-source-import-affected-4be824e.log`.
The material lifecycle failure was a synthetic-fixture error: selecting the new
authority and re-signing enrollment changes the canonical first journal head,
but the derived withdrawal still named the old head. The aa9 test now derives
its exact predecessor from the new authority, original enrollment wire and new
signature before signing withdrawal. The original fixture and production
conflict guard are unchanged.

The current-policy regression is in
`/tmp/engram-source-import-policy-red-2.log`; its first direct script invocation
did not run because the harness is non-executable and needs `bash`. Review-fix
validation initially did not compile because a sibling v2 HUMAN route still used
the old helper arity. Its explicit v2 selection preserves existing behavior.
Both targeted PostgreSQL cases then passed in
`/tmp/engram-source-import-review-green-2.log` (exit 0). The earlier compile log
is `/tmp/engram-source-import-review-green.log`. No refusal or assertion was
removed. Final preflight uses the existing current-policy/controller owner and
does not issue a reusable authorization permit; transactional rechecks remain.

At clean f1b722d2d90bae265d250191073c03381b865e67, both independent review
axes closed with zero unresolved findings and full lint passed
(`/tmp/engram-source-import-lint-f1b722d.log`). Draft PR226 publishes that
implementation and the clean offline SDK. The first full test invocation
stopped at four CI fixture branches: those explicitly require a worktree-local
cached mise executable. Copying the existing SHA-verified pinned binary into
that ignored cache fixed setup; all four unchanged cases passed in 16.640 s
(`/tmp/engram-source-import-ci-fixture-retry.log`).

The second full run passed 150 of 151 Homewalk Python tests but failed the new
fresh-CLI test because its subprocess inherited no package search path. Its
earlier focused invocation had supplied PYTHONPATH externally. The test now
bootstraps its own canonical source paths and explicitly supplies them to each
fresh subprocess, as the existing CLI tests do. Standalone discovery without
ambient PYTHONPATH passes all three tests
(`/tmp/engram-source-import-cli-environment-green-2.log`); the first isolated
attempt also exposed and corrected the parent test module's missing bootstrap.
Runtime client/package behavior is unchanged. Failed full logs are
`/tmp/engram-source-import-test-f1b722d.log` and
`/tmp/engram-source-import-test-f1b722d-2.log`; the final full gate subsequently
passed at 641d4a6.

Both reviews again closed at 3a004d395b0e0858978145478272d9bdf16259b0, and
full lint passed (`/tmp/engram-source-import-lint-3a004d3.log`). Its full test
run reached database migration validation and found `db/schema.sql` still
described only the two historical import contracts. The canonical snapshot was
regenerated from a fresh disposable PostgreSQL database with
`bash tests/database_migrations.sh --update-snapshot`; the complete migration
suite passed, including snapshot restore/catalog equality and adversarial
RLS/ACL/append-only/atomicity cases
(`/tmp/engram-source-import-schema-snapshot-green.log`, exit 0).
The generated diff contains only migration 0040's contract allowlist entry and
new hash-domain branch. No migration bytes, defaults or refusal rules changed.
The preceding full failure is `/tmp/engram-source-import-test-3a004d3.log`.

Independent reports: `/tmp/engram-source-import-standards-4be824e.md` and
`/tmp/engram-source-import-spec-4be824e.md`. Initial successful gate logs:
`/tmp/engram-source-import-fmt.log` and
`/tmp/engram-source-import-lint-4be824e.log`.

The final full lint and test ran on clean
`641d4a6093f39629aa179766905bde639c09fbec` and both exited 0. Logs:
`/tmp/engram-source-import-lint-641d4a6.log` and
`/tmp/engram-source-import-test-641d4a6.log`. The full test includes 379
site-ledger cases with the owned restart path, 35 separate projection-guard
cases, Python/Rust/TypeScript/C++ golden Event conformance and property smoke.
It ends with `Foundation test gate completed.` No required check was skipped.
The later documentation-only receipt does not relabel the offline SDK: its
embedded clean source remains f1b722d, with wheel SHA-256
`5b2100ba8740f6eb3aa171a08d6bed808da6eb932d37d4ed3234f72f983aa163`.

Logs use `/tmp/engram-source-import-`: `proto.log`, `rust-red.log`,
`rust-green.log`, `python-red.log`, `python-green.log`, `material-red.log`,
`material-green.log`, `profile-red.log`, `profile-green.log`, `owner-red.log`,
`owner-build.log`, `owner-postgres-1.log`, `owner-postgres-2.log`, `client-red.log`,
`client-green.log`, `schema-green.log`, `schema-green-2.log`, `process-build.log`.

The first owner invocation did not run because Docker Desktop reported it could
not start. Its log recorded a virtualization-framework service killed by signal;
no cause was established. A scoped Desktop restart restored the daemon, and the
unchanged owner test then passed. No data reset/prune or foreign-resource cleanup
occurred. Initial schema invocation lacked jsonschema; rerun with the repository's
locked docs/conformance groups passed. This is setup evidence, not a product fix.

Clippy caught oversized futures after source extraction; boxing the transaction-
local retained-source value reduced inline size and preserved every assertion.
Other enforced formatting/import/test-shape issues were corrected. No lint or
security threshold was raised. Frozen pnpm setup completed with scripts ignored;
it changed no lockfile or build policy.

The first review-fix formatting invocation lacked `clang-format` after the
PostgreSQL harness selected only the CI dependency group. Rerunning `just fmt`
inside the locked CI/docs/conformance environment passed; no formatter version
changed. Logs: `/tmp/engram-source-import-review-fmt.log` and
`/tmp/engram-source-import-review-fmt-2.log`. The Homewalk inventory was regenerated
after formatting (`/tmp/engram-source-import-review-manifest.log`).

```sh
ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools \
ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64 \
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python:gen/python:tests/homewalk_demo \
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance \
python -m unittest -v test_source_import test_native_profiles_schema
```

## Consumer and joint acceptance

The executable contract remains the existing shared
`specs/homewalk-demo/v1/native-import-client.md#homewalk-memory-loop`,
with linked OpenAPI/protobuf/startup and Python package instructions. Source and
wheel hashes must be pinned together; the private package version alone does not
identify these bytes. The working PR publishes the tested 641d4a6 source and
separately pinned f1b722d SDK. A source-only receipt is not a memory answer or
evidence click-through.

Homewalk aa9 archives/report inventory were inspected separately. New app privacy
`fdd3bd558b021478040827699292b9bf734bc37b` and acquisition-clock
`e0744af073337e61b6b3b88d981b11abc350d515` remain distinct producer pins; none of
the synthetic checks here is actual app/fixture receiver acceptance. The source
audit supports retaining a single original multiplexed MCAP with shared selectors,
but complete 15-channel manifest metadata needs an explicit new inventory/profile.
No old profile, recorded clock, uncertainty or independence meaning is widened.

Completion still requires the Homewalk-owned runner's actual producer-to-memory,
cold restart, fresh authorized query and exact evidence journey for both loops.
