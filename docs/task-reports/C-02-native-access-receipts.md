# C-02 native historical access receipt consumers

Branch `task/C-02-native-access-receipts`, initial base
`2da55685a20334a029a354163055267754e7b4d1`; reviewed campaign checkpoint `5a6ad1c`.
This is the approved bounded creation of two previously unspecified receiving
contracts, not current consent authority or complete campaign acceptance.

## Requirement delta

- **C-02.I1/I2 partially implemented:** explicitly bind native assertion roles
  9/10 to actual original per-request consent/privacy EXPORT decision outputs.
  Two closed schemas and `specs/homewalk-demo/v1/native-access-receipts.md` retain
  native fields, original scope/alias/time/hash meanings, raw document hashes
  and distinct native operation/receipt identities. No competing Event/Claim
  schema, new route, database effect or signed Event reconstruction is added.
- **C-02.I3/A1/A2 partially tested:** independent Python stdlib fixture/hash/time
  oracles contain 37 positive and 64 negative cases. Rehashed semantic negatives
  do not hide behind stale hashes. Rust tests exercise every missing/duplicate/
  null field, actual 0/1/64/65 participants, actual byte-limit endpoints, current
  authority escape fields and redacted outputs. All five public tests pass;
  whole core passes 230 tests plus seven compile-fail docs, with one ignored
  original-source test belonging to the separate manifest prerequisite.
- **E-03.I1/I3 partial:** the opaque historical result is an input to the future
  real owner, not source authentication, complete revocation coverage, current
  capability, Claim/projection effects or COMPLETE import acceptance.
- **Blocked externally / not run:** actual Homewalk/Swift/native/device execution
  and cross-repository acceptance are not run on this machine. Engram owner
  composition is implementation work, not a request for repeated approval.

## Source, design and test-first evidence

The exact native pin and primary source links are in the profile. Root read the
original consent evaluator and privacy authorizer, plus native participant/scope
schemas. Fixtures are independent synthetic Engram values, not copied upstream
implementation or a retained real participant corpus. Original source files and
baseline hashes, canonical task statuses and delivered Homewalk handoff are
unchanged.

Native consent calls `astimezone(UTC)` while native privacy returns the original
aware datetime. The profile preserves that distinction: consent UTC year spill
is invalid, while export's valid local-year spill remains supported. Fractional
comparison truncates to Python microseconds without rewriting original strings.
The trusted 1 MiB receiving budget is a new explicit bound, not an invented
upstream file limit. Current consent and complete revocations remain separate.

Exact development streams and machine runner receipts are retained under
`/tmp/engram-native-access-evidence.HsppF0/`. The genuine initial public missing-
module RED is `01-public-red`, exit 101; it is compile-seam evidence, not a
claimed behavioral regression. A Ruff unused-import failure was corrected and
both outputs retained. Development formatting passed. Pinned Python passed
three tests with an explicit optional-jsonschema skip; supplemental Python3.14
passed all four tests, including the two machine schemas. The supplemental
success does not erase the pinned skip.

The shared helper checkpoint `467ad6b` was integrated into `23c014a`; root-owned
receipt WIP was retained in stash `4f971039bbea2758ff18144a4e602785e54373f7`
before the fast-forward and restored without conflicts. The backup remains
recoverable. The genuine behavioral RED `10-public-consent-time-red` accepted
a consent UTC-year-spill counterexample; native-consent-only normalized year
bounds made all public cases GREEN in `11-public-receipts-green` without
rejecting valid export cases. The initial Clippy test-helper allocation finding
was fixed without suppression; all-target core Clippy then passed.

Whole-core development run `14-whole-core` is retained exactly: 237 passes
including seven compile-fail docs, one explicit ignored source-fixture test,
SHA-256 `d1d4934668f3e8aaf429c9cb093e3fdaf558d794d3b8824b1756779588e2402f`.
This was an accurately recorded dirty implementation run on base `23c014a`, not
a relabeled clean fixed combined gate. Its source scope excludes the later
seal checkpoint and any consent-corpus/current authority implementation.
Final pinned Python discovery runs 47 tests: 45 PASS and two explicitly skipped
optional schema checks (access receipts and the inherited tree profile).
The complete receipt-schema suite separately passes all four tests under
system Python3.14/jsonschema. The consumer manifest regenerates to 101 exact
files for this branch; this count does not identify the different seal branch.

## Remaining acceptance

These historical receipts still need full actual corpus/manifest/label binding,
trusted source/verifier/export configuration and complete current consent with
commit-time rechecks. No current permission or qualification constructor is
exposed. Independent combined Standards/Spec review, clean fixed formatting,
full lint/test/persistence and final Homewalk lock revision follow integration.
No prior main gate is attributed to this unintegrated implementation.
