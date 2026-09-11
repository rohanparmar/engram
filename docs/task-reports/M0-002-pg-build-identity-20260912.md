# M0-002 bounded follow-up: PostgreSQL selector build identity

## Scope and source of truth

This user-assigned validation-harness follow-up starts at delivered
`e865be7c7142fd577fe3fdddd93b28295f6d36a3`. Canonical M0-002 and its M0-001
dependency are DONE; their task states remain unchanged. M0-002's objective is
“Make local and CI builds deterministic.” This changes the existing test
runner, not its toolchain pins or task acceptance. `docs/versioning.md:106–119`
requires dynamic Git identity refresh when build overrides do not own identity,
and permits the already-supported validated overrides to omit the sentinel.
No version library, build script, sentinel, production contract or authority
semantics change.

## Change

`tests/site-ledger/build_identity.py` prepares internal temporary phase state
only when the public `engram.version.collect_build_info` reports a clean
checkout and no caller SHA, dirty, or epoch override is present. Each existing
selector runs with that actual SHA, dirty=false and one fixed epoch in its child
environment. Before and after each child, the helper rechecks public Git identity
and the complete tracked path inventory, bytes, file kinds and modes. Exact
index-blob comparisons catch content hidden by restored mtimes or Git's
assume-unchanged flag. Tracked symlinks bind their link text without following
it; directory-symlink traversal and unsupported kinds refuse. Ambient Git
redirection cannot select another checkout. Initially dirty checkouts and all
explicit overrides retain passthrough behavior, including invalid values for
the existing build validator to reject.

The existing selector list, Cargo argv, database lifecycle and exact-one-case
output assertions remain intact. Temporary state is removed by the existing
harness cleanup. `scripts/test.sh` registers the focused tests. The canonical
Homewalk manifest generator includes both new test-support files.

## Observed checks and retained failures

External evidence: `/tmp/engram-pg-build-identity-20260912/`.
The original A/B remains under `/tmp/engram-version-build-ab-20260912/`:
13 nonignored engram-version tests passed in each of four invocations; repeated
dynamic versus fixed identity took 4.195586667s versus 0.067982667s (4.128s
observed difference). This is one local warm-repeat observation, not a
full-suite savings estimate or PostgreSQL qualification.

New-seam RED01 failed because the helper was absent. The first implementation's
02 attempt failed two positive cases by treating macOS `/var` resolution as a
tracked directory symlink; the corrected relative-to-root check and resolved
root passed five tests in03. Two additional behavior checks passed in04.
Early logs and exact available bodies are retained; no contemporaneous full
before/after snapshot was recorded for01–04, and none is reconstructed as such.

Receipt05: Bash syntax PASS, 0.005586500s. Receipt06: seven focused tests PASS,
2.691045709 runner seconds, unchanged captured dirty source. Cases exercise
repeated scoped child identity, explicit/initial-dirty passthrough, hidden
restored-mtime content drift, untracked/mode/path/symlink drift, hostile ambient
Git redirection, child-caused drift and CLI output/nonzero-exit forwarding.
Both formal receipts retain exact command, source hashes, raw log and exit code.
The first manifest invocation07 omitted `--write` and correctly reported drift;
its raw failure is retained (the surrounding tool command ended with a passing
diff check, so no separate process status was captured). Canonical generation08
with `--write`, followed by verification09, passes with 414 file identities.

## Limits and follow-up

No PostgreSQL, Docker, Cargo, broad formatting/lint/full suite or persistence
run has been performed for this implementation. The parent owns the live UI
full-suite lease and will review/integrate/gate this slice. Real clean-phase
PostgreSQL execution and net hashing/recompilation cost remain unmeasured.
There is no R1, native, security, hardware or hosted-CI acceptance claim.
A source change restored entirely between observations cannot be discovered
by boundary snapshots; builds still require controlled source ownership.
Rollback is the bounded helper/wrapper/test registration/generator change;
public version semantics remain unchanged throughout.


## Delivered prerequisite integration

Delivered UI commit `1f7ed9ea9e2456f9efef3e9af857cd0cf8a68b2d` is integrated before final validation. The six implementation/test/manifest paths retain the exact reviewed `7f7a393882f9ba36027afeea19aebc889d784a2b` bytes; the two UI files retain their delivered bytes. Both ledger histories are preserved. Independent source reviews found no implementation blockers. The integration commit uses the M0-002 task prefix and DCO; focused PostgreSQL, source-guard cost and root gates remain pending.


## Formatter stability and immutable evidence storage correction

At clean `26722046b6ce999f891ea927b1260ed371794e7f`, root guard-cost16
completed three local no-op pairs (direct 0.0119–0.0148s; guarded 0.4325–0.4547s)
without source drift. These are guard-cost observations, not full-suite savings.
Actual two-selector PostgreSQL17 passes in 33.726663417 runner seconds at that
same clean candidate; its original log SHA256 is
`4aa606b481b20e13b29462265c6ca3a14c1a44823ec2b4da8938b9b57bc1f852`.
Neither receipt is reassigned to this successor.

