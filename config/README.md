# Configuration authorities

## Draft model-proposal domain policy

- `model-proposals/draft-m4-007-domain-policy.json` is the exact immutable
  calibration/privacy snapshot compiled by the M4-007 proposal-store candidate.
  signed model-run Event binds its epoch and exact-byte SHA-256, admitted Claims
  retain the same receipt in immutable metadata, and the durable store
  independently re-evaluates the signed run against its own compiled copy. The
  document is explicitly `draft-candidate-not-approved`;
  checking it in does not activate a production model capability or gateway.

## Draft event source-policy evaluation

- `event-source-admission/draft-m1-002-source-profile.json` is the exact,
  immutable input fixture for the bounded M1-002 Rust source-policy evaluator
  candidate. It binds epoch 1, one source scope, event-type capability, public
  key, half-open validity interval, and lifecycle state to the current Draft
  integrity-profile manifest. Its SHA-256 is recorded by the focused fixture
  test and task report.
  The document is explicitly `draft-candidate-not-approved`: checking it in or
  compiling it does not activate a production trust policy. It contains only
  the public RFC 8032 fixture key and no private key. Snapshot issuance,
  signing, distribution, activation, and rollback require a later accepted
  governance and operational path.
- `event-source-admission/draft-m3-009-adapter-source-profile.json` is the
  additive local-development source snapshot used by the generic and LeRobot
  adapter candidate. It preserves the frozen Evidence event and additionally
  permits the registered observation and outcome event types for the same
  public fixture identity/key. It is not a production source-policy grant.

## CI configuration

- `actions.lock.json` locks the allowed GitHub Actions tags to reviewed full
  commit SHAs.
- `required-checks.json` declares the exact desired required contexts and their
  workflow/job owners. It is not proof of live GitHub branch protection.
- `license-policy.json` is the fail-closed SPDX intake allowlist/deny policy for
  resolved development and test dependencies. It also makes model weights and
  plugins unsupported by default until their class-specific intake evidence is
  reviewed.
- `container-vulnerability-policy.json` defines the high/critical inventory,
  actionable-finding, secret, misconfiguration, runtime-proof, and SBOM
  boundary and the deduplicated exact inventory for every rendered Compose
  image. Each entry binds its complete service reuse set and exact rendered
  image reference; repository-built images also bind their normalized build
  context and Dockerfile and require current-source runtime/Dockerfile proof.
  External images require a fresh exact-digest pull and report/image binding.
  The checked-in schema-v3 document has no active risk acceptance. The
  validator also understands a schema-v4 candidate only when it contains one
  named, owner- and reviewer-assigned `local-development-only` acceptance of
  at most 31 days. Every accepted external image must repeat the exact
  inventory ID, source, and digest-bound Compose reference and list a complete,
  sorted, unique set of public advisory IDs. Production/release use and
  wildcard advisory sets are invalid. Activating schema 4 is a separate human-
  reviewed policy change; validator support is not approval.
- `grafana-tempo.openvex.json` is the exact OpenVEX 0.2 decision for the two
  scanner findings on Grafana's embedded Tempo pseudo-version. Both statements
  are `fixed` because that resolved commit descends from the named upstream fix
  commits. The container runner preserves the raw actionable report, runs a
  second Trivy scan with `--show-suppressed`, and accepts the result only when
  Trivy's two modified findings are byte-for-byte equivalent to the raw
  findings and no ordinary finding remains. Its SHA-256, Tempo version/source,
  fix commits, and issue time are locked in `versions.lock`. It applies only to
  the repository-built Grafana scan identity; it is not a wildcard ignore,
  MinIO acceptance, release approval, or transitive-license clearance.
- `go-module-provenance/nats.json` binds the exact Go modules fetched by the
  NATS source Dockerfile to their Go and SHA-256 checksums, source repositories,
  complete license-file sets, SPDX policy decisions, and the full resolved
  module-graph hash. The fast license gate validates its immutable repository
  inputs and policy; `scripts/verify_go_module_provenance.py` can additionally
  safely extract the authenticated source archive and replay the exact build
  through the pinned Go builder. The hosted security workflow requires that
  authoritative replay when enabled. Module repository identities are derived
  from their paths; SPDX expressions remain reviewed assertions. This is
  technical evidence, not legal approval or publication clearance.
- `osv-scanner.toml` is the intentionally empty, repository-bound OSV policy;
  source scans reject caller configs so adjacent manifests cannot suppress an
  advisory.
- `trivy-secret.yaml` binds Trivy's complete built-in secret rule and built-in
  allow behavior with no custom rules, custom allow rules, or disabled rules.
- `ci-source-gaps.json` names checks that cannot be truthfully implemented from
  current repository sources and the later task that owns each gap.
- `version-metadata.toml` is the checked-in authority for release, draft EMP,
  database-schema, and active model/policy version identities. `VERSION` and
  public package manifests deliberately duplicate the release identifier; the
  version consistency gate rejects drift.

`scripts/check_ci_workflows.py` validates these files against workflow bytes;
`scripts/check_dependency_licenses.py` enforces resolved dependency and locked
security-tool licenses; `scripts/security.sh` enforces the Rust-source,
dependency-vulnerability, container, and artifact-intake baseline. Changes to
an authority and its validator belong in the same reviewed pull request.
The workflow validator also binds `.github/dependabot.yml` to exact Cargo, uv,
npm, and GitHub Actions entries at `/`; `ci-source-gaps.json` records the pinned
pnpm 11 support mismatch rather than treating repository configuration as a
live update receipt.
