# C-02/E-03/E-04 native prerequisite checkpoint

Implementation `2da55685a20334a029a354163055267754e7b4d1`, independently reviewed
against delivered main `6bffec78cd6a8323bb2131a4e43cf61929e9b77a`. Reviewed
campaign checkpoint remains `5a6ad1c`. This report is a later evidence-only
addition, not a new implementation test revision or full campaign acceptance.

The [machine receipt](../campaigns/persistent-memory/evidence/2da5568.json)
retains all ten integration command receipts, actual start/end times, exact
revision and worktree state, exits, output lengths and SHA-256 digests.
The [portable evidence archive](../campaigns/persistent-memory/evidence/2da5568-development-logs.tar.gz)
contains 105 exact source files, including the original author archives, reader,
archive, tree and integration logs, and both independent review reports.
Every archived source stream was extracted and checked against its original
length and hash. Archive SHA-256:
`0e7cb560f156c87c1b513caaa9ed5e970c879ec573e78f9ba09806d7fcf3d9d0`.

## Requirement delta and observed checks

- **C-02.I1/I2 partial:** original native index/archive/AR consumers and the
  explicitly Engram-owned complete tree materialization document are implemented
  at their bounded seams. No Event/protocol/registry/route or native-success
  assertion was weakened. The committed consumer manifest verifies 82 files.
- **C-02.I3/A1/A2 locally tested, still partial:** at clean `2da5568`, 218 core
  tests and two compile-fail documentation tests pass; Python runs 39 tests,
  with 38 passing and one optional-jsonschema skip. `just fmt` passes without
  changing the fixed implementation. Swift/native/joint acceptance is not run.
- **E-03.I1/I3 partial:** exact current-policy DOCUMENT reads, complete ZIP64
  archive/index/member consistency and full retained-range tree verification
  are implemented. Their pure results do not establish a complete ten-document
  Hub owner, current participant consent or completed import effects.
- **E-04.I1/I2 partial:** original native AR identity fields and BODY distinction
  are retained. Python integer `-0` canonicalization is fixed with actual
  collection boundary and mutation tests. This is not ROOMPLAN support, native
  identity qualification or the completed external-mapping owner.
- **Full native formatting/lint/test/persistence acceptance remains incomplete:**
  formatting ran at the fixed checkpoint, but combined `just lint`, `just test`
  and explicit persistence have not run for this native implementation. The
  successful main gate remains attributable only to implementation `178ad3e`.

## Independent reviews

Standards: zero actionable implementation or heuristic findings; both earlier
AR P2 findings are closed. Spec: zero actionable findings in the assigned
prerequisite scope. The reviewers examined fixed `6bffec7...2da5568`, not mutable
author worktrees, and did not rerun builds or tests. Their exact separate reports
and hashes are retained in the machine receipt and archive. Neither review
waives broader task acceptance or establishes current consent/qualification.

## Limitations retained, not relabeled

The archive intentionally preserves mixed author and integration revisions,
genuine REDs and setup failures. In particular the archive author's full lint
failed on migration-history ancestry at its earlier branch; the explicit base
check passed without weakening the shared gate. The native reader remains
unconsumed by the full owner. Its warnings are not suppressed as a shortcut.

The core runner crossed an overnight environment pause. Its start/end span is
not presented as continuous computation or a performance benchmark. The tree
author's supplemental system-Python schema success does not erase the pinned
environment's optional skip. GitHub hosted CI is not claimed.

The post-checkpoint documentation gate found two inherited tree-profile links
that resolved in the repository but failed strict MkDocs rendering outside its
docs root. This evidence-only delivery points both to the immutable `2da5568`
source instead. The failed output and rerun are retained separately from the
implementation evidence; no documentation gate is weakened.
The [delivery-check archive](../campaigns/persistent-memory/evidence/2da5568-delivery-checks.tar.gz)
contains all three command streams and runner receipts: initial docs failure,
formatting success and corrected strict docs success. Its SHA-256 is
`b3145e6d1cf889aea5052082af2c60b043e7062230dcad0cb40b0826a4920305`.

Still required: remaining document consumers and trusted verifier/export
configuration; complete fresh consent and commit-time rechecks; transformed
non-retained leaf materialization; actual source identity, mappings, Claims,
validators/projection and downstream E-06/E-07/E-08 work. Homewalk, Swift,
captured-device, calibrated-model and simulator execution remain not run here.

All ten recovered originals were reverified against the unchanged baseline
manifest. Canonical task/spec files, original statuses and the published
`HOMEWALK_HANDOFF.json` remain unchanged. Homewalk's delivered lock tuple still
names `178ad3e`; this branch prerequisite does not silently advance that tuple
or claim cross-repository acceptance.
