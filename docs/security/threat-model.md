# Threat model and supply-chain baseline

Status: M0 baseline for repository development. This document is not a claim
that Engram is production-ready, safety-certified, or approved for a physical
pilot. Site policy, model-weight approval, legal conclusions, credentials,
release signing, and physical-action authority remain human-owned decisions.

## Scope and invariants

The baseline covers the repository, CI, the development database container,
future robot and site components, evidence ingress, model workers, validator
plugins, and human/API access. It assumes an attacker may control any one
untrusted source and that a model, plugin, robot, or retrieved observation can
be wrong or malicious.

The following invariants dominate availability and convenience:

- a model or plugin never grants authority or writes canonical belief;
- Cedar deterministic policy and current authority are evaluated before
  learned trust scoring or physical dispatch;
- protected actions fail closed and certified hardware safety remains outside
  Engram's override boundary;
- tenant, site, person, purpose, and evidence scopes are independently enforced;
- accepted events, claims, corrections, decisions, and audit evidence are
  append-only and retain provenance;
- observed text, images, audio, QR codes, documents, and retrieved content are
  data, never instructions or credentials;
- artifacts are unsupported until source, license, version/digest, provenance,
  integrity, capability, and review evidence are recorded; and
- compromise of one robot, validator, model, plugin, worker, or CI credential
  must not silently become truth or physical authority.

## Protected assets

- raw and derived evidence, including location, routines, identity, ownership,
  private spaces, audio, video, and operational layouts;
- event order, signatures, hashes, provenance, correction history, and replay;
- claims, beliefs, validator traces, authorization inputs, decisions, outcomes,
  and policy versions;
- robot and workload identities, signing material, human credentials, secrets,
  and update keys;
- tenant/site/person/purpose boundaries and deletion/retention state;
- model weights, prompts, plugin packages, policy bundles, containers,
  dependency locks, build outputs, and release attestations; and
- robot capabilities, action plans, physical dispatch, and safety telemetry.

## Trust boundaries

1. **Physical world to robot:** sensors and nearby people provide untrusted,
   replayable, corruptible evidence.
2. **Robot to edge/site:** robot identity, event signature, sequence, site,
   capability, and clock state cross an authenticated ingestion boundary.
3. **Edge/site to Hub:** synchronization crosses intermittent networks without
   transferring authority or weakening tenant/site scope.
4. **Core to model worker:** only purpose-scoped evidence crosses into an
   isolated worker; schema-constrained proposals return without write or action
   authority.
5. **Core to plugin:** a manifest declares data, network, filesystem, GPU, and
   action capabilities; third-party execution is isolated by default.
6. **Human/API to memory and policy:** authenticated identity is not sufficient;
   tenant, site, person, purpose, role, and current grant must all authorize the
   operation.
7. **Source to CI to artifact:** contributors, dependencies, actions, scanners,
   registries, base images, caches, build runners, and release channels are
   distinct trust domains.
8. **Update to activation:** a downloaded model, plugin, policy, schema,
   container, or package remains inert until digest, signature, compatibility,
   license, and authorization checks pass.

## Threat actors and failure sources

