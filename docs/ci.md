# CI quality gates

Engram's repository-owned CI contract runs on every pull request and on pushes
to `main`. Required workflows have no path filters, pull-request type filters,
scheduled/dispatch triggers, or `pull_request_target` boundary. Each workflow
has read-only repository permissions, cancels an obsolete run for the same
branch or pull request, checks out full history without persisting credentials,
and resolves an immutable ancestor before a history-sensitive check.

`config/required-checks.json` is the checked-in desired contract. It does not
change or prove GitHub branch-protection settings. A maintainer must configure
and verify those settings separately after the named checks have run on a
committed branch.

## Stable required contexts

| Context | Workflow | Purpose |
|---|---|---|
| `ci-quality-gate` | `ci.yml` | Formatting, lint, contracts, docs, all native unit-matrix jobs, and the deterministic claims/beliefs property smoke |
| `security-supply-chain` | `security.yml` | Secret/license policy, checksum-bound source contracts, networked OSV query, and complete unique-Compose-image scan/SBOM gate |
| `locked-toolchain` | `toolchain-locks.yml` | Existing exact toolchain, root lint/test, and lock gate |
| `protobuf-contracts` | `proto.yml` | Existing EMP schema, compatibility, and generated-output gate |
| `database-migrations` | `database.yml` | Existing migration history and database acceptance gate |
| `four-language-golden-event` | `conformance.yml` | Existing four-runtime signed-event interoperability gate |

The exact set, count, workflow path, job ID, owner, and exposed job name are
validated independently of the mutable JSON manifest. Matrix job names are
diagnostic contexts, not substitutes for the two M0-006 sentinels.

The `claims-beliefs-property-smoke` diagnostic job is also a mandatory input to
`ci-quality-gate`. It replays every tracked semantic regression fixture, then
checks exactly 256 newly generated acyclic histories from the reviewed fixed
seed. Each generated history exercises immutable correction, canonical replay
under multiple arrival orders, temporal segmentation, and exact lineage; the
four assertions do not count as four histories.

The separate non-required `claims-beliefs-property-nightly` workflow runs only
on the exact daily schedule `17 2 * * *`. It derives a reproducible 256-bit seed
from a versioned domain, the checked-out commit, and stable workflow run ID,
then checks exactly 10,000 newly generated histories. The run attempt is
deliberately excluded so a GitHub rerun reproduces the same cases. This narrow
scheduled-workflow exception is contract-tested; every required workflow still
uses unrestricted pull requests and main-only pushes.

Both property jobs stage only `result.json`, `test.log`, `manifest.json`, and a
conditional minimized `counterexample.json` below their bounded
`.cache/ci/property/` directory. A separate always-run verifier authenticates
the exact file set, sizes, digests, profile, quota, replay counts, invariant
counts, and fixture contract before upload. A well-formed semantic failure can
therefore preserve its minimized fixture as a seven-day artifact; the final
`require-pass` step then fails the job. Tracked regression fixtures run before
random generation and never inflate the 256 or 10,000 generated-history quota.

## Fast quality matrix

The language matrix contains Rust, Python, TypeScript, and C++ on both
`ubuntu-24.04` (`x86_64`) and GitHub's native `ubuntu-24.04-arm` runner. The
language entrypoint checks `uname` before testing, so an emulated or mislabeled
runner cannot satisfy the architecture assertion.

Each language runs a real generated-binding unit boundary:

- Rust uses `rustc` instrumentation plus the exact toolchain's locked
  `llvm-tools-preview` component and exports text and LCOV evidence.
- Python runs `unittest` through `coverage.py` and exports text and XML.
- TypeScript runs Node's native test runner and experimental coverage report.
- C++ builds the generated binding with CMake, runs CTest, and exports LLVM or
  gcov instrumentation evidence for the unit source.

