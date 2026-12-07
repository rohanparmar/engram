# Native source explanation client

This local draft SDK reads canonical HUMAN teachings and current, import-scoped
identity and measurement explanations through the public Inspector API. Pin the Engram commit used by both
client and server. This package is private and is not a protocol release or the
complete E-15 SDK. Homewalk owns its bridge and retry outbox.

## Library

```js
import { openNativeMeasurementReport } from "./client.js";

const report = await openNativeMeasurementReport(
  "http://127.0.0.1:8766",
  importId,
  memoryCapability,
);
```

`openNativeIdentityReport` has the same arguments. The optional fourth argument
is a fetch implementation; the fifth is an AbortSignal. Each read applies a
35-second overall deadline, refuses redirects, requests no-store behavior, bounds
the complete response to 1 MiB and validates the closed response before returning
it. The SDK accepts only literal loopback hosts. Supply the current MemoryRead
capability through trusted application configuration; never put it into a URL.
Failures throw and do not return a previously successful response.

Exact decimal uint64 strings, null uncertainty, source references and all retained
reasons remain unchanged. Signed artifact references and installed profiles are
distinct. A successful response does not establish positive canonical observation
qualification. The declarations document the supported reader/validator
operations; browser-only shared helpers are not additional supported operations.

## Fresh-process CLI

```sh
node sdk/typescript/native-source/cli.mjs measurements \
  --api http://127.0.0.1:8766 --import IMPORT_UUID_V7 < /protected/memory-capability
```

Use `identity` for the identity explanation. Provide exactly one capability through
stdin, with an optional final LF or CRLF. The capability is 32–256 printable ASCII
bytes; input is capped at 258 bytes and must finish within five seconds. The CLI
accepts an explicit loopback origin, without a URL path, credentials, query or
fragment. Credentials in command arguments are unsupported. No capability is
written to output or diagnostic messages. JavaScript strings cannot promise
cryptographic memory erasure; temporary input buffers are cleared after reading.

Success exits zero and prints the validated JSON report. Failure exits nonzero,
prints no report, and emits one fixed JSON error to stderr:
`INVALID_ARGUMENTS`, `INVALID_CAPABILITY_INPUT`, `READ_UNAVAILABLE` or
`OUTPUT_UNAVAILABLE`. Upstream errors/bodies are never echoed. There is no retry,
cache or fallback to older memory. Rerunning creates a new process and performs a
fresh authorized read.

## Attributed HUMAN teaching

```sh
node sdk/typescript/native-source/cli.mjs teaching \
  --api http://127.0.0.1:8766 --import IMPORT_UUID_V7 \
  --assertion HUMAN_ASSERTION_EVENT_UUID_V7 < /protected/memory-capability
```

The library operation is
`readNativeHumanTeaching(apiBase, importId, assertionEventId, memoryCapability)`;
optional fetch and AbortSignal arguments follow. It reads the actual canonical
HUMAN `PROPOSED` Claim through the
archived public teaching owner contract (`specs/homewalk-demo/v1/native-human-source-claims.md#public-append-and-current-read`).
The response carries subject/PLACE/Claim/source/actor IDs, valid and record times,
the attributed prior and its exact IEEE-754 hex bits, and original evidence
selections. `independently_observed` remains false. JSON numeric zero can lose its
sign; the hex field preserves it. A query cannot create a missing Claim.

A fresh conversational agent can call this tool and the `identity` and `evidence`
operations to consume structured authorized facts. Describe this result as a
teaching with its declared status; do not use it as current physical location.
Use a fresh read for each answer and evidence access. The wrapper retains no
summary or answer state. A failed or revoked read supplies no fallback memory.
The local Inspector HTTP token and its server-installed MemoryRead grant/subject
are separate current checks.

## Scope and evidence

This client does not import packages, write canonical state, authorize execution,
resolve Entity-to-import associations or fetch media. Source evidence selectors remain exact references. `readNativeSourceEvidence` resolves
one import/Event/ordinal selection using separate memory and evidence capabilities.
It returns verified metadata, not raw capture media.

The canonical implementation is `client.js`. Both Node and Inspector import that
same file. Run `python3 scripts/inspector_ui.py PORT` from the repository root for
standalone browser serving; the persistent and ownership launchers use it too.
It serves the existing UI directory and maps only the exact public SDK module URL
to the canonical source. It does not expose the repository root. No generated
browser copy, duplicate validators or bundler is required.

The measurement test fixture is the exact synthetic PostgreSQL/HTTP response from
measurement consumer receipt21, SHA256
`bb408798ff4b628fd54631bc020726f61cd915d9264ca9cef830e6ef75244eaf`.
CLI tests serve it through a real local HTTP server and spawn real Node processes.
That proves transport/client behavior against recorded bytes, not a client connected
to a live current-owner database or an actual Homewalk capture. Configured-owner,
cold-service, evidence and full delivery acceptance remain separate requirements.

## Source evidence metadata

```js
import { readNativeSourceEvidence } from "./client.js";
const metadata = await readNativeSourceEvidence(
  "http://127.0.0.1:8766",
  importId,
  eventId,
  "0",
  memoryCapability,
  evidenceCapability,
);
```

The reference ordinal is a canonical decimal string from `0` through `255`.
Both capabilities remain in their separate HTTP headers. The caller supplies no
EvidenceID, source locator, scope, evaluation time or alternative source. Response
import/Event/ordinal must match the request exactly. The closed validator retains
uint64 decimal strings, null selector bounds, exact topic and selected message
metadata; it refuses undeclared fields, invalid times, overflow and oversized
responses. Empty message arrays and point selectors remain explicit. No media
decoding, current canonical observation or source qualification is inferred.

Evidence reader tests use synthetic literals from the current OpenAPI draft and
injected HTTP responses; these are SDK wire checks, not live-owner/device proof.
Existing transport deadlines, redirect refusal and 1 MiB limit apply. Current
authority is rechecked by the server on each call; the SDK does not cache reports.

The `evidence` CLI operation supplies the same exact selector:

```sh
node sdk/typescript/native-source/cli.mjs evidence \
  --api http://127.0.0.1:8766 --import IMPORT_UUID_V7 \
  --event EVENT_UUID_V7 --ordinal 0 < /protected/native-evidence-capabilities
```

Its stdin contains exactly two lines: memory capability first, **native evidence
capability** second. The latter is the credential installed for this native read,
not an unrelated generic evidence-backend credential. Each is 32–256 printable
ASCII bytes. Use consistent LF or CRLF separators with an optional final separator;
no empty, padded, third or mixed-ending lines. The entire input is at most516 bytes
and must finish within five seconds. Neither credential is accepted in argv or a
URL. Existing identity/measurements commands retain their single-capability format.

This metadata read never falls back to another EvidenceID or to raw media. Refusal
prints the same fixed CLI error envelope and no report. Fresh-process Node tests
exercise separate headers, exact report correlation, closed output and dual-stdin
bounds/deadline against a synthetic local HTTP server; actual current-owner and
Homewalk/device acceptance remain separate.

Returned messages must share one exact channel, retain increasing unique physical
message ordinals and unique channel ordinals, and lie inside both signed selector
bounds. A lone start selects an exact time/frame point; end-only or nonincreasing
ranges refuse. Log timestamps themselves need not increase in physical order.
Topics preserve valid UTF-8 without control characters or surrogate replacement.
