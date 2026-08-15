# engramd deployment

The systemd unit and OCI build are deployment candidates for running `engramd`
without a Hub. Both provide an absolute SQLite ledger path, bind health only to
loopback, and deliver `SIGTERM` for the daemon's durable shutdown path.

## systemd

Install `engramd.service` at `/etc/systemd/system/engramd.service` and a static
Linux `engramd` binary at `/usr/local/bin/engramd`. `DynamicUser` keeps the
process non-root; `StateDirectory=engram` creates the only writable persistent
directory under the otherwise read-only host filesystem view.

The unit denies non-loopback IP traffic. A future remote sync deployment must
replace that deny rule with the narrow approved Hub destination before it can
leave the local-only candidate boundary.

## Local-only Event and Evidence sync candidate

M3-005A adds an opt-in local-development client for a Hub in the same network
namespace, including another process on the host. It accepts only numeric
loopback HTTP and all six flags are required together:

```sh
/usr/local/bin/engramd \
  --ledger-path /var/lib/engram/edge-ledger.sqlite3 \
  --health-bind 127.0.0.1:8088 \
  --hub-endpoint http://127.0.0.1:50051 \
  --sync-peer-id 01989abc-0000-7000-8000-000000000001 \
  --sync-tenant-id 01989abc-0000-7000-8000-000000000002 \
  --sync-site-id 01989abc-0000-7000-8000-000000000003 \
  --sync-robot-id 01989abc-0000-7000-8000-000000000004 \
  --sync-robot-boot-id 01989abc-0000-7000-8000-000000000005 \
  --sync-evidence-root /var/lib/engram/evidence \
  --sync-evidence-upload-capability replace-with-32-visible-ascii-bytes \
  --sync-evidence-upload-origin http://127.0.0.1:50052 \
  --json
```

Every example identity is an RFC 4122 UUIDv7 placeholder and must be replaced
with one internally consistent local fixture Scope. These values are configured
assertions, not authenticated identities. The HTTP endpoint has no TLS or
server authentication, so this mode must not be exposed beyond loopback or
used for production. M3-006 owns mTLS and workload/server identity.

The Evidence root/capability/upload-origin triplet is optional, but all three
values are required to enable the M3-005B lane. The root must be absolute. The
numeric-loopback HTTP origin must be the exact Hub upload listener, without a
path. The capability is a local bearer secret supplied out of band to the Hub
and must not be logged or checked into configuration. Events are always staged
first; the client then transfers one exact unacknowledged, unencrypted
`application/mcap` object at a time. Edge v5 durably records the peer, Scope,
capability digest, expected upload origin, canonical ticket URI, expiry, and
completion IDs before PUT. Peer, credential, origin, or ticket-path drift fails
closed before replay. A reconnect may repeat the same-ticket HTTP request,
but does not request another ticket while that attempt remains unexpired; the
Hub observation is idempotent for that ticket.

Omitting every sync flag preserves the existing Hub-disconnected daemon. A
partial group, DNS name such as `localhost`, non-loopback address, `https`
endpoint, path/query, missing port, malformed UUID, or non-v7 UUID fails config
validation. The candidate synchronizes exact Event wires and MCAP Evidence
admitted through the local-development adapter. For the registered Evidence
Event triple, the daemon derives only
`objects/<canonical-lowercase-evidence-uuid>.mcap` beneath the configured
Evidence root; `EvidenceObject.uri` remains logical identity and is never
interpreted as a private filesystem path. Before one transaction creates the
Event, outbox row, and complete Evidence descriptor, the daemon requires exact
sync tenant/site/robot/boot Scope and verifies the bounded file, declared byte
size, SHA-256, and MCAP structure. A missing or temporarily unreadable file is
retryable; malformed, oversized, size-mismatched, or digest-mismatched input is
rejected. It also does not enable package download/activation, remote
backpressure, bandwidth policy, pause, production receipts, or Event/Evidence
reclaim. The checked-in YAML is documentation only and does not enable these
CLI flags.

The command above is a deliberate host/local-fixture invocation; the checked-in
systemd unit still omits every sync flag. Override its `ExecStart` only for an
explicit local fixture. The OCI example below uses `--network none` and remains
Hub-disconnected; it cannot run this local sync mode without a separately
reviewed network and process composition.

## Workload-mTLS Event sync candidate

M3-006A adds an HTTPS alternative using a client certificate, private key, and
site CA bundle materialized as absolute PEM files. Add
`--sync-certificate`, `--sync-private-key`, `--sync-ca-certificate`, and
`--sync-server-name` to the six Scope/peer flags, and change the Hub endpoint
to `https://`. See [workload identity and mTLS](../../docs/security/workload-identity.md)
and the [SPIRE adapter contract](../spire/README.md) for the exact invocation,
rotation behavior, identity mapping, and current limitations.

The checked-in systemd unit still denies non-loopback network traffic. A remote
Hub deployment must replace that rule with the narrow approved destination and
mount the credential directory read-only. Do not weaken the remaining service
hardening or put PEM contents on the command line.

## OCI

The final scratch image deliberately accepts only a prebuilt static Linux
binary:

```sh
cargo build --locked --release --target x86_64-unknown-linux-musl \
  --package engram-edge --bin engramd
docker build --file deploy/edge/Dockerfile \
  --platform linux/amd64 \
  --tag engramd:m3-002-candidate .
```

For another static target, pass its repository-relative binary path as
`--build-arg ENGRAMD_BINARY=...` and select its matching `--platform`. Before
the scratch copy, the build executes the supplied binary on that target
platform in a repository-pinned multi-arch BusyBox stage. It requires exit
code `1` and the exact redacted
`INVALID_CONFIG` JSON receipt for a deliberately invalid invocation. A wrong
architecture, missing dynamic loader, or incompatible command contract fails
the image build.

The final `scratch` stage is Docker's empty sentinel rather than a mutable
registry image. Publish the resulting image and deploy its immutable digest,
never the candidate tag:

```sh
docker tag engramd:m3-002-candidate registry.example/engramd:m3-002-candidate
docker push registry.example/engramd:m3-002-candidate
docker buildx imagetools inspect registry.example/engramd:m3-002-candidate
sudo install -d -o 65532 -g 65532 -m 0750 /var/lib/engram
docker run --detach --name engramd --network none --read-only \
  --user 65532:65532 --cap-drop ALL \
  --security-opt no-new-privileges=true \
  --mount type=bind,src=/var/lib/engram,dst=/var/lib/engram \
  registry.example/engramd@sha256:<published-digest>
docker exec engramd /usr/local/bin/engramd \
  --check-ready 127.0.0.1:8088 --json
```

The explicit state mount is required; Docker does not correct its host
ownership. Health remains container-local on `127.0.0.1:8088`; it is not a
remotely exposed admin interface. The image `HEALTHCHECK` uses the same bounded
readiness command. It accepts a coherent ready receipt in `NORMAL`,
`OFFLINE_READY`, `VERIFY_ONLY`, or `ABSTAIN_PROTECTED` and rejects
`SAFE_STOP_MEMORY` or inconsistent ledger/Hub fields. Capture-only startup is
expected to report `OFFLINE_READY`, a ready ledger, and a disconnected Hub.
