# CI configuration authorities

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