Every successful matrix entry writes only a bounded report directory below
`.cache/ci/reports/`. `ci_report_manifest.py` recursively rejects every
unexpected file, directory, or symlink, requires the exact nonempty top-level
file set, checks language-specific coverage markers, records sizes and SHA-256
digests, and verifies the manifest again in a separate always-run workflow step
before upload. Missing, stale, nested, extra, symlinked, oversized, or modified
evidence fails the job.

The contracts job formats every Git-visible Python, TypeScript/JavaScript, C,
C++, and workspace Rust source. Generated bindings remain generator-owned.
Changed JSON/YAML configuration is also formatted. The job installs the frozen
pnpm graph without lifecycle scripts before Prettier, then runs repository
lint, DCO, schema/migration source checks, strict docs/link checks, Protobuf
build checks, workflow contracts, and hostile selftests.

Three exact-path generated or canonical data files are excluded from Prettier:
`pnpm-lock.yaml`, `tests/conformance/cpp/dependencies.lock.json`, and
`Engram_Agent_Task_Graph_v1.0.yaml`. The task graph is a hand-maintained legacy
artifact that predates the repository's Prettier policy; formatting a one-line
status transition would otherwise rewrite the full graph and erase review
locality. The exclusion set is contract-tested. CI validates the immutable,
full-SHA comparison base as an ancestor, then runs `git diff --check` across
that base-to-`HEAD` range; local worktree and index checks remain in place.
Thus, whitespace errors in an excluded file still fail on both clean hosted
checkouts and uncommitted local changes.

## Security policy

The policy job scans the current Git-visible tree, commit message, and added
text of every commit after the immutable event base. This catches a secret in a
commit message or one introduced and later deleted within a pull request while
allowing a deletion-only remediation of a secret that existed at the base. The
high-confidence rules cover private keys and prefixed GitHub, npm, GitLab, AWS,
Google, Slack, Stripe, and OpenAI credentials plus assigned entropy. The scanner
reports only rule, commit or path, and line; matched values are never emitted.

This is not a universal secret detector. Binary/non-UTF-8 files, encoded or
obfuscated material, and future token formats outside the explicit rules remain
a recorded known limitation in `config/ci-source-gaps.json`; artifact-specific
scanners or review must cover those inputs.

Resolved Cargo, Python, pnpm, locked C++ source, Buf-generator, and locked
security-tool metadata is checked against `config/license-policy.json`. SPDX
expressions are parsed with a strict full-string grammar; missing, malformed,
custom, unknown, or denied licenses fail closed. Checksum-pinned cargo-deny
independently enforces Cargo license, source-registry, Git-source, duplicate,
and wildcard rules. This is an executable intake policy, not legal advice.
The same fast gate validates the committed NATS and OTel Go-provenance
contracts: their closed schemas, canonical repository inputs, well-formed Go
and SHA-256 assertions, declared legal-file sets, and SPDX decisions. It does
not independently recompute module archives or graph identity. The
authoritative NATS source replay checks the exact 12-module closure fetched by
the NATS Dockerfile (root plus 11 downloads), every declared checksum and
discovered license file, and the
24-module/49-edge resolved graph. That networked replay also checks the exact upstream
archive, extracts only bounded regular members beneath its revision root, and
checks immutable `go.mod`/`go.sum` through the pinned Go 1.26.7 builder. It
replays the Dockerfile's exact CGO-disabled build and verifies both the NATS
version output and embedded Go toolchain.

