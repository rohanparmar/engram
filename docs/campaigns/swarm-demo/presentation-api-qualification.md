# Presentation API qualification

Status: **COMPONENT TESTED; partial SW-12, no G1 or LIVE acceptance claim.**
This bounded slice follows [SW-12](source-v1/TASKS.jsonl), the
[local API and presentation contract](source-v1/INTERFACES.md) and canonical
`engram.demo.v1.PresentationSnapshot`. The source handoff remains unchanged.

The public test seams are the trusted process publisher and actual Axum HTTP
routes. Tests use original deterministic fixtures, never substitute mission or
physics results. Full A05, A27 and A28 remain separate integration obligations.

The coordinator-approved installation uses an opt-in inspector library router
in a dedicated loopback launcher. It does not alter the existing inspector
binary, routes, CORS policy or legacy Engram-facing interfaces. The launcher
owns cryptographically random credentials, listener binding, browser session
bootstrap and trusted native observer composition. No model worker receives
the presentation credential or publisher handle.

## Primary implementation sources

Read on 2026-09-17, with exact crate versions retained in `Cargo.lock`:

- [Axum 0.8.9 SSE implementation](https://github.com/tokio-rs/axum/blob/axum-v0.8.9/axum/src/response/sse.rs)
  provides event encoding and streaming responses.
- [Tokio-stream 0.1.19 WatchStream](https://github.com/tokio-rs/tokio/blob/tokio-stream-0.1.19/tokio-stream/src/wrappers/watch.rs)
  yields the current value on subscription and then observed changes. The
  latest-only design intentionally coalesces slow-consumer updates; every
  delivered frame must therefore be complete.
- [Rustix 1.1.4 openat](https://docs.rs/rustix/1.1.4/rustix/fs/fn.openat.html)
  supplies safe descriptor-relative file opens; no unsafe code or shell asset
  reader is introduced.
- [HTML Server-sent events](https://html.spec.whatwg.org/multipage/server-sent-events.html)
  defines `snapshot` event delivery, reconnection and `Last-Event-ID` transport.
  This application's resume policy sends a complete current snapshot rather
  than treating a browser cursor as authoritative state.

Dependency source was also inspected in the installed pinned Cargo registry.
The docs.rs Axum and Tokio-stream page opens failed; their exact upstream tag
sources above were opened successfully. No package versions were inferred from
search snippets.

## Component behavior

`PresentationState::open` loads an already accepted scene package, then returns
an HTTP state, an in-process `PresentationPublisher`, and a `SessionRevoker`.
The trusted launcher supplies the exact literal-loopback origin, UUIDv7 scope,
scene/configuration digests, compiled native model body-name set, fresh random
256-bit token and absolute expiry (at most 30 minutes). The token is retained
only as a domain-separated BLAKE3 hash. Models receive neither the token nor the
publisher. The module has no HTTP publication, mutation, role-selection or
credential-issuance endpoint.

Only authenticated GET routes are mounted: the mission's `stream`, and the
scene hash's `scene-package.json` plus manifest-listed relative assets. Host
must match exactly; supplied Origin and Fetch Metadata must be same-origin.
Duplicate credential/Host/Origin headers, worker credentials, role/bearer
headers, other methods, ranges, traversal, queries and unlisted files are
refused. Errors contain canonical typed codes and fresh correlation UUIDs, not
paths, submitted values or credentials. Responses are private/no-store with
no CORS grant. The parent launcher must use a host-only HttpOnly SameSite=Strict
cookie and bind the configured loopback address; this library does not launch
or bootstrap a browser.

The publisher accepts generated `engram_core::demo::PresentationSnapshot`
values with sequence zero and assigns a positive sequence to each accepted
full snapshot. Scope, scene, configuration, body names and source kind are
bound at installation; run mode, dt and energy/wear multipliers remain frozen.
The exact configuration preimage belongs to trusted coordinator setup. Missing,
nonfinite, oversized or mismatched data is rejected before publication. Body,
robot, parked, logical-agent and active-call counts are supplied independently
by their owners; the presentation layer does not infer them from pose count.

Durable cursor and epoch/tick cannot regress. Identical physics time requires
identical registered body poses; phase changes require a newer durable cursor.
Paused call/context counts may change under a higher presentation sequence.
The browser enforces the same order/identity rules, accepts complete snapshots
across gaps, and freezes its last accepted state on disconnection. It performs
no physics or pose extrapolation. A replacement publisher requires a fresh
session and explicit page bootstrap; sequence reset is not a mission reset.

Each SSE event is named `snapshot`, contains a complete canonical protobuf-JSON
projection, and uses the durable cursor as its transport ID. Last-Event-ID is a
hint, never replay authority. A watch channel retains only the latest bounded
frame (at most 512 bodies, 128 bounded summaries, 1 MiB JSON); at most eight SSE
responses are open. Slow consumers coalesce frames. Absolute expiry and explicit
revocation wake and close idle existing streams, as well as rejecting new reads.
Dropping the publisher closes its snapshot source; dropping the revoker closes
the session. The module creates no detached per-connection tasks.

Asset installation opens every absolute ancestor and relative component using
descriptor-relative `NOFOLLOW` operations, verifies regular files, exact sizes,
SHA-256 digests, the exact manifest bytes and a fixed kind/extension MIME table,
then retains immutable bytes in memory. No request reads the filesystem or
fetches a URL. Caller limits are bounded by 128 MiB per asset and 256 MiB total,
plus a separate 1 MiB manifest bound and 128-entry limit. The existing importer
owns geometry validation and legal provenance decisions; this loader validates
its index and does not derive asset rights from an upstream code license.

## Validation and remaining integration

The route suite uses original deterministic fixtures, including one actual
TCP loopback HTTP/SSE server/client that reads two frames and an asset, revokes
the session, observes EOF and a refused new request, then stops its owned server.
Failure coverage includes a 750-update slow consumer, stale cursor/epoch/tick,
paused metadata updates, wrong configuration or caller sequence, malformed
poses and events, Host/Origin/worker confusion, idle expiry/revocation, the ninth
stream refusal, checksum/size/index/MIME failures, and leaf/ancestor symlinks.
The authored RAD bundle is also read through the route with its exact declared
5,132,272 bytes and SHA-256. That index test uses source-manifest hash `e42db6...`,
not a claim to rerun the importer; the qualified imported manifest remains
`9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3`.

Current viewer tests require draft26 configuration and sequence fields and
accept the new canonical golden without rounding uint64 values. The historical
sequence25 golden and recorded GPU receipts remain unchanged and are explicitly
not accepted as current transport qualification. The production TypeScript/Vite
build passes, with the existing large Spark bundle warning (about 5.70 MB before
gzip); no new frame-rate or hardware benchmark is claimed.

The coordinator authorized the additive inspector library, exact existing
rustix 1.1.4/tokio-stream 0.1.19 dependencies and UUID v7 feature. The lock changes
only dependency edges, with no version drift. Setup uses the managed toolchain,
its offline source registry and this worktree's isolated writable Cargo target.
No provider requests, external Homewalk changes or native-world mutations
occurred in this slice. One final formatting invocation omitted the managed
cache environment and began the already pinned mise bootstrap in this worktree.
It was interrupted at approximately 6.7 MB, before installation; the wrapper
removed its temporary download and its cache directory was empty afterward.
That setup attempt is retained separately; final checks use the offline runner.

Full root `just fmt`, `just lint`, `just test`, dedicated launcher/cookie setup,
trusted live-world/mission projection, replay recording, tab-suspension/current
GPU evidence and independent fixed-commit review remain coordinator/integration
obligations. A05, A27, A28 and G1 are not passed by this component's route tests.
Rollback is to stop the dedicated launcher and omit this opt-in router; no
persistent mission, schema-release or existing inspector binding is changed.

## Checkpoint receipts

The [evidence manifest](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/tests/swarm/presentation_api/evidence/manifest.json)
records source hashes, commands, UTC start times, exit status and retained logs.
Final verification commands ran through `./scripts/mise.sh exec --` with downloads disabled,
`CARGO_NET_OFFLINE=true` and an isolated `.cache/swarm-cargo-target`.

| Final check                                                                                                  | Observed result                                                           |
| ------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------- |
| `cargo test --offline --locked -p engram-inspector-api --test swarm_presentation_api`                        | 11 passed; includes real loopback TCP/SSE and original bundle byte checks |
| `node --test tests/swarm/viewer/presentation.test.ts`                                                        | 6 passed                                                                  |
| `cargo clippy --offline --locked -p engram-inspector-api --lib --test swarm_presentation_api -- -D warnings` | Passed                                                                    |
| `pnpm --filter @engram/swarm-viewer build`                                                                   | TypeScript and Vite passed; large Spark chunk warning retained            |
| Scoped `rustfmt --check`, `prettier --check`, `git diff --check`                                             | Passed                                                                    |

Expected red regressions and failed development attempts are retained. The
initial offline registry mismatch was setup failure, not behavioral red proof;
format/refactor errors and an unsupported Prettier TOML invocation are likewise
separate from passing final validation. No test uses a fake provider as LIVE
proof. Historical renderer screenshots were not rerun or relabeled.

Local review covered fixed source parent `6e816acd` plus this slice: the bounded
API, canonical field mapping, session lifetime, immutable asset handling and
current browser ordering match the coordinator-approved contract. Independent
Standards/Spec review of the signed checkpoint remains pending with the
coordinator; this local review does not substitute for it.