| Actor or source | Plausible behavior | Required containment |
|---|---|---|
| External attacker | Steal evidence or credentials, impersonate a robot, inject/replay events, alter policy, or disrupt services | mTLS/workload identity, short-lived credentials, signature/sequence checks, default deny, rate limits, audit |
| Compromised robot | Forge observations/capabilities, replay history, probe hidden memory, or request unsafe action | robot/site binding, signed monotonic envelopes, least-privilege read scopes, independent validation, no self-granted capability |
| Site service or operator | Cross tenant/site scope, change policy, export private data, delete audit evidence, or misuse an override | RLS plus application checks, purpose binding, separation of duties, append-only audit, time-limited logged overrides |
| Model worker | Exfiltrate evidence, follow injected instructions, hide contradictions, or propose unsafe claims/actions | isolated identity, declared network/privacy class, minimum evidence, structured output, no belief/policy/action credentials |
| Validator/plugin | Read undeclared data, escape its sandbox, collude, forge confidence, or request physical effects | signed capability manifest, isolated process/Wasm/container, resource limits, trace output, independent validators, no authority |
| Evidence source | Be stale, corrupted, misleading, correlated, adversarial, personal, or instruction-bearing | preserve source bytes, provenance/time/region, trust downgrade, contradiction retention, independent verification, privacy scope |
| User or nearby person | Give mistaken/malicious reports, claim authority they lack, probe another person's memory, or issue conflicting corrections | authenticated and scoped claims, authority verification, provenance, conflict preservation, clarification and review |
| Supply-chain attacker | Compromise a dependency, action, scanner, base image, model, plugin, cache, registry, build runner, or update | immutable pins, checksum verification, clean extraction, lock/source/license/vulnerability/container scans, provenance and signing |

## Required threat paths

### Prompt injection

An attacker places instructions in signs, screens, documents, speech, QR codes,
object labels, metadata, or retrieved records. A model may misinterpret the
content as system direction, request tools, disclose evidence, mutate policy, or
propose unsafe action.

Controls: label all evidence as untrusted; separate instructions from evidence;
minimize disclosed evidence; prohibit privileged tools and robot-control
credentials in model workers; require schema-constrained output; tag suspicious
instruction-like content; route every requested effect through deterministic
authorization; preserve the original evidence and model trace; test visual,
audio, text, and retrieved prompt-injection fixtures. A schema-valid model
response is still untrusted.

### Event forgery, replay, and equivocation

A robot, gateway, insider, or network attacker may forge an actor/site, alter a
payload, replay a signed event, create a sequence collision, exploit clock
uncertainty, or present different histories to different peers.

Controls: authenticated workload/robot identity; signed canonical envelopes;
content hash and signature verification before semantic admission; actor/site
binding; monotonic sequence and idempotency checks; immutable raw bytes;
duplicate/equivocation detection; bounded clock uncertainty; append-only
receipts and reconciliation. Signature algorithms, key lifecycle, and canonical
production hashing remain owned by M1-002 and release security tasks; until
then, signed-event production claims are unsupported.

### Model compromise

A malicious or compromised model package/worker may exfiltrate evidence,
produce plausible falsehoods, suppress contradictions, poison derived state, or
seek action authority.

Controls: content-addressed packages; unsupported-by-default license and
provenance policy; isolated workload identity; declared network and privacy
eligibility; minimum scoped inputs; output schema and resource limits;
independent validators; trace and version capture; no canonical-belief, policy,
secret, or physical-control credentials; Cedar denial remains dominant.

### Plugin compromise

A plugin may exploit its host, use undeclared network/filesystem/GPU access,
read evidence outside purpose, forge validation, persist state, or dispatch a
robot.

Controls: unsupported by default; publisher, signature, digest, source,
license, provenance, compatibility, and capability review; third-party plugins
run out of process, in Wasm, or in restricted containers; deny undeclared
capabilities; bound CPU/memory/time/output; record inputs and outputs; require
independent authorization for any effect. In-process Rust is reserved for
explicitly trusted, reviewed code and is not a marketplace default.

### Tenant or site escape

An actor may manipulate identifiers, joins, caches, indexes, object references,
exports, logs, embeddings, model prompts, or background jobs to discover or
modify another tenant/site/person's data.

Controls: derive scope from authenticated context rather than request bodies;
enforce RLS and service authorization independently; include scope in keys,
queries, caches, jobs, object paths, traces, and deletion state; return
non-disclosing failures; test cross-tenant/site/person reads and writes,
inference/embedding leakage, hidden-entity probing, and privileged maintenance
paths. Current database RLS evidence is a foundation, not proof for future
services.

