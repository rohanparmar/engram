# SW-35 property counterexample byte stability

The required root suite failed at the existing property runner's exact-byte
comparison for its persisted minimized counterexample. This bounded gate repair
preserves M2-011's requirement that shrunk counterexamples persist as fixtures,
its independent replay assertions, and the existing tracked fixture byte for
byte. It does not change a canonical mission, policy, simulation or protocol.

The workspace feature tree shows Cedar enabling `serde_json/preserve_order`.
Under that unified feature, JSON objects retain declaration/insertion order;
the standalone default build used sorted object keys. On clean `75601af7`, the
unchanged fixture test reproduced the original failure with that dependency
feature enabled. The default package's ten tests passed in 13.105 seconds.
This separates serialization order from a changed fixture or nondeterministic
shrinker. The original full-root failure at `ed8e1868` (exit101,3466.330081s)
and the focused RED are retained losslessly.

The shared property-harness `json_bytes` helper now converts the serializable
value to JSON, recursively sorts object keys using the installed serde_json
operation, then emits the same pretty format and final newline. All callers
use this one helper for report, manifest and counterexample bytes. Object values
and array order remain unchanged. No fixture or assertion changes were needed.
The fixture SHA remains
`4082beb1f0590f2f527616d0b359bfb24b344af6eb65e12d0f68a9f589562177`.

Actual final checks on the same source: all ten package tests passed with
`preserve_order` in8.561602s and default features in6.873968s; strict feature-
enabled package Clippy passed in13.183461s; workspace Rust formatting passed.
The packet at `tests/swarm/regression/evidence/property-canonical-order/receipt.json`
contains14 scanned stored/raw pairs and six final source pins. Baseline/GREEN
wrappers record equal before/after source pins; the initial focused RED was
observed on clean source and retains its original output but has no separately
captured pre-run inventory. No claim is made that the focused suite is a new
full-root pass. Both-axis review and the coordinator's final combined
`just fmt`, `just lint`, `just test` remain pending at this freeze.
