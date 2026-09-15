# M3-005: observe complete rejected sync traces

This is bounded maintenance of an existing acceptance test, within the user's
Engram completion request. M3-005 and its unfinished dependencies remain TODO.
It changes only the test harness; production sync, machine contracts, ticket
expiry, transport deadlines and heartbeat reliability policy stay unchanged.

## Observed failure and contract

Conformance run 34659079324/job 103457625661/attempt 1 tested PR head
`d80c65ff21c29957d9c3f4d8932b930011ee03d0`, actual checked-out merge
`bf28aca15d07bfc2d3b08f0cf4ccb7ff216c6e71` over main
`4c434a67f26f92a29d45c78b87ab7e7f858ea780`. Compilation completed, then
`cut_after_put_retries_same_durable_ticket_without_another_manifest` failed:
its combined peer trace lacked one heartbeat among deliberately rejected
reconnects. The trace does not establish which rejected connection lost it.
The Edge library reported 56 passed, one failed. Raw operation 96 is 188,538
bytes, SHA256 `43ff264715f975a3433a441a3b75a74ef9104fc1dbb1a301b5661f9986b862b5`.

The client enqueues its heartbeat locally before checking the retained upload
binding. A binding refusal can close the stream before the peer receives that
unacknowledged heartbeat. The old test also read one shared trace without
waiting for detached peer readers to finish. Local enqueue was therefore being
treated as remote receipt. This is a test observation defect; the failing trace
does not demonstrate a durable-upload defect or successful full conformance.

FR-SYN-001 and the [M3-005 report](M3-005.md) require idempotent replay, exact
retained ticket/completion identities and refusal before another PUT when the
peer, capability or origin changes. The current machine contract has no
heartbeat delivery acknowledgment. The
[Draft sync RFC](../rfcs/proposed-m3-001-sync-protocol.md) separately excludes
heartbeat cadence and reachability leases. This change accepts no new RFC or
protocol semantics.

## Correction and validation

The scripted peer can now signal that its next stream reader has finished.
The affected test awaits that signal under the existing finite transport
deadline before examining the transcript or beginning the next connection.
Normal reader exits explicitly signal completion; panic or cancelled notification
fails the wait. Only the three rejected binding attempts permit either Hello
alone or Hello followed by one heartbeat passing the existing field checks. Any manifest,
completion, Goodbye, duplicate or other message still fails those assertions.

The initial cut still requires exactly Hello, heartbeat and manifest. Recovery
still requires exactly Hello, heartbeat, completion and Goodbye. All original
LocalInvariant, PUT count, ticket count, exact durable ticket/message/trace
identity and acknowledged-state assertions remain.

The actual hosted failure above is the RED. One local invocation of the entire
existing lifecycle suite passed: six passed, zero failed, zero ignored;
0.35 seconds reported test time and 17.049 seconds recorded wall time. Command:
`./scripts/mise.sh exec -- cargo test --locked -p engram-edge --lib sync::client::lifecycle_tests -- --test-threads=1`.
The recorder observed unchanged source during that run: an uncommitted test
delta over d80, client file SHA256
`f452050f42ab908498b26e838d9f07de276e0beb4892ff7a05ad833c76a2ae18`.
Its log SHA256 is
`3e5ff0d9ac3514ab360ba515c10c5bf5758c2cfbd8a1445d10152fcffb90790d`.
An explanatory comment and failure diagnostic were added afterward without
changing the accepted traces; that successor is not substituted for the tested
file identity. Formatting, lint, independent review and hosted full acceptance
follow separately. No repeated-until-green test or local full-suite pass is claimed.

Working receipts and source bodies are retained under
`/tmp/engram-sync-lifecycle-20260912/`; hosted operations remain under
`/tmp/engram-m1-hosted-enable-20260912/operations/`.
[Portable evidence](evidence/m0-002-hosted-validation-20260912/DELIVERY.md)
preserves those source boundaries. This is local software/fixture evidence, not real Homewalk,
device, site or full M3 acceptance.
