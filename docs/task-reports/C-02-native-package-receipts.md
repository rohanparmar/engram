# C-02/E-03 native package receipt prerequisite

Engram-only, unreleased `engram.homewalk-package-receipts/v1`, developed from
`2da55685a20334a029a354163055267754e7b4d1` on
`task/C-02-native-seal`. This bounded prerequisite does not satisfy complete
C-02, E-03 or cross-repository campaign acceptance. The canonical task graph,
requirements, product specification and recovered source bundle remain unchanged.

## Requirement delta

| Requirement | This slice | Remaining obligation |
|---|---|---|
| Original C-02 creates canonical receiver contracts | Implemented and tested for native roles 4 and 5, preserving original version-1 receipt objects | Remaining families and actual Homewalk consumer acceptance |
| Closed critical shape, versions, hashes and compatibility | Implemented and tested in Rust plus independent Python oracle/schema | Not a protocol release or actual Swift interoperability result |
| Complete native archive/index/tree composition | Tested at actual 64 MiB and 65,536-member endpoints; tree retains exact archive identity | Trusted ten-document receiving owner and original native execution assertion |
| Seal and verification metadata | Every copied field cross-checked, distinct hash domains recomputed; native required-space algorithm derived from actual members | Original working-directory pre-finalization inputs remain producer provenance |
| Native authentication | HMAC algorithm/key/secret matching and absence matrix tested; `NotConfigured` remains distinct | Server-owned scoped key authority, current policy and approved unsigned-export trust |
| E-03 reviewed import stages | Pure prerequisites only | Current consent/revocation, all ten exact documents, qualification, actual mappings/Claims/projection and staged COMPLETE |
| Acceptance matrix A01/A03/A20 | Local synthetic contract evidence only | Real capture, cross-process bridge effects and cross-repository profile recreation NOT_RUN |

## Implementation and provenance

The small public seam `homewalk_native_seal::verify_package_receipts` consumes
opaque actual archive/index/tree values and two exact byte streams. It returns
opaque consistency facts, never a truth assertion, consent grant or native
execution receipt. The receiving schema is
`config/schema/homewalk-package-receipts-v1.schema.json`; field/hash recipes,
input ceilings, representation limits, exact first-party source links and
remaining authority responsibilities are in
`specs/homewalk-demo/v1/native-package-receipts.md`.

Native source inspection is read-only at Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810`. No native implementation or copyrighted
fixture payload is vendored. The Python oracle composes Engram-authored synthetic
archive/index/full-tree data and independent stdlib SHA-256/HMAC/framing.
It does not run Homewalk, imply valid captured media or qualify a source.

Actual Cargo resolution adds only two direct dependency edges per root/fuzz
lockfile: existing locked `hmac 0.13.0` and aliased `sha2 0.11.0`. Both installed
crate manifests declare MIT OR Apache-2.0. No package version, checksum, source
pin, generated binding, migration, route or existing EMP digest changes.

## Observed development checks

All exact streams and command/revision/dirty-state receipts are retained under
`/tmp/engram-native-seal-evidence.p2A4Xd`; the coordinating root retains the final
archive and fixed integrated gate. These development outputs are not relabeled
as a clean fixed implementation gate.

- Public seam RED: unresolved module, exit 101 (`01-red.log`). One subsequent
  syntax error was corrected (`02-green.log`, despite its label, exit 101);
  the initial complete archive/tree/receipt tracer then passed (`03-green.log`).
- Negative corpus initially exposed a test-helper panic on missing auth metadata;
  the helper was corrected to use a separate synthetic configured key identity
  (`04-negative-endpoints.log` failed, `05-negative-endpoints.log` eight PASS).
- Actual 64 MiB archive plus one extra byte, actual 65,536 members and complete
  65,537-member counterexample, and positive composition: three PASS in 92.76s
  (`11-actual-endpoints.log`). This is test-run timing, not a performance claim.
  Later oracle work avoids rebuilding unrelated small-case receipts for huge
  endpoint inputs; it does not reduce endpoint size or validation.
- Inclusive 1 MiB receipt/one-over, native 32/64/65/128-byte HMAC keys and
  31/129-byte failures, 1/128-character key IDs and invalid IDs, 10/240-byte
  destination paths and one-beyond, actual metadata arrays 0/1/2/3/4, unknown/
  duplicate/missing fields, all copied metadata and key presence/value mismatch
  controls run through the same public consumer.
- HMAC verification removal, tree/archive-binding removal and required-space
  equality removal each produce a real test RED (`13`–`15` logs). The complete
  original production file was restored after each; restored SHA-256 is
  `502fedb19dad8a208906d749a8534267feb22e8f5fc0141ea97305bb143fd28d`.
- Core all-target Clippy passes with warnings denied (`20-clippy-final.log`),
  after fixing one excessive function length and four test-format warnings;
  no lint suppressions or production limits were weakened.
- Whole `engram-core` regression: 228 tests and three compile-fail doctests PASS
  (`21-core-all.log`, SHA-256
  `4247394cfef344e9afae592eb79f28c839b3d73eec51705a953ea0de5a41f970`).
  This includes the ten new seal tests and all existing archive/index/tree/AR
  regressions. The final new seal suite completed in 45.87s; no test was ignored.
- Routine Python: two PASS, one explicit optional-jsonschema SKIP (`10-python`).
  Supplemental `/usr/local/bin/python3.14` with installed jsonschema: all three
  PASS, including closed-schema required-null/unknown-field checks (`18-machine-schema`).
  Ruff format and checks PASS (`16`–`17`).
- `just fmt` PASS (`22-just-fmt`), preserving checksum-verified original sources;
  regenerated contract manifest covers 90 files (`23-fixture-manifest`). The
  independent oracle regenerates unchanged fixture bytes (`24-oracle`).
- Documentation check (`26-doc-links`) passed repository-aware links, generated
  references and broken-link self-tests, then FAILED strict MkDocs on two
  inherited native-tree `docs/`-to-`specs/` Markdown links (existing RFC/C-02 report).
  The root already owns their integration fix. No new seal link warning occurred;
  this lane does not relabel the failed documentation command as PASS.

## Delivery and limitations

The coordinating root performs independent Standards and Spec review against a
fixed point, then the combined clean `just fmt`, `just lint`, `just test` and
explicit persistence gate. Per root's concurrency instruction, redundant lane
full lint/multilanguage/PostgreSQL/persistence gates are NOT_RUN here. Core and
contract checks do not establish Hub native ownership, key configuration,
current consent, native executable PASS, publication durability, model/frame
qualification, physical or simulator execution, or cross-repository acceptance.

Homewalk must consume this exact unreleased receiving profile, native source
pin, machine-schema/fixture manifest and the final integrated revision recorded
by the root. This branch does not advance the existing published handoff tuple,
the canonical task statuses or the definition of staged import COMPLETE.
