# E-05 candidate-free HUMAN image teaching

Status: reviewed runtime `4b4cbbe08185723a411710371544131d6444d16b` passes the
full configured test gate. Draft PR233 remains unmerged; joint acceptance is pending.
Base is the final current-authority delivery
`34203701c8afed327e201e025279df07ed9c499a`, whose tested runtime is
`8d9d6deed3ce427019ab13c311a478a58a0844e9` (draft PR232).
Campaign E-04/C-03/E-05 acceptance remains unchanged; LOOP-A/B are NOT_RUN.

The agreed public seams are a newly signed HUMAN Event, supported source
admission, atomic canonical Entity/alias/Claim effects, authorized memory reads
and original evidence access. The implementation first exercises the canonical
closed payload decoder, then the real configured receiver and public client.

A single explicit HUMAN statement creates or selects both OBJECT_INSTANCE and
PLACE and teaches normal_location. It carries world validity and a present prior,
including zero, without MODEL candidates, AR geometry or forced Belief promotion.
Names never supply canonical IDs. The new immutable effect correlation retains
once-allocated endpoint/alias/Claim IDs; same-command retries cannot create more.

The image binding names a retained source Event/ordinal plus exact original
protobuf, header and pixel hashes and dimensions. The source selector may cover
a stream; the signed HUMAN binding must identify exactly one RGB message within
it. No first/nearest choice or duplicate-match selection is allowed. This extends
the earlier source-reading proposal with explicit hash-based narrowing, so an
original whole-stream source need not be rewritten merely to select one image.
Every original source restriction still applies. Optional image points stay in
native normalized 2D coordinates; they are not EvidenceReference rectangles,
poses, uncertainty values or qualification.

Source maps: `/tmp/engram-image-human-current-owner-seam-dbeb1da.md` and
`/tmp/engram-image-human-loop-research-20260913.md`. Existing source-only native
verification, current consent, evidence normalization, Entity/alias owners and
HUMAN PROPOSED Claim/DERIVED_FROM owners are reused. Read paths must recheck
existing state and permission without repairing missing normalization or catalog
entries. Original Homewalk unresolved confirmations remain supporting provenance;
the new current HUMAN decision is separately authenticated and never inferred.

## Development evidence

These receipts exercise untouched producer 2271 RGB with separately synthetic
current installation/consent and a newly signed synthetic HUMAN statement. They
do not establish participant approval, physical qualification or joint acceptance.

- Closed payload shape went red on `UnsupportedContract`, then passed; four
  hostile wire cases passed. Logs: `/tmp/engram-image-teaching-shape-red.log`
  and the corresponding shape/closed development logs.
- PostgreSQL source admission went red with `AccessDenied`, then passed through
  the canonical signed Event owner with exact retry and revoked Review denial:
  `/tmp/engram-image-teaching-admission-red.log` and `...-green.log` (0.19 s).
- Configured canonical consumption went red with HTTP 403 after original
  `SOURCE_VERIFIED` and HUMAN admission (32.15 s), then passed creating exactly
  OBJECT_INSTANCE + PLACE, two sourced aliases and one HUMAN PROPOSED Claim,
  with identical retry effects and zero Beliefs (95.33 s):
  `/tmp/engram-image-teaching-effects-red-3.log` and `...-green.log`.
  Earlier effect attempts failed on test compilation and MCAP fixture limits;
  those are setup failures, not behavioral red receipts.
- The public name query went red with HTTP 403 after cold Hub restart (12.51 s)
  in `/tmp/engram-image-teaching-name-read-red-2.log`. The earlier attempt used
  an incorrect Memory capability header and is not the behavioral red receipt.
- The new name-read implementation compiles, including tests (5.25 s):
  `/tmp/engram-image-teaching-name-read-build.log`.
- Configured public source admission, consumption, exact retry, cold Hub
  restart without reseeding, and a fresh query using only `red camera` now pass
  in `/tmp/engram-image-teaching-name-read-green.log` (16.84 s). The response preserves
  HUMAN/PROPOSED attribution, a present zero prior, nanosecond world validity,
  exact canonical effect IDs and original image hash.
