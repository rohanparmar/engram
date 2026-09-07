# C-02 current-consent receiving contracts (2026-09-07)

This is an Engram-owned, unreleased receiving-contract slice under the bounded
campaign approval. The original `INTERFACES.md` remains the proposed checklist;
original source files and baseline hashes are unchanged. Neither this schema nor
its fixtures establish native participant authority, deployment, Homewalk
compatibility, deletion completion or physical action Authority.

`config/schema/homewalk-current-consent-v1.schema.json` closes seven implemented
JSON shapes: authority profile, enrollment, coverage, participant delegation,
corpus append, manifest binding and terminal suspension. All retained fields are
required and typed, with bounded identifiers, integers, enums, arrays and exact
canonical base64 containers. Signatures remain detached and cover original bytes.
Existing Event wire precedence and immutable retry identity are unchanged.

Schema validation is intentionally not authorization. Runtime additionally checks
duplicate keys, integer encodings, original/decoded/aggregate byte limits,
cryptographic keys and signatures, source provenance, cross-field scope, native
corpus history and current transaction authorization. A wrong signer and changed
retry are shape-valid; actual receiver tests must deny them or return conflict.
Suspension terminates delegated use without rewriting native consent history or
claiming erasure. Migration 0036 remains provisional and undeployed.

The existing managed `conformance` dependency group now pins `jsonschema` and
`rfc3339-validator`; schema tests are mandatory, not optional skips. The latter
dependency fixes an observed test-environment gap: four invalid dates were
accepted when the optional date-time checker was absent. No production dependency
or existing dependency pin was changed.

## Observed development checks

Exact commands, before/after revisions and working-tree states, output byte
counts and SHA-256 digests are retained in
`/tmp/engram-native-hub-evidence.hKPqng`, receipts 29–45. These are development
checks, not a clean fixed full-gate claim.

- 29: missing-schema RED, zero executed tests; not a security regression.
- 30: the coverage-count assertion was wrong (383, not over 400); no mutation
  case was removed. 32: four schema tests passed with managed dependencies.
- 33: genuine ignored-date-format RED; 35: all five tests passed after the
  required format checker was installed. 31/34 retain dependency-lock output.
- 36: Rust test syntax compile error; corrected in 37, two public profile decoder
  tests passed. They cover exact bytes, closed nested fields and runtime-only
  key/time/duplicate-key constraints. 38: formatting passed.
- 39: strict profile-test Clippy passed. 40: 79 Python tests ran, 78 passed and
  one failed because integrated native test edits had not yet regenerated the
  contract manifest. No schema checks were skipped.
- 41: actual suspension fixtures failed the six-shape schema. 42: all six test
  methods passed after adding the implemented seventh shape, including 402
  nested-field mutations and shape-versus-signature/retry counterexamples.
- 43: strict Clippy passed for all three integrated consent/native-import test
  targets, without warning suppressions. Its output SHA-256 is
  `4530a251232a7d66ca03ca9daa8df3ca24076bb9259f6819b0e36524ba6c2fb4`.
- 44: formatting passed. After canonical manifest regeneration to 173 file
  identities, 45 ran all 80 managed Python tests: all passed, no skips. Exact
  output is 13,247 bytes, SHA-256
  `71fa07af95690f52cb82bc4bf0189729bc4247bd11d7b73a82652d442136ebbe`.

The existing mandatory PostgreSQL gate additionally registers final policy
revocation, both preflight budgets, historical-capture/current-controller
semantics and six authenticated lifecycle/expiry/ticket cases. This checkpoint
has 131 default named cases. Every registered case still requires actual fresh
database execution; author-lane results are not substituted for the full gate.

Independent fixed-point review, clean fixed fmt/lint/full test/persistence and
durable evidence packaging remain required. Homewalk must consume the eventual
exact released manifest/revision, not infer release from this draft file. The
previous formal handoff is unchanged. C-02 and canonical campaign task statuses
are unchanged; native import remains at `REVIEW_PENDING`, with reviewed effects,
startup/HTTP composition and downstream acceptance still outstanding.

## Integrated gate preparation

At clean `7bcc01aabe8493d55bf701d4f0475fbd9552fa08`, receipt 46 executes
all eleven additional lifecycle/policy/budget/controller cases through the shared
PostgreSQL gate: eleven pass, no skips. Output is 8,292 bytes, SHA-256
`304d99c4682dca8e6f0e012409e663a529a675364e898e4661cf068435ae6f66`.
Full lint (47) fails before later checks because version metadata reports database
schema 35 while the immutable source migration manifest contains 36. A mistaken
narrow CLI invocation (48) runs no tests; the corrected static command (49)
reproduces the mismatch. Updating the metadata and its explicit Rust/Python
expectations makes all six static checks pass (50) and all eleven full runtime
version checks pass (51). Formatting passes (52). This changes reported source
schema identity, not migration bytes, deployment, public EMP version or release.

The final consent test checkpoint adds both real lock orders, durable append
history, configured exact corpus limit and authority-binding cases. All fourteen
consent and eighteen native-import cases are now named in the existing full gate,
bringing its default inventory to 136. The contract prose now distinguishes those
implemented/local-tested features from the still-unrun integrated final gate.
Independent reviews remain pinned to their exact requested revisions. The next
clean fixed gate must verify this new combined implementation; earlier green
checks do not substitute for it.