The authoritative OTel replay regenerates the minimal collector from the
digest-pinned OCB builder, applies the reviewed `x/mod` security floor, and
authenticates a 485-module/5,067-edge graph. For 399 source modules it binds the
checksum-database `Sum`/`GoModSum`, raw `.mod`/`.zip` receipts, complete
canonical-semantic `.info` revision identity, and discovered legal files. The
85 graph-only nodes are explicitly downloaded through the pinned Go tool,
module proxy, and checksum database so their returned `Sum` and `GoModSum`
are authenticated; the graph contract retains their `GoModSum`, raw `.mod`
receipt, and the same complete semantic `.info` identity. Their uncompiled
source and legal files remain outside the runtime source/legal closure. JSON object member
order is deliberately excluded from the `.info` identity because the official
proxy and Go's module cache can serialize the same revision object in different
orders; changed, duplicate, missing, or unsupported semantic members still fail
closed. Graph resolution and explicit graph-only authentication remain
checksum-database enabled, and the verifier recomputes Go's exact single-file
`dirhash.Hash1` over every graph-only `.mod`; this covers modules whose
authenticated sums may not remain in the tidied generated root `go.sum`. Any
retained `go.sum` entry must match that recomputed value. The replay also binds Linux `grpcnotrace` production closures of 1,256
packages from 240 dependency modules on amd64 and 1,252 packages from 239
dependency modules on arm64. With networking removed and the source and module
cache mounted read-only, it cross-builds and inspects both architecture
closures, verifies the generated files, graph, 483-file runtime legal bundle,
compiled closures, binary metadata, and Go toolchain, and executes `--version`
only for the native builder architecture. Five exact
documentation, testdata, or non-Linux legal files are hash-bound as excluded
non-runtime evidence, and 25 legal-name source collisions are separately
hash-bound as excluded source evidence. The Dockerfile independently requires
the same source, package, compiled-module, and collision-set hashes before
building its native target.

The verifier authenticates repository input bytes before decoding them and
copies the builder configuration and executable license collector into private
replay files, checking their pinned hashes again at use. Source archives are
hashed into a private snapshot and extracted from those same bytes; compressed
snapshots and extracted regular content each have a 512 MiB ceiling. Go and
generated-replay tool execution has a 30-minute deadline and a combined 256 MiB
stdout/stderr ceiling; binary version probes use 60 seconds and 4 MiB. Existing
acquisition and metadata commands retain their separate deadlines. Failure of
a bounded execution terminates the local
process group and, for Docker runs, attempts removal of only the uniquely named
owned container within ten seconds. Cleanup failure is an error, not a success
receipt. These bounds are operational ceilings, not performance qualification.

The `policy` job requires both authoritative Docker replays when Actions are
enabled; NATS's hidden local runner exists only for hostile fixtures and labels
its result non-authoritative. SPDX classifications remain hash-bound review
assertions rather than automated legal conclusions. Neither replay claims
human legal approval or publication clearance, and Temporal, Grafana Go, and
Grafana Yarn transitive graphs remain outside this completed OTel boundary.

The dependency job downloads the OSV-Scanner asset named in `versions.lock`,
verifies its exact byte size and SHA-256 on every invocation, and recursively
scans repository lockfiles. It is intentionally networked and required by
`security-supply-chain`. The same job scans a disposable known-vulnerable lock
and requires both a nonzero scanner result and a real advisory-bearing JSON
report, preventing a broken invocation from masquerading as negative-fixture
proof. Every source scan is forced through the comments-only
`config/osv-scanner.toml`; caller and per-directory configs cannot add ignored
vulnerabilities or package overrides.

The lock-drift gate does not re-resolve the `core:python` artifact. Mise maps an
exact Python semantic version to the newest dated Astral standalone build, so a
fresh metadata refresh can otherwise replace reviewed URLs and checksums without
a Python version change. `versions.lock` instead names the reviewed Astral
release and `tests/toolchain_conformance.py` binds every platform URL, checksum,
flavor, and provenance entry in `mise.lock` to that authority. Updating the
Python runtime therefore requires an explicit reviewed change to both pins.

