# E-05 — Fresh conversational consumer proof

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
