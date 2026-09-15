# M0-002: reclaim completed PostgreSQL test databases

This bounded CI maintenance changes the lifetime of synthetic test databases,
not product retention or production data. The existing
[M1-004 acceptance](M1-004.md) uses a fresh clone for each selector; no later
case reads an earlier clone. Task statuses and required acceptance remain unchanged.

The d80 hosted root job timed out after 139 selections began and 138 reported
exactly one pass. It had 1.6G free while target occupied 2.3G. The harness kept
each passed clone until the entire disposable container was removed. Those
readings did not identify all disk consumers; a separate focused experiment
established that completed clones were retained unnecessarily.

Only after the selected process succeeds and both existing exact-name and
exactly-one-pass checks succeed, the harness now runs ordinary `dropdb` against
that counter-generated database in its own container. It then prints the removed
database and selector. There is no force, missing-database tolerance, ignored
error, wildcard removal, caller URL target, template deletion or selector change.
Failure still takes the original diagnostic/EXIT path. The dedicated restart
case retains its database throughout all of its assertions, before this cleanup.
PostgreSQL documents that ordinary deletion refuses a database with connected
clients: [DROP DATABASE](https://www.postgresql.org/docs/18/sql-dropdatabase.html).

The actual RED ran the first existing site-event case successfully, then the
forwarding observer refused the next clone creation because the previous
24,753,855-byte database remained. The command exited 97 in 27.625 seconds with
unchanged source. This was an observer failure, not a failed site-event assertion.

The same two selectors on the candidate passed once each with zero ignored
tests. The command exited zero in 18.577 seconds with unchanged source. Both
completed clones were absent, and the shared template retained OID 16384 and
24,557,247 bytes. Their pre-drop sizes were 24,753,855 and 24,778,431 bytes.
These are database-size observations, not total disk savings or a speed benchmark.

The observer also opened a real client to the first candidate database: ordinary
deletion returned one, and both database and client remained. After that owned
client exited normally, the actual harness deletion succeeded. The observer
forwarded real Docker/Cargo execution and original cleanup. Both invocations'
own containers and newly created anonymous volumes were removed; unrelated
volumes were not changed. No general container-volume cleanup is introduced.

The two selectors are
`local_candidate_batch_commits_event_and_outbox_once_and_replays_as_duplicate`
and `batch_preserves_accepted_duplicate_rejected_and_quarantined_order`.
The candidate script SHA256 is
`b27d880e9fe57ba3a4292d8a475beab3447921e76c21fce6cb8ea13ea0747985`.
The RED/GREEN logs respectively have SHA256
`59668090adc4dbb2a89f0459158e5d0d1b7b8c6a13a134d3cc7a1a76ed23b7e3`
and `1dd5494cd497bb5c26b4d50ce1cb358e960350fe830843406b5c8fc8922065b3`.

[Portable evidence](evidence/m0-002-pg-case-storage-20260912/INDEX.json) retains
the exact script bodies, commands, logs, observer and scoped catalog/ownership
records. The original states contained unrelated host volume names and remain
local only; their explicitly labelled scoped derivations retain source hashes,
inventory counts/hashes and owned-resource checks. The broader
[hosted evidence packet](evidence/m0-002-hosted-validation-20260912/DELIVERY.md)
preserves prior failures and corrections without rewriting earlier records.

Canonical manifest generation changed only this registered script's hash, keeping
416 members. Formatter, lint, fixed-source review and hosted full acceptance
follow the focused proof. No local full suite, separate restart run, synthetic
wrong/missing/skipped-result matrix or hosted successor pass is claimed here.
The unchanged guards' ordering was reviewed directly; the next full hosted run
retains every original selection and dedicated restart test.
