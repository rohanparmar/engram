# Integrated product status addendum — 10 September 2026

Status at delivered main `52cd5e4`; **additive planning audit, not an acceptance
record**. Original README/current-state-audit and timelines remain
unchanged. Compared their delivered baseline
`8488338cd957e4026722558edaf4d3eb5f3de21a` with delivered main
`52cd5e47d1199133f56444306c6323c9a3984121`. Findings below come from that exact
Git tree and retained reports, not new runtime execution. Fresh GitHub reads
identify the three separate open draft heads below; statuses may change later.

## What has moved from candidate to delivered software

The original plan put reconciliation of `a7d5353` first. That integration hurdle
has been delivered: recovered baseline `6c407c7` records unchanged clean fmt,
lint, full-test and seven-case persistence passes. PR #183 merged that baseline;
subsequent reviewed stacks reached `4481d7f`, followed by measured explanations
and source-census deliveries through `52cd5e4`. These are meaningful software and
evidence advances, not completion of the captured-memory/native product.

| Original planning gap | Delivered change and exact evidence | Acceptance boundary still open |
|---|---|---|
| Large unmerged native receiving/mapping/Claim candidate | Recovered baseline delivers signed native mapping and proposed-Claim integration, HUMAN source separation, current controller/consent guards and cold-owner reconstruction. [Recovered baseline report](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/docs/task-reports/recovered-baseline-6c407c7-delivery-20260910.md) retains full-test 5,212.488 s and persistence 134.226 s receipts. | Proposed Claims are not positively qualified Beliefs; cold owner reconstruction is not every real producer/process restart scenario. REVIEW_PENDING and incomplete campaign acceptance remain explicit. |
| No reusable current native identity explanation | Existing Hub `qualify_native_reviews` now reopens exact evidence and reports canonical NEW/active SAME identity, with reversal/current-owner/visibility checks and no canonical repair. [E05 report](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/docs/task-reports/E-05-current-native-identity-report.md); owner `services/hub/src/homewalk/admission/native/qualification.rs:30`. | This is a local report, not physical action permission or complete all-slot/entity-valued qualification. Its new Inspector consumption is PR #200, not delivered in this tree. |
| World diff could span snapshots; Inspector not paired with current read authorization | `read_world_memory_diff` now reads both exact cuts through one canonical RR snapshot. Actual Inspector consumes current/history/diff under installed complete scope and MemoryRead subject, reopens sources and buffers until current checks succeed. [Atomic diff](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/docs/task-reports/E-07-atomic-world-diff-20260910.md), [consuming Inspector report](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/docs/task-reports/E-07-inspector-current-world-read-20260910.md). Source owners: `services/projection-engine/src/rebuild_postgres/world_read.rs:292`, `services/hub/src/homewalk/admission/current_read.rs:89`, `services/inspector-api/src/inspector/world.rs:338`. | Internal consumer and bounded material accounting are not complete public WorldRead wire compatibility, truthful source ages/uncertainty/independent roots or E08 action-time compilation. |
| Retained native measurements did not reach the consuming explanation | Delivered PR #197 adds exact measurement artifact/source coordinates and receiver evaluation to Inspector native explanations, including unknown uncertainty and real consent interleaving coverage. [Measured report](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/docs/task-reports/E-07-native-measured-read-20260910.md); `services/hub/src/homewalk/admission/native/read.rs:83`. | Missing Beliefs remain missing; no qualified native projection or public observation DTO is fabricated. Exact geometry checks against signed inputs are not empirical model/device qualification. |
| Full pinned source census not started | Additive exact source review now covers 211 of 2,513 pinned DimOS files; 2,302 remain. [Vendor review](https://github.com/rohanparmar/engram/blob/52cd5e47d1199133f56444306c6323c9a3984121/docs/task-reports/NP-GOV-01-vendor-review-20260910.md) closes over earlier archives. | Source-reading plans are not implemented native parity, runtime tests or license approval. NP-GOV-01 remains incomplete. |

Reviewed OTel provenance/use bounds and Hyper 1.11.1, Cryptography 50.0.1 and
UUID 1.26.0 updates are also delivered; their exact reports remain under
`docs/task-reports/M0-011-*`. They improve dependency/provenance foundations
without marking full M0-011 or native supply-chain acceptance DONE.

## Exact gate accounting must remain visible

Later delivered Inspector source `f27579d` records full fixed-source gates and
persistence. Measured source `cf01b975` has a different, explicitly documented
outcome: fmt/lint/persistence passed, but the full `just test` command **FAILED**
at its final property report lookup after a stale shared-cache executable wrote
to its compiled-in old worktree. The successful prefix plus corrected/repeated
property tail forms independently reviewed **aggregate coverage**, not a
successful single full-test invocation. The original failure, reproduction,
cache-only correction, mistyped recipe, recovered reports and source/environment
receipts remain in its 215-member archive. Do not mix different revisions into
one certificate or claim the earlier unrelated `0d88` Pause failure was fixed.

## Separate unmerged work at audit time

None of these exact heads is an ancestor of delivered `52cd5e4`:

- [PR #200](https://github.com/rohanparmar/engram/pull/200), OPEN/Draft,
  `9015b7863a69647e6265bc51e3538109b4f9c29a`: Inspector consumption of current
  native identity without a MeasurementProfile dependency, including real
  reversal at historical cuts and unavailable-declaration refusal. Focused
  evidence/source reviews exist; final candidate delivery gates are separate.
- [PR #201](https://github.com/rohanparmar/engram/pull/201), OPEN/Draft,
  `5ab0dfb06be27631e35098961496e29d66fae982`: proposed observation lineage and
  explicit unknown uncertainty. This is an unaccepted design, not implemented
  independence, a new accepted digest meaning, or released public compatibility.
- [PR #202](https://github.com/rohanparmar/engram/pull/202), OPEN/Draft,
  `ebaf10bce364d78750faba11877f7ed2bff6a382`: crc32fast 1.5.1 exact pins and
  root/fuzz lock closure; local ARM MCAP (17) / native-archive (7) tests passed.
  Full delivery gates and absent x86 coverage remain separate. The exact pinned
  Rust source correction supersedes the earlier unconditional source hold.

## Remaining meaningful product gates

The first continuous real-input chain is still incomplete: captured original →
source-qualified observation/proposal → reviewed identity → validated canonical
memory → truthful public scoped history/explanation → fresh bounded task context
→ authorized simulated recovery → independently observed Outcome/correction.
Delivered internal seams substantially reduce that work but do not replace it.

Remaining obligations include positive native Claim/Belief qualification,
complete relevant identity/value/PLACE/correction coverage, authoritative original
lineage versus empirical independence, truthful unknown clock uncertainty and
public response budgets/versioning, E08 USE/INSPECT/ASK/ABSTAIN behavior, and
real Homewalk/Swift producer-consumer compatibility across restart. The other
laptop's unavailability postpones those actual-input checks, not their acceptance
criteria. Local canonical fixture implementation can continue independently.

Native scope still needs full census closure and explicit architecture decisions
(the native-runtime RFC remains Draft/Pending), plus implemented/qualified runtime,
streams/SDKs, recording, perception/maps, control leases/stale-command guards,
simulation and hardware profiles. Habitat/Homewalk and MuJoCo remain distinct
qualification tracks. No delivered census report activates robotics or grants
physical dispatch/model/policy/retention permission.

Integration has advanced: the large initial candidate is delivered, and current
identity reporting, atomic world reads, authorized Inspector consumption and
measured explanations now have concrete local evidence. This removes part of
the original integration risk, while public qualified-memory acceptance and
native runtime implementation remain substantial work.

The original calendar remains a preliminary planning hypothesis. Hardware/input
availability and required approval dates are unresolved. Reforecast only from
measured integration throughput, remaining vertical acceptance work, source/device
access and staffing. Neither source-census coverage nor task counts establish a
meaningful implementation percentage. This dated addendum preserves the original
baseline audit and timeline as historical planning records.
