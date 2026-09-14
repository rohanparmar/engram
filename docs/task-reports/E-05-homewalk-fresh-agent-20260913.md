# E-05 — Fresh conversational consumer proof

Latest status: actual fresh conversational/withdrawn-context proof PASS at
`c766111b597865f8137c34c5ea255220d8ef4dfb`, with original synthetic producer
bytes and synthetic receiver/HUMAN authority. Full root validation remains
pending after the checkout/bootstrap and test-launcher corrections recorded
below. Physical and Homewalk-owned joint LOOP-A/B remain NOT_RUN.

This bounded verification follow-on starts at
`a2d7af3d631e153fe48207bc5fd3aa1ac95d5aa1` (draft PR234). Its full gate remains
pending independently; the receiver and installed command behavior are unchanged.
The explicit assignment requires an empty-conversation agent to use authorized
public reads and exact evidence, with withdrawal visible and no retained-answer
fallback. Campaign E-05/E-17, the shared fresh-memory command contract and the
existing source/HUMAN image/evidence contracts govern this work.

The agreed seam is a trusted test host fixing API, Scope, installed executable
and private stdin credentials while accepting only a query name/ID or returned
evidence IDs from the conversational consumer. Synthetic HTTP checks cover its
input/output boundaries. The actual configured-receiver journey will expose
this host only through an explicit per-run opt-in, after deterministic public
query/evidence checks. A second empty conversation after public withdrawal must
receive denial without the earlier conversation or protected tool results.

The original 2271 source bytes, newly synthetic HUMAN/receiver authority,
configured runtime, fresh model consumer and Homewalk-owned joint acceptance
remain separate evidence classes. No clock certainty, metric/model qualification,
identity correction/reversal or physical result is supplied by this follow-on.
Fresh conversational proof and joint LOOP-A/B are currently NOT_RUN.

## Implementation and narrow receipts

The per-run host uses the existing `engram-memory` command in a fresh bounded
process. Its private operator context fixes executable/API/Scope/credentials;
model arguments can select only query name/ID or evidence IDs. Query JSON is
unchanged. Evidence returns the existing item plus a new private MCAP path only
after all current public reads succeed. Denied or unavailable public reads return
no facts or new artifact. Host output failure after an authorized evidence read
retains the completed private artifact, as the installed command contract requires.

Synthetic HTTP host tests: query RED (missing host, 1 failure in 0.508 s) then
GREEN (1 pass in 0.754 s); evidence RED (unsupported operation, two subcase
failures in 1.689 s) then both tests GREEN (2 pass in 2.057 s). Logs are
`/tmp/engram-fresh-agent-tool-red.log`, `-query-green.log`,
`-evidence-red-2.log` and `-green.log`. The earlier evidence attempt's two
`KeyError` failures were a test-authoring mistake in the assertion-ID path,
not a behavioral RED; the existing item uses `effects.assertion_event_id`.

The existing configured image-history journey now has an explicit opt-in
checkpoint after cold-Hub public query/evidence verification. A fixed private
launcher lets a new conversation use the actual installed package. Following
the first phase, the fixture rechecks a public read, withdraws consent through
the public operator, proves query/evidence denial, and waits for a separate
empty denial conversation. Both phases are bounded; unchanged capability
expiry and canonical row inventories distinguish withdrawal from timeout or
state mutation. The shared client specification defines the exact runner
procedure. A barrier completion is not a model receipt.

No production protocol, runtime, schema, dependency or accepted policy changes.
The new checkpoint and the full root gates are not yet exercised at this
entry; no live conversational result is claimed.

The formatted host tests pass both cases in 1.798 s
(`/tmp/engram-fresh-agent-tool-formatted.log`). Root `just fmt` passes
(`/tmp/engram-fresh-agent-fmt-2.log`); its first attempt failed to resolve the
nested Rust test module, corrected with the repository's explicit `#[path]`
convention. C-02 records 606 files. The initial frozen pnpm installation stopped
at its esbuild lifecycle-script approval prompt; its generated workspace
placeholder was removed, and `pnpm install --frozen-lockfile --ignore-scripts`
passes using the cached pinned packages. No lifecycle script or dependency
policy was approved or changed. Lint, compiled receiver proof and full test
remain pending while the base PR234 full database gate runs alone.

