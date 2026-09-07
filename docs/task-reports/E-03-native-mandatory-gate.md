# E-03 native owner mandatory gate (2026-09-07)

The integrated native owner verifies all ten original DOCUMENT roles and selected
original manifest members, binds the retained installation and enrolled consent
corpus, and reaches `REVIEW_PENDING` through the existing v2 permanent-key journal.
It reopens original files on retries and rechecks sources after consent lock
waits. It does not yet allocate external mappings, create reviewed Claims, or
project Beliefs; `COMPLETE` remains unavailable through this path. Existing v1/v2
route behavior and historical source-append credential semantics remain.

The existing `just test` PostgreSQL harness explicitly registers both consent
cases and all fourteen native import cases, including eleven individually named
tamper cases. Each gets a fresh copy of the migrated test database; consent uses
separate NOBYPASSRLS receiver/import logins and an explicitly scoped synthetic
site. Existing cases keep their original template and scope. The harness checks
the exact named test and exactly one pass, so zero matching tests cannot succeed.
Nested PostgreSQL shell scripts are included in `just lint` shell checks.

The real gate first rejected the unregistered consent case (receipt `24`). After
registration, four cases passed at `dba2577` with only the harness changed (`25`):
consent lifecycle, import retry/reopen, missing/restored bytes for all eleven
original files, and the former parameterized archive-tamper case. After the
named cases and consent tenant fix were integrated, thirteen cases passed at
`9c96135` with the two gate scripts changed (`27`): exact manifest tenant,
withdrawal committed during actual document I/O, and all eleven named tamper
cases. These are working-tree integration checks, not a clean full-gate claim.

Exact command streams and revision/dirty-state receipts `24` through `27` are in
`/tmp/engram-native-hub-evidence.hKPqng`. `25` output is 3,045 bytes, SHA-256
`193f638e3d7628a24abfd88bf67c25ac4a390df4b494360615008b634e18c0aa`;
`27` is 9,896 bytes, SHA-256
`0b71f7020740833dbdf060664b55c170de36432fcbbef30da1a085cbc46f2e67`.
ShellCheck passed all three PostgreSQL harnesses (`26`). The later post-lock owner
cleanup, full fixed fmt/lint/test/persistence, independent joined review and
remaining consent security/suspension checks require their own evidence. No
canonical task, downstream handoff or cross-repository acceptance is advanced.
