# Native source explanation client

This local draft SDK reads current, import-scoped identity and measurement
explanations through the public Inspector API. Pin the Engram commit used by both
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
qualification. The declarations document the four supported reader/validator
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

## Scope and evidence

This client does not import packages, write canonical state, authorize execution,
resolve Entity-to-import associations or fetch media. Source evidence selectors
remain exact references; the separately authorized evidence endpoint and its
expected evidence identity need their own client integration. The endpoint returns
verified metadata, not raw capture media.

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
