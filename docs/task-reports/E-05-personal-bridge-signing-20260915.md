# E-05: Public signing of the personal BRIDGE assertion

Status: public signing and installed receiver/SDK verified at
`ff46e3f015d29c3f0b982863bb9328a39cad0168`; final local full-suite result and
hosted prerequisite repair are recorded below. Branch
`task/E-05-personal-bridge-signing-20260915`, base
`ad0a7c506c3a9aa3823aba8326e9c5b9f87620e2` (PR246).
The user-assigned producer-to-memory objective authorizes this bounded repair
while canonical M1-001/M1-002 and their task-graph dependencies remain TODO.
Existing personal-profile approval and receiver authority requirements apply.

Homewalk's [published reproducer](https://github.com/rohanparmar/Homewalk/tree/166d912e2bc3ef60a395abbd93481ec247bc7108/reports/engram-personal-sdk/signing-reproducer-20260915)
decodes the supported personal assertion but gets `UNREGISTERED_SCHEMA` from
the installed public Event signer. The exact personal registration already
exists in `config/schema-registry/homewalk-personal-source-verification-v1-validator.json`
and the Rust receiver. The Python bundled allowlist omitted that triple.

The repair connects only that exact tuple to the existing closed
`decode_personal_source_verification`. Invalid payloads become value-free
`INVALID_PERSONAL_SOURCE_VERIFICATION`; unregistered triples remain rejected.
Canonical wire, hashing, key validity, signatures and outer Event checks remain
unchanged. There is no new protocol, encoder, policy, migration, generated file,
key enrollment or dependency. The shared public contract,
`specs/homewalk-demo/v1/native-import-client.md`,
records the tuple, supported signing call and independent receiver prerequisites.

Personal configured-receiver fixtures now construct an unsigned generated Event
and use a fresh isolated installed Python SDK for admission, signing and
verification. Exact unsigned outer content and payload are compared after
removing integrity fields. The existing explicitly provisioned synthetic BRIDGE
key signs; the real receiver authenticates its current policy and capability.
The shared unsigned fixture builder also serves existing Rust signing fixtures.

## Development evidence before the final code pin

The [51-file narrow archive](../campaigns/persistent-memory/evidence/personal-bridge-signing-narrow-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/personal-bridge-signing-narrow-20260915.manifest.json)
retain exact commands, terminal receipts, logs, source patch/new files, peer
reproducer and cleanup checks. Every member was reopened and byte-compared.
Archive SHA256 `195ec8f9e08811689af4bfc6c90e35541d08b8c0e47f30cc3bbfba6d7e162d9e`.

- The new public signing test fails with `UNREGISTERED_SCHEMA` before the repair
  and passes afterward. Five tests cover exact signing/content retention,
  unregistered triples, mixed profiles, participant roles, authentication,
  malformed/unknown/duplicate payload wire and preserved outer checks.
- All fifteen personal Python cases pass in 7.110 seconds; log SHA256
  `4432774bd65f43b732ec664467a717afb5d1b867cb4fee438d88ec5f789ab05a`.
- The actual configured receiver, installed signer/client, original personal
  export, HUMAN teaching, database outage/restart and current read revocations
  pass in 107.409 seconds. Log SHA256
  `f49027336eec0134e9a9b243e6ae20c9d5bc9b136ff0f9a741925e165811fd44`.
  PostgreSQL postmaster time changed, connections were refused during outage,
  and cluster 7685568345116287009/database OID 23490 remained unchanged without
  reseeding. Fresh teaching/evidence reads succeeded; revoked reads returned 403
  with no protected output, evidence artifact or canonical-row mutation.
- The exact old b92435fd wheel was rebuilt with SHA256
  `fd44c17ee8a67ce5d9666ae9d2a634a93dc57c0fd59b5cd3bb1db4ccc62ad2d4`.
  The unedited Homewalk reproducer against that installed wheel and a clean
  b92435fd source-only checkout exits1; stdout matches its published SHA256
  `80517e085c2e2f68cdab6f6de9b577008bf7b723d73762033adaea2a610ad2a4`.
  A first local wrapper attempt stopped before reproduction because it compared
  `/tmp` with resolved `/private/tmp`; fixing only that wrapper path check
  permits the unchanged reproduction. Both wrapper attempts are retained.
