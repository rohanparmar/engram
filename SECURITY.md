# Security policy

Engram governs memory used by physical systems. Please report suspected
vulnerabilities privately and avoid actions that could expose people, sites,
credentials, evidence, or robots.

## Supported versions

Engram has not published a production release. Until a support window is
declared, security fixes target the current `main` branch. Task branches,
unreleased commits, forks, and local modifications are not independently
supported.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting for this repository:

<https://github.com/generalrobotics/engram/security/advisories/new>

If that private form is unavailable, contact a current maintainer through the
verified contact method on their public GitHub profile. Do not open a public
issue, discussion, or pull request containing exploit details, credentials,
personal evidence, site topology, or unsafe robot instructions.

Include only information you are authorized to share:

- affected commit, version, component, and configuration;
- impact and plausible safety/privacy consequences;
- minimal reproduction or evidence, with secrets and personal data removed;
- whether exploitation is known or suspected;
- proposed mitigation, if any; and
- a safe way for maintainers to contact you.

Do not test against systems, robots, sites, accounts, or data without explicit
authorization. Do not perform physical dispatch, destructive testing,
exfiltration, persistence, denial of service, or privacy invasion.

## Response process

Maintainers will:

1. acknowledge and restrict the report to necessary responders;
2. validate scope and severity without unsafe reproduction;
3. preserve evidence and identify affected releases/artifacts;
4. prepare a fix, regression tests, rollback, and release/advisory plan;
5. coordinate disclosure with the reporter and affected downstream users; and
6. publish an advisory and attribution when safe and consented.

Response timing depends on severity, physical risk, evidence, and maintainer
availability; Engram does not claim an SLA before response staffing is formally
established. If a report is out of scope, maintainers will explain why when it is
safe to do so.

## Security-sensitive changes

Changes affecting authentication, tenant/person/purpose scopes, policy,
authority, evidence access or retention, model/plugin activation, updates,
physical effects, or audit/replay require explicit security and safety analysis.
Deterministic denial and current-authority checks cannot be bypassed by learned
systems or retrieval results.

## Supply chain and model artifacts

- Do not commit secrets, private evidence, production data, signing keys, or
  third-party model weights.
- New dependencies and artifacts require source, version/digest, license,
  provenance, integrity, and redistribution review.
- A model name, URL, or successful download is not redistribution permission.
- Release artifacts, plugins, policies, schemas, containers, and model packages
  must be verified before activation once their signing workflows exist.

The repository's smoke checks detect common bundled-weight artifacts, but they
are not a complete legal, malware, secret, or vulnerability audit.
