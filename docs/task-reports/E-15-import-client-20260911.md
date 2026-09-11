# E-15 native import client — 11 September 2026

Status: implementation and focused validation in progress; no delivered client
pin or full E-15 acceptance. Branch `task/E-15-import-client-20260911` starts from
delivered main `16708dc2d02a61b226855c41af44a34f06ff83bc`.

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