- Root formatting passes in 4.506 seconds and manifest generation in 0.101.
  Final root lint/test, both independent reviews and clean successor package
  reproduction remain required at this checkpoint.

The restart harness removed its exact owned container and named volume.
Independent Docker reads confirmed both absent without fallback deletion.
One temporary source-only b92435fd checkout and isolated interpreter support the
unchanged peer reproduction; remove them after successor verification. They do
not contain a separate build cache or database. Existing capture originals and
unrelated Docker resources remain outside this cleanup.

The previous clean ad0a7c50 full gate was deliberately superseded after 286.003
seconds (exit143) to address this actual blocker before another long root run.
Its terminal receipt is retained separately; it did not pass or create a test
database. Clean ad0a7c50 lint had passed in 555.363 seconds. Final combined root
validation belongs at the successor code pin.

This proves a public signing/receiver path with original producer material and
synthetic local actors. It does not establish Homewalk-owned joint acceptance,
empirical qualification or a real participant teaching. The supported producer
pair remains 3def75f/29ffae6. The current b830c82 target supersedes 92632ec and remains separately
unsupported by this signing-only pin; clock/frame/quality and model reports remain unavailable. HUMAN
testimony stays PROPOSED and distinguishable from qualified observation.

## Review follow-up at ff46e3f0

At d48e8473, Standards reports one P2 resource-preflight omission and no
heuristic findings; Spec reports zero findings. The Python signer initially
reused the closed decoder, which checked field semantics after typed allocation.
The registered Rust validator also requires descriptor field/packed-item
preflight before that allocation. A decoder sentinel at the public admission
boundary reproduces the missing order: 4,097 fields reach the typed parser.

The personal decoder now reuses the existing wire scanner, with only its closed
descriptor paths and packed-enum item counting added. All old roots remain
unchanged. The personal descriptor is acyclic with at most three message levels;
the shared scanner's existing eight-level guard remains within the registered
32-level ceiling. Nested occurrences and packed items share one 4,096 budget.
Seven signing tests pass, including independent at-limit/over-limit wires and
malformed nested/packed input refused before typed payload allocation.
All 224 Homewalk Python cases pass in 94.600 seconds and all 18 canonical crypto
cases pass in 0.162 seconds, including frozen Rust aggregate conformance.

Clean d48e8473 root lint failed in 31.134 seconds on a strict MkDocs link outside
the documentation tree. The report now names that shared source path directly.
The unchanged peer reproducer passes with the clean d48e8473 installed SDK in
0.067 seconds, but the reviewed resource repair requires a successor package
pin. The temporary b92435fd checkout and interpreter have been removed; readback
shows only the active Engram worktree. The 44-file
[follow-up archive](../campaigns/persistent-memory/evidence/personal-bridge-signing-preflight-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/personal-bridge-signing-preflight-20260915.manifest.json)
retain both review axes, all follow-up terminal receipts, exact source delta,
package/reproducer evidence, cleanup and the deliberately superseded ad0 full
receipt. All members were reopened and byte-compared; archive SHA256
`dfe8981f45478e19de90ec81f88ab189cacf43307fbadcceb58dbae1f33995c9`.
Final clean root checks, review follow-up and successor publication remain open.


## Final code-pin evidence and remaining delivery checks

The development checkpoints above preserve their contemporaneous failures and
pending work. Current runtime/SDK pin is
`ff46e3f015d29c3f0b982863bb9328a39cad0168`. Standards closed the original P2;
Standards and Spec have zero remaining findings against the aggregate code and
resource-preflight repair. These reviews do not establish joint acceptance.

| Check | Observed result |
| --- | --- |
| Final change formatting | PASS, 4.661 s before the ff46 commit; unchanged working source before/after |
| Clean ff46 root lint | PASS, 576.792 s, log SHA256 `8b83ce794eb9a4c248aac51da04a6c43132b0f2acb5f228dd3fe5d89b07f24af` |
| Clean ff46 full root test | PASS, 9,533.650 s, log SHA256 `54bcbad33a4b8715c798626775b5d4e610aa72ed77843aaed846e4f4961aa67b` |
| Clean ff46 package source, wheel RECORD and sdist | PASS, all 65 canonical sources and 61 runtime files verified |
| Unchanged Homewalk reproducer with clean installed ff46 SDK | PASS, 0.075 s; stdout SHA256 `26de1ad1ed6a06b6a5972e198184c5a4ec9de160c304135a0183652466340fff` |
| Original 3def producer material, installed public signer/client, configured receiver and PostgreSQL restart | PASS, 98.500 s; log SHA256 `17eaf4a40865227260c24f9705433c846718c5b949f0368acfcc674099cb210c` |
| Explicit original personal material tests, using four binaries compiled by the frozen ff46 full run | PASS, 10 tests, zero ignored, 40.740 s; log SHA256 `2fd8fc705174d02d84ff21df662b8556d8d71a1fa5f652d4280dbbf1a5afe8ff` |