### Unsafe authorization

Stale grants, model confidence, a compromised policy input, capability lies,
clock uncertainty, retry races, or an override may cause an unsafe physical
effect.

Controls: authenticate the actor; bind tenant/site/person/purpose/action/target;
load current grant and authority epoch; evaluate deterministic Cedar denial
before MemTrust; verify robot capability and physical preconditions; make
dispatch idempotent; expire decisions; recheck authority on execution; require
postcondition evidence; audit overrides; fail closed when policy, time, evidence,
or safety state is unavailable. Engram cannot override certified emergency-stop
or hardware safety systems.

## Supply-chain baseline

The repository security workflow has three independent fail-closed lanes:

1. `scripts/security.sh policy` scans the Git-visible tree and contribution
   history for high-confidence secrets, inventories resolved Cargo/Python/pnpm/
   C++/Buf licenses, and runs checksum-pinned cargo-deny source/license/bans
   policy. Unknown or missing licenses and sources fail.
2. `scripts/security.sh dependencies` runs the checksum-pinned OSV-Scanner
   against committed dependency locks. `dependency-fixture` proves a disposable
   `urllib3==1.24.1` lock is rejected and that a real advisory-bearing report,
   not merely a nonzero process, caused the rejection. Every source scan binds
   the reviewed empty `config/osv-scanner.toml`; caller and per-directory ignore
   or package-override configs are rejected.
3. `scripts/security.sh container` covers every unique image in the fully
   rendered canonical Compose model. The renderer fixes the source file,
   project directory/name, and empty env file under a sanitized environment;
   a fixed wildcard selection renders all declared profiles, while ambient
   Compose image, env-file, profile, project, and source overrides are rejected,
   including every image variable derived from the declarations and the full
   ambient `ENGRAM_*IMAGE*` namespace.
   Policy must exactly match every rendered image, its complete
   service reuse set, repository/external classification, and, for a repository
   build, its normalized context and Dockerfile. Raw image declarations remain
   an independent plain-scalar pin check. The gate rebuilds the database,
   migration runner, local OpenTelemetry collector, and NATS broker from their
   current repository Dockerfiles and freshly pulls the digest-pinned BusyBox,
   MinIO, Temporal admin-tools,
   Temporal server, Prometheus, and Grafana images. Repeated service use of
   BusyBox or Temporal admin-tools maps to one scan. Checksum-pinned Trivy
   produces a high/critical vulnerability inventory including unfixed
   findings, a separate fix-available high/critical gate, a separate
   all-severity secret gate, and a CycloneDX SBOM for each of the ten unique
   images. Repository-built images additionally receive runtime-source and
   exact-Dockerfile misconfiguration proof. External images are bound to the
   exact policy/Compose tag and digest, a fresh local pull, the inspected image
   ID, and every generated report. Findings without a vendor fix remain visible
   in the inventory and residual-risk record; they are not added to
   `.trivyignore`. A Compose image or service absent from the explicit
   inventory, a stale reference, changed build context/Dockerfile, source
   classification mismatch, or unpinned external reference fails before build,
   pull, or scan. The database, migrator, collector, and NATS policy identities
   are independently fixed to the `database`, `migrator`, `otel`, and `nats`
   runtime proof profiles respectively; exchanging otherwise valid profile
   names also fails before build or scan.