## Review correction: host output loss

At fixed candidate `1a6bcc4bec6ed07b8b85d2d3d9f07f14c1955d0a`, all 187
Homewalk Python tests pass in 75.142 s
(`/tmp/engram-fresh-agent-python-1a6bcc4.log`). Standards review then identified
the host's own closed-stdout boundary: both real subprocess query/evidence
subcases return exit 120 with an untyped interpreter-shutdown diagnostic instead
of the intended typed exit 1. This RED is observed in 1.131 s in
`/tmp/engram-fresh-agent-output-loss-red.log`.

The host now uses the existing installed command's stdout redirection on its
error path, preventing the second flush. All three host tests pass in 2.927 s
(`/tmp/engram-fresh-agent-output-loss-green.log`), including exact typed failure
and preservation of the already authorized mode-0600 evidence artifact after
host output loss. The report and shared guide explicitly distinguish this from
denied/unavailable public reads, which create no new artifact. No production
SDK or receiver behavior changed.

## Review correction: bounded checkpoint publication

Spec review at 1a6bcc4 also identified blocking/unlimited completion reads and
ordinary partial-publication races. The real filesystem regression reproduces
rejection of a valid incomplete nonce (one failure, 0.00 s after the initial
80-second single-job compile) in
`/tmp/engram-fresh-agent-completion-partial-red.log`. Ready JSON is now published
atomically, and the existing rustix dependency opens completion files with
nonblocking/no-follow flags, requires a regular file, reads at most nonce length
plus one, and waits through a matching partial prefix within the phase timeout.

Both compiled handoff tests pass in 0.01 s after a 12.52-second build:
`/tmp/engram-fresh-agent-completion-green-2.log`. They cover missing/partial/full/
wrong completion bytes and real FIFO/symlink rejection without a writer. The
first GREEN attempt did not compile because rustix's `mkfifoat` is unavailable
on macOS; the test now uses the observed `/usr/bin/mkfifo` host utility. That
compile failure is retained in `/tmp/engram-fresh-agent-completion-green.log`.
Production dependencies and behavior remain unchanged. Database gates are
serialized; this focused compile/test uses one build job and no database.

Initial fixed-point reports are
`/tmp/engram-fresh-agent-standards-1a6bcc4.md` (P2 output loss, P3 artifact wording)
and `/tmp/engram-fresh-agent-spec-1a6bcc4.md` (P2 output loss, P2 file handoff).
Correction review closure, full gates and actual conversational evidence remain
pending. The completion nonce alone is still not a model receipt.

Both review axes close with zero unresolved findings at
`22a20c3c07f3ea4edaa8964ae45f010c1bfde64c` in the corresponding
`/tmp/engram-fresh-agent-{standards,spec}-22a20c3.md` reports. Root fmt4 passes.
The first root lint then stops at Clippy's unnecessary debug-formatting lint in
the generated launcher (`/tmp/engram-fresh-agent-lint-22a20c3.log`, exit 101).
Paths now use JSON string serialization, which preserves required Python string
quotes and escaping instead of adopting an unquoted display string. Draft PR235
publishes the reviewed checkpoint with its remaining gates/proof marked pending.

The launcher correction at `1ff6fbc1492b4fcbcb9f49e99b95a5504654d944` passes
root lint (`/tmp/engram-fresh-agent-lint-1ff6fbc.log`, exit 0); both review axes
close with zero findings. Two actual empty conversations then expose a test
timing limit: both configured attempts fail at the explicit 90-second barrier,
in 142.15 s and 142.03 s respectively, in
`/tmp/engram-fresh-agent-conversational-1ff6fbc{,-retry}.log`. The first name
query succeeds; evidence follow-ups encounter cleanup of the owned receiver and
installation. The second consumer reports NETWORK_ERROR without protected
teaching details. Neither attempt proves completed conversational acceptance or
the withdrawn phase. Raw mode-0600 audits remain in their private temporary run
directories; no completion nonce was fabricated.

