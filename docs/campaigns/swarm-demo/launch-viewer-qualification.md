# Built same-origin viewer routing qualification

This is the bounded SW-13 presentation-routing slice on base
`1706b8220419b610d5f2bd0c130bd25ffe5b1823`. It serves the existing built viewer and
imported assets using the existing presentation publisher, revoker and session
validation. It does not establish native/owner readiness, activate a policy,
call a model, or qualify G1, LIVE, browser GPU rendering or full SW-13 acceptance.
The coordinator owns listener supervision, canonical snapshots and the integrated
root gates and independent reviews.

The authentication correction on parent
`8b38bf5e1d4720e1b229b05e7cfdbbf9540563ec` closes the independent Standards P2:
Fetch Metadata headers can be supplied by a local HTTP client and cannot
authenticate it. The original anonymous cookie-minting behavior is removed.
The original packet remains historical evidence, not proof of secure bootstrap.

## Launcher interface

`engram_inspector_api::swarm::launch_viewer::open(config, imported_scene_root,
built_ui_root)` returns `(Router, PresentationPublisher, SessionRevoker)` using
the existing `PresentationConfig` and `PresentationError`. The launcher must
bind the exact configured literal numeric loopback origin, supply the imported
scene's manifest SHA and native body roster, and retain both returned handles.
`built_ui_root` is the actual `ui/swarm/dist` directory. Runtime never builds,
downloads or reads arbitrary browser-supplied paths. Before opening the URL,
the trusted launcher must provision the existing presentation cookie into its
owned browser context as host-only, `HttpOnly`, `SameSite=Strict`, `Path=/`,
with an expiry no later than `PresentationConfig.session_expires_at`. This
module does not create a browser context or provision cookies.

The one navigation URL is `http://127.0.0.1:<port>/?mission=<canonical UUIDv7>`
(canonical `[::1]` is also supported). The mission UUID is public. A direct,
user-activated top-level navigation must carry `Sec-Fetch-Mode: navigate`,
`Sec-Fetch-Dest: document`, `Sec-Fetch-User: ?1`, and `Sec-Fetch-Site: none` or
`same-origin`. Query aliases, additional fields, cross-site/same-site requests,
iframes, fetches, foreign Origin, duplicate security headers and nonliteral Host
fail closed. Headers absent in an older browser do not silently relax this
navigation policy. These headers are additional navigation/CSRF checks;
they never substitute for the private session credential.

After those checks, the route invokes the existing presentation guard with the
request's original cookie unchanged. That guard enforces its configured hash,
expiry, revocation, Host/Origin, GET-only framing and forbidden authority headers.
Missing, wrong and duplicate cookies are refused even with otherwise valid
navigation metadata. Only the already checked `Sec-Fetch-Site: none` navigation
metadata is normalized for the shared guard. No credential is injected, retained
in UI state, returned in HTML/assets/URLs, or established or renewed by an HTTP
response. The original server deadline stays authoritative. Worker/model/source
tokens remain separately provisioned by the coordinator.

The `/`, `/assets/*` and existing presentation paths all require the provisioned
cookie. Guard layers apply to their own routes;
the presentation router's custom fallback is reset before composition. Both
merge orders preserve separately authenticated mission paths and the caller's
fallback. The test's mission sentinels prove route composition, not owner
admission.

The UI is preloaded through the existing no-follow, nonblocking regular-file
reader: nonempty index at most 256 KiB; at most 64 flat JS/CSS/WASM files, each at
most 8 MiB and together at most 32 MiB. Imported assets use the existing
hash-verifying reader and its 128 MiB/file, 256 MiB/total ceiling. Symlinks,
FIFOs, traversal aliases, unexpected extensions, missing files and overflows
refuse. HTTP serves the installed bytes even if the original UI file later
changes. There are no directory listings, runtime file reads, CORS grants or
mutation routes in this module.

HTML receives a same-origin CSP with no framing, forms, objects or JavaScript
`unsafe-eval`; blob workers and `wasm-unsafe-eval` support the installed Spark
renderer. All responses retain the existing no-store, no-referrer, nosniff and
same-origin resource policy. Actual GPU/CSP execution is an integrated browser
qualification, not inferred from these header tests.

## Observed validation

The final focused command is `.venv/bin/python -B
tests/swarm/launch_viewer/run.py` in the pinned offline environment. It invokes
the production importer on the original authored scene, then the new route
tests and all existing presentation regressions, including the otherwise
explicitly ignored built-output TCP case.

The corrective red retained an actual anonymous TCP refusal assertion failure
and unit HTTP 200 versus expected 403 (6.375 s). After removing credential
minting/injection and `Set-Cookie`, all 12 viewer cases plus 11 unchanged
presentation regressions passed in 8.465 s. Credentialed HTML and all ten built
UI/imported byte responses remain exact; anonymous/wrong/duplicate-cookie
navigation is denied, while expiry/revocation and merged routes still pass.
Scoped Inspector library/new-test Clippy passed in 4.113 s and Rust format
checking passed in 0.100 s. The unchanged Python runner was not re-linted.
The test provisions only a synthetic Cookie header. It does not claim to prove
the launcher's browser-context `HttpOnly` installation.

