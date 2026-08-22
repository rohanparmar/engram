# Engram five-minute MVP

This walkthrough demonstrates Engram's current product thesis with two local,
disposable traces:

```text
Event -> Claim -> Belief -> Memory -> Decision -> Execution -> Outcome
Model Event -> Proposed Claim -> DERIVED_FROM -> Source Evidence
```

It uses one checked-in frame, one recorded SmolVLM response, and two software
robot profiles. The model trace remains proposal-only and cannot feed the
Belief/action trace. This is not a live-model benchmark, real robot, production
authorization, safety, or release proof.

## Start the MVP

From a bootstrapped checkout, run:

```bash
just demo-mvp
```

The command creates fresh PostgreSQL and SQLite state, builds the real local
Hub/Inspector binaries and bundled process fixture, ingests the recorded model
response through the real proposal store, proves the complete flow, then keeps
the Inspector available on the printed loopback URL. It removes only its exact
container, captured processes, and validated temporary directory when stopped
with Ctrl-C.

## Five-minute presentation

1. Open `event_inspector_url`, enter the printed
   `memory_inspector_capability`, and load the exact target. Show the signed
   source Event and immutable admission receipt, then follow its `event_id`
   through each Claim's `source_event_id`. The Event is history, not current
   truth; this synthetic ownership Event deliberately has no Evidence
   references.
2. Open `vlm_proposal_inspector_url`, then `vlm_model_inspector_url`. Show the
   recorded SmolVLM output, exact model/prompt/schema/runtime receipts, full-
   frame Evidence region, and the explicit `PROPOSED != TRUTH` / `NOT_A_BELIEF`
   boundary. Open `vlm_source_event_inspector_url` for the signed source Event.
   The terminal's `vlm_proposal_evidence=EXACT_MCAP_VERIFIED` receipt proves that
   Hub resolved ordinal 0 to exactly one message in the generated MCAP; the
   printed `vlm_evidence_reference_url` records the canonical browser target,
   and `vlm_evidence_reference_status=UNVERIFIED_EDGE_ROUTE` makes explicit that
   this is not a verified legacy Edge-evidence route in this slice. One
   `PROPOSED` Claim and one `DERIVED_FROM` edge are durable, while
   `vlm_proposal_belief_count=0` proves the model wrote no Belief.
3. Open `ownership_inspector_url`. Show the Claims and the projected current
   Belief that the blue mug belongs to Bob. Point out that the late Alice Claim
   remains preserved rather than being deleted or winning by arrival order.
4. Use the terminal receipts for the compiled memory snapshot. The actionable
   ownership row is tied to the exact Belief, Claims, Event, purpose, task, and
   consumer; retrieval does not grant Authority.
5. Open `decision_inspector_url`. Show the immutable proposal and Decision,
   including policy, current Authority, memory snapshot, and commit-time
   bindings.
6. Open `procedure_inspector_url`. Compare Robot A and Robot B. Both execute
   `put_away_personal_item@7` with one source-procedure hash, but their Robot
   Manifest versions, binding hashes, sensors, effectors, and local skills are
   different. Robot B uses one bounded alternative-grasp recovery.
7. Use the printed `pilot_a_*` and `pilot_b_*` identifiers to connect each
   proposal to its Decision, Execution, and Outcome. Replaying Robot B's exact
   request returns the stored run and creates no second Outcome; cross-robot
   reuse of Robot A's authorization is rejected before dispatch.

## Expected terminal proof

The detailed receipt stream includes these stable facts:

```text
current_owner=Bob
event_inspector=SIGNED_SOURCE_EVENT_WITH_CLAIM_LINEAGE
vlm_proposal=RECORDED_SMOLVLM_FIXTURE
vlm_proposal_ingest=ACCEPTED
vlm_proposal_retry=DUPLICATE
vlm_proposal_disposition=PROPOSED
vlm_proposal_model_id=smolvlm-local
vlm_proposal_claim_status=PROPOSED
vlm_proposal_edge=DERIVED_FROM
vlm_proposal_evidence_ordinal=0
vlm_proposal_belief_count=0
vlm_proposal_evidence_sha256=02e935e4c5b0385269ea623a19db4feb4cfeff02be46d0fc4fb910534d5e309a
vlm_proposal_evidence_bytes=1696074
vlm_proposal_evidence_messages=1
vlm_proposal_evidence=EXACT_MCAP_VERIFIED
vlm_proposal_api=VERIFIED
vlm_proposal_provenance=EXACT_RECORDED_RECEIPTS_VERIFIED
vlm_proposal_inspector_url=http://127.0.0.1:<ui-port>/app/proposals/?event_id=<model-event-id>
vlm_model_inspector_url=http://127.0.0.1:<ui-port>/app/models/?event_id=<model-event-id>
vlm_source_event_inspector_url=http://127.0.0.1:<ui-port>/app/events/?event_id=<source-event-id>
vlm_evidence_reference_url=http://127.0.0.1:<ui-port>/app/events/?event_id=<source-event-id>&evidence_ordinal=0
vlm_evidence_reference_status=UNVERIFIED_EDGE_ROUTE
memory_compile_current_owner=Bob
memory_compile_actionable=true
memory_compile_views=STRUCTURED,PLANNER_TEXT,BEHAVIOR_TREE_BLACKBOARD
memory_compile_replay=BYTE_IDENTICAL
pilot_a_decision=USE
pilot_a_outcome=SUCCEEDED
pilot_b_decision=USE
pilot_b_outcome=SUCCEEDED
pilot_same_source_procedure=true
pilot_distinct_binding_hashes=true
pilot_distinct_local_skills=true
pilot_b_bounded_recovery=GRASP_FAILED->alternative_grasp@1
pilot_b_replay=IDEMPOTENT_NO_SECOND_OUTCOME
pilot_cross_embodiment=REJECTED_BEFORE_DISPATCH
mvp_story=EVENT->CLAIM->BELIEF->MEMORY->DECISION->EXECUTION->OUTCOME
vlm_proposal_story=MODEL_EVENT->PROPOSED_CLAIM->DERIVED_FROM->SOURCE_EVIDENCE
```

## Unattended receipt

Run the same flow without leaving listeners active:

```bash
just demo-mvp-smoke
```

For the stronger deterministic acceptance wrapper, which builds and runs the
complete MVP twice from independent build/runtime state, run:

```bash
just demo-mvp-clean-state-test
```

Successful completion adds:

```text
mvp=PASS
smoke=PASS
```

The smoke command is the executable MVP receipt. It does not substitute for a
clean-machine install check or physical-robot acceptance.

## Trust boundary

- Identities, Claims, Beliefs, proposals, Decisions, Executions, and Outcomes
  are local fixtures. The Evidence artifact is deterministic MCAP containing
  the checked-in frame; it is not a live sensor capture.
- The SmolVLM response is a checked-in recording; this command downloads no
  model weights and makes no live inference, quality, calibration, or latency
  claim.
- The source-policy and Authority adapters are explicit localhost Drafts.
- The source Event is available through the PostgreSQL-backed Inspector view,
  and Hub's catalog open is exercised directly. The legacy Edge evidence HTTP
  route is not seeded with this second policy-bound Event, so its printed
  canonical ordinal URL is guidance for later route unification, not a claimed
  successful browser open.
- The process adapter is a bundled deterministic software fixture with
  synthetic `fixture://` evidence references.
- Engram validates the adapter report and owns the canonical Outcome; the
  fixture cannot declare canonical success.
- No ROS action, BehaviorTree.CPP runtime, hardware endpoint, production tenant,
  model promotion, or physical effect is exercised.
