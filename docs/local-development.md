# Local development stack

Engram's M0 local stack runs entirely through Docker Compose on a supported
developer workstation. It does not require a hosted service, cloud account, or
paid model. The stack is development infrastructure: the Engram Hub, model
gateway, inspector, and Temporal worker are explicit `NOT_IMPLEMENTED`
placeholders, not product runtimes.

## Prerequisites

- A normal Git clone or linked worktree with a resolvable `HEAD` and complete
  migration history.
- Docker Engine or Docker Desktop with the Compose plugin.
- A local Unix-socket Docker endpoint. The wrapper rejects TCP, SSH, HTTP, and
  other non-local Docker endpoints before operating on the stack. Windows is not
  a supported development host.
- `just` for the convenience commands. Run `./scripts/bootstrap.sh` first if it
  is not installed.

The first start may pull the digest-locked third-party images and build seven
repository-local images. It therefore needs registry access, Debian/PGDG
package-repository access for a cold database-image build, and GitHub/Go module
and Node/Yarn package-registry access for cold NATS, OpenTelemetry Collector,
Temporal, and Grafana source builds unless all inputs and layers are cached.

## Start and inspect the stack

Run these commands from the repository root:

```bash
just dev
just dev-status
just dev-health
```

`just dev` renders the canonical Compose model, builds local images, starts the
services, waits for their container health checks, and then runs functional
health checks. Those checks include the canonical M0-007 database health
contract: exact migration receipts, PostgreSQL and extension versions, role and
membership safety, immutable migration history, forced RLS, and default-deny
posture. They also exercise NATS JetStream, MinIO, Temporal cluster health, the
OpenTelemetry Collector, and the exact placeholder root, health, and version
receipts.
The collector applies Engram's default redaction/attribute policy before export.
Prometheus scrape/query health and Grafana health plus immutable local
provisioning are checked separately.

Useful lifecycle commands are:

```bash
just dev-down       # remove containers/network; preserve named data
just dev-restart    # recreate the stack; preserve named data
just dev-status     # show long-running and completed one-shot services
./scripts/dev.sh logs
./scripts/dev.sh config
```

The complete acceptance harness is intentionally destructive only to a unique
test project:

```bash
just compose-test
```

It requires the repository-managed toolchain and Docker. The lifecycle test
creates random localhost ports, proves retained-volume restart behavior, and
resets its own project before exiting.

## Services and localhost endpoints

Every configured publication uses a literal `127.0.0.1` host binding. Services
communicate on the internal `engram-local` network. The collector and Grafana
additionally join a dedicated bridge solely so Docker can realize their
loopback host bindings. NATS alone joins a separate dedicated publication
bridge for the same reason; all other services remain internal-only, and no
service is exposed on a LAN-facing host address.

Docker Desktop does not realize host bindings for containers attached only to
an internal network. The collector, Grafana, and NATS endpoints below are
therefore runtime-proven on Docker Desktop; other host endpoints are configured
but may be unavailable there even while container and peer-network health is
green. Use the wrapper's health/log commands or container-network clients for
those services until an owning follow-up explicitly reviews their publication
boundary. Do not make `engram-local` non-internal as a workaround.