The following earlier results remain in the unchanged original packet:

| Check                                                         | Observed result                                                        |
| ------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Cached UI build, `pnpm --filter @engram/swarm-viewer build`   | PASS, 2.757 s                                                          |
| Missing public module tracer                                  | Expected compile failure, then one route PASS, 6.561 s                 |
| Navigation, exact query, session and public snapshot controls | Five cases PASS, 4.628 s                                               |
| Empty index regression                                        | Actual assertion failure, then refusal PASS                            |
| New routes plus existing presentation routes                  | 11 + 11 cases PASS, 11.411 s                                           |
| Actual TCP byte agreement                                     | Built index, JS, CSS and all seven imported assets: 10 exact responses |
| Scoped Python lint                                            | PASS, 0.050 s                                                          |
| Inspector library + new-test Clippy                           | PASS, 3.757 s                                                          |
| Scoped Rust / Python format checks                            | PASS, 0.101 / 0.043 s                                                  |

The imported manifest SHA is
`9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3`.
Built index SHA is
`877db9f441185cdd3add19ba0c341098c66bd22c78d21b55f9e09c01e7e43489`;
JS SHA is `4f4d232dcba54d9ad432a1cd07edb5fd7d482bd31529a8ba720a0448dc8e5ad4`;
CSS SHA is `c35ed0163d507c7ec68898a9310b10f601fcf95686a28731bfde299e388b4cb0`.
The TCP fixture uses an explicitly synthetic presentation identity; it does not
substitute for an authenticated native snapshot.

All attempts are retained. The first offline install reused 34 cached packages
and downloaded zero, then refused the unapproved esbuild script and generated
an `allowBuilds` placeholder. The exact placeholder bytes are in source receipts;
only that generated placeholder was removed, restoring the original workspace
policy. `--ignore-scripts` then installed successfully. No dependency/lock/policy
change is included. Vite's ordinary bundle-size warning remains in its output.
Two test compile attempts used unavailable macOS rustix FIFO functions before
the test switched to the existing platform `mkfifo`, with a bounded owned child.
Attempt 09 captured that newly added test source separately immediately after
failure; its receipt did not list the file. Subsequent receipts list it normally.
Scoped Clippy retained its documentation-backtick and equivalent duration-unit
failures before correction. Those last corrections change a doc comment and
`60 seconds` to `1 minute` in a synthetic fixture. The subsequent P2 guard
correction and 23-case rerun are recorded separately above. No root gate was run
in this isolated lane.

## Evidence and primary sources

The accompanying immutable packet retains commands, stdout/stderr, exit codes,
per-attempt source preimages/diffs, final source identities, original built
output, importer inputs/output and exact TCP byte receipts. It contains only
synthetic fixture credentials and no actual launcher/model/source secret.

[Evidence packet parts](evidence/launch-viewer-20260917.parts.json): reconstructed SHA-256
`e5cf1309430ce55bea90bac8db0c9943658ec5b5b9cbb54890c2decb3c0e0f39`.
All 778 payload hashes were checked after archive creation (779 entries including
the manifest), with 33 final source identities and 21 attempt receipts.

[Cookie correction packet](evidence/launch-viewer-cookie-20260917.tar.gz): SHA-256
`c8adf9d145961cddb01ed95438585716a786c66ef01d84b979adada6ec4c6da0`.
Its 283 payload hashes (284 total entries), 32 final source identities and six
command receipts were checked. It retains the actual red and green TCP attempts;
the original evidence packet reconstructs byte-identically from its ordered parts.
The parts keep each tracked file below the existing secret scanner size limit;
the scanner and evidence payloads are unchanged. Reconstruct from this directory:

```sh
cat evidence/launch-viewer-20260917.tar.gz.part01 evidence/launch-viewer-20260917.tar.gz.part02 > /tmp/launch-viewer-20260917.tar.gz
```

This implements the bounded same-origin/session portion of
[INTERFACES §5](source-v1/INTERFACES.md), the prepared-asset portion of
[VIEWER_AND_ASSETS](source-v1/VIEWER_AND_ASSETS.md), and the built-frontend URL
handoff in [RUNBOOK](source-v1/RUNBOOK.md). Full task acceptance remains open.
The navigation gate follows the primary [W3C Fetch Metadata draft of 1 April
2025](https://www.w3.org/TR/2025/WD-fetch-metadata-20250401/); cookie attributes
follow [HTTPWG's cookie specification](https://httpwg.org/http-extensions/draft-ietf-httpbis-rfc6265bis.html).
CSP uses [W3C CSP Level 3](https://www.w3.org/TR/CSP3/). Implementation source
inspection used the already installed locked Axum 0.8.9 `reset_fallback` and
rustix 1.1.4 descriptor reader APIs; no dependency source was downloaded or
vendored. This is original Engram implementation, not copied standards text.
