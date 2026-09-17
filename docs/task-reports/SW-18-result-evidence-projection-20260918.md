# Bounded full-profile execution result presentation

Source: ASTRA_AND_CAD sections 2 and 3 require scoped bounded observed status and
evidence references; INTERFACES retains canonical evidence and original execution
identity. Full-profile verifier results may contain 512 original observation IDs.
Repeating those IDs in summary and history exceeded the 7168-byte tool HTTP read,
even for one result entry, making original outcome status unavailable to models.

Only trusted full-v6 MissionTools result reads now request the existing 65536-byte
authenticated owner/HTTP allowance and one history entry. Complete generated
protobuf parsing, scope checks, original request/receipt correlation and exact
retry-journal checks run before model projection. Other reads and legacy profiles
retain their 7168-byte boundary; model output remains bounded to 8192 bytes.

If necessary, the model wrapper explicitly lists each omitted observation array
by JSON pointer, count, original outcome/verification IDs and an ordered-ID SHA256.
The digest preimage is UTF-8 `engram.swarm-demo/ordered-observation-ids.v1`, one NUL
byte, then every original 16-byte observation ID in order. It also names the full
raw result protobuf SHA256 and the authenticated audit HTTP query that retrieves
complete originals. Canonical Events, Outcomes, raw parsed result and evidence
arrays are never mutated. Status, original receipt/intent, decision/execution,
report, event IDs and pagination cursor remain visible. The wrapper is explicitly
a compact model view; callers must inspect its omission marker rather than treat
missing arrays as no evidence. Larger non-evidence material still fails closed.

Actual loopback TCP regression reproduced HTTP_RESPONSE_LIMIT with two 512-ID
outcome lists. The compact view passes under 8192 bytes, with exact original
status, handles, cursor and ordered digests. Full-mode retry still rejects a
changed original intent before projection and sends no second POST. Wrong-scope
full replies refuse; legacy oversized replies retain HTTP_RESPONSE_LIMIT.
All 20 MissionTools tests passed in 3.442 s; Ruff passed. Exact RED/GREEN receipts
are in `tests/swarm/agents/evidence/result-projection/`. This is synthetic HTTP
boundary qualification, not native execution or full mission acceptance. No
protobuf contract, authority, policy or canonical evidence changes were made.
