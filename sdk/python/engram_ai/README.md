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
