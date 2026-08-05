import assert from "node:assert/strict";
import test from "node:test";

import {
  canCommitDecision,
  commitActionOutcome,
  evaluateAction,
  renderCommitError,
  renderDecisionTrace,
  renderOutcomeTrace,
} from "../app/decisions/app.js";

const SUBJECT_ID = "01940000-0000-7000-8000-000000000601";
const BOB_ID = "01940000-0000-7000-8000-000000000603";
const PROPOSAL_ID = "01940000-0000-7000-8000-000000000801";
const DECISION_ID = "01940000-0000-7000-8000-000000000901";
const BELIEF_ID = "01940000-0000-7000-8000-000000000a01";
const BELIEF_HISTORY_ID = "01940000-0000-7000-8000-000000000a02";
const ALICE_CLAIM_ID = "01940000-0000-7000-8000-000000000701";
const BOB_CLAIM_ID = "01940000-0000-7000-8000-000000000702";
const EXECUTION_ID = "01940000-0000-7000-8000-000000000b01";
const OUTCOME_ID = "01940000-0000-7000-8000-000000000c01";
const SNAPSHOT_HASH =
  "4bd9e86b8f1a0a7e713e724b3f764fb924b9e7de11f2aa37cb43f853f160abe1";

function response(body, ok = true, status = 200) {
  return {
    ok,
    status,
    async json() {
      return body;
    },
  };
}

function useDecision() {
  return {
    proposal: {
      proposal_id: PROPOSAL_ID,
      subject_entity_id: SUBJECT_ID,
      intended_recipient_id: BOB_ID,
      action: "handoff_item",
      created_at: "2026-08-05T12:00:00.000000001Z",
    },
    decision: {
      decision_id: DECISION_ID,
      final_decision: "USE",
      reason_codes: ["MEMORY_OWNER_MATCH"],
      expires_at: "2026-08-05T12:02:00.000000001Z",
      stages: {
        safety: "SAFE",
        policy: "ALLOW",
        authority: "NOT_REQUIRED",
        memory: "USE",
        planner: "ACCEPTED",
      },
      input_snapshot_hash: SNAPSHOT_HASH,
      policy_version: "cedar/household-v7",
      authority_epoch: "18446744073709551615",
      belief: {
        belief_id: BELIEF_ID,
        belief_history_id: BELIEF_HISTORY_ID,
        claim_ids: [ALICE_CLAIM_ID, BOB_CLAIM_ID],
        selected_owner: BOB_ID,
        status: "PROVISIONAL",
        projection_version: "engram-state/ownership-projector-v0",
        adjudicator_version: "engram-state/owned-by-starter-v0",
      },
    },
  };
}

