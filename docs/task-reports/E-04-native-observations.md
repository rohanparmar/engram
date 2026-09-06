# E-04 native AR source-observation prerequisite

## Signed-zero and collection-bound review remediation

The bounded remediation starts from the frozen AR checkpoint
`6d981ec3c19cb29f2bd5d4043befd1f2322a9041` on
`task/E-04-native-ar-fixes`. Independent Standards found one actual selfhash
defect and one collection-limit evidence gap. This section records their
implementation/evidence remediation, not self-certified review closure.

Two public decoder regressions reproduced the real defect: a Python-hash-valid
integer `-0` returned HashMismatch, while replacing its selfhash with the
different floating `-0.0` hash incorrectly returned Ok. Pinned serde_json's
`parse_number` classifies integer `-0` as floating negative zero; Python's
native owner hashes it as integer `0`. The fix applies only after the complete
closed JSON validation: a quote/escape-aware lexical pass replaces the minus
of complete integer `-0` tokens with whitespace in a scratch parsing buffer.
Both token boundaries are checked, so exponent `-0e-0`, genuine floating zero,
string literals and escaped Unicode retain their native meaning. Retained
bytes and raw SHA-256 are unchanged. No dependency/feature/version/lock change,
new public constructor, authority, schema or guard relaxation is introduced.

Nine independent Python oracle cases cover `-0`, `-0.0`, `-0e0`, `-0E+0`,
`-0e-0`, literal/quoted/backslash string content, escaped and unescaped Unicode,
an integer timestamp field and an inner matrix element. The first lexical-fix
attempt still mishandled an exponent sign; that failure is retained separately,
and complete start/end token checks made the full corpus pass. The wrong-hash
negative remains required. The original seven vectors and exact embedded raw
bytes compare identically to the frozen base.

Eight compact Python-generated recipes independently pin the exact raw bytes'
digest, length and native selfhash for actual anchor counts 0/1/65,536/65,537
and sorted lineage counts 0/1/128/129. Rust creates the full documents with
unique IDs, matches the independent raw digest before calling the public
decoder, and uses a sufficient explicit byte budget. These are actual arrays,
not only edits to declared limits. Both inclusive maxima pass; empty and
overflowing collections fail. No giant duplicate fixture is committed.

Six separate deliberate guard mutations each went RED: allowing empty anchors,
lowering the inclusive anchor limit, allowing one extra anchor, and the
corresponding three lineage changes. All original 1..65,536 and 1..128 guards
were restored exactly before the final suite. These are sensitivity experiments
closing missing evidence, not six newly discovered production defects.

Exact development output is retained under
`/tmp/engram-ar-remediation-evidence.SeXjKN/`. The public signed-zero command is
`cargo test --locked -p engram-core --test homewalk_native_observations negative_zero`;
the actual endpoint command filters `collection_endpoints`. Observed final
results: all 194 engram-core tests plus one compile-fail doc test pass, including
the ten AR public-seam tests; 31 Python tests, the expanded independent oracle,
focused all-target Clippy/Ruff, `just fmt`, `just lint` and manifest checks pass.
Full combined `just test`/persistence tests were not run in this parallel lane.
Independent closure review, native package qualification and Homewalk/Swift/
device acceptance remain parent-owned gates, never inferred from remediation.

The sealed archive `/tmp/engram-ar-remediation-evidence.SeXjKN.tar.gz` contains
21 exact streams and a README (23 tar entries including its directory), SHA-256
`2f906544142487ad76067715a21ebb0a89ff993c905f5d0ce251186cb5f234ae`.

Selected exact stream hashes (all streams retained, including the unsuccessful
intermediate lexical attempt):

| Stream | Result | SHA-256 |
| --- | --- | --- |
| `negative-zero-public-red.log` | both original public failures reproduced | `d644810e690a77293e1b6b604795268e7206dd9ca2065fb61a3f5ccb61dfd248` |
| `negative-zero-complete-green.log` | nine cases and wrong-hash negative PASS | `466afc7c9998aaadfed26b8bf1eb69b7685ffb55bc423b051250ea30cc51d178` |
| `anchor-empty-guard-mutation-red.log` | deliberate mutation RED | `b676237ce03eae646412b7e9190027188a90cfc67c4dff5f5303d81b4608e172` |
| `anchor-inclusive-guard-mutation-red.log` | deliberate mutation RED | `951f194bdf5ee182c550e7aa1e4f4a12c8b25e1d6169a1ff99731d22168bdfcb` |
| `anchor-overflow-guard-mutation-red.log` | deliberate mutation RED | `56a50ee3d35ef5a6d4b76aa310e919f00aaf7a50764d44a2938518836a54da40` |
| `lineage-empty-guard-mutation-red.log` | deliberate mutation RED | `1f2f18b5e7a3c9f738f403f4417c1a7bc0287263eaff32d395fe503fd6be5f1f` |
| `lineage-inclusive-guard-mutation-red.log` | deliberate mutation RED | `bc8561473cf651bb3e8d3a484bccbb832a70af463829d80d8278d6bcc87dc45e` |
| `lineage-overflow-guard-mutation-red.log` | deliberate mutation RED | `93c6f49ef1f8006ad8197881ffcb9310b748bd9e1fc42d5cd5f778d47bf2acb1` |
| `core-package-final.log` | 194 tests and one doc PASS | `0caf51b1692c5c0ff68f20daa28076c46895c65187a12d0d945c2cd9738d58e5` |
| `python-contracts-final.log` | 31 tests PASS | `a4ffe70e5803b6b229c1e8177e5323ef57dcdbb817d1c07e4794654039a4f4d2` |
| `just-lint.log` | complete static gate PASS | `8846e110fadd0a5a181f65d8ca4cb0c45cbdd218e8a611f5a3fdfbd324a1505a` |