The independent container job covers every unique canonical Compose image. The
current M0-011 Grafana candidate builds seven repository-owned images—database,
migration runner, local OpenTelemetry collector, NATS broker, Temporal
admin-tools, Temporal server, and Grafana—from current Dockerfiles, and freshly
pulls only the three exact digest-pinned external references—BusyBox, MinIO, and
Prometheus. The canonical inventory remains ten unique images:
`database`, `migrator`, `otel`, `nats`, `temporal-admin-tools`,
`temporal-server`, and `grafana` are repository builds, while `busybox`,
`minio`, and `prometheus` remain external. Repeated Compose use of one
reference is scanned once. It retains a high/critical inventory complete within
the explicit policy scope per image, independently fails on fix-available
high/critical vulnerabilities, fails on secret findings at every Trivy
severity, and emits one CycloneDX SBOM per image. Repository-built images
additionally receive exact runtime-identity and high/critical
Dockerfile-misconfiguration proof.
The collector build consumes the digest-pinned OCB builder, a repository-owned
builder manifest, exact core/contrib release revisions and direct license/notice
hashes, Go 1.26.7, the exact generated `go.mod`/`go.sum`, the reviewed
`golang.org/x/mod` remediation, and the active runtime config. The builder
manifest admits only the eight configured collector modules plus the required
environment and file providers; OBI and eBPF modules are absent. Recorded trees
and annotated tag-object IDs remain review metadata rather than independent
build attestations. The scratch final stage cannot inherit the publisher's
collector binary; that image supplies only the reviewed CA bundle. Runtime
proof verifies the three direct attribution assets, exact config and version,
config acceptance, command, and fixed non-root identity. M0 does not authorize
publication: the transitive runtime source/legal contract is now executable,
but its automated classifications explicitly do not supply human legal or
publication clearance.

Temporal admin-tools and server are repository builds, not fresh-pulled external
images. Their Dockerfiles fetch the official Temporal v1.31.2 and CLI v1.7.3
commit archives, verify exact archive/license/source-manifest/entrypoint hashes,
run `go mod tidy`, `go mod download`, and `go mod verify`, verify the patched
`go.mod`/`go.sum` hashes, build the server/tools/CLI from source, and check
binary versions plus embedded Go 1.26.7 and the reviewed `x/net` 0.56.0,
`x/text` 0.39.0, and `grpc` 1.82.1 module metadata. Runtime proof checks the
source licenses and server entrypoint, exact Alpine runtime packages, server,
CLI, and tool versions, PostgreSQL schema assets, command identity, and fixed
UID 1000 non-root execution. The Temporal source archive is admitted only with
4,040 rooted members, 32,737,304 regular-file bytes, and its two exact symlinks;
the CLI archive has 144 rooted members, 1,619,468 regular-file bytes, and no
symlinks.
The CLI source suite passes; the selected server source suite excludes the
upstream `tools/tests` lane because it requires a live MySQL service, so that
lane is not claimed as green.

The Grafana source build fetches the official v13.1.4 source commit archive,
verifies its exact archive, source-manifest, license, notice, sample-config,
Go, package, and Yarn-release hashes, runs `go mod download`/`go mod verify`,
builds the Go binary with Go 1.26.7, and builds the React 18/19 frontends with
Node 24.19.0 and Yarn 4.15.0. Its final image contains no bundled Grafana
plugins and runs as UID 472 with a direct Grafana entrypoint. The final image
label is `NOASSERTION`; this is not license clearance. The Go module graph and
Node/Yarn package graph still lack a complete transitive license, provenance,
and redistribution receipt. A source-only webpack edit sets
`CssMinimizerPlugin({ parallel: false })` because the local Docker Desktop
builder was memory-constrained; the original and patched config hashes are
locked, and this workaround is neither a product behavior change nor a
reproducibility claim. The arm64 build and runtime proof now pass, and a
Grafana-only Trivy run observes two raw inventory/actionable findings across two
Tempo-module IDs (`CVE-2026-21728` and `CVE-2026-28377`), zero secrets, zero
high/critical misconfigurations, and a 600-component/601-dependency SBOM.
`config/grafana-tempo.openvex.json` records two exact-PURL `fixed` decisions:
the resolved Tempo commit is after and contains both named upstream fixes.
Trivy's VEX-applied report is an additional receipt, never a replacement for
the raw actionable report. The verifier requires the raw report to contain
exactly those two CVEs on the locked Tempo PURL, requires Trivy to retain the
same complete findings under `ExperimentalModifiedFindings`, and requires zero
ordinary residual findings. Changed/extra/missing findings, document hash,
status, PURL, source, image, SBOM component, or report metadata fail closed.
This closes Grafana's scanner disposition only for that repository build. The
checked-in source-bound receipt records MinIO as the sole failed image; the
MinIO decision and final zero-actionable receipt remain pending.

