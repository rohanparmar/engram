# SW-32 isolated concept presentation — 2026-09-18

This is the user's separately assigned [scripted concept objective](../campaigns/swarm-demo/concept-demo.md),
not completion of the original SW-32 task or formal campaign acceptance.

## Implementation

A separate browser page composes the original 28-part solar/rack CAD with
procedural robots, deterministic choreography, a simulated CAD workstation,
Codex coordination messages, six worker cards, timeline/camera controls and
local World Labs splat/collider import with alignment settings. Persistent labels
identify authored behavior. No canonical, backend, policy or physical dispatch
surface is changed. Existing index viewer and source-plan acceptance stay intact.

## Development evidence

- Initial concept build/typecheck passed. Viewer tests initially passed 11/11.
- Headed Chrome exposed a genuine CAD load failure: multi-primitive GLB nodes
  are groups, not individual meshes. The renderer now clones complete component
  groups and their target edges. The same browser then reported ready=true and
  displayed the original CAD assembly.
- Private cached reference standalone RAD import rendered successfully. No user
  World Labs export has been supplied or aligned; the default remains a layout
  preview. No reference assets are added to the repository.
- Review reproduced a duplicate-JSON GLB resource-validation bypass without
  making an external fetch. The extracted old validator failed the regression
  with 'Missing expected exception'; complete chunk validation plus a local-only
  loading manager fixes it. All 13 viewer tests then passed.
- Additional review fixes remove stale colliders when changing worlds, serialize
  import controls, preserve inspection/service positions through chapter joins,
  and dispose owned Spark, sprite and replaced collider resources.

## Final verification

The results below describe the isolated concept and retain failed attempts.
They make no full Engram acceptance claim.

### First frozen implementation results

Implementation pin: `ce7c43eb5bf86a158a7458c87ebaab4d6b7d4d76`, clean against
base `a8eddc447ef618863de7c5c6d50acd29b108cd1b`. Subsequent delivery edits are
handoff/evidence only; the implementation tree remained frozen during these checks.
The [evidence packet](../campaigns/swarm-demo/evidence/concept-20260918.tar.gz)
contains command output, browser scripts/results, original-layout screenshots,
completed gate logs/receipts and a per-file SHA-256 manifest. Packet SHA-256:
`cafba338d37907504e729fba3032d5cf9288e8d2ead8e08962e9e28f953fde28`.

| Check                                   | Observed result                                                                       |
| --------------------------------------- | ------------------------------------------------------------------------------------- |
| `pnpm --dir ui/swarm test`              | PASS, 13/13, final capture 0.840307 s                                                 |
| `pnpm --dir ui/swarm run concept:build` | PASS, TypeScript and Vite, 1.111261 s                                                 |
| `just fmt`                              | PASS, clean ce7c43, 6.221519 s                                                        |
| `just lint`                             | PASS, clean ce7c43, 113.734524 s                                                      |
| `just test`                             | RUNNING at packet capture; no full pass claimed                                       |
| `python3 tests/swarm/scope_guard.py`    | FAIL: `PROTECTED_PATH_CHANGED: crates/engram-core/tests/homewalk_bounded_manifest.rs` |

The scope failure was reproduced unchanged on clean base main `a8eddc44` in
`/Users/rohanparmar/Desktop/engram`. This PR changes none of that protected file,
the scope guard or its manifest. It remains a baseline failure, not a waived pass.
The older 46765 lint/test runs were intentionally stopped when final review
required source corrections; their actual receipts and output are retained.

Headed Chrome used **ANGLE Metal Renderer: Apple M5 Max**. At 1600×1080, actual
browser checks covered eleven seek positions (0 through 165), design workspace
visibility, all four camera controls, CAD toggle, chapter boundary, replay,
pause stability, keyboard playback, and 390×844 layout without horizontal overflow.
Visual review caught and fixed the mobile CAD window/caption overlap. Browser
page errors were zero in the control run. Production output at port 5187 then
played continuously at 4× from zero to 02:45 and stopped with 28 parts / 28 handoffs.
This is concept playback evidence, not physical or formal performance acceptance.

Import QA loaded the existing private cached standalone reference RAD and its
self-contained collider, exercised alignment controls, rejected corrupt SPZ/GLB,
preserved the prior world after failure and cleared collider state after successful
world replacement. No remote requests occurred during those imports. Reference
world screenshots and asset bytes are excluded from the packet. Successful SPZ,
PLY and SPLAT imports, chunked RAD, a user-supplied world and its alignment remain
NOT_RUN. The build reports a large Spark bundle warning; installed Spark reports
Three.Clock deprecation. Neither blocked the observed presentation.

### Standards

At 46765e81, independent review found zero blocking documented-standard violations.
The earlier GLB validation, stale collider, boundary continuity and resource cleanup
findings were fixed. All contribution commits have DCO sign-offs. One nonblocking
heuristic remains: duplicated authoring duration/chapter constants may drift in
future edits. It is not a current behavior discrepancy.

### Spec

Independent review found two presentation discrepancies: a different miniature
CAD arrangement and unavailable completed CAD edges. Both were corrected in ce7c43
and re-reviewed: zero remaining spec findings. The miniature now shows four arrays
in a row with the two racks opposite; the completed CAD overlay stays available.
No backend, physical execution or finished Engram acceptance is inferred.

### Final build-location correction

The ce7c43 full root test subsequently returned exit 1 after 216.789930s. Its 250-case
Python group had one failure: the new root `.prettierignore` entry changed a
protected manifest input. Source `9fbb9e93b254da2211b713dc4b0d5284e95899c4`
restores both ignore files exactly to base and moves the disposable output into
`.cache/swarm-concept-dist/`. Independent Standards review found no new blocking
issue in this four-file delta. No rendering or scenario code changed.

All four rebuilt production files have identical hashes to the ce7c43 build.
A fresh browser launch from the new output location passes, and final CAD target
visibility was checked through actual on/off canvas captures. The 13 viewer tests
and production build pass again. Final root fmt passes in 5.629762s and lint in
81.553744s on clean 9fbb9e93. Final full-test outcome is recorded in the closing
receipt appended below.

After restoring the formatter input, the same narrow manifest test fails on
`gen/manifest.sha256`: actual 960bcab20383d8c9ea277e22cf0fa86698303fbfef59f155747d9432fee1ee99
versus expected c1d488b7cc0e16d4a3cafcb9764baa3155d2f9b7d6f30a9656e6c79b392b21b1.
That exact failure reproduces on clean main a8eddc44; the concept diff changes
neither the generated manifest nor that test. Baseline failures remain visible.

### Closing receipt

The final clean 9fbb9 root `just test` returns exit 1 in 215.684162s. Its 250-case
Python group reports 249 passes and one failure at
`test_c02_contract.ImportContractTest.test_contract_manifest_and_binary_http_projection`
for the generated-manifest mismatch reproduced on clean base above. Later
commands in the fail-fast root suite were NOT_RUN; there is no full-suite pass.

The [final correction packet](../campaigns/swarm-demo/evidence/concept-final-20260918.tar.gz)
retains both full-test terminal attempts, final fmt/lint receipts, the independent
base reproduction, exact build-relocation hash equality and actual final CAD
overlay on/off captures. SHA-256: `16802199d98b516156991971ec94397d847e8b9ca80deca8f79fc15e21e08756`.

The concept is delivered as the user's authorized presentation checkpoint with
these repository failures disclosed. Their repair and full campaign acceptance
remain separate. The user's World Labs asset is still required for final scene
alignment.