Root formatter18 exited0 in 7.080045584s but the stability recorder returned2:
it formatted the two new Python helper/test inputs and seven retained historical
Python evidence snapshots. Exact nine-file dirty paths and hashes were verified
against18-after before repair; original mutated bytes and raw logs remain under
`/tmp/engram-pg-build-identity-20260912/19-format-repair/` and original18 files.
The two actual inputs retain formatter output with identical ASTs. All seven
historical bodies were restored from exact267 Git bytes matching their packet
INDEX lengths/hashes, then moved to `.py.txt` raw storage. Only affected INDEX
member paths and the known verifier README link changed; source/discovery paths,
member identities, formatter/security policies and original evidence stay intact.
Canonical generation/check updates the 414-file manifest for actual Python inputs.
No tests, PostgreSQL or broad gates were rerun for the repair. Root owns final
review, clean-source unit/fmt/lint/full and persistence validation.


## Final bounded harness validation

Final21–24 pass on clean unchanged `e5fde900f35703150dd90c726132ad7c40c2602d`. Earlier pending statements above remain historical.

| Gate | Runner seconds | Raw log SHA256 |
|---|---:|---|
|21-final-focused PASS|1.740255208|`b3b2ea6f18d68b80b8aa7b8fbd1e90c95e9ed6b8270ef258a45eee2ab0f3a34a`|
|22-fmt PASS|4.317238875|`b688457fc7421255b35671dcf66a03c6ca9f029c29c1640d1659d2b038904260`|
|23-lint PASS|90.832301833|`241724175718780c5dc5f82d80a1c4cc40e6c2be1d75b37e740aa67c83b147dd`|
|24-full PASS|2603.083938250|`b7c75d8db472911f01d3d824b28d67371d3c9e08a6f458ad9c1690661b0be48f`|

Full24 records {'site-ledger': 367, 'projection-guard': 35} named selected cases;
526 ordinary ignored declarations and
1114 raw skip matches remain separate populations.
Observed Cargo compilation markers are retained, not a whole-suite speed claim.
No additional explicit persistence suite was run. Historical7daad A/B, clean267
source-cost16/actualPG17 and formatter18 stability failure remain distinct from
finale5 validation; early raw-only receipt/source limitations remain visible.

The [storage index](../campaigns/persistent-memory/evidence/engram-pg-build-identity-validation-20260912.storage.json)
references the exact 7964167-byte archive SHA256 `1ec899234d40306b8c7939df540179eed26fb40970b9415d4808a2778ac2180c` and
290 verified regular members. Raw parts are used only if
the actual compressed stream exceeds the unchanged5MiB file limit. The source
bundle requires actual delivered5d806 ancestry; parent archives are not recopied.
Auxiliary canonical UTF8 scanning and later stored-tree scanning are separate;
binary content and full transitive storage admission are not claimed. Immutable
loose review/Python/Markdown bodies use rawtext storage and portable hash indexes.
No source-identity semantics, native qualification, Homewalk producer, wholeR1,
hosted/security or hardware acceptance follows from this harness correction.


## Final independent delivery review records

Reviews identify documentation head `fbb64ba29bd5fe0f3c463ea1e1f7c65c4e020b2e`; non-documentation
source remains exact tested `e5fde900f35703150dd90c726132ad7c40c2602d`. Their
[portable raw-record index](../campaigns/persistent-memory/evidence/pg-build-identity-final-review-20260912/INDEX.json)
retains both original reviews, supplied factual disposition and original report
bytes. Review dates/heads and earlier validation receipts retain their own scope.

Independent Spec and Standards delivery reviews at `fbb64ba29bd5fe0f3c463ea1e1f7c65c4e020b2e` have no findings. The seven focused tests and final fmt/lint/full receipts remain tied to clean unchanged `e5fde900f35703150dd90c726132ad7c40c2602d`; only documentation followed that tested source. Stored-tree secret check31 and canonical README/docs link check32 passed on unchanged fbb.

The archive retains all 290 verified regular members, 30 receipt/log pairs and 22 indexed historical A/B bodies. Final reviewers separately verified the 367 site-ledger and 35 projection-guard nonignored successes, 526 ordinary ignored declarations and 1,114 raw skip matches. Original failed attempts, incomplete early snapshots and formatter18's stability failure remain explicit.

Compilation markers describe log windows extending to the next selector; the final selector window includes later conformance output. They do not establish per-case compilation counts or costs, a complete compiler trace, or a whole-suite speed comparison. No additional explicit persistence suite or new Homewalk producer, native qualification, R1, hosted, security or hardware acceptance is claimed. Successor retention/readback and final checks are separate delivery operations.