The restart retained cluster `7685573091426156571` and database OID `23490`;
postmaster time changed from 01:48:50 to 01:50:07 UTC, with an observed connection
refusal during outage. Fresh teaching/evidence reads recovered without reseeding.
Current revocations still denied reads. The explicit test identity and assertions
are synthetic; original producer export bytes were not relabeled.

| Private SDK artifact | SHA256 |
| --- | --- |
| Wheel | `cf6ff7d516af87634511ccc4d954da40e11c8b24211c3d9849e36bfd0bb9cecd` |
| Sdist | `927a688011927a99aae8266168198a5ff5d86e7c3e3b286d38d31fcbb6db5b6a` |
| Embedded provenance | `ea1dfcd399c8997c040d76f5c1751143f1ae76c3412580f3f457cbaff533b71e` |

The [61-member final archive](../campaigns/persistent-memory/evidence/personal-bridge-signing-final-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/personal-bridge-signing-final-20260915.manifest.json)
retain exact receipts, logs, binary/package identities, both review axes, hosted
failures, cache reproduction and independent cleanup. Every member was reopened
and byte-compared. Existing high-confidence secret rules passed on member text
before compression. Archive SHA256
`44d982971ebda5468395a306be97797f1f6d60a42858321ec1c98f181df21169`.

The ten explicit original-material cases are a separate invocation: the normal
all-targets pass marks them ignored. Their exact binary hashes and commands are
retained; they verify original document/receipt preimages, whole-package and
MCAP bindings, resource limits, authentication/profile refusal and resealed
counterexamples. This read-only run created no Docker resources or worktree.
The optional `PersistentProfileTests.test_real_services_restart_without_replacing_owned_state`
fixture-demo check remains skipped in the full command because
`ENGRAM_PERSISTENT_DEMO_INTEGRATION` was unset. The separately executed personal
configured-receiver database restart above is its own evidence class.

The full archive also inventories opt-in Cargo declarations. All 137 native
mapping cases included under Inspector map to the canonical Hub cases that
passed earlier in the same log; their Inspector aliases were not rerun. Six
other optional probes were not selected: the external pinned-example manifest
case, configured Rerun CLI projection, and four legacy/lock-interleaving
projection probes. Their exact names are retained in `full-opt-in-inventory.json`;
they are not reported as passed. The normal cross-language and 256-case property
gates completed successfully.

The full gate's 51 observed test containers and their 51 volumes were all
independently absent after database cases completed. Two older inactive Engram
harness containers and their anonymous volumes were also removed by exact ID.
Only the active Git worktree remains. Cleanup did not remove unattributed Docker
volumes or original capture evidence.

Hosted checks at ff46 are separate: the quality, migration, protobuf and language
jobs passed, while golden conformance failed linking with signal 7 alongside a
19 MB free-space warning, and locked-toolchain failed its fresh offline SDK
installation because Simple-index dependency metadata was unavailable. Both
original job logs are retained. A disposable macOS cache reproduces successful
frozen sync followed by the offline install failure; hash-required prefetch of
the five existing locked runtime dependencies makes that same wheel install and
import successfully. Both temporary environments and the cache were removed.
The [CI prerequisite repair](E-05-ci-prerequisites-20260915.md) applies only to
the two failing workflows. Hosted capacity and complete repaired Linux jobs
remain unverified until their own terminal results.

Homewalk's b924-based public Rust source-only journey remains independent of
these Engram tests: no HUMAN assertion or memory was created there. The next
targeted pairing is explicitly b830c82 with publication 6ee6017; its additive
receiver is a separate change. Homewalk-owned HUMAN teaching, joint LOOP-A/B,
phone capture, measured clock/frame/quality and model qualification remain open.
The user reports no measured qualification reports available. HUMAN testimony
continues to be PROPOSED and cannot supply qualified current physical location.
