import assert from "node:assert/strict";
import test from "node:test";

import {
  executeProcedureRun,
  renderProcedureRun,
} from "../app/procedures/app.js";

const PROPOSAL_ID = "01940000-0000-7000-8000-000000000801";
const DECISION_ID = "01940000-0000-7000-8000-000000000901";
const EXECUTION_ID = "01940000-0000-7000-8000-000000000902";
const OUTCOME_ID = "01940000-0000-7000-8000-000000000a01";
const SOURCE_HASH =
  "e1fb4a1f0465ffdab1fd213b6fb92fe0be70a1f3d467d3d7c7a514165c3bf832";
const BINDING_HASH =
  "2f48abd65d0e2c5dcfa1327b31504b60f831ea9ffa840c68f2a39db09edb0140";
const PROCESS_EVIDENCE_REFS = [
  `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
  `fixture://${EXECUTION_ID}/robot_b/grasp/2`,
  `fixture://${EXECUTION_ID}/robot_b/navigate/1`,
  `fixture://${EXECUTION_ID}/robot_b/place/1`,
];

function response(body, ok = true, status = 200) {
  return {
    ok,
    status,
    async json() {
      return body;
    },
  };
}

function robotBRun(replayed = false, runtimeReplayed = false) {
  return {
    capability: "DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT",
    replayed,
    runtime_replayed: runtimeReplayed,
    idempotency_key: "pilot-robot-b",
    proposal_id: PROPOSAL_ID,
    decision_id: DECISION_ID,
    execution_id: EXECUTION_ID,
    procedure_id: "put_away_personal_item",
    procedure_version: "7",
    source_procedure_hash: SOURCE_HASH,
    robot_id: "robot_b",
    robot_manifest_version: "manifest-b9",
    adapter_id: "engram-sim/in-process",
    adapter_version: "v0",
    binding_hash: BINDING_HASH,
    status: "SUCCEEDED",
    steps: [
      {
        sequence: 1,
        slot: "inspect_item",
        skill_id: "depth_inspect",
        skill_version: "1",
        status: "SUCCEEDED",
        expected_effect: "identity_verified($item)",
        observed_effects: ["identity_verified($item)"],
        checkpoint: null,
        recovery: null,
      },
      {
        sequence: 2,
        slot: "grasp",
        skill_id: "vacuum_pick",
        skill_version: "1",
        status: "RECOVERED",
        expected_effect: "held($item)",
        observed_effects: ["held($item)"],
        checkpoint: "held($item)",
        recovery: {
          failure_code: "GRASP_FAILED",
          action: "alternative_grasp",
          attempt: 1,
          bounded: true,
        },
      },
      {
        sequence: 3,
        slot: "navigate",
        skill_id: "omni_nav",
        skill_version: "1",
        status: "SUCCEEDED",
        expected_effect: "robot_at($destination)",
        observed_effects: ["robot_at($destination)"],
        checkpoint: null,
        recovery: null,
      },
      {
        sequence: 4,
        slot: "place",
        skill_id: "vacuum_release",
        skill_version: "1",
        status: "SUCCEEDED",
        expected_effect: "located_in($item,$destination)",
        observed_effects: ["located_in($item,$destination)"],
        checkpoint: "located_in($item,$destination)",
        recovery: null,
      },
    ],
    outcome: {
      outcome_id: OUTCOME_ID,
      status: "SUCCEEDED",
      started_at: "2026-08-05T10:02:00.000Z",
      ended_at: "2026-08-05T10:02:04.000Z",
      observed_effects: [
        "identity_verified($item)",
        "held($item)",
        "robot_at($destination)",
        "located_in($item,$destination)",
      ],
      evidence_refs: [],
    },
  };
}

test("live Procedure Inspector submits the exact simulated run request", async () => {
  const expected = robotBRun();
  const calls = [];
  const actual = await executeProcedureRun(
    "http://127.0.0.1:8081/",
    {
      proposalId: PROPOSAL_ID,
      decisionId: DECISION_ID,
      robotId: "robot_b",
      idempotencyKey: "pilot-robot-b",
    },
    async (url, options) => {
      calls.push({ url, options });
      return response(expected);
    },
  );

  assert.deepEqual(actual, expected);
  assert.deepEqual(calls, [
    {
      url: "http://127.0.0.1:8081/v1/procedure-runs:execute",
      options: {
        method: "POST",
        headers: {
          Accept: "application/json",
          "Content-Type": "application/json",
        },
        body: JSON.stringify({
          proposal_id: PROPOSAL_ID,
          decision_id: DECISION_ID,
          robot_id: "robot_b",
          idempotency_key: "pilot-robot-b",
        }),
      },
    },
  ]);
});

