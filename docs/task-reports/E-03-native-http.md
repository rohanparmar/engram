# E-03 — explicit native HTTP owner

Base: main `4ecbcf09a7fcc758219ac9ba968ae8186dda0d64`; branch
`task/E-03-native-http`. Bounded implementation under the recorded campaign
approval; canonical task statuses and all original sources/baselines unchanged.

Original E-03 in `docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`
requires staged reviewed import, exact source evidence and idempotent retry.
This slice connects the already-reviewed native/current-consent owner to the
existing v2 HTTP boundary. It does not restart the foundations or mark the full
E-03 acceptance requirements complete. The consumer contract at
`specs/homewalk-demo/v1/native-http.md` states exact compatibility, locking and
operational limits.

## Requirement delta

| Requirement | Result in this slice |
| --- | --- |
| Explicit native owner behind existing v2 request | Implemented and tested through actual PostgreSQL HTTP requests. |
| Legacy/default receiving path unchanged | Implemented; default remains EVIDENCE_PENDING on the native fixture. |
| Original evidence and idempotent retry | Tested exact REVIEW_PENDING bytes; missing/restored/tampered originals retain import identity. |
| Current controller and consent | Tested pre-body rejection, controller revocation during body reading, and consent withdrawal before resumed use. |
| Authorized retained metadata | Tested after withdrawal; GET does not reopen evidence or imply current permission. |
| Native service startup/configuration | Not implemented here; library constructor is explicit and opt-in. |
| Mapping, source-qualified Claims, validators, projection | Still partial outside this slice; these HTTP receipts contain none. |
| Full staged crash/restart and Homewalk/device acceptance | Not run by this HTTP lane; prior owner restart evidence is not full campaign acceptance. |

## Exact development evidence

Complete original logs, command/time/status/HEAD receipts and pre-run diffs are
retained in `/tmp/engram-native-http-evidence.PkdOmt` for the combined delivery
archive. The test-first sequence includes a missing API compile failure (01),
a Docker tag-resolution setup failure (02), and a genuine PostgreSQL RED (03):
an otherwise valid native request through the legacy route returned phase 2
instead of phase 3. The real composition passes the same request (04).
No migration, signature, authorization or evidence check was weakened.

| Run | Result | Complete log SHA-256 |
| --- | --- | --- |
| 03 native route RED | One actual failed phase assertion | `cdcb6cd7d54aa37ab9ebb73fe4e4a0812451f2a7c8c03db42bea25b6d042b5f2` |
| 04 native route GREEN | Exact retry and 11 verified original IDs, zero mappings/Claims/projections | `7366cf9ed281f35467941ff8ca82e158899b4d0129700d185ca6d906a61d3567` |
| 06 strict target Clippy | PASS, no suppressed warnings | `37fc555f8d4a17e1a6f9c5ed6c70bfd7f371b8ce7e1bb448aa10ce2eebd73e9e` |
| 07 default compatibility | One actual PG test PASS | `7e104840515e850dfe2b13d92d7c012030e66ebe3a691f12ff1cdd4a683508e5` |
| 08 missing/restored/tampered | One actual PG test PASS | `867c1c495515fa1363bfb7ab4fce05947164089dd4c3954e9182eb9602e97d48` |
| 09 withdrawal/metadata | One actual PG test PASS | `f1196f9ca71b6aab61e4546b7d0713539df7b8b67e9c3725412cb828121aa13a` |
| 10 headers/pre-body authorization | One actual PG test PASS | `26a8955c4fe5a3d1e33e791f779c9843ad4e5a84c62565eeb24a705a49d6d5bb` |
| 11 controller revocation during body | One actual PG test PASS | `8e59e7813791dc64bbad2df883adec23af4c53c1dc95a8f3dfcedc144a2d8ef1` |

Each case ran on a dedicated disposable PostgreSQL database with all 36
migrations and separately credentialed consent receiver/import roles. The
observed Docker tag-lookup failure was handled by explicitly selecting the
already-inspected immutable image ID for narrow tests, not by bypassing checks.
Narrow test flags `--ignored --exact` explicitly execute the opted-in case;
ordinary Cargo lists them as ignored and the shared full gate runs them by name.

Independent Standards/Spec review, final formatting/lint, full `just test` and
explicit persistence are pending for the next clean combined implementation.
No result from d757743 is presented as a gate of this changed implementation.
Homewalk's handoff stays pinned to d757743 until the new delivery is reviewed and
tested. No native/Swift/device, qualification, production or cross-repo acceptance
is claimed. Rollback removes the optional composition; retained journal/evidence
and the default router remain intact. Installation replacement still requires
quiescing the old owner as specified by the existing installation contract.

## Subsequent lane checks and delivery correction

Final development formatting (13), strict target Clippy (15), and the refactored
positive actual PostgreSQL case (16) pass. Run 12 intentionally invokes the
manifest check before refreshing its newly changed paths; it reports drift.
The supported generator's `--write` mode (14) records 186 current file hashes.
Full lint (17) reaches the unchanged secret scanner, then fails because the
historical main archive is larger than its 5 MiB tracked-file ceiling. Its exact
output is SHA-256 `20b183ca9ae64048c7539129eeb684493f29f94a3a43423851ac7d91bf291a4f`.
Later fail-fast lint checks did not run in that attempt. The
[storage correction](../campaigns/persistent-memory/evidence/ARCHIVE_STORAGE.md)
retains its original stream/hash in ordered parts instead of weakening the
scanner. Earlier d757743 gates remain accurately tied to that implementation.
The first post-storage lint rerun (18) passes secret scanning, then stops on a
strict documentation-site link to the repository's non-site `specs/` directory.
The link is corrected to an explicit repository path; that original warning is
retained. Independent storage check (19) verifies all ten historical archives,
all three part hashes, and byte-for-byte equality with the original Git blob.

Full development `just lint` finally passes in 20 (22:43:21–22:45:32 UTC),
SHA-256 `ebb46df5399295a553ba145d2ab86f93f966382d066e21539fb34d8a5473edde`.
Its bounded AppendEvents check reports PyYAML unavailable. Two optional Python
invocations (21/22) omitted the required conformance dependency group and each
reports four import errors/seven skips, not passing evidence. The exact repository
test command with frozen conformance/docs groups (23) passes all 82 tests with
no skips, SHA-256 `4ccffdc3e75a74f3ba5e7530ff83fadffbfc83e40a5861a77f43c00fde983c5e`.
The [development archive](../campaigns/persistent-memory/evidence/native-http-development.tar.gz)
retains all 23 attempts, exact outputs, receipts, pre-run diffs and both scripts.
It excludes the redundant original 10 MiB archive, whose exact recoverable parts
are already preserved separately. This later report append is not itself a new
clean fixed gate. Combined independent reviews/full tests/persistence remain due.
