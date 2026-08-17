# M1-005 remote evidence transport research note

> **Status: exploratory architecture note with a later implemented candidate.**
> This note is not an RFC, ADR, or locked D5-D8 decision. The original research
> did not resolve or test dependencies; the 2026-08-15 update below records the
> narrower presigned-only implementation and its evidence.

Research date: 2026-08-11. The proposal covers bounded HTTPS reads,
S3-compatible `GetObject`, and short-lived presigned `GET` for exact MCAP
evidence.

## 2026-08-15 implementation update

Engram now has a concrete presigned HTTPS `GET` candidate behind the existing
`McapIndexSource`. It implements only the narrow path-style, URI-query-auth
portion of this proposal: caller-supplied Rustls roots, exact stable-authority
and canonical bucket/key path binding, identity `200` responses, no retries or
redirects, one shared in-flight admission permit, one absolute deadline, and
the existing streamed size/SHA-256/MCAP integrity boundary.

The Hub manifest directly pins `hyper-rustls 0.27.9` (Apache-2.0 OR ISC OR
MIT), `hyper-util 0.1.20` (MIT), and `rustls 0.23.43` (Apache-2.0 OR ISC OR
MIT). Only `hyper-rustls` was new to the resolved production graph; the other
families and Ring provider were already resolved. The main and Hub-fuzz locks
were regenerated, the source built under Rust 1.97.1, and real Rustls loopback
tests plus strict Hub Clippy passed. `webpki-roots` was not added because its
current top-level license is outside the repository allowlist; production
public/platform/site trust loading remains an operations decision.

This implemented candidate still does not provide direct credential-backed S3,
AWS SDK signing/presign issuance, signed headers, virtual-hosted addressing,
root rotation, mTLS, ranges, or production Hub/viewer composition. Those
remain non-accepted future decisions; see the M1-005 task report and engineering
ledger for the exact completion boundary, runtime matrix, and rollback path.

## Implemented prerequisites

Candidate head `1c48ddea1e9d62eebcb51865a587b049becc4058` implements
transport-independent prerequisites only:

- `WholeObjectMcapIndexer` accepts ordered chunks, rejects declared or
  authoritative size conflicts, enforces the configured cap and exact-size
  ceiling without appending a rejected chunk, poisons the collector on its
  first failure, requires an authoritative SHA-256 at construction, and
  withholds catalog facts until final size, digest, and MCAP parsing succeed.
- `PresignedReadCapability` structurally parses an exact HTTPS URI and exposes
  its preserved bearer bytes only after the authorized stable endpoint
  authority matches and an injected clock is strictly before expiry. The
  authority-only preflight repeats that expiry check at URI release immediately
  before every dispatch or retry.

This does not implement network I/O, TLS, S3 signing, credential custody,
redirect/status handling, deadlines, or canonical bucket/key binding. In
particular, authority-and-expiry preflight is not a trusted presign contract;
D5 and D7 must still decide object-path encoding, issuer/signature rules,
signed headers, TTL, and effective credential expiry.

## Proposed architecture

Add one bounded `RemoteObjectReader` seam with two adapters after Engram access
and privacy authorization has succeeded:

1. `S3CompatibleSource` uses the official AWS SDK for Rust to perform
   `GetObject` from an authorized stable locator. Resolve the locator's exact
   endpoint origin through a server-owned endpoint-profile registry. Each
   shared profile owns region, virtual-hosted versus path-style addressing,
   TLS trust, refreshable credentials, timeouts, retry budget, and object-size
   limit. The S3 builder exposes `endpoint_url`, `force_path_style`,
   `credentials_provider`, timeout, and retry settings.
   ([S3 configuration API](https://docs.rs/aws-sdk-s3/1.140.0/aws_sdk_s3/config/struct.Builder.html),
   [AWS client configuration](https://docs.aws.amazon.com/sdk-for-rust/latest/dg/config-code.html))
2. `PresignedGetSource` asks an internal `PresignedGetProvider` to generate a
   short-lived `GetObject` request for that same authorized stable locator,
   then immediately sends the returned method, URI, and every returned header
   through an HTTPS-only Hyper/Rustls client. Do not accept arbitrary
   presigned URLs in events, catalog rows, or public API inputs. AWS describes
   direct use of the standalone SigV4 signer as an advanced path unnecessary
   for most users.
   ([AWS Rust presigning guide](https://docs.aws.amazon.com/sdk-for-rust/latest/dg/presigned-urls.html))

Both adapters return bytes only after final size and whole-object SHA-256
verification. They do not write evidence blobs to SQL. Unknown endpoint
profiles, profile/locator mismatches, missing or expired credentials, and
non-HTTPS production origins fail before network I/O.

For TLS, construct `rustls::ClientConfig` with explicit trust anchors and pass
it through `HttpsConnectorBuilder::with_tls_config(...).https_only()`. Rustls'
normal verifier checks the configured trust chain, expiry, and DNS name. Do not
use the dangerous verifier API or add a trust-any mode.
([hyper-rustls HTTPS-only connector](https://docs.rs/hyper-rustls/0.27.9/src/hyper_rustls/connector.rs.html),
[rustls server verification](https://docs.rs/rustls/0.23.42/src/rustls/webpki/server_verifier.rs.html#221-231))

Use refreshable, short-lived workload credentials scoped to `s3:GetObject`.
Credentials never belong in a stable locator. AWS recommends temporary
credentials for workloads, and its standard provider chain refreshes them.
([AWS IAM workload guidance](https://docs.aws.amazon.com/IAM/latest/UserGuide/best-practices.html),
[AWS Rust credential chain](https://docs.rs/aws-config/1.10.1/aws_config/default_provider/credentials/index.html))

## Bounded whole-object v0

The first implementation should fetch complete objects only:

- inputs are the authorized stable locator, authoritative expected byte count
  and SHA-256, one absolute deadline, and one exact endpoint profile;
- send `GET` without `Range` and request the identity representation;
- accept only `200 OK`; reject all redirects, `206`, `416`, and non-identity
  `Content-Encoding`;
- when `Content-Length` exists, require it to equal the expected byte count and
  remain within the configured cap;
- enforce the cap while consuming the body even when the header is absent or
  false;
- require the final streamed count to equal the expected count;
- compute SHA-256 over the exact received bytes and compare it with the catalog
  identity before MCAP parsing or catalog publication;
- use optional S3 checksums only as defense in depth; never substitute ETag for
  Engram SHA-256 because multipart ETags are not whole-object MD5 digests.

For Hyper, wrap the body with `http_body_util::Limited` before collection or
iterate frames with a checked running total. `BodyExt::collect` alone is not a
limit. For the AWS SDK `ByteStream`, apply the same running bound rather than
using an unbounded collection helper.
([bounded Hyper body](https://docs.rs/http-body-util/0.1.5/src/http_body_util/limited.rs.html),
[`GetObjectOutput`](https://docs.rs/aws-sdk-s3/1.140.0/aws_sdk_s3/operation/get_object/struct.GetObjectOutput.html),
[S3 checksum semantics](https://docs.aws.amazon.com/AmazonS3/latest/userguide/checking-object-integrity-upload.html))

Reject redirects explicitly. S3 can return `301` or `307` for legacy or
wrong-region endpoints; following one would leave the policy-authorized origin
and can invalidate the signed host. Configure the correct endpoint instead.
Hyper's zero-follow behavior is inferred from its response-oriented API rather
than stated as a user-facing guarantee, so a fixture must prove that a `3xx`
causes no second request.
([S3 endpoint redirects](https://docs.aws.amazon.com/AmazonS3/latest/userguide/VirtualHosting.html),
[Hyper client API](https://docs.rs/hyper-util/0.1.20/hyper_util/client/legacy/struct.Client.html))

Use one absolute Tokio deadline around signing, dispatch, response validation,
the entire body stream, hashing, and verified return. Add a shorter connection
timeout and explicit retry maximum beneath that deadline. Tokio timeouts cancel
by dropping the inner future and only observe time when it yields. AWS SDK
operation timeouts do not cover consuming a returned `ByteStream`, so an outer
deadline remains required.
([Tokio timeout behavior](https://docs.rs/tokio/1.53.1/tokio/time/fn.timeout.html),
[AWS Rust timeout behavior](https://docs.aws.amazon.com/sdk-for-rust/latest/dg/timeouts.html),
[AWS Rust retry behavior](https://docs.aws.amazon.com/sdk-for-rust/latest/dg/retries.html))

Treat each presigned URL as a bearer capability: create it only after
authorization, bind it to the exact endpoint/bucket/key/method, use a short
configurable TTL, preserve every signed component, and never persist or emit it
in logs, errors, telemetry, or metric labels. Its effective expiry is the
earlier of configured expiry and the signing credential's expiry or
revocation. Engram still applies its own deadline and final hash.
([AWS presigned URL properties](https://docs.aws.amazon.com/AmazonS3/latest/userguide/using-presigned-url.html))

Range reads are deferred. If later required, validate exact `206` and
`Content-Range`, recognize that `206 Content-Length` covers only the returned
part, bind every range to one immutable version or conditional ETag, and retain
a separate whole-object identity proof.
([RFC 9110 range requests](https://www.rfc-editor.org/rfc/rfc9110.html#name-range),
[RFC 9110 `206`](https://www.rfc-editor.org/rfc/rfc9110.html#name-206-partial-content),
[S3 `GetObject` range behavior](https://docs.aws.amazon.com/AmazonS3/latest/API/API_GetObject.html#API_GetObject_Examples))

## Dependency candidates

These versions were verified in primary package metadata on 2026-08-17. Their
declared MSRVs are below Engram's Rust 1.97.1. That is metadata compatibility,
not a resolved or compiled Engram dependency graph.

| Crate | Candidate version | Declared MSRV | Top-level license | Role |
|---|---:|---:|---|---|
| `hyper` | existing 1.11.0 | 1.63 | MIT | HTTP client core |
| `hyper-util` | existing 0.1.20 | 1.64 | MIT | pooled Tokio client |
| `http-body-util` | existing 0.1.5 | 1.61 | MIT | enforced body limit |
| `tokio` | existing 1.53.1 | 1.71 | MIT | deadlines and async I/O |
| `hyper-rustls` | 0.27.9 | 1.85 | Apache-2.0 OR ISC OR MIT | HTTPS connector |
| `rustls` | 0.23.42 | 1.71 | Apache-2.0 OR ISC OR MIT | explicit TLS config |
| `aws-sdk-s3` | 1.140.0 | 1.94.1 | Apache-2.0 | S3 GetObject and presigning |
| `aws-config` | 1.10.1 | 1.94.1 | Apache-2.0 | region and credential providers |
| `aws-credential-types` | transitive 1.3.0 | 1.94.1 | Apache-2.0 | opaque credentials |
| `aws-sigv4` | transitive 1.5.1 | 1.94.1 | Apache-2.0 | SDK request signatures |

Primary package metadata:
[`hyper`](https://docs.rs/crate/hyper/1.11.0),
[`hyper-util`](https://docs.rs/crate/hyper-util/0.1.20),
[`http-body-util`](https://docs.rs/crate/http-body-util/0.1.5/source/Cargo.toml),
[`tokio`](https://docs.rs/crate/tokio/1.53.1/source/Cargo.toml.orig),
[`hyper-rustls`](https://docs.rs/crate/hyper-rustls/0.27.9/source/Cargo.toml),
[`rustls`](https://docs.rs/crate/rustls/0.23.42),
[`aws-sdk-s3`](https://docs.rs/crate/aws-sdk-s3/1.140.0/source/Cargo.toml),
[`aws-config`](https://docs.rs/crate/aws-config/1.10.1/source/Cargo.toml.orig),
[`aws-credential-types`](https://docs.rs/crate/aws-credential-types/1.3.0/source/Cargo.toml.orig),
and [`aws-sigv4`](https://docs.rs/crate/aws-sigv4/1.5.1/source/Cargo.toml.orig).

Resolve and pin the full graph before choosing reduced AWS features. Record the
resolved licenses and advisories; top-level metadata does not cover transitive
provenance.

## Required tests

1. Exact endpoint profile, bucket, and percent-sensitive object-key binding.
2. Unknown origin and profile mismatch rejected before any request.
3. Valid certificate/name succeeds; unknown CA, expired certificate, wrong
   name, HTTP, and TLS downgrade fail.
4. Exact `200` length and SHA-256 succeeds.
5. Declared or streamed oversize, short/long/truncated body, missing length,
   changed hash, and stalled body fail without durable publication.
6. Every `3xx` produces zero follow-up requests; `206` and `416` fail in v0.
7. One absolute deadline covers headers and every chunk; cancellation leaves no
   catalog or event-reference mutation.
8. Direct S3-compatible `GetObject` works against a pinned local fixture for
   each supported addressing mode.
9. Temporary credentials, session token propagation, refresh, expiry, wrong
   region/key, and access denial behave deterministically.
10. Internally generated presigned GET works before expiry, fails after expiry
    where the fixture supports it, preserves signed headers, and never appears
    in diagnostics or telemetry.
11. Direct and presigned paths yield identical bytes, size, SHA-256, and MCAP
    projection.
12. Optional S3 checksum disagreement fails; checksum absence still requires
    Engram SHA-256.
13. Concurrency and cancellation respect a bounded in-flight request and byte
    budget.

No real AWS account, pinned third-party S3-compatible server, provider
credential, or direct-S3 result is claimed. The later presigned-only update
does prove a generated test CA/certificate and loopback HTTPS transport; it
does not broaden the original direct-S3 claims.

## Unresolved decisions and source gaps

- **S3-compatible conformance:** AWS sources do not prove every compatible
  server. Select and pin a supported local object-store fixture and prove its
  endpoint, path-style, signing, TLS, conditional, and presigning behavior.
- **Plain HTTP:** the current stable locator accepts HTTP origins. Decide
  whether the canonical type becomes HTTPS-only or HTTP survives solely in a
  separately configured loopback test profile.
- **Trust roots:** choose reviewed public roots, platform verification, or a
  configured site CA, plus its update and audit lifecycle. M1-005 must not
  invent the later managed-mTLS design.
- **Presign boundary:** decide the issuer, maximum TTL, audience/network
  constraints, audit fields, revocation semantics, and whether Hub proxies
  bytes or the viewer receives the capability. Hub proxying is the simplest v0
  authorization and non-disclosure boundary.
- **Redirect guarantee:** zero-follow is an inference from Hyper's API/source;
  make it a tested Engram property.
- **Dependencies:** The presigned-only Hyper/Rustls graph was fetched,
  resolved, built, and reviewed for top-level source/license as recorded above.
  A full dependency-license/advisory scan remains deferred, and the exact AWS
  feature set is still unproven because the AWS SDK was not added.
- **Operational limits:** primary sources describe mechanisms and library
  defaults, not valid Engram file-size, latency, retry, or TTL budgets. Reuse
  canonical limits where defined and review any new configuration.
- **Range optimization:** requires an immutable-version, caching, and identity
  design before it can replace any whole-object operation.