- Existing canonical Python signing went red on `UNREGISTERED_SCHEMA`, then
  passed the new closed schema without a second hashing/signature implementation
  (0.014 s), including negative zero and nanosecond world validity. Logs:
  `/tmp/engram-image-teaching-python-sign-red-2.log` and `...-green.log`.
  The first attempt omitted PYTHONPATH and is a setup failure only.
- The isolated wheel/sdist/install test went red because `engram.crypto` was
  absent. After packaging the existing signer, closed input modules and exact
  draft integrity profile, it passed in 2.746 s:
  `/tmp/engram-image-teaching-package-sign-green-2.log`. The first green attempt
  lacked offline blake3 wheels. Existing root-locked blake3 1.0.9, cryptography
  50.0.1, cffi 2.1.1 and pycparser 3.0 wheels were downloaded by exact uv.lock URL,
  byte count and SHA verification into the existing temporary wheelhouse.
- Fresh installed SDK name query went red on the missing module (16.04 s), then
  passed through the restarted configured Hub (18.49 s):
  `/tmp/engram-image-teaching-sdk-name-red-2.log` and `...-green.log`.
- Fresh installed SDK signing, HUMAN admission and DUPLICATE reconciliation,
  canonical consumption, exact effect retry, cold restart and name query passed
  in 19.26 s: `/tmp/engram-image-teaching-sdk-author-green-2.log`.
  The first runtime attempt exposed a client Vary-header mismatch: consume uses
  Import only, while source admission uses the existing Import/Review header.
  Only that client expectation changed before the successful rerun.
- Fresh teaching requery plus separately authorized evidence metadata/MCAP
  retrieval passed in 27.68 s:
  `/tmp/engram-image-teaching-sdk-evidence-green.log`. The independent Rust
  inspection finds exactly one matching original RGB message and checks the
  original header and pixel payload hashes. The evidence representation remains
  the existing enforced-selector MCAP, not a newly fabricated whole-file digest.
- Fresh installed reads refuse a missing original with 503 and corruption with
  403, recover after exact restoration, and refuse after public signed current
  participant withdrawal while capabilities remain live. Exact consume retry is
  also denied; canonical DB row inventories remain unchanged by reads. This
  passed in 33.05 s: `/tmp/engram-image-teaching-sdk-refusals.log`. Both original
  source/session uncertainty values remain the explicit uint64 maximum.


- Missing canonical catalog binding is refused with the existing owner 503 and
  no repair; exact restoration restores the same facts, and subsequent public
  withdrawal still denies them. The full refusal journey passed in 33.70 s:
  `/tmp/engram-image-teaching-sdk-no-repair-3.log`. Earlier attempts hit the
  canonical FK (owned corruption setup) and then asserted the wrong status.
  The existing-only catalog owner maps an absent required row to unavailable;
  no production mapping was changed to pass this check.
- Whole HTTP admission/consume/query deadlines went red while real owner locks
  remained occupied (32.54 s). All three now return unavailable at 30 seconds
  without polling their bodies: 30.62 s PASS in
  `/tmp/engram-image-teaching-http-deadline-green.log`.
- Configured startup previously opened listeners for image teaching with an
  unsupported old native profile (27.47 s red). It now rejects before opening
  listeners, preserving old receiving route behavior: 2.11 s PASS in
  `/tmp/engram-image-teaching-startup-profile-green.log`.
- Six Python signing, HTTP client and closed JSON-schema checks passed in
  4.063 s: `/tmp/engram-image-teaching-sdk-contracts.log`. They include negative
  zero, nanosecond validity, original unbounded/absent uncertainty, malformed
  semantics/scope/ordering, duplicate fields, source-evidence mismatch,
  revocation without cached output and bare ambiguous source-admission errors.
  HTTP peer replies are synthetic protocol tests, not receiver acceptance.
- Configured same-name distinct creation, explicit selection of both existing
  endpoints, ordered teaching history and concurrent exact retry passed in
  51.26 s: `/tmp/engram-image-teaching-identity-history.log`. The installed SDK
  retrieves both distinct objects and all three teachings after cold Hub restart.
  Wrong-kind/unknown selected endpoints, wrong dimensions, changed message hash
  and unrelated source Event are refused with no partial canonical effects.
- Actual PostgreSQL process restart, same retained cluster/database, cold Hub,
  installed SDK teaching query and original evidence retrieval passed in 28.31 s:
  `/tmp/engram-image-teaching-database-restart-2.log`. The first attempt proved
  restart but the test dropped the fixture directory with its old DB handles,
  deleting the pinned source-policy file. The test now retains its owned original
  directory while closing connections. No runtime startup fallback was added.

