# Scoped mission HTTP qualification

Status: **COMPONENT TESTED; partial SW-09/SW-11/SW-12, no G1 or LIVE claim.**
This coordinator-assigned SW-09/SW-11/SW-12 slice follows the
[local API contract](source-v1/INTERFACES.md), the immutable
[campaign tasks](source-v1/TASKS.jsonl), draft30 canonical `swarm.proto` and the
[scoped owner projection](context-qualification.md). It adds an opt-in native
Axum router, without changing the existing inspector binary or its CORS policy.

## Installation and authority

The trusted launcher supplies one exact numeric-loopback origin, immutable
mission/run scope, the existing concrete `MissionStore`, an authenticated native
gateway clock source and at most 16 Supervisor/Worker session bindings. Each
binding fixes actor and generation, has a fresh random 256-bit bearer credential
and an absolute expiry of at most 30 minutes. Only a domain-separated credential
hash is retained. Explicit revocation, expiry and dropping the revoker invalidate
the binding; expiry and revocation also cut requests already waiting on a body.
No HTTP route creates a session, admits a source or approves a policy.

The dedicated listener must bind the configured literal-loopback address.
Host must match exactly. POST requires the exact Origin; GET permits an absent
Origin but checks one if present. Duplicate credentials/Host/Origin, cookies,
role headers and foreign Fetch Metadata are refused. Browser presentation
credentials confer no mission authority. The owner independently checks current
generation, actor, registration, manifest and admitted scope on each operation.
Before either POST mutation, `MissionStore::check_scope` compares all configured
scope fields against the immutable admitted mission definition. It uses the
existing public-role/current-source/manifest checks, returns no projection and
has no context-page budget. A mismatch returns `SCOPE_DENIED` before a gateway
sample, receipt or execution. The mutation then repeats its normal current
authorization within its own write transaction; the read grants no authority.

## Public transport

All routes are under `/v0/swarm/missions/{canonical-UUIDv7}`:

| Method | Suffix                | Canonical request/response                       |
| ------ | --------------------- | ------------------------------------------------ |
| GET    | `context`             | `MissionContextRequest` query / `MissionContext` |
| GET    | `results`             | `MissionResultRequest` query / `MissionResult`   |
| POST   | `assignments:request` | Supervisor `WorkerIntent` / `IntentReceipt`      |
| POST   | `skills:request`      | Worker `WorkerIntent` / `IntentReceipt`          |

GET query keys use canonical descriptor JSON names. The server supplies
`missionId`; a caller cannot override it. Context accepts `afterTaskName`,
`expectedMissionSequence`, `maxTasks` and `maxResponseBytes`. Results accepts
exactly one `idempotencyKey` or `executionId`, plus `afterMissionSequence`,
`maxItems` and `maxResponseBytes`. Bytes use padded standard base64, escaped as
ordinary query values. POST requires `application/json` and an `Idempotency-Key`
equal to the body's original key. It accepts only the operation authorized for
that route; actor, generation, private target, lease and gateway session are
never model inputs. Skill requests sample a fresh authenticated native clock
inside the request, with a one-second timeout and a 250 ms freshness ceiling.

GET returns 200; persisted POST returns 202 with the exact retained receipt.
A retained denial also returns 202, with `receipt.error`, a decision ID and no
execution ID. Receipt persistence is not execution or physical success. Errors
outside a retained receipt use the generated canonical `Error`
with stable code/reason, retryability and fresh UUIDv7 correlation ID. Invalid
input and response-budget refusal return 400, denied scope 403, stale/conflicting
revision or key 409, busy/rate limiting 429 and dependency failure 503. A
response-budget refusal has reason `RESPONSE_BUDGET_TOO_SMALL`. Responses are
bounded `application/json` with Content-Length and private/no-store headers,
without a CORS grant. Malformed HTTP rejected by the HTTP engine can instead
close the connection or return a non-JSON parser error; clients must preserve
the original operation key when delivery is uncertain.

## Descriptor and resource bounds

