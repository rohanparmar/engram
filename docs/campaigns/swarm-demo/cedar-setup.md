# Pinned Cedar setup for the simulation policy correction

The mission execution review found a hardcoded policy allow where actual Cedar
evaluation is required. This checkpoint prepares the evaluator dependency;
policy implementation, candidate approval and activation are separate work.

Hub now pins `cedar-policy = "=4.12.0"` with default features disabled. The
[versioned primary documentation](https://docs.rs/cedar-policy/4.12.0/cedar_policy/)
identifies the parser, validator and authorizer APIs and Apache-2.0 license.
The bounded string/boolean simulation context does not need the optional IP,
decimal or datetime extensions. No experimental features are selected.

The operator-authorized pinned setup ran through the managed tool wrapper.
The initial no-dependencies metadata query did not resolve a lock; the retained
full metadata command resolved and downloaded the exact selected graph in
26.749 seconds. All pre-existing workspace package identities and registry
checksums remain present. Cargo added 79 package identities and synchronized
the standalone Hub fuzz lock. Registry checksums are retained in both locks.

Locked offline metadata then passed in 0.175 seconds. The existing lockfile
check passed in 105.241 seconds. These are setup/lock results, not evidence that
the policy correction compiles or authorizes correctly. No bundle was activated,
no model call ran, and no LIVE time was consumed.

The archive and per-entry hashes are retained in
`evidence/cedar-setup-20260917.tar.gz` and its adjacent manifest. They include all
five command receipts, stdout/stderr, the lock delta and package provenance.
The eventual policy implementation still requires its own tests, independent
reviews, fixed-source root checks and the specification's human policy gate
before operative activation.
