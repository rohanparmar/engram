# SW-18 responsive owner and full-v10 checkpoint — 2026-09-18

PR #265 merged at `d6bdd32ac3064856a2afb96a2184935e9fcee9be` on
2026-09-17 at 22:00:32 UTC. PR #266 carries the next bounded slice: shorter
mission-owner hold periods, the release fixture and the declared full-v10
departure route. This is an integration checkpoint, not full-demo acceptance.

The user extended the demo sprint by six hours. The original scope remains
28 parts, 34 construction/inspection parents and 96 requirements. Full-v10
has 89 tasks and 743 bindings. No timing, speed, contact, admission, observation,
retry, authorization or cumulative LIVE budget limit changes in this slice.

## Source and review

The accepted swarm source-v1 SW-16/SW-18/SW-21 scope and interface contracts
govern this user-assigned objective. `AGENTS.md`, the core task/spec/contracts
and source-v1 acceptance boundaries remain applicable. Full core or swarm task
completion is not inferred from this checkpoint.

| Bounded source | Standards review | Spec review |
| --- | --- | --- |
| `9f7503a7...defee86d`, owner operation boundaries | No blocking finding; individual transactions and full replay retained | No blocking finding; complete operations release the owner without granting authority or weakening admission |
| `154016bd...cc6917be`, immutable v10 departure | No blocking finding; 12 archived payload identities checked | No blocking finding; original scope and limits retained; route qualification remains separate |
| `637662fa...9f7503a7`, release runner | No blocking finding; selected artifact matches build mode | No blocking finding; same fixture, key reconciliation, export and cleanup; existing service default retained |

The reviewers were independent of each change's author. Root integrated these
as `c97f9272`, `79621b75` and `c8ba0fe5`; evidence-only follow-ups retain the
original pins. Ordinary JSON formatting at `fde91858` was checked by parsed
value equality. Runtime source was frozen for qualification; later documentation
and archive additions do not relabel that source pin.

## Actual outcomes

- Full-v10 battery exchange: PASS, 176.883 fixture seconds, canonical VERIFIED,
  125 observation references and the same Outcome on the original retry.
  Headed browser startup: PASS, 81 poses, 98,684 Gaussian primitives, five active
  and two parked robots. See the [service/browser report](SW-21-full-v10-service-browser-20260918.md).
- Fresh original-start native v10 completed both rack bases and all eight
  southern departure stages in one unchanged World. Third placement was still
  running at this snapshot; no complete-route or canonical-parent claim follows.
- Owner-yield canonical v7 reached 15/24 verified stages, then exhausted the
  unchanged exact-key retries before pickup admission. The parent is NOT_VERIFIED.
- Integrated v10 at clean `fde9185881106a773862838d334d29d1e62ba758` reached
  8/24 verified navigation stages, then exhausted the unchanged retries with
  HTTP_UNAVAILABLE. The unittest failed in 363.530 seconds; the owned wrapper
  finished in 371.400143792 seconds. All database cleanup steps passed.

The latter used release binary SHA-256
`7608166e530774a4a63f561217608a886fdca3abf0a00925cfbf04487963f480`,
with Rust/Cargo/contracts checked identical to the owner fix. Its public packet
is `tests/swarm/full_material/evidence/v10-first-parent/`, with 172 canonical
Events and 1,805 individually hashed payloads. The archive is 773,537 bytes,
SHA-256 `d82754de8d1166d0a7f30e6e50e7a11a1ae8e8f5ef90eb8a1389e36b1d186ce4`.
Private configuration, database state and checkpoint arrays are excluded.

The first wrapper invocation failed before setup because of an incorrect
prebuilt-artifact path; the corrected invocation above is a separate receipt.
No completed stage is promoted to a completed parent. These observed longer
prefix failures motivate a subsequent scheduling correction; that correction
is not part of this recorded result.

## Repository gates

At `fde91858`, `just lint` failed after 35.626 seconds and `just test` failed
after 319.286 seconds on a strict MkDocs link from the v9 report to evidence
outside the documentation tree. The link is now a repository path. A similar
core-task YAML link in the new status report is represented as a repository
path too. No product acceptance condition changed.

Clean `just fmt` at `acfd978e` passed in 7.412 seconds. The corrected full-root
test is running at that source; final lint is pending. Earlier full-root runs
retain the Homewalk `ReceiptMismatch`; there is no full-root PASS. The broader
native run at the preceding frozen source also remains separately pending.

Root reports will append completed gate outcomes. The original failed logs
are retained rather than overwritten. Full-demo canonical LIVE remains 0/3 and
held-out variants 0/5. No new provider call or operative activation occurred;
the approved G1c tuple does not authorize this changed candidate.

## Completed corrected gates

At clean `15c83aa0`, `just fmt` passed in 6.101 seconds and `just lint`
passed in 76.266 seconds, including the secret scan and strict documentation
checks. The subsequent `4c52a472` addition retains the independently frozen
v7 15-stage failure packet and its report; it changes no runtime source.
The corrected full-root run remains pending at `acfd978e`. Exact log bytes and
command receipts are retained in the v10-first-parent gate packet.

## Merge and later completed gates

PR #266 merged its reviewed head `0ff585ff` at
`a9270156e33234e04dbcd81d7c4dea0970433626` on 2026-09-17 at 22:20:46 UTC.
Final clean format passed in 5.587 seconds. All 14 contribution commits had DCO
sign-off; the final secret scan passed. No GitHub checks were listed.

The frozen broad native run at `47add100` finished: **183 tests PASS**,
4,060.198 test seconds / 4,062.329 wrapper seconds. This is its original source
qualification, not automatic full-v10 or later sensor-fix acceptance.

The v9 full-root run at `cdc6d475` finished after 3,194.638 seconds with exit
101 at the same Homewalk `ReceiptMismatch`,
`actual_bounded_artifact_endpoint_and_receipt_count_keep_legacy_ceiling`.
That test binary had six passes, one failure and one ignored test; downstream
root checks were not reached. No unrelated Homewalk source was changed.

The next frozen root run at `acfd978e` failed after 293.591 seconds on the
status report link to the core task YAML. That link was already corrected at
`15c83aa0`, before merge and the passing final lint. A full-root run is now
active at merged `a9270156`; its result remains pending. Exact finished logs
are retained under `tests/swarm/full_material/evidence/post-pr266-gates/`.
