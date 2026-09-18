# SW-18/SW-29 canonical two-parent construction with concurrent service

The clean, immutable 5bd4c701 qualification completes both original rack base
parents: all 49 construction stages are canonically VERIFIED, along with one
real finite S1/C1 battery exchange. The original goal remains 34 parents and
96 requirements; only the four rack present/pose requirements are satisfied.
The actual test passes in 1932.640 seconds (1934.486-second test wrapper).
The final stage completes at 1929.991 elapsed seconds, with the final parent
result at 1931.004 seconds. Owned database cleanup passes.

After the first parent completes, the fixture kills the API process, retains
the same native World and database, and opens one explicitly fenced generation2
session. Exact old-key retrieval preserves the original Execution and Outcome.
Fresh second-parent commands and the original service command then dispatch
under the new generation and the same immutable candidate. This is the corrected
new candidate, not a rewrite of the earlier failed candidate or its policy.
The prior first-parent-only PolicyDenied and secondary empty-ID failure remain
in the separately preserved bc7fe15a packet.

Service uses the existing pack-spare-1 and depleted-1 inventory, original C1
consent and actual mechanism. Its original signed reports record STARTED at
232450 and COMPLETED at 270110 in the same run/epoch. Its canonical Outcome is
SUCCEEDED/VERIFIED. Five second-parent construction executions have positive
STARTED/COMPLETED interval intersections with that service. No scheduled or
synthetic interval substitutes for observed reports. Same-key service and
construction retries preserve their original IDs and Outcomes; all 49
construction executions remain unique.

The public transcript contains 832 tool calls. Five read HTTP_UNAVAILABLE replies
and one request_skill HTTP_UNAVAILABLE recover through the existing bounded
retry paths; those exact replies remain in the archive. Source validity remains
3600 seconds, each API session remains 1800 seconds, and existing per-skill,
service, unavailable-read and physical limits are unchanged. No running source,
World state, lease, profile or threshold was changed during qualification.

The complete public evidence is at
`tests/swarm/full_material/evidence/two-parent-service/generation2-complete/receipt.json`.
The logical 8,747,037-byte archive contains 30,890 public payloads, including
2,226 original Events, stored as three ordered lossless chunks. All 129 complete
UTF-8 text payloads pass the secret scan; public binary payloads are hashed.
All 2987 before/after source hashes match exact 5bd4c701 Git bytes; both snapshots
are clean. Original signed Events, public native reports/observations, exact
candidate, transcript, results and lossless harness logs are retained. Credentials,
private runtime configs, database bytes and native checkpoint arrays are excluded.
The archive is scanned completely before lossless chunking and each public
payload is individually hashed and verified after reconstruction.

This establishes a bounded canonical two-parent, same-World generation transition
and useful concurrent service result. It does not establish six-worker or
provider behavior: model calls are zero and LIVE is false. Remaining parents,
independent final evaluator, fresh provider conversation, whole-stack restore,
combined root gates and full-goal acceptance remain open. The scripted fixture
is not presented as autonomous model decision making.
