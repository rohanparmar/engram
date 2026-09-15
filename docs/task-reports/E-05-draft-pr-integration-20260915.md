# E-05: reconcile the reviewed draft PR stack

## Objective and source boundary

The user requested review and merge of the Engram draft PRs on 2026-09-15.
This is a bounded integration assignment; no campaign task is promoted to DONE.
The fixed main base is `4c434a67f26f92a29d45c78b87ab7e7f858ea780`.

The Homewalk stack is PR222–236 and PR244–248. Its code was already combined
at `72a160db545a87102d0092a65940e5a273a11a05`, but ten older heads contained
later documentation/evidence commits. Ten signed merges retain every one of
the 20 heads at `cffae4216e07a2e2306510ef328bb1e9fd48ec35`. Its non-documentation
tree equals 72a exactly. Existing ledger bytes are preserved before each append;
PR235's terminal tail appears once, including when PR236's two-parent history
is reconciled. The restored PR233 report preserves its corrected skip accounting.

Separate PR221 was `c3a9a8e640dee5bdfd343dc9897417ff5218ed1d`. Signed local
squash `a8369c6e9c07257b03b5cfaf2035ded272221d42` has its exact tree and a
compliant task subject. Storage repair `29c5330e275f3f479264a50fa7b5480bb6d8c551`
preserves two original review records through deterministic gzip/base64.
Their decoded hashes and all eight indexed review records verify unchanged.
Original PR221 history remains available; this preparation is not a remote merge.

## Resolution of the separate CI repair

The integration combines cff and 29c without restoring superseded startup or
test behavior:

- Keep current hosted budgets, debug settings, locked SDK prefetch and cleanup,
  public SDK documentation, all current test selectors, private-input opt-ins,
  narrower consent fixture roles and completed-database cleanup.
- Retain PR221's exact PostgreSQL-microsecond ticket expiry rejection and its
  exact replay, changed-expiry conflict and no-write refusal regressions.
- Retain bounded peer-completion observation and exact per-session assertions
  in the existing edge lifecycle test. Product transport behavior is unchanged.
- Retain the shared verified projection build phase, all 35 selectors, source
  mutation guards, owned phase-file cleanup and signal-derived child status.
- Add only the existing hosted disk observations to the current root test
  command sequence. The old wheelhouse helper and its test are superseded by
  the current locked prefetch and package qualification.
- Regenerate the canonical Homewalk manifest from the combined source. It
  verifies 690 files; no source digest or generated binding is hand-edited.

Nine content conflicts were resolved against these exact source owners. All
current root test commands remain in order. The complete cff ledger is followed
by the exact separate repair history and this integration entry.

## Review and validation

Independent Standards and Spec reviews cover fixed main through 72a, main
through c3, and the documentation-only 72a-to-cff reconciliation. Spec reports
zero new findings. Standards reports one remaining required-evidence blocker
and no additional source or heuristic finding. Both reviewers independently
verify preservation of all 20 Homewalk heads and the restored evidence.

Preparatory checks observed on the resolved working tree:

- `PYTHONDONTWRITEBYTECODE=1 python3 tests/pg_build_identity.py`: 11 passed
  in 7.428 seconds; includes the actual matrix launcher with an external
  command witness, not execution of its PostgreSQL children.
- Shell syntax checks for the affected launcher/root scripts pass.
- The two-file EOF failure reproduces with exit 2 before the storage repair;
  whole-candidate whitespace passes afterward. Decoded originals pass the
  unchanged canonical secret rules and all eight indexed source hashes match.
- Manifest regeneration and staged whitespace checks pass.
- Root formatting passes through the frozen CI environment. The first
  invocation without that environment stopped because `clang-format` was not
  on PATH (exit 127); it changed no source. The corrected invocation is
  `PYTHONDONTWRITEBYTECODE=1 ./scripts/mise.sh exec -- uv run --frozen --group ci just fmt`.

Resolved-source runtime checks, clean-commit gates, lint and full test are pending.
The existing clean 8fa full-root PASS remains evidence for its exact source;
it does not validate the additional PR221 changes. Final integration review
also remains pending. No checks are silently skipped or relabeled.

## Compatibility, safety, provenance and operations

Ticket expiry now refuses values that PostgreSQL cannot retain exactly instead
of silently storing lower precision. The existing UUIDv7-derived service caller
already supplies representable values. No protocol, migration, dependency,
retention rule, source profile or physical dispatch is changed by the integration.
All code comes from the reviewed Engram branches. Original source/review bytes,
HUMAN attribution, current authorization, revocation and the approved personal
NOT_REQUIRED scope remain intact.

Only one worktree is used. Test cleanup targets owned containers, volumes and
completed test databases; there is no broad Docker prune. The bounded-source
receiver test remains separately checkpointed while this merge work proceeds.

The required security workflow was restored to active at 14:23:14 UTC on
2026-09-15 under the documented post-August-pause direction. This is not a
security result. GitHub's latest jobs failed before starting because of an
account billing/spending restriction; no budget or payment setting was changed.
Required hosted/security acceptance remains a merge blocker under
`config/required-checks.json` and `CONTRIBUTING.md`. Synthetic source and
receiver validation does not establish physical qualification or joint LOOP-A/B.
