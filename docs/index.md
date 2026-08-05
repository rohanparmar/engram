# Engram documentation

Engram is the open memory, validation, compilation, and authorization layer for
Physical AI. It preserves evidence and history, forms defeasible beliefs,
compiles scoped memory for different planners, and keeps truth separate from
permission.

This site is a contributor guide and generated contract view. The versioned
[product specification](https://github.com/generalrobotics/engram/blob/main/Engram_Product_Spec_v1.0.md),
machine-readable contracts, and accepted RFCs remain authoritative when a
summary differs.

## Start here

- Read the [product principles](product-principles.md) before changing behavior.
- Use the shared terms in the [glossary](glossary.md).
- Understand the [architecture and hard boundaries](architecture.md).
- Apply the [observability and redaction contract](observability.md).
- Follow the [decision process](decisions.md) for ADRs, RFCs, and task evidence.
- Inspect the build-generated [contract reference](reference/index.md).
- Check [supported development platforms](supported-platforms.md).
- Understand the [CI quality gates and evidence limits](ci.md).

## Local documentation commands

```bash
just docs        # strict, clean build below .cache/docs/site
just docs-check  # build plus negative broken-link fixtures
just docs-serve  # localhost preview at 127.0.0.1:8000
```

The documentation build never requires hosted infrastructure. Generated API
and protocol pages are virtual build outputs; they do not create a competing
source of truth or modify canonical contracts.
