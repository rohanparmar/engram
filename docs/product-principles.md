# Product principles

These principles are implementation constraints, not branding language. The
[complete product specification](https://github.com/generalrobotics/engram/blob/main/Engram_Product_Spec_v1.0.md)
is normative.

## Product statement

Engram is the open memory, validation, and authorization layer for Physical AI.
It sits between perception and planning. It is not a vector database, a chatbot
memory tool, a robot operating system, a motion planner, certified hardware
safety, a single VLM, or a cloud-only service.

## Promises

1. **Memory survives the robot.** A site owns its semantic memory across robot
   repair, replacement, upgrade, and vendor changes.
2. **Every belief has lineage.** Evidence, contradiction, time, model and
   validator versions, and dependent decisions remain inspectable.
3. **Memory is defeasible.** New claims do not erase conflicting or stale
   history.
4. **Retrieval is not authorization.** Hardware safety, deterministic policy,
   current authority, memory-validity controls, and planner selection remain
   separate gates.
5. **Any model and robot can plug in.** One canonical memory can be compiled for
   LLMs, VLAs, behavior trees, symbolic planners, navigation stacks, and humans.

## Engineering principles

### P-001 — Evidence before interpretation

Store raw or referenced evidence before derived claims.

### P-002 — History before convenience

Never destroy old facts merely to make current-state queries easier.

### P-003 — Structured core, flexible edge

Use typed core schemas and namespaced extensions.

### P-004 — Deterministic, compact fast path

Do not put a large VLM in the authorization hot path.

### P-005 — First-class uncertainty

Represent `UNKNOWN`, `DISPUTED`, and `STALE` instead of forcing an answer.

### P-006 — Prefer cheap physical verification

When a safe physical observation resolves uncertainty more cheaply than more
model calls, verify the world.

### P-007 — Preserve evidence independence

Agreement among dependent sources is not independent corroboration.

### P-008 — Open protocol, competitive intelligence

Keep schemas and the runtime open while validation and outcome quality improve.

## Non-negotiable consequences

- Models propose claims; they do not write canonical truth or grant authority.
- Events and historical claims are append-only.
- Current beliefs are rebuildable projections.
- World-valid time and record time are distinct.
- Protected physical effects are reauthorized at commit time.
- Critical query, policy, and authorization paths work without public-cloud
  access.
