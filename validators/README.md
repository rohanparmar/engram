# Validators

This package contains Engram's deterministic M2-005 starter validators. They
are pure Claim evaluators: they return a typed, versioned result and cannot
write Beliefs, grant Authority, authorize an action, or control a robot.

## Shared result contract

Every successful evaluation returns one `ValidatorResult` with:

- a closed `ValidatorKind` and its stable `engram.starter.<kind>/v0` version;
- `SUPPORT`, `CONTRADICT`, or the valid `UNKNOWN` epistemic outcome;
- at least one sorted, deduplicated `ReasonCode` owned by that validator and
  mapped to that verdict; and
- a stable contract-format version and canonical snapshot.

`ValidatorResult::new` rejects empty reason sets, cross-validator reason codes,
and impossible verdict/reason pairs. Its `Debug` output is redacted. The
complete v0 reason-code catalog is pinned by
`snapshots/reason-codes-v0.snap`; changing a spelling, owner, or verdict is a
contract change, not a cosmetic refactor.

The package contract is an internal candidate. Draft EMP
`proto/engram/v1/validation.proto` remains the machine contract until the
later M5 validator SDK task accepts a released cross-language representation.

## Schema validator

`schema::validate_schema` consumes a typed `SchemaInput`:

- `Validated(&Claim)` returns `SUPPORT / CLAIM_SCHEMA_VALID` because the Core
  Claim constructor already enforced the immutable Claim schema;
- `Rejected(ClaimError)` returns `CONTRADICT / CLAIM_SCHEMA_REJECTED` without
  leaking parse detail; and
- `Unavailable` returns `UNKNOWN / CLAIM_SCHEMA_UNAVAILABLE` rather than
  inventing certainty.

Callers must retain the original typed construction error in their own
authorized diagnostic channel when needed; the epistemic result deliberately
does not carry free-form error text.

## Integrity validators

The signature validator accepts only Core's typed integrity-verification
receipt and binds a successful receipt to the Claim provenance's exact source
Event. It supports signature validity only; it does not establish source
registration, truth, or Authority. Missing input is `UNKNOWN` and a rejected
signature or Event mismatch is `CONTRADICT`.

The source-registration validator accepts only Core's typed source-policy
match and independently binds it to the exact source Event. A successful
result is deliberately named `SOURCE_POLICY_MATCHED_LOCAL_CANDIDATE`: it is a
match against one immutable policy snapshot, not proof that registration is
still current, not ledger admission, and not truth or Authority. Missing input
is `UNKNOWN`; policy rejection and receipt/Event mismatch are `CONTRADICT`.

## Temporal and contradiction validators

Expiry evaluates a Claim against an explicit exact timestamp and its
half-open world-valid interval `[start, end)`. The inclusive start is current;
the exclusive end is expired. Not-yet-valid and expired Claims return
`UNKNOWN` rather than pretending temporal inapplicability disproves them.

Exact contradiction is fail-closed: it requires both Claims plus the explicit
typed contradiction relation, exact endpoints, overlapping world-valid time,
matching scope, and the same subject/predicate/unit with unequal exact retained
value bytes. Missing or non-matching inputs remain typed `UNKNOWN`; only the
complete exact case is `CONTRADICT`.

Simple temporal comparison is conservative. Exact scope plus exact proposition
axes and retained value bytes, or temporally disjoint Claims, are compatible
`SUPPORT`; overlapping unequal values remain `UNKNOWN` for later adjudication
rather than becoming an invented contradiction. Exact value equality compares
the canonical Draft `ScalarValue` Protobuf bytes, not derived Rust/prost
numeric equality, so structured JSON signed zero remains distinct.

M2-005 defines only these deterministic evaluations. M5 owns validator
manifests, durable runs, DAG scheduling, evidence/dependency receipts,
timeouts, plugin errors, and cross-language conformance.
