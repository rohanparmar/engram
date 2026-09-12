# E-05 source-only aa9 import

Status: implemented; focused pure/client and first owner checks pass. New
configured-process/material lifecycle tests, independent review and final root
gates are pending. Base: `82436c62e849cb189fab655db55cb3b3537de35f` (PR225).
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
| Configured source-only receiver/client | Compiles; execution pending |
| Missing/corrupt material and withdrawal | Implemented; execution pending |
| Full fmt / lint / test | Pending |
| Standards / Spec review | Pending |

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
identify these bytes. Final clean source/check receipts will be published on the
working PR. A source-only receipt is not a memory answer or evidence click-through.

Homewalk aa9 archives/report inventory were inspected separately. New app privacy
`fdd3bd558b021478040827699292b9bf734bc37b` and acquisition-clock
`e0744af073337e61b6b3b88d981b11abc350d515` remain distinct producer pins; none of
the synthetic checks here is actual app/fixture receiver acceptance. The source
audit supports retaining a single original multiplexed MCAP with shared selectors,
but complete 15-channel manifest metadata needs an explicit new inventory/profile.
No old profile, recorded clock, uncertainty or independence meaning is widened.

Completion still requires the Homewalk-owned runner's actual producer-to-memory,
cold restart, fresh authorized query and exact evidence journey for both loops.
