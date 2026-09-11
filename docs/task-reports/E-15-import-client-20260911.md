# E-15 native import client — 11 September 2026

## Read first: validated import-client checkpoint

The bounded public import transport/CLI and private package have passed local
implementation gates at `b548fc469de197f498ba47d35a04eb26e32f5aa0`, with exact
receipts and package bytes retained below. [PR216](https://github.com/rohanparmar/engram/pull/216)
records final review and merge disposition. This is the reviewed-import/receipt
subset, not full E-15 or a completed Homewalk bridge. Entries below are preserved
chronological checkpoints; later terminal receipts supersede their pending states.

Status: implementation and focused validation in progress; no delivered client
pin or full E-15 acceptance. Branch `task/E-15-import-client-20260911` starts from
delivered main `16708dc2d02a61b226855c41af44a34f06ff83bc`.
It now incorporates delivered native evidence PR215 at
`93cae63b24162c6d330b9db815beeef9b74a14d1` through integration e8adba0.

## Objective and source of authority

The user assigned continued Engram implementation with parallel agents and
explicitly retained Homewalk bridge ownership on the other laptop. This bounded
Engram-owned import transport/CLI implements the reviewed-import and receipt
retrieval subset of frozen campaign E-15. Full E-15 dependencies E-08/E-09/E-12/
E-14 are not DONE; the user-assigned objective is the AGENTS.md exception, not a
task-graph status change. It does not implement H-12's producer outbox/bridge.

Sources: frozen campaign `DEMO_TASKS.jsonl` E-15/H-12, integrated PRODUCT_SPEC
IP-M01–IP-M08 and R1 completion criteria, original Product Spec SDK/CLI goals,
`api/homewalk-import-v2.openapi.yaml` and v1 failure profile, canonical
`homewalk_ingest.proto`/`homewalk_demo.proto`/`common.proto`, public Hub import
owners and Python closed request/receipt validators. No canonical contract,
scope/authority rule, migration, generated binding or locked decision is changed.

Public seams under test are the Python client over actual loopback HTTP, fresh
CLI stdin/files/stdout, isolated installed package and configured Hub import owner.
The repository contract `specs/homewalk-demo/v1/native-import-client.md` records
scope, ambiguity/reconciliation, credential and transport behavior.

## Current evidence

External source snapshots, exact logs and receipts are in
`/tmp/engram-import-client-20260911`, with transport, failure-validator and packaging
subfolders. Sources are sampled before/after, not continuously observed. Parallel
edits can change the global snapshot even when a narrower selected scope is stable;
retain each receipt's original scope and result.

- CLI01 actual RED: missing module. CLI02 GREEN public help. CLI03 RED unsafe
  argument/file diagnostics; CLI04 GREEN fixed redacted diagnostics. CLI05 RED
  no network behavior; CLI06 GREEN fresh POST/GET processes over recorded synthetic
  HTTP with exact command/key/header and correlated binary receipt.
- CLI07 passed credential size/terminator/non-ASCII refusal, regular-file size and
  FIFO refusal, unknown scope fields, five-second EOF deadline, fixed GET404 and
  malformed POST response diagnostics. No retry occurs. This is a recorded HTTP
  peer, not an actual import owner or real Homewalk producer.
- Canonical failure validator recorded actual missing-export RED followed by
  four tests GREEN and existing v2 receipt regression. It checks closed wire,
  1024-byte ceiling and all canonical reason/code pairs. HTTP correspondence is
  enforced by the transport. Legal three-scalar failures cannot reach 1024 bytes;
  no isolated limit mutation proof is inferred from invalid oversized wire.
- Transport testing includes exact immutable request/receipt, local preflight,
  scope freezing/GET correlation, failure/status correspondence and whole header/
  body deadlines. Earlier network test11 failed because a bound non-listening
  macOS socket timed out. Correct closed-listener fixture12 passed; the failure
  is retained. Valid chunked/close-delimited framing13 RED preceded14 GREEN;
  GET rejecting POST-only failure statuses15 RED preceded16 GREEN.
- Packaging03/04 built valid wheel/sdist but failed isolated offline dependency
  resolution because the pinned uv cache lacked usable protobuf metadata. A
  separately authorized exact lockfile wheel download05 verified its SHA-256;
  no cache metadata or installed package was copied. Packaging06 passed exact
  canonical/license member equality, self-contained sdist rebuild, fresh isolated
  offline installation/imports and installed help. Installed network behavior is
  a separate pending acceptance check.

Actual Hub owner/restart/lost-response acceptance, final source reviews,
manifest, root fmt/lint/test, explicit persistence and delivery archive remain
pending. No full E-15, R1, native qualification, real capture or MinIO gate
completion is claimed.

## Integrated implementation checkpoint

Root08 created this worktree's own frozen offline Python environment and09
installed the frozen offline JavaScript dependencies with lifecycle scripts
disabled. No dependency pin or build policy changed. Root10 formatting passed
with expected edits. Root11 failed because invoking bare mise Python omitted
installed protobuf; root12 used the actual pinned worktree virtual environment
and all20 selected import tests passed in24.435runnerseconds, source unchanged,
log SHA256 `672240aba15d6742f3b2433ebb73405611b38eca500004e8d4dbf8ce5a5a0657`.
The original setup failure remains retained.

Further public-SDK testing found descriptor exhaustion escaped typed diagnostics
because socket creation preceded the exception guard. Actual child-only descriptor
exhaustion26 RED preceded27 GREEN after moving creation into the guarded cleanup.
The public functions now carry argument/result annotations. Typed failure29 RED
preceded30 GREEN: both HTTP400 profiles retain their exact code/reason/retryable
fields through fresh protobuf views. Root CLI13 RED preceded14 GREEN for the same
typed JSON diagnostics. Transport31 passed all12 focused cases in15.546runnerseconds,
source unchanged, SHA256
`71d0615f7ffd9cd10de441ef8140efc95470bdeb7f88186268d77e6dc5b72b99`.

The actual Hub acceptance target is registered in the disposable PostgreSQL
harness. It builds and installs the SDK once into an isolated environment, then
invokes only the installed command in fresh processes outside the checkout with
PYTHONPATH/PYTHONHOME removed. It is prepared, not yet executed. A TCP listener
restart in that test retains the owner object; it is not a receiver/DB process
restart or the cross-repository X-01 journey. Root formatting15 and final delivery
gates provide subsequent evidence; no pending acceptance is silently promoted.

Documentation16 failed MkDocs strict links because the contract resides outside
the published docs tree. Its path is now recorded as repository code notation;
no source file moved and no strict check was weakened. The failed receipt remains.

## Compatibility, security, provenance and rollback

One-shot exact v2 HTTP; v1 wire/digest profiles unchanged. The client cannot accept
unknown request fields or bypass server scope. No database access, producer outbox,
autonomous dispatch, policy/retention changes or model promotion. Error diagnostics
are fixed and receipt viewing conveys no new authorization. Local capability
strings exist in process memory; secure memory erasure is not promised.

Private Python 3.12 package uses standard uv_build0.12.1 and existing pinned
protobuf7.36.1, canonical generated files copied unchanged at build time, and root
LICENSE/NOTICE. No registry publication or new dependency pin. Exact staged source
mapping/hashes and sampled Git state accompany package bytes. Fixtures are
synthetic; no private capture, credential or model weight is included.

Rollback removes the additive SDK/CLI from local installations and consumers.
Preserve original request bytes, keys and retained server receipts; resolve any
ambiguous in-flight imports through the unchanged public owner before replacing
the producer's chosen client. No server migration or authority/data rewrite.

## Actual installed client and configured-owner acceptance

Draft PR216 is pushed at `55db946f6e4fb15d0acbc1fc7e6b4088bed90141`.
Independent Spec review found no substantive issue in the bounded subset.
Standards found no implementation defect and one P3 metadata finding: initial
commit subjects lack the task prefix. The planned final DCO-signed E-15 squash
delivery preserves the pushed review history; the remedy is pending actual merge.

Root18 cloned the completed predecessor's dependency cache using APFS, then
removed every workspace package's compiled artifacts in this new cache. This
retains dependency work while preventing binaries from referring to the previous
checkout through embedded source paths. The original cache is unchanged.
Root19 compiled the actual owner target in28.440seconds, clean/unchanged, log
SHA256 `989eb390c43208be877284a0107f8749d772cb596391b2bee4d27657ac2fe2cd`.

Root20 ran
`env -u ENGRAM_DATABASE_TEST_IMAGE ENGRAM_NATIVE_IMPORT_WHEELHOUSE=/tmp/engram-import-client-20260911/packaging/wheelhouse ./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh native_import_python_cli_reconciles_lost_response_and_current_authority`.
It passed the ordered configured-Hub test in4.73testseconds/11.020runnerseconds,
clean/unchanged55db946, log SHA256
`6f348e1918ba76550e5b30dd399333f63ff874f0160ae22d253630dc61d2641d`.
The installed CLI uses an isolated offline package/venv and fresh processes outside
the checkout. A test-only response failure follows the actual owner's committed
200 receipt; the client reports unknown outcome and sends no implicit retry.
After listener recreation, same-key/exact-byte replay and GET return the exact
retained ReviewPending receipt and unchanged inventories. Changed bytes conflict;
MODEL control, signed native withdrawal for POST and revoked Import grant for GET
refuse. Current authorized GET after native withdrawal can still read the retained
receipt; this metadata is not current source-read authority. Exact canonical and
import inventories remain unchanged across reads/retries/refusals except the
explicit authority/consent mutations. This is synthetic original-source acceptance,
not Homewalk bridge/X-01 or receiver/DB process restart proof.

Root21 lint failed two test-helper rules (one-minute Duration spelling and an
unconsumed owned tuple). The duration is unchanged; refusal helpers now borrow
their results. No check or assertion was waived. Root22 formatting passed on the
unchanged precommit snapshot in4.200seconds. The manifest and final integrated
lint/test/persistence are still required; no broader completion is inferred.

## Delivered prerequisite integration

PR215 merged through an E-07-prefixed DCO-signed squash at
`93cae63b24162c6d330b9db815beeef9b74a14d1`. Its tested source and independent
delivery evidence remain retained on the original branch and in the verified
archive. The import-client branch incorporates it at
`e8adba0eb03b0ad2e79fce79e4a9175cf5657f0d`. Conflicts were limited to the append-only
ledger, manifest generator's independent additions and generated manifest. Both
complete ledger appends were retained, with delivered-main bytes first; all
generator additions were preserved and its canonical function regenerated the
406-file manifest. Non-file contract metadata matched exactly. Manifest, shell
syntax and whitespace checks passed. No protocol, authorization or data semantic
conflict was resolved by choosing one branch's policy. Root integrated gates
remain the next required acceptance evidence.

## Terminal validation and retained package

Integrated candidate `b548fc469de197f498ba47d35a04eb26e32f5aa0` incorporates
delivered main `93cae63b24162c6d330b9db815beeef9b74a14d1`. Integrated fmt23 passed
in 4.117244708 seconds and default lint24 passed in 68.304949125 seconds, both on
clean unchanged candidate source. Lint log SHA256:
`307f1fc36c4420bad1191ff795d180dd8910bab342d753bbe7021cba0589e796`.

Actual configured PostgreSQL/installed-CLI acceptance20 passed one ordered case
in 4.73 test seconds / 11.020415833 runner seconds on clean unchanged
`55db946f6e4fb15d0acbc1fc7e6b4088bed90141`. Log SHA256:
`6f348e1918ba76550e5b30dd399333f63ff874f0160ae22d253630dc61d2641d`.
This receipt is distinct from packaging-only install/help checks and recorded
HTTP fixtures. Candidate integration and later source changes are traced by
Git and the exact source receipts, not silently assigned to this earlier test.

Retained final package07 was built by the canonical builder on clean unchanged
b548fc469, using pinned Python 3.12.13 and uv 0.12.1, in 0.116594125 seconds.
Qualification08 passed in 0.958964750 seconds: 49 canonical source entries,
56 wheel members, exact generated/source/license/provenance bytes, self-contained
sdist rebuilding to identical wheel members, isolated offline installation,
public imports and installed help. Qualification log SHA256:
`02b1da097e683eff841f2050f8f4dc3ac3f968126787685c25f8265080597d7d`.
The retained package directory is
`/tmp/engram-import-client-package-b548fc469-20260911`.

- Wheel SHA256: `855b2f9b05ca8ca6304e9d3552745549b468a5dcee7285820cffc8cdcb511869`.
- Sdist SHA256: `ccf08247be170691439bac9c390e74575ef3f94bc3ae7083d92b6987d66387c8`.
- Source/Git provenance SHA256: `cd413f7fc2e428c8017423f5045b54be00f0cc8e4ba0f4f4a9e261a5581796a8`.

Initial package03/04 offline dependency resolution failed. Authorized download05
retrieved only the original protobuf 7.36.1 wheel declared by uv.lock; its verified
SHA256 is `3cf2ee25d006cee57294a1196ea43b37feb78e0dcd1e8af5c1aeddb777655aca`.
The download URL/hash/size and embedded license remain retained. Installation then
used the external verified wheelhouse offline; no installed-package copying or
handwritten cache metadata was used. Full-run environment records that wheelhouse.

Full25 remains FAIL, 30.341292583 seconds, log SHA256
`0e869e7ca01089ddb65215d7aacc17dcf16217ebaeff2389d2350015ba1e8b24`.
The canonical fixture overrides the shared mise cache and disallows downloads;
its required per-worktree pinned mise executable was missing. Diagnostic26
reproduced failure in 3.575878458 seconds. Exact SHA-verified executable copy27
passed in 0.262918416 seconds; trust28 passed in 4.856721209 seconds; all four
original fixture29 cases passed in 15.497225417 runner seconds. This was an
isolated tool prerequisite repair, not a checker relaxation or full-suite pass.

Full30 remains FAIL, 176.107994834 seconds, log SHA256
`bc77d3363e83f550e8895bd4c534ee0ea8b2b5c336e7ca63ab4aee900228644e`.
Canonical generated-source verification found ten untracked Python bytecode files.
Their recorded mtimes are 14:45:48 UTC, predating full30; their exact creator is
unknown. Diagnostic31 reproduced failure in 0.353748666 seconds. Preservation32
moved the exact bytes outside the checkout and recorded hashes/sizes/timestamps;
the same checker33 passed in 0.419914583 seconds. No tracked generated file,
checker, source, deadline or policy was changed to bypass these failures.

Full34 passed in 2431.255368541 seconds and explicit persistence35 passed
all seven tests with no skips in 89.969787958 runner seconds (89.719 test
seconds). Both ran on clean unchanged b548fc469. All failed attempts remain
retained. Ten early transport/package logs lack complete contemporaneous
structured receipts/source snapshots; zero missing bodies for known path/hash
pairs does not erase those unknown historical versions. Packaging, selected-source,
review and clean-commit receipts retain their original scopes. This bounded client
does not complete the Homewalk bridge, real capture/cold producer journey, positive
native qualification, full E-15/R1 or MinIO acceptance.


Exact terminal commands used the default pinned database image by unsetting the
runner's earlier override:

```sh
env -u ENGRAM_DATABASE_TEST_IMAGE ./scripts/mise.sh exec -- just test
env -u ENGRAM_DATABASE_TEST_IMAGE ./scripts/mise.sh exec -- just memory-demo-persistence-test
```

Both retained the verified offline import-client wheelhouse. Full34 raw log SHA256
is `1cf52c80464f0ddfa91067c8f9226783b244479b3604a48b356104a00dd38c05`;
persistence35 SHA256 is
`b5bdc00417c4fcb02959e8fdfe10c383250380fbf49c19b5528b3f89d1e52bb8`.
The sampled before/after states and Git source identity are exact; equality is
not a claim of continuous filesystem observation.

Full34 passed on clean unchanged b548fc469de197f498ba47d35a04eb26e32f5aa0
in2431.255368541 seconds, raw log SHA256
`1cf52c80464f0ddfa91067c8f9226783b244479b3604a48b356104a00dd38c05`.

Ordinary Cargo runs print524 named ignored declarations. Separately, the full
log records400 targeted PostgreSQL harness selections (365 site-ledger,
35 projection-guard), each with one passed, zero failed and zero ignored.
Do not subtract these counts or infer every ignored declaration was exercised.

The installed-client case
`native_import_python_cli_reconciles_lost_response_and_current_authority`
was selected exactly once (lines3197–3205), with one test passed in4.65 seconds,
zero ignored. Its later ordinary Cargo listing marks the same test ignored
(lines47104–47109); that does not erase the actual acceptance above.

Opt-in package qualification ran via scripts/test.sh:22: all three tests passed
in1.077 seconds (lines215–219), without skips. Build/sdist/offline installation/help
remain distinct from actual installed-client-to-Hub acceptance. The ordinary
persistent-demo block reports seven tests with one skip in0.389 seconds
(lines307–311); its real-services restart test requires explicit opt-in.
Persistence35 is separate evidence and must use its own terminal receipt.

The raw skip index has1110 matching lines including zero-ignore/repeated totals,
database notices, compiler checks and test names; it is not a count of unexecuted
tests. The log reports local Linux ARM64 image evidence rather than a published
multiarch release (line3196). It establishes no hosted-CI, physical-device or
model-hardware qualification. No tests or runtimes ran for this reconciliation.

The retained [validation archive](../campaigns/persistent-memory/evidence/engram-native-import-client-validation-20260911.tar.gz)
and [member manifest](../campaigns/persistent-memory/evidence/engram-native-import-client-validation-20260911.manifest.json)
contain 437 unique regular relative members. Archive size is
2386450 bytes, SHA256
`45891feb042945545016619f05a8bf254daec9c78d781e438a318ff8e06ff2e8`. Every member was read back and compared with its exact
selected source body/hash. All known recorded path/hash references have retained
bodies; the ten raw-only historical limitations remain explicit. The original
bytecode diagnostic artifacts, failure/repair logs, terminal gates, final wheel,
sdist/provenance and raw skip-line index are included. Unrelated next-work audits,
provisional presentation and parent delivery archives are excluded. The bounded
credential-pattern check is not a universal secret audit.

The source bundle includes candidate b548fc469 and declares prerequisites
`93cae63b24162c6d330b9db815beeef9b74a14d1` and
`16708dc2d02a61b226855c41af44a34f06ff83bc`; it is not standalone. The delivered
93cae63 history contains both prerequisites. No final documentation check,
independent delivery review or actual merge is inferred from archive assembly.

## Final independent delivery review

Both axes reviewed clean delivery checkpoint
`2d5588be7c384dd38d6d949dca730368af7251e7`, whose delta from tested b548fc469
contains only four documentation/evidence files. Standards: zero new findings;
Spec: zero new findings. Both independently verified all 437 members, 66
receipt/log pairs, 162 known historical path/hash pairs, final package bytes and
licenses, exact ledger preservation, gates and qualification/skip boundaries.
The reviewers did not author this implementation, package or assembler; their
prior review/planning work is disclosed. The assembler author's separate
self-audit is not treated as independent approval.

Root36 `just docs-check` passed in 3.494606625 seconds on clean unchanged 2d5588b;
log SHA256 `666ea4ace5b23b0a5c784608eb63e57b1eecf7a1a4b014c09db51c848fbafb5d`.
Exact review text, structured hashes and this documentation receipt/log are
retained in the [delivery supplement](../campaigns/persistent-memory/evidence/engram-native-import-client-delivery-20260911.json).
The package count is 56 total ZIP members, including 52 files. Its sdist backend
reformats the template's license-list whitespace without changing TOML semantics;
canonical sources, generated bindings, licenses/provenance and rebuilt wheel
members retain exact bytes. No all-sdist-byte-equality claim is made.

The historical P3 task-prefix finding requires the actual E-15-prefixed,
DCO-signed squash delivery. PR216 records that final transition; these prior
reviews do not assert a merge that had not yet happened. No implementation or
canonical contract changed while retaining this review supplement.
