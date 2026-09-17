# Persistent local swarm setup

The additive setup command owns one PostgreSQL container and persistent volume,
uses the canonical migration and database-health scripts, provisions audited
restricted logins, and imports the pinned local scene. It never downloads an
image or dependency, activates an operative policy, or invokes a model.

This is the SW-33 startup slice. Complete checkpoint recovery and replay remain
unimplemented; stopping preserves evidence and database state, but a stopped
native world cannot be replaced by a fresh world under the old mission.

## Private configuration

Use an owned mode-0600 JSON file with these fields. All paths must be absolute
and resolve without symlinks. Keep the workspace path short: the native Unix
socket path (workspace plus `/run/native/gateway.sock`) must fit 103 bytes. The workspace must be fresh, or an exact retry of
the same setup input. Parent directories must already be trusted local storage.

```json
{
  "schema_version": "engram.swarm-demo/local-setup.v1",
  "workspace": "/absolute/private/swarm-run",
  "mode": "DETERMINISTIC",
  "allow_dependency_download": false,
  "database_image": "sha256:EXACT_ALREADY_INSTALLED_IMAGE_DIGEST",
  "binary": "/absolute/engram-swarm",
  "scene_package": "/absolute/authored-worksite-v1/scene-package.json",
  "ui_root": "/absolute/ui/swarm/dist",
  "browser_cli": "/absolute/pinned/playwright-cli.js"
}
```

The database image must contain the repository's required PostgreSQL extensions
and uses the PostgreSQL 18 volume layout. Setup requires installed Docker, the
managed toolchain, and the locked project Python environment. Credentials are
randomly generated once and retained privately before database creation. They
never appear in command arguments, public readiness, browser input, or model
context. Binary, CLI entrypoint and built viewer hashes are retained and checked
on setup retries and startup; a changed installed tuple requires a new workspace. Exact retries verify the retained container identity and canonical
login audit; they do not adopt an unrelated database or rotate credentials.

The existing canonical database audit requires two separate restricted logins.
The app login serves Engram. The second is reserved to satisfy that audit and
is not passed to the swarm runtime or model, and no consent receiver is started.
The standalone swarm provisioner uses the canonical database contract without
importing or invoking the Homewalk application. It changes no migration,
health rule, source policy, or consent decision. An existing unaudited membership
is a conflict, not an invitation to repair or weaken the audit automatically.

## Commands

```sh
just swarm-doctor /absolute/private/setup.json
just swarm-setup /absolute/private/setup.json
just swarm-up /absolute/private/setup.json
just swarm-status /absolute/private/setup.json
just swarm-down /absolute/private/setup.json
```

`swarm-doctor` checks local input presence; it does not claim LIVE availability.
`swarm-setup` creates or resumes its owned database, verifies all migrations and
health, and writes `launch.private.json`. `swarm-up` runs in the foreground and
opens the provisioned browser session. `swarm-down` requests graceful cancellation
of the exact locked launcher process, waits for its owned runtime cleanup, then
stops the database. The volume, private inputs and original journals remain.
A stop that cannot be confirmed fails explicitly rather than killing unrelated
processes. No destructive reset command is provided.

DETERMINISTIC startup is an inspection session: it does not manufacture policy
approval or perform the synthetic test assignment. For LIVE, use `mode: "LIVE"`
and the additional `codex_binary`, `budget_path`, and `approval_path` fields
specified in [G1 launcher integration](g1-launcher.md). The exact operative
candidate still requires human approval before execution. Setup and inspection
consume no LIVE budget. A successful setup is not G1 or full-demo acceptance.

## Verification status

The integrated persistent setup/retry/foreground native launch/headed browser
recording/status/graceful stop/database restart check passed in 24.942 seconds.
The final five-case process lifecycle and integrated check passed in 27.870 seconds
at `4c333aac`, including observed PostgreSQL settings `45s|5s|45s` for statement,
lock and idle-in-transaction timeouts. A subsequent retained-wrapper FIFO fix at
`3d6d7541` passed five focused command/wrapper checks in 1.393 seconds after an
actual failing reproduction. No new full repository suite was run for these fixes.

The last root checkpoint (`2e7d33b2`) passed `just fmt` (4.638 seconds) and
`just lint` (58.804 seconds). `just test` failed after 958.792 seconds in
`original_image_teaching_creates_both_canonical_endpoints_once` (receipt phase 6,
expected 3). The [canonical ordering diagnosis](image-teaching-canonicalization.md)
subsequently reproduced and corrected its cause; the unchanged focused HTTP case
passed in 20.523 seconds. The earlier whole-suite failure remains recorded; no
new full-suite pass is claimed. Full regression checks
are reserved for substantial integration checkpoints per the operator's direction.

Neither setup nor these checks establish LIVE G1, construction, energy/wear,
service or restart-recovery acceptance. No operative policy was activated and
no LIVE model call or budget reservation was made.
Earlier operational setup applied all 49 migrations but correctly failed health
for an unaudited login. That owned database was stopped with its volume retained;
it is not used as a passing setup fixture.

The actual persistent demo workspace was provisioned separately after the FIFO
fix at `3d6d7541`: `SETUP_READY` in 7.045 seconds, no activated policy and zero
model calls. Private configuration is retained locally at
`/Users/rohanparmar/.local/share/engram/swarm/g1a-setup.private.json`.
The installed native Codex binary matches the qualified SHA-256
`4f85982624b3898c8991cb80c0981b2aa71070e3537046c9a95950318a95afcc`.

Reviews: [Standards](reviews/persistent-launcher-standards.md) and
[Spec](reviews/persistent-launcher-spec.md). The two accepted process/file
blocking findings are closed; broader campaign acceptance remains open.

[Closure evidence](evidence/persistent-launcher-closure-20260917.tar.gz):
SHA-256 `16340b3f6467eff5f65ae2372f79b027050e42ac1c8be99d3ea7084f93bf93f2`;
332 manifest-addressed payloads include failed attempts, original recordings,
source preimages, focused checks, reviews and prior root gate receipts.
