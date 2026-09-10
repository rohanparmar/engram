# Documentation: lineage RFC source links

Status: isolated documentation fix; review and delivery pending. Base `e892a097a3e2e30dd27a198d0d506cbea63ea6c0`.

The strict documentation build failed on ten relative links in the newly merged lineage RFC. The paths exist in the repository, but point outside MkDocs' documentation directory. The earlier repository-aware link checker passed those paths, so its success did not establish a successful strict documentation build. The CRC integration lint failure (`a975ada`, receipt05) remains a real unchanged-source failure.

Replace exactly ten link destinations with fixed GitHub source URLs at the RFC's original input revision `52cd5e47d1199133f56444306c6323c9a3984121`. Every referenced blob exists at that revision; the source hashes and old/new URLs are retained. Link labels, anchors, proposal wording, Draft/Pending status, source files and MkDocs configuration remain unchanged. Existing native-runtime RFC links establish this repository pattern.

## Observed validation

The isolated real MkDocs command is `python -m mkdocs build --strict --clean --site-dir <external-output>`, run from this worktree using the existing CRC frozen virtual environment. Its pyproject, uv.lock, MkDocs configuration and docs script were verified byte-identical. Before the fix it exited1 with exactly10 warnings; after only the URL edits it exited0 in1.594seconds. No warning suppression, redirect, invented target or configuration change was used.

[Six-member reproduction archive](../campaigns/persistent-memory/evidence/docs-lineage-links-20260910.tar.gz) contains original RFC bytes, exact red/green commands and logs, and the source-link map. Archive SHA-256: `d1fd89db4dbefdb85d8d782754f4d4b5547e99966c8662ae78e0c952703886bb`. Every regular member was compared with its input bytes.

This is documentation validation, not a new product runtime or CRC acceptance result. Full `just fmt`, `just lint`, `just test` and persistence are NOT_RUN for this isolated URL-only fix; CRC's integrated gates must run again at the corrected source. The existing strict build is the regression check; no duplicate test framework is introduced. No canonical task, RFC decision, policy, hardware or protocol status changes.

## Final documentation checks and review

After adding this report, ledger entry and archive, repository links, the complete strict MkDocs build and whitespace checks passed with all four candidate hashes unchanged. The existing strict documentation build must be included in narrow documentation validation; repository file-existence checks alone do not establish build compatibility. Both independent review axes report zero actionable findings. The full reports follow, with original pre-commit status preserved.

Review SHA-256: `43ed71e40b9bf87815b05e3bf902b917a012c0b0c30d14a4980cafdc847268cc`.

# Standards review — strict documentation link correction

**Zero demonstrated Standards violations** in the four frozen WIP paths against
e892a097a3e2e30dd27a198d0d506cbea63ea6c0. Read tracked diff and complete new
report/archive; all source-freeze sizes/SHA256 match.

- RFC: independently reconstructed the updated bytes by replacing exactly ten
  Markdown destinations in the retained original. Labels, fragment, prose,
  Draft/Pending status and decision semantics are byte-preserved. Every new URL
  names the corresponding original repository path at exact52cd5e4; all ten
  Git blob SHA256 values match link-map.json. Fixed source references preserve
  provenance instead of changing the specification to satisfy documentation
  tooling. No MkDocs configuration or warning suppression is introduced.
- Task report: accurately distinguishes valid repository paths from paths
  unavailable to the strict documentation build. Original CRC lint failure is
  retained; isolated01 RED exit1 and02 GREEN exit0 have verified log hashes.
  GREEN references the exact current RFC hash and actual strict command, not a
  full product/CRC gate. Full fmt/lint/test/persistence are explicitly NOT_RUN
  for this bounded correction; integrated CRC gates remain pending.
- Evidence archive: SHA256
  `d1fd89db4dbefdb85d8d782754f4d4b5547e99966c8662ae78e0c952703886bb`
  matches freeze/report. All six uniquely named regular members equal their
  original scratch bytes; no links, special files, absolute or traversal paths.
  It preserves original RFC, exact command receipts, failure/success logs and
  target hash mapping without generated site output or private captures.
- Ledger: exact delivered-main prefix retained; appended note links the report
  and preserves failed/pending evidence and unchanged approval status.

AGENTS.md and CONTRIBUTING.md require truthful results, compatible semantics,
provenance and retained delivery evidence. This narrow correction meets those
requirements without claiming RFC acceptance, M0-011 completion or runtime
qualification. No applicable actionable heuristic smell from the complete
code-review baseline; tooling-enforced style is excluded. DCO commit and remote
publication remain pending delivery steps, not waived by this review.

Reviewer performed only source/archive/receipt inspection, no runtime tests,
source edits or external publication. Network reachability was not tested;
exact URL referents were verified from locally retained committed Git blobs.

Review SHA-256: `006eac4c232325c003a142027489e1e4cc0ca26889b059b85cb7cd9786470482`.

# Spec review — strict documentation link fix

No actionable Spec finding. All four candidate lengths/hashes match the frozen source receipt. Independently reconstructed the RFC transformation: exactly ten `../../` link destinations become URLs pinned to original RFC input52cd5e47d1199133f56444306c6323c9a3984121, with identical resolved repository paths and retained anchors. Every target blob exists at that revision. Applying only those replacements reproduces the entire new RFC byte-for-byte; no wording, labels, decision or semantic field changed.

The original RFC says “recommendations, not accepted EMP semantics”; the fix preserves that boundary, schema-before-write/total-work constraints, Pending decision, current contracts and approval exclusions. Original RFC development report remains unchanged; the six-member evidence archive retains original RFC bytes and failed/successful strict-build observations.

The new report correctly explains that repository-aware link validation can pass existing files outside MkDocs' documentation root while strict documentation build fails. Archived red exit1 and green exit0 receipt/log hashes verify. The fix changes source-link destinations rather than suppressing warnings or changing site configuration. It does not falsely turn the earlier CRC lint failure into a success.

Observed strict documentation recovery is distinguished from unrun full fmt/lint/test/persistence and pending integrated CRC acceptance. No task completion, native qualification or RFC acceptance is inferred. This is the smallest behavior-preserving correction to the supplied strict-build regression and user correctness objective; no unrelated scope added. No runtime or repository edits by reviewer.