| Service | Default host endpoint | Durable state | Purpose |
|---|---|---|---|
| PostgreSQL 18.4 | `127.0.0.1:5432` | `database_data` | Engram schema plus Temporal persistence databases |
| NATS 2.14 with JetStream | `127.0.0.1:4222` | `nats_data` | Local messaging and JetStream state |
| NATS monitor | `http://127.0.0.1:8222` | `nats_data` | Local health/monitor endpoint |
| MinIO | `http://127.0.0.1:9000` | `minio_data` | Local S3-compatible object storage; browser console disabled |
| Temporal | `127.0.0.1:7233` | `database_data` | Local workflow server backed by PostgreSQL |
| OTLP gRPC | `127.0.0.1:4317` | none | OpenTelemetry ingest with local debug export |
| OTLP HTTP | `127.0.0.1:4318` | none | OpenTelemetry ingest with local debug export |
| Collector health | `http://127.0.0.1:13133` | none | OpenTelemetry Collector health |
| Collector Prometheus export | internal port `8889` only | none | Redacted, low-cardinality scrape endpoint |
| Prometheus query API | internal port `9090` only | none | Ephemeral query layer for Grafana |
| Grafana | `http://127.0.0.1:3001` | none | Ephemeral, anonymous Viewer-only local dashboard |
| Engram Hub placeholder | `http://127.0.0.1:8081` | none | `NOT_IMPLEMENTED`; owned by M1-006 |
| Model gateway placeholder | `http://127.0.0.1:8082` | none | `NOT_IMPLEMENTED`; owned by M4-002 |
| Inspector placeholder | `http://127.0.0.1:3000` | none | `NOT_IMPLEMENTED`; owned by M2-009 |
| Temporal worker placeholder | internal port `8080` only | none | `NOT_IMPLEMENTED`; owned by M9-003 |

The placeholder root documents return a machine-readable receipt with
`implemented: false` and `status: NOT_IMPLEMENTED`. `/healthz` repeats that
boundary and includes the exact development release from `VERSION`; `/version`
returns the same release without pretending the static placeholder has its own
compiled build identity. A healthy placeholder proves only that the local
dependency shape and probe are available. Real service implementations must
embed the complete build identity described in the [versioning contract](versioning.md).

## Startup order and state

PostgreSQL must become healthy before the one-shot migration container runs the
canonical `scripts/db.sh up` path. The migration runner verifies that the Git
`HEAD` visible inside the container is the same checkout selected by the host
wrapper. Temporal schema setup starts only after Engram migrations complete;
the Temporal server then starts only after both Temporal PostgreSQL schemas are
current. Dependency edges use health or successful-completion conditions rather
than start order alone.

`just dev-down` and `just dev-restart` preserve all three named volumes.
PostgreSQL rows, Temporal namespaces/workflow history, NATS state, and MinIO
objects therefore survive a normal restart. The collector's debug telemetry,
bounded Prometheus tmpfs TSDB, Grafana database, and all placeholder state are
ephemeral. Prometheus and Grafana are repository-provisioned on every start;
Grafana cannot edit its data source or the foundation dashboard.

Temporal is brought up as infrastructure, but this milestone does not install a
production worker or create an application namespace. Create a development
namespace explicitly before running a future workflow client.

## Configuration

The wrapper reads overrides only from the calling shell, validates and exports
the complete resolved set, and invokes Compose with an explicit empty env file.
It ignores a default `.env` and rejects `COMPOSE_ENV_FILES`, preventing an env
file from changing values after validation. Compose service, credential, port,
and local-image defaults are in `deploy/compose/.env.example`; an intentionally
raw Compose invocation from `deploy/compose/` may copy that file to `.env`.

| Variable | Default |
|---|---:|
| `ENGRAM_POSTGRES_PORT` | `5432` |
| `ENGRAM_NATS_PORT` | `4222` |
| `ENGRAM_NATS_MONITOR_PORT` | `8222` |
| `ENGRAM_MINIO_PORT` | `9000` |
| `ENGRAM_TEMPORAL_PORT` | `7233` |
| `ENGRAM_OTEL_GRPC_PORT` | `4317` |
| `ENGRAM_OTEL_HTTP_PORT` | `4318` |
| `ENGRAM_OTEL_HEALTH_PORT` | `13133` |
| `ENGRAM_GRAFANA_PORT` | `3001` |
| `ENGRAM_HUB_PORT` | `8081` |
| `ENGRAM_MODEL_GATEWAY_PORT` | `8082` |
| `ENGRAM_INSPECTOR_PORT` | `3000` |

