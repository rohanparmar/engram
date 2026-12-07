# Contributing to Engram

Thank you for helping build open, traceable memory infrastructure for physical
AI. Engram accepts focused contributions that preserve its safety, history,
authorization, privacy, and replay invariants.

By participating, you agree to the [Code of Conduct](CODE_OF_CONDUCT.md) and the
[governance process](GOVERNANCE.md).

## Before you start

1. Run `just doctor` and follow every missing-tool instruction.
2. Run `just bootstrap` once the required tools are installed.
3. Read the source specification and the task graph linked from the
   [README](README.md).
4. For a bug or bounded implementation, open or select an issue and confirm its
   acceptance criteria. For protocol, semantic, locked-decision, or broadly
   architectural changes, follow the [RFC process](GOVERNANCE.md#rfc-process)
   first.
5. Never report a vulnerability in a public issue; follow
   [SECURITY.md](SECURITY.md).

## Branch and change discipline

- Use `task/<task-id>-<slug>` for task-graph work and a short, descriptive branch
  for community fixes.
- Keep each pull request to one reviewable objective.
- Inspect affected contracts before changing implementations.
- Do not weaken append-only history, temporal semantics, tenant isolation,
  authorization order, current-authority checks, or replayability for
  convenience.
- Generated files belong under `gen/<language>/`; never hand-edit them.
- Do not include secrets, personal evidence, production traces, or unconsented
  robot data in commits or fixtures.

## Developer Certificate of Origin

Every commit must be signed off under the [Developer Certificate of
Origin](DCO.md). Use your real name and an email address you are authorized to
use:

```bash
git commit -s -m "Describe the change"
```

The resulting commit message must include:

```text
Signed-off-by: Your Name <your.email@example.com>
```

Maintainers will not merge unsigned commits. Do not add a sign-off for another
person.

Automated dependency authors are not exempt based on a bot-looking name. After
reviewing the exact update, a maintainer must amend or cherry-pick it with their
own `-s` sign-off as described in the [CI DCO guidance](docs/ci.md#dco-and-dependency-update-bots).

## Tests and documentation

Run the narrow checks for your change and the root gates:

```bash
just fmt
just lint
just test
```

Add or update tests for every changed invariant and acceptance criterion. Update
public contracts, examples, operational notes, and task evidence in the same
pull request. Report exact commands and results; skipped or unavailable checks
must be visible.

## Compatibility, safety, and provenance review

Every pull request must explain these four impacts, even when the answer is
"none":

- **Tests:** new or changed coverage and exact checks run.
- **Compatibility:** EMP/API/schema/data/config behavior, version negotiation,
  migration, and generated-client impact.
- **Safety and security:** authorization order, denial dominance, physical
  effects, privacy scopes, evidence retention, failure modes, and rollback.
- **Provenance:** source, license, version/digest, generation method, and
  redistribution terms for code, data, prompts, models, fixtures, and generated
  artifacts.

Breaking public protocol or semantic changes require an accepted RFC. Changes
to locked safety, security, privacy, or product decisions require the human
approval described in the specification.

## Dependencies, data, and model artifacts

- Prefer dependencies already selected by the architecture and justify new
  infrastructure.
- Record the exact package source and license; update lockfiles and notices when
  required.
- Do not bundle third-party model weights in this repository. Reference an
  external, content-addressed artifact only after its license, provenance,
  redistribution rights, security review, and integrity digest are recorded.
- Do not commit large binary archives (`.tar.gz`, `.zip`, split `.part*` chunks),
  compressed run logs (`.jsonl.gz`, `.log.gz`), video recordings, 3D scene/mesh
  assets (`.glb`, `.usd*`, `.rad`, `.ply`), or array dumps (`.npy`, `.npz`) to
  git. Keep committed test fixtures small and self-contained; publish large
  evidence bundles or demo assets via GitHub Releases or external
  content-addressed storage with pinned SHA-256 digests.
- Do not add datasets or model-generated fixtures without their source,
  consent/usage basis, license, transformation history, and deletion lineage.
- A URL or model-provider name is not evidence of redistribution permission.

## Pull request review

Complete every section of the pull request template. A maintainer may request an
RFC, security review, compatibility plan, provenance evidence, or additional
tests before review continues. Approval does not waive the DCO or required
quality gates.

See [GOVERNANCE.md](GOVERNANCE.md) for reviewer, maintainer, RFC, release, and
appeal processes.
