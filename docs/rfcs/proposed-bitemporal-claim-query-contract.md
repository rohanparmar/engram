# Proposed bitemporal Claim-query contract

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-11
- **Discussion:** Pending
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes the internal and eventual public semantics for M2-004.
Engram must answer two different questions without conflating their clocks:

1. **World time:** when did an immutable Claim apply in the physical world?
2. **Record time:** when did Engram's database recorder stamp that Claim?

The first storage seam queries canonical version-one Claims by one exact
subject and predicate. It supports the two axes independently or conjunctively,
uses exact nanosecond sidecars as authority, uses PostgreSQL projections only
as indexed candidate filters, and returns bounded deterministic Claim-ID pages.
It does not query current Beliefs or reinterpret legacy rows as exact history.
The candidate deliberately does not call record time a durable-knowledge or
commit-time watermark: the current insert trigger stamps before transaction
commit, so those stronger semantics require a later commit-ordered contract.

## Time selectors

A Claim query has one world selector and one record selector.

World selectors are:

- `ANY`: do not filter by world-valid time;
- `AT(t)`: include a Claim exactly when `valid_from <= t < valid_until`, with a
  missing upper bound treated as positive infinity; and
- `OVERLAPS([start,end))`: include a Claim exactly when its half-open
  world-valid interval intersects the non-empty half-open request interval.
  Adjacency alone is not overlap.

Record selectors are:

- `ANY`: do not filter by record time; and
- `AS_OF(t)`: include a Claim exactly when its database-owned record time is
  less than or equal to `t`.

The selectors are independent. `AT + ANY` asks what applies at a world time
using all Claims now stored. `ANY + AS_OF` asks for Claims whose recorder stamp
is at or before a cutoff regardless of world applicability. `AT + AS_OF` asks
which matching Claims carry a recorder stamp at or before that cutoff.

`recorded_as_of` is not the source Event's observed or recorded time, Claim
world-valid start, projection computation time, or arrival order chosen by a
caller. It compares only the immutable database-owned Claim record time.

## Friday-discovered Wednesday scenario

Suppose a Claim is world-valid from Wednesday 09:00 but Engram records it on
Friday 15:00.

- `AT(Wednesday 12:00) + ANY` includes it once the Friday append exists.
- `AT(Wednesday 12:00) + AS_OF(Thursday 23:59)` excludes it.
- `AT(Wednesday 12:00) + AS_OF(Friday 15:00)` includes it because the record
  cutoff is inclusive.
- `ANY + AS_OF(Thursday 23:59)` excludes it, while the Friday cutoff includes
  it.

This is not a correction or last-write-wins rule. The old and late Claims both
remain immutable; lineage and later Belief projection decide their epistemic
relationship.

## Recorder-time limitation and commit ordering

Migrations 0011 and 0013 assign `recorded_at` with `clock_timestamp()` in a
`BEFORE INSERT` trigger. PostgreSQL does not make the row visible until commit.
A transaction can therefore be stamped at 10:01, remain open, commit at 10:10,
and subsequently appear in a query with `recorded_as_of = 10:05`. A Claim-ID
cursor likewise orders visible rows but cannot freeze a historical snapshot
against such a late commit.

Accordingly, this internal candidate defines `AS_OF` only against immutable
recorder time. It does not yet prove "what Engram durably knew at wall-clock
time T." A released durable-knowledge query needs a commit-ordered watermark
or an equivalently conservative post-commit admission receipt. The response
contract must expose that watermark and bind it into continuation cursors. No
caller may use recorder-time pages as an authorization, audit-finality, or
physical-action decision boundary.

## Exact time and indexed projections

Canonical Claim seconds/nanoseconds are authoritative. PostgreSQL
`timestamptz` and `tstzrange` projections are microsecond-granular and may
admit false-positive candidates around nanosecond boundaries. Every query must
therefore use both:

1. an indexable relational predicate, such as `valid_time @> t`,
   `valid_time && interval`, or `recorded_at <= cutoff`; and
2. a lexicographic exact predicate over the corresponding seconds/nanoseconds
   sidecars.

The exact predicate decides inclusion. Code must never reconstruct exact time
from the projection. World-time access uses a partial canonical-v1 GiST index;
record-time access uses a partial canonical-v1 B-tree index. A representative
PostgreSQL 18 `EXPLAIN` fixture must prove the expected index paths before
formal completion; source-string assertions alone are candidate evidence.

## Historical diff

