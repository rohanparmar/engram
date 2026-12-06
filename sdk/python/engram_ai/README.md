# `engram-ai` Python SDK

Zero-Docker, zero-Postgres Physical AI memory, bitemporal belief projection, L0–L3 perception guardrails, and signed action authorization.

## 12-Line Quickstart

```python
import engram_ai

mem = engram_ai.local(robot_id="yam-arm-01")
mem.observe("pill_bottle_01", "ProtectedObject", True, zone="zone_b")
belief = mem.query("pill_bottle_01", "ProtectedObject")

decision = mem.authorize("wipe_zone_b", entity_id="pill_bottle_01", zone="zone_b", risk="PROTECTED")
assert not decision["allow"]  # HOLD while protected object is present

mem.correct("pill_bottle_01", "ProtectedObject", False, authority_id="operator_alice", reason="Relocated to cabinet")
decision2 = mem.authorize("wipe_zone_b", entity_id="pill_bottle_01", zone="zone_b", risk="PROTECTED")
assert decision2["allow"] and mem.verify(decision2)
```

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
