# Rust crates

Rust edge-kernel and deterministic-core packages live here. Generated bindings
belong in `gen/rust`, never in a hand-edited crate source directory.

`engram-version` owns build identity, strict EMP major-version compatibility,
and the version object future Rust service health endpoints must embed. Its
`engram` binary currently implements only the `version` command; it does not
claim the later product CLI surface.
