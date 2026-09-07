# E-03 native prerequisite gate at 05e86e7

Status: full test and explicit persistence PASS; full lint FAIL; campaign
incomplete. All six recorded checks ran on clean implementation
`05e86e7e490402236ea739ab2c1e11065d24e460`, before and after each command.
No result below is attributed to the later composition integration `b55d279`.

The [machine receipt](../campaigns/persistent-memory/evidence/05e86e7.json)
and [exact output archive](../campaigns/persistent-memory/evidence/05e86e7-check-logs.tar.gz)
preserve the original commands, timestamps, exit codes, raw streams and hashes.
The archive is 133,035 bytes, SHA-256
`4d223f9c11f3eaa75619656daddc2f0d81d494484b8acfc0f20afc8df22157a2`.
All 21 archive members were independently extracted and checked for exact
length/hash, including the inventory and packager. Original command receipts
retain the generic runner's `development_not_fixed_revision` label; their exact
HEAD/cleanliness fields prove this fixed observation without relabeling history.
The runner retains the explicit DCO/proto/migration baseline
`aeeb3f4137ace7e8166553e8c185a94cee36d434` and the selected tool environment.

## Exact observed checks

| Check | Observed result |
| --- | --- |
| `just fmt` | PASS; tracked tree unchanged |
| Public native consent Rust tests | 11 PASS, including all seven version guards |
| `just lint` | FAIL, exit 101: 21 unused private native-document reader diagnostics |
| `just test` | PASS, 05:32:20–05:50:23 UTC on 2026-09-07 |
| `just memory-demo-persistence-test` | 7 PASS, 05:49:03–05:49:28 UTC |
| Supplemental native Python/schema tests | 27 PASS on the same revision |

The full gate executed 104 distinct PostgreSQL acceptance scenarios, four-language
Event conformance (Python, Rust, TypeScript, C++) and 256 property cases. Its
Homewalk Python suite ran 57 tests: 53 PASS and four optional-jsonschema SKIPs.
The separate 27-test supplemental run executes those schema checks on the same
revision; it does not rewrite the original four skips.

Full test raw stream: 915,569 bytes, SHA-256
`bd86417a58076038d01dcb6413e88ff2ac60b91b5e70b1949b079e4d8d5f3d9d`.
Explicit persistence raw stream: 202 bytes, SHA-256
`ee381626bb86255a0aecd97db77c11f2297ef72e577ca88af0df99449b0a1c32`.
Lint raw stream: 38,933 bytes, SHA-256
`53a55944f03fd4b0753bf9db146039fe46cb8db4ea148a53356dc537969b1d4a`.

Ordinary Cargo execution ignored 106 tests. The explicit PostgreSQL stage
executed 104 of those named tests; the remaining two were NOT_RUN: the unvendored
pinned native example and the official Rerun 0.36.0 CLI integration. The normal
persistence suite skipped its opt-in integration; the explicit target ran all
seven. Mise reports 28 platform entries with four skipped. Native/Swift/device
execution, current upstream consent-coverage adoption, empirical model/clock/
frame/scene qualification, joint Homewalk acceptance and physical dispatch remain
NOT_RUN. No hosted CI result is claimed.

The earlier missing pinned-mise cache failure and its exact recovery remain in
the [3958f61 checkpoint](E-03-native-checkpoint-3958f61.md). This full gate ran
unchanged after that recovery. The known lint failure is not suppressed or
converted into a native-owner success.

## Standards

Independent review of `3958f61...05e86e7`: zero new documented or heuristic
findings; the prior present-version regression P2 is closed. The test-only
`12bad17` author archive and exact report are retained. Review report SHA-256:
`df7f63543728528d9a4dcfdaf550d03c775abea5f9519a3632f6bd6edd9c22c3`.
Production native semantics did not change in that remediation.

## Spec

Independent review of the same fixed range: zero new findings. Prior seal/index
binding and destination-basename fixes remain closed. Review report SHA-256:
`c013460cfada4a22b329068c278d1d49ffe74305b85574e91c9783ef7a6eef69`.
The review does not accept the missing native owner or downstream import stages.

## Separate composition and requirement delta

The reviewed [ten-document fixture](E-03-native-composition-fixture.md) at
`d265b1b3d23f6e3da0b315824ce4c6873bcdaaac` is subsequently integrated as
`b55d279b3212474cec33d3562fb404fd1208332d`. Both independent axes report zero
findings at the author revision; its exact archive/reports are retained here as
separate lane evidence, not as part of the fixed `05e86e7` gate. Four public Rust
tests and four supplemental Python/schema tests establish coherent synthetic
consumer inputs. Index-only AR is not promoted to manifest membership or an
imported identity. The fixture changes no production verifier or authority.

Root also reran the integrated fixture/consent seam at `b55d279`: 15 Rust tests
and 31 supplemental Python/schema tests PASS, alongside formatting, strict docs,
repository links and generated-reference checks. These runs had only the new
delivery documents dirty; they are not a new clean full implementation gate.
Their [separate delivery archive](../campaigns/persistent-memory/evidence/b55d279-delivery-checks.tar.gz)
contains all six exact commands, including the initial mistaken invocation of
nonexistent `scripts/check_docs.sh` (exit 1, no docs gate ran), followed by the
real `scripts/docs.sh` build and `scripts/docs.sh check`, both PASS. All 15
archive members were extracted and length/hash verified. Archive: 7,717 bytes,
SHA-256 `414e1a76a0a5855f61e9121a59ebf4c7d4a059bc268b675ae564644cedf15c02`.

| Requirement | Current evidence | Still incomplete |
| --- | --- | --- |
| C-02 unknown critical versions fail closed | Seven version guards have rehashed public regressions and individual runtime REDs; fixed consent tests PASS | Full interface/native/Swift compatibility and actual Homewalk consumption |
| C-02 native compatibility fixtures | Coherent original ten-role byte set, exact MCAP, full native hashes and foreign-scope controls tested separately | Trusted producer artifact installation, current authority and complete receiving owner |
| E-03 evidence before projection | Existing pending/quarantine and native prerequisite tests retained; new fixed full/persistence gates PASS | Actual ten-document transaction, consent recheck, identity/Claim/projection stages and COMPLETE |
| E-04/E-05 and downstream campaign | Reviewed foundations and prior requirement delta preserved | Mapping owner, remaining source-bound lifecycle, E-06/E-07 connection, E-08–E-17 implementation/acceptance |

All ten original source files and the fixed implementation's 118 consumer
manifest hashes were verified. The later fixture integration regenerates 122
identities. Original source bytes/baseline hashes, canonical task statuses,
`HOMEWALK_HANDOFF.json` at `178ad3e`, and main's `6bffec7` delivery remain unchanged.
No whole task or cross-repository acceptance is inferred from these checks.
