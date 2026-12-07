# `engram-ai` Python SDK

Zero-Docker, zero-Postgres Physical AI memory, bitemporal belief projection, L0–L3 perception guardrails, and signed action authorization.

## Quickstart

```python
import engram_ai

POLICY = """
permit(principal, action == Action::"wipe_zone_b", resource);
permit(principal, action == Action::"correct_belief", resource);
"""
MANIFEST, FRAME, ACT_HEX = "a" * 64, "c" * 64, "5b302e312c2d302e325d"

mem = engram_ai.local(robot_id="yam-arm-01", policy_cedar=POLICY)
mem.register_predicate("ProtectedObject", {"type": "boolean"})
mem.set_estop(False)
mem.set_manifest(MANIFEST)

mem.observe("pill_bottle_01", "ProtectedObject", True, evidence_hash=FRAME, zone="zone_b")
mem.observe("pill_bottle_01", "ProtectedObject", False, evidence_hash=FRAME, zone="zone_b")
belief = mem.query("pill_bottle_01", "ProtectedObject")

decision = mem.authorize(
    "wipe_zone_b", target_entity="pill_bottle_01", predicate="ProtectedObject",
    zone="zone_b", risk_class="PROTECTED", estop_active=False,
    manifest_digest=MANIFEST, frame_hashes=[FRAME], action_bytes_hex=ACT_HEX,
)
assert decision["verdict"] == "HOLD" and not decision["allow"]  # HELD while belief is DISPUTED

mem.correct("pill_bottle_01", "ProtectedObject", False, authority_id="operator_alice", reason="Relocated to cabinet")
decision2 = mem.authorize(
    "wipe_zone_b", target_entity="pill_bottle_01", predicate="ProtectedObject",
    zone="zone_b", risk_class="PROTECTED", estop_active=False,
    manifest_digest=MANIFEST, frame_hashes=[FRAME], action_bytes_hex=ACT_HEX,
)
assert decision2["allow"] and mem.verify(decision2)
```

`engram_ai.local(...)` defaults to the pure-Python kernel (`python-fallback`, SQLite WAL + strict Cedar subset + Ed25519 via `cryptography` or dev HMAC fallback). Build the native Rust PyO3 extension (`just build-py`) to run on `rust-pyo3` (`cedar-policy` 4.12 + `ed25519-dalek` + SQLite WAL). The VLA chunk handoff adapters below (`OpenVLAOFTAdapter`, `SmolVLAAdapter`) require the `rust-pyo3` backend.

## 60-Second Zero-Docker Interactive Studio

```bash
python -m engram_ai demo --port 4173
```

## VLA controller handoff

Supply the trusted controller's nonempty world-frame exclusion map, state
version, joint positions and end-effector pose to `gate_chunk`. A signed
`READY` receipt binds the proposed path and reserves the final decision ID.
The preview has no lease. The candidate coordinates are in `proposal.steps`.

Immediately before a simulated control interval, call
`consume_step(preview, candidate_chunk, live_feedback=sample)` with a newly
read `LiveFeedback`. It returns the leading postprocessed row on release and
`None` on refusal. `consume` returns the same row wrapped in a one-row tuple.
Each subsequent interval requires a new gate and handoff. Read the verified
final receipt from `last_handoff_receipt` or its proof using `client.explain`.

The native transaction checks current policy, authority, controls and scoped
memory, verifies the candidate signature, and confirms the controller's plan,
geometry and clocks before committing the final verdict. This is the simulated
handoff point. The caller owns the controller sample and immediate execution.
