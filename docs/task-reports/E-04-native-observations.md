# E-04 native AR source-observation prerequisite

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
