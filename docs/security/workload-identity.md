# Workload identity and mTLS

## Current boundary

M3-006A adds a certificate-adapter path for the Edge-to-Hub sync stream. It is
an implementation candidate, not formal M3-006 completion: M0-011, M3-004, and
M3-005 remain `TODO` dependencies, the sync protocol is still Draft, and Hub
receipts remain `LOCAL_DEVELOPMENT_ONLY`.

The secure path has two independent gates:

1. Tonic/rustls performs an mTLS handshake against explicitly configured PEM
   trust roots. The Edge validates the Hub's DNS SAN and presents a client
   certificate; the Hub requires a client certificate signed by its configured
   client CA bundle.
2. `engram-identity` parses the TLS-verified client leaf, requires exactly one
   valid SPIFFE URI SAN, enforces a configured maximum certificate lifetime,
   applies identity/certificate revocations, and resolves the exact SPIFFE ID
   through an explicit tenant/site/robot binding. The sync handler is not
   constructed unless that binding equals the configured sync Scope.

Neither request metadata nor the `HELLO` body grants workload authority. The
stable boot ID remains a protocol assertion and is not embedded in workload
identity.

## Identity mapping decision

SPIFFE IDs are treated as opaque, canonical identifiers. Engram does **not**
derive tenant, site, or robot authority from URI path segments. An operator
must configure the complete exact SPIFFE ID together with one UUIDv7
tenant/site/robot Scope. This avoids locking an external URI namespace before
an ADR/RFC is accepted and prevents a syntactically plausible URI from
authorizing itself.

The certificate adapter canonicalizes the SPIFFE scheme and trust domain using
the pinned `spiffe` crate, rejects zero or multiple URI SANs, and never falls
back to a certificate fingerprint as the stable identity. Leaf SHA-256 values
are available only for certificate-specific revocation and audit evidence, so
a normal key rotation can preserve the SPIFFE ID and Scope binding.

The peer leaf must also satisfy the immutable SPIFFE X.509-SVID profile: a
nonempty SPIFFE path, present `basicConstraints` with `cA=false`, critical
`keyUsage` with `digitalSignature` and without CA/CRL signing, and both
`serverAuth` and `clientAuth` whenever extended key usage is present. An empty
Subject also requires a critical Subject Alternative Name extension. A
CA-trusted certificate that fails that workload profile is denied.

## Edge configuration

The existing plaintext constructor remains numeric-loopback-only. A secure
daemon configuration requires the six sync identity/Scope flags plus all four
mTLS flags:

```sh
/usr/local/bin/engramd \
  --ledger-path /var/lib/engram/edge-ledger.sqlite3 \
  --health-bind 127.0.0.1:8088 \
  --hub-endpoint https://hub.engram.internal:443 \
  --sync-peer-id 01989abc-0000-7000-8000-000000000001 \
  --sync-tenant-id 01989abc-0000-7000-8000-000000000002 \
  --sync-site-id 01989abc-0000-7000-8000-000000000003 \
  --sync-robot-id 01989abc-0000-7000-8000-000000000004 \
  --sync-robot-boot-id 01989abc-0000-7000-8000-000000000005 \
  --sync-certificate /run/engram/workload/svid.pem \
  --sync-private-key /run/engram/workload/svid-key.pem \
  --sync-ca-certificate /run/engram/workload/bundle.pem \
  --sync-server-name hub.engram.internal
```

All three PEM paths must be absolute. On the supported Unix adapter, each path
is atomically opened with no-follow and nonblocking flags, then the opened
descriptor must be a nonempty regular file of at most one MiB; symlinks,
directories, devices, sockets, and larger files fail closed. Non-Unix builds
fail this adapter closed. The caller waits at most two seconds for a read, and
each process retains at most three outstanding read workers so a stalled local
filesystem cannot create an unbounded detached-worker backlog. Reads occur
before every new Tonic connection. Connect and TLS handshake attempts have a
ten-second deadline, as do Hello/Ack response waits. A real stalled-Hello test
proves the public client returns a transport error at that bound without
creating a durable sync head or operation. A SPIFFE/SPIRE
materializer can atomically replace each file; a connection that observes a
mixed certificate/key/bundle generation fails the rustls handshake and the
bounded reconnect loop retries without changing or deleting the durable Edge
SQLite cursor/pending operation. The current three-path adapter does not
provide atomic set publication.
Incomplete TLS flags, HTTP on the secure constructor, HTTPS on the plaintext
constructor, an invalid server DNS name, or unreadable PEM files fail closed.

## Hub configuration

The current executable composition is the loopback-only
`engram-hub-local` candidate. In addition to its existing database, bind, and
Scope environment, secure gRPC sync requires this complete group:

```text
ENGRAM_HUB_LOCAL_TLS_CERTIFICATE=/run/engram/workload/hub.pem
ENGRAM_HUB_LOCAL_TLS_PRIVATE_KEY=/run/engram/workload/hub-key.pem
ENGRAM_HUB_LOCAL_TLS_CLIENT_CA=/run/engram/workload/bundle.pem
ENGRAM_HUB_LOCAL_ROBOT_SPIFFE_ID=spiffe://engram.example/robot/fixture
ENGRAM_HUB_LOCAL_MAX_CERTIFICATE_LIFETIME_SECONDS=3600
ENGRAM_HUB_LOCAL_REVOKED_SPIFFE_IDS=spiffe://engram.example/robot/revoked
```

The revocation list is optional; every other workload-TLS value is required
together. The Hub loads its own leaf/key/bundle at process start. Rotate those
files with per-file atomic replacement and perform a graceful process restart.
Startup fails if the resulting set is inconsistent, nonregular, oversized, or
if the Hub service leaf's total validity exceeds the configured maximum.
PostgreSQL sync state survives that restart; the Edge reconnects from its
durable cursor. The Hub service identity in this adapter is its DNS SAN plus
the Edge-pinned CA bundle.

The optional local semantic-backpressure profile is admitted only when this
complete workload-TLS group is present. Set
`ENGRAM_HUB_LOCAL_BACKPRESSURE_MODE` to exactly `reduce-event-count` or
`pause-evidence`, plus `ENGRAM_HUB_LOCAL_BACKPRESSURE_LIFETIME_MILLISECONDS`
and `ENGRAM_HUB_LOCAL_BACKPRESSURE_SAFE_REASON`. Event reduction also requires
`ENGRAM_HUB_LOCAL_BACKPRESSURE_MAXIMUM_EVENTS` from 1 through 63. Evidence pause
forbids that count and requires the complete local Evidence-upload pair. Any
partial or plaintext combination fails startup.

## Rotation and revocation semantics

Use short-lived leaves no longer than the Hub's configured lifetime. The Hub
refuses startup when its own service leaf exceeds that bound and applies the
same bound to every robot leaf before opening the inner sync handler. A normal
rotation keeps the workload SPIFFE ID and Engram Scope binding stable while
changing the key, serial, and leaf fingerprint. The integration test rotates
both Hub and robot leaves, restarts the Hub listener, reconnects through the
public Edge client, and proves one Hub effect plus byte-for-byte unchanged
durable Edge result state.

TLS verifies time and chain validity on each full handshake. The Engram adapter
also checks leaf validity and the maximum lifetime before opening the inner
sync handler. Identity-level and leaf-fingerprint revocation are supported by
the library; the current Hub executable exposes identity-level revocation.

An established HTTP/2 connection is not retroactively reauthenticated when a
certificate expires or a binding changes. This candidate drains one bounded
Event session and disconnects when idle, limiting exposure, but it does not yet
cancel a live stream immediately on policy generation change. CRLs from the
SPIFFE Workload API are also not consumed. Active-stream cancellation,
Workload API source health/deadlines, root-removal tests, and any required leaf
CRL verifier remain explicit hardening work; they must not be inferred from
the new-stream revocation tests.

## SPIRE adapter contract

The repository's
[`deploy/spire/README.md`](https://github.com/generalrobotics/engram/blob/main/deploy/spire/README.md)
defines the file
materialization and registration boundary. Production roots must be pinned to
the intended site trust domain; native/WebPKI roots, insecure bootstrap,
trust-on-first-use, bearer-token fallback, and committed private keys are not
permitted.

Primary references used for this design are the immutable
[SPIFFE ID specification](https://github.com/spiffe/spiffe/blob/dc4e9d9b4eff8aa181a54cd330ff9f877186060e/standards/SPIFFE-ID.md),
[X.509-SVID specification](https://github.com/spiffe/spiffe/blob/dc4e9d9b4eff8aa181a54cd330ff9f877186060e/standards/X509-SVID.md),
[Workload API specification](https://github.com/spiffe/spiffe/blob/dc4e9d9b4eff8aa181a54cd330ff9f877186060e/standards/SPIFFE_Workload_API.md),
[SPIRE 1.15.2 server configuration](https://github.com/spiffe/spire/blob/v1.15.2/doc/spire_server.md),
and [Tonic 0.14.1 transport TLS source](https://github.com/hyperium/tonic/tree/c9cc210cb7c6f3f937786a3134c682761a26c65c/tonic/src/transport).
The Rust `spiffe` library is community maintained rather than an official
SPIFFE SDK; that dependency remains in M0-011's supply-chain review boundary.