Every port must be a unique canonical decimal integer from 1 through 65535;
leading-zero forms such as `05432` are rejected. Local PostgreSQL and MinIO
credentials may also be overridden, but the wrapper restricts their values to
ASCII letters, digits, underscore, and hyphen so they remain safe across shell,
URL, and Temporal tooling boundaries. These credentials are local defaults, not
secrets suitable for a shared or production environment.

`ENGRAM_DEV_WAIT_TIMEOUT` controls the Compose wait in seconds. It defaults to
`300` and must be an integer from 30 through 1800.

For parallel acceptance runs, `ENGRAM_DEV_PROJECT` may be `engram-dev` or an
`engram-dev-<suffix>` namespace. Other project names are rejected. Normal
development should retain the default.

## Direct Compose and linked worktrees

In an ordinary standalone clone, the underlying clean-start surface is:

```bash
cd deploy/compose
docker compose up --build --detach --wait
```

Use `just dev` for normal operation. The wrapper adds local-daemon validation,
input validation, a fixed canonical Compose path, and an exact host/container
Git `HEAD` receipt.

A linked worktree stores its checkout-specific Git directory below the common
repository Git directory. Raw Compose defaults cannot infer that relationship.
The wrapper resolves both physical paths, mounts the common history read-only,
selects the current worktree's Git directory inside the migration container,
and rejects a `HEAD` mismatch. Always use `just dev` or `scripts/dev.sh` from a
linked worktree.

The migration-history check is fail-closed. A feature branch must contain its
resolved immutable `origin/main` base. If startup reports that the base is not
an ancestor of `HEAD`, fetch and integrate the accepted base according to the
repository's branch policy, then rerun the command; do not bypass the check.

## Destructive reset

!!! warning
    `just reset-dev` permanently deletes the selected Engram Compose project's
    PostgreSQL/Temporal, NATS, and MinIO development data. There is no automatic
    backup or undo.

The reset wrapper validates the local Docker endpoint and restricted project
name, requires the exact three configured volume keys, and inventories existing
same-project volumes, network, and containers before deletion. Existing named
volumes and the network must carry the expected Compose ownership and
`local-development-only` labels; containers must belong to a known service and
the canonical Compose file. Any mismatch fails closed.

After validation, Compose removes only that project, its network, and these
three named volumes:

- `<project>_database_data`
- `<project>_nats_data`
- `<project>_minio_data`

Reset does not prune unrelated volumes, images, build cache, or another Compose
project. Do not replace it with `docker volume prune` or broad Docker cleanup.

## Troubleshooting

**A port is already allocated.** Export a complete set of unique replacement
ports as needed, then rerun `just dev`. `scripts/dev.sh config` shows the
resolved bindings.

**The wrapper refuses the Docker endpoint.** Run `docker context show` and
`docker context inspect <context>`. Select a local Unix-socket context and unset
a remote `DOCKER_HOST`/`DOCKER_CONTEXT`. Do not run reset against a remote
daemon.

**Migration history or Git `HEAD` parity fails.** Confirm the command is running
from the intended checkout, fetch the full repository history, and integrate
the current accepted base. In a linked worktree, do not invoke raw Compose.

**A service is unhealthy.** Run `just dev-status` and `./scripts/dev.sh logs`.
The first failing one-shot service usually identifies whether the problem is
database migration, Temporal schema setup, or MinIO volume initialization.
`just dev-health` reruns functional checks without discarding data.

**Reset refuses an ownership mismatch.** Stop and inspect the named resource;
do not relabel or delete it blindly. A collision can indicate that another
project or manual Docker command owns that name. Preserve any needed data, then
resolve the collision explicitly.

## Security and release boundary