The first storage diff is a recorder-timeline operation. For one fixed
subject, predicate, and world selector, it returns canonical Claims stamped in
the half-open/open-closed record window `(from_recorded_as_of,
to_recorded_as_of]`. The endpoints must be strictly ordered.

Because Claims are append-only, this result is an added-record set, not a
claim that older Claims disappeared, became false, or lost authority. A
general comparison of two arbitrary bitemporal cuts may compute deterministic
entered/exited Claim-ID sets in the pure query domain, but it must preserve the
two cuts and must not label an exited world-valid interval as deleted history.

## Scope, privacy, and compatibility

Every query executes under authenticated tenant, Site, Actor, and exact-purpose
transaction context. The focal subject Entity, every Entity-valued object, and
every returned Claim must be visible under current RLS. Stored privacy,
visibility groups, consent, current Authority, and redaction policy remain
separate authorization work; a query result never grants permission to
dereference evidence or use a Claim for physical action. Every response carries
the explicit `DatabasePreCommitRecorderStamp` basis; it never implies commit
finality.

The canonical seam returns only version-one Claims that fully rehydrate against
their authoritative wires and exact sidecars. Existing version-zero rows lack
exact values, nanoseconds, and canonical receipts. They remain available only
to an explicitly labeled compatibility/history reader; M2-004 must not invent
precision or silently omit them from a purported complete export.

## Bounds and ordering

The initial query requires one canonical subject and one bounded predicate.
Results are ordered by Claim ID, return at most 16 rows, and buffer at most 17.
The exclusive cursor is deterministic but is not bound to the normalized
selectors and is not a frozen database snapshot. It is an internal pagination
primitive, not a portable continuation token. A released cursor must bind the
tenant, Site, purpose, normalized selectors, compatibility policy, and
commit-ordered watermark so cross-query reuse fails closed.
Historical diff runs within one read transaction and is bounded by the same
page contract. Unbounded export, recursive lineage expansion, and bulk analytic
time scans require separate budgeted interfaces.

## Public protocol relationship

Draft EMP already has `TimeScope { world_valid_time, recorded_as_of }`, but it
does not distinguish point containment from interval overlap or define exact
historical-diff semantics. This internal candidate does not reinterpret that
message or hand-edit generated bindings. After RFC acceptance, the public
contract should add an explicit world-selector shape and exact paging/diff
semantics without renumbering existing fields.

The older M6 query-plan prototype may continue compiling current Beliefs. Its
`HistoricalReadModelUnavailable` error remains honest until that generic memory
query is deliberately connected to this canonical Claim seam; M2-004 does not
silently redirect a Belief query to Claims.

## Validation

Acceptance requires:

- exact point-containment and half-open overlap boundaries;
- independent world-only and record-only queries;
- conjunctive world-plus-record queries;
- the Friday-discovered-Wednesday scenario;
- inclusive record cutoff and `(from,to]` recorder-time diff boundaries;
- exact nanosecond refinement around one relational microsecond;
- hidden, cross-tenant, cross-Site, wrong-purpose, and legacy-row exclusion;
- canonical rehydration failure on poisoned projections;
- bounded deterministic paging and diff behavior;
- representative PostgreSQL 18 `EXPLAIN` evidence for world and record paths;
  and
- rollback, restart, and concurrent append/read behavior.

## Alternatives

- **Use only record time:** rejected because arrival order does not state when a
  fact applied in the world.
- **Use only world time:** rejected because late recording must remain
  distinguishable from the interval in which a Claim applies.
- **Use relational microseconds as authority:** rejected because M2-002 stores
  exact Protobuf timestamps and sub-microsecond boundary decisions are real.
- **Query only current Beliefs:** rejected because Beliefs are rebuildable
  projections and cannot replace immutable Claim history.
- **Backfill v0 precision:** rejected because the missing wire and nanoseconds
  cannot be recovered honestly.
- **Treat historical diff as deletion:** rejected because Claim history is
  append-only and world-valid exit is not record deletion.

## Unresolved questions

- Whether the released protocol uses one world selector `oneof` or separate
  point and overlap request messages.
- Whether a frozen snapshot cursor is required before M6 generic retrieval.
- Which commit-ordered watermark or conservative post-commit receipt defines
  durable knowledge time for public history.
- Whether a public historical diff returns complete Claims, Claim IDs plus
  receipts, or a signed immutable query snapshot.
- How the later compatibility reader exposes v0 uncertainty without allowing
  it into exact planning or action decisions.

## Decision

Pending review and approval by a non-conflicted maintainer. This draft permits
an internal feature candidate but does not change EMP, complete M2-004, or
authorize public/production exposure.
