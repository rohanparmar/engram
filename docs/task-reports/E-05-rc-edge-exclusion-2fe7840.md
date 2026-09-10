# E-05 RC Edge exclusion counterexample checkpoint

Base: `2fe78406c4919ffa3315a21c9d011e1db3604010`.
Branch: `task/E-05-rc-edge-exclusion`. Test/design-only prerequisite;
no production or migration changes in this checkpoint.

The parent explicitly assigned this bounded objective outside campaign
dependency completion. Original E-05 depends on E-04/C-03 and requires actual
source-bound validators/adjudication; neither a lock experiment nor a working
native slice completes that task. Canonical task statuses remain unchanged.

## Observed result

CONTRADICTS and exact Event-target DERIVED_FROM each commit while the proposed
RC reader holds the existing subject Entity FOR UPDATE NOWAIT and all four
cycle-family latches. Actual SUPPORT waits on the held family advisory key and
commits only after reader rollback. The reader sees its Edge count change from
zero to one for each uncovered writer, without releasing its transaction; real
public adjacency returns the committed relation. No Belief/current/history/
projection-outbox effects are produced. This is not a defect claim against the
existing SERIALIZABLE projector.

Fixture sources use actual `SiteEventLedger` signed Event admission and existing
Homewalk HUMAN admission; Claims/Edges use real public canonical owners. The
Event target uses the repository's original 857-byte synthetic MCAP, signed
EvidenceObject Event, actual catalog index and public exact Event/ordinal open
selecting two original messages. No Event-admission/catalog sidecar is seeded by
SQL. The only SQL fixture seed is the existing authenticated tenant/site/Actor/
Entity setup; test control reads PostgreSQL locks at the explicitly agreed seam.

## Exact checks

Run each named case through:

```sh
bash tests/homewalk_demo/projection_guard_postgres.sh <exact-case>
```

| Case under `rc_edge_exclusion::` | Receipt | Result |
| --- | --- | --- |
| `existing_reader_locks_do_not_exclude_canonical_contradiction` |02|Genuine RED of assumed exclusion: writer committed|
| `existing_family_latch_excludes_canonical_support_until_reader_releases` |03|PASS, observed real advisory blocker|
| `existing_reader_locks_do_not_exclude_exact_event_derivation` |06|Genuine RED of assumed exclusion: writer committed|
| Same three cases, explicit characterization assertions |10–12|3 PASS on fresh PostgreSQL databases|
| `cargo check --offline -p engram-projection-engine --test homewalk_guard` |04|PASS; only two existing workspace dev-dependency links added|
| `cargo clippy --locked -p engram-projection-engine --test homewalk_guard -- -D warnings` |13|PASS|

Receipt01 is a test enum-name compile error, not a runtime RED. Receipt05 is an
interrupted pre-main macOS launch stall, not an assertion failure. Its identical
retry06 resumed naturally and executed the genuine counterexample. Scoped
stack/code-signature/log diagnostics are preserved; no security daemon or
protection settings were changed. Concurrent10–13 used separate disposable DBs;
Cargo cache locks serialized compilation normally.

Full root lint/test/persistence and independent Standards/Spec review are not
claimed here; final combined gates belong to root after the separately approved
latch implementation. Counterexample tests alone do not prove that proposed
latch, reader closure, current-consent composition or qualified projection safe.
Exact root formatting and any further checks are in the accompanying receipt
archive. No skipped ignored test is counted as executed.

[Exact development evidence](../campaigns/persistent-memory/evidence/rc-edge-exclusion-2fe7840-development.tar.gz):
31,237 bytes, SHA-256
`17ebd4b2202c2eb7bb2eb5099c439865e8011030c25d2d47bd2f8d34ab345ecb`.
All16 command receipts and39 extracted files verified. Receipt14 `just fmt`
PASS; receipt15 verifies accepted sources unchanged; receipt16 documentation
links PASS. This archive contains precommit development evidence, not a clean
fixed-revision full-gate certificate.

## Compatibility, provenance and next step

Only tests and existing local dev-dependency links change, plus this report and
the [Draft latch RFC](../rfcs/proposed-claim-edge-insertion-latch.md). Existing
0001–0037 migrations, schemas, generated bindings, original source bundle,
validator/replay identities and task statuses are unchanged. Synthetic fixture
origin/license is recorded in the original MCAP expected receipt (Apache-2.0;
no third-party or personal data). No model weights or physical effects.

The next separately authorized step is additive0038 plus real adversarial
exclusion/isolation/privilege/restore checks, not a positive projector. Root owns
shared campaign manifest, full gate registration and ledger integration.