test("live Procedure Inspector renders exact lineage, ordered recovery, effects, and replay", () => {
  const html = renderProcedureRun(robotBRun(true));

  for (const value of [
    "DETERMINISTIC SIMULATED TWO-EMBODIMENT PILOT",
    "SIMULATED — NOT A REAL ROBOT",
    "REPLAYED — NO SECOND OUTCOME",
    "put_away_personal_item",
    "Procedure version 7",
    SOURCE_HASH,
    "robot_b",
    "manifest-b9",
    "engram-sim/in-process",
    "v0",
    BINDING_HASH,
    PROPOSAL_ID,
    DECISION_ID,
    EXECUTION_ID,
    "depth_inspect",
    "vacuum_pick",
    "omni_nav",
    "vacuum_release",
    "GRASP FAILED",
    "alternative grasp",
    "BOUNDED / ATTEMPT 1",
    "held($item)",
    "located_in($item,$destination)",
    OUTCOME_ID,
    "2026-08-05T10:02:00.000Z",
    "2026-08-05T10:02:04.000Z",
    "SUCCEEDED",
  ]) {
    assert.ok(html.includes(value), `missing exact run field: ${value}`);
  }
  assert.match(
    html,
    /depth_inspect[\s\S]*vacuum_pick[\s\S]*omni_nav[\s\S]*vacuum_release/,
  );
  assert.doesNotMatch(html, /BehaviorTree\.CPP executed|ROS dispatched/);
});

test("live Procedure Inspector accepts only the out-of-process bundled software fixture", () => {
  const run = robotBRun();
  run.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  run.adapter_id = "engram-sim/process-fixture";
  run.outcome.evidence_refs = PROCESS_EVIDENCE_REFS;

  const html = renderProcedureRun(run);

  assert.ok(html.includes("OUT-OF-PROCESS SIMULATED TWO-EMBODIMENT PILOT"));
  assert.ok(html.includes("engram-sim/process-fixture"));
  assert.ok(html.includes("SOFTWARE FIXTURE — NOT A REAL ROBOT"));
  assert.ok(html.includes("SYNTHETIC EVIDENCE REFERENCES"));
  for (const reference of PROCESS_EVIDENCE_REFS) {
    assert.ok(
      html.includes(reference),
      `missing fixture reference: ${reference}`,
    );
  }
  assert.ok(!html.includes("EXTERNAL ROBOT-LOCAL PROCESS"));
});

test("live Procedure Inspector distinguishes robot-local recovery from central replay", () => {
  const recovered = robotBRun(false, true);
  recovered.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  recovered.adapter_id = "engram-sim/process-fixture";
  recovered.outcome.evidence_refs = PROCESS_EVIDENCE_REFS;

  const recoveredHtml = renderProcedureRun(recovered);
  assert.ok(recoveredHtml.includes("CENTRAL OUTCOME RECORDED"));
  assert.ok(
    recoveredHtml.includes(
      "RUNTIME RECONCILED — ROBOT-LOCAL RECEIPT REPLAYED; NO SECOND SOFTWARE-FIXTURE DISPATCH",
    ),
  );
  assert.doesNotMatch(recoveredHtml, /physical execution|real robot executed/i);

  const centrallyReplayed = structuredClone(recovered);
  centrallyReplayed.replayed = true;
  const centrallyReplayedHtml = renderProcedureRun(centrallyReplayed);
  assert.ok(
    centrallyReplayedHtml.includes(
      "CENTRAL RECEIPT REPLAYED — NO SECOND OUTCOME",
    ),
  );
  assert.ok(
    centrallyReplayedHtml.includes(
      "RUNTIME RECONCILED — ROBOT-LOCAL RECEIPT REPLAYED; NO SECOND SOFTWARE-FIXTURE DISPATCH",
    ),
  );
});

test("live Procedure Inspector rejects missing runtime replay provenance", () => {
  const malformed = robotBRun();
  delete malformed.runtime_replayed;

  assert.throws(
    () => renderProcedureRun(malformed),
    /runtime_replayed must be true or false/,
  );
});

test("live Procedure Inspector rejects a process capability with non-fixture identity", () => {
  const run = robotBRun();
  run.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  run.adapter_id = "engram-vendor/real-robot";
  run.outcome.evidence_refs = PROCESS_EVIDENCE_REFS;

  assert.throws(
    () => renderProcedureRun(run),
    /out-of-process pilot must use the bundled software fixture/,
  );
});

test("live Procedure Inspector rejects process fixture runs without exact synthetic evidence references", () => {
  const run = robotBRun();
  run.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  run.adapter_id = "engram-sim/process-fixture";

  assert.throws(
    () => renderProcedureRun(run),
    /outcome\.evidence_refs must exactly match this Execution/,
  );

  run.outcome.evidence_refs = ["https://example.com/not-fixture-evidence"];
  assert.throws(
    () => renderProcedureRun(run),
    /outcome\.evidence_refs must exactly match this Execution/,
  );

  run.outcome.evidence_refs = PROCESS_EVIDENCE_REFS.map((reference) =>
    reference.replace(EXECUTION_ID, PROPOSAL_ID),
  );
  assert.throws(
    () => renderProcedureRun(run),
    /outcome\.evidence_refs must exactly match this Execution/,
  );
});

test("live Procedure Inspector rejects malformed lineage instead of inventing it", () => {
  const malformed = robotBRun();
  delete malformed.binding_hash;

  assert.throws(
    () => renderProcedureRun(malformed),
    /binding_hash must be a lowercase 64-character hex string/,
  );
});
