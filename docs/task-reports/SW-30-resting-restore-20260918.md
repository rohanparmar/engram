# SW-30 resting-cut restore transition

This is the user-assigned bounded successor to the original-host seal and
replacement-host read-only recheck. SW-30 and `INTERFACES.md` §8 require mutually
consistent state, new boot/fences, unchanged finalized effects and refusal behind
accepted outcomes. Their complete carrying/service acceptance remains open. The
canonical task graph does not mark SW-30 or its campaign dependencies complete;
the explicit bounded assignment authorizes this slice only.

The additive draft48 contract separates the immutable original cut from the
fresh authenticated replacement transport. `SimulationRestoreBinding` binds the
original frozen cut and complete latest-report set, private seal SHA, current
canonical watermark, unchanged scope/configuration/profile/source identities,
one new coordinator generation, and one exact replacement Cedar policy epoch/digest.
It never changes old Configured, Requested, report or Outcome bytes. This is an
unreleased private operator contract, with no model/HTTP tool or LIVE approval.

## State table

| Durable state                                  | Operation           | Required checks and result                                                                                                                                                                                                                                                                                                                                                            |
| ---------------------------------------------- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Original seal; replacement host frozen         | Canonical BEGIN     | Current operator/source admission, exact seal watermark and latest reports, original profile/current boot, exact successor generation and policy epoch; no pending/released unresolved effect, Held/CarrierSupported/Unresolved custody. Retain binding, advance coordinator fence, preserve all task/resource reservations, block fresh requests and dispatch.                       |
| Canonical BEGIN; native frozen                 | Native PREPARE      | Authenticated operator on the exact distinct replacement transport; original frozen cut/config/report set/clock and old authority generation/epoch must match. No held cargo, active controller, charging/service job or unresolved native execution. Retain binding durably; stay frozen.                                                                                            |
| Canonical BEGIN; native prepared               | Canonical COMMIT    | Current operator and retained binding, exact authenticated PREPARE receipt with dispatch blocked, unchanged canonical history except this transition, current source/manifests, and independently validated replacement policy matching the retained digest. Atomically append COMMIT and install the new boot/Cedar policy, while keeping canonical fresh requests/dispatch blocked. |
| Canonical COMMIT; native prepared              | Native ACTIVATE     | Authenticated operator supplies the exact binding and original admitted signed COMMIT Event identity/digest. Retain activation durably before opening fresh grants; install only new boot/generation and preserve the original native authority epoch. Never renew old timestamps or reuse old grants.                                                                                |
| Canonical COMMIT; native activated             | Canonical Activated | Admit the exact authenticated native ACTIVATE receipt, including original COMMIT Event identity/digest, then open fresh canonical requests/dispatch. This creates no second generation or policy epoch. A crash before this Event leaves the owner blocked; exact ACTIVATE retry recovers its receipt.                                                                                |
| Any retained phase                             | Exact retry         | Return retained current phase without a second epoch, generation or physical effect. PREPARE after ACTIVATE returns the retained ACTIVATE state; it never reasserts frozen. A changed payload, transition or ACTIVATE commit identity conflicts.                                                                                                                                      |
| Lost reply or API/DB restart; same native host | Resume/recheck      | Stay frozen or dispatch blocked until the exact missing phase is proven. No timeout rollback or alternate transition identity repairs a partial transition.                                                                                                                                                                                                                           |
| Another native crash during transition         | Refuse              | Its next process has a different boot. The pending transition cannot be rebound or completed automatically; remain blocked. A separately authorized successor protocol is outside this version.                                                                                                                                                                                       |

The native host trusts its already authenticated operator to attest the canonical
COMMIT; an Event digest is not treated as a signature or standalone authority.
The coordinator must retrieve and validate the exact admitted Event before
sending ACTIVATE. No new verifier, independent authority store or policy writer
is introduced. Existing mission Event admission, generation, policy validation,
leases, reservation/fence checks and private native journal remain the owners.

The binding's expected/next policy epochs refer only to `SimulationCedarPolicy`.
Its separate `authority_epoch` is the unchanged original profile authority epoch
and native `GatewayInitialize.policy_epoch`. Advancing the Cedar bundle never
silently changes native authority epoch. Both the owner and native journal must
check this distinction; new boot and coordinator generation invalidate old
grants.

PREPARE must durably retain its identity before any switch from the restored
read-only journal to the writable native journal. The switch may not change old
report/Event bytes. Lost-response retries and real new-process crashes are
separate qualification cases; this version never reuses a dead process boot.

Historical executions keep their original boot lineage. New requests use only
the committed active boot; historical retries/reports/observations still use the
boot recorded in each original request. Old leases refuse after activation.
The first version refuses active/held/service adoption, and a same-volume DB
reopen is not a canonical database backup or arbitrary backup restoration.

## Planned validation and current boundary