Root formatting passes (`/tmp/engram-image-teaching-fmt-2.log`), workspace
all-target Clippy passes (10.86 s, `/tmp/engram-image-teaching-clippy-4.log`),
and root lint passes (`/tmp/engram-image-teaching-lint-3.log`). All 181 Homewalk
Python tests pass in 69.983 s (`/tmp/engram-image-teaching-python-suite.log`).
The earlier root lint runs caught stale schema metadata (42 versus new 43),
duplicate wire-scanner match arms and source/test style issues; these are fixed.
The final migration/security/snapshot run passes in
`/tmp/engram-image-teaching-database-snapshot-2.log`; its earlier run correctly
caught the missing new table in the exact test privilege matrix. Only the new
table's intended SELECT/INSERT and readonly denial were added to that matrix.

At that development checkpoint, full `just test`, independent Standards/Spec
review and clean fixed-commit SDK qualification were pending. Root lint skips
one opt-in package case (two pass, one skipped), and its bare-Python AppendEvents
check omits YAML parsing because PyYAML is unavailable. Separate complete package
qualification and the full gate's docs-environment OpenAPI check are recorded
below. Joint LOOP-A/B remain NOT_RUN.

## Reproduction and compatibility

All commands run in this task checkout through the repository's pinned tools:

```sh
export ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools
export ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64
export PYTHONDONTWRITEBYTECODE=1
export UV_FIND_LINKS=/tmp/engram-memory-wheelhouse-20260912
export ENGRAM_NATIVE_IMPORT_WHEELHOUSE=/tmp/engram-memory-wheelhouse-20260912
PYTHONPATH=python:gen/python ./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance python3 -m unittest discover -s tests/homewalk_demo
bash tests/homewalk_demo/native_import_postgres.sh native_startup::source_import::image_teaching::original_image_teaching_preserves_same_name_identities_and_explicit_selection_history
bash tests/homewalk_demo/native_import_postgres.sh native_startup::source_import::image_teaching::original_image_teaching_reads_refuse_missing_originals_and_withdrawn_consent
bash tests/homewalk_demo/native_import_postgres.sh native_http::image_teaching_http_deadline_includes_waiting_for_shared_owners
bash tests/homewalk_demo/native_import_postgres.sh native_startup::image_teaching_startup_rejects_unsupported_native_image_profiles
bash tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::original_image_teaching_survives_database_process_restart
bash tests/database_migrations.sh --update-snapshot
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just fmt
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just lint
```

New source payload/HTTP/SDK shapes are additive and unreleased. Previous source
registries and receiving v1–v4 are unchanged. V5 explicitly opts into native
2271d48, image teaching and configured Entity privacy tokens; schema metadata is
43. An old configuration can disable the new routes while retaining immutable
history; do not delete accepted migrations or teaching rows as rollback.

Canonical Protobuf was regenerated into Rust/Python/TypeScript/C++ through the
existing pinned generator. Baseline 0019 descriptor SHA-256 is
`49482d93bcf1bdba8ec577945c4f22ec65d5ace568a083e8fa636bc7dac1b914`;
source SHA-256 is
`5741139143b5241e528555eaec3b559ae6a2e98f68939a1700577248443d0087`.
The C-02 inventory covers 601 source/contract identities. New code and neutral
receiver test authorship are this Engram implementation under the repository's
Apache-2.0 license; original producer provenance and unknown authorship labels
remain untouched. Existing root-locked blake3 1.0.9 and cryptography 50.0.1 now
support the packaged canonical signer. No model weights or private capture
are added. Migration 0043 SHA-256:
`c7837ae4f9547a3b176c8c35ad74bea0a238bab3ceda4dafa77cc3e773ef4847`.

## Initial checkpoint and review corrections