`prost-reflect` 0.16.5 uses the exact draft30 descriptor, SHA-256
`706d6dbb274ba0ddb3e70d4f7ee4dd66510896a3792667d1dff1784214bfda47`, and
generated Rust messages. No parallel public field models or code generator is
introduced. The [pinned dependency setup](http-codec-setup.md) records its
MIT OR Apache-2.0 license and actual prost 0.14.1 compatibility. The upstream
[ProtoJSON parser](https://github.com/andrewhickman/prost-reflect/blob/2d0e1847a07d2582ae3edf84dbb80f2684961fef/prost-reflect/src/dynamic/serde/de/kind.rs)
accepts several general ProtoJSON coercions. A bounded duplicate-aware pass
therefore validates canonical field names, oneof cardinality and strict scalar
forms before that parser reads the same original bytes. Unknown keys, aliases,
nulls, duplicate keys, numeric uint64, unknown enum values and noncanonical
base64 are refused. Omitted fields retain protobuf presence/default semantics.
Output rejects unknown binary fields, extensions, undeclared enums and
nonfinite values before bounded serialization. Default scalar values are
explicit; absent optional/oneof messages remain absent.

The router limits bodies to 32 KiB, headers to 8 KiB, request targets to 4 KiB,
JSON nesting to 16 and in-flight handlers to eight total/two per session. Each
session admits at most 16 requests per one-second window. Requests have a
five-second total deadline, additionally bounded by session expiry. Context and
results obey the owner's complete protobuf byte budget and separately enforce
the same limit on actual JSON bytes: default 32768, explicit 4096..65536. The
model tools request 8192. No token-count guarantee or silent item truncation is
implied. Value-free refusal telemetry contains code, correlation ID, method,
fixed route label and authenticated role, never bearer/body/database/policy
diagnostics. Accepted canonical history is written only by the owner.

## Evidence and remaining work

The public test seam is actual loopback TCP through Axum and the real mission
owner on an isolated, labelled disposable PostgreSQL container. Original
synthetic policy/mission fixtures are explicitly test setup, not human policy
approval or operative activation. The clock seam fixture produces controlled
session samples; it does not establish a native world or authenticated gateway
integration. The trusted native client and complete runtime composition remain
coordinator-owned acceptance work.

Assignment, skill and result-route red/green receipts, duplicate/coercion
negatives, full-width uint64 handling, current session checks and in-flight
expiry/revocation are retained in
`tests/swarm/mission_api/evidence/review.json.gz` with an adjacent manifest.
Every recorded command output and final source has an integrity hash. Early
receipt directories preserve their original labels even when a label says
"green" but setup or compilation failed; terminal exit status is authoritative.
The first context compile exposed a non-Send owner future. Owner correction
`5ccabcc756abcbf397f984aaa6d5888eb869805a` then passed actual Axum compilation
and TCP reads. Two setup attempts also retained Docker tag-resolution failures. Exact
prior image ID `sha256:c4fc8c38452229ac39bdc2266bcf2fe7ecfab9b784fa368c2f2dd03694f46fcf`
remained available and is used only by this owned narrow harness. No Docker
image/tag mutation or global override was made. Each actual database setup ends
with successful ownership verification and removal of only its own container
and volumes. Failed pre-setup image inspections allocate no database resource.

The initial 21 actual TCP/PostgreSQL cases pass in 5.36 seconds. They include a
3032-byte complete protobuf response that expands to 5200 JSON bytes: an 8192
budget returns the whole item, while 4096 returns the typed budget refusal.
A separate first-item protobuf overflow reaches the owner's same typed error.
An actual TCP client discards an accepted skill response body, then recovers
the original intent/receipt by its original key and retries without a new
execution. A stopped-safety sample yields a persisted denial, not execution.
The gateway timeout, five-second incomplete-body deadline, third concurrent
session request, seventeenth sequential request, absolute expiry and explicit
revocation all have observed failure-path receipts. These are component
measurements, not hardware or throughput benchmarks.

The existing presentation API's 11 tests also pass (0.37 seconds; command 4.914
seconds), including actual TCP/SSE, immutable asset reads and revocation. Narrow
Rust formatting, Python Ruff and Inspector library/mission-test Clippy with
warnings denied pass; the archive also retains each earlier lint failure.
No generated binding was edited, and no dependency or shared lock changed in
this implementation slice. Independent review remains pending at freeze.

## Full-scope review correction

Independent Spec review of `c92cf6e46440ae894684dc3e16783090076d57c5` found that
GET checked the returned full scope, while POST checked only the mission ID.
Valid trusted configuration for the same mission but a different run could
therefore admit a mutation. Two actual TCP regressions reproduced that defect:
assignment returned 202 and advanced sequence 3 to 4; skill returned 202,
advanced sequence 4 to 5 and sampled the clock once. Both retained a receipt.

The owner-backed scope check now refuses both with 403 and
`ERROR_CODE_SCOPE_DENIED`. Independent owner reads confirm the entire mission
snapshot is unchanged, original-key recovery has `found=false`, and no clock
sample occurs. The existing privileged `MissionStore::read` still excludes
workers; the correction reuses the public read authorization helper instead of
widening privileged access or assembling a context page. All five immutable
scope fields are compared. Existing mutations still recheck current authority,
and this precheck depends only on the admitted definition's immutability.

Both new cases pass in 0.35 seconds. All 23 actual TCP/PostgreSQL tests then pass
in 5.33 seconds, including valid Supervisor assignment, valid Worker skill,
original-key recovery, expiry/revocation and response budgets. Rust 2021
formatting, Inspector library/mission-test Clippy and Hub all-target Clippy pass
with warnings denied. All three owned database runs verify ownership and remove
their own container and volumes. Exact red/green/regression command receipts,
source hashes and the unchanged original evidence digests are retained in
`tests/swarm/mission_api/evidence/scope-review.json.gz` and
`tests/swarm/mission_api/evidence/scope-manifest.json`. No canonical wire,
migration, policy, shared lock or dependency changes are part of this correction.

Full root gates, dedicated launcher composition, driver integration, real native
clock evidence, provider execution and G1 remain separate. No provider request,
paid call, external Homewalk operation or operative policy activation occurred.
Rollback removes this opt-in router and revokes its launcher-held sessions;
persisted original intents, receipts and canonical histories remain owned by
the mission store.