The distinct `python3 scripts/verify_grafana_provenance.py` gate validates the
committed Grafana manifest. With the official codeload archive and
`--verify-computations`, it recomputes the archive, source-file, discovered
license/notice, Go workspace graph under exact Go 1.26.7, and Yarn
descriptor/checksum evidence. The security workflow performs this authenticated
replay through the digest-pinned Go builder and never trusts a host Go binary;
it rejects `DOCKER_HOST` or active contexts that are not local Unix sockets.
Network access primes the disposable Go module cache, then the graph and
module inventory are repeated without a container network. The networked and
offline outputs must be byte-identical, and only the offline result becomes
authoritative evidence. Each invocation owns and removes a unique cache, so
consecutive replays do not share state. Unavailable Docker or builder identity
fails closed without a traceback, including process disappearance after
preflight and malformed/truncated Go module inventory output. The
`scripts/security.sh grafana-provenance` command adds the publication admission check; it intentionally
fails closed while Grafana's AGPL decision, transitive Go/Node/Yarn license and
notice receipts, final-image notice bundle, and MinIO decision are pending.
This gate does not select a license exception, service replacement, or risk
acceptance, and it does not convert `NOASSERTION` into license clearance.

Before inventory traversal, the container runner executes
`tests/temporal_archive_guard.py`. This hostile test runs the same executable
`tar -tzf`/`tar -tvzf` path/type guard in a network-disabled pinned Alpine
fixture: listings must succeed before extraction; paths must be rooted,
non-duplicate, and free of absolute, dot, dot-dot, and whitespace members; and
only regular files/directories plus the two reviewed Temporal symlinks are
allowed. A safe archive is accepted; absolute, traversal, wrong-root,
duplicate, unexpected/escaping/missing-link, symlink-parent, hardlink, FIFO,
device, empty, truncated, and trailing-garbage fixtures are rejected. This is
local source/build admission evidence, not a signed release or final receipt.
Unfixed distribution findings remain recorded rather than silently suppressed.
Before any build, pull, or scan, Docker Compose renders the one canonical file
with an explicit empty env file, fixed project directory/name, and a sanitized
environment; the fixed wildcard profile selection includes every declared
profile rather than accepting an ambient subset. The policy must equal that
rendered model's image references, repository/external classification, complete
per-image service sets, and each repository build's normalized context and
Dockerfile. Raw plain-scalar image
pins remain a second source check. Ambient `COMPOSE_*`, the complete
`ENGRAM_*IMAGE*` namespace, and every image variable derived from those raw
declarations are rejected rather than allowed to select another source or
model. Each repository build-context, Dockerfile, and service identity is
independently bound to its one exact runtime profile before the inventory
reaches the runner. The exact deduplicated
inventory, local runtime profiles, and single
shadowed-base-layer exclusion are bound by
`config/container-vulnerability-policy.json`; `.trivyignore` has no active
entries and inline `trivy:ignore` comments are forbidden. Every invocation
neutralizes cwd Trivy config, the secret scan binds the reviewed built-in-rule
config, and acceptance rejects Trivy/Buildx/BuildKit environment overrides.
Acceptance always rebuilds fixed local image tags from the current Dockerfiles
through the validated active local context and requires `--load`. The build's
`--iidfile` is the authoritative immutable ID, and the one Docker inspect is
performed by that ID. External references are freshly pulled and inspected once
by the original exact tag-and-digest reference. The runner retains that original
reference separately, then performs runtime proof and every Trivy image command
against only the extracted immutable ID. The final receipt verifier independently
reapplies the canonical external-reference check to the original reference and
the inspect `RepoDigests`. Prebuilt, stale-tag, tag-retargeting, and remote-builder
overrides cannot satisfy source-, registry-, runtime-, or scan-level evidence.

