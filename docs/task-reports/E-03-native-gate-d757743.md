# E-03 native/current-consent fixed delivery gate

Implementation: `d757743a82e74f9d6a29dd0a88a2621a89d933a5`.
Integration base: main `6bffec78cd6a8323bb2131a4e43cf61929e9b77a`.
Reviewed campaign checkpoint: `5a6ad1c13aa30cc39367006c5d66719e2ffc5211`.
This is a tested partial owner checkpoint, not complete E-03 or campaign acceptance.

## Delivered behavior

The actual local native reader verifies retained original manifest, index,
archive, tree, consent and export material with installed verifier/export policy
identity and current admission. The native import owner uses the existing exact
v2 journal and reaches REVIEW_PENDING only. Real PostgreSQL tests cover exact
retry, reopen after restart, missing/restored/tampered inputs, bounded work and
consent withdrawal racing native reads and negative receipt writes.

A separately credentialed current-consent receiver has seven closed receiving
schemas, authenticated cumulative history, signed suspension, intrinsic authority
validation even for empty baselines, and transaction-bound current-state checks.
Its six tables retain receiver-only least-privilege access and forced RLS. A
queued deletion request does not prove erasure. No capability grants participant
consent, and neither grants physical Authority.

The provisional, undeployed 0036 migration was corrected before acceptance for
concurrent role creation and dump/restore expression normalization. Original and
intermediate hashes remain in Git and the
[database report](E-03-consent-database-gate.md). Accepted 0001–0035 migrations,
original recovered sources, historical baselines and canonical statuses are
unchanged. Existing E-01/E-02/E-04/E-06/E-07 foundations were not rewritten.

## Exact clean fixed gate

All four commands ran at the implementation above, clean before and after each
command, with no source edits. The [machine receipt](../campaigns/persistent-memory/evidence/d757743.json)
retains the exact argv, environment, UTC intervals, exit codes, byte counts,
SHA-256 digests and original output archives.

| Command | Result | Observed scope |
| --- | --- | --- |
| `just fmt` | PASS | Source remained clean. |
| `just lint` | PASS | Includes strict full-workspace/all-target Clippy. |
| `just test` | PASS | 142 actual PG cases, four-language Event conformance and 256 property cases; 27m 10.755s. |
| `just memory-demo-persistence-test` | PASS | All seven tests, including actual service/database restart; no skips. |

The first fixed full-test attempt failed because hostile fixture worktrees use
the checkout-local ignored tool cache with downloads disabled. The exact pinned
mise executable was absent there. Original stderr, RED probes, checksum-verified
cache preparation and all four unchanged fixture-branch GREENs are retained.
No test, checksum, trust or download policy was weakened. The full rerun passed
on the same clean implementation. Root's earlier complete `just test` also
passed at clean `1a2cc09`; it is separate evidence, not substituted for d757743.

Ordinary Cargo output contains 144 ignored cases. Exactly 142 have separately
observed positive same-name PostgreSQL executions within this full gate. The
external original native example and configured official Rerun CLI tests remain
NOT_RUN. Ordinary persistence reports one opt-in integration skip; the explicit
seven-test persistence gate executes it. Lint's bounded AppendEvents check
reports unavailable PyYAML; the managed full gate separately passes full runtime
OpenAPI conformance. Rust doc-tests are not run by this all-target gate.
Platform-specific tool-lock skips and exact test inventories
are preserved in the final archive. No Homewalk/Swift/device, physical dispatch,
model qualification, live benchmark, real-site or cross-repository acceptance ran.

Subsequent delivery-only formatting, strict documentation/link tests and the
immutable-source/archive audit pass. Their [nine exact artifacts](../campaigns/persistent-memory/evidence/d757743-delivery-checks.tar.gz)
retain commands, outputs and auditor: 7,241 bytes, SHA-256
`c799679c2c7527db6d2cc65a9f1781b6a547f79fce16594d19145206619f01ad`.
The audit verifies all 190 handoff hashes, 184 canonical manifest entries,
ten original sources, 35 unchanged accepted migrations and twelve archived
evidence identities. No non-documentation source differs from d757743. This
paragraph and its archive were appended afterward; the implementation gate
remains tied to the clean fixed source, not a later documentation commit.

## Standards

Independent review covers main→7bcc01a, final integration 7bcc01a→1a2cc09 and
the isolated 1a2cc09→d757743 test-style correction. Zero remaining documented
violations or heuristic findings in this delivered scope. Exact original reports,
diff identities and independently executed checks are retained.

## Spec

Initial combined review found two defects: negative/terminal native receipts
could miss current consent, and empty native baselines bypassed intrinsic
authority checks. Both have genuine retained REDs and independent actual
PostgreSQL GREEN closure at e09648e and cb96715. Final integration and test-style
reviews report zero remaining actionable findings. Original open reports are not
rewritten; these scoped closures do not assert missing campaign features exist.

## Remaining work and Homewalk boundary

The [requirement delta](../campaigns/persistent-memory/REQUIREMENT_DELTA_d757743.md)
records each E-02–E-05 implementation and acceptance row. Native startup/HTTP,
actual external mapping effects with observed-ID proof, source-qualified signed
Claim creation, semantic validator persistence, guarded projection and staged
crash/restart composition remain incomplete. Then connect E-06/E-07 and implement
E-08 freshness-aware compilation and remaining E-09–E-17 requirements. E-17's
receiver is a prerequisite, not end-to-end invalidation.

Homewalk must consume the [exact d757743 lock](../campaigns/persistent-memory/HOMEWALK_HANDOFF.json):
190 file hashes and unchanged descriptor13/18 proto files. Local Rust/Python
fixtures and four-language Event conformance are not Homewalk adoption. Native
producer/receiver interruption, Swift/bridge and complete cross-repository
acceptance must run on its machine and publish its actual consumed revision.
C-02 remains partial and C-03 qualification remains open; blanket approvals do
not create missing empirical evidence. No canonical status is advanced.

## Delivery review closure

The separate fixed documentation delta `d757743...9d754da` received parallel
independent review: Standards zero documented/heuristic findings; Spec zero
actionable findings. Original reports, exact diff/identity, archive and source
audits are preserved in the [delivery review archive](../campaigns/persistent-memory/evidence/9d754da-delivery-reviews.tar.gz):
93,288 bytes, SHA-256
`079af6bf56527c93c4038e30cde24c9561454f9f220ee12ca57f0fc4c393615f`.
The Standards report digest is
`c78ef0b8448e6e5c3fb665eaa31f42ce215d74ef44aaff305f6f620581982a84`;
Spec is `cfb516f0ae7e850dbe01f1d9d82462f9ece90c19c75f6c640197166a6a987f0a`.
These reviews audit delivery claims, not new execution or full campaign acceptance.

The same archive preserves root's supplemental 32-member byte-for-byte audit:
two checker failures from Rust test-name qualification assumptions (04/05), then
06 PASS using the exact test name or its module-qualified suffix. Original
checker versions and all outputs remain; no implementation/test/evidence bytes
were changed. The corrected audit independently verifies all 142 named PG results.
