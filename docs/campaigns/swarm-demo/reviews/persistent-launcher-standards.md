# Standards review — persistent launcher

Fixed base `118404342d6c6450ca90b9a8b51d0cb5b02c42bb`; implementation head
`4c333aac2d7acdb1aa5a0e5ac701d4c83141aa0c`; reviewed corrective successor
`3d6d7541e1efb8e6c620d85184aa713ac53563c8`.
Commands: `git diff 11840434...4c333aac`, `git log 11840434..4c333aac --oneline`,
then `git diff 4c333aac...3d6d7541`. All refs resolve; both diffs are nonempty.
Read-only independent Standards axis; no test/build or repository changes.

**Closed P2 — unbounded retained-wrapper read.** At original
`tools/swarm/local_setup.py:363–368`, `Path.read_text()` accepted a writerless
FIFO into synchronous I/O before the subprocess deadline. This violates the
bounded/private input boundary and CONTRIBUTING's requirement to preserve failure
and safety invariants. The correction reuses `assets.directory/local_file` for
nofollow, nonblocking regular-file validation, checks owner/link count/mode, and
reads only expected byte length plus one before comparing exact content. The new
actual FIFO subprocess case and four command-lifecycle cases pass in receipt 60
(1.393 seconds). Its captured source-diff SHA exactly equals the fixed correction
diff; both output hashes and unchanged before/after capture were verified.

**No remaining material Standards defect or baseline smell identified in scope.**
The provisioning module uses the existing immutable login-pair audit and lock,
explicit direct-superuser authentication, restricted role separation, exact
request retries, atomic role/audit transaction, post-commit authentication and
conservative OutcomeUnknown. No legacy migration, consent rule, source authority,
policy approval, shared lockfile or generated contract changes occur. Secrets
remain private; browser output and setup child groups have bounded cleanup.
The reviewed commits carry DCO sign-offs.

Evidence audit verified all 892 local-database, 33 browser-output and 34
process-group packet payload hashes. Receipts 58/59 have valid output hashes,
unchanged captured source state and successful 24.942/27.870-second operational
runs. Receipt 59 precedes the FIFO correction; a complete setup rerun at 3d6d7541
was intentionally not performed. Operational receipts and the process-group
packet still require the coordinator's final installed evidence/docs successor.

Root gates are not green acceptance: the coordinator reports fixed 2e7d fmt/lint
PASS but root test FAIL after 958.792 seconds (`image_teaching`, expected 3,
observed 6). That failure remains open; no root rerun, LIVE, full recovery,
campaign completion or real-time performance claim is inferred here.

Standards: one P2 closed; zero remaining material findings in the reviewed scope.
