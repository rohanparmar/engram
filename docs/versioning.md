# Version and build identity

Engram separates the application release from the Engram Memory Protocol,
database schema, and versioned model and policy artifacts. A release number is
never used as a substitute for any of those independent compatibility or replay
boundaries.

## Inspect a checkout or build

From a source checkout:

```bash
./engram version --json
just version
```

The Rust binary exposes the same command after a build:

```bash
cargo run --locked -p engram-version -- version --json
```

The JSON object reports:

- the SemVer application release and build identifier;
- the complete Git object ID and whether the build source was dirty;
- an RFC 3339 UTC build timestamp and its Unix-seconds value;
- current and supported draft EMP versions, compatible major, and stability;
- the latest expected database migration version; and
- exact active model and policy version inventories.

The current model and policy arrays are intentionally empty because M0 has not
activated either artifact class. Empty is a source-grounded state, not an
unknown value and not permission for a caller to infer a default.

## Authorities and consistency

[`VERSION`](https://github.com/rohanparmar/engram/blob/main/VERSION) owns the
application identifier (`rohanparmar/engram` hosts the current public repository
while `generalrobotics/engram` remains the future organization target in
Specification §16.2 #2).
[`config/version-metadata.toml`](https://github.com/rohanparmar/engram/blob/main/config/version-metadata.toml)
owns the
independent EMP, database, model, and policy identity fields. Cargo, Python, and
Node package manifests duplicate the application version because their package
managers require it. `tests/version_contracts.py` fails when those copies drift,
when the database version differs from the append-only migration manifest, or
when draft EMP metadata differs from the checked-in Protobuf package and draft
baseline.

`0.1.0-dev.0` is a SemVer development identifier. It is not evidence of a tag,
published artifact, stable protocol, benchmark result, or completed release.
The current `1.0.0-draft.2` EMP label describes the additive runtime-observation
shape while retaining `DRAFT_NOT_RELEASED`; `1.0.0-draft.1` remains supported
only for the legacy heartbeat/Goodbye shape. Exact negotiated version, never
same-major compatibility alone, enables the additive fields. M12-001 alone owns
stable EMP v1 publication and the first released compatibility baseline.

## Build metadata and reproducibility

Rust `build.rs` embeds the current commit, dirty marker, and build timestamp.
The source command calculates the same fields at invocation time. Release
automation may set all of these validated inputs:

| Variable | Meaning |
|---|---|
| `SOURCE_DATE_EPOCH` | Canonical non-negative UTC Unix seconds, bounded through year 9999 |
| `ENGRAM_BUILD_GIT_SHA` | Exact 40- or 64-character lowercase Git object ID |
| `ENGRAM_BUILD_GIT_DIRTY` | Exactly `0` for clean or `1` for dirty |

Overrides exist for reproducible, source-archive builds. Malformed values fail
closed. A release build must supply the exact Git values when `.git` metadata is
unavailable; substituting `UNKNOWN` is forbidden. The build identifier appends
`+g<12-char-sha>` and `.dirty` when applicable without changing the public
release precedence.

The dirty bit uses Git's complete normal worktree semantics: staged and
unstaged tracked changes, mode changes, tracked deletions, and non-ignored
untracked files all mark the build dirty. Read-only identity queries set
`GIT_OPTIONAL_LOCKS=0` so they cannot refresh the index as a side effect.

Identity queries are also repository-bound rather than caller-bound. The Rust
and Python frontends remove every ambient `GIT_*` variable case-insensitively,
plus `HOME` and `XDG_CONFIG_HOME`, before adding a deterministic locale,
disabled system/global configuration, and zero command-scope config injection.
Non-Git process state is retained so platform startup essentials such as
Windows `SystemRoot`, `PATHEXT`, and temporary-directory variables continue to
work. The child then receives the intended root as explicit
`--git-dir=<root>/.git` and `--work-tree=<root>` authorities together with
`GIT_OPTIONAL_LOCKS=0` and `--no-optional-locks`.

This blocks ambient repository selectors (`GIT_DIR`, `GIT_WORK_TREE`,
`GIT_COMMON_DIR`), index/object selectors (`GIT_INDEX_FILE`,
`GIT_OBJECT_DIRECTORY`, `GIT_ALTERNATE_OBJECT_DIRECTORIES`), discovery and
namespace controls (`GIT_NAMESPACE`, `GIT_CEILING_DIRECTORIES`,
`GIT_DISCOVERY_ACROSS_FILESYSTEM`), and injected configuration through
`GIT_CONFIG_COUNT`/`GIT_CONFIG_KEY_*`/`GIT_CONFIG_VALUE_*`,
`GIT_CONFIG_PARAMETERS`, `HOME`, or `XDG_CONFIG_HOME`. The allowlist also drops
other current Git controls such as shallow-file, replacement-ref, quarantine,
and reference-backend variables without needing a fragile denylist. Local
configuration is read only from the explicitly selected repository. Both
validated `ENGRAM_BUILD_GIT_*` overrides remain the higher authority and skip
Git entirely. The dynamically filtered namespace denies future Git variables
by default without breaking cross-platform process startup; `PATH`/Git
executable and non-Git process-runtime provenance remain release-toolchain
trust boundaries.

Cargo detects ordinary file changes by modification time, so no finite path
inventory can make checkout-derived identity complete: chmod may preserve
mtime, content can be rewritten with its prior mtime, an untracked path has no
pre-existing watch target, and an entire watched directory can disappear. When
either Git identity field comes from the checkout, `build.rs` therefore emits
one intentional nonexistent sentinel beneath `OUT_DIR`. Cargo reruns the build
script on every invocation and Git recomputes the exact SHA and dirty bit. The
review fixture measured roughly 0.7 seconds for this warm correctness cost; it
is a local observation, not a performance guarantee.

When both `ENGRAM_BUILD_GIT_SHA` and `ENGRAM_BUILD_GIT_DIRTY` are present and
valid, they own identity completely and the sentinel is omitted. Repeated
release/source-archive builds can then remain fresh and reproducible until a
declared static input or override changes. Invalid overrides still fail closed.

## Protocol compatibility

Both the Rust and Python APIs parse strict SemVer and compare the peer major to
the configured EMP compatibility major. Same-major versions pass this first
boundary; malformed versions fail with `ENGRAM_PROTOCOL_VERSION_INVALID`, and
unknown majors fail with `ENGRAM_PROTOCOL_VERSION_MISMATCH`:

```bash
./engram version --check-protocol 1.3.0
./engram version --check-protocol 2.0.0  # exits nonzero
```

Major compatibility is necessary but not sufficient authorization to accept a
schema, sync, model, or policy update. Later negotiation tasks must still apply
their exact descriptor, capability, signature, and activation rules. This M0
contract does not publish EMP or weaken the immutable draft-baseline policy.

## Health endpoints

The local Hub, model-gateway, Inspector, and Temporal-worker placeholders expose
the release in `/healthz` and `/version`. They remain explicitly
`NOT_IMPLEMENTED`; a static placeholder cannot claim a compiled Git SHA or
timestamp. `scripts/dev.sh health` verifies those live receipts against
`VERSION`.

Every real service must embed the complete `engram_version::BuildInfo` version
object in its health response and expose the same data at `/version`. A service
must not derive live model/policy versions from the application release or
silently replace an empty inventory with a guessed default.

## Release guidance

Changing `VERSION` is not a release by itself. Follow the governed release
process: review the exact commit, changelog, compatibility and rollback impact,
tests, security and license evidence, provenance, SBOM where applicable,
artifact checksums, signatures, and required human approvals. Failed or rolled
back publication remains auditable rather than being erased from history.