test("decision Inspector evaluates, gates commit, and ties outcomes exactly", async () => {
  const expectedDecision = useDecision();
  const evaluateCalls = [];
  const evaluated = await evaluateAction(
    "http://127.0.0.1:8081/",
    {
      subjectEntityId: SUBJECT_ID,
      intendedRecipientId: BOB_ID,
      action: "handoff_item",
      repairs: { inspect: true, askAuthorizedPerson: true },
    },
    async (url, options) => {
      evaluateCalls.push({ url, options });
      return response(expectedDecision);
    },
  );

  assert.deepEqual(evaluated, expectedDecision);
  assert.deepEqual(evaluateCalls, [
    {
      url: "http://127.0.0.1:8081/v1/action-proposals:evaluate",
      options: {
        method: "POST",
        headers: {
          Accept: "application/json",
          "Content-Type": "application/json",
        },
        body: JSON.stringify({
          subject_entity_id: SUBJECT_ID,
          intended_recipient_id: BOB_ID,
          action: "handoff_item",
          repairs: { inspect: true, ask_authorized_person: true },
        }),
      },
    },
  ]);

  assert.equal(canCommitDecision(evaluated), true);
  const useHtml = renderDecisionTrace(evaluated);
  for (const exact of [
    "Should this robot act on this memory now?",
    "USE",
    "Safety",
    "Policy",
    "Authority",
    "Memory",
    "Planner",
    PROPOSAL_ID,
    DECISION_ID,
    SUBJECT_ID,
    BOB_ID,
    BELIEF_ID,
    BELIEF_HISTORY_ID,
    ALICE_CLAIM_ID,
    BOB_CLAIM_ID,
    "2026-08-05T12:00:00.000000001Z",
    "2026-08-05T12:02:00.000000001Z",
    SNAPSHOT_HASH,
    "cedar/household-v7",
    "18446744073709551615",
    "engram-state/ownership-projector-v0",
    "engram-state/owned-by-starter-v0",
    "Commit is available",
  ]) {
    assert.ok(
      useHtml.includes(exact),
      "missing exact decision field: " + exact,
    );
  }
  assert.match(
    useHtml,
    /Safety[\s\S]*Policy[\s\S]*Authority[\s\S]*Memory[\s\S]*Planner/,
  );
  assert.doesNotMatch(useHtml, /12:00 PM|Aug 5|18,446,744/);

  const observedEffects = [
    {
      effect: "handoff_completed",
      subject_entity_id: SUBJECT_ID,
      detail: "recipient=bob",
    },
  ];
  const committedResponse = {
    execution: {
      execution_id: EXECUTION_ID,
      proposal_id: PROPOSAL_ID,
      decision_id: DECISION_ID,
      committed_at: "2026-08-05T12:00:01.000000003Z",
      input_snapshot_hash: SNAPSHOT_HASH,
    },
    outcome: {
      outcome_id: OUTCOME_ID,
      status: "SUCCEEDED",
      started_at: "2026-08-05T12:00:01.100000004Z",
      ended_at: "2026-08-05T12:00:02.000000005Z",
      observed_effects: observedEffects,
    },
  };
  const commitCalls = [];
  const committed = await commitActionOutcome(
    "http://127.0.0.1:8081",
    {
      proposalId: PROPOSAL_ID,
      decisionId: DECISION_ID,
      startedAt: "2026-08-05T12:00:01.100000004Z",
      endedAt: "2026-08-05T12:00:02.000000005Z",
      status: "SUCCEEDED",
      observedEffects,
    },
    async (url, options) => {
      commitCalls.push({ url, options });
      return response(committedResponse);
    },
  );
  assert.deepEqual(committed, committedResponse);
  assert.equal(
    commitCalls[0].url,
    "http://127.0.0.1:8081/v1/action-outcomes:commit",
  );
  assert.equal(
    commitCalls[0].options.body,
    JSON.stringify({
      proposal_id: PROPOSAL_ID,
      decision_id: DECISION_ID,
      started_at: "2026-08-05T12:00:01.100000004Z",
      ended_at: "2026-08-05T12:00:02.000000005Z",
      status: "SUCCEEDED",
      observed_effects: observedEffects,
    }),
  );

  const outcomeHtml = renderOutcomeTrace(committed, expectedDecision);
  for (const exact of [
    EXECUTION_ID,
    OUTCOME_ID,
    PROPOSAL_ID,
    DECISION_ID,
    SNAPSHOT_HASH,
    "SUCCEEDED",
    "2026-08-05T12:00:01.000000003Z",
    "2026-08-05T12:00:01.100000004Z",
    "2026-08-05T12:00:02.000000005Z",
    "handoff_completed",
    "recipient=bob",
  ]) {
    assert.ok(
      outcomeHtml.includes(exact),
      "missing exact outcome field: " + exact,
    );
  }

  const inspect = {
    ...expectedDecision,
    decision: {
      ...expectedDecision.decision,
      final_decision: "INSPECT",
      reason_codes: ["MEMORY_DISPUTED", "INSPECTION_AVAILABLE"],
      stages: {
        ...expectedDecision.decision.stages,
        memory: "INSPECT",
      },
      belief: {
        ...expectedDecision.decision.belief,
        selected_owner: null,
        status: "DISPUTED",
      },
    },
  };
  assert.equal(canCommitDecision(inspect), false);
  const inspectHtml = renderDecisionTrace(inspect);
  assert.match(inspectHtml, /INSPECT/);
  assert.match(inspectHtml, /MEMORY DISPUTED/);
  assert.match(inspectHtml, /Execution unavailable/);
  assert.doesNotMatch(inspectHtml, /Commit is available/);

  const denied = {
    ...expectedDecision,
    decision: {
      ...expectedDecision.decision,
      final_decision: "DENY",
      reason_codes: ["POLICY_DENIED"],
      stages: {
        safety: "SAFE",
        policy: "DENY",
        authority: "NOT_EVALUATED",
        memory: "NOT_EVALUATED",
        planner: "NOT_EVALUATED",
      },
    },
  };
  assert.equal(canCommitDecision(denied), false);
  const deniedHtml = renderDecisionTrace(denied);
  assert.match(deniedHtml, /POLICY DENIED/);
  assert.equal((deniedHtml.match(/NOT EVALUATED/g) || []).length, 3);
  assert.match(deniedHtml, /Higher-stage denial stopped evaluation/);
  assert.doesNotMatch(deniedHtml, /Commit is available/);

  await assert.rejects(
    commitActionOutcome(
      "http://127.0.0.1:8081",
      {
        proposalId: PROPOSAL_ID,
        decisionId: DECISION_ID,
        startedAt: "2026-08-05T12:00:01.100000004Z",
        endedAt: "2026-08-05T12:00:02.000000005Z",
        status: "SUCCEEDED",
        observedEffects,
      },
      async () =>
        response(
          {
            error: {
              code: "SNAPSHOT_CHANGED",
              message: "Belief snapshot changed.",
              suggested_recovery: "Evaluate again.",
            },
          },
          false,
          409,
        ),
    ),
    /SNAPSHOT_CHANGED: Belief snapshot changed\. Evaluate again\./,
  );
  const failureHtml = renderCommitError(
    new Error("SNAPSHOT_CHANGED: Belief snapshot changed. Evaluate again."),
  );
  assert.match(failureHtml, /No execution or outcome was recorded/);
  assert.doesNotMatch(failureHtml, /Execution ID|Outcome ID|SUCCEEDED/);
});