## Original AR checkpoint evidence

Base: `7ceb362df77d341a48c1498863a489f172cb4e7d`; task branch
`task/E-04-native-observations`. This is the explicitly assigned C02/E03/E04
consumer slice, not completion of the original campaign requirements or mapped
canonical M2-001/M2-010/M5-004 tasks. Their statuses and original source bytes
remain unchanged. `specs/homewalk-demo/v1/native-observations.md` records the
fixed native contract, interface, provenance and exclusions.

## Implemented boundary

The public `decode_ar_anchor(exact_bytes, maximum_bytes)` entry point returns
opaque, immutable native AR observations after closed shape, duplicate-field,
ID/scope, intrinsic geometry/time/reference and exact native selfhash checks.
It retains original source IDs/kinds/classification, separately preserving raw
document SHA-256 and native selfhash. BODY is not coerced into an Engram object;
labels are not identity keys. No Deserialize/public-constructor bypass exists
for returned anchors. Unknown or ambiguous inputs yield value-free typed errors.

This owner does not admit Events, read files, resolve external transforms, prove
package membership, authenticate capture, grant consent, qualify measurements,
allocate identities, create Claims/projections or authorize dispatch. ROOMPLAN
is intentionally not exposed until its own complete continuation. The actual
native package/current source/identity composition remains parent-owned work.

## Test-first findings and exact evidence

Seven independently Engram-authored synthetic vectors use a Python-standard-
library hash oracle, not the Rust implementation or copied Homewalk examples.
They cover pretty JSON/raw-vs-self hashes, Unicode ASCII escaping, signed zero,
exponents, float-versus-integer tokens, native integer maxima, every native
anchor kind and 128 seeded confidence pairs. Rust tests cover closed fields,
duplicate IDs, temporal/geometry/scope drift, over-budget input and redaction.
The ordinary Python discovery gate also regenerates the fixture data and exact
embedded raw strings; outer container formatting is independently manifest-bound.

Observed behavioral REDs, all retained rather than rewritten as successes:

- The expanded independent float corpus rejected an otherwise-valid native
  selfhash. A minimized decimal `0.9570470026580679` proved default serde_json
  parsing was one ULP wrong (bits 4606795532594370266 versus 4606795532594370265).
  Its existing `float_roundtrip` feature fixed both the exact-bit experiment and
  public decoder corpus. That minimized public vector remains in the suite.
- A compile-fail public-construction test unexpectedly compiled when the anchor
  type directly derived Deserialize. Moving deserialization to a private record
  closed the bypass; the retained compile-fail test now passes.
- A valid native integer-valued float document failed with InvalidJson before
  the private checked JSON Schema integer conversion. The same positive corpus
  now passes without normalizing selfhash material. Fractional, negative,
  boolean, string and overflowing integer inputs remain rejected.

The first missing-module compilation RED is setup evidence, not a behavioral
failure. Initial Clippy failures were documentation/literal/closure diagnostics,
subsequently fixed without suppressions. One Python invocation selected managed
Python without protobuf and failed imports; rerunning with the configured root
venv succeeded. Formatting changed only the fixture's outer JSON layout, which
exposed an overstrict generator comparison; checking the independently derived
container data retains exact embedded raw strings and digests without treating
outer fixture indentation as native evidence.

Managed commands used root trusted tool caches, jobs2 and a private Cargo target:

```sh
cargo test --locked -p engram-core
cargo clippy --locked -p engram-core --all-targets -- -D warnings
python tests/homewalk_demo/generate_native_observations.py
PYTHONPATH=python:gen/python /Users/rohanparmar/Desktop/engram/.venv/bin/python -m unittest discover -s tests/homewalk_demo -v
ruff check tests/homewalk_demo/generate_native_observations.py tests/homewalk_demo/test_native_observations.py
just fmt
just lint
python tests/homewalk_demo/generate_manifest.py
```

Observed development results: 190 engram-core tests plus one compile-fail doc
test pass; the new Rust contract suite contributes six tests. 31 Python tests
pass including the new oracle; its standalone seven-vector generation check,
focused all-target Clippy, Ruff, `just fmt` and `just lint` pass. Exact initial
and final streams are retained in
`/tmp/engram-native-observations-evidence.DzASHY/`. Primary-source research is
`/tmp/engram-native-observations-research.weSJg2/findings.md`. Final fixed-revision
independent review and the combined full `just test`/persistence/compatibility
gate are not claimed by this lane; parent owns them after integration.

## Compatibility, safety and provenance

No proto/descriptors/generated bindings, Event hash domains, schema registries,
DB migrations, HTTP routes, policy bundles or native source files change.
The approved one-line serde_json feature change retains version 1.0.151 and the
existing lockfile. Cargo feature unification affects other workspace users of
that parser, so a fresh combined gate is required; earlier root076 results are
not evidence for this checkpoint. `manifest.json` is mechanically refreshed,
preserving all previous entries and pinning the new consumer inputs.

Source inspection used fixed Homewalk revision
`fceb11b0879f276d4a7094dfaada74a9c7df1810` through authenticated read-only GitHub
API. Native AR schema, Python selfhash/freshness/scope owner and Swift typed
intrinsics were checked. No upstream code/example is vendored; the upstream
CC0 notice is scoped to a different fixture directory. No physical precision,
benchmark, Homewalk execution, Swift/device acceptance or full E04 acceptance
is inferred from these locally observed synthetic checks.
