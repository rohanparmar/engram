---
name: domain-modeling
description: Build and sharpen a project's domain model. Use when the user wants to pin down domain terminology or a ubiquitous language, record an architectural decision, or when another skill needs to maintain the domain model.
---

# Domain Modeling

Actively build and sharpen Engram's domain model as you design. This is the
*active* discipline — challenging terms, inventing edge-case scenarios, and
writing the glossary and decisions down when they crystallise. Merely reading
the glossary is not this skill; invoke it when the model itself may change.

## File structure

Engram has one canonical glossary and two decision tracks:

```
/
├── docs/
│   ├── glossary.md
│   ├── adr/
│   │   └── 0000-template.md
│   └── rfcs/
│       └── 0000-template.md
├── Engram_Product_Spec_v1.0.md
├── Engram_Requirements_v1.0.yaml
└── Engram_Agent_Task_Graph_v1.0.yaml
```

Do not create `CONTEXT.md`, `CONTEXT-MAP.md`, or a second glossary. Use the
existing ADR and RFC templates and processes. Machine contracts under
`proto/`, `db/`, `api/`, and `config/` are normative when they define a term.

## During the session

### Challenge against the glossary

When the user uses a term that conflicts with `docs/glossary.md`, a canonical
protocol definition, or the accepted specification, call it out immediately.
Name both meanings and the source of the conflict.

### Sharpen fuzzy language

When the user uses vague or overloaded terms, propose a precise canonical
term. Prefer existing Engram vocabulary such as Event, Claim, Belief,
Evidence, Authority, Scope, Projection, and Decision.

### Discuss concrete scenarios

When domain relationships are being discussed, stress-test them with specific scenarios. Invent scenarios that probe edge cases and force the user to be precise about the boundaries between concepts.

### Cross-reference with code

When the user states how something works, check the glossary, specification,
requirements, machine contracts, and implementation. Surface contradictions
with exact paths. Do not settle a semantic conflict by silently changing code
or prose.

### Update the canonical glossary inline

When a non-breaking term is resolved, update `docs/glossary.md` in its existing
table format. Keep it free of implementation detail; implementation choices
belong in ADRs.

If a new or changed term affects public EMP semantics, compatibility, locked
product/safety/security/privacy behavior, or governance, use the RFC process
instead of editing the glossary as if the decision were already accepted.

### Offer ADRs sparingly

Only offer to create an ADR when all three are true:

1. **Hard to reverse** — the cost of changing your mind later is meaningful
2. **Surprising without context** — a future reader will wonder "why did they do it this way?"
3. **The result of a real trade-off** — there were genuine alternatives and you picked one for specific reasons

If any of the three is missing, skip the ADR. If all apply and the decision is
strictly local implementation detail, use `docs/adr/0000-template.md`. Route
public or locked decisions to `docs/rfcs/0000-template.md` and obtain the
human approval required by the repository.
