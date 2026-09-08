# E-05 generic projection downgrade refusal prerequisite

Source base: `a82b3f6c2a48bddc85d7acdeaeb883d21e464c7b`.
Reviewed campaign checkpoint: `5a6ad1c13aa30cc39367006c5d66719e2ffc5211`.
Branch: `task/E-05-homewalk-projection-guard`.
This is a bounded safety prerequisite under explicit assignment, not E-05 or
campaign acceptance. Canonical task statuses and recovered source hashes are unchanged.

## Delivered scope

The generic PostgreSQL projector refuses unqualified Homewalk-derived and
ambiguous source Claims without changing starter validator meanings. The same
source refusal applies to Unchanged, read-only rebuild/world reads, real
correction-owner propagation and deferred database persistence. A generic
correction still commits its canonical history but remains pending projection
when its source ancestry requires qualification. The
[reviewed design](../rfcs/proposed-homewalk-generic-projection-refusal.md) records
the exact privilege split, bounded traversal, conservative visibility refusal
and historical compatibility tightening.

## Runtime evidence

All tests use disposable PostgreSQL, actual signed/admitted Events, canonical
Claims and actual lineage. The initial genuine public RED is retained in
`03-public-projector-red.log`: four actual generic Supports yielded a changed Homewalk
Belief, while the ordinary-source control worked. Its SHA-256 is
`8d211e0691d69ef0265011099a209e63c5803189e8b66e5688ff000fcececcd0`.

Further genuine REDs cover correction ancestry, capture-producer ambiguity,
hidden-anchor classification, hidden incoming Edge rebuild, direct application
SQL v0 output, historical compatibility, wildcard v0 output, snapshot-only
Homewalk lineage and a historical wildcard invoker anchor. Failed fixture and
compile attempts are retained separately and are not runtime REDs. Attempt 07
passed an overly broad error assertion and masked a SQL error; it is explicitly
not accepted as origin-check GREEN. Later tests assert exact error classes.

The existing seven-profile PostgreSQL regression additionally exposed an
unscoped administrative trigger probe (68), corrected by applying the existing
application scope before deferred evaluation, without relaxing its three exact
corruption assertions. Attempt 69 records the accepted ACL denying an app-role
administrative no-op UPDATE; scheduling remains privileged. Attempt 70 then
exposed an unnecessary mutable-current visibility dependency in historical
reads. Removing only `beliefs_current` from source completeness preserves the
existing historical read and current-pointer assertions; an explicitly hidden
legacy current parent still refuses new history.

Observed targeted positives include ordinary projection and exact hash/retry,
readonly rebuild/world read, genuine pre-0011 source-bound Claim compatibility,
actual Inspector PROJECTED/normalized-history/UNCHANGED, actual generic
correction projection, and fresh migration plus full dump/restore. Negatives
cover missing/duplicate/malformed known history lineage, new broad-purpose
history, revoked/expired historical capture grants, restrictive and unknown
permissive policies, privilege bypass, cycles and cross-key aggregate Claim
budgets. Every receipt records exact argv, environment, revision and dirty state,
UTC interval, exit code, full log byte count and SHA-256.

The final unchanged-source development matrix passed all 21 fresh-database
cases (including real pre-0011 seeds and dump/restore). The database metadata
version advances to 37 solely for the additive migration; EMP/release versions
and starter/validator/profile identities remain unchanged.

Development logs/receipts are retained in the task evidence directory
`/tmp/engram-homewalk-projection-evidence.2ux5n4`; the final signed fixed-point
inventory and archive are handed to the integration owner. This report does not
equate dirty development runs with the final combined clean gate.

## Gate and acceptance boundary

Narrow PostgreSQL tests, formatting and strict target Clippy run in this lane;
the exact final inventory accompanies the handoff. Development `just lint`
attempts 47/51 exposed migration manifest/version wiring, now corrected.
Attempt 53 passes those stages but fails the existing migration-history check:
its current `origin/main` is not an ancestor of this assigned-base branch. The
checker does not consume `ENGRAM_MIGRATION_BASE_REF`; no shared ref or checker is
modified to bypass it. Its supported explicit assigned-base check is retained
separately. This is a failed lint attempt, not a full lint pass.

The integration owner runs
the clean combined `just fmt`, `just lint`, `just test`, explicit persistence
integration and both independent review axes. Until those receipts are joined,
they remain NOT RUN for this bounded implementation revision. Earlier main
gates do not cover this change. No skipped test is promoted to a pass.

[E-05](../campaigns/persistent-memory/sources/DEMO_TASKS.jsonl) still needs its
source-bound validators, full reviewed-Claim lifecycle and all own acceptance
evidence. Qualified Homewalk projection remains NotImplemented. E-04/C-03
dependencies, E-03 COMPLETE, actual Homewalk consumption, device/model/scene
qualification and cross-repository acceptance remain separate. This migration
does not release a new Homewalk wire contract; Homewalk must not use generic
projection or direct SQL as a substitute for the existing staged import owner.
