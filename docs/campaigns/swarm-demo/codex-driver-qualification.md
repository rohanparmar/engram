# Pinned Codex driver qualification

Status: bounded local lifecycle/tool qualification only. SW-11, A05, A26,
A32 and G1 remain incomplete. No real model inference, LIVE preflight or LIVE
rehearsal has run; none of the operator's cumulative 1,800 seconds is consumed.

## Public seam and identities

`python/engram_swarm/agents/codex.py` provides `CodexDriver.live`, which requires
an open durable `LiveBudget`, and the separately selected `boundary_fixture`.
`run(goal, role, tools)` creates one fresh ephemeral app-server thread, dispatches
only registered Engram tools, returns bounded untrusted model text plus a
sanitized receipt, and kills/reaps its own process group before returning.
The coordinator must stop all concurrent drivers before finishing the shared
budget reservation. A driver never refunds that reservation itself.

The fixed native macOS arm64 binary is Codex 0.154.0, SHA-256
`4f85982624b3898c8991cb80c0981b2aa71070e3537046c9a95950318a95afcc`.
No CLI download, global configuration mutation or credential export is needed.
The installed launcher is not used to resolve another platform binary at run
time. Each activation copies a bounded regular native file into its private
directory, authenticates the copied bytes and executes that same snapshot for
both catalog inspection and app-server startup. A changed/missing binary refuses
before model startup; replacing the original path after inspection cannot change
the executable used by the activation. Snapshot preparation counts against its
wall deadline. This does not claim protection against an attacker controlling
the same operating-system account.

The binary's `debug models --bundled` result is authenticated as canonical JSON
(sorted keys, compact separators, no nonfinite numbers): SHA-256
`9a20dee3ccdcfd4446aba4f76887d9d31f43b38641479932c92188adc89ee015`.
Select only `gpt-6-astra`; change `tool_mode` and `multi_agent_version` to null
and `experimental_supported_tools` to an empty list. All other model metadata,
including `use_responses_lite=true`, stays unchanged. The derived canonical
catalog SHA-256 is
`b32cdd2b5fb663f7a151f1046386a7fa2386e8b0329d1f41345a37f953df23b0`.
These canonical hashes differ from earlier pretty-printed probe-file hashes;
the selected metadata was compared and only those three fields differ.
The catalog is generated privately from the installed binary, not redistributed.

## Enforced limits and authority

An activation is at most 120 seconds (default LIVE 60), further limited by the
remaining shared budget with two seconds reserved for cleanup. Cleanup has a
separate 1.5-second bound, kills every owned group even if its leader exited,
drains the pipes and confirms the groups disappeared. Unconfirmed cleanup returns
`DRIVER_CLEANUP_FAILED` with unknown child liveness, never a false zero. The process is
terminated on timeout, denial, model rerouting, malformed protocol, output or
usage stop. There is no fixture, planner or model fallback. The caller receives
stable failure codes without native provider debug text or account identity.

The driver permits at most 16 distinct dynamic call identities, 8 KiB arguments
and results, 4 KiB final text, 512 KiB protocol frames and 64 KiB native stderr.
It records the app-server usage notification and stops above 10,000 reported
tokens. This is an **observed usage stop**, not a provider-enforced token ceiling
or a dollar invoice; a provider response may cross it before notification.
The configured model is recorded separately from provider identity, which this
app-server seam does not establish and leaves null. No immutable model snapshot
or measured LIVE availability is claimed.

Tool definitions must use allowed Engram names and closed required object
schemas, including nested objects, array items, alternatives and local references.
Remote/recursive references and unsupported schema keywords reject before startup.
Host JSON Schema validation rejects forged/unknown fields before the
authenticated handler runs. The installed dynamic-tool transport advertises
`strict: false` to its provider; host validation is therefore the enforcement
point. This adaptation of the operator-selected Codex path preserves the
closed intent contract but is not described as provider-constrained generation.
The handler holds scope and credentials outside model arguments. The mission
owner remains responsible for current authority, revisions, durable operation
IDs and verified outcomes. Driver status COMPLETED only describes a model turn.

Repeated call IDs with identical arguments return the original handler result;
changed arguments under that ID reject. This bounded process-local cache is
not durable mission idempotency or an exactly-once physical-effect claim.
Handler failures return TOOL_UNAVAILABLE; possible committed work must be
reconciled through its original owner identity.

Each activation starts in an empty private directory with no previous thread,
response ID, transcript or summary. Environment/skill/project instruction
injection, built-in execution/browser/apps/plugins/memory, and the configured
MCP servers are disabled. Empty runtime environments/workspace roots and a
named restrictive profile are checked on thread creation. The profile is not
claimed as a separately proven OS sandbox. The pinned native skills helper
remains advertised, but its catalog is empty and raw-path reads reject.

LIVE checks `account/read` without refresh and requires ChatGPT authentication;
an API-key login is refused. API/DB keys and outer thread identifiers are not
in the child environment. Local fixtures additionally use the documented
[ephemeral credential store](https://learn.chatgpt.com/docs/auth#credential-storage)
and verify a null account before their first request. The fixture endpoint must
be literal `http://127.0.0.1:<port>`, with no path, userinfo or query. No real
credential is sent to that endpoint. Earlier 401 qualification exposed three
requests with the default cached-auth behavior; the ephemeral-store correction
reproduces one bounded request for each 401, 429 and 500 fixture. Those failed
attempts remain in the evidence; background authentication traffic in that
earlier profile was not separately traced.

## Executed checks

`just swarm-test SW-11` now runs seven durable-budget and fifteen driver tests.
Provider-boundary cases use the actual pinned app-server with a local forced
Responses fixture. One cleanup regression substitutes an actual forked OS
lifecycle peer at the external process-creation seam; it does not claim native
model behavior. Pre-start rejection cases launch no process. The runner explicitly
prints `LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE`. The locked workspace `.venv` is
required; no implicit install/download occurs. JSON Schema is an explicit
locked swarm runtime dependency, reusing the existing 4.26.0 pin.

The cases cover original call correlation, fresh process/thread creation,
forged authority/state fields, ten forbidden native tool paths, process timeout
and reaping, oversized output, observed usage stop, missing budget, nonlocal
fixture refusal, duplicate calls, changed-argument conflicts, binary pin
refusal, and bounded 401/429/500 responses without private error text or fallback.
The budget suite separately exercises real process contention, crash charging,
short refund writes, retained corruption and overrun handling.

Development command receipts, failed attempts and source hashes are retained
in the [evidence manifest](evidence/SW-11-driver-20260917.manifest.json).
The [review correction evidence](evidence/SW-11-driver-review-20260917.manifest.json)
retains both independent reviews and red/green reproductions for nested schema
closure, replacement of the original binary and an exited leader with a surviving
child holding pipes open. All 22 tests passed in 60.703 seconds after the fixes.
Remaining work is actual scoped mission handlers, concurrent fleet orchestration,
shared-budget launcher lifecycle, follow-up review, fixed root gates, real
model preflight, G1 and full campaign acceptance. Local provider fixtures prove
none of those LIVE or physical outcomes.
