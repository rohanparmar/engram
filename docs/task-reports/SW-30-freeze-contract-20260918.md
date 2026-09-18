# SW-30 private freeze/capture contract

The SW-30 coherent-cut requirement needs a native owner operation that freezes
mutation before canonical reconciliation and sealing. A terminal effect cut
cannot represent an arbitrary later frozen tick without rewriting its original
report. This additive, unreleased simulation contract therefore gives the trusted
operator a dedicated freeze request and standalone-cut response.

The request binds a UUIDv7 checkpoint identity, exact native configuration and
current generation. Pending authority transition refuses before capture. Once
capture starts, success and failure remain frozen; an exact retry retains the
original cut. The response identifies the original boot, frozen tick, private
cut digest, global report cursor and complete sorted latest-report references
for at most 4096 accepted executions. These are adapter facts, not canonical
success, lease renewal or permission to resume. No model or HTTP tool is added.

Existing field numbers and semantics remain unchanged. Draft descriptor 47 is
append-only and explicitly not released. All four language bindings were
regenerated from the canonical protobuf source using the installed pinned tools;
none were hand-edited. Actual generation passed in 20.282 seconds and the complete
proto contract gate passed in 11.914 seconds, including byte idempotence and
breaking/reservation/negative checks against fixed `f857f296`.

This source checkpoint does not implement the native operation or the Rust
consumer. Native actual RED/GREEN, cross-language canonical reply encoding,
canonical exact-set matching, durable seal/recheck, source reviews and combined
root gates follow separately. New-boot authority and whole-stack acceptance remain
open. No policy activation, provider call, physical dispatch or protocol release
is performed by these declarations.

The Rust canonical reply writer now emits status tag10 before either generation
tag11 or frozen-cut tag12, preserving Python deterministic bytes required for
authenticated transport. A public synthetic390-byte Python fixture reproduced
the mismatch before the change; both old generation and new frozen reply tests
pass afterward. Strict Clippy and Rust formatting pass. The fixture reproducer
checks original-boot fields and a clock above JavaScript safe-integer range.
Actual native authenticated freeze remains in the separate native component.

Development receipts, the actual RED and GREEN, earlier zero-test invocations
and setup failures are retained in
`tests/swarm/restart_full/evidence/freeze-wire/receipt.json`. Zero-test exits
receive no validation credit. Combined root checks remain pending.

Clean fixed `cbc550b0` repeats both canonical wire cases successfully in4.554
seconds wrapper; all13 checked source bytes still equal the fixed Git revision.
This is wire qualification, not native or whole-stack acceptance.