This topology is localhost-only, uses development credentials, and has no TLS,
NATS authentication, production MinIO policy, backup, high availability, or
resource sizing. The OpenTelemetry Collector writes traces/logs to its debug
exporter and exposes a scrape endpoint only on the internal service network.
Prometheus provides the internal query layer from an ephemeral tmpfs TSDB;
neither is a durable telemetry backend. Grafana has anonymous Viewer access
because its host binding is trusted localhost development only. The collector
and Grafana also join the repository-owned observability loopback bridge so
Docker Desktop realizes those two host publications; their reviewed config has
no external exporter or data source. NATS alone joins a separate
repository-owned loopback-publication bridge so its real broker socket can be
tested from the host without joining their publication bridge. All three still
share `engram-local`, so this topology does not claim east-west isolation among
services. The non-internal NATS bridge also provides an outbound route, making
the unauthenticated broker a local-development-only tradeoff. The stack must
not be exposed to an untrusted network or used for production data.

Third-party service images and every Dockerfile base are immutable digest pins
recorded in `versions.lock`, including amd64 and arm64 child manifests. The
current candidate keeps BusyBox, MinIO, and Prometheus as external references;
database, migrator, NATS, OpenTelemetry, Temporal, and Grafana are seven
repository-built local images with mutable `engram-*:*-local` names for native
build outputs. Grafana is rebuilt from the exact official v13.1.4 source archive
with a bundled-plugin-free final layout and fixed UID 472. Its targeted arm64 build and
runtime proof pass; a Grafana-only Trivy run records two actionable Tempo-module
findings across two IDs, zero secrets, zero high/critical misconfigurations, and
a 600-component/601-dependency SBOM. Both raw findings are retained and have
exact-source OpenVEX `fixed` decisions with two matching Trivy modified findings
and zero residuals. The source-bound ten-image receipt records MinIO as the sole
failed image. NATS now has a checksum-bound, source-replayed 12-module Go
provenance/license manifest; OTel, Temporal, Grafana Go, Grafana Yarn, the final
zero-actionable receipt, hosted evidence, and aggregate legal/publication
review remain pending.
The source-only webpack change serializes CSS minimization because the local
Docker Desktop builder is memory-constrained; the original and patched hashes
are locked, and the workaround is not a release reproducibility claim.
The NATS image is rebuilt from an immutable 2.14.5 source archive with Go
1.26.7, bakes the repository's credential-free config instead of the
publisher's sample-password config, and then runs as fixed UID/GID 1000 with a
read-only root filesystem, all Linux capabilities dropped, and privilege
escalation disabled. An isolated one-shot migrates local
`nats_data` ownership before startup so pre-change root-owned JetStream data
remains writable. The OpenTelemetry image is a repository-owned minimal OCB
0.159.0 source build containing only the health-check extension, OTLP receiver,
batch/memory-limiter/filter/transform processors, debug/Prometheus exporters,
and the environment/file configuration providers used by the tracked runtime
configuration. OBI and eBPF modules are neither configured nor built. The
builder uses Go 1.26.7 and pins `golang.org/x/mod` 0.40.0 in the generated source
graph; that module is build-only and absent from the final binary metadata. Its
scratch final stage retains only the source-built collector, tracked config,
checksum-bound collector/contrib license and notice files, CA bundle, and
BusyBox health probe. It runs as fixed UID/GID 10001 under the same read-only,
capability-free, no-new-privileges boundary. M0 does not publish these images,
assign release digests, or claim a multiarchitecture Engram release image.

The derived images carry aggregate OCI license metadata of `NOASSERTION`. The
database and migrator combine PostgreSQL and operating-system components; the
collector combines the Apache-licensed collector with BusyBox; NATS, Temporal,
and Grafana embed Go module graphs, while Grafana also embeds a Node/Yarn
package graph. Component license files remain authoritative. The current
repository license gate now maps and replays the exact NATS Dockerfile-downloaded
Go closure, but it does not yet map the OTel, Temporal, or Grafana Go closures
or Grafana's Node/Yarn graph, package notice bundle, and aggregate
redistribution terms. These local remediations are not publication license
conclusions. Hosted GitHub Actions remain intentionally disabled through
2026-08-31; local Compose checks do not substitute for hosted receipts.
