# Engram governance

Engram is an Apache-2.0 open-source project. Governance exists to make technical
authority, safety review, protocol evolution, releases, and maintainer
accountability explicit.

## Principles

- Public technical decisions and their evidence are reviewable.
- Safety, security, privacy, compatibility, and history invariants outrank
  implementation convenience.
- Models never grant authority or write canonical truth.
- Maintainer status does not bypass tests, DCO, review, or human approval gates.
- Conflicts of interest and unavailable evidence are disclosed.

## Roles

### Contributors

Anyone who participates in issues, RFCs, code, documentation, tests, design, or
review while following the Code of Conduct and DCO.

### Reviewers

Contributors trusted by maintainers to review a defined area. Reviewers may
approve work but cannot merge unless they are also maintainers with repository
permissions.

### Maintainers

Maintainers steward the repository, triage reports, review and merge changes,
enforce release gates, and protect the specification's locked decisions.

Current public maintainers:

| Maintainer | GitHub | Scope |
|---|---|---|
| Rohan Parmar | [@rohanparmar](https://github.com/rohanparmar) | Project and repository |

Maintainers must recuse themselves from decisions where a material conflict of
interest prevents independent judgment.

## Maintainer lifecycle

A maintainer may nominate a contributor who has demonstrated sustained,
high-quality work, sound safety judgment, respectful review, and reliable DCO
and provenance practice. The nomination is a public governance pull request
describing scope and evidence. All non-recused maintainers must approve it. With
only one current maintainer, that maintainer may appoint an additional
maintainer, and the decision must remain public in Git history.

A maintainer may resign at any time. Inactivity alone does not remove authorship
credit, but access may be removed to protect the project. Removal for misconduct,
security risk, repeated invariant violations, or unresolved conflict of interest
requires a documented decision by all other non-recused maintainers. Appeals use
the same public process unless confidentiality or safety requires a private
record.

## Routine decisions

Routine changes use pull-request review and seek consensus. The change owner
must resolve requested changes and attach required test evidence. A maintainer
may merge when:

- required checks and DCO pass;
- acceptance criteria have evidence;
- compatibility, safety, security, privacy, and provenance impacts are handled;
- required reviewers approve; and
- no unresolved blocking review remains.

When consensus is not possible, a non-conflicted maintainer records the decision,
alternatives, and rationale. Semantic or locked-decision disputes move to an RFC.

## RFC process

An Engram RFC is required for:

- public EMP or semantic changes;
- breaking compatibility or migration policy;
- changes to a locked product, security, safety, privacy, or authorization
  decision;
- new cross-cutting infrastructure that changes public architecture; or
- governance changes with material effect on project authority.

1. Copy [`docs/rfcs/0000-template.md`](docs/rfcs/0000-template.md) to a proposed
   RFC file and open a pull request.
2. Use a temporary number until a maintainer assigns the next EMP-RFC number.
3. Fill every section: summary, motivation, detailed design, compatibility,
   security and safety, migration, alternatives, and unresolved questions.
4. Maintainers identify required domain, security, safety, privacy, and
   compatibility reviewers.
5. Discussion remains public unless vulnerability or personal-data details must
   be handled privately under `SECURITY.md`.
6. A non-conflicted maintainer records `Accepted`, `Rejected`, or `Withdrawn`
   with rationale. Acceptance of a locked-decision change also requires the
   specification's explicit human approval.
7. Implementation references the accepted RFC and preserves its migration and
   verification obligations. Superseding an accepted RFC requires another RFC.

Breaking protocol changes cannot merge without an accepted RFC. An RFC records a
decision; it does not itself prove implementation or authorize a release.

## Vulnerability process

Vulnerabilities use the private reporting and response process in
[SECURITY.md](SECURITY.md). Maintainers restrict details to responders who need
them, preserve evidence, coordinate fixes and disclosure, and append a public
advisory when disclosure is safe. Security embargoes may temporarily limit
public RFC discussion but cannot silently change canonical semantics.

## Release process

A maintainer acting as release manager opens a release pull request that:

1. identifies the exact commit and version;
2. includes release notes, upgrade/rollback guidance, and compatibility impact;
3. records required test, security, license, dependency, provenance, and
   benchmark results without overstating them;
4. updates public schemas, generated artifacts, notices, changelog, and SBOM when
   applicable;
5. verifies artifact digests and signatures; and
6. obtains all human approvals required for protocol publication, model
   promotion, policy/risk changes, retention changes, physical claims, or site
   deployment.

A maintainer other than the release manager reviews the release when another
maintainer is available. The release manager creates the tag and release from
the reviewed commit, verifies published artifacts against recorded digests, and
records any failed or rolled-back release. No benchmark, safety, hardware, or
compatibility result may be invented or inferred from missing evidence.

## Governance changes

Clarifications may use a normal pull request. Changes to maintainer authority,
decision rules, RFC acceptance, security responsibility, or release authority
require an RFC. Governance history is not rewritten; corrections are new commits
with explicit rationale.
