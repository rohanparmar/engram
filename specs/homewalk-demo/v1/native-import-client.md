# Private local verified-import client

This additive Python client implements the existing
[v2 import HTTP contract](../../../api/homewalk-import-v2.openapi.yaml).
It is an unreleased E-15 subset, not a new wire version or the Homewalk bridge.
The generated protobuf messages and existing closed request/receipt validators
remain canonical. Server owners derive scope and identity and recheck authority.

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
