# E-03 native prerequisite checkpoint at 3958f61

Implementation `3958f612ee5b737c95191296391881fb952d3209`, continuing from
reviewed `5a6ad1c` without rewriting its foundations. The native task branch is
pushed; main remains delivered `6bffec7`, whose implementation gate belongs to
`178ad3e`. This checkpoint is **not complete C-02/E-03 or campaign acceptance**.

## Requirement delta

| Original requirement | Implemented and tested here | Partial / not run |
|---|---|---|
| C-02 I1/I2: additive interfaces, scope and exact identities | Original manifest, archive/index/tree, seal/verification and historical consent/export consumers now coexist; retained consent corpus has a separately named auxiliary envelope. All raw, self, framed and Merkle identities remain distinct. | Actual ten-document Hub composition, trusted verifier/export configuration and authenticated current participant authority remain implementation work. |
| C-02 I3/A1: canonical contracts and cross-language fixtures | 118 exact consumer files; independent Python fixtures, closed schemas and opaque Rust results. Whole core252 plus10 compile-fail docs pass. | Swift and actual Homewalk compatibility NOT_RUN. These independent component fixtures are not yet one complete imported session. |
| C-02 A2: reject unknown critical fields/versions | Closed decoders, actual resource endpoints and retained negative cases pass. | Independent Standards review identifies missing supplied-unsupported-version regression coverage in consent; see below. |
| C-02 A3: preserve signed Event wires | No Event, descriptor, route, signature or generated-binding changes in this delta. | No new source authority or Event permission follows from native JSON consistency. |
| E-03 I1/I3/A3: verified evidence before downstream effects | Whole archive and tree checks, original metadata and receipt correlation are implemented and tested; two cross-object review defects are fixed. | The private exact DOCUMENT reader remains unconsumed. Current consent, native origin, mapping, Claim and projection effects are not complete. No COMPLETE import is exposed by these changes. |
| E-03 A1/A2: restart and staged effect reconciliation | Existing durable journal foundations remain unchanged; explicit general persistence7 passes at this revision. | General persistence is not complete reviewed-import restart/effect acceptance. |

C-01's original reconciliation and subsequent requirement deltas remain history.
All ten recovered source byte counts/hashes, original baselines, canonical task/
spec/requirements and the delivered Homewalk handoff are unchanged. Missing
Engram implementation is not a request to repeat the maintainer's approval.

## Standards

Independent fixed review of `565a9af...3958f61`: **one P2 test/evidence gap,
zero heuristic findings**. Consent tests delete required version fields but
never provide unsupported envelope or embedded record versions. This does not
demonstrate a production acceptance bug; it leaves those guards without targeted
regressions. Required correction: independently rehashed complete records and
public typed `UnsupportedVersion` assertions for the envelope and six embedded
version fields. The subsequent correction is not certified by this report.

## Spec

Independent fixed review of the same diff: **zero new findings; both prior P2s
closed**. The opaque tree retains the index digest it actually checked, and
seal composition matches it to the actual archive index. Relabeling another
tree with an archive digest no longer passes. Destination validation also
requires a nonempty final basename before `.homewalk`. Both recipes produced
genuine erroneous public `Ok` results before their fixes; their REDs remain.

Summary: Standards one open P2 evidence finding; Spec zero new findings and two
prior P2s closed. Neither reviewer reran tests or certified later revisions.

## Exact checks at the fixed implementation

| Check | Observed result |
|---|---|
| `cargo test --locked -p engram-core` | PASS: 252 tests plus10 compile-fail docs; one explicitly ignored upstream-example test. |
| Core all-target Clippy with `-D warnings` | PASS. |
| `just fmt` | PASS; source tree unchanged. |
| Strict documentation build/link/self-tests | PASS. |
| Established Python contract discovery | 56 run: 52 PASS, four optional-jsonschema SKIP. |
| Supplemental Python3.14 native schema/oracle discovery | All26 PASS; does not erase routine skips. |
| `just lint` | FAIL: 21 unused private native-reader errors. No visibility change or suppression used to manufacture green. |
| Full `just test` | FAIL early: four CI fixture self-tests could not locate the pinned mise binary in the worktree-local cache. Application/full PostgreSQL/conformance/property stages after that point NOT_RUN. |
| Unchanged CI fixture tests after exact cache recovery | All4 PASS. Full gate after this recovery NOT_RUN at this checkpoint. |
| `just memory-demo-persistence-test` | All7 PASS, 71.292 seconds; independent of the failed full gate. |

All named fixed runs retain clean before/after status and the exact implementation
SHA. The runner's generic `development_not_fixed_revision` label is preserved,
not rewritten; those fields establish only the narrower observations above.
Earlier mixed author/integration revisions are retained separately in the archive.

The first combined Python invocation selected the bare managed interpreter,
which lacked Protobuf and produced seven import errors. Repeating the established
virtualenv command passed without changing source or tests. Both outputs remain.

The full-gate failure was an environment setup error, not mise rejecting the
fixture configuration: the fixture intentionally selects the worktree-local
binary cache with downloads disabled. Only the missing, exact pinned executable
was copied from the verified existing managed cache. SHA-256
`d49a88ec8a5eec6f9b5ad2f46bd450a381cb05105eee6f78d7a8ca86116af98d`
matches the repository's macOS-arm64 mise2026.8.1 pin. No fixture, environment
restriction, tool version or security check was weakened.

Separately, the original NATS receipt source commit `0f7db102` was recovered from
GitHub. Its exact tree and all12 receipt-bound source hashes match. This restores
Git provenance availability, not historical image scans or cryptographic commit
authentication; its sign-off is DCO, not a GPG attestation.

## Evidence and continuation

The [machine receipt](../campaigns/persistent-memory/evidence/3958f61.json) records
20 coordinator command receipts and the separate review outcomes. The
[complete evidence archive](../campaigns/persistent-memory/evidence/3958f61-development-logs.tar.gz)
is466443 bytes, SHA-256
`f5f2528494c006d7ff75d328326b62adc8eb59028bb9b8d2d8b2fc20b1792152`.
Its102 exact source files include24 access-receipt streams/receipts, the original
manifest/seal/consent/fix archives, both review rounds and recovery diagnostics;
all archived file hashes and lengths were rechecked. The inventory and packager
are included. Earlier published archives are unchanged.

The separate [delivery checks](../campaigns/persistent-memory/evidence/3958f61-delivery-checks.tar.gz)
retain the subsequent successful formatting and strict documentation command
outputs plus their exact runner receipts; SHA-256
`1c3f775d8f98da2b873fbcde9a9239a4b70c94cf636bced09793dfe7262328e0`.
These documentation-only observations do not change the implementation results.

Continue current-authority/complete revocation ownership and the actual Hub
ten-document consumer, then native identity mappings, reviewed Claims/validators
and preserved E-06/E-07 projection/read integration before E-08 compilation.
Transformed/non-retained tree materialization and the remaining campaign still
need their own implementation and acceptance. No current permission follows
from a historical receipt, supplied corpus, HUMAN review, HMAC match or locator
allowlist. The exact future Homewalk consumer lock must accompany a reviewed
delivery; this checkpoint does not silently advance the existing178ad3e lock.

Actual Homewalk/native/Swift/device, qualified model/frame/clock/scene, simulator,
cross-repository acceptance and hosted GitHub CI are NOT_RUN/unclaimed here.
