# Runtime qualification documentation link correction

Post-merge validation of `c20eca0b0ded40c352d2e6261a201eee3f7dd50d`
found 14 repository-relative links outside MkDocs' documentation tree. All
targets exist at that exact commit. Four qualification documents now use
immutable GitHub `blob` links for files and `tree` links for directories.
Only the link destinations change; qualification claims and artifact bytes
remain unchanged.

The [manifest](manifest.json) authenticates the [receipt archive](receipts.tar.gz),
including original root logs, target identities, exact before/after document
bytes, command receipts and the URL-only comparison. The isolated contracts
worktree remained clean throughout its three root commands. The correction
was prepared separately in the foundation worktree.

| Check | Observed result |
| --- | --- |
| Exact merged root `just fmt` | PASS, 4.799 seconds; source unchanged |
| Exact merged root `just lint` | FAIL, 46.225 seconds; 14 strict MkDocs warnings |
| Exact merged root `just test` | FAIL, 179.366 seconds; 249 of 250 legacy Python tests passed; C02 found stale `Cargo.lock` catalog metadata |
| Narrow strict documentation reproduction | FAIL, 5.055 seconds; the same 14 warnings |
| Strict documentation after URL correction | PASS, 3.288 seconds |

The packet retains the exact unexecuted script tails: lint stopped before
protocol/database/conformance checks; test stopped before native package,
database, restart, projection, telemetry and conformance stages. Private
artifact acceptance was not configured or reached. The separate catalog
correction, independent review and combined clean root gates remain
coordinator-owned. No LIVE call, operative policy activation, G1 or full
campaign acceptance is claimed.

The changes affect documentation navigation only: no EMP/API/schema/data,
authorization, generated source, dependency, lockfile or asset change. No
external Homewalk application was accessed. The logs are local test and build
receipts; a limited scan of the six root output files found no private-key,
provider-key, bearer-header or configured-private-path patterns. This is a
bounded scan, not a guarantee about unrelated files. Final documentation and
whitespace check receipts are retained in the same archive.
