# Hub fuzz targets

`append_events_malformed` sends arbitrary bytes through the generated EMP
`AppendEventsRequest` decoder, the raw Event schema-admission boundary, and up
to 64 decoded `event_wires`. Inputs are capped at the gRPC decoder limit before
batch decoding; `SchemaAdmission` applies the canonical Event wire limits.

Run from the repository root after installing `cargo-fuzz`:

```sh
cargo fuzz run --fuzz-dir services/hub/fuzz append_events_malformed -- -max_len=5242880
```
