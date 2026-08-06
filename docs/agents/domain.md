# Agent domain routing

## Canonical vocabulary

Use [`docs/glossary.md`](../glossary.md) as Engram's single domain glossary.
Do not create a parallel `CONTEXT.md` or `CONTEXT-MAP.md`. Check terminology
against the glossary, protocol definitions, and product specification before
introducing a new public name.

## Decisions

- Use [`docs/adr/`](../adr/README.md) for hard-to-reverse local implementation choices
  that involve a real trade-off and would surprise a future maintainer.
- Use [`docs/rfcs/`](../rfcs/README.md) for public EMP or semantic changes, breaking
  compatibility, locked product/safety/security/privacy decisions, material
  public architecture, or governance.
- Use the templates and acceptance process already in those directories. The
  templates bundled with third-party skills are reference material only.

Machine contracts under `proto/`, `db/`, `api/`, and `config/` remain
normative. If code, prose, requirements, and machine contracts disagree, stop
and report the exact conflict rather than choosing a weaker meaning.