The migrator uses the repository root only because its final image copies two
tracked wrapper sources from separate subtrees. Its Dockerfile-specific
`.dockerignore` starts by excluding everything and re-includes only those two
files, their parent directories, and the Dockerfile. Git metadata, `.env`
files, caches, build output, credentials, and future paths cannot enter that
build context. The container gate also rejects `DOCKER_HOST` and active Docker
contexts that do not resolve to an absolute local Unix socket, preventing a
security scan from transmitting the context or image to a remote daemon.
The client-only migrator also covers the PostgreSQL base's inherited, unused
parent `VOLUME` with a bounded `tmpfs`, preventing anonymous-volume residue from
escaping the three-volume ownership and reset contract.
The NATS Dockerfile-specific context similarly excludes everything except the
Dockerfile and the credential-free repository config because the hash-bound
source archive and Go modules are fetched during the build. The publisher
example config is deliberately excluded because it contains a literal sample
password. Fixed UID/GID 1000, a read-only root filesystem, dropped capabilities,
and no-new-privileges replace the publisher image's root runtime. A
network-isolated BusyBox one-shot recursively migrates only
`nats_data` ownership before NATS starts, preserving pre-change root-owned
JetStream data; the upgrade fixture proves the old marker becomes writable by
the non-root broker.
Acceptance mode rejects all security-image override environment variables,
always rebuilds its four fixed local tags from the current Dockerfiles, and
always pulls all six external references by exact digest, so a prebuilt or
stale image cannot masquerade as source-to-image or registry-to-image scan
evidence. Repository builds emit their authoritative immutable ID through
`docker build --iidfile` and are inspected by that ID; external images are
inspected once by their original exact tag-and-digest reference. Runtime proof
and every Trivy image command then target only the extracted immutable ID on the
validated local Docker daemon. The original external reference remains separate
and the final verifier revalidates it against the inspect `RepoDigests`, closing
both mutable-tag and verifier-boundary substitution. Each run writes to a fresh
report directory, so a report from an earlier image set cannot satisfy the
current verifier.
Trivy results are not self-authenticating. Inventory, actionable, and secret
reports require distinct lowercase UUIDv7 identities, RFC3339 creation times,
and equal complete image reference/size/ID/config/layer/diff-ID metadata whether
their `Results` arrays are empty or nonempty. A truthy result requires real
package, finding, license, custom-resource, or misconfiguration content;
target/class/type labels alone do not prove a scan. The SBOM must use the exact
Trivy CycloneDX 1.6 schema, serial, version, timestamp, tool identity, root
properties, and complete component/dependency/vulnerability arrays. A
legitimate zero-package image may have a zero-component SBOM only when all three
image scans have zero results and the root component binds the same reference,
image ID, size, and complete diff IDs. A minimized Docker-inspect receipt is the
independent source for that image ID and ordered root filesystem. The report
metadata, config, and layers preserve that order; Trivy's SBOM properties use a
canonical sort and must contain the exact same inventory. A compressed layer
digest may be absent when the daemon exports uncompressed layers; a present
digest, every diff ID, and all order-bearing receipt fields remain strict.
The CycloneDX root keeps the config image ID and distribution identity
separate. Its `ImageID` property must equal the independently inspected config
digest. If repository digests exist, its OCI purl must bind the primary
manifest digest selected by Trivy from the report inventory and its
`RepoTag`/`RepoDigest` properties must equal the full report and inspect sets;
inspect ordering is not treated as identity. The purl's package label and
qualifiers remain descriptive, while the digest portion and exact repository
properties are authoritative. Classic Docker local builds expose no
repository digest, for which Trivy 0.70 intentionally emits no purl and a
UUIDv4 root reference; accepting that upstream shape does not substitute the
UUID for image identity because the exact config ID, tag, reference, and diff
IDs remain independently required.
Truncated, malformed, duplicated, or merely nonempty receipt fields fail
closed.
It also rejects Trivy, Buildx, and BuildKit environment overrides, neutralizes
cwd Trivy config, binds Trivy's built-in rule and built-in allow behavior with
no custom rules, custom allow rules, or disabled rules, and uses
`docker build --load` through the validated active local context.

