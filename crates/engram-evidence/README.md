# `engram-evidence`

This candidate crate contains bounded evidence domain types, a pure routing
gate, and a functionality-first MCAP catalog model. It does not parse MCAP,
access the filesystem or an object store, mint presigned URLs, adapt
`EventEnvelope`, or persist data.

`ProvisionalReadPlan` is deliberately not a wire or persistence contract. A
future accepted RFC must still decide how log time, publish time, opaque source
order, per-channel order, and frame facts become an authoritative read. The
current `mcap-log-time-channel-order-half-open-v0` profile is explicitly
provisional: it uses exact MCAP log-time nanoseconds, half-open ranges, and
zero-based per-channel message ordinals so the vertical slice can be exercised
without claiming final EMP semantics.

`CatalogedMcap` stores index facts but never payload bytes. It resolves an exact
digest-bound reference only after the caller supplies the currently observed
content digest. Event adaptation, tenant/site/actor/purpose authorization,
durable catalog storage, and viewer wiring belong to the Hub boundary and are
not implied by this crate.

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