The conversational-only phase bound is now three minutes. Its synthetic read
grants are issued for ten minutes, with an upfront requirement for both full
phases plus ten seconds and the existing final unexpired checks. Ordinary tests
retain five-minute read grants. No production policy, token maximum, read
deadline, current permission/consent check or canonical inventory assertion is
changed. The actual failed timed journeys are the RED evidence; corrected
configured execution and reviews remain pending.

## Actual conversational proof at c766111

Both correction reviews close with zero unresolved findings at immutable
`c766111b597865f8137c34c5ea255220d8ef4dfb` in
`/tmp/engram-fresh-agent-{standards,spec}-c766111.md`. Root fmt6 and the
timing-correction lint pass (`/tmp/engram-fresh-agent-fmt-6.log` and
`/tmp/engram-fresh-agent-lint-window-fix.log`).

Two further three-minute attempts fail in 233.18 s and 233.74 s, retained in
`/tmp/engram-fresh-agent-conversational-c766111.log` and its `-retry.log`.
The first loses bookkeeping for yielded tool calls and repeats evidence reads;
its partial audit preserves the missing call outputs. The next completes all
six public reads, but the parent incorrectly compares a selected MCAP projection
to the whole original file and finishes handoff after the deadline. Its late
completion file is retained as a failed attempt; it was not accepted and no
withdrawn phase ran. Neither failure is a completed model proof or a receiver
evidence-corruption finding.

At unchanged c766111, automatic parent audit validation and timely handoff
complete the configured history test: **1 PASS in 241.45 s**, after an 8.09-second
compile, in `/tmp/engram-fresh-agent-conversational-c766111-handoff.log`.
Run `01a09b0f-93bb-7ea0-a1fb-4184d4dbc23c` uses the exact original 2271 archive,
separate synthetic trust/HUMAN assertions and the actual installed memory SDK.
The first fresh agent starts with `fork_turns="none"`; its prompt supplies the
question and fixed tool/audit instructions without the answer, location, IDs,
capabilities or earlier conversation. Six installed public calls succeed: name
query, two ID queries and three evidence reads. Its answer preserves two
matching identities, three HUMAN PROPOSED Claims, initial confidence and
`independently_observed=false`, and cites three current evidence artifacts.

The fixture then checks the public query, performs public withdrawal and proves
query/evidence HTTP403 with no new artifact. A second `fork_turns="none"` agent
receives neither the earlier answer nor withdrawal status. Its fresh query exits
1 with empty stdout and typed HTTP403; its answer reports denial without
protected facts. Parent validation completes at 127.224 s and 55.325 s of the
respective phases. The passing fixture proves both grants remain unexpired,
canonical inventories are unchanged and owned runtime/database cleanup finishes.

Each evidence file is a 63,687-byte bounded MCAP projection, SHA256
`08949cca6a15f5ffcde05f8525e229ddd924060929e7a8dc1ef43d8e522d9bcb`.
Independent parsing compares every selected message's channel, sequence,
log/publish times and exact payload against immutable whole MCAP SHA256
`9b1679089fe7cb4545c8f4fed5b9482151d6ecbe9cd3de4ebaef671c552a6363`;
all seven match. A selected projection is not the whole archive-member file.

Private retained run directory:
`/var/folders/1f/gg52xqbs755b3k4spgjxvmgh0000gn/T/engram-fresh-agent-final-20260913-jz7b8rkt`.
It holds exact prompts/spawn metadata, raw calls/final answers, executed parent
script identities, validated audits and the three evidence files. Authorized
audit SHA256 is `c0759489265e90d688e5969be4de3b348a30f07b8d8c4b924bc5641d7819258d`;
denied audit is `24c03e62b9cc60c02f9b6c876f9b00f4605ef30ba6a25e3bce229a478616c8f9`.
The host context, Scope and launcher were removed; retained artifacts are
historical authorized reads. A nonce alone is never model evidence.

