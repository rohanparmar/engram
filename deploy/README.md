# Deployment assets

Local Docker Compose and later site orchestration assets live here. Engram's
physical-action hot path cannot require a public cloud.

- [`edge/`](edge/README.md) contains the `engramd` host/OCI candidate.
- [`spire/`](spire/README.md) defines the workload-certificate materializer,
  identity-registration, trust-root, and rotation boundary.
