# Hub fuzz targets

`append_events_malformed` sends arbitrary bytes through the raw Event
schema-admission boundary and the allocation-free gRPC message preflight before
the generated EMP `AppendEventsRequest` decoder or up to 64 decoded
`event_wires`. It also drives the transport-neutral M1-006 call validator with
isolated batch-shape, Scope-context, robot-boot-ID, compression, and exact-wire
batch-hash inputs without creating an async runtime or storage adapter. The
batch-shape selector constructs at most the 5 MiB input size plus small vector
overhead; it never clones the decoded repeated-wire collection.

Run from the repository root after installing `cargo-fuzz`:

```sh
cargo fuzz run --fuzz-dir services/hub/fuzz append_events_malformed -- -max_len=5242880
```

The deterministic repository gate does not require `cargo-fuzz`:

```sh
./scripts/mise.sh exec -- ./scripts/hub-fuzz.sh check
```

`scripts/lint.sh` runs the locked nested-workspace format and Clippy checks.
`scripts/test.sh` compiles the target, while `scripts/check-lockfiles.sh` proves
locked metadata validation accepts the committed nested graph and leaves
`services/hub/fuzz/Cargo.lock` byte-identical. Dependency refresh remains a
separate reviewed operation. The security policy inventories this workspace
separately and applies the same cargo-deny license, source, and ban rules as the
root workspace. The isolated manifest also mirrors the root
`unsafe_code = "forbid"`, Clippy `all = "deny"`, and `pedantic = "warn"` policy
instead of silently dropping workspace lints.

## Dependency provenance

The nested lockfile is generated with the repository-pinned Cargo toolchain;
it is not hand-edited. Direct dependency intake is:

| Dependency | Source and integrity | License and redistribution | Role |
|---|---|---|---|
| `engram-core` and `engram-hub` `0.1.0-dev.0` | Local paths in this repository | Repository `Apache-2.0`; preserve `LICENSE` and `NOTICE` when redistributed | Canonical Event admission and the production append-call validator |
| `libfuzzer-sys 0.4.10` | crates.io index; lock checksum `5037190e1f70cbeef565bd267599242926f724d3b8a9f510fd7e0b540cfa4404`; upstream `https://github.com/rust-fuzz/libfuzzer` | `(MIT OR Apache-2.0) AND NCSA`; preserve the selected wrapper terms plus the mandatory bundled-runtime terms and notices | `build.rs` compiles and links the bundled LLVM libFuzzer runtime used by `fuzz_target!` |
| `prost 0.14.1` | crates.io index; lock checksum `7231bd9b3d3d33c86b58adbac74b5ec0ad9f496b19d22801d773636feaa95f3d`; upstream `https://github.com/tokio-rs/prost` | `Apache-2.0`; preserve its license and notices | Decode arbitrary bytes with the generated EMP message implementation |

The published `libfuzzer-sys 0.4.10` manifest and README declare the mandatory
NCSA term, while its bundled C++ source headers identify Apache-2.0 with the
LLVM exception and the crate contains no standalone NCSA text. The executable
policy therefore conservatively enforces the published SPDX expression. This
record is dependency-intake evidence, not a legal opinion or a release approval.
