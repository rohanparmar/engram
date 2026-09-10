# EMP-RFC proposed: Explicit local Homewalk receiving startup

- **Status:** Proposed / DRAFT_NOT_RELEASED
- **Authors:** Engram campaign implementation agent
- **Created:** 2026-09-08
- **Discussion:** `task/E-03-native-startup`
- **Supersedes:** None
- **Superseded by:** None

## Summary

Compose existing native and optional HUMAN owners into the real local Hub with
one explicitly pinned closed configuration. Default startup and existing owners,
routes, source ceilings and protocol identities remain unchanged.

## Motivation

Original E-03 requires extending the real Hub with staged durable import, but
the native owner previously required library/router construction. C-02 assigns
canonical contract creation; E-02 requires server scope and secret protection.
This bounded prerequisite does not satisfy their complete campaign acceptance.

## Detailed design

The complete field, pin, budget, credential and lifecycle contract is
`specs/homewalk-demo/v1/local-receiving.md`, with canonical machine shape at
`config/schema/homewalk-local-receiving-v1.schema.json`. A deep startup owner
retains configuration and composes existing routers. Its private readers and
read-only database preflight expose no caller-set permission Boolean. Native
opaque scope IDs are bound by canonical installation, never UUID conversion.

## Compatibility

Two new paired environment variables are opt-in. No proto, descriptor, migration,
existing five/nine-entry registration, native import HTTP input or HUMAN admission
contract changes. Missing opt-in preserves legacy startup. Invalid opt-in fails
before listeners and never falls back to a fixture. Existing source policy is
append-once and must already match; startup cannot upgrade incompatible policy.

## Security, privacy, and safety

Use separate least-privilege app/receiver logins bound to one literal loopback
socket and observed database identity. Reject privileged flags/memberships and
shared roles, including SET ROLE-capable memberships. The receiver credential
never runs app SQL. Private bounded immutable reads and value-free errors avoid
secret disclosure. Runtime capability, source and current participant-consent
checks remain in their existing transaction-owning implementations. Startup
grants no consent, qualification, physical Authority or executable permission.
No production provisioning, execution, release or empirical qualification is
authorized by this RFC. The recorded user approval and coordinator assignment
cover this bounded implementation and configuration creation only.

## Validation and observability

Public real-process HTTP/stop/restart and actual PostgreSQL tests cover DOCUMENT,
MCAP, default launch, optional HUMAN routing, live withdrawal, missing policy and
hostile files/configuration/roles. Exact RED/GREEN and every failed setup/style
attempt remain in the author evidence. Existing redacted startup error behavior
is reused. The JSON Schema tests establish shape only, never permission.

## Migration

None. Administrators supply existing approved pinned files, installed policy,
source identities/grants and participant enrollment through existing workflows.
To roll back, stop the receiver, omit the new pair and restart; retained Events,
consent, import receipts and policy are not deleted or rewritten.

## Alternatives

An allow-all storage policy, shared privileged login or automatic policy/key/
consent provisioning would change authority semantics. A new HTTP input or
duplicate native transaction owner is unnecessary. Process-global environment
reads inside library owners would hide credential dependencies and weaken tests.

## Unresolved questions

Full staged Claim/mapping/validator/projection effects, hardware/model/scene
qualification, deployment, Swift/native producer execution and joint acceptance
remain separate requirements. Actual HUMAN process Event admission is not newly
claimed by these startup tests. Independent review and integrated fixed full
gates must follow this author lane before bounded delivery acceptance.

## Decision

Proposed and unreleased. Non-conflicted maintainer review, exact integrated
revision and full gate remain required; canonical campaign statuses unchanged.
