# Canonical JSON codec setup

Inspector pins `prost-reflect = 0.16.5`, with default features disabled and only
`serde` enabled. It consumes the canonical descriptor and generated Rust types;
the planned HTTP implementation adds strict input validation around the general
ProtoJSON codec rather than duplicating public data models.

The upstream [immutable manifest](https://github.com/andrewhickman/prost-reflect/blob/2d0e1847a07d2582ae3edf84dbb80f2684961fef/prost-reflect/Cargo.toml)
declares MIT OR Apache-2.0 and prost/prost-types 0.14 compatibility. The actual
frozen Inspector library compilation passed in 35.444 seconds with Engram's
unchanged exact prost/prost-types 0.14.1. This verifies compile compatibility;
runtime codec and HTTP qualification remain pending.

Operator-authorized managed setup resolved the graph in 11.097 seconds. Only
prost-reflect 0.16.5, serde-value 0.7.0 and ordered-float 2.10.1 are new package
identities; every old identity and checksum remains present. Inspector also
declares the existing local mission crate and already-locked ring 0.17.14 for
the coordinator's authenticated native gateway client. No new ring version or
handwritten cryptographic primitive is introduced. The standalone Hub fuzz lock
check passed in 0.218 seconds without changes.

Exact commands, package licenses/source identities, stdout/stderr and checksum
comparison are retained in [the archive](evidence/http-codec-setup-20260917.tar.gz)
and [manifest](evidence/http-codec-setup-20260917.manifest.json). Combined root
gates remain pending. Setup performs no policy activation, model inference or
LIVE testing.
