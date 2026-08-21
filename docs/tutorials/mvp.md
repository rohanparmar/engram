# Engram five-minute MVP

This walkthrough demonstrates Engram's current product thesis in one local,
disposable flow:

```text
Event -> Claim -> Belief -> Memory -> Decision -> Execution -> Outcome
```

It uses synthetic evidence and two software robot profiles. It is not a real
robot, production authorization, safety, or release proof.

## Start the MVP

From a bootstrapped checkout, run:

```bash
just demo-mvp
```

The command creates fresh PostgreSQL and SQLite state, builds the real local
Hub/Inspector binaries and bundled process fixture, proves the complete flow,
then keeps the Inspector available on the printed loopback URL. It removes only
its exact container, captured processes, and validated temporary directory when
stopped with Ctrl-C.

## Five-minute presentation

1. Open `event_inspector_url`, enter the printed
   `memory_inspector_capability`, and load the exact target. Show the signed
   source Event and immutable admission receipt, then follow its `event_id`
   through each Claim's `source_event_id`. The Event is history, not current
   truth; this synthetic ownership Event deliberately has no Evidence
   references.
2. Open `ownership_inspector_url`. Show the Claims and the projected current
   Belief that the blue mug belongs to Bob. Point out that the late Alice Claim
   remains preserved rather than being deleted or winning by arrival order.
3. Use the terminal receipts for the compiled memory snapshot. The actionable
   ownership row is tied to the exact Belief, Claims, Event, purpose, task, and
   consumer; retrieval does not grant Authority.
4. Open `decision_inspector_url`. Show the immutable proposal and Decision,
   including policy, current Authority, memory snapshot, and commit-time
   bindings.
5. Open `procedure_inspector_url`. Compare Robot A and Robot B. Both execute
   `put_away_personal_item@7` with one source-procedure hash, but their Robot
   Manifest versions, binding hashes, sensors, effectors, and local skills are
   different. Robot B uses one bounded alternative-grasp recovery.
6. Use the printed `pilot_a_*` and `pilot_b_*` identifiers to connect each
   proposal to its Decision, Execution, and Outcome. Replaying Robot B's exact
   request returns the stored run and creates no second Outcome; cross-robot
   reuse of Robot A's authorization is rejected before dispatch.

## Expected terminal proof

The detailed receipt stream includes these stable facts:

```text
current_owner=Bob
event_inspector=SIGNED_SOURCE_EVENT_WITH_CLAIM_LINEAGE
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
```

## Unattended receipt

Run the same flow without leaving listeners active:

```bash
just demo-mvp-smoke
```

Successful completion adds:

```text
mvp=PASS
smoke=PASS
```

The smoke command is the executable MVP receipt. It does not substitute for a
clean-machine install check or physical-robot acceptance.

## Trust boundary

- Evidence, identities, Claims, Beliefs, proposals, Decisions, Executions, and
  Outcomes are synthetic local fixtures.
- The source-policy and Authority adapters are explicit localhost Drafts.
- The process adapter is a bundled deterministic software fixture with
  synthetic `fixture://` evidence references.
- Engram validates the adapter report and owns the canonical Outcome; the
  fixture cannot declare canonical success.
- No ROS action, BehaviorTree.CPP runtime, hardware endpoint, production tenant,
  model promotion, or physical effect is exercised.
