# `engram-evidence`

This candidate crate contains only bounded, event-independent evidence domain
types and a pure routing gate. It does not parse MCAP, access the filesystem or
an object store, mint presigned URLs, adapt `EventEnvelope`, or persist data.

`ProvisionalReadPlan` is deliberately not a wire or persistence contract. A
future selector must decide how log time, publish time, opaque source order,
per-channel order, and frame facts become a read. This crate preserves those
facts without choosing one as authoritative.

Stable locators store either a logical local-root ID plus a traversal-safe
relative path, or an S3-compatible endpoint origin plus separate bucket and
object-key fields. A presigned URL is a short-lived read capability and must be
produced only by a future authorized adapter; it is never a stable locator.

## Dependency provenance

- `sha2` 0.10.9 is the RustCrypto pure-Rust SHA-2 implementation already
  resolved by the workspace, sourced from crates.io and licensed
  `MIT OR Apache-2.0`. Reusing that exact reviewed line avoids adding a second
  digest implementation. Its official crate documentation defines the
  one-shot `Sha256::digest` API used here:
  <https://docs.rs/sha2/0.10.9/sha2/>.
- `http` 1.5.0 is the Hyperium HTTP types crate, sourced from crates.io and
  licensed `MIT OR Apache-2.0`. It was already resolved in the workspace and
  its official `Uri` documentation defines the component parser used to reject
  endpoint paths, queries, fragments, and user information:
  <https://docs.rs/http/1.5.0/http/struct.Uri.html>.

Both are exact direct pins. No network or I/O dependency is included.
