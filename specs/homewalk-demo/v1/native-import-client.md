# Private local verified-import client

This additive Python client implements the existing
[v2 import HTTP contract](../../../api/homewalk-import-v2.openapi.yaml).
It is an unreleased E-15 subset, not a new wire version or the Homewalk bridge.
The generated protobuf messages and existing closed request/receipt validators
remain canonical. Server owners derive scope and identity and recheck authority.

## Native identity review consumption (implementation candidate)

The configured native writer accepts an already admitted, separately signed
`HomewalkReviewReceipt` at
`POST /v2/homewalk/imports/{import_id}/identity-reviews/{review_event_id}`.
Send current `X-Engram-Import-Capability`,
`X-Engram-Homewalk-Contract: engram.homewalk-identity/v1`, and an empty body.
The [v2 transport contract](../../../api/homewalk-import-v2.openapi.yaml)
defines its canonical UUIDs, deadlines and typed failures. Successful responses
are the existing binary `HomewalkEntityMapping`, with no-store and the same
contract header. No caller supplies newly allocated canonical IDs.

The current consuming path corrects one mistaken original SAME mapping to
UNRESOLVED or another known OBJECT from the retained MODEL distribution.
The new HUMAN review names the original review in
`supersedes_review_event_id`, retains its candidate/source binding and signs
the exact original MCAP evidence reference in its Event envelope. The receiver
reopens the original admission registry, source policy, bytes and consent,
holds the correction author's current REVIEW and controller IMPORT grants,
and appends a canonical Split, new hypothesis/resolution and signed mapping
effect. A corrected SAME also appends the new merge to the reviewed target.
The observed Entity and immutable original import receipt remain intact.

Repeat the same import/review IDs after an uncertain POST outcome. A fresh
authorized retry returns the same mapping effects. The canonical identity
workflow exposes both the compensated old hypothesis and the new case. The
native identity report returns UNRESOLVED or the corrected current target with
its new canonical hypothesis, HUMAN resolution and merge IDs. A later canonical
reversal withdraws current identity; an exact retry still returns the immutable
correction receipt without reapplying its merge. Read and
evidence permissions remain separate; a previous response grants neither.

The Python candidate exposes
`engram.homewalk_identity_client.consume_native_identity_review`:

```python
corrected = consume_native_identity_review(
    api_base,
    import_capability,
    import_id,
    review_event_id,
    review_receipt_wire,
    previous_mapping_wire=previous_mapping_wire,
)
mapping = corrected.mapping
```

`review_receipt_wire` is the already signed review's `HomewalkReviewReceipt`
payload, and `previous_mapping_wire` is the original import's returned
`HomewalkEntityMapping`. They are local expectations; the POST remains empty.
The client checks the returned producer, candidate, observed Entity, source IDs,
review, alternatives, decision and predecessor mapping. It returns immutable
`original_wire` with a fresh typed `.mapping` view, uses the existing loopback
transport and 35-second maximum deadline, and never retries automatically.
An `ImportClientError` with `outcome_unknown=True` requires reconciliation with
the same IDs and expectations. A later call always checks current authorization.
These projection/body decoders never reserialize retained signed Events.

