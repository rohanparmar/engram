# E-07: atomic exact world-record diff prerequisite

Status: bounded internal implementation with focused PostgreSQL evidence;
combined integration gates pending. E-07 remains incomplete.
Base: `7fecf13c4ca4da15afb28200e7c7b50b785116ca`.
Implementation commit: `ddd6cd65806f5ad2d4a3a53503d6fe4ff8bf866c`;
subsequent bounded-copy correction: `bb5b93a57a5860d4129243d766fbc053d09aa506` (both DCO signed).

The existing canonical world reader could select one current or historical
record cut. Calling it twice for a diff could observe a concurrent projection
between transactions. The new `WorldDiffRequest` and `read_world_memory_diff`
read two strictly ordered exact record cuts using one read-only repeatable-read
transaction, one complete caller scope and one read timestamp. Both cuts reuse
the existing verified canonical replay loader. The existing single-read wrapper
uses that same private transaction-owned loader without changing its contract.

Each cut retains up to32 complete distinct keys, exact seconds/nanoseconds,
independent half-open world-time selection and canonical replay input limits.
Equal/reversed cuts, cross-context keys and malformed/bounded requests are
rejected. Missing keys remain explicit. Any unavailable parent or corrupt later
cut fails the whole result; a valid first half cannot escape as partial success.
Current reads still verify the materialized pointer; historical cuts remain
independent of that mutable pointer. No canonical rows are written by reads.

This is the next internal E-07 prerequisite, not a new HTTP operation or a C-02
protocol release. The existing draft DTO declaration does not grant a public
route. Callers still require authorization for every complete scope. RLS and
this snapshot do not supply current consent, source freshness, Homewalk
qualification, lifecycle authorization or action permission. No migration,
policy, optional native runtime, model promotion or Hub dependency reversal is
introduced. The prior E-07 report and planning sources remain intact.

## Observed focused evidence

The root coordinator ran all Cargo/PostgreSQL commands with source hash receipts;
the author ran formatting and static manifest/shell/diff checks only.

- Initial public-interface RED: expected missing diff type/function E0432,
  exit101, 15.771s. No production implementation existed at that checkpoint.
- Exact-cut/bounded-key unit: PASS1 test, 2.461s command.
- Exact-cut PostgreSQL tracer: PASS1 test, 7.393s command/0.64s test. Adjacent
  nanoseconds and exact boundary inclusion, Booleanfalse and half-open expiry,
  current/history compatibility, shared read_at and full table hashes.
- Initial concurrent fixture: FAIL11.730s. Its additional claims RLS scheduling
  policy was correctly rejected by the immutable source-visibility guard before
  the intended pause. This receipt is preserved, not treated as a reader defect.
- Corrected Entity-RLS concurrent fixture: PASS1 test, 7.538s command/0.68s test.
  Actual pg_blocking_pids proves the reader pause; a real canonical projector
  commits revision2 before the gate releases. Both original cuts retain revision1;
  a fresh diff sees revision2. No production hook or guard bypass was added.
- Corruption/visibility/current-pointer PostgreSQL: PASS1 test, 8.198s command/
  0.74s test. Coherent later-cut output tampering fails all-or-none; a hidden
  Entity parent rejects a multi-key request; current-pointer corruption rejects
  current while verified history remains readable. Privileged hostile corruption
  is restored before assertions and never creates positive qualification.
- Actual signed Homewalk guard: PASS1 test, 7.526s command/0.62s test. Genuine
  legacy projection first reads successfully. A genuinely admitted Homewalk
  Claim linked through the canonical relation owner makes both current and diff
  refuse generic unqualified lineage. Full canonical row hashes remain unchanged.

All three ignored world PostgreSQL selectors are in the default site-ledger
suite; the Homewalk negative is in the default projection guard suite. C-02
canonical generation includes both new test files and verifies333members.
Transaction SQL and replay logic remain unchanged since the first tracer GREEN.
A final resource review found the constructor cloned arbitrary input before the
existing32-key validation. The correction consumes the first target vector and
clones only its validated bounded keys. The exact constructor unit passed again
(5.758s command); focused Clippy passed against the same frozen source. No
allocation test framework or additional production interface was introduced. This does not replace final combined
fmt/lint/test, required compatibility evidence, or fixed-source dual-axis review.

The [runtime/review archive](../campaigns/persistent-memory/evidence/atomic-world-diff-20260910.tar.gz)
and its [SHA256 manifest](../campaigns/persistent-memory/evidence/atomic-world-diff-20260910.sha256)
retain exact command/environment/source hashes, original logs, actual failure
receipts, root runners and both independent review axes. Archive member
`PROVENANCE.json` records original paths, sizes and member hashes; each member
was checked byte-for-byte against its original and constrained to safe regular
relative paths. No private captured frames or third-party model weights are added.

The [prior E-07 report](E-07.md) and the
[world-memory RFC](../rfcs/proposed-persistent-world-memory.md) retain their
original status and boundaries. This successor is additive evidence, not a
replacement specification or a new architectural acceptance.


## Review and delivery limits

Independent Standards and Spec reviews cover the fixed source and the final
annotation/manifest and bounded-copy deltas. The initial pre-review missed the
claims-policy gate incompatibility; its correction and actual failing receipt
remain archived. Focused Clippy initially rejected the race test length; the
function-local justified allowance preserves the ordered audit and all runtime
assertions. Corrected Clippy passed; no check failure is relabeled as a pass.

Narrow repository-aware documentation links pass. Strict MkDocs build passes
(1.60seconds). All54 archive members pass safe-path and exact-original-byte
checks; the archive is27,910bytes with SHA256
`e9bf9622c37745a485c522f1d411451e14e60bca9b30906a5d1c9390ccecc7f3`.
The documentation successor preserves every non-documentation source file from
`bb5b93a` byte-for-byte. `git diff --check` passes.
Full `just fmt`, `just lint` and `just test` are intentionally not claimed for
this branch; the root coordinator owns their combined integration run. The
branch stays a draft stacked prerequisite until those gates and integration
review are complete. Rollback removes this additive internal API and its test
suite registrations; there is no data migration or new dispatch behavior.