The actual installed c766111 package was captured before cleanup with clean
source provenance: wheel 180,880 bytes/SHA256
`113320b41e84f673dbb299c96b073f2ef97c954afaf3d2c8d5450485ad0dd43a`;
sdist 138,909 bytes/SHA256
`d7e55c6a31f9d5b85313067d00f467935edd99194df3e8c2d0893cce399111ab`;
embedded provenance 14,735 bytes/SHA256
`f0d8ed9a131a8b0368bda0df0921db3b12d73fd0b17be2fd9067b37f4a28df9a`.
These are the consumer run's package identities, not PR234's earlier build.
The public coordination receipt is
https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5653838911.

## Root-gate bootstrap and fixture correction

The first full gate at c766111 stops before database work in four CI-fixture
setup cases (`/tmp/engram-fresh-agent-test-c766111.log`). A five-second narrowed
run exposes the captured diagnostic: `Pinned mise is not cached`. The fixture
intentionally uses the checkout-local cache, absent here despite the outer
shared-cache environment. Copying the existing executable after its exact
SHA256 matches the pinned wrapper fixes all four cases in 17.362 s
(`/tmp/engram-fresh-agent-ci-fixture-cache-green.log`), with no source change.

Both subsequent full attempts stop at generated-file hygiene before database
tests (`/tmp/engram-fresh-agent-test-c766111-retry{,-2}.log`). Moving old bytecode
aside makes the standalone full protobuf gate pass, but the next full run
recreates it. A tight reproduction runs only the three host tests after a clean
generated tree: the tests pass in 2.938 s, then the no-bytecode assertion fails
(`/tmp/engram-fresh-agent-generated-cache-red.log`). The fixture's child command
imports checkout bindings while the host deliberately supplies an empty
environment, losing `PYTHONDONTWRITEBYTECODE`. The fixture now passes Python
`-B` explicitly. This changes only its synthetic launcher, preserving host,
installed SDK and the actual conversational hook. Existing host tests plus the
root generated-file gate exercise the regression. Old cache directories remain
preserved outside the checkout. Corrected root gates/review remain pending.

The corrected reproduction passes all three host tests in 2.957 s and leaves
the generated tree free of bytecode
(`/tmp/engram-fresh-agent-generated-cache-green.log`). Root fmt passes in
`/tmp/engram-fresh-agent-fmt-cache-fix.log`; C-02 still verifies 606 files.
Root lint also passes in `/tmp/engram-fresh-agent-lint-cache-fix.log`
(Clippy 27.14 s). Its bare-Python AppendEvents YAML check and opt-in package
qualification retain the separately documented environment/opt-in limitations;
the full test is run through the frozen ci/docs/conformance environment with
package integration explicitly enabled. Corrected full validation remains open.

## Terminal full-gate follow-up, 2026-09-14

The source remained clean at `97c3b776c8c788ea48999f7077edb2db330d851c`
through both supervised full attempts below. Neither is a full-gate pass.

- `/tmp/engram-durable-gates-20260913/fresh97.json` ended with exit 130
  after 2,279.572 seconds. Its database-image build stalled inside the Docker
  credential helper; an independent five-second helper check also timed out
  while the daemon responded. Only the exact owned helper/build processes were
  terminated. Log SHA256:
  `a42d8447ff7b834d859ee3664e334c2bba8c8f46f91d80aa1baab5de8439297e`.
- A private anonymous Docker client configuration built the same pinned public
  database image successfully without changing user credentials or configuration.
  `/tmp/engram-durable-gates-20260913/fresh97-anonymous-20260914.json`
  then ended with exit 1 after 2,454.298 seconds. Log SHA256:
  `89665c894cda3266979a608fc0d3610ca4386b8607c05d2cace473d2fff3ee90`.
  During migration 0032 for
  `legacy_history_cannot_supply_unbound_json_provenance`, the owned PostgreSQL
  container stopped. Docker VM kernel logs identify a global out-of-memory kill
  of that exact container's PostgreSQL process, followed by dockerd. This is
  recorded in `/tmp/engram-docker-oom-kernel-20260914.json`; the deeper cause of
  the VM's memory accumulation is not established.

