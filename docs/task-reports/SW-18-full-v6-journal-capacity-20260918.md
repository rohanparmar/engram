# SW-18 explicit full-v6 observation journal capacity

The full construction run can exceed the existing 4096-file journal during
ordinary polling. A real file-append regression failed at that boundary; the
explicit `open_full_v6` constructor now retains 4096 originals plus its binding
and reopens them byte-exact. It uses `ObservationModality` to select the existing
qualified source kind and a separate quota-bound journal digest. Legacy/v5
constructors retain exact old identity and 4096-file/64-MiB limits. Report journals
also retain that original limit. No file is deleted, rotated or re-signed.

Full-v6 observation journals have fixed 131072-file and 512-MiB limits, including
the binding. Individual Events remain at most 1 MiB; ownership, no-follow, locks,
fsync, signatures, original retries and strict ordering remain unchanged. Mixing
full/legacy collectors in one batch is refused, as is reopening either directory
under the other quota identity. Only trusted v6 launcher setup selects this API.

For separate journals for seven odometry, two lift, three manipulation, one
service and one inspection source, the aggregate disk bound is 7 GiB and 1,835,008
files per run, plus the unchanged 64 MiB / 4096 report journal. Source grouping shares
one journal's quota and does not multiply it. Retained wire and decoded samples
add in-memory overhead; this is not a measured RAM budget. At 20 ms polling over
1800 seconds, 90,000 attempted cuts per stream fit the file bound. The 1800-second
provider budget does not itself bound all wall-clock idle time; prolonged runs
can still reach the finite quota and must fail closed. Single active execution
per robot and original per-source sequence checks remain mandatory.

Nine focused driver tests pass after the final extraction (17.36 s), covering
actual quota-boundary append/reopen, incompatible quota domains and signed
v4/v5/v6/v7 originals. Exact RED and GREEN logs are retained with hashes. Strict
no-deps library Clippy reached only coordinator-owned bootstrap function-length
failures after local mechanical compatibility/lint edits; those edits are
excluded. No strict root-lint or full mission acceptance is claimed. Independent
review, root gates and runtime integration remain coordinator-owned.