Trivy JSON receipts require canonical lowercase UUIDv7 report IDs and RFC3339
creation times, with distinct report identities for the inventory, actionable,
secret, and optional VEX-applied scans. Every report, including one with
nonempty or VEX-modified results, must carry
the same complete reference, positive image size, immutable image ID, runtime
image config, and consistent ordered layer diff-ID inventory. One minimized
Docker-inspect receipt per image independently supplies the image ID, repository
digests, and ordered root-filesystem diff IDs; the reports, image config, and
layer entries must match that order exactly, while Trivy's canonically sorted
SBOM properties must contain the same complete diff-ID inventory. Trivy may
omit a compressed layer `Digest` when the local daemon exports an uncompressed
archive, but any digest it does emit must be a complete lowercase SHA-256
value. A nonempty result must contain substantive package, finding, license,
custom-resource, or
misconfiguration evidence; target/class/type strings alone are rejected. The
CycloneDX output must carry Trivy 0.70's complete 1.6 document, tool, timestamp,
root-property, component, dependency, and vulnerability envelope. Its image ID
property binds the inspected config digest. When inspect supplies repository
digests, the OCI purl separately binds Trivy's selected manifest digest from
that exact inventory and the root carries the complete repository-tag and
repository-digest properties. The purl package label and qualifiers are
descriptive rather than an independent trust anchor; identity comes from its
digest together with those exact properties and inspect evidence. A classic
Docker local build legitimately has no repository digest; locked Trivy then
omits the purl and uses a UUIDv4 root reference, so the verifier requires that
exact shape while retaining the config-ID, reference, size, and diff-ID
bindings. A legitimate zero-package image may retain a zero-component SBOM only
when all three image reports have zero results and those root properties bind
the same inspected image. An empty receipt is never evidence by itself.

Both vulnerability scans and Grafana's VEX-applied scan use Trivy's explicit
`--list-all-pkgs` mode. The receipt verifier requires every package-bearing
lane to retain the same complete package inventory, then binds that inventory
to the CycloneDX document. Package components must match the exact purl when
one exists, Trivy package ID and type, name/version, emitted licenses, layer
digest/diff ID, type-required package digest, and Node package path supplied by
the JSON report. OS and binary scan-target nodes, packages attached directly
to the container root, and every target-scoped Trivy dependency edge must
match exactly; missing, extra, rewritten, self-referential, unsupported, or
unknown nodes and edges fail closed. Trivy gives a PURL repeated across binary
targets a distinct UUID component occurrence in each target graph. The
verifier preserves those occurrences instead of merging them and accepts a Go
package without a PURL only as a UUID component inside its represented binary
target. A non-Node package graph without a representable target is rejected.

This proves consistency among the locked scanner's final-image JSON,
CycloneDX, and immutable image receipts. The separate NATS and OTel replays add
their declared source/checksum/legal boundaries, but the container receipt
alone does not authenticate a forged report, reconstruct every build-only
dependency, or establish provenance for Temporal, Grafana Go, or Grafana's
Yarn graph. Those remain separate publication gates.

M0-011 still does not claim signed provenance, transitive C++/Go/Node/Yarn
vulnerability or license mapping, malware analysis, reproducible release
attestation, or production artifact approval. `config/ci-source-gaps.json`
records those residual limits and the absence of an executable benchmark
contract; CI does not advertise an echo or synthetic benchmark as a smoke test.
The Grafana VEX slice leaves M0-011 `TODO` and does not claim hosted CI, a
frozen final ten-image receipt, MinIO acceptance, or task completion. Repository
Actions are intentionally disabled through 2026-08-31 because the available
Actions quota is exhausted; local evidence is not a hosted result. Re-enable
and rerun the exact-head gates after that pause rather than backfilling a
hosted claim from local output.

## Action and cache boundary

As of 2026-08-21, all repository GitHub Actions workflows remain manually
disabled through 2026-08-31. The pause is an operational quota decision, not a
waiver of the required checks: local runs may establish implementation evidence
but cannot satisfy the hosted CI portion of M0-011. After the pause, restore the
workflow state and collect exact-head security, dependency, container, and
related required-check receipts.