The supported `docker desktop restart --timeout 45` restored the daemon.
The exact interrupted projection case passed unchanged in 0.29 seconds via
`bash -x tests/homewalk_demo/projection_guard_postgres.sh legacy_history_cannot_supply_unbound_json_provenance`,
retained in `/tmp/engram-projection-legacy-trace-recovered-20260914.log`.
No runtime fix, resource-limit increase, timeout relaxation, global prune,
factory reset or unrelated volume deletion was used. PR #235 now reports the
terminal failure and recovered narrow result. A complete successful root gate
and physical/qualified/Homewalk-owned joint acceptance remain unverified.

## Repeated Docker OOM and validation headroom, 2026-09-14

The next full run preserved clean source
`748152bf0342b6a7a514c726f9f1dff42a7cbea7` before and after execution. It
finished with exit 125 after 2,528.080 seconds, recorded in
`/tmp/engram-durable-gates-20260913/fresh748-clean-vm-20260914.json`; log SHA256
`b4b900e916300608d101e69a22b5433dd797f7a39d45555b2041183ba715271c`.
All 415 regular site-ledger cases, both actual database-restart cases and 13
projection cases completed. Docker returned unexpected EOF / HTTP502 while
starting the next owned container for
`legacy_history_cannot_supply_unbound_json_provenance`; that assertion did not
run. The guest kernel records a global OOM kill of dockerd at
2026-09-13T20:54:57Z. The retained 59-entry excerpt is
`/tmp/engram-docker-second-oom-kernel-20260914.json`, SHA256
`722e5de1c79b1c4378f859e437ced1f09f2681900ca87c8f896200d446da88e0`.

After verifying no containers were running, the supported Docker Desktop UI
changed its memory setting from 8092 MiB to 16384 MiB and applied a VM restart.
At 2026-09-14T08:52:22Z the engine reported 16,746,119,168 bytes of guest memory,
18 CPUs, no running containers and the same two stopped containers. The
resource receipt is `/tmp/engram-docker-16g-resource-state-20260914.json`.
Existing containers, volumes, credentials, other resource settings, source code
and test deadlines were preserved. More memory is an environment workaround
awaiting validation; it does not establish the deeper cause of accumulated VM
memory or a full-gate pass. PR #235 records the terminal failure. A complete
retry follows serialized personal-runtime checks; joint acceptance remains open.

## Terminal full validation at a074e885, 2026-09-14

The serialized full root gate now passes at clean
`a074e885480017f96a6964d2f13f974b3bffe5e1`. The command was
`./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test`,
using the recorded shared tool cache, private anonymous Docker client and
16384 MiB Docker Desktop memory setting. It ran from
2026-09-14T08:58:36.109881Z to 2026-09-14T10:02:31.340772Z and exited 0 after
3835.227 seconds. Receipt:
`/tmp/engram-durable-gates-20260913/fresh-a074-16g-full-20260914.json`;
log SHA256 `05f0646117b65781cb869ee6d470b7ab4a96d4045edf5633633be84a0a5167e7`.
The supervisor records the identical clean HEAD and empty working-tree digest
before and after execution, and the log ends `Foundation test gate completed.`

All 415 ordinary site-ledger cases, both dedicated actual database-restart
cases, all 35 fresh-database projection cases, telemetry, Python/Rust/TypeScript/
C++ golden conformance and the 256-case property smoke pass. The offline
package/isolated-install integration runs explicitly. The ordinary Rust pass
marks dedicated database cases ignored because the preceding database matrix
runs them explicitly; those markers do not replace the matrix receipts.
The optional `tests/persistent_demo.py` real-services restart case remains
skipped because `ENGRAM_PERSISTENT_DEMO_INTEGRATION` is not enabled; its six
other cases pass. Mise reports four skipped platform lock entries while the
lockfile drift gate passes. Physical capture, empirical qualification and the
Homewalk-owned joint runner remain unrun by this root gate.

The successful retry validates this source under the recorded larger Docker
memory setting. It does not identify or repair the deeper OOM cause, erase the
earlier failures, or qualify personal-device, physical or joint LOOP-A/B
acceptance. The successful c766111b conversational proof and later fixture-only
correction remain distinct evidence pins. This follow-up changes only the task
report and append-only engineering ledger.