The SAME-to-UNRESOLVED implementation has receiver-owner, HTTP, installed SDK,
committed-response-loss, actual receiver/database restart and current-authority
PostgreSQL proof; the
[task report](../../../docs/task-reports/E-05-homewalk-identity-correction-20260914.md)
retains exact source/run identities. Its native-review source and SDK pin is
`38f92e58bb6f909eccc9ab1a1cdcc9f7221f510f`, published in
[PR245](https://github.com/rohanparmar/engram/pull/245) with terminal full-root
evidence and both independent reviews. This pin does not establish positive
physical-observation qualification or Homewalk-owned joint acceptance. The
personal image-teaching correction operations below remain separately versioned.

The additive corrected-SAME candidate is on
`task/E-05-homewalk-identity-same-20260915`, based on `9ade08b8`.
Its [task report](../../../docs/task-reports/E-05-homewalk-identity-same-20260915.md)
records thirteen PostgreSQL correction regressions and an installed SDK journey
with committed-response loss, actual receiver/database restart and HUMAN REVIEW
revocation. Root gates, independent reviews and an immutable successor package
pin remain pending. The older `38f92e58` package does not implement corrected SAME.
Further correction cycles and complete hostile-history acceptance remain open.

## HUMAN image teaching client

`engram.homewalk_image_teaching_client` exposes these separately selected local
receiving/v5 operations. The common `ImportClientError`, loopback-only transport,
bounded framing, current credentials and 35-second maximum deadline apply.

- `admit_image_teaching(api_base, review_capability, signed_event_wire,
  expected_scope, *, timeout_seconds=35.0)` sends the exact new HUMAN Event to
  `/v1/homewalk/human-image-teaching-assertions`. It returns an
  `ImageTeachingReceipt` with `original_json` and a fresh `.report` dictionary;
  ACCEPTED/DUPLICATE is source admission, with no canonical teaching effects.
- `consume_image_teaching(api_base, import_capability, source_import_id,
  assertion_event_id, *, timeout_seconds=35.0)` atomically creates/selects the
  canonical OBJECT_INSTANCE and PLACE and stores the HUMAN PROPOSED Claim.
  TEACHING_STORED returns exact once-allocated IDs. An uncertain POST outcome is
  reconciled using the same immutable import/Event pair, with no replacement IDs.
- `query_image_teachings(api_base, memory_capability, expected_scope, *,
  object_name=None, object_id=None, timeout_seconds=35.0)` requires exactly one
  query selector. It returns `ImageTeachingRead.original_json` and a fresh
  `.report`. Exact names preserve multiple canonical objects and every bounded
  teaching; callers must resolve ambiguity explicitly. The SDK checks the closed
  response, scope, attribution, identity membership, ordered record/world times,
  confidence bits, original clock fields and evidence-path correlation.
- `read_image_teaching_evidence(api_base, memory_capability, evidence_capability,
  expected_scope, object_id, assertion_event_id, *, timeout_seconds=35.0)` first
  requeries the teaching, then calls the existing fresh source-evidence metadata
  and MCAP reads. One total deadline covers all three requests. It returns
  `ImageTeachingEvidence.teaching` and `.source` (the existing `SourceEvidence`).
  Exact original frame hashes/coordinates must match one metadata message;
  `.source.mcap_bytes` contains the original messages allowed by the enforced
  source selector. The consumer owns media decoding. No prior response or cached
  metadata is accepted as authorization, and failures return no teaching prefix.

New HUMAN payload bytes use the generated `HomewalkHumanImageTeaching` message
and `engram.homewalk_image_teaching.decode_human_image_teaching`. The existing
`engram.crypto.admit_event_wire`, `SigningKeyRecord`, `KeyValidity` and `sign`
implement the canonical Event integrity profile; do not implement another hash
or signature encoder. `sign(admit_event_wire(unsigned_wire), signing_key).wire`
returns the exact complete source bytes to retain and retry. The caller must
supply its legitimately enrolled HUMAN key, timestamps and explicit endpoint
decisions. Source-policy authentication remains the receiver's responsibility.
No sample production key, automatic key enrollment or canonical-ID fabrication is
provided. Original unresolved producer confirmations stay original; this is a
newly authenticated HUMAN assertion over their exact supporting image.

The [HTTP contract](../../../api/homewalk-image-teaching-v1.openapi.yaml) and
[closed JSON receipts](../../../config/schema/homewalk-image-teaching-v1.schema.json)
define correlations and failure framing. Source-admission failures have empty
bodies; consumption/query failures use canonical `HomewalkFailure`. The client
keeps their status and uncertain POST outcome without exposing remote text.
Source admission uses the existing Import/Review Vary header, consumption Import,
and query Memory. All responses are no-store. A successful read is a point-in-time
authorized fact set, not permission for later reuse or evidence of current
physical location. Fresh conversational consumers must call these operations
again and propagate denial/unavailability without falling back to old summaries.

### Fresh memory tool command

The same private distribution installs `engram-memory query` and
`engram-memory evidence`. These one-shot commands call the public SDK above;
they add no server route, protocol, model, retrieval store or summary cache.

```sh
engram-memory query --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --object-name 'camera' \
  < /absolute/private/memory-capability.json
engram-memory evidence --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --object-id RETURNED_OBJECT_UUID \
  --assertion RETURNED_ASSERTION_EVENT_UUID \
  --output /absolute/private/new-teaching.mcap \
  < /absolute/private/read-capabilities.json
```

`query` takes exactly one `--object-name` or `--object-id`. Its stdin is a closed
JSON object with only `memory_capability`. Its stdout is the exact validated
query JSON plus a newline: all matching identities, attributed teachings,
record/world times and exact evidence references. It does not select a winning
identity or usual location. An authorized empty result remains an empty result.

`evidence` takes the returned canonical object and assertion IDs. Stdin contains
only `memory_capability` and `evidence_capability`, as for `engram-evidence`.
It freshly queries the teaching, reads metadata, then reads the selected MCAP
within one total 35-second SDK deadline. Only after all checks succeed does it
atomically publish a new mode-0600 file and print the selected canonical teaching
item JSON plus a newline. The item conforms to the existing response schema's
`$defs/item`; its image hashes and original coordinates identify the exact
frame inside the enforced-selector MCAP. No new receipt or qualification is
invented. Existing paths, including dangling symlinks, are refused. A later stdout
failure reports OUTPUT_UNAVAILABLE and does not delete an already published file.

Both commands accept at most 1024 stdin bytes within five seconds. Credentials
are supplied by the trusted tool runner, never by model arguments, prompts or
logs. The runner fixes the loopback API and canonical Scope file, supplies only
the operation's current credentials, starts a fresh process with bounded output
and a 45-second process limit, and exposes these model-selected arguments:

| Operation | Model input | Successful tool output |
| --- | --- | --- |
| `query` | Exact object name xor previously returned object ID | Existing complete query JSON |
| `evidence` | Previously returned object ID and assertion Event ID | Existing teaching item JSON and the runner-owned new MCAP artifact |

Exit 0 means this read completed; exit 1 is a typed SDK/output error; exit 2 is
invalid command/input. Errors use the existing value-free `{"error":{...}}`
stderr representation; denied or unavailable reads emit no teaching prefix or
new evidence file. A nonzero result must remain a failed tool call, even if an
earlier call succeeded. Each new answer and evidence opening requires fresh
authorized calls; retained outputs are historical read results, not current
permission. On denial, the consumer excludes earlier protected facts from new
derived context and reports the failure instead of answering from chat memory.

A fresh conversational run starts without a previous conversation/continuation,
answer-bearing prompt, prior tool output or alternate retrieval store. It may
answer that a HUMAN taught a PROPOSED normal_location, cite the returned Claim
and assertion IDs, and open the exact evidence through `evidence`. It must keep
multiple matching objects explicit and report qualified observations unavailable
for this slice. The deterministic receiver tests precede any conversational run;
an installed command test alone does not prove fresh-agent or joint acceptance.

#### Explicit receiver-side conversational checkpoint

The existing configured image-history case accepts the optional
`ENGRAM_MEMORY_CONSUMER_CONTROL` environment variable, an absolute, empty,
operator-owned local mode-0700 directory. Run only
`native_startup::source_import::image_teaching::original_image_teaching_preserves_same_name_identities_and_explicit_selection_history`
through `tests/site-ledger/postgres.sh` with the normal pinned test environment.
Without this variable the case remains automated and opens no consumer host.
This is a receiver-side verification hook; Homewalk still owns the joint runner.

After deterministic installed queries and exact MCAP checks against a cold Hub,
the case writes `authorized-ready.json`. The trusted runner reads its Python
and launcher paths and starts an empty conversation. Give that consumer only
its question and these fixed invocations:

```text
PYTHON -I LAUNCHER query OBJECT_NAME
PYTHON -I LAUNCHER query-id RETURNED_OBJECT_UUID
PYTHON -I LAUNCHER evidence RETURNED_OBJECT_UUID RETURNED_ASSERTION_EVENT_UUID
```

`tests/homewalk_demo/fresh_memory_tool.py` fixes API, Scope, installed command,
private credentials, the explicit source contract and new evidence output paths.
The trusted launcher records `source_contract: "PARTICIPANT"` in its private
context for this case. Missing or unknown selections fail before a public call;
the model cannot supply the profile or choose an error-recovery fallback.
Query output remains the
existing JSON; successful evidence output contains `teaching` (the existing
selected item) and `evidence_file` (the private completed MCAP). The consumer
must treat host output loss as a failed call; an MCAP already published by the
successful child read remains a historical artifact. The consumer
must use only these calls, with no fixture, private context or direct database
reads. This instruction-bound test is not an adversarial filesystem sandbox.

The runner retains the exact empty prompt, new conversation identity, tool
calls/results and attributed answer separately. It then writes the exact ready
file's `completion_nonce` bytes, without a newline, to the regular file
`authorized-done`. Ready JSON is published atomically. Completion reads are
nonblocking/no-follow and limited to the nonce length plus one; a matching
incomplete write waits within the phase deadline. Other bytes or special files
fail the checkpoint. The
case rechecks a public read, performs the public participant withdrawal and
verifies query/evidence denial with no new artifact. At `withdrawn-ready.json`,
start another empty conversation with no previous protected outputs or summary.
Its fresh query must expose denial; complete `withdrawn-done` with that phase's
nonce. Each phase has a three-minute deadline. Only this explicit conversational
run issues ten-minute synthetic read capabilities; the automated cases retain
their five-minute grants. Before the first phase, the case requires enough
remaining validity for both full phases plus ten seconds, and the same read
capabilities must remain unexpired through the denial proof. Production grant
limits, public call deadlines and current authorization checks are unchanged.
Missing completion
fails the test; a completion file alone never proves that a model ran.

The fixture removes its private context, Scope and launcher when the hook ends;
the owned Hub/database harness performs its normal cleanup. Completed authorized
evidence and redacted run records remain in the private control directory for
inspection. They are historical artifacts, not permission for later reuse.
Report this synthetic-authority receiver/model proof separately from actual
participant approval, physical capture, empirical qualification and joint
LOOP-A/B acceptance.

## Public Python operations

`engram.homewalk_client.reconcile_verified_import(api_base, capability,
idempotency_key, command_bytes, expected_scope, *, timeout_seconds=35.0)` performs
one POST to `/v2/homewalk/imports`. `get_verified_import(api_base, capability,
import_id, command_bytes, expected_scope, *, timeout_seconds=35.0)` performs one
GET to `/v2/homewalk/imports/{import_id}`. Both require the exact original v2
binary command and a valid local expected `Scope`; that expectation cannot set
the receiver's scope. Inputs are validated before network dispatch and the scope
is frozen for response correlation.

The return is `VerifiedImportReceipt`: immutable `original_wire` bytes and a fresh
protobuf `.receipt` view on each access. A caller-constructed wrapper is not a
validation attestation. Only a successful operation establishes that the returned
wire passed canonical receipt validation against that request/scope and, for GET,
the exact requested import ID. Receipt digests, package identities and staged
effects are checked by the existing v2 validator. HTTP 200 can still be pending;
callers must inspect its phase. No canonical Belief or source qualification is
inferred from transport success.

The private local deployment accepts only HTTP origins on `127.0.0.1`, `[::1]`
or `localhost`; localhost connects numerically to IPv4 loopback. No DNS, proxy
environment, URL credentials, paths, queries, fragments, redirect following or
automatic decompression is used. Timeout must be finite and positive, at most
35 seconds. One monotonic deadline covers connection, request, headers and body,
including trickled data. Receipts are bounded to 1 MiB and failures to 1024 bytes.
HTTP framing must be unambiguous; valid bounded Content-Length, chunked and
close-delimited bodies are supported. No connection is reused after a request.

`ImportClientError` exposes fixed `code`, `outcome_unknown` and optional HTTP
`status`, never remote text, capability, command bytes, paths or private source
details. Its optional `.failure` is a fresh protobuf view of the exact validated
reason/code/retryable payload, preserving the distinct HTTP400 profiles. Local
errors have no remote failure. Caller-constructed exceptions are not validation
attestations. Valid remote failure protobufs must match the route's HTTP status,
reason/code and retryable profile. A GET `NOT_VISIBLE`/404 deliberately cannot
distinguish absent, hidden and other-version imports. It is not proof of absence.
GET does not advance stages. Errors after a dispatched POST can leave the outcome
unknown; a timed-out or lost response may follow a committed import. The caller
must retain the same permanent key and exact command bytes for reconciliation.
No automatic retry, durable outbox or producer state machine is supplied here.

## Fresh shell process

After installing the private [package](../../../sdk/python/native-import/README.md):

```sh
engram-import submit --api http://127.0.0.1:8080 \
  --command verified-request.pb --scope expected-scope.pb --key permanent-import-key
engram-import receipt --api http://127.0.0.1:8080 \
  --command verified-request.pb --scope expected-scope.pb --import IMPORT_UUID
```

Provide the capability through stdin, with EOF within five seconds. The CLI
accepts 32–256 visible ASCII bytes and optionally one LF or CRLF terminator;
it rejects extra bytes or additional lines. Capabilities are never argv options,
environment variables or URL fields. Use a secret manager or protected pipe;
do not paste a capability into shell history. Immutable regular binary command
and scope files are bounded to 1 MiB each; FIFOs and other special files refuse.
Expected scope is canonical protobuf, not JSON. Accepted command bytes are sent
unchanged. This stdin/file implementation targets the repository's local POSIX
runtime; Windows qualification is not supplied.

`submit` and `receipt` success writes only the validated binary receipt to stdout and exits zero.
Input/file parsing errors exit two with fixed `INVALID_INPUT` JSON on stderr.
Transport errors exit one with `{"error":{"code":"…","outcome_unknown":false}}`
and optional `status` and `failure` (numeric `code`/`reason`, boolean `retryable`);
no exception text is printed. Library preflight rejection
uses `INVALID_ARGUMENT`. If stdout cannot deliver a POST receipt, the CLI reports
`OUTPUT_UNAVAILABLE` with unknown outcome. It never retries implicitly.

## Delivery and limitations

Tests separate recorded synthetic HTTP interoperability, packaging/isolated
installation and the actual configured Hub owner over TCP. Required repository
gates, exact revision evidence and independent review determine delivery status;
see the [task report](../../../docs/task-reports/E-15-import-client-20260911.md).
Homewalk bridge/outbox, real capture qualification, broader E-15 query/compile,
episodes and execution operations remain separate work. Retrieval never grants
Authority. No protocol release, locked policy change, model promotion or physical
dispatch is included. Rollback removes the additive client/package; retain server
imports, exact producer commands/keys and receipts for reconciliation.

## Implementation provenance

Repository-owned Apache-2.0 code reuses the canonical Python validators and
unchanged generated bindings. No external transport/backend implementation is
copied. Standard-library connection and raw stream composition preserves socket
ownership and applies the whole-request deadline; see pinned
[CPython 3.12.13 HTTP source](https://github.com/python/cpython/blob/v3.12.13/Lib/http/client.py)
and [socket source](https://github.com/python/cpython/blob/v3.12.13/Lib/socket.py).
Packaging stages exact canonical bytes into an ordinary source project and invokes
the pinned standard [uv 0.12.1 build backend](https://github.com/astral-sh/uv/blob/0.12.1/docs/concepts/build-backend.md).
Actual build/install receipts record resolved artifact hashes separately.


## Readable retained status

`engram-import status` takes the same `--api`, `--command`, `--scope`, `--import`
and bounded capability stdin as `receipt`. It performs exactly the existing
verified receipt GET. Success writes one UTF-8 JSON object and newline: `import_id`
is canonical UUID text; `phase` is the canonical generated HomewalkImportPhase
name; `receipt_revision` is a decimal string preserving uint64 precision; `counts`
contains the direct lengths of `accepted_event_ids`, `verified_evidence_ids`,
`entity_mappings`, `claim_ids`, and `projection_receipt_ids`; `failure` is null or
numeric accepted `code`/`reason` plus boolean `retryable`. No other receipt fields
or arbitrary failure/source text are rendered. Zero counts are retained.

This view is produced only after the existing request/scope/import/closed-profile
validation. UNSPECIFIED0 or unknown phase values remain invalid; no UNKNOWN phase
is invented. REVIEW_PENDING and counts do not establish qualified memory or
MemoryRead permission. The view has no timestamps, progress percentage, inferred
lineage or qualification. It never advances an import, polls, retries or resubmits.
Failure diagnostics and output-error behavior remain the existing read-only CLI
contract; output failure has outcome_unknown=false. `submit` and `receipt`
continue to write the exact original binary receipt unchanged.

<a id="homewalk-memory-loop"></a>

## Shared producer-to-memory integration — 12 September 2026

This is the Engram-owned LOOP-A/LOOP-B integration and acceptance entry point.
Homewalk owns its producer, bridge/outbox and cross-repository runner. The user
assigned this objective independently of unfinished campaign dependencies;
their acceptance, security and qualification requirements remain binding.

Initial inspected receiver/client source: `4c434a67f26f92a29d45c78b87ab7e7f858ea780`.
The interface changes below belong to PR222; use the immutable source pin in its
consumer handoff when adopting them, not the initial inspected baseline.
Packages: private `engram-native-import-client==0.1.0.dev0` and
`@engram/native-source@0.1.0-dev.0`. Pin source and actual built artifact hashes;
the earlier tested wheel belongs to `ef74630`, not a rebuild of this baseline.
Use the [Python install instructions](../../../sdk/python/native-import/README.md)
and [Node public calls](../../../sdk/typescript/native-source/README.md).

Acknowledged Homewalk handoff source:
`f4dee5cd8d2053c0528912c9fec2c833402e7d98`, including its integration and
acquisition/clock notes. This is a coordination pin, not a tested producer
combination. The installed native profile still requires Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810` and
`homewalk-fceb11b-native-verification/v1`. Never relabel a later build as that
revision. Homewalk must return its adopted build/profile and valid manifest/MCAP
fixture from its actual sealer; physical capture/accuracy need separate evidence.

The additive aa9 assertion receiver now recognizes Homewalk producer
`aa9aad6a476f25ed869e459bd1fc2b495bc46d0f` under the exact pair
`engram.homewalk-source-verification/v2` /
`homewalk-aa9aad6-native-verification/v1`, with outer schema version
`homewalk-source-verification-aa9aad6-v1`. See the explicit v2 selection in
[local receiving](local-receiving.md#explicit-aa9-source-assertion-profile).
The old native import's fceb selection is unchanged. The separate source-only
owner below now verifies aa9 material without MODEL candidates. Its receipt
does not create identities or teaching. Do not fabricate candidates or relabel
unsigned app exports as the aa9 HMAC fixture profile.

Acknowledged fixture report correction:
`560e71420cc109f22b4e8f6d38cd5580535b1288` (95/95 inventory SHA-256 and Git blob
identities independently verified; both archives unchanged). Separate app
checkpoint `f474e5ce922d31e04517fc6d333ed396c44d91fa` retains application source
`4ae7a87481256d6c2b7da13213a6b68211b6b952`. These are distinct provenance pins;
the inventory check is not native/device execution or receiver acceptance.

### Existing startup and prerequisites

An Engram operator must provision canonical PostgreSQL migrations, tenant/site/
actors, exact installed source policy, registered keys, separate app and
consent-receiver logins, Import/Review/MemoryRead grants, and independent consent
authority/journal. Startup creates none of these. The public
[`engram-homewalk-operator`](local-operator.md) supplies explicit scope/actor
registration, append-once local source-policy installation, private-file
capability issuance and current revocation. Its
[consent commands](local-operator.md#original-consent-sources-and-signed-journal-commands)
also admit original signed consent sources and submit enrollment, cumulative
append, manifest binding and terminal suspension through the existing journal.
Separate database credentials, native artifacts and legitimate signed participant
consent inputs require their owners. The administrative
[`provision-runtime-logins` command](local-operator.md#runtime-credentials), after
canonical migration 0042, creates and verifies one exact private-audited app/
receiver credential pair in a dedicated local cluster. Its closed wrapper pins
the existing administrative DSN and both desired runtime DSNs. It grants no scope,
source policy, participant consent or memory capability. Homewalk must not
provision through SQL or fabricate canonical object/place identities.

The private operator environment supplies required Hub settings
`ENGRAM_HUB_LOCAL_DATABASE_URL`, `ENGRAM_HUB_LOCAL_GRPC_BIND`,
`ENGRAM_HUB_LOCAL_HTTP_BIND`, `ENGRAM_HUB_LOCAL_TENANT_ID`,
`ENGRAM_HUB_LOCAL_SITE_ID`, `ENGRAM_HUB_LOCAL_PRINCIPAL_ID`,
`ENGRAM_HUB_LOCAL_ROBOT_ID`, `ENGRAM_HUB_LOCAL_ROBOT_BOOT_ID`,
`ENGRAM_HUB_LOCAL_PURPOSE`, plus the pinned source/receiving/policy files and
MCAP catalog in [local receiving](local-receiving.md). Legacy sync IDs are
operator-provisioned service context, not producer-selected object/place IDs.
Use literal loopback binds, for example HTTP 127.0.0.1:8080 and gRPC :8082.
With that environment already loaded:

```sh
./scripts/mise.sh exec -- cargo build --locked -p engram-hub -p engram-inspector-api --bins
./scripts/mise.sh exec -- cargo run --locked -p engram-hub --bin engram-hub-local
```

In another process configure the distinct Inspector scope, capabilities and
keyless reader pins in [native startup](native-identity-explanation.md#local-startup).
The runner owns the private SQLite path/evidence root:

```sh
./scripts/mise.sh exec -- cargo run --locked -p engram-inspector-api -- \
  --listen 127.0.0.1:8766 --database /absolute/private/inspector.sqlite \
  --evidence-root /absolute/private/evidence
curl --fail --silent http://127.0.0.1:8766/healthz
```

Inspector health is process readiness. Use an authorized receipt GET to verify
Hub receiving; this baseline has no dedicated native health route. SIGINT gives
the owned Hub graceful shutdown; retain handles and wait for termination. Never
stop shared databases or delete retained data as part of a client restart.

### Public operations in this integration slice

| Operation | Public surface | Implemented behavior / remaining gap |
| --- | --- | --- |
| Runtime credentials | `engram-homewalk-operator provision-runtime-logins --file ABSOLUTE_PRIVATE_JSON --sha256 EXACT` | Schema 42, direct local administrator, two exact audited service logins, actual password authentication and exact retry; no trust bootstrap |
| Consent operator | `engram-homewalk-operator consent-admit-source`, `consent-enroll`, `consent-append`, `consent-bind-manifest`, `consent-suspend` | Explicit original signed inputs and receiver-only journal; COMMITTED records a head, never present-use permission; no automatic trust bootstrap |
| Source admission | POST `/v2/homewalk/sources`, `/v2/homewalk/reviews`; `engram.homewalk-source-admission/v2` | Exact signed Events, nine-entry registry, separate current Import/Review grants |
| aa9 source assertion | POST `/v1/homewalk/source-verifications/aa9aad6`; `engram.homewalk-aa9-source-admission/v1` | Explicit BRIDGE Import selection; exact signed source retention/retry, no native import or semantic effect |
| Source-only import | POST `/v1/homewalk/source-imports`, GET `/v1/homewalk/source-imports/{import_id}`; `engram.homewalk-source-import/v1` | Explicit aa9 original-material verification, persistent SOURCE_VERIFIED receipt and exact-key retry; no MODEL/review inputs or semantic effects |
| Source-only selected evidence | GET `/v1/homewalk/source-imports/{import_id}/evidence/{event_id}/{reference_ordinal}` and `/mcap`; `engram.homewalk-source-evidence/v1` | Fresh current MemoryRead AND EvidenceRead; all original material/consent rechecked; exact selected messages in a derived MCAP; `engram-evidence` and Python client |
| Import/reconcile | POST `/v2/homewalk/imports`, GET `/v2/homewalk/imports/{import_id}`; `engram.homewalk-import/v2` | Original-byte verification, persistent receipt, exact-key replay; startup stops at REVIEW_PENDING |
| HUMAN assertion | POST `/v1/homewalk/human-teaching-assertions`; `engram.homewalk-human-teaching-admission/v1` | Opt-in signed Event admission; no Claim creation on this route |
| HUMAN Claim append/read | POST on Hub, GET on Inspector at `/v1/homewalk/imports/{import_id}/human-teachings/{assertion_event_id}` | Existing canonical HUMAN owner; actual retained PROPOSED Claim, exact prior/times/evidence; see [transport contract](native-human-source-claims.md#public-append-and-current-read) |
| Identity review | GET `/v1/identity-hypotheses/{id}`, POST `/v1/identity-hypotheses/{id}:review`, POST `/v1/entity-merges/{id}:reverse` | Independent canonical review authority; [explicit native writer startup](native-reviewed-mapping.md#configured-local-writer) implemented; imported PLACE mapping remains missing |
| Identity selection | GET `/v1/homewalk/imports/{import_id}/identity` | Current mappings or explicit unresolved/unavailable status; no inferred Entity-to-import association |
| Measurements | GET `/v1/homewalk/imports/{import_id}/measurements` | Source times, null uncertainty and qualification reasons; no qualified observation record |
| Evidence | GET `/v1/homewalk/imports/{import_id}/evidence/{event_id}/{reference_ordinal}` | Separate current memory/evidence capabilities; exact native metadata, raw media retrieval missing |
| Fresh consumer | `engram-source teaching --api … --import … --assertion …` | New process queries canonical teaching every time; capability on stdin; no answer/cache store |
| Observation/history | Existing canonical Claim/world owners | Qualified native observations and joint object history query remain missing |

The initial handoff accidentally included `/events/` in the evidence path; the
correct existing public route is shown above. No server route changed for that
correction. The teaching GET returns `evidence_path` coordinates for that route.
Both object and place must ultimately come from legitimate identity mappings;
this slice still requires an already canonical PLACE and cannot establish LOOP-A.

Exact schemas/errors live in the linked OpenAPI/protobuf contracts and generated
bindings; reuse their current validators. Retain original signed Event bytes.
Persist exact command/key, expected Scope, source/build/package identities and
correlated import/receipt hashes. After a lost POST response, reconcile the same
command/key; a not-visible GET is not proof of absence. REVIEW_PENDING is not
COMPLETE. Semantic work needs its real state; PROPOSED HUMAN teaching is not a
qualified observation or a verified Belief.

### Source-only import without MODEL input

Use the separately versioned
[source-only OpenAPI](../../../api/homewalk-source-import-v1.openapi.yaml) and
generated `HomewalkSourceImportRequest` / `HomewalkSourceImportReceipt` in
`proto/engram/v1/homewalk_source_import.proto`. The fixed source and built wheel
hash in the working PR handoff identify the supported package; the private
distribution version alone is insufficient.

The request has eight required fields: exact contract; opaque source session;
whole archive SHA-256; whole manifest-member SHA-256 (not its self-hash); sorted
unique UUIDv7 source Event IDs; sorted signed Event/member ordinal selections;
positive imported revision; and the admitted aa9 or app verification Event ID. The IDs
must equal the exact union of all ten document sources, selected member sources
and that assertion. The assertion's members must equal the selected list. An
assertion cannot double as its own evidence source. No MODEL, candidate,
assessment or HUMAN review is fabricated to satisfy an older request shape.

The owner requires installed aa9 descriptor v2 and consent authority v2, both
explicitly selected under receiving v2; see [startup profiles](local-receiving.md#source-only-aa9-native-receiving).
It reuses exact retained source-policy/schema/integrity receipts, all original
archive/tree/manifest/privacy/export checks, before/after-I/O consent and final
transaction checks. A successful retry reopens material and checks current use.
The original fceb constructor, registries, opaque artifact requirements and
native authentication modes retain their exact meanings.

The [explicit app profile](local-receiving.md#explicit-unsigned-app-source-profile)
uses the same public source-import and selected-evidence operations with its
separately installed v3 descriptor/consent authority. Python
`decode_app_source_import_verification` performs the exact app assertion/request
correlation; the original aa9 decoder remains closed to its prior pair.
Material verification preserves unsigned native status and checks the complete
retained inventory/MCAP/control closure. A SOURCE_VERIFIED receipt still has no
Entity, HUMAN Claim, qualified observation or Belief effect.

The [explicit 2271d48 profile](local-receiving.md#explicit-2271d48-app-source)
uses the same source-only operations with v4 installation/current authority.
`decode_app_2271d48_source_verification` and
`decode_app_2271d48_source_import_verification` decode only its v4 assertion pair;
the old app and aa9 decoders remain unchanged. The current historical-corpus
binding limitation is recorded in that receiving section. A shape-valid decoder
result or an original material test does not establish current import permission.

The public Python operations are `reconcile_source_import(...)` and
`get_source_import(...)` in `engram.homewalk_client`, using the same arguments
and private capability handling as the existing functions. A separate receipt
wrapper validates only the new contract and exposes fresh parsed copies. CLI:

```sh
engram-import source-submit --api http://127.0.0.1:8080 \
  --command /absolute/private/source-command.pb --scope /absolute/private/scope.pb \
  --key persisted-source-key < /absolute/private/import-capability.txt > /absolute/private/source-receipt.pb
engram-import source-status --api http://127.0.0.1:8080 \
  --command /absolute/private/source-command.pb --scope /absolute/private/scope.pb \
  --import RECEIPT_IMPORT_UUID < /absolute/private/import-capability.txt
```

`source-receipt` takes the same arguments as `source-status` and emits exact
binary receipt bytes. A lost POST response requires the identical command/key.
The permanent namespace is shared with v1/v2 imports: changing bytes or contract
conflicts, even under another key for the same session/revision. Dedicated hash
domains are `ENGRAM\0HOMEWALK_SOURCE_IMPORT_REQUEST\0V1\0` over exact command bytes
and `ENGRAM\0HOMEWALK_SOURCE_IMPORT_RECEIPT\0V1\0` over the deterministic receipt
with its receipt hash omitted.

Phases are STARTED, EVIDENCE_PENDING, SOURCE_VERIFIED, QUARANTINED and FAILED.
Missing material is retryable; corrupt material quarantines the import. The new
receipt reserves all old semantic-effect field numbers and rejects those fields.
GET/status returns historical receipt metadata under current Import authorization
and policy, without protected source I/O or renewed evidence permission. The
existing v2 evidence reader still requires a reviewed v2 import. Source-only
selected evidence uses the distinct public operations below; image
identity/teaching and observations remain subsequent work.
SOURCE_VERIFIED is not COMPLETE, a teaching, an observation or a Belief.

### Source-only selected evidence

The [source evidence OpenAPI](../../../api/homewalk-source-evidence-v1.openapi.yaml)
and [closed metadata schema](../../../config/schema/homewalk-source-evidence-v1.schema.json)
describe two explicit GET operations on the configured Hub. The caller supplies
canonical UUIDv7 import/Event IDs, a canonical decimal ordinal 0–255, exact
`X-Engram-Homewalk-Contract: engram.homewalk-source-evidence/v1`, and distinct
current `X-Engram-Memory-Capability` and `X-Engram-Evidence-Capability` grants for
the same actor/role. Current authorization and installed source policy precede
path/query/body processing. Queries, nonempty bodies and content encodings are
unsupported; intake is bounded to two seconds and the entire owner read to 30.

The import must have a retained SOURCE_VERIFIED receipt and the selection must
belong to its exact signed assertion. Each GET reopens and checks every original
document and member, retained source admission, current installation, catalog
scope/locator/privacy and participant consent, then repeats current checks before
buffered output. Reads require existing canonical Event-reference bindings; they
never create or repair catalog entries or append receipts, Entities or Claims.
The configured MCAP catalog is required in addition to source-only receiving;
see [local catalog setup](local-receiving.md#source-only-aa9-native-receiving).

The metadata representation records exact request/receipt/policy hashes, Scope,
checked time, signed Event/evidence/selector identities, whole-original digest and
size, original message ordinals/channel/sequence/timestamps/payload hashes, and
derived MCAP digest/size. All loss-sensitive integers are decimal strings. These
are evidence coordinates, not clock calibration or an observed-location record.
An absent start and end selects all values; a present start with absent end
selects that exact time or frame. A range requires both bounds with start before
end; an end without a start is invalid. A point frame at uint64 maximum cannot
form the canonical one-frame range and is rejected. Null bounds remain null.
`/mcap` returns `application/mcap` containing only the selected original payloads
and their required original schemas/channels. It omits unselected messages,
attachments and other metadata. The representation explicitly identifies itself
as `SELECTED_ORIGINAL_MESSAGES_IN_DERIVED_MCAP`; its digest is separate from the
whole original. Limits are 1 MiB metadata, 64 MiB source/projection and 256 selected
messages, with bounded indexing and three concurrent blocking projection workers.

Both responses are no-store, nosniff and vary on both credentials. Singleton
contract, request-SHA, receipt-SHA and projection-SHA headers bind the result.
Typed failures reuse canonical `HomewalkFailure`: 400 invalid input or unsupported
contract, 403 denied/hidden/nonmember or changed original evidence, 408 body
timeout, 409 canonical owner conflict, 413 representation limit, 415 unsupported
encoding, and 503 unavailable owner/material or deadline. In particular, changed
original bytes map to the native reader's conservative AccessDenied response;
they are not promised as a distinguishable 409. Unconfigured native routes are
absent. No failure exposes denied metadata or substitutes an unselected original.

The installed private Python distribution adds `engram-evidence`:

```sh
engram-evidence mcap --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --import RECEIPT_IMPORT_UUID \
  --event SIGNED_MEMBER_EVENT_UUID --ordinal 0 \
  --request-sha256 RECEIPT_REQUEST_SHA256_HEX \
  --output /absolute/private/new-selection.mcap \
  < /absolute/private/read-capabilities.json
```

The private stdin file is exactly a JSON object with `memory_capability` and
`evidence_capability` string fields. Metadata JSON goes to stdout; the selected
MCAP is atomically published as a new mode-0600 file without replacing any path.
`metadata` takes the same arguments except `--output`. Python callers construct
`SourceEvidenceReference(import_id, event_id, reference_ordinal, request_sha256)`
and call `read_source_evidence(api_base, memory_capability, evidence_capability,
reference, expected_scope)`. It performs fresh metadata then fresh raw-byte reads
within one 35-second deadline and validates exact scope/correlation/size/hash.
`get_source_evidence_metadata(...)` performs only the fresh metadata operation.
Neither accepts cached metadata as permission or silently retries. A later denial
remains visible; a previously returned report is not a current-access result.

### Shared acceptance cases

All cases are **NOT_RUN jointly** at this initial pin. The Homewalk-owned runner
must retain exact source/package/config pins, commands, exit statuses and evidence
hashes. Keep credentials/private captures outside Git. Receiver synthetic tests
remain separately labeled.

| Case | Required public proof |
| --- | --- |
| LOOP-A | Real producer export → admission/import → reviewed OBJECT and PLACE → HUMAN Claim → fresh teaching query → original evidence |
| Cold restart | Receiver/database restart; fresh installed client retrieves the same teaching/evidence without reseeding |
| Lost response | Replay persisted exact command/key after lost POST response; one import and one set of semantic effects |
| LOOP-B | Same reviewed object in second capture; usual-location teaching and prior observation survive; latest observation includes source time/uncertainty/evidence |
| Identity | Lookalikes remain separate/unresolved; correction/reversal retains history and withdraws invalid current associations |
| Refusals | Corrupt/missing evidence, revoked access and withdrawn consent refuse through public tools with no cached answer fallback |
| Generality | Second arbitrary object/place; fresh client prompt contains no fixture identity, answer or prior chat history |

Original acquisition lineage, same-frame correlation, source clock uncertainty,
frames/units/transforms and empirical measurement limitations remain required.
Missing/unbounded uncertainty is not zero. The lineage RFC remains unaccepted;
installation hashes do not establish accuracy. Completion requires the agreed
producer → memory → fresh public query → evidence journey on adopted versions.

## Personal-device source and memory operations

The explicitly installed [personal receiving/v6 owner](local-receiving.md#personal-device-receiving-v6)
uses source-import/v2, source-evidence/v2 and image-teaching/v2 transport. The
HUMAN signed payload and its source-admission operation remain v1. Participant
operations remain the default and reject personal contracts.

| Operation | Personal public interface |
| --- | --- |
| Original EvidenceObject admission | Existing `POST /v1/homewalk/sources`, source-admission/v1 |
| Personal BRIDGE assertion | `POST /v1/homewalk/source-verifications/personal-3def75f`, `engram.homewalk-personal-source-admission/v1` |
| Exact source import/reconciliation | `POST /v2/homewalk/source-imports`, `engram.homewalk-source-import/v2` |
| Source receipt metadata | `GET /v2/homewalk/source-imports/{import_id}`, same v2 contract |
| HUMAN assertion admission | Existing `POST /v1/homewalk/human-image-teaching-assertions`, human-image-teaching-admission/v1 |
| Explicit HUMAN create/select | `POST /v2/homewalk/source-imports/{import_id}/image-teachings/{assertion_event_id}`, `engram.homewalk-human-image-teaching/v2` |
| Attributed teaching/history | `GET /v2/homewalk/image-teachings?object_name=...` or `object_id=...`, same teaching/v2 contract |
| Selected evidence | `GET /v2/homewalk/source-imports/{import_id}/evidence/{event_id}/{ordinal}` and `/mcap`, `engram.homewalk-source-evidence/v2` |

The Python public signer admits the existing personal BRIDGE Event only under
this exact registered triple:

```text
engram.homewalk.source.verification.recorded
type.googleapis.com/engram.v1.HomewalkSourceVerification
homewalk-source-verification-personal-3def75f-v1
```

Construct the unsigned `EventEnvelope` with the canonical generated bindings
and the original personal assertion bytes. Call
`engram.crypto.sign(engram.crypto.admit_event_wire(unsigned_wire), signing_key).wire`,
where `signing_key` is a `SigningKeyRecord` with the explicitly provisioned
BRIDGE key and its real `KeyValidity`. Submit those exact signed bytes to the
personal assertion route above under current Import authorization. The signer
reuses `decode_personal_source_verification`: payload version v5, native profile
`homewalk-3def75f-personal-verification/v1`, personal document roles and native
authentication NOT_CONFIGURED remain closed. Invalid payloads raise
`IntegrityError("INVALID_PERSONAL_SOURCE_VERIFICATION")`; other schema triples
remain `UNREGISTERED_SCHEMA`. The existing wire scanner checks the closed
personal descriptor and the registered 4,096 field/packed-item budget before
typed payload decoding. Source-policy registration, current BRIDGE role
and controller authority are receiver checks. Signing grants none of them.
This original registration does not select later producer installations or qualify
clocks, coordinate frames, model outputs or physical observations. The separately
pinned b830 successor is described below.

### Personal b830c82 source pair

For the separately installed [b830 receiving/v8 profile](local-receiving.md#personal-b830c82-receiving-v8),
the public signer selects this exact triple:

```text
engram.homewalk.source.verification.recorded
type.googleapis.com/engram.v1.HomewalkSourceVerification
homewalk-source-verification-personal-b830c82-v1
```

Use the same `admit_event_wire` → `sign` → `verify` operations with payload
contract `engram.homewalk-source-verification/v6` and native profile
`homewalk-b830c82-personal-verification/v1`. Submit the signed Event to
`POST /v1/homewalk/source-verifications/personal-b830c82`, using
`engram.homewalk-personal-source-admission/v1` and current BRIDGE Import
authorization. The b830 decoder is
`engram.homewalk_ingest.decode_personal_b830c82_source_verification`;
the public byte-correlation helper is
`engram.homewalk_source_import.decode_personal_b830c82_source_import_verification`.
Rust callers select
`engram_core::homewalk_admission::personal_b830c82_source_verification_schema_registrations()`
when constructing `event::SchemaAdmission`, then use the existing public
Event admission and `signature::sign`/`verify` path. Rust's matching payload and
correlation decoders are `homewalk_ingest::decode_personal_b830c82_source_verification`
and `homewalk_source_import::decode_personal_b830c82_source_import_verification`.
The original `personal_source_verification_schema_registrations()` still selects
only the 3def tuple; it is not a registry for this successor.
Old and new personal triples cannot substitute assertion payloads or stored
admission receipts. Both keep the 1 MiB payload and 4,096 field/packed-item budget,
personal role order, native NOT_CONFIGURED authentication and value-free errors.

The selected producer/validator is
`b830c82f0c329e7ca0c84efc737ae5a42aad641d`, original publication
`6ee6017f0eb5e46165c45cceb9ed854f50c5aff6`. Source import, evidence, identity,
HUMAN teaching, history and memory clients continue to select their existing
personal contracts below. There is no qualified-observation assertion in this
source-profile addition. Measured reports remain separate required inputs.

### Personal import and memory clients

`engram.homewalk_source_import` adds
`decode_personal_source_import_request`, `decode_personal_source_import_verification`
and `decode_personal_source_import_receipt`. They preserve exact closure and
scope correlation, select only the personal assertion and require separate V2
request/receipt hash domains. They establish byte correlation, not authority.
`engram.homewalk_client` adds `reconcile_personal_source_import` and
`get_personal_source_import` with the same arguments and typed errors as the
participant functions. Fresh CLI equivalents are `engram-import
personal-source-submit`, `personal-source-receipt` and `personal-source-status`.
The command, Scope and permanent-key rules and private capability stdin remain
unchanged. SOURCE_VERIFIED has no mappings, Claims, projection or COMPLETE state.

For the shared image-teaching and source-evidence SDK functions, explicitly pass
`source_contract=SourceImportContract.PERSONAL`, importing the enum from
`engram.homewalk_source_import`. This applies to `consume_image_teaching`,
`query_image_teachings`, `read_image_teaching_evidence`,
`get_source_evidence_metadata` and `read_source_evidence`. It selects v2 path,
header and closed response validation together. `admit_image_teaching` and the
canonical `engram.crypto` signing functions retain the original HUMAN v1
payload/signature. No source receipt substitutes for an explicit HUMAN decision.

The corresponding one-shot tools are `engram-memory personal-query`,
`engram-memory personal-evidence`, `engram-evidence personal-metadata` and
`engram-evidence personal-mcap`. Their flags, private stdin shapes, deadlines,
output bounds and atomic new-file publication match the original commands:

```sh
engram-import personal-source-submit --api http://127.0.0.1:8080 \
  --command /absolute/private/personal-source.pb --scope /absolute/private/scope.pb \
  --key RETAINED_PERMANENT_KEY < /absolute/private/import-capability
engram-memory personal-query --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --object-name 'camera' \
  < /absolute/private/memory-capability.json
engram-memory personal-evidence --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --object-id RETURNED_OBJECT_UUID \
  --assertion RETURNED_ASSERTION_EVENT_UUID --output /absolute/private/new-personal-teaching.mcap \
  < /absolute/private/read-capabilities.json
```

A trusted tool runner fixes the personal operation family, API and Scope and
supplies current credentials. The model supplies only the normal query/evidence
selectors; contract selection is not an error-recovery fallback. Revoked grants,
missing or changed originals and unavailable owners remain typed errors without
a protected stdout prefix or new evidence artifact. Query/history still exposes
HUMAN attribution, PROPOSED status, original record/world times and uncertainty;
it does not choose a winning identity or claim that the taught place is a
current physical observation.

The same receiver-side conversational checkpoint is available on the explicit
personal case
`native_startup::source_import::image_teaching::personal::personal_original_source_and_human_teaching_need_no_participant_journal`.
Run that case alone through `tests/site-ledger/postgres.sh` with the normal
pinned test environment and explicit paths: `ENGRAM_PERSONAL_DEVICE_EXPORT`
for the unchanged original export directory,
`ENGRAM_PERSONAL_MANIFEST_VALIDATION` for the exact agreed 29ffae6 receipt, and
`ENGRAM_PERSONAL_ORIGINAL_MCAP` for the original capture member. Set
`ENGRAM_MEMORY_CONSUMER_CONTROL` to an empty absolute mode-0700 directory.
The launcher fixes `source_contract: "PERSONAL"`; the consumer uses the same
`query`, `query-id` and `evidence` arguments above, which launch the installed
personal commands. Neither the endpoint family nor the capabilities enter its
prompt.

The first `authorized` checkpoint follows deterministic installed queries and
exact image-evidence reads after a cold Hub restart. The case separately revokes
EvidenceRead and MemoryRead through the public operator, proving evidence denial
while memory is still readable, then memory denial. The second checkpoint is
`revoked-ready.json`; start another empty conversation and complete `revoked-done`
only after retaining its actual denied public query and answer. It receives no
earlier memory or summary. Both checkpoints retain their three-minute deadlines.
The public capability receipts must show validity for both complete windows plus
ten seconds before entry, and unexpired read grants after the denial proof.
Canonical inventories remain unchanged by consumer reads. The existing later
cold restart independently rechecks both denials and absent new evidence.
Without the opt-in, no consumer host or barrier is created. The separate actual
database-restart case remains automated and rejects this conversational opt-in.
Completion nonces alone do not establish a model run or joint acceptance.

## Personal HUMAN correction and complete history

The local candidate requires [receiving/v7](local-receiving.md#personal-correction-and-history-receiving-v7)
and an already permitted, newly signed HUMAN correction Event. Its
[HTTP contract](../../../api/homewalk-image-correction-v1.openapi.yaml) and
[closed JSON contract](../../../config/schema/homewalk-image-correction-v1.schema.json)
add these operations in `engram.homewalk_image_correction_client`:

| Operation | Public effect and required current permission |
| --- | --- |
| `admit_image_correction(api, review_capability, signed_event_wire, scope)` | Retain the exact signed correction source under REVIEW; no canonical correction effects yet. |
| `consume_image_correction(api, import_capability, import_id, original_assertion_id, correction_event_id)` | Append once under controller IMPORT and the correction author's current REVIEW; return the original effect IDs on an exact retry. |
| `query_image_teaching_history(api, memory_capability, scope, object_id=...)` | Read original testimony and the full ordered correction chain under MemoryRead; exact `object_name=...` is the alternative selector. |
| `read_image_teaching_history_evidence(api, memory_capability, evidence_capability, scope, object_id, original_assertion_id)` | Fresh history, original metadata and exact MCAP under independent MemoryRead/EvidenceRead. |

All operations retain the 35-second SDK deadline and closed typed failures.
On an unknown correction-write outcome, retry the same three IDs and signed
source; the client never generates a replacement operation automatically.
Changing the signed target, interval, prior, reason or source identity requires
a separate HUMAN decision. A stale target conflicts. Correcting a prior
correction appends a new Claim and CORRECTS edge; earlier records remain intact.

Each history item contains `original`, `corrections` and `current_claim_id`.
Each correcting item carries canonical effect IDs, HUMAN author, PROPOSED
status, explicit confidence and IEEE754 representation, original world-valid
interval, its own record time, signed rationale and original evidence path.
`current_claim_id` selects the latest valid correction in that chain; it makes
no independently observed-location or accepted-Belief claim. Bounds are 32
teachings, 32 corrections per teaching, eight original selectors and a 1 MiB
response; unavailable or incomplete history refuses without a partial result.

The installed commands are explicit:

```sh
engram-memory personal-history-query --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --object-id RETURNED_OBJECT_UUID \
  < /absolute/private/memory-credentials.json
engram-memory personal-history-evidence --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --object-id RETURNED_OBJECT_UUID \
  --assertion ORIGINAL_ASSERTION_EVENT_UUID --output /absolute/private/new-history-evidence.mcap \
  < /absolute/private/evidence-credentials.json
```

Query stdin contains only `memory_capability`; evidence stdin additionally
contains `evidence_capability`. Evidence publishes a new mode-0600 file only
after all three authorized reads succeed. Denial produces empty stdout and no
new file. The original `personal-query` operation remains separately versioned
and refuses corrected history. The [task report](../../../docs/task-reports/E-05-homewalk-teaching-correction-20260914.md)
records configured, installed-client, restart and compatibility results; a
final source/package handoff and joint acceptance remain pending.

The per-run conversational host also accepts the trusted combination
`source_contract: "PERSONAL"`, `memory_contract: "IMAGE_HISTORY"`. Its model-facing
arguments remain `query`, `query-id` and `evidence`; the host selects the history
CLI operation and never downgrades on failure. Evidence output has `history`
and `evidence_file` fields. Other source/memory-contract combinations refuse.
The existing original-teaching contexts keep their previous commands and shape.
For receiver-side conversation evidence, run only
`native_startup::source_import::image_teaching::personal::correction::personal_image_correction_preserves_original_history_after_cold_restart`
with `ENGRAM_MEMORY_CONSUMER_CONTROL` set to a new empty mode-0700 directory.
The authorized barrier follows a cold restart with both corrections retained;
the revoked barrier follows separate evidence and memory denial checks. The
normal three-minute deadlines, grant-validity checks and inventory invariants
apply. Database-restart and frozen-reader cases reject this interactive opt-in.

## Personal bounded 22ba9d8 source pair

The exact producer, validator, receiving/v9 and installation/v7 pairing is
specified in [local receiving](local-receiving.md#personal-bounded-22ba9d8-receiving-v9).
The source admission route is
`POST /v1/homewalk/source-verifications/personal-bounded-22ba9d8` with the existing
personal-source-admission/v1 transport. Sign the exact registered source Event
using the installed SDK. Use
`decode_personal_bounded_source_import_verification(wire, expected_request)` for
explicit assertion-to-command correlation. Source-import remains personal/v2;
signing or correlation alone is not native verification or current authority.

For this installation only, evidence reads explicitly select
`SourceEvidenceContract.PERSONAL_BOUNDED` from
`engram.homewalk_source_evidence_client`. Pass
`source_contract=SourceImportContract.PERSONAL` and
`evidence_contract=SourceEvidenceContract.PERSONAL_BOUNDED` to
`get_source_evidence_metadata`, `read_source_evidence` and
`read_image_teaching_evidence`. For the personal-only
`read_image_teaching_history_evidence`, pass the same `evidence_contract`.
Memory and history query calls keep their existing contracts. The evidence URI
stays under source-import/v2 while its header and metadata select evidence/v3.
Defaults remain legacy v1/v2; mismatched or unknown selections are refused
without an automatic retry against another version.

Installed `engram-evidence personal-metadata`, `engram-evidence personal-mcap`,
`engram-memory personal-evidence` and
`engram-memory personal-history-evidence` require the explicit flag
`--evidence-contract personal-bounded`. Existing private credentials, scope,
selectors, new-file output and typed failures are unchanged. For example:

```sh
engram-memory personal-evidence --api http://127.0.0.1:8080 \
  --scope /absolute/private/scope.pb --object-id RETURNED_OBJECT_UUID \
  --assertion ORIGINAL_ASSERTION_EVENT_UUID --evidence-contract personal-bounded \
  --output /absolute/private/new-bounded-evidence.mcap \
  < /absolute/private/evidence-credentials.json
```

The trusted fresh-consumer context additionally fixes
`evidence_contract: "PERSONAL_BOUNDED"` together with
`source_contract: "PERSONAL"`; `memory_contract: "IMAGE_HISTORY"` remains optional.
The conversational arguments stay `query`, `query-id` and `evidence`. The model
cannot select a contract or repair denied access. Each invocation uses fresh
public reads; failures publish no cached answer prefix or new evidence file.

These interfaces retain HUMAN attribution, PROPOSED status, immutable earlier
claims/evidence and original uncertainty. They do not establish a qualified
physical observation. Use the task report's exact tested source/package pins;
Homewalk-owned joint acceptance and unavailable empirical reports remain open.


## Standalone HUMAN image identities

This additive local interface is locally validated at
`b3a7287210229660d2244c0d3e5e15050831cc9c`. Configured HTTP and installed-wheel
journeys passed creation, retry, database restart, unchanged teaching and revoked
memory refusal. Clean root format, lint and test gates passed; independent
Standards and Spec reviews have no active findings. Exact package identities,
terminal receipts and explicitly unrun opt-ins are in PR250 and the
[task report](../../../docs/task-reports/E-04-homewalk-image-identity-20260916.md).
Existing receiving/v9 remains unchanged. The supported producer/validator/installation pair is the
bounded 22ba9d8 pair above. A current HUMAN may create or explicitly select one
OBJECT_INSTANCE or PLACE from an exact retained RGB image without asserting
`normal_location` or `observed_at`. This enables a second place identity without
altering a usual-location teaching. It does not merge identities, fabricate a
MODEL hypothesis, or qualify an observation.

The canonical new payload is
[`HomewalkHumanImageIdentity`](../../../proto/engram/v1/homewalk_image_identity.proto).
Reuse `HomewalkTeachingImage` and `HomewalkImageEntityIntent` with unchanged
selector, hashes, dimensions, point and create/select semantics. Sign a new
canonical Event with event type `engram.homewalk.human.image.identity.asserted`,
Any type `type.googleapis.com/engram.v1.HomewalkHumanImageIdentity`, and schema
`homewalk-human-image-identity-v1`. The existing HUMAN actor/key must be explicitly
permitted this event type by the installed source policy; startup never grants it.

| Implemented operation | Contract and current authorization |
| --- | --- |
| POST `/v1/homewalk/human-image-identity-assertions` | `engram.homewalk-human-image-identity-admission/v1`; REVIEW; exact signed Event bytes; admission only |
| POST `/v2/homewalk/source-imports/{import_id}/image-identities/{assertion_event_id}` | `engram.homewalk-human-image-identity/v1`; controller IMPORT and current author REVIEW; empty body; atomic Entity/optional NAME alias |
| GET the same identity path | Same identity/v1 contract; MEMORY_READ; reopen original evidence and existing canonical effects without repair |
| GET returned image evidence path | Existing `engram.homewalk-source-evidence/v3`; independent MEMORY_READ and EVIDENCE_READ |

The separate `IDENTITY_STORED` receipt correlates assertion, import, canonical
entity and optional alias. It contains no Claim ID. Retry the same Event/import
after response loss; a name never deduplicates or chooses among lookalikes.
Reads preserve source acquisition clocks, including unknown/unbounded uncertainty,
and explicitly report `relationship_asserted=false` and
`independently_observed=false`. Later teaching/observation operations must select
the returned canonical IDs and independently satisfy their own contracts.

Build/install the private client with the existing commands in this document;
the wheel includes `engram.homewalk_image_identity_client` and the generated
`engram.v1.homewalk_image_identity_pb2` bindings. Once the source import has been
verified and a HUMAN has explicitly confirmed the image identity, construct the
canonical payload and sign its Event with the existing SDK signing flow above.
Retain its exact complete signed bytes and Event ID. With legitimately issued
private credentials and the expected generated Scope, the public calls are:

```python
from engram.homewalk_image_identity_client import (
    admit_image_identity,
    consume_image_identity,
    read_image_identity,
)

admitted = admit_image_identity(api_base, review_capability, signed_event_wire, scope)
stored = consume_image_identity(api_base, import_capability, import_id, assertion_event_id)
identity = read_image_identity(api_base, memory_capability, scope, import_id, assertion_event_id)
entity_id = identity.report["effects"]["entity_id"]
```

Each result retains immutable `original_json` and returns a fresh `.report`.
`ImportClientError` preserves the typed remote failure and uncertain POST outcome
without disclosing remote text. Reconcile an uncertain write by repeating the
same admitted Event/import pair; no automatic retry creates a replacement ID.
Consumption/read failures use `HomewalkFailure`: invalid input is 400, denied
authorization or changed evidence 403, digest conflict 409, resource limit 413,
and unavailable storage/runtime 503 (retryable). Source-admission failures are
empty as defined by the [HTTP contract](../../../api/homewalk-image-identity-v1.openapi.yaml).

To open supporting evidence, use the returned image's `source_event_id` and
`reference_ordinal` with the same import ID and
`source_import_request_sha256` in `SourceEvidenceReference`. Call the existing
`read_source_evidence` with independent current memory/evidence capabilities,
`source_contract=SourceImportContract.PERSONAL` and
`evidence_contract=SourceEvidenceContract.PERSONAL_BOUNDED`. Its authenticated
metadata retains each exact source message coordinate; select the returned
identity image's original hashes/coordinate before decoding pixels. A previous
identity response is neither permission nor proof that evidence remains available.

Receiving/v10 adds the required `image_identity_contract` field, exactly
`engram.homewalk-human-image-identity/v1`, to the bounded v9 configuration;
all original private pins, limits, privacy scope and installation remain required.
The closed shape is
[`homewalk-local-receiving-v10.schema.json`](../../../config/schema/homewalk-local-receiving-v10.schema.json).
The public acceptance case is
`native_startup::source_import::image_teaching::personal::identity::personal_image_identity_preserves_teaching_after_database_restart`.
Its synthetic local actors and retained producer originals do not establish an
attended physical capture, model accuracy, or LOOP-B qualification. The missing
positive qualification and observation composition remains separate work.

### Acquisition clock binding checkpoint

The [native clock binding draft](native-clock-binding.md) adds a strict Rust
source-to-session checker for native clock wire 2.0.0 at Homewalk `91e0b91`, with
an explicit correspondence to the retained iPhone header wire 1.0.0. It preserves
the original capture/native clock names, segments, separate receipt identities
and missing/unbounded uncertainty. It does not change the supported producer
installation, public HTTP/SDK operations or import phase. No clock artifact is
installed by a request and no measured qualification report is supplied.

The existing SERVICE measurement explanation now keeps `CLOCK_INPUT_UNAVAILABLE`
when source-to-UTC correlation is absent, including when a declared timestamp
happens to equal MCAP log time. Independent numerical geometry checks do not
clear that UNKNOWN or populate an observation. Positive observation storage/read
composition and the Homewalk-owned LOOP-B acceptance run are still required.
