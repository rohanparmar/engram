# SPIRE certificate-adapter deployment

This directory owns the M3-006A deployment contract between SPIRE and Engram.
The current code consumes atomically materialized PEM files; it does not yet
connect directly to the SPIFFE Workload API.

## Baseline and trust boundary

- Use SPIRE `1.15.2` or a separately reviewed successor. Pin every deployed
  image or binary by immutable digest; a mutable tag is not an accepted
  production identity.
- Configure one intended site trust domain and bootstrap each agent with a
  protected `trust_bundle_path`. Do not use `insecure_bootstrap`, native browser
  roots, trust-on-first-use, or a shared public CA pool for robot/service mTLS.
- Register Hub and robot workloads under an attested agent with strong
  selectors such as a dedicated systemd unit or Kubernetes service account.
  A Unix UID shared by unrelated workloads is not a sufficient selector.
- Registration removes issuance authority but does not terminate an existing
  TLS connection. The current bounded sync sessions reconnect frequently;
  immediate active-stream cancellation remains follow-up work.

SPIRE registration and selector semantics are documented in the primary
[SPIRE server registration guide](https://github.com/spiffe/spire/blob/v1.15.2/doc/spire_server.md#registration),
[systemd workload attestor](https://github.com/spiffe/spire/blob/v1.15.2/doc/plugin_agent_workloadattestor_systemd.md),
and [Kubernetes workload attestor](https://github.com/spiffe/spire/blob/v1.15.2/doc/plugin_agent_workloadattestor_k8s.md).

## Materializer contract

Run a least-privileged local sidecar that obtains an X.509-SVID and bundle from
the SPIFFE Workload API Unix socket and publishes this generation:

```text
/run/engram/workload/svid.pem
/run/engram/workload/svid-key.pem
/run/engram/workload/bundle.pem
```

For the Hub, use distinct `hub.pem` and `hub-key.pem` files. Files must be
regular, absolute-path PEM files. The directory is readable only by the Engram
service account; the private key is mode `0400` or stricter. Each published
file must be nonempty and no larger than one MiB. The supported Unix adapter
opens the published name atomically without following symlinks and with
nonblocking semantics, then validates the opened descriptor; symlinks,
directories, sockets, devices, and other nonregular paths are rejected. It
retains no more than three outstanding read workers after caller deadlines.
Write each new generation to
same-filesystem temporary names, fsync as appropriate, then rename each
published name atomically. Because the current adapter accepts three
independent paths, a reconnect can observe a mixed generation while the names
are being advanced; rustls then fails the handshake and the bounded reconnect
loop retries without changing durable sync state. Never truncate an in-use
file or reuse one private key across Hub and robots. A future generation-
directory adapter should provide atomic set publication without weakening the
direct-regular-file check.

The materializer must stop publishing after its source-health deadline and
must never fall back to old expired material, plaintext, or tokens. The Edge
re-reads the complete file set on every reconnect. The Hub reads at startup and
must be gracefully restarted after a generation is published.

## Identity bindings

Use one stable SPIFFE ID per workload. Engram treats it as an opaque exact key;
the local Hub configuration separately binds it to the accepted UUIDv7
tenant/site/robot Scope. Do not assume that an ID's path text grants authority.
The robot boot ID remains a per-boot sync assertion rather than a stable SVID
identity component.

SPIRE's default one-hour X.509-SVID TTL is the initial deployment target. Set
`ENGRAM_HUB_LOCAL_MAX_CERTIFICATE_LIFETIME_SECONDS=3600` so an accidentally
long-lived robot leaf is rejected even if its chain is otherwise trusted and
the Hub refuses to start with an overlong service leaf.

## Rotation procedure

1. Materialize a new robot leaf/key with the same registered SPIFFE ID and an
   unchanged active Engram binding.
2. Atomically replace each robot file. A reconnect that sees a mixed set fails
   closed and retries; the next successful reconnect uses the new generation
   while retaining the SQLite pending operation and cursor.
3. Materialize and publish the new Hub leaf/key, then gracefully restart the
   Hub listener. PostgreSQL session, operation, result, and cursor history is
   preserved.
4. For root rotation, distribute an overlapping old+new bundle first, activate
   the new signer, allow leaves to roll, then remove the old root and force a
   reconnect. Do not remove the old root before every required consumer has the
   overlap bundle.

No production key, join token, node attestation secret, or real identity value
belongs in this repository.
