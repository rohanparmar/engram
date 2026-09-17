Spec review — native HTTP integration

Base: f3539388dcd401150e99fa22466979ae95140e96.
Head: c6da355f5529d1f6f5eb38f543f0ba4291de202d.
Reviewed `git diff f3539388...c6da355f` and the single-commit log. Read-only; no tests or builds rerun.

No new implementation defect or scope creep found in this delta.

INTERFACES §1 requires identities from “authenticated process/transport configuration, not model JSON”; §4 requires “gateway/server monotonic clock + boot generation.” `gateway.rs:43–80` keeps credentials, initialized scope/configuration and robot binding in trusted state, establishes a new authenticated connection for each sample, and measures age before handshake. Existing `sample_session` checks boot, complete observation scope, run/epoch/dt, configuration and native status before constructing GatewaySession. The HTTP caller retains its one-second timeout and 250ms maximum sample age. Draft31 (`swarm.proto:638–648`) says “Absence never means safe to dispatch”; absent status remains refusal and native dispatch faults remain faults.

`gateway.rs:254–271` poisons the connection before the first exchange await, restoring usability only after a complete authenticated reply. The retained real-socket red/green demonstrates cancelled exchanges cannot write a second request. This preserves §6’s ordered authenticated transport without implying command recovery or new authority.

FR-AUT-001 requires hardware safety before Cedar/current authority and memory governance. The actual authored-world/TCP/PostgreSQL case retains native dispatch_fault=true after a real checkpoint filesystem failure, then a canonical DENY with EmergencyStop, empty execution ID, exact retained retry and further dispatch refusal. It does not promote AdapterReport text into success (§7).

Evidence verified: archive SHA256 f17162bf5f49c2a5a07ed3770488ce2f3a103847e1e202c023864b7336093dc3; all 504 listed files plus manifest, 11 fixed-source copies, 36 run-source hashes and recorded command/client stream hashes agree. Final native test passes (4.23s; runner14.154s); final client suite has five passes. The post-test change is formatting only; final Clippy passes. Interrupted bootstrap output retention is explicitly limited.

Partial acceptance: SW-13 requires “live Astra -> actual mission API -> actual MuJoCo -> canonical effect -> viewer.” Launcher/model/GPU, successful HTTP effect, operative approval and runtime root gates remain open. The inherited configured-run HTTP P2 is explicitly tracked separately; this commit does not close it. No LIVE/G1 completion claim is made.