The DCO-signed initial checkpoint `17e08f398b0ae9d85daeda04c74eca0e02f63c22`
is published on draft PR233, stacked on PR232's `34203701c8afed327e201e025279df07ed9c499a`.
The initial clean SDK has source_dirty=false and passed all three offline package
checks in 3.157 s (`/tmp/engram-image-teaching-sdk-qualification-17e08f3.log`).
Its wheel is 179211 bytes, SHA-256
`872cdfe4bd5a39f2054ce6232535370005f831a8fa14102476c2cadb2c0a3f60`;
sdist 137564 bytes, SHA-256
`5391f80c936867cf4c1495676045b030251f2a04ade95e0c773cb490ba47d86a`;
embedded provenance 14504 bytes, SHA-256
`28d60ee54cf694f9127d8060feeb41cc9e62c0b2495d6a6255a3adab3002f447`.
These are initial interface-review pins, not the final adoption tuple.

The first full root test run stopped at `tests/version_contracts.py:245`, whose
expected schema metadata was still 42. The canonical metadata already reports 43;
the test expectation is corrected. Log: `/tmp/engram-image-teaching-test-17e08f3.log`.
No full-test pass is claimed for that run.

Initial independent Standards review reported two findings (consent recheck
ordering and canonical-corruption coverage); Spec reported two (the same consent
ordering and RGB channel/schema binding). Their reports are
`/tmp/engram-image-teaching-standards-17e08f3.md` and
`/tmp/engram-image-teaching-spec-17e08f3.md`. No heuristic smell was reported.

- A real configured query was observed blocked on its Entity row while a newly
  signed current native grant remained valid, then released after its expiry.
  It incorrectly returned 200: 45.78 s red in
  `/tmp/engram-image-teaching-consent-lock-expiry-red.log`. Final current-source/
  consent checks now run again after canonical reads, with all source, consent
  and Entity locks already held. The same regression returns value-free 403:
  45.86 s PASS in `/tmp/engram-image-teaching-consent-lock-expiry-green.log`.
- The installed public refusal journey now also deletes exact normalization,
  changes canonical Claim prior and removes its DERIVED_FROM relation in the
  owned disposable DB. Reads deny without a teaching prefix or repair; complete
  damaged row-hash inventories remain unchanged. Exact administrator restoration
  returns the same facts, and public participant withdrawal still denies them.
  52.57 s PASS in `/tmp/engram-image-teaching-canonical-no-repair.log`.
- An isolated image-boundary regression using the public MCAP indexer/projector
  accepted RGB-shaped bytes on a non-RGB channel: 0.75 s red in
  `/tmp/engram-image-teaching-rgb-channel-red-2.log` (the first run had a fixture
  borrow/type error). Exact topic/schema/encoding checks passed in 1.50 s in
  `/tmp/engram-image-teaching-rgb-channel-green.log`. A separate NOT_APPLICABLE
  header counterexample also went red in 0.38 s before the applicability guard.
  These resealed in-memory containers are explicitly synthetic boundary tests;
  they do not establish successful full native admission of altered originals.

The public interface handoff is recorded on Homewalk PR65 at
https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5652667943 and explicitly
withholds adoption of the initial receiver pin pending these corrections and
the final full gate/review. Joint LOOP-A/B remain NOT_RUN.

Both image-boundary regressions now pass in 1.50 s:
`/tmp/engram-image-teaching-rgb-green-2.log`. The configured original-source
identity/history/concurrent-retry/cold-SDK/evidence journey also passes with the
final guards in 51.41 s:
`/tmp/engram-image-teaching-identity-history-reviewed.log`. Root formatting passes
in `/tmp/engram-image-teaching-fmt-3.log`; final root lint also passes in
`/tmp/engram-image-teaching-lint-4.log`, with workspace/all-target Clippy PASS
in 9.92 s (`/tmp/engram-image-teaching-clippy-5.log`). The final full gate and
independent fixed-commit closure reviews remain pending.

## Final reviewed runtime and full-gate receipt

The corrected DCO-signed runtime is
`4b4cbbe08185723a411710371544131d6444d16b`. Standards and Spec each close with
zero unresolved findings in `/tmp/engram-image-teaching-standards-4b4cbbe.md`
and `/tmp/engram-image-teaching-spec-4b4cbbe.md`. These reviews inspect the fixed
runtime; the following terminal receipt separately establishes the full gate.

