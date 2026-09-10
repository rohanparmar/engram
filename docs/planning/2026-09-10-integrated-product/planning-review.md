# Independent planning review

Date: 10 September 2026. Reviewer: current-state audit/review agent, separate from the author of the product specification and delivery plan.

**Result: no material unresolved document-review finding at the exact two document identities below.** This is a planning review, not approval of a locked decision, a validation of forecast accuracy, or implementation/qualification acceptance. The proposed decisions remain proposed; no task, branch, model, policy, hardware profile or deployment is promoted by this result.

## Reviewed document identities

| Document | Bytes | SHA-256 |
|---|---:|---|
| [PRODUCT_SPEC.md](PRODUCT_SPEC.md) | 49662 | `818a17e4deea70610e019f7e358bfe84f5c0b0042ad3211ed6a01343774d4133` |
| [DELIVERY_PLAN.md](DELIVERY_PLAN.md) | 31983 | `5a6b726b05d6efaf993a98af4478f01740ecdce48a09adfb008ccb63a9a1fcaa` |

Changes to either document after these identities are outside this frozen review unless separately checked and recorded. The source inventory and companion crosswalks remain the traceability index; their existence does not turn inherited requirements into implemented behavior.

## Review scope and method

Read the full new product specification and delivery plan, then reread changed sections after reported corrections. Checked the current-baseline statements against local Git and retained reports already inspected in [current-state-audit.md](current-state-audit.md). Checked authority/ownership/simulation and evaluation statements against the supplied Native `MASTER_SPEC.md`, execution plan and relevant capability definitions, the retained Homewalk implementation specification, original canonical authorization requirements and companion crosswalks. Directly inspected machine dependencies for control, memory, teleoperation, browser/data, agent/fleet and final qualification tasks in the Native task JSONL.

This reviewer authored the current-state audit but did not author or edit PRODUCT_SPEC.md or DELIVERY_PLAN.md. The review independently checks those new documents; it is not independent certification of this reviewer's own audit. The separate previous-program and native-bundle reviewers supplied their source analyses and dependency observations to the coordinator. Their broader reading work is identified in [SOURCE_INVENTORY.md](SOURCE_INVENTORY.md), not falsely represented as an exhaustive reread by this reviewer.

No source code, previous specification, task graph, policy, migration, generated artifact or evidence receipt was modified by this review. No product test suite, database, model, simulator, hardware, upstream census, live service, remote fetch or external acceptance was executed. Reading, hashing and checking planning-document/source references are the only verification operations represented here.

## Findings and observed closure

| Review note | Original concern | Observed correction / disposition |
|---|---|---|
| PR-01: retain original early-milestone acceptance | R6 originally referred to remaining foundation work generically; M1–M7, especially the validator DAG, full compiler and production authorization, could become an unspecified residual bucket. | P25 now names original M0–M7 acceptance and assigns its residuals to source/identity, IO/offline, model, query/compiler, control/authority and release streams. Product R6 explicitly references P25. No completion credit comes solely from native analogues. CLOSED. |
| PR-02: full canonical decision vocabulary | IP-M06 explicitly lists the four campaign/compiler guidance choices, while original FR-AUT-002 has six final authorization outcomes. | Product section 7 expressly retains USE/INSPECT/ASK/IGNORE/ABSTAIN/DENY and distinguishes compiler guidance from the authorization API. The previous-program crosswalk also retains the requirement. CLOSED. |
| PR-03: control/recovery dependency cycle | Full NP-CTRL acceptance requires E-09/E-11/E-12/E-14/E-17, but the first schedule described native control before the full recovery product. | P26 provides explicitly bounded early prerequisite contracts; P10 distinguishes reference implementation from full control acceptance; P13/P14 supply subsequent actual simulation/recovery evidence. Section 4.3 says R2 cannot mark original NP-CTRL tasks DONE while E criteria remain partial. Strict whole-task execution requires moving R2 later and reforecasting. CLOSED as a proposed decomposition, not as implementation authority. |
| PR-04: browser/data/teleop and fleet/agent ordering | Coarse packages obscured TEL-01 before WEB-01/DATA-01 and AG-01 before FLEET-01. | P27 names early keyboard/joystick/deadman work and P28 names early agent-session work. P15/P17/P18 reference those prerequisites. P28 explicitly includes MEM-01, MODEL-01 and reference CTRL-01 dependencies, matching source NP-AG-01. Exact source acceptance dependencies remain binding. CLOSED. |
| PR-05: seed scenarios are insufficient for full parity | Passing all 57 supplied scenarios could be misread as coverage of 206 capabilities or every device/deployment. | Product section 8.2 gives the actual seed evidence-class distribution and its coverage limit; plan P21 and section 7.2 require missing positives/negatives, recipe/profile tests and deployment evidence. HW-90 remains mandatory for full final qualification. CLOSED. |
| PR-06: unsupported funding implication | P25 was described as a funded/scheduled stream despite unresolved staffing/funding and planning-only authorization. | Wording now says it is a planned acceptance stream that must receive explicit implementation capacity. No funding or staffing commitment is asserted. CLOSED. |
| PR-07: make early R2 reviewable | A generic bounded G2/G3 label did not itself identify which useful positive and negative evidence the reference application must produce. | Plan section 4.4 freezes a named application/profile/artifact/mode set, actual mixed-language execution and physics, clause-level P26 receipts, applicable source/control/simulation/revocation scenarios and missing positive authorization/effect checks. Broader cases stay pending for R5; expanding the reference requires reforecasting. CLOSED. |

