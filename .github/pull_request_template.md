## Summary

Describe the bounded objective, implementation, and user-visible result.

## Acceptance evidence

- Acceptance criteria:
- Exact commands and results:
- Skipped or unavailable checks, with reason:

## Tests

Describe tests added or changed and why they cover the relevant invariants.

- [ ] `just fmt`
- [ ] `just lint`
- [ ] `just test`
- [ ] Task-specific and failure-path checks are listed above.

## Compatibility impact

Describe EMP/API/schema/config/data behavior, generated clients, version
negotiation, migration, rollback, and whether an RFC is required. Write `None`
only after checking affected contracts.

## Safety and security impact

Describe authorization order, deterministic denial, physical effects, privacy
and scope boundaries, evidence retention, degraded modes, threats, and rollback.
Identify required human approvals. Write `None` only with rationale.

## Provenance impact

List the source, license, version or digest, generation method, and redistribution
terms for added code, dependencies, data, prompts, models, fixtures, or generated
artifacts. Confirm that no third-party model weights are bundled.

## Documentation and operations

List docs, telemetry, error behavior, deployment notes, and rollback guidance
updated by this change.

## Contributor declaration

- [ ] Every commit is signed off under the [DCO](../DCO.md).
- [ ] I am authorized to submit all code, data, and artifacts in this change.
- [ ] I have not included secrets, private evidence, unconsented data, or
      third-party model weights.