Every third-party action is pinned by a full commit SHA and must match
`config/actions.lock.json`. Cache keys include operating system, architecture,
and committed lock hashes. Only `.cache/engram-tools` and
`.cache/conformance/cpp-deps` are restored: the mise bootstrap binary and C++
archives are checksum-verified again before use. Installed `.cache/mise`
executables are deliberately not restored from Actions cache. Trivy's
vulnerability database under `.cache/trivy` is also never restored by Actions;
the first inventory scan must refresh it successfully and the subsequent scans
reuse only that run-local verified cache.

Artifacts are limited to `.cache/ci/`, reject missing files, exclude hidden
files, and expire after seven days. Only a language report whose independent
manifest-verification step succeeded can reach the upload action. Contract and
security working reports are intentionally not uploaded because they do not
have the same exact-file manifest boundary. Workflows have exactly
`contents: read`; a job-level permission override or extra write permission
fails the repository contract test.

## DCO and dependency-update bots

There is no bot-name or email bypass. A bot-looking author is forgeable, and a
Dependabot support-address trailer does not match the commit author/committer,
so the DCO gate rejects that commit. After reviewing the exact dependency diff,
a maintainer can certify the submission with their own identity:

```bash
git switch <dependency-update-branch>
git show --stat --oneline HEAD
git commit --amend --no-edit -s
```

The amended commit retains the dependency bot as author, records the maintainer
as committer, and adds the maintainer's own sign-off. If the bot branch is not
writable, cherry-pick the reviewed commit with `-s` onto a maintainer branch and
replace the pull request. Never exempt a commit solely because its author text
looks automated.

The repository-side Dependabot sentinel requires exactly Cargo, uv, npm, and
GitHub Actions update entries rooted at `/`. GitHub's
[supported-ecosystems reference](https://docs.github.com/en/code-security/reference/supply-chain-security/supported-ecosystems-and-repositories)
currently documents pnpm support only through major 10, while Engram pins pnpm
11.20.0. Therefore the npm entry is desired automation, not a verified pnpm 11
update receipt. Until support catches up, use `pnpm outdated`, update reviewed
packages explicitly, regenerate the lock with the pinned pnpm, and run the full
quality/security gates.

## Local commands and evidence limits

```bash
just ci-format-check
just ci-contracts
just ci-unit
just ci-security-policy
just ci-fast-local
just dependency-scan
just dependency-vulnerability-fixture
python3 scripts/verify_grafana_provenance.py --source-archive <grafana-13.1.4.tar.gz> --verify-computations
scripts/security.sh grafana-provenance
just container-security
just security-all
just ci-secrets
just ci-secrets-history <full-ancestor-sha>
```

`ci-fast-local` (and its compatibility alias `ci-check`) is only the fast,
host-native M0-006 subset. It does not replace the four inherited required
workflows, hosted x86/ARM matrix evidence, or the separately networked OSV
query. `ci-secrets` scans the current tree; the history form requires an
explicit immutable ancestor. `security-all` is networked and requires Docker;
it runs policy, dependency audit, the real vulnerable fixture, container
runtime proof, actionable scans, and SBOM generation. Its container lane
accepts only a local Unix-socket Docker daemon. The migration image's
Dockerfile-specific allowlist context sends only its Dockerfile and two tracked
wrapper sources, never the repository's ignored files or build caches.

The fixture-branch selftest creates four temporary Git branches and proves the
real format, Protobuf, license-policy, and language-unit entrypoints reject
their respective hostile changes. That is local wiring evidence, not a hosted
pull-request receipt.

`docs/task-reports/M0-006.md` is the source of truth for completion evidence.
Before a task-graph status transition is authorized, it must record exact
committed-head runs for both native Linux architectures, downloaded and
verified artifacts, the live protection/ruleset readback, and the hosted
fixture-branch pull request. The transition must then pass the same exact-head
checks before merge; pre-transition runs are not post-transition evidence.
