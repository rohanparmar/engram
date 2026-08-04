# Decision records

Engram uses three complementary records. None replaces the others.

| Record | Use it for | Authority |
|---|---|---|
| ADR | A durable implementation or architecture choice within accepted public semantics. | The accepted ADR and its superseding ADRs. |
| RFC | Public EMP or semantic changes, breaking compatibility, locked safety/security/privacy decisions, material cross-cutting architecture, or governance. | The accepted RFC plus any required human approval. |
| Engineering ledger | What a task completed, exact evidence, edge cases, operational events, rollback, and future guidance. | Append-only execution history; corrections are new entries. |

## Routing a decision

1. If it changes public protocol, safety semantics, authority, privacy, a locked
   decision, or governance, start an [RFC](rfcs/README.md).
2. If it selects an internal implementation shape without changing those
   semantics, write an [ADR](adr/README.md).
3. Every task still records its implementation evidence and consequences in the
   [engineering ledger](engineering-ledger.md) and a completion report.

An ADR cannot bypass an RFC requirement. An RFC approves a design direction; it
does not prove implementation, pass a release gate, or authorize a physical
effect.

## Corrections and supersession

Accepted history is not rewritten. Fix factual errors with an explicit
correction. Replace an architectural choice with a new ADR that names the old
record. Replace an accepted RFC only through another RFC. Ledger corrections
are appended with the evidence that required them.
