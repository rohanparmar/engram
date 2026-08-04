# Architecture decision records

ADRs record durable implementation choices that stay within accepted Engram
protocol and safety semantics.

## Process

1. Copy [`0000-template.md`](0000-template.md).
2. Use a temporary number while the change is in review.
3. Record context, decision drivers, credible alternatives, consequences,
   compatibility, security, validation, rollout, and rollback.
4. A non-conflicted maintainer assigns the next number and records the outcome.
5. Keep accepted, rejected, and superseded ADRs in Git history.
6. Supersede an accepted ADR with a new ADR; never silently rewrite its choice.

Use an [RFC](../rfcs/README.md), not an ADR, for public EMP or semantic changes,
breaking compatibility, locked product/safety/security/privacy decisions,
material public architecture, or governance.
