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
after all current public reads succeed. Failures return no facts or new artifact.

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