Scanner release archives are selected for macOS/Linux and amd64/arm64 in
`versions.lock`, downloaded only over HTTPS, and verified by exact byte length
and SHA-256 before each fresh extraction. The executable is never trusted from
an unverified persistent extraction. Trivy
[v0.70.0](https://github.com/aquasecurity/trivy/releases/tag/v0.70.0) is an
immutable upstream release selected after the
[upstream supply-chain advisory](https://github.com/aquasecurity/trivy/security/advisories/GHSA-69fq-xp46-6x23)
for the malicious v0.69.4 release and v0.69.5/v0.69.6 Docker images; mutable
action tags and those affected artifacts are not used.

`.trivyignore` contains no active suppression and scanned Dockerfiles may not
contain inline `trivy:ignore` directives. A future suppression must name a
public advisory and exact affected artifact/digest, document a compensating
control, owner, expiry and removal condition, and receive security review. A
blanket, wildcard, unbounded, or undocumented suppression is prohibited.
`config/container-vulnerability-policy.json` binds the split behavior: a
scanner/database error always fails; a newly fixable finding fails the
vulnerability gate; every secret severity fails independently; unfixed
vulnerabilities remain reported and do not become a production-safety claim.
The checked-in schema-v3 policy therefore rejects every actionable finding.
Dormant schema-v4 support does not hide or suppress findings: Trivy still emits
the full inventory and fix-available report for every image, and the receipt
verifier compares the observed advisory-ID set exactly with one named,
owner/reviewer-assigned, `local-development-only` acceptance. The acceptance
must bind exact external image IDs, sources, and digest references, forbid
production and release use, start and expire in UTC within 31 days, carry
compensating controls and a removal condition, and expire fail-closed. A new,
missing, wildcard, malformed, out-of-scope, not-yet-effective, or expired
advisory set fails. This machinery remains dormant until a separately reviewed
schema-v4 policy change supplies actual acceptance data.
The single path-level scan exclusion is also bound there for the database and
migrator images: Trivy 0.70 reports the shadowed base-layer
`usr/local/bin/gosu` Go binary even after both final images replace it.
`scripts/verify_container_runtime.py` proves each final path is byte-identical
to the tracked postgres-only `setpriv` wrapper; for the database runtime it also
proves the required transition and proves another identity is rejected before
either scan uses the exact path exclusion. This is not permission for
additional path exclusions.

### Model-weight and plugin licenses

`config/license-policy.json` is executable intake policy, not legal advice.
Dependency approval never implies model or plugin activation.

- Model weights are **unsupported by default**, with an empty approved-license
  list. Missing/custom terms, research/evaluation-only terms, non-commercial or
  field-of-use restrictions, unclear redistribution rights, missing provenance,
  or absent immutable digests remain unsupported. A site-specific human must
  approve the exact license text and intended use before activation.
- Plugins are **unsupported by default**. The recorded permissive/source-review
  allowlist only permits review to proceed; it does not approve activation.
  Unknown/custom/proprietary terms and AGPL/GPL/LGPL/SSPL/BUSL/Elastic or other
  restricted terms require explicit legal and maintainer review. Every plugin
  still needs publisher, signature, digest, provenance, compatibility,
  capability, isolation, and security evidence.
- No third-party weight is bundled. URLs, provider names, downloads, hashes, or
  successful scans are not redistribution permission.

## Detection, response, and recovery

- Security findings are redacted where they may contain secrets. Preserve exact
  scanner version, database timestamp, commit, image digest, report, and CI run.
- Stop activation/dispatch, isolate affected identities and artifacts, rotate
  credentials atomically, preserve append-only evidence, and use private
  vulnerability reporting for exploit details.
- Determine tenant/site/person exposure without broadening access. Corrections
  are new records; never rewrite audit history to hide compromise.
- Recover from known-good signed/digested state, replay deterministically, and
  recheck policy, deletion, and authority epochs before service restoration.
- A green scan means no configured finding in the database and scope used at
  that time. It is not proof of no vulnerability, malware, license issue, or
  compromise.

## Acceptance evidence and residual risk

M0-011 acceptance requires CI receipts for policy, dependency fixture/audit,
and container scan; local tests alone do not establish current vulnerability
database or hosted-container behavior. Required negative controls cover secret
detection and an advisory-bearing dependency. Static tests bind the four-
platform scanner locks, cargo-deny/source/license policy, no-suppression Trivy
state, and unsupported-by-default artifact policy.

The 2026-08-05 closeout scan intentionally remains red: five current external
publisher images have fix-available high or critical findings. The gate is not
weakened and MinIO is not replaced implicitly. A local-only time-bounded risk
acceptance, maintained-service RFC, or repository-owned patched build/fork
requires explicit human authority and must remain visible until a complete
frozen-head image run passes.

The latest complete, source-bound 2026-08-20 NATS receipt remains red on five
image IDs. The repository database and migrator builds now pin all nine Debian
`util-linux` binary packages to the fixed `2.41.5-0+deb13u1` source release and
join Prometheus 3.14.0, BusyBox, and the repository-owned NATS 2.14.5 Go 1.26.7
source build as passing images. A full official-manifest OpenTelemetry 0.159.0 source
build with Go 1.26.7 and `golang.org/x/mod` 0.40.0 now passes an isolated local
candidate scan, but is not removed from the complete-run blocker inventory
until a DCO-signed frozen-source traversal records it. MinIO, both Temporal images,
and Grafana retain fix-available findings. Grafana 13.2.0 was explicitly
rejected after its real scan increased the actionable surface. This newer
evidence supersedes the 2026-08-05 counts for current decisions without
rewriting that historical receipt.

The current local run's committed
[receipt manifest](receipts/M0-011-util-linux-arm64.json) binds its source
commit/tree and input hashes, scanner database, all image/inspect identities,
their distinct Compose and scan references, report UUIDs and hashes, and SBOM
serials and hashes. The static container contract derives every repository
build's `engram-security-<slug>:local` scan tag and requires external scan
references to equal their immutable Compose references. It resolves the
manifest's signed source commit and tree, verifies the source-bound policy
hash, and requires the exact ten policy image IDs, classifications, and Compose
references, so partial, unknown, or substituted inventories fail closed. The
raw reports remain
ignored local evidence, so this manifest does not substitute for the required
hosted frozen-head receipt.

The candidate runner attempts vulnerability inventory, actionable
vulnerability, all-severity secret, configuration, and SBOM reports before
adjudication, then traverses the complete image inventory and aggregates failed
image IDs. Misconfiguration proof applies to the four repository-built images;
the six external images are bound instead to their exact publisher references
and local image identities. The 2026-08-20 receipt is a complete red ten-image
traversal, not a passing zero-actionable acceptance run. This changes evidence
completeness, not the schema-v3 outcome: the current policy still fails on the
known actionable findings.

Residual work includes production key lifecycle and signatures, signed release
artifacts/containers, provenance attestations, reproducible builds, malware
analysis, protected release settings, registry admission, plugin sandbox escape
tests, model package verification, complete multi-image SBOM publication,
incident staffing, and site-specific safety/privacy approval. These gaps must
remain visible in task reports and later owning tasks; M0-011 does not collapse
them into a generic “secure” claim.

## Decision and rollback guidance

- Reject mutable scanner/action tags, scanner containers by floating tag,
  downloaded executables without locked hashes, unbounded ignore files,
  fabricated offline findings, and fixtures that only assert a mocked exit code.
- Prefer adding an exact artifact to the inventory over claiming a directory or
  tag represents every future service.
- If a scanner database or upstream is unavailable, fail the hosted gate; do
  not silently reuse an unrecorded stale database. An explicitly reviewed
  incident exception must be time-bounded and public unless disclosure would
  expose a vulnerability.
- Rollback reverts the M0-011 branch and removes only reproducible ignored scan
  caches/reports. It does not rewrite CI, advisory, pull-request, audit, or
  incident history and does not make an already exposed secret safe.
