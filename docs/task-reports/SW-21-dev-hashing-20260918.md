# Reproduce bounded full-profile hashing in local binaries

The full-world first-parent fixture repeatedly timed out before its first skill
admission with the normal unoptimized debug binary. Reusing one exact compiled
Cedar bundle removed Cedar compilation from the measured stack, but attempt 4
still exhausted eight original-key recoveries. Its live macOS sample then showed
software SHA-256 compression dominating repeated protected profile/history reads.

The scoped Cargo override `profile.dev.package."sha2@0.10.9".opt-level=3` changes
only optimization of the existing pinned SHA-256 dependency. The same algorithm,
bytes, structural validation, signatures, current authority, HTTP limits and
1800-second session remain. A 32.21-second build with that exact override then
admitted A1's first original navigation stage and produced its signed canonical
VERIFIED/SUCCEEDED Outcome. Execution `01a0b148-c171-7d10-b3c3-85cff556fe8b` completed
natively at tick 7130. Ten original observations support that Outcome. The fixture
subsequently failed on a read-only original-key recovery timeout. This is one
stage of 24; the parent and its two goal requirements are not completed.

The workspace dev package override now makes ordinary local builds reproduce the
measured dependency optimization, without changing release profiles or the 
configured absolute binary chosen by `tools/swarm/launch.py`. That launcher does
not compile binaries itself. The first-parent runner returns to normal Cargo
configuration. Both the explicit override and the persistent normal configuration
passed all 78 core library tests, including canonical Event hashing, signature
and validation negatives. The actual positive retains the exact binary digest
and build command; no equivalence to a newly compiled artifact is asserted.

Exact paired failures, successful first-stage public Events, native observation
CAS bytes, signed original journal bytes, profile, and checks are archived under
`tests/swarm/full_material/evidence/first-parent/`. Its receipt lists every hash.
Private credentials, databases and native checkpoint arrays are excluded; the
checkpoint's hash and size are recorded. Attempt 6 uses bounded existing read
retries under the same original session deadline and remains separately pending.
No provider/LIVE call, operative policy activation, v8/v9 qualification or full
goal acceptance is claimed. Root integration owns full fmt/lint/test checks.
