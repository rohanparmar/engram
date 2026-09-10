# Engram: integrated product and delivery plan

**New planning package — 10 September 2026.** All content is proposed. No implementation, product test, deployment or prior-file modification is part of this work.

## Read these first

1. [Product specification](PRODUCT_SPEC.md): the complete integrated product, current baseline, source authority, proposed decisions, architecture, functional requirements, contracts, release gates and evidence requirements.
2. [Delivery plan and timeline](DELIVERY_PLAN.md): staffing assumptions, cumulative milestone ranges, first four weeks, 29 planning packages, dependency corrections, four-agent execution plan and external qualification work.

Supporting traceability:

- [Current implementation audit](current-state-audit.md): delivered main versus unmerged candidate, exact historical checks, reusable foundations and unfinished integration.
- [Previous build-out crosswalk](prior-buildout-crosswalk.md): all 172 canonical tasks, 57 requirements, 52 Homewalk campaign tasks/304 clauses and A01–A20 retained.
- [Native requirements analysis](native-requirements-analysis.md): the complete 55-file bundle, all 206 capabilities, 225 tasks, 312 registry obligations, 57 seed scenarios, 12 schemas, 25 HTTP operations and 21 hardware families.
- [Source inventory](SOURCE_INVENTORY.md): exact source locations/hashes, validation boundary and reading coverage.
- [Independent planning review](planning-review.md): review findings, corrections and remaining planning limits.

## What the new specification changes

Engram's memory product remains independently useful. The native layer adds an Engram-owned robotics application platform: supervision, typed streams and language SDKs, recording, models/perception/maps, control and skills, navigation/manipulation, physics, operator/teleoperation, data collection and fleet operation. It must run without a required DimOS runtime or hosted service.

This is a major scope expansion, not a shortcut that finishes the earlier memory campaign. Existing evidence/identity/Claim/Belief/authorization/Outcome work should be reused. Real-input memory qualification and the later Homewalk recovery product still have to be completed.

The main architectural proposals needing explicit resolution are optional native platform versus the original locked substrate scope, shared Homewalk/native ownership, separate Habitat and MuJoCo reference tracks, canonical EMP/NATS versus a new live-stream plane, and bounded local control leases under existing current-authority semantics. The new documents state proposed resolutions; they do not silently approve them.

## Where the plan starts

Local main is `8488338`. The last delivered clean full-gate implementation is `3efe969`; native import on main ends at `REVIEW_PENDING`. Candidate `a7d5353` contains substantial later startup/mapping/proposed-Claim/guard work, but its final combined delivery gates remain open. The new plan credits that work as a candidate and puts its review/integration closure first.

The previous approximate 40% estimate does not describe the expanded product. The plan uses separately measurable software, scenario, parity, hardware and release gates rather than presenting heterogeneous task counts as an implementation percentage.

## Planning timeline

Baseline assumption: one full-time accountable engineer/integrator plus four concurrent agents and scheduled external Homewalk/robotics/operator support. T0 is a future authorized start, not an automatic commitment. These are new planning judgments; the supplied native task durations are unestimated.

| Outcome | Cumulative range from T0 |
|---|---|
| Reconciled delivered baseline, census and boundary decisions | 2–4 weeks |
| Real captured teaching becomes durable, explainable memory | 6–12 weeks |
| Bounded native mixed-language application with actual physics | 12–22 weeks |
| Complete changed-world/recovery/retention/transfer functional demo | 24–40 weeks |
| First qualified physical-device pilot | 36–60 weeks, device/operator dependent |
| Broad native software coverage | 60–100 weeks; open hardware does not become full parity |
| Full native parity and required profile evidence | 78–156+ weeks; low confidence until census and access are resolved |

The delivery plan also gives small-team and staffed-team scenarios, and a separate noncommittal horizon for the original learned-model/partner program. Full robotics breadth and successful research outcomes cannot be promised by adding coding agents. R0 and two measured integration cycles are the points to replace these preliminary ranges with a more grounded forecast.

## Preservation and limitations

This package is additive. Original specifications, task graph statuses, source bundle bytes, accepted policies, migrations, generated contracts and historical reports remain unchanged. No source code, dependency configuration or runtime settings were edited. No commit, push, merge, hardware action or external message was made.

The native bundle was fully read across the analysis team. Its manifest's 54 content hashes were checked against the 55-file directory, with no mismatch or unlisted file. This verifies supplied bytes, not full pinned upstream source coverage or product behavior. The old canonical program was reconciled through all requirements/task identities, full campaign clauses and relevant source-of-truth sections; this is not a claim that every line of the large original product prose and every task implementation block received a new exhaustive review.

The full upstream census, fresh product/runtime tests, actual Homewalk consumer execution, device/model/scene/physics/hardware qualification and deployment evidence remain future work where not already documented at an exact historical checkpoint. The independent review and final source inventory record precisely what was checked in preparing this plan.
