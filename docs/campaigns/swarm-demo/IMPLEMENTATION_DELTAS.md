# Implementation deltas

The original handoff in `source-v1/` is immutable. This file records subsequent
operator instructions and explicit implementation choices; it does not rewrite
the source acceptance cases or claim they have passed.

## 2026-09-17 — Codex as the live driver

The operator asked: "Can we skip the key? You are in Codex and you can just use
yourself as the driver". LIVE implementation will use the installed Codex
authentication and an explicitly identified Codex driver, rather than require a
separate OpenAI Responses API key. The installed CLI was observed as version
`0.154.0`, with `codex login status` reporting ChatGPT authentication.

This supersedes the separate API-key prerequisite in SW-11 and the source
runbook for this driver. It does not authorize reading or exporting auth tokens.
It does not establish model availability, bounded-tool isolation, successful
agent operation, or the G1 gate. Those require installed-process tests.

Keep the selected model `gpt-6-astra`; record the model actually returned,
driver/CLI version, invocation IDs, usage, elapsed time and rate-limit failures.
Do not describe subscription usage as zero cost or infer an API invoice from
token counts. Never fall back to scripts or another model in LIVE. The future
operator configuration must make driver, model, token/call/time limits explicit.

The operator subsequently specified a maximum of USD 100 for later API testing
and said that a separate API key will be supplied the following day. This is a
ceiling, not permission to infer a key source or charge API usage through another
credential. The Codex driver remains separately selected. An operator wall-clock
limit was subsequently specified as **30 minutes total**. The LIVE budget is
1,800 seconds across preflight, retries and rehearsals, retained across driver
restarts. Setup, deterministic tests and local forced-provider fixtures do not
consume this LIVE budget. No LIVE rehearsal or model preflight has run.

All action proposals still cross the scoped Engram mission interface. A fresh
supervisor must have a new process/session and only the immutable mission goal
and scoped tools: no inherited conversation, answer-bearing prompt, raw files,
presentation feed or evaluator state. If the Codex interface cannot enforce
that tool boundary, report that gate as blocked rather than rely on a prompt.

## 2026-09-17 — explicit setup downloads

The operator approved: "Allow pinned setup downloads" for the reference viewer
and locked MuJoCo, CAD and viewer dependencies in isolated local environments.
This permits setup and installed-tool verification. Normal launch/import/replay
must remain independent of downloads and paid world generation.

Candidate native pins are MuJoCo `3.13.0`, CadQuery `2.8.0` and
`cadquery-ocp==7.9.3.1.1` under the repository's Python `3.12.13`. The root
`uv.lock` retains exact transitive resolutions and artifact hashes. Research
alone does not qualify this tuple; actual import, STEP and physics tests are
required. The reference viewer smoke retains its own original frozen lock,
while the port keeps Engram's managed Node/pnpm versions.

## Initial wire representation

`proto/engram/demo/v1/swarm.proto` is an additive, unreleased simulation
namespace. Initial message coverage is the G1 assignment/navigate/park/cancel
path, with states reserved for the complete mission. Later physical skills
will be added with their implemented validators and evidence.

Canonical protobuf JSON uses camelCase fields, base64 raw UUIDv7 bytes and
decimal strings for uint64 values. The handoff JSON schemas were contract
candidates with human-readable IDs; their original examples remain unchanged.
Robot labels such as C1 are presentation aliases for distinct registered robot
UUIDs. Task names remain local to the mission. Revision keys use
`task.<name>`, `robot.<uuid>` and `execution.<uuid>`; never a global heartbeat
revision. A decoded intent grants no authority and cannot set pose, energy,
health or success.

The new simulation control boundary accepts canonical protobuf serialization:
field-number order, minimal varints, no explicitly encoded defaults, duplicate
singular fields or unknown fields. This is checked recursively by comparing the
decoded known message's deterministic serialization with the submitted bytes.
The four generated runtimes are exercised against retained binary goldens; this
rule does not change any pre-existing EMP decoder.

## Existing regression scope

The source excludes the external Homewalk repository, application and runtime.
The requested exact Engram root gates include existing Engram fixtures and
tests for legacy Homewalk-facing interfaces. Running those local regressions
does not make the external application a dependency. No external Homewalk
checkout, app process or data is accessed by the swarm work.
