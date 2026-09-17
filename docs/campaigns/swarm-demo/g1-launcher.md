# G1 launcher integration

The production launcher composes the authored native world, canonical mission
provisioning, scoped model HTTP tools, native command/report delivery, public
odometry collection, canonical verification and the built browser viewer.

This is development integration, not G1 acceptance. The LIVE driver is explicit,
uses Codex login, and has no fixture fallback. No operative Cedar approval or
LIVE invocation is implied by these files. Construction, energy, wear, service,
replacement and recovery acceptance remain open.

## Local invocation

Use the pinned installed environment and compiled `engram-swarm` binary. Import
the authored scene through the existing asset importer and build `ui/swarm`
using the locked installed tools. Supply a fresh, owned mode-0700 workspace and
an owned mode-0600 JSON configuration containing these fields:

- `workspace`: absolute fresh run directory.
- `scene_root`: exact imported content-addressed scene directory.
- `binary`: absolute compiled `engram-swarm` binary.
- `setup_url`: explicit local PostgreSQL provisioning connection.
- `database_url`: ordinary scoped application connection to the same migrated database.
- `ui_root`: absolute built `ui/swarm/dist` directory.
- `browser_cli`: absolute installed pinned Playwright CLI JavaScript entrypoint.

URLs stay in the private file, never command arguments or model tools. The
backend refuses nonliteral-loopback database hosts. The application account must
use the existing Engram database roles; the launcher does not create a database,
download dependencies or run migrations implicitly.

```sh
PYTHONPATH=.:python:gen/python .venv/bin/python -m tools.swarm.launch --config /absolute/private/launch.json
```

Without `--live`, the world/backend/viewer start without policy activation or
model calls. This is an inspection session. Model tools cannot release a command
without an operative policy. The listener is an ephemeral numeric-loopback port;
readiness reports its viewer URL. Source keys and native capabilities are never
included in that public readiness record.

## Explicit LIVE path

Add `codex_binary`, `budget_path`, and `approval_path` to the private configuration,
then use the same command with `--live`. Always use the same campaign-level
`budget_path` across preflight, retries and rehearsals; it is separate from the
fresh run workspace. Existing operator limits are 1800 cumulative seconds; this
G1 attempt reserves a crash-conservative 300-second window. The separate future
API spend allowance is not used.

The launcher retains `candidate.json` and keeps its exact native boot alive while
waiting for human review. Only after explicit operator approval may the caller
create the owned mode-0600 `approval_path` JSON with the exact
`candidate_sha256`, `cedar_policy_sha256` and `operator_approved: true`.
The launcher never creates that approval record. A changed hash refuses.

The supervisor gets only assignment tools; C1's worker gets only its scoped skill
tools. The backend delivers original canonical commands and signed reports,
collects original public odometry, and asks the existing verifier to decide the
result. A bounded batch of 16 observations after a terminal report avoids expensive
command/history sweeps between stopped samples; it does not establish success. UNKNOWN keeps reservations and is not
silently retried as a different action.

Browser bodies come from authenticated native presentation frames. G1 declares
one enabled robot, six unused/parked robots, 21 bodies and two logical model roles
in LIVE mode. Energy/wear multipliers remain 1; their actual mechanics are not
implemented. Native motion and canonical completion are separate from real GPU
browser acceptance.

## Verification and limits

`tests/swarm/g1/run_launch.py` uses a newly owned test database and actual native
world. Its synthetic policy input is test-only authorization, never an operative
approval. It exercises production HTTP tools and checks canonical task state and
browser-stream state. Existing `tests/swarm/g1/run.py` remains unchanged.

The complete deterministic assignment/action/verification/viewer-stream check
passed in 18.430 seconds overall. Earlier attempts exposed a draft policy that
rejected its post-request revision, a missing ActionOutcome registration and
observation gaps; the fixes preserve canonical verification criteria. The launcher now provisions a private browser state file with the existing
read-only HttpOnly cookie, then starts headed Chrome through the installed CLI.
Anonymous navigation cannot mint a session. The presentation configuration hash
binds retained runtime-configuration.json bytes, including native configuration,
policy candidate, mode, configured model, roles, roster and unimplemented
energy/wear declarations. Approval refusal cases and per-attempt source/binary
attribution are covered by the launcher check.

A real headed-browser regression exposed blocked embedded Spark WebAssembly.
The page content policy allows data: fetches for these bundled bytes while
external network destinations remain excluded. Browser rendering is checked
separately from the canonical task and SSE assertions.

Current startup is fresh-run-only. It retains private identities, candidate,
source journals and provider receipts, but it does not yet implement complete
restart/resume orchestration. A completed model turn or an HTTP 200 is not G1
acceptance. Full root gates, independent review and LIVE/GPU acceptance must be
recorded on the integrated revision.

The corrected deterministic headed-Chrome loop passed in 21.622 seconds with
zero console errors. Visual inspection confirmed the authored Gaussian worksite,
robot geometry and canonical complete state. This establishes this narrow
rendered loop only; no LIVE call or full construction acceptance occurred.
Evidence: `evidence/g1-browser-review-closure-20260917.tar.gz`
(SHA-256 `47fc3cea5cc7ef5f123911a12a05eeb6f5651592c60065867f7c8cf9c85357e1`).