The first full run at that pin failed in the existing
`edge_client_applies_committed_pause_and_persists_ack` case with `Protocol` at
`services/hub/tests/edge_sync_local_service.rs:465`:
`/tmp/engram-image-teaching-test-4b4cbbe.log`, exit 1. The unchanged isolated case
passed in 0.92 s, and twenty lost-ack/pause pairs passed all 40 cases, each with
its own fresh database. Logs are `/tmp/engram-image-teaching-sync-pause-repro.log`
and `/tmp/engram-image-teaching-sync-pause-sequence-stress.log`. No sync source
was changed; the intermittent cause remains unproven.

The full unchanged-pin retry **passes, exit 0**, in
`/tmp/engram-image-teaching-test-4b4cbbe-retry.log`, terminal line **76883**
(`Foundation test gate completed.`). It uses the reproduction environment above
plus `RUST_BACKTRACE=1` and the pinned `just test` command. Observed coverage:
181 Homewalk Python tests (70.138 s), all three installed-package cases, six
runtime-login cases, **415 standard PostgreSQL cases plus two actual database
process restarts**, **35 projection-guard cases**, Python/Rust/TypeScript/C++
golden conformance and **256 property cases**. The earlier sync Pause case passes
inside this full retry in 1.00 s. Root fmt/lint pass as recorded above; lint's
one package skip and unavailable bare-Python YAML parsing are not represented
as checks that ran inside lint. The explicit package qualification and full
test's docs-environment OpenAPI execution provide separate coverage.

The full gate also reports one intentional skip in `tests/persistent_demo.py`:
`test_real_services_restart_without_replacing_owned_state` requires the separate
`ENGRAM_PERSISTENT_DEMO_INTEGRATION=1` opt-in, which was unset (log line 368).
That generic persistent-demo integration case was not run by this gate. The two
actual native/image database-process restart cases reported here did run; they
do not convert the separate optional case into a pass.

A subsequent binary/test-pair audit also accounts for all 583 Rust pairs marked
ignored during conformance. Of these, 457 pass in earlier executions in this
same full log. Another 124 Inspector-binary copies remain ignored; their exact
shared native-mapping source passes in the native-import binary. Two independent
optional cases remain unrun: `pinned_original_example_allows_same_byte_input_path_collision`
requires explicit read-only upstream bytes, and
`projected_mcap_is_accepted_by_configured_rerun_cli` requires official Rerun
0.36.0. Exact log references are retained in
`/tmp/engram-image-teaching-gate-ignore-audit-20260913.json`. Shared source
coverage is not a claim that the ignored Inspector copies executed.

The image-teaching database restart in the full retry passes in 32.48 s. It
observes a stopped container and connection refusal, retains database system
identifier `7684983384060051483` and database OID `23460`, and observes postmaster
start change from `2026-09-13 11:40:28.389204+00` to
`2026-09-13 11:40:53.737347+00`. The installed SDK retrieves the retained teaching
and original evidence without reseeding. Only the owned test container and
volume are removed. The older native-client database restart passes separately.

Clean SDK source is the same 4b4cbbe runtime (`source_dirty=false`), built by
`scripts/build_native_import_client.py --output /tmp/engram-image-teaching-sdk-4b4cbbe`.
All three offline package checks pass in 3.069 s in
`/tmp/engram-image-teaching-sdk-qualification-4b4cbbe.log`.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| wheel | 179211 | `3eb003e3032a7815b9d2effbfd455b99f592c7c625f356bf8e06f13ccada3c20` |
| sdist | 137562 | `9d68c96a784f52a10e40a82142dcd380975e4fe2f0424257aab477a92279eda8` |
| embedded provenance | 14504 | `5c817aad7e71026a9a66ce3cc4ccbcf852327b8638ee285672c783671df8a415` |

The corrected candidate handoff is
https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5652754750;
the final handoff attaches this full-gate receipt. The supported tuple remains
original producer2271d4846bd3dd2ddcad544d68ef7118fefadfe2, receiving/v5,
installation/current-authority/v4, current enrollment/attestation/coverage/v2,
operator wrapper/v3, schema43 and descriptor baseline19. No 014/d015 acceptance
is inferred. PR234 separately adds the fresh command wrapper; this runtime's
evidence is the public SDK. Positive observation, identity correction/reversal,
fresh conversational proof and Homewalk-owned joint LOOP-A/B remain unfinished.
Original producer bytes with synthetic receiver/HUMAN authority do not establish
participant approval, actual phone capture or empirical model/metric accuracy.
