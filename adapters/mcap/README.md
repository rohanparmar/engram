# MCAP adapter

This directory is the future home of Engram's MCAP evidence catalog and replay
adapter (`M1-005`). The implementation task remains `TODO`.

The current lane contains only a deterministic, policy-neutral contract fixture
and its tests. It intentionally does not map MCAP messages to EventEnvelope
evidence selectors. That mapping is blocked on the unaccepted
[MCAP evidence catalog semantics proposal](../../docs/rfcs/proposed-m1-005-mcap-evidence-catalog.md).

## Fixture commands

```bash
just mcap-fixtures        # regenerate committed synthetic outputs
just mcap-fixtures-check  # prove byte identity, shape, and corruption behavior
```

See [`fixtures/README.md`](fixtures/README.md) for provenance, exact artifacts,
and limitations.