The seams are the authenticated private protobuf operation and the current
`MissionStore` owner. Planned actual proof performs a verified resting effect,
seals it, stops/reopens the native host and owned DB volume, transitions the
replacement host, then verifies a fresh bounded effect. Original execution keys,
reports and Outcomes must remain exact. Failure cases include every durable
phase boundary (including a concurrent request between COMMIT and Activated),
changed binding/commit, stale DB or source, wrong boot/config or
policy, old grants/actors, nonoperator and active/held/service cuts. Legacy
registries and source bytes retain their prior meaning.

This checkpoint initially defines the shared wire and state table only. Native
prepare/activation, canonical history/boot-lineage enforcement, clean actual
qualification, independent review and combined root gates are pending. No
restored dispatch, physical continuation or complete SW-30 acceptance is claimed.

The shared source is based on merged `29981623`, including the reviewed
generation-policy and goal-preserving native startup changes. All four language
bindings were regenerated with the pinned generators; draft descriptor48 is
append-only and unreleased. The full proto gate passed against exact299, including
compatibility, generation idempotence and negative controls. The Python-authored
public restore reply reproduced Rust's numeric-tag ordering failure before the
small encoding change; restore, original freeze and original generation replies
all pass afterward. The binding fixture separately retains original/replacement
boot identities. Initial RED/GREEN used the earlier reviewed530 source base;
the final299-base three-case GREEN and root formatter also pass. Development
receipts and clean frozen-source repetition follow in a separate evidence update.

Clean `a18601d0` repeats the three encoding tests and complete proto gate
successfully, with no generated drift. Strict inspector Clippy also passes on
the same production bytes. Eighteen complete scanned raw/gzip log pairs and all
15 frozen source pins are retained in
`tests/swarm/restart_full/evidence/resting-restore-wire/receipt.json`. The source
tree was clean before/after the clean repeat. Root lint/test are pending the
combined implementation; these wire checks establish no native or canonical
restore activation.

## Canonical owner implementation checkpoint

The owner now admits BEGIN, COMMIT and Activated through the existing signed
mission Event transaction. BEGIN advances the existing coordinator fence and
preserves reservations. COMMIT validates the exact prepared receipt and new
Cedar bundle, changes the admitted current boot without rewriting the original
profile, and keeps dispatch blocked until the exact activation receipt arrives.
Every new canonical append and history replay enforce that phase barrier.
Historical reports and observations bind to each original command's lease boot;
new commands bind to the admitted active boot. Ambient observations use fresh
history, and execution observations use their admitted original request. No
process-local authority cache or parallel boot table is introduced.

The public owner seam has observed owned-database RED/GREEN for missing BEGIN
and COMMIT behavior, an intervening supervisor mutation, new-boot report and
observation admission, and verification lineage. An independently signed,
schema-valid interleaved history Event also reproduced a replay gap; the fixed
reducer refuses it without rewriting any original Event. Expanded checks cover
changed bindings, current source/profile/epochs, stale actors, changed prepare
and activation receipts, exact retries after later coordinator replacement,
old-boot requests/evidence, and refusal behind UNKNOWN. Synthetic unavailable
sensor data remains UNKNOWN; this is not physical effect evidence. Initial
fixture-clock, missing test argument and Clippy failures are retained separately.

This checkpoint is canonical owner/component work. Actual native kill/reopen,
verified resting effect followed by a verified new-boot effect, mixed-boot
resealing, coordinator integration, clean-source repetition and combined root
gates remain pending. Held/service adoption, complete database restoration,
new LIVE authority and full SW-30 acceptance are not claimed.

The final development owner run passes both cases in 1.40 seconds. The Hub
library passes 160 tests with 22 existing explicit ignores in 0.47 seconds;
its initial missing legacy test-call argument failure is retained. Strict
Clippy passes in 4.80 seconds before that test-only call adjustment, and root
`just fmt` passes afterward. Development logs, original owner Events and
available before/after source snapshots are losslessly retained at
`tests/swarm/restart_full/evidence/resting-owner-development/receipt.json`.
These runs used uncommitted development source; exact final source hashes are
recorded and clean repetition remains separate. Root lint/test will run on the
coordinated integrated source, rather than being inferred from these checks.

## Clean owner component repeat

Exact clean `4ea8aecdca61be6fb603f0958a05debb94af2254` repeated both
owned-DB cases successfully: 2 passed in 1.87s (11.705s Cargo command).
Strict Hub Clippy also passed in 36.35s. All 88 selected before/after source
pins equal their exact Git blobs; clean HEAD/status and 129 lossless stored/raw
artifact pairs, including original admitted Events and owned cleanup, are in
`tests/swarm/restart_full/evidence/resting-owner-clean/receipt.json`.
The scan found no provider/GitHub/private-key marker; database test credentials
and fixture source seeds remain explicitly synthetic. Both independent source
review axes closed. These are owner component checks with a synthetic cut and
UNKNOWN sensor evidence. Actual native activation, a newly verified effect,
mixed-boot reseal, and combined root lint/test remain separate pending work.