The corrections were made by the coordinator in the new planning documents. Original source requirements and historical reports were not rewritten to make the plan appear consistent.

## Baseline and trust-boundary conclusions

- The plan consistently distinguishes delivered main `8488338`, delivered implementation evidence `3efe969`, failed full gate `2fe7840`, and unmerged candidate `a7d5353`. It does not relabel narrow passing reruns or focused author tests as a combined pass.
- Native source verification/current consent, real proposed Claims, positive source-qualified projection and completed import remain distinct. Main and candidate are not advertised as a complete captured-memory product; REVIEW_PENDING and external Homewalk qualification remain visible.
- The optional native platform is explicitly proposed against the original locked substrate decision. Memory-only operation survives; a new native runtime cannot replace canonical identity/history/Authority with separate stores or local assumptions.
- Homewalk's Habitat/reference reconstruction and native MuJoCo physics remain distinct profiles and owners. A migration needs an explicit decision. Software fixtures, actual physics, hardware and deployment do not inherit each other's receipts.
- Every effect path retains current authorization, one resource arbiter and local bounded enforcement. A client lease-shaped object, publisher permission, model proposal, controller acknowledgment or stop request cannot become physical authority or verified effect.
- Original six-state authorization, temporal/history semantics, evidence independence, hidden-evaluator isolation, current scope/revocation and observed-prefix/cancellation semantics remain present.
- Homewalk's three-arm experiment, original flagship four-arm program, native parity and native memory/fleet benefit comparisons are separate. Functional correctness does not imply a statistically positive advantage or a trained-model result.

## Timeline assessment and remaining limits

The schedule is internally presented as cumulative scenario ranges from a future authorized T0, with one full-time principal plus four concurrent agents as the baseline and distinct larger-human-team scenarios. It does not treat agents as four full-time robotics specialists, divide task counts by concurrency, or claim measured velocity. Serial contract/review/gate work, three active implementation lanes and actual external profile access are acknowledged. R5-S explicitly leaves hardware open and cannot pass R5. R6 is a research/program horizon, not a guaranteed completion date.

These qualities make the timeline usable for initial scope/capacity decisions. They do **not** verify that the numeric ranges will be achieved. The work packages are coarse, reuse credit and original residual effort have not been fully sized, the actual Homewalk head/access is not reaudited here, full upstream census is still absent and exact hardware/operator availability is unresolved. R0 plus two measured integration cycles are the stated reforecast points. Upper forecast ranges are not worst-case bounds; failed qualification, missing source/artifact rights, unavailable devices or negative research outcomes can extend them.

No full-scope obligation was found silently removed in the reviewed product/plan: 172 canonical tasks and 57 canonical requirements, 52 campaign tasks/304 clauses and A01–A20, 206 native capabilities/225 native tasks/312 seeded registry obligations and discovered surfaces remain traceable in the companion crosswalks. This is a source-preservation conclusion for the planning package, not acceptance of every individual implementation clause or a fresh line-by-line audit of the entire original canonical specification.

Remaining explicit planning work belongs to R0: close the exact upstream source census, choose the initial reference/profile and clause-level acceptance, settle proposed contract/ownership decisions, allocate actual human capacity, recheck external inputs and turn package groupings into dependency-ready reviewable slices. None is represented as already completed by this review.
