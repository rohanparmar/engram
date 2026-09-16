# Formatter protection correction

This bounded SW-35 regression correction starts at
`21b4ae591f5a2264b1a4365b50053ef3bde2ad4f`. It does not complete SW-35 or a
campaign gate. The coordinator owns the subsequent fixed-revision root checks.

The C02 checksum test caught swarm exclusions appended to `.prettierignore`.
Restoring the exact bytes at base `5d808cbf78b883e404950777531360502812a8f4`
restores SHA-256
`1acd0cdebceb7142b77c431410d1fe10c0c2e45e84d508aee8d3885a6617635f`.
The six scene/profile/visual JSON exemptions now live in the existing exact-path
list in `scripts/ci_format.py`. Its authenticated imported-source exemptions
remain unchanged. The direct UI/SDK Prettier command excludes only
`ui/swarm/dist/**`; Git-visible formatter inputs already omit that build output.
No imported handoff, scene, measured evidence, legacy fixture or contract test,
checksum catalog or original protected-path receipt was changed.

## Observed checks

| Check                                           | Result                                                                                                                                               |
| ----------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Single existing C02 test before correction      | RED: `.prettierignore` digest mismatch                                                                                                               |
| Exact-path regression                           | RED before relocation, GREEN after; neighboring JSON/YAML remain formatter inputs                                                                    |
| Installed Prettier traversal regression         | RED before the negative glob, GREEN after; ordinary UI/SDK files are formatted while dist and an exact legacy response fixture remain byte-identical |
| CI acceptance selftests                         | PASS, 13 tests                                                                                                                                       |
| Swarm foundation checks                         | PASS, 9 tests, including imported-source integrity and protected-path verification                                                                   |
| Scoped Ruff format/check and shellcheck         | PASS                                                                                                                                                 |
| Existing Engram Homewalk-facing Python suite    | 249 PASS / 1 FAIL, 250 tests in 106.568 seconds                                                                                                      |
| Current C02 catalog verification                | FAIL: existing shared integration metadata drift                                                                                                     |
| Exact root `just fmt`, `just lint`, `just test` | Not rerun by this lane; coordinator-owned after integration                                                                                          |

The remaining C02 failure advances to `Cargo.lock`. An exhaustive comparison
finds thirteen changed shared integration entries after `.prettierignore` is
restored; their old/new hashes are retained. The C02 catalog is current generated
Engram metadata, as documented in the C02 report and its canonical generator.
It is distinct from immutable imported source. The swarm scope guard also
retains its old bytes, so any reviewed regeneration needs a separately scoped,
hash-bound compatibility receipt. This correction neither refreshes that catalog
nor changes its test or original protection record. No C02/root green is claimed.

## Evidence and limits

The [evidence manifest](evidence/format-protection/manifest.json) authenticates
red/green logs, the full legacy result, source hashes and the mismatch inventory.
All receipts include command, working directory, before/after Git state, exit
status and log hashes. They are development receipts, not a fixed clean-head
root acceptance result. The real Prettier CLI is version 3.9.6 from the locked
workspace; the test invokes its traversal arguments without package installation.

Failed setup attempts remain visible: two early C02 invocations lacked PyYAML;
an offline frozen sync installed 25 already-cached test packages in this isolated
environment. Two preliminary traversal fixtures encountered disabled Corepack
network lookup and pnpm's refused module-directory replacement. The final fixture
calls the installed formatter directly and performs no setup. A bare Python
foundation attempt lacked jsonschema; the pinned virtual environment passed all
nine checks. No dependency or lockfile version changed.

Local source review found no further defect in this formatter slice. Independent
review and combined root gates remain pending. The nonblocking mission harness
cleanup finding remains assigned to its owner: setup failure after Docker creation
can precede the cleanup scope. This change does not modify that harness. No
external Homewalk checkout, application, process or runtime was used.
