import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  appendProcedureAssessment,
  cancelProcedureRun,
  executeProcedureRun,
  generateProcedureAssessmentId,
  latestProcedureProjection,
  loadProcedureAssessmentWorkspace,
  mergeProcedureAssessmentWorkspaceHistory,
  prepareProcedureAssessmentForm,
  procedureAssessmentRequiresFreshWorkspace,
  procedureAssessmentWorkspaceState,
  procedureSessionAnnouncement,
  reconciliationSessionFromError,
  reconnectProcedureRun,
  renderProcedureAssessmentWorkspace,
  renderProcedureRun,
  renderProcedureSession,
  setProcedureAssessmentPending,
} from "../app/procedures/app.js";

const PROPOSAL_ID = "01940000-0000-7000-8000-000000000801";
const TENANT_ID = "01940000-0000-7000-8000-000000000701";
const SITE_ID = "01940000-0000-7000-8000-000000000702";
const DECISION_ID = "01940000-0000-7000-8000-000000000901";
const EXECUTION_ID = "01940000-0000-7000-8000-000000000a02";
const CANCEL_REQUEST_ID = "01940000-0000-7000-8000-000000000903";
const ASSESSMENT_ACTOR_ID = "01940000-0000-7000-8000-000000000904";
const OUTCOME_ID = "01940000-0000-7000-8000-000000000a01";
const SOURCE_HASH =
  "e1fb4a1f0465ffdab1fd213b6fb92fe0be70a1f3d467d3d7c7a514165c3bf832";
const BINDING_HASH =
  "2f48abd65d0e2c5dcfa1327b31504b60f831ea9ffa840c68f2a39db09edb0140";
const ASSESSMENT_GATE_HASH = "d".repeat(64);
const ASSESSMENT_CONFIGURATION_HASH = "e".repeat(64);
const ASSESSMENT_CAPABILITY = "draft capability token with spaces";
const SECOND_ASSESSMENT_ID = "01940000-0000-7000-8000-000000000802";
const PROCESS_EVIDENCE_REFS = [
  `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
  `fixture://${EXECUTION_ID}/robot_b/grasp/2`,
  `fixture://${EXECUTION_ID}/robot_b/navigate/1`,
  `fixture://${EXECUTION_ID}/robot_b/place/1`,
];

function robotLocalProgress() {
  return {
    source: "ROBOT_LOCAL",
    provisional: true,
    version: "3",
    items: [
      {
        kind: "STEP",
        sequence: 1,
        slot: "inspect_item",
        skill_id: "depth_inspect",
        skill_version: "3",
        attempt: 1,
        succeeded: true,
        observed_effects: ["identity_verified($item)"],
        evidence_refs: [`fixture://${EXECUTION_ID}/robot_b/inspect_item/1`],
        failure_code: null,
      },
      {
        kind: "CHECKPOINT",
        sequence: 2,
        after_slot: "inspect_item",
        expected_effect: "identity_verified($item)",
        passed: true,
      },
      {
        kind: "STEP",
        sequence: 3,
        slot: "grasp",
        skill_id: "vacuum_pick",
        skill_version: "2",
        attempt: 1,
        succeeded: false,
        observed_effects: [],
        evidence_refs: [],
        failure_code: "grasp_failed",
      },
      {
        kind: "RECOVERY",
        sequence: 4,
        failure_code: "grasp_failed",
        actions: ["open_gripper", "alternative_grasp"],
      },
    ],
  };
}

function emptyRobotLocalProgress() {
  return {
    source: "ROBOT_LOCAL",
    provisional: true,
    version: "0",
    items: [],
  };
}

function response(body, ok = true, status = 200) {
  return {
    ok,
    status,
    async json() {
      return body;
    },
  };
}

function reconciliationErrorBody(relatedObjectIds = [EXECUTION_ID]) {
  return {
    error: {
      code: "ENGRAM_EXECUTION_RECONCILIATION_REQUIRED",
      message: "procedure execution has no central durable receipt yet",
      retryable: true,
      trace_id: null,
      related_object_ids: relatedObjectIds,
      suggested_recovery:
        "Retry the identical request and idempotency key to reconcile robot-local state without duplicate dispatch.",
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

function cancelledProcessRun() {
  const run = robotBRun(true);
  run.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  run.idempotency_key = "process-await-safe-stop";
  run.adapter_id = "engram-sim/process-fixture";
  run.adapter_version = "v4";
  run.status = "CANCELLED";
  run.steps = run.steps.map((step, index) =>
    index < 2
      ? step
      : {
          ...step,
          status: "CANCELLED",
          observed_effects: [],
          checkpoint: null,
          recovery: null,
        },
  );
  run.outcome.status = "CANCELLED";
  run.outcome.observed_effects = ["identity_verified($item)", "held($item)"];
  run.outcome.evidence_refs = [
    `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
    `fixture://${EXECUTION_ID}/robot_b/grasp/2`,
    `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
  ];
  return run;
}

function cancelledRunWithOperatorProjection() {
  const run = cancelledProcessRun();
  run.steps[1] = {
    ...run.steps[1],
    status: "FAILED",
    observed_effects: [],
    checkpoint: null,
    recovery: null,
  };
  run.outcome.observed_effects = ["identity_verified($item)"];
  run.outcome.evidence_refs = [
    `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
    `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
  ];
  run.operator_projection = {
    schema_version: 1,
    revision: 0,
    termination: {
      kind: "SAFE_STOPPED",
      cancellation_id: CANCEL_REQUEST_ID,
      evidence_ref: `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
    },
    effect_verdict_at_termination: "UNKNOWN",
    effects: [
      {
        sequence: 1,
        effect: "identity_verified($item)",
        expected: true,
        verdict: "ACHIEVED",
        reason_code: "EXPECTED_EFFECT_OBSERVED",
        evidence_refs: [`fixture://${EXECUTION_ID}/robot_b/inspect_item/1`],
      },
      {
        sequence: 2,
        effect: "held($item)",
        expected: true,
        verdict: "UNKNOWN",
        reason_code: "EFFECT_EVIDENCE_UNRESOLVED",
        evidence_refs: [],
      },
      {
        sequence: 3,
        effect: "robot_at($destination)",
        expected: true,
        verdict: "UNKNOWN",
        reason_code: "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
        evidence_refs: [],
      },
      {
        sequence: 4,
        effect: "located_in($item,$destination)",
        expected: true,
        verdict: "UNKNOWN",
        reason_code: "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
        evidence_refs: [],
      },
    ],
    compensation: {
      needed: "UNKNOWN",
      reason_codes: [
        "ACHIEVED_EFFECTS_REMAIN",
        "EFFECTS_UNRESOLVED",
        "NO_COMPENSATION_POLICY_DECISION",
      ],
      action_authorized: false,
    },
    late_evidence: {
      apply_as: "APPEND_AND_REPROJECT",
      fresh_authorization_required: true,
      may_change: [
        "EFFECT_VERDICTS",
        "COMPENSATION_NEEDED",
        "CURRENT_ASSURANCE",
      ],
      cannot_change: [
        "ACTION_OUTCOME_STATUS",
        "EXECUTION_HISTORY",
        "RECORDED_TERMINATION",
      ],
    },
  };
  return run;
}

function completedRunWithOperatorProjection() {
  const run = robotBRun();
  run.operator_projection = structuredClone(
    cancelledRunWithOperatorProjection().operator_projection,
  );
  run.operator_projection.termination = { kind: "COMPLETED" };
  run.operator_projection.effect_verdict_at_termination = "ACHIEVED";
  run.operator_projection.effects = run.steps.map((step) => ({
    sequence: step.sequence,
    effect: step.expected_effect,
    expected: true,
    verdict: "ACHIEVED",
    reason_code: "EXPECTED_EFFECT_OBSERVED",
    evidence_refs: [],
  }));
  run.operator_projection.compensation.reason_codes = [
    "ACHIEVED_EFFECTS_REMAIN",
    "NO_COMPENSATION_POLICY_DECISION",
  ];
  return run;
}

function assessmentAccessReceipt({
  gateHash = ASSESSMENT_GATE_HASH,
  evaluatedAt = "2026-08-06T09:59:00Z",
} = {}) {
  return {
    receipt: {
      schema_version: 1,
      decision: "ALLOWED",
      actor_id: ASSESSMENT_ACTOR_ID,
      mechanism: "DRAFT_LOCAL_CAPABILITY_V1",
      tenant_id: TENANT_ID,
      site_id: SITE_ID,
      purpose: "procedure-assessment",
      operation: "APPEND",
      execution_id: EXECUTION_ID,
      policy_version: "assessment-access-draft-1",
      configuration_hash: ASSESSMENT_CONFIGURATION_HASH,
      evaluated_at: evaluatedAt,
      expires_at: "2026-08-07T10:00:00Z",
      authority_evaluated: false,
      assessment_gate_hash: gateHash,
    },
    receipt_hash: "8".repeat(64),
  };
}

function assessmentHistoryFixtures() {
  const immutableRun = cancelledRunWithOperatorProjection();
  const evidence = [
    immutableRun.operator_projection.effects[0].evidence_refs[0],
    immutableRun.operator_projection.termination.evidence_ref,
  ];
  const firstProjection = structuredClone(immutableRun.operator_projection);
  firstProjection.revision = 1;
  firstProjection.effects[0] = {
    ...firstProjection.effects[0],
    verdict: "UNKNOWN",
    reason_code: "LATE_EVIDENCE_INCONCLUSIVE",
    evidence_refs: evidence,
  };
  firstProjection.compensation.reason_codes = [
    "EFFECTS_UNRESOLVED",
    "NO_COMPENSATION_POLICY_DECISION",
  ];
  const firstCursor = { revision: 1, projection_hash: "a".repeat(64) };
  const firstAssessment = {
    assessment_id: PROPOSAL_ID,
    execution_id: EXECUTION_ID,
    revision: 1,
    based_on: { revision: 0, projection_hash: "b".repeat(64) },
    command_hash: "c".repeat(64),
    projection_hash: firstCursor.projection_hash,
    actor_id: ASSESSMENT_ACTOR_ID,
    projector_id: "engram-http/procedure-assessment",
    projector_version: "draft-1",
    recorded_at: "2026-08-06T10:00:00Z",
    effect_refinements: [
      {
        sequence: 1,
        verdict: "UNKNOWN",
        reason_code: "LATE_EVIDENCE_INCONCLUSIVE",
        evidence_refs: evidence,
      },
    ],
    resulting_projection: firstProjection,
  };

  const secondProjection = structuredClone(firstProjection);
  secondProjection.revision = 2;
  secondProjection.effects[0] = {
    ...secondProjection.effects[0],
    verdict: "ACHIEVED",
    reason_code: "LATE_EVIDENCE_SUPPORTS_EFFECT",
  };
  secondProjection.compensation.reason_codes = [
    "ACHIEVED_EFFECTS_REMAIN",
    "EFFECTS_UNRESOLVED",
    "NO_COMPENSATION_POLICY_DECISION",
  ];
  const secondCursor = { revision: 2, projection_hash: "f".repeat(64) };
  const secondAssessment = {
    assessment_id: SECOND_ASSESSMENT_ID,
    execution_id: EXECUTION_ID,
    revision: 2,
    based_on: firstCursor,
    command_hash: "9".repeat(64),
    projection_hash: secondCursor.projection_hash,
    actor_id: ASSESSMENT_ACTOR_ID,
    projector_id: "engram-http/procedure-assessment",
    projector_version: "draft-1",
    recorded_at: "2026-08-06T11:00:00Z",
    effect_refinements: [
      {
        sequence: 1,
        verdict: "ACHIEVED",
        reason_code: "LATE_EVIDENCE_SUPPORTS_EFFECT",
        evidence_refs: evidence,
      },
    ],
    resulting_projection: secondProjection,
  };
  return {
    immutableRun,
    evidence,
    firstCursor,
    firstAssessment,
    secondCursor,
    secondAssessment,
    secondProjection,
  };
}

function assessmentWorkspace({ items, nextPageCursor = "page-2" } = {}) {
  const fixtures = assessmentHistoryFixtures();
  const historyItems = items ?? [
    {
      assessment: fixtures.secondAssessment,
      access_receipt: assessmentAccessReceipt(),
    },
    { assessment: fixtures.firstAssessment, access_receipt: null },
  ];
  return {
    execution_id: EXECUTION_ID,
    terminal_receipt: fixtures.immutableRun,
    snapshot: {
      cursor: fixtures.secondCursor,
      current_projection: fixtures.secondProjection,
    },
    append_gate: {
      gate_hash: ASSESSMENT_GATE_HASH,
      actor_id: ASSESSMENT_ACTOR_ID,
      mechanism: "DRAFT_LOCAL_CAPABILITY_V1",
      policy_version: "assessment-access-draft-1",
      configuration_hash: ASSESSMENT_CONFIGURATION_HASH,
      expires_at: "2026-08-07T10:00:00Z",
      authority_evaluated: false,
    },
    history: {
      snapshot_cursor: fixtures.secondCursor,
      items: historyItems,
      next_page_cursor: nextPageCursor,
    },
    evidence_references: [
      {
        reference: fixtures.evidence[0],
        origins: [{ kind: "EFFECT", effect_sequence: 1 }],
        reuse_count: 2,
        latest_reuse_revision: 2,
        catalog_status: "RECEIPT_ONLY",
      },
      {
        reference: fixtures.evidence[1],
        origins: [{ kind: "SAFE_STOP" }],
        reuse_count: 2,
        latest_reuse_revision: 2,
        catalog_status: "RECEIPT_ONLY",
      },
    ],
  };
}

test("Procedure Inspector exposes the one-load password workspace controls", () => {
  const page = readFileSync(
    new URL("../app/procedures/index.html", import.meta.url),
    "utf8",
  );

  assert.match(page, /name="assessmentCapability"[\s\S]*type="password"/);
  assert.match(page, /value="assessment-workspace"/);
  assert.match(page, /id="procedure-assessment-workspace"/);
  assert.match(
    page,
    /exact endpoint, capability token, gate hash, cursor, verdict/i,
  );
});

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

test("live Procedure Inspector accepts an identical execute replay of a cancelled process receipt", async () => {
  const expected = cancelledProcessRun();
  const actual = await executeProcedureRun(
    "http://127.0.0.1:8081/",
    {
      proposalId: PROPOSAL_ID,
      decisionId: DECISION_ID,
      robotId: "robot_b",
      idempotencyKey: "process-await-safe-stop",
    },
    async () => response(expected),
  );

  assert.deepEqual(actual, expected);
  const html = renderProcedureRun(actual);
  assert.ok(html.includes(CANCEL_REQUEST_ID));
  assert.ok(html.includes("PARTIAL OUTCOME"));
  assert.ok(html.includes("SAFE STOP VERIFIED"));
  assert.ok(
    html.includes("REPORTED-PREFIX / ACHIEVED-BEFORE-SAFE-STOP BOUNDARY"),
  );
  assert.ok(html.includes("Cancellation intent may predate in-flight effects"));
  assert.match(
    html,
    /identity_verified\(\$item\)[\s\S]*held\(\$item\)[\s\S]*safe-stop/,
  );
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: { kind: "TERMINAL", cursor: "3", receipt: actual },
      }),
    /cancelled terminal receipt must carry its exact cancel_request_id/i,
  );
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: {
          kind: "TERMINAL",
          cursor: "3",
          cancel_request_id: PROPOSAL_ID,
          receipt: actual,
        },
      }),
    /exact safe-stop evidence reference must be last/,
  );
  assert.ok(
    renderProcedureSession({
      execution_id: EXECUTION_ID,
      state: {
        kind: "TERMINAL",
        cursor: "3",
        cancel_request_id: CANCEL_REQUEST_ID,
        receipt: actual,
      },
    }).includes(CANCEL_REQUEST_ID),
  );
});

test("live Procedure Inspector renders the operator projection as an accessible truthful status", () => {
  const html = renderProcedureRun(cancelledRunWithOperatorProjection());

  assert.match(
    html,
    /class="operator-projection-summary"[^>]*role="status"[^>]*aria-live="polite"/,
  );
  for (const copy of [
    "TERMINATION",
    "SAFE STOPPED",
    "1 achieved · 0 not achieved · 3 unknown",
    "Achieved effects remain after cancellation.",
    "Compensation is unknown. No compensating action is authorized.",
    "Late evidence may refine this projection but cannot rewrite historical records. Any follow-up action requires fresh authorization.",
    "Software-fixture process-adapter evidence is not hardware proof.",
  ]) {
    assert.ok(html.includes(copy), `operator projection must render: ${copy}`);
  }
  assert.match(
    html,
    /identity_verified\(\$item\)[\s\S]*held\(\$item\)[\s\S]*robot_at\(\$destination\)[\s\S]*located_in\(\$item,\$destination\)/,
  );
  assert.match(
    html,
    /SAFE STOPPED[\s\S]*CANCELLED/,
    "termination must be rendered separately from the legacy Outcome status",
  );
  assert.ok(html.includes(CANCEL_REQUEST_ID));
  assert.ok(
    html.includes(
      `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
    ),
  );
});

test("live Procedure Inspector rejects operator termination evidence for another cancellation", () => {
  const run = cancelledRunWithOperatorProjection();
  run.operator_projection.termination.cancellation_id = PROPOSAL_ID;

  assert.throws(
    () => renderProcedureRun(run),
    /operator_projection termination cancellation ID must match its evidence reference/i,
  );
});

test("live Procedure Inspector renders completed termination separately from a successful Outcome", () => {
  const html = renderProcedureRun(completedRunWithOperatorProjection());

  assert.match(html, /TERMINATION[\s\S]*COMPLETED/);
  assert.ok(html.includes("4 achieved · 0 not achieved · 0 unknown"));
  assert.ok(
    html.includes("In-process simulation evidence is not hardware proof."),
  );
  assert.match(html, /COMPLETED[\s\S]*FINAL STATUS[\s\S]*SUCCEEDED/);
  assert.doesNotMatch(html, /Achieved effects remain after cancellation/);
});

test("live Procedure Inspector accepts a later projection revision without changing schema", () => {
  const run = cancelledRunWithOperatorProjection();
  run.operator_projection.revision = 7;

  const html = renderProcedureRun(run);

  assert.ok(html.includes("Projection schema 1 · revision 7"));
});

test("Procedure Inspector loads one capability-bound assessment workspace without prior reconnect", async () => {
  const expected = assessmentWorkspace();
  let request;

  const workspace = await loadProcedureAssessmentWorkspace(
    "http://127.0.0.1:8081/",
    {
      executionId: EXECUTION_ID.toUpperCase(),
      capability: ASSESSMENT_CAPABILITY,
    },
    async (url, options) => {
      request = { url, options };
      return response(expected);
    },
  );

  assert.deepEqual(request, {
    url: `http://127.0.0.1:8081/v1/procedure-runs/${EXECUTION_ID}/assessment-workspace`,
    options: {
      method: "GET",
      cache: "no-store",
      headers: {
        Accept: "application/json",
        "X-Engram-Assessment-Capability": ASSESSMENT_CAPABILITY,
      },
    },
  });
  assert.equal(workspace.terminal_receipt.operator_projection.revision, 0);
  assert.equal(workspace.snapshot.current_projection.revision, 2);
  assert.equal(workspace.run.operator_projection.revision, 2);
  assert.equal(expected.terminal_receipt.operator_projection.revision, 0);
});

test("Procedure Inspector renders draft permission, immutable history, audit state, and receipt-only evidence", () => {
  const workspace = assessmentWorkspace();
  const html = renderProcedureAssessmentWorkspace(workspace);

  for (const copy of [
    "DRAFT LOCAL CAPABILITY",
    "NOT AUTHORITY",
    "DRAFT LOCAL CAPABILITY V1",
    "assessment-access-draft-1",
    "LEGACY ACCESS RECEIPT NOT RECORDED",
    "RECEIPT ONLY",
    "No evidence blob is returned",
    "not physical proof",
    "Load next older page",
  ]) {
    assert.ok(html.includes(copy), `workspace must render: ${copy}`);
  }
  assert.ok(
    html.indexOf("REVISION 2") < html.indexOf("REVISION 1"),
    "history must be newest first",
  );
  assert.ok(html.includes(ASSESSMENT_GATE_HASH));
  assert.ok(html.includes(ASSESSMENT_CONFIGURATION_HASH));
  assert.ok(html.includes('data-page-cursor="page-2"'));
  assert.ok(html.includes("EFFECT · sequence 1"));
  assert.ok(html.includes("Latest reuse revision 2"));
});

test("Procedure Inspector derives immutable authoring state and populates the form from the workspace catalog", () => {
  const workspace = assessmentWorkspace();
  const state = procedureAssessmentWorkspaceState(workspace);
  const effectSequence = { innerHTML: "", value: "" };
  const assessmentId = { value: "" };
  const evidenceOptions = { innerHTML: "" };
  const submit = { disabled: true };
  const form = {
    hidden: true,
    dataset: {},
    elements: { effectSequence, assessmentId },
    querySelector(selector) {
      if (selector === ".assessment-evidence-options") {
        return evidenceOptions;
      }
      if (selector === 'button[type="submit"]') return submit;
      throw new Error(`unexpected selector ${selector}`);
    },
  };

  const prepared = prepareProcedureAssessmentForm(form, state, {
    generateAssessmentId: () => SECOND_ASSESSMENT_ID,
  });

  assert.equal(state.immutableRun.operator_projection.revision, 0);
  assert.equal(state.snapshot.current_projection.revision, 2);
  assert.equal(state.snapshot.latest_assessment.revision, 2);
  assert.equal(state.appendGate.gate_hash, ASSESSMENT_GATE_HASH);
  assert.equal(form.dataset.assessmentGateHash, ASSESSMENT_GATE_HASH);
  assert.equal(effectSequence.value, "2");
  assert.equal(assessmentId.value, SECOND_ASSESSMENT_ID);
  assert.ok(evidenceOptions.innerHTML.includes("RECEIPT ONLY"));
  assert.equal(form.hidden, false);
  assert.equal(form.dataset.ready, "true");
  assert.equal(submit.disabled, false);
  assert.equal(prepared.snapshot.cursor.revision, 2);
});

test("Procedure Inspector loads and merges the next immutable older history page", async () => {
  const fixtures = assessmentHistoryFixtures();
  const newest = assessmentWorkspace({
    items: [
      {
        assessment: fixtures.secondAssessment,
        access_receipt: assessmentAccessReceipt(),
      },
    ],
    nextPageCursor: "older/2?",
  });
  const older = assessmentWorkspace({
    items: [
      {
        assessment: fixtures.firstAssessment,
        access_receipt: null,
      },
    ],
    nextPageCursor: null,
  });
  let requestUrl;
  const olderPage = await loadProcedureAssessmentWorkspace(
    "http://127.0.0.1:8081",
    {
      executionId: EXECUTION_ID,
      capability: ASSESSMENT_CAPABILITY,
      pageCursor: "older/2?",
    },
    async (url) => {
      requestUrl = url;
      return response(older);
    },
  );
  const merged = mergeProcedureAssessmentWorkspaceHistory(newest, olderPage);

  assert.equal(
    requestUrl,
    `http://127.0.0.1:8081/v1/procedure-runs/${EXECUTION_ID}/assessment-workspace?page_cursor=older%2F2%3F`,
  );
  assert.deepEqual(
    merged.history.items.map((item) => item.assessment.revision),
    [2, 1],
  );
  assert.equal(merged.history.next_page_cursor, null);
  assert.throws(
    () => mergeProcedureAssessmentWorkspaceHistory(newest, newest),
    /older projection-hash chain|duplicate/i,
  );
});

test("Procedure Inspector fails closed on malformed workspace trust and lineage fields", async () => {
  const invalidCases = [
    {
      label: "response Execution mismatch",
      mutate: (workspace) => {
        workspace.execution_id = DECISION_ID;
      },
      error: /workspace execution_id must match the requested Execution/i,
    },
    {
      label: "terminal receipt Execution mismatch",
      mutate: (workspace) => {
        workspace.terminal_receipt.execution_id = DECISION_ID;
      },
      error:
        /terminal_receipt execution_id must match the requested Execution/i,
    },
    {
      label: "authority claim",
      mutate: (workspace) => {
        workspace.append_gate.authority_evaluated = true;
      },
      error: /authority_evaluated must be false/i,
    },
    {
      label: "snapshot rewrite",
      mutate: (workspace) => {
        workspace.snapshot.current_projection.termination.kind = "COMPLETED";
      },
      error: /preserve immutable|CANCELLED Outcome requires SAFE_STOPPED/i,
    },
    {
      label: "history order",
      mutate: (workspace) => {
        workspace.history.items.reverse();
      },
      error: /newest-first|current snapshot revision/i,
    },
    {
      label: "half access receipt",
      mutate: (workspace) => {
        workspace.history.items[0].access_receipt = {
          receipt: null,
          receipt_hash: "8".repeat(64),
        };
      },
      error: /access receipt/i,
    },
    {
      label: "expired-before-evaluation receipt",
      mutate: (workspace) => {
        workspace.history.items[0].access_receipt.receipt.evaluated_at =
          "2026-08-08T10:00:00Z";
      },
      error: /expire after evaluation/i,
    },
    {
      label: "evidence boundary",
      mutate: (workspace) => {
        workspace.evidence_references[0].catalog_status = "BLOB_AVAILABLE";
      },
      error: /RECEIPT_ONLY/i,
    },
    {
      label: "invented physical origin",
      mutate: (workspace) => {
        workspace.evidence_references[0].origins[0].kind = "PHYSICAL_PROOF";
      },
      error: /EFFECT or SAFE_STOP receipt lineage/i,
    },
    {
      label: "broken history hash chain",
      mutate: (workspace) => {
        workspace.history.items[1].assessment.projection_hash = "7".repeat(64);
      },
      error: /projection-hash chain/i,
    },
  ];

  for (const { label, mutate, error } of invalidCases) {
    const invalid = assessmentWorkspace();
    mutate(invalid);
    await assert.rejects(
      loadProcedureAssessmentWorkspace(
        "http://127.0.0.1:8081",
        {
          executionId: EXECUTION_ID,
          capability: ASSESSMENT_CAPABILITY,
        },
        async () => response(invalid),
      ),
      error,
      label,
    );
  }

  let dispatchCount = 0;
  await assert.rejects(
    loadProcedureAssessmentWorkspace(
      "http://127.0.0.1:8081",
      { executionId: EXECUTION_ID, capability: "" },
      async () => {
        dispatchCount += 1;
        return response(assessmentWorkspace());
      },
    ),
    /capability/i,
  );
  assert.equal(dispatchCount, 0);
});

test("Procedure Inspector never dispatches a Draft capability over non-loopback plaintext HTTP", async () => {
  const state = procedureAssessmentWorkspaceState(assessmentWorkspace());
  let dispatchCount = 0;
  const forbiddenFetcher = async () => {
    dispatchCount += 1;
    throw new Error("Draft capability was dispatched");
  };
  const calls = [
    () =>
      loadProcedureAssessmentWorkspace(
        "http://localhost.example.com:8081",
        { executionId: EXECUTION_ID, capability: ASSESSMENT_CAPABILITY },
        forbiddenFetcher,
      ),
    () =>
      latestProcedureProjection(
        "http://localhost.example.com:8081",
        {
          executionId: EXECUTION_ID,
          immutableRun: state.immutableRun,
          capability: ASSESSMENT_CAPABILITY,
        },
        forbiddenFetcher,
      ),
    () =>
      appendProcedureAssessment(
        "http://localhost.example.com:8081",
        {
          assessmentId: OUTCOME_ID,
          immutableRun: state.immutableRun,
          basedOn: state.snapshot,
          assessmentGateHash: ASSESSMENT_GATE_HASH,
          capability: ASSESSMENT_CAPABILITY,
          refinement: {
            sequence: 1,
            verdict: "UNKNOWN",
            evidenceRefs: state.evidenceReferences.map(
              (evidence) => evidence.reference,
            ),
          },
        },
        forbiddenFetcher,
      ),
  ];

  for (const call of calls) {
    await assert.rejects(call(), /HTTPS or a literal loopback host/i);
  }
  assert.equal(dispatchCount, 0);
});

test("Procedure Inspector permits Draft capabilities over HTTPS and literal loopback HTTP", async () => {
  const requests = [];

  for (const apiBase of [
    "https://api.example.com",
    "http://localhost:8081",
    "http://[::1]:8081",
  ]) {
    await loadProcedureAssessmentWorkspace(
      apiBase,
      { executionId: EXECUTION_ID, capability: ASSESSMENT_CAPABILITY },
      async (url, options) => {
        requests.push({ url, options });
        return response(assessmentWorkspace());
      },
    );
  }

  assert.deepEqual(
    requests.map(({ url }) => new URL(url).hostname),
    ["api.example.com", "localhost", "[::1]"],
  );
  assert.ok(requests.every(({ options }) => options.cache === "no-store"));
});

test("live Procedure Inspector loads a hash-bound latest assessment without rewriting the receipt", async () => {
  const immutableRun = cancelledRunWithOperatorProjection();
  const currentProjection = structuredClone(immutableRun.operator_projection);
  currentProjection.revision = 1;
  currentProjection.effects[0].verdict = "UNKNOWN";
  currentProjection.effects[0].reason_code = "LATE_EVIDENCE_INCONCLUSIVE";
  currentProjection.compensation.reason_codes = [
    "EFFECTS_UNRESOLVED",
    "NO_COMPENSATION_POLICY_DECISION",
  ];
  const cursor = { revision: 1, projection_hash: "a".repeat(64) };
  const latestAssessment = {
    assessment_id: PROPOSAL_ID,
    execution_id: EXECUTION_ID,
    revision: 1,
    based_on: { revision: 0, projection_hash: "b".repeat(64) },
    command_hash: "c".repeat(64),
    projection_hash: cursor.projection_hash,
    actor_id: ASSESSMENT_ACTOR_ID,
    projector_id: "engram-http/procedure-assessment",
    projector_version: "draft-1",
    recorded_at: "2026-08-06T10:00:00Z",
    effect_refinements: [
      {
        sequence: 1,
        verdict: "UNKNOWN",
        reason_code: "LATE_EVIDENCE_INCONCLUSIVE",
        evidence_refs: currentProjection.effects[0].evidence_refs,
      },
    ],
    resulting_projection: currentProjection,
  };
  let request;

  const latest = await latestProcedureProjection(
    "http://127.0.0.1:8081",
    {
      executionId: EXECUTION_ID,
      immutableRun,
      capability: ASSESSMENT_CAPABILITY,
    },
    async (url, options) => {
      request = { url, options };
      return response({
        execution_id: EXECUTION_ID,
        cursor,
        latest_assessment: latestAssessment,
        current_projection: currentProjection,
      });
    },
  );

  assert.equal(
    request.url,
    `http://127.0.0.1:8081/v1/procedure-runs/${EXECUTION_ID}/projection`,
  );
  assert.equal(request.options.method, "GET");
  assert.equal(request.options.cache, "no-store");
  assert.equal(
    request.options.headers["X-Engram-Assessment-Capability"],
    ASSESSMENT_CAPABILITY,
  );
  assert.equal(latest.run.operator_projection.revision, 1);
  assert.equal(immutableRun.operator_projection.revision, 0);
  assert.match(renderProcedureRun(latest.run), /revision 1/);
});

test("live Procedure Inspector appends one assessment from the exact loaded projection", async () => {
  const immutableRun = cancelledRunWithOperatorProjection();
  const basedOn = {
    execution_id: EXECUTION_ID,
    cursor: { revision: 0, projection_hash: "b".repeat(64) },
    latest_assessment: null,
    current_projection: immutableRun.operator_projection,
    run: structuredClone(immutableRun),
  };
  const inspectEvidence =
    immutableRun.operator_projection.effects[0].evidence_refs[0];
  const safeStopEvidence =
    immutableRun.operator_projection.termination.evidence_ref;
  const canonicalEvidence = [inspectEvidence, safeStopEvidence];
  const currentProjection = structuredClone(immutableRun.operator_projection);
  currentProjection.revision = 1;
  currentProjection.effects[0].verdict = "UNKNOWN";
  currentProjection.effects[0].reason_code = "LATE_EVIDENCE_INCONCLUSIVE";
  currentProjection.effects[0].evidence_refs = canonicalEvidence;
  currentProjection.compensation.reason_codes = [
    "EFFECTS_UNRESOLVED",
    "NO_COMPENSATION_POLICY_DECISION",
  ];
  const cursor = { revision: 1, projection_hash: "a".repeat(64) };
  const assessment = {
    assessment_id: PROPOSAL_ID,
    execution_id: EXECUTION_ID,
    revision: 1,
    based_on: basedOn.cursor,
    command_hash: "c".repeat(64),
    projection_hash: cursor.projection_hash,
    actor_id: ASSESSMENT_ACTOR_ID,
    projector_id: "engram-http/procedure-assessment",
    projector_version: "draft-1",
    recorded_at: "2026-08-06T10:00:00Z",
    effect_refinements: [
      {
        sequence: 1,
        verdict: "UNKNOWN",
        reason_code: "LATE_EVIDENCE_INCONCLUSIVE",
        evidence_refs: canonicalEvidence,
      },
    ],
    resulting_projection: currentProjection,
  };
  let request;

  const appended = await appendProcedureAssessment(
    "http://127.0.0.1:8081",
    {
      assessmentId: PROPOSAL_ID,
      immutableRun,
      basedOn,
      assessmentGateHash: ASSESSMENT_GATE_HASH,
      capability: ASSESSMENT_CAPABILITY,
      refinement: {
        sequence: 1,
        verdict: "UNKNOWN",
        evidenceRefs: [safeStopEvidence, inspectEvidence],
      },
    },
    async (url, options) => {
      request = { url, options };
      return response({
        replayed: false,
        assessment,
        access_receipt: assessmentAccessReceipt(),
        latest: {
          execution_id: EXECUTION_ID,
          cursor,
          latest_assessment: assessment,
          current_projection: currentProjection,
        },
      });
    },
  );

  assert.equal(request.url, "http://127.0.0.1:8081/v1/procedure-runs:assess");
  assert.equal(
    request.options.headers["X-Engram-Assessment-Capability"],
    ASSESSMENT_CAPABILITY,
  );
  assert.deepEqual(JSON.parse(request.options.body), {
    assessment_id: PROPOSAL_ID,
    execution_id: EXECUTION_ID,
    based_on: basedOn.cursor,
    assessment_gate_hash: ASSESSMENT_GATE_HASH,
    effect_refinements: [
      {
        sequence: 1,
        verdict: "UNKNOWN",
        reason_code: "LATE_EVIDENCE_INCONCLUSIVE",
        evidence_refs: canonicalEvidence,
      },
    ],
  });
  assert.equal(appended.replayed, false);
  assert.equal(appended.assessment.assessment_id, PROPOSAL_ID);
  assert.equal(
    appended.access_receipt.receipt.assessment_gate_hash,
    ASSESSMENT_GATE_HASH,
  );
  assert.equal(appended.snapshot.cursor.revision, 1);
  assert.equal(appended.snapshot.run.operator_projection.revision, 1);
  assert.equal(immutableRun.operator_projection.revision, 0);
});

test("Procedure Inspector preserves the actual latest head when an older assessment replays", async () => {
  const fixtures = assessmentHistoryFixtures();
  const basedOn = {
    execution_id: EXECUTION_ID,
    cursor: fixtures.firstAssessment.based_on,
    latest_assessment: null,
    current_projection: fixtures.immutableRun.operator_projection,
  };

  const replay = await appendProcedureAssessment(
    "http://127.0.0.1:8081",
    {
      assessmentId: fixtures.firstAssessment.assessment_id,
      immutableRun: fixtures.immutableRun,
      basedOn,
      assessmentGateHash: ASSESSMENT_GATE_HASH,
      capability: ASSESSMENT_CAPABILITY,
      refinement: {
        sequence: 1,
        verdict: "UNKNOWN",
        evidenceRefs: fixtures.evidence,
      },
    },
    async () =>
      response({
        replayed: true,
        assessment: fixtures.firstAssessment,
        access_receipt: null,
        latest: {
          execution_id: EXECUTION_ID,
          cursor: fixtures.secondCursor,
          latest_assessment: fixtures.secondAssessment,
          current_projection: fixtures.secondProjection,
        },
      }),
  );

  assert.equal(replay.assessment.revision, 1);
  assert.equal(replay.access_receipt, null);
  assert.equal(replay.snapshot.cursor.revision, 2);
  assert.equal(replay.snapshot.latest_assessment.revision, 2);
});

test("live Procedure Inspector creates a deterministic-shape UUIDv7 assessment identity", () => {
  const assessmentId = generateProcedureAssessmentId({
    now: 0x019400000000,
    cryptography: {
      getRandomValues(bytes) {
        bytes.fill(0xab);
        return bytes;
      },
    },
  });

  assert.equal(assessmentId, "01940000-0000-7bab-abab-abababababab");
});

test("Procedure Inspector requires a fresh workspace after an assessment gate conflict", () => {
  assert.equal(
    procedureAssessmentRequiresFreshWorkspace({
      apiError: { code: "ENGRAM_ASSESSMENT_GATE_STALE" },
    }),
    true,
  );
});

test("live Procedure Inspector blocks competing actions while an exact assessment retry is pending", () => {
  const effectSequence = { disabled: false };
  const verdict = { disabled: false };
  const evidence = [{ disabled: false }, { disabled: false }];
  const apiInput = { disabled: false };
  const capabilityInput = { disabled: false };
  const competingActions = [{ disabled: false }, { disabled: false }];
  const submit = { textContent: "Append post-run assessment" };
  const attributes = {};
  const form = {
    dataset: {},
    elements: { effectSequence, verdict },
    setAttribute(name, value) {
      attributes[name] = value;
    },
    querySelectorAll(selector) {
      assert.equal(selector, 'input[name="evidenceRef"]');
      return evidence;
    },
    querySelector(selector) {
      assert.equal(selector, 'button[type="submit"]');
      return submit;
    },
  };

  setProcedureAssessmentPending(form, apiInput, true, competingActions, [
    capabilityInput,
  ]);

  assert.equal(form.dataset.pending, "true");
  assert.equal(attributes["aria-busy"], "true");
  assert.equal(submit.textContent, "Retry exact post-run assessment");
  assert.ok(
    [
      effectSequence,
      verdict,
      ...evidence,
      apiInput,
      capabilityInput,
      ...competingActions,
    ].every((control) => control.disabled),
  );

  setProcedureAssessmentPending(form, apiInput, false, competingActions, [
    capabilityInput,
  ]);

  assert.equal(form.dataset.pending, "false");
  assert.equal(attributes["aria-busy"], "false");
  assert.equal(submit.textContent, "Append post-run assessment");
  assert.ok(
    [
      effectSequence,
      verdict,
      ...evidence,
      apiInput,
      capabilityInput,
      ...competingActions,
    ].every((control) => !control.disabled),
  );
});

test("clearing idle assessment state does not release controls owned by another request", () => {
  const effectSequence = { disabled: false };
  const verdict = { disabled: false };
  const evidence = [{ disabled: false }];
  const apiInput = { disabled: true };
  const competingActions = [{ disabled: true }, { disabled: true }];
  const submit = { textContent: "Append post-run assessment" };
  const form = {
    dataset: { pending: "false" },
    elements: { effectSequence, verdict },
    setAttribute() {},
    querySelectorAll(selector) {
      assert.equal(selector, 'input[name="evidenceRef"]');
      return evidence;
    },
    querySelector(selector) {
      assert.equal(selector, 'button[type="submit"]');
      return submit;
    },
  };

  setProcedureAssessmentPending(form, apiInput, false, competingActions);

  assert.equal(apiInput.disabled, true);
  assert.ok(competingActions.every((action) => action.disabled));
  assert.equal(form.dataset.pending, "false");
});

test("live Procedure Inspector rejects unavailable identity and invalid refinement inputs before dispatch", async () => {
  assert.throws(
    () =>
      generateProcedureAssessmentId({
        now: 0x019400000000,
        cryptography: null,
      }),
    /secure browser randomness/i,
  );

  const immutableRun = cancelledRunWithOperatorProjection();
  const basedOn = {
    execution_id: EXECUTION_ID,
    cursor: { revision: 0, projection_hash: "b".repeat(64) },
    latest_assessment: null,
    current_projection: immutableRun.operator_projection,
    run: structuredClone(immutableRun),
  };
  let dispatchCount = 0;
  const fetcher = async () => {
    dispatchCount += 1;
    throw new Error("must not dispatch");
  };

  await assert.rejects(
    appendProcedureAssessment(
      "http://127.0.0.1:8081",
      {
        assessmentId: PROPOSAL_ID,
        immutableRun,
        basedOn,
        assessmentGateHash: ASSESSMENT_GATE_HASH,
        capability: ASSESSMENT_CAPABILITY,
        refinement: { sequence: 1, verdict: "UNKNOWN", evidenceRefs: [] },
      },
      fetcher,
    ),
    /must contain revision-0 evidence/i,
  );
  await assert.rejects(
    appendProcedureAssessment(
      "http://127.0.0.1:8081",
      {
        assessmentId: PROPOSAL_ID,
        immutableRun,
        basedOn,
        assessmentGateHash: ASSESSMENT_GATE_HASH,
        capability: ASSESSMENT_CAPABILITY,
        refinement: {
          sequence: 99,
          verdict: "UNKNOWN",
          evidenceRefs: [
            immutableRun.operator_projection.effects[0].evidence_refs[0],
          ],
        },
      },
      fetcher,
    ),
    /must name an existing effect/i,
  );
  assert.equal(dispatchCount, 0);
});

test("live Procedure Inspector rejects a later projection that rewrites revision-zero facts", async () => {
  const immutableRun = cancelledRunWithOperatorProjection();
  const currentProjection = structuredClone(immutableRun.operator_projection);
  currentProjection.revision = 1;
  currentProjection.effects[0].effect = "rewritten($item)";
  const cursor = { revision: 1, projection_hash: "a".repeat(64) };

  await assert.rejects(
    latestProcedureProjection(
      "http://127.0.0.1:8081",
      {
        executionId: EXECUTION_ID,
        immutableRun,
        capability: ASSESSMENT_CAPABILITY,
      },
      async () =>
        response({
          execution_id: EXECUTION_ID,
          cursor,
          latest_assessment: {
            assessment_id: PROPOSAL_ID,
            execution_id: EXECUTION_ID,
            revision: 1,
            based_on: { revision: 0, projection_hash: "b".repeat(64) },
            command_hash: "c".repeat(64),
            projection_hash: cursor.projection_hash,
            actor_id: DECISION_ID,
            projector_id: "engram-http/procedure-assessment",
            projector_version: "draft-1",
            recorded_at: "2026-08-06T10:00:00Z",
            effect_refinements: [
              {
                sequence: 1,
                verdict: currentProjection.effects[0].verdict,
                reason_code: "LATE_EVIDENCE_SUPPORTS_EFFECT",
                evidence_refs: currentProjection.effects[0].evidence_refs,
              },
            ],
            resulting_projection: currentProjection,
          },
          current_projection: currentProjection,
        }),
    ),
    /preserve immutable revision-0|may change only existing effect/i,
  );
});

test("live Procedure Inspector rejects later evidence that reverses revision-zero order", async () => {
  const immutableRun = cancelledRunWithOperatorProjection();
  const currentProjection = structuredClone(immutableRun.operator_projection);
  const safeStopEvidence = currentProjection.termination.evidence_ref;
  const inspectEvidence = currentProjection.effects[0].evidence_refs[0];
  const reversedEvidence = [safeStopEvidence, inspectEvidence];
  currentProjection.revision = 1;
  currentProjection.effects[0].verdict = "UNKNOWN";
  currentProjection.effects[0].reason_code = "LATE_EVIDENCE_INCONCLUSIVE";
  currentProjection.effects[0].evidence_refs = reversedEvidence;
  currentProjection.compensation.reason_codes = [
    "EFFECTS_UNRESOLVED",
    "NO_COMPENSATION_POLICY_DECISION",
  ];
  const cursor = { revision: 1, projection_hash: "a".repeat(64) };

  await assert.rejects(
    latestProcedureProjection(
      "http://127.0.0.1:8081",
      {
        executionId: EXECUTION_ID,
        immutableRun,
        capability: ASSESSMENT_CAPABILITY,
      },
      async () =>
        response({
          execution_id: EXECUTION_ID,
          cursor,
          latest_assessment: {
            assessment_id: PROPOSAL_ID,
            execution_id: EXECUTION_ID,
            revision: 1,
            based_on: { revision: 0, projection_hash: "b".repeat(64) },
            command_hash: "c".repeat(64),
            projection_hash: cursor.projection_hash,
            actor_id: DECISION_ID,
            projector_id: "engram-http/procedure-assessment",
            projector_version: "draft-1",
            recorded_at: "2026-08-06T10:00:00Z",
            effect_refinements: [
              {
                sequence: 1,
                verdict: currentProjection.effects[0].verdict,
                reason_code: currentProjection.effects[0].reason_code,
                evidence_refs: reversedEvidence,
              },
            ],
            resulting_projection: currentProjection,
          },
          current_projection: currentProjection,
        }),
    ),
    /revision-0 evidence order/i,
  );
});

test("live Procedure Inspector exposes aggregate uncertainty beyond named effect rows", () => {
  const run = completedRunWithOperatorProjection();
  run.status = "OUTCOME_UNKNOWN";
  run.outcome.status = "OUTCOME_UNKNOWN";
  run.operator_projection.effect_verdict_at_termination = "UNKNOWN";
  run.operator_projection.compensation.reason_codes = [
    "ACHIEVED_EFFECTS_REMAIN",
    "EFFECTS_UNRESOLVED",
    "NO_COMPENSATION_POLICY_DECISION",
  ];

  const html = renderProcedureRun(run);

  assert.ok(html.includes("Terminal effect quality: UNKNOWN"));
  assert.ok(html.includes("4 achieved · 0 not achieved · 0 unknown"));
});

test("live Procedure Inspector keeps a conflicting observed effect unknown", () => {
  const run = cancelledRunWithOperatorProjection();
  const conflictEvidence = `fixture://${EXECUTION_ID}/robot_b/grasp/1`;
  run.steps[1].observed_effects = ["held($item)"];
  run.outcome.observed_effects = ["identity_verified($item)", "held($item)"];
  run.outcome.evidence_refs = [
    `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
    conflictEvidence,
    `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
  ];
  run.operator_projection.effects[1].evidence_refs = [conflictEvidence];

  const html = renderProcedureRun(run);

  assert.ok(html.includes("1 achieved · 0 not achieved · 3 unknown"));
  assert.match(
    html,
    /held\(\$item\)[\s\S]*UNKNOWN[\s\S]*EFFECT EVIDENCE UNRESOLVED/,
  );
});

test("live Procedure Inspector rejects conflict-only evidence promoted to achieved", () => {
  const run = cancelledRunWithOperatorProjection();
  const conflictEvidence = `fixture://${EXECUTION_ID}/robot_b/grasp/1`;
  run.steps[1].observed_effects = ["held($item)"];
  run.outcome.observed_effects = ["identity_verified($item)", "held($item)"];
  run.outcome.evidence_refs = [
    `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
    conflictEvidence,
    `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
  ];
  run.operator_projection.effects[1] = {
    ...run.operator_projection.effects[1],
    verdict: "ACHIEVED",
    reason_code: "EXPECTED_EFFECT_OBSERVED",
    evidence_refs: [conflictEvidence],
  };

  assert.throws(
    () => renderProcedureRun(run),
    /expected effect verdict and reason must match its exact terminal evidence matrix/i,
  );
});

test("live Procedure Inspector rejects achieved aggregate with unresolved expected effects", () => {
  const run = cancelledRunWithOperatorProjection();
  run.operator_projection.effect_verdict_at_termination = "ACHIEVED";

  assert.throws(
    () => renderProcedureRun(run),
    /aggregate ACHIEVED requires every expected effect to be ACHIEVED/i,
  );
});

test("live Procedure Inspector rejects unobserved effect matrix drift", () => {
  const unattempted = cancelledRunWithOperatorProjection();
  unattempted.operator_projection.effects[2].reason_code =
    "EFFECT_EVIDENCE_UNRESOLVED";

  const attempted = cancelledRunWithOperatorProjection();
  attempted.operator_projection.effects[1].reason_code =
    "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED";

  const completedUnknown = completedRunWithOperatorProjection();
  completedUnknown.status = "OUTCOME_UNKNOWN";
  completedUnknown.outcome.status = "OUTCOME_UNKNOWN";
  completedUnknown.steps[3] = {
    ...completedUnknown.steps[3],
    status: "OUTCOME_UNKNOWN",
    observed_effects: [],
    checkpoint: null,
    recovery: null,
  };
  completedUnknown.outcome.observed_effects =
    completedUnknown.outcome.observed_effects.slice(0, -1);
  completedUnknown.operator_projection.effect_verdict_at_termination =
    "UNKNOWN";
  completedUnknown.operator_projection.effects[3] = {
    ...completedUnknown.operator_projection.effects[3],
    verdict: "UNKNOWN",
    reason_code: "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
  };
  completedUnknown.operator_projection.compensation.reason_codes = [
    "ACHIEVED_EFFECTS_REMAIN",
    "EFFECTS_UNRESOLVED",
    "NO_COMPENSATION_POLICY_DECISION",
  ];

  for (const run of [unattempted, attempted, completedUnknown]) {
    assert.throws(
      () => renderProcedureRun(run),
      /expected effect verdict and reason must match its exact terminal evidence matrix/i,
    );
  }
});

test("live Procedure Inspector rejects drift from the locked operator projection vocabulary", () => {
  const invalidCases = [
    {
      mutate: (projection) => {
        projection.schema_version = 2;
      },
      error: /schema_version must be 1/,
    },
    {
      mutate: (projection) => {
        projection.termination.kind = "STOPPED";
      },
      error: /supported termination status/,
    },
    {
      mutate: (projection) => {
        projection.effects[0].verdict = "FAILED";
      },
      error: /supported effect verdict status/,
    },
    {
      mutate: (projection) => {
        projection.effects[0].reason_code = "ATTEMPT_FAILED";
      },
      error: /supported ACHIEVED effect reason status/,
    },
    {
      mutate: (projection) => {
        projection.compensation.needed = "YES";
      },
      error: /compensation must remain UNKNOWN and unauthorized/,
    },
    {
      mutate: (projection) => {
        projection.compensation.reason_codes = ["ACHIEVED_EFFECTS_REMAIN"];
      },
      error: /reason_codes must exactly match its effect verdicts/,
    },
    {
      mutate: (projection) => {
        projection.compensation.reason_codes.splice(1, 1);
      },
      error: /reason_codes must exactly match its effect verdicts/,
    },
    {
      mutate: (projection) => {
        projection.effects[3].expected = false;
      },
      error: /unexpected effect must be ACHIEVED/,
    },
    {
      mutate: (projection) => {
        projection.effects[0].effect = "arbitrary_effect($item)";
      },
      error: /expected effects must preserve binding order/,
    },
    {
      mutate: (projection) => {
        projection.effects[0].effect = projection.effects[1].effect;
      },
      error: /must not repeat an effect/,
    },
    {
      mutate: (projection) => {
        projection.late_evidence.may_change.pop();
      },
      error: /may_change must match the supported ordered values/,
    },
    {
      mutate: (projection) => {
        projection.late_evidence.cannot_change[2] = "RECORDED_SAFE_STOP";
      },
      error: /cannot_change must match the supported ordered values/,
    },
  ];

  for (const { mutate, error } of invalidCases) {
    const run = cancelledRunWithOperatorProjection();
    mutate(run.operator_projection);
    assert.throws(() => renderProcedureRun(run), error);
  }
});

test("live Procedure Inspector preserves the legacy cancellation fallback without a projection", () => {
  const html = renderProcedureRun(cancelledProcessRun());

  assert.doesNotMatch(html, /class="operator-projection"/);
  assert.ok(html.includes("PARTIAL OUTCOME"));
  assert.ok(html.includes("SAFE STOP VERIFIED"));
});

test("live Procedure Inspector accepts cancellation after every binding completed", () => {
  const run = cancelledProcessRun();
  const completed = robotBRun();
  run.steps = completed.steps;
  run.outcome.observed_effects = completed.outcome.observed_effects;
  run.outcome.evidence_refs = [
    ...PROCESS_EVIDENCE_REFS,
    `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
  ];

  assert.doesNotThrow(() => renderProcedureRun(run));
});

test("live Procedure Inspector accepts a zero-effect failed prefix without step evidence", () => {
  const run = cancelledProcessRun();
  run.steps[1] = {
    ...run.steps[1],
    status: "FAILED",
    observed_effects: [],
    checkpoint: null,
    recovery: null,
  };
  run.outcome.observed_effects = ["identity_verified($item)"];
  run.outcome.evidence_refs = [
    `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
    `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
  ];

  assert.doesNotThrow(() => renderProcedureRun(run));
});

test("live Procedure Inspector preserves unmapped process evidence in OUTCOME_UNKNOWN", () => {
  const run = robotBRun();
  run.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  run.adapter_id = "engram-sim/process-fixture";
  run.adapter_version = "v4";
  run.status = "OUTCOME_UNKNOWN";
  run.steps[3] = {
    ...run.steps[3],
    status: "OUTCOME_UNKNOWN",
    observed_effects: [],
    checkpoint: null,
    recovery: null,
  };
  run.outcome.status = "OUTCOME_UNKNOWN";
  run.outcome.observed_effects = run.outcome.observed_effects.slice(0, -1);
  run.outcome.evidence_refs = PROCESS_EVIDENCE_REFS;

  assert.doesNotThrow(() => renderProcedureRun(run));
});

test("live Procedure Inspector rejects coerced and contradictory procedure receipts", () => {
  const coercedRunText = cancelledProcessRun();
  coercedRunText.idempotency_key = 7;
  assert.throws(
    () => renderProcedureRun(coercedRunText),
    /idempotency_key must be exact non-empty text/,
  );

  const coercedEvidence = cancelledProcessRun();
  coercedEvidence.outcome.evidence_refs = [7];
  assert.throws(
    () => renderProcedureRun(coercedEvidence),
    /outcome\.evidence_refs\[0\] must be exact non-empty text/,
  );

  const coercedObservedEffect = robotBRun();
  coercedObservedEffect.steps[0].observed_effects = [7];
  assert.throws(
    () => renderProcedureRun(coercedObservedEffect),
    /steps\[0\]\.observed_effects\[0\] must be exact non-empty text/,
  );

  const unknownRunStatus = robotBRun();
  unknownRunStatus.status = "STOPPED";
  assert.throws(
    () => renderProcedureRun(unknownRunStatus),
    /status must be a supported procedure run status/,
  );

  const unknownOutcomeStatus = robotBRun();
  unknownOutcomeStatus.outcome.status = "STOPPED";
  assert.throws(
    () => renderProcedureRun(unknownOutcomeStatus),
    /outcome\.status must be a supported procedure run status/,
  );

  const unknownStepStatus = robotBRun();
  unknownStepStatus.steps[0].status = "STOPPED";
  assert.throws(
    () => renderProcedureRun(unknownStepStatus),
    /steps\[0\]\.status must be a supported procedure step status/,
  );

  const successAfterCancellation = cancelledProcessRun();
  successAfterCancellation.steps[3].status = "SUCCEEDED";
  assert.throws(
    () => renderProcedureRun(successAfterCancellation),
    /CANCELLED steps must form one contiguous effect-free suffix/,
  );

  const mismatchedEffects = cancelledProcessRun();
  mismatchedEffects.outcome.observed_effects = ["held($item)"];
  assert.throws(
    () => renderProcedureRun(mismatchedEffects),
    /outcome\.observed_effects must exactly deduplicate and flatten achieved prefix effects/,
  );

  const deduplicatedEffects = cancelledProcessRun();
  deduplicatedEffects.steps[1].observed_effects.unshift(
    "identity_verified($item)",
  );
  assert.doesNotThrow(() => renderProcedureRun(deduplicatedEffects));

  const missingSafeStop = cancelledProcessRun();
  missingSafeStop.outcome.evidence_refs.pop();
  assert.throws(
    () => renderProcedureRun(missingSafeStop),
    /exact safe-stop evidence reference must be last/,
  );

  const safeStopNotLast = cancelledProcessRun();
  safeStopNotLast.outcome.evidence_refs = [
    safeStopNotLast.outcome.evidence_refs.at(-1),
    ...safeStopNotLast.outcome.evidence_refs.slice(0, -1),
  ];
  assert.throws(
    () => renderProcedureRun(safeStopNotLast),
    /exact safe-stop evidence reference must be last/,
  );

  const effectfulCancelledSuffix = cancelledProcessRun();
  effectfulCancelledSuffix.steps[2].observed_effects = [
    "robot_at($destination)",
  ];
  assert.throws(
    () => renderProcedureRun(effectfulCancelledSuffix),
    /CANCELLED steps must form one contiguous effect-free suffix/,
  );
});

test("live Procedure Inspector preserves an exact execute 503 as a reconnectable session", async () => {
  const body = reconciliationErrorBody();
  let requestError;
  try {
    await executeProcedureRun(
      "http://127.0.0.1:8081/",
      {
        proposalId: PROPOSAL_ID,
        decisionId: DECISION_ID,
        robotId: "robot_b",
        idempotencyKey: "pilot-robot-b",
      },
      async () => response(body, false, 503),
    );
  } catch (error) {
    requestError = error;
  }

  assert.equal(requestError.status, 503);
  assert.deepEqual(requestError.apiError, body.error);
  assert.deepEqual(reconciliationSessionFromError(requestError), {
    execution_id: EXECUTION_ID,
    state: { kind: "RECONCILIATION_REQUIRED", cursor: "0" },
  });

  const nonReconciliationErrors = [
    { status: 409, apiError: body.error },
    { status: 503, apiError: { ...body.error, retryable: false } },
    {
      status: 503,
      apiError: { ...body.error, code: "ENGRAM_DECISION_REJECTED" },
    },
    {
      status: 503,
      apiError: {
        ...body.error,
        related_object_ids: [EXECUTION_ID, PROPOSAL_ID],
      },
    },
    {
      status: 503,
      apiError: {
        ...body.error,
        related_object_ids: ["not-an-execution-uuid"],
      },
    },
  ];
  for (const error of nonReconciliationErrors) {
    assert.equal(reconciliationSessionFromError(error), null);
  }
});

test("live Procedure Inspector reconnects and requests cancellation through exact session endpoints", async () => {
  const calls = [];
  const running = {
    execution_id: EXECUTION_ID,
    state: {
      kind: "RUNNING",
      cursor: "9007199254740993",
      progress: emptyRobotLocalProgress(),
    },
  };
  const cancelRequested = {
    execution_id: EXECUTION_ID,
    state: {
      kind: "CANCEL_REQUESTED",
      cursor: "2",
      cancel_request_id: CANCEL_REQUEST_ID,
      progress: emptyRobotLocalProgress(),
    },
  };
  const fetcher = async (url, options) => {
    calls.push({ url, options });
    return response(calls.length === 1 ? running : cancelRequested);
  };

  assert.deepEqual(
    await reconnectProcedureRun(
      "http://127.0.0.1:8081/",
      { executionId: EXECUTION_ID, afterCursor: "9007199254740992" },
      fetcher,
    ),
    running,
  );
  assert.deepEqual(
    await cancelProcedureRun(
      "http://127.0.0.1:8081/",
      {
        executionId: EXECUTION_ID,
        cancelRequestId: CANCEL_REQUEST_ID,
        reason: "operator_requested",
      },
      fetcher,
    ),
    cancelRequested,
  );

  assert.deepEqual(calls, [
    {
      url: "http://127.0.0.1:8081/v1/procedure-runs:reconnect",
      options: {
        method: "POST",
        headers: {
          Accept: "application/json",
          "Content-Type": "application/json",
        },
        body: JSON.stringify({
          execution_id: EXECUTION_ID,
          after_cursor: "9007199254740992",
        }),
      },
    },
    {
      url: "http://127.0.0.1:8081/v1/procedure-runs:cancel",
      options: {
        method: "POST",
        headers: {
          Accept: "application/json",
          "Content-Type": "application/json",
        },
        body: JSON.stringify({
          execution_id: EXECUTION_ID,
          cancel_request_id: CANCEL_REQUEST_ID,
          reason: "operator_requested",
        }),
      },
    },
  ]);
});

test("live Procedure Inspector bounds cancellation reasons by UTF-8 bytes", async () => {
  const acceptedReason = `${"界".repeat(85)}a`;
  const rejectedReason = `${acceptedReason}b`;
  const calls = [];
  const cancelRequested = {
    execution_id: EXECUTION_ID,
    state: {
      kind: "CANCEL_REQUESTED",
      cursor: "2",
      cancel_request_id: CANCEL_REQUEST_ID,
      progress: emptyRobotLocalProgress(),
    },
  };
  const fetcher = async (url, options) => {
    calls.push({ url, options });
    return response(cancelRequested);
  };

  await cancelProcedureRun(
    "http://127.0.0.1:8081/",
    {
      executionId: EXECUTION_ID,
      cancelRequestId: CANCEL_REQUEST_ID,
      reason: acceptedReason,
    },
    fetcher,
  );
  await assert.rejects(
    cancelProcedureRun(
      "http://127.0.0.1:8081/",
      {
        executionId: EXECUTION_ID,
        cancelRequestId: CANCEL_REQUEST_ID,
        reason: rejectedReason,
      },
      fetcher,
    ),
    /at most 256 UTF-8 bytes/,
  );

  assert.equal(calls.length, 1);
  assert.deepEqual(JSON.parse(calls[0].options.body), {
    execution_id: EXECUTION_ID,
    cancel_request_id: CANCEL_REQUEST_ID,
    reason: acceptedReason,
  });
});

test("live Procedure Inspector renders durable active progress without inventing an Outcome", () => {
  const html = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "RUNNING",
      cursor: "1",
      progress: robotLocalProgress(),
    },
  });

  for (const value of [
    "ROBOT-LOCAL PROVISIONAL PROGRESS — NOT AN OUTCOME",
    "Durable progress version",
    "inspect_item",
    "depth_inspect",
    "Attempt 1",
    "SUCCEEDED",
    "identity_verified($item)",
    `fixture://${EXECUTION_ID}/robot_b/inspect_item/1`,
    "FAILED",
    "grasp_failed",
    "open_gripper",
    "alternative_grasp",
    "CHECKPOINT PASSED",
  ]) {
    assert.ok(html.includes(value), `active progress must render ${value}`);
  }
  assert.doesNotMatch(
    html,
    /class="run-outcome"|FINAL STATUS|SAFE STOP VERIFIED/,
  );

  const cancelHtml = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "CANCEL_REQUESTED",
      cursor: "2",
      cancel_request_id: CANCEL_REQUEST_ID,
      progress: robotLocalProgress(),
    },
  });
  assert.ok(cancelHtml.includes("ROBOT-LOCAL PROVISIONAL PROGRESS"));
  assert.ok(cancelHtml.includes("identity_verified($item)"));
  assert.doesNotMatch(
    cancelHtml,
    /class="run-outcome"|FINAL STATUS|SAFE STOP VERIFIED/,
  );
});

test("live Procedure Inspector requires progress only for confirmed active states", () => {
  assert.doesNotThrow(() =>
    renderProcedureSession({
      execution_id: EXECUTION_ID,
      state: {
        kind: "RUNNING",
        cursor: "9007199254740993",
        progress: emptyRobotLocalProgress(),
      },
    }),
  );
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: { kind: "RUNNING", cursor: "1" },
      }),
    /must carry robot-local progress/i,
  );
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: {
          kind: "RECONCILIATION_REQUIRED",
          cursor: "0",
          progress: emptyRobotLocalProgress(),
        },
      }),
    /must not expose unconfirmed active progress/i,
  );
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: {
          kind: "TERMINAL",
          cursor: "0",
          progress: emptyRobotLocalProgress(),
          receipt: robotBRun(),
        },
      }),
    /must use its receipt, not active progress/i,
  );
});

test("live Procedure Inspector rejects terminal fields on every nonterminal state", () => {
  const nonterminalStates = [
    {
      kind: "RUNNING",
      cursor: "1",
      progress: emptyRobotLocalProgress(),
    },
    {
      kind: "CANCEL_REQUESTED",
      cursor: "2",
      cancel_request_id: CANCEL_REQUEST_ID,
      progress: emptyRobotLocalProgress(),
    },
    { kind: "RECONCILIATION_REQUIRED", cursor: "0" },
  ];

  for (const state of nonterminalStates) {
    for (const field of ["receipt", "outcome"]) {
      assert.throws(
        () =>
          renderProcedureSession({
            execution_id: EXECUTION_ID,
            state: { ...state, [field]: {} },
          }),
        new RegExp(`nonterminal state must not carry ${field}`, "i"),
      );
    }
  }
});

test("live Procedure Inspector rejects malformed or terminal-only active progress", () => {
  const invalidProgress = [
    { ...robotLocalProgress(), source: "CENTRAL" },
    { ...robotLocalProgress(), provisional: false },
    { ...robotLocalProgress(), version: "03" },
    { ...robotLocalProgress(), version: "5" },
    {
      ...robotLocalProgress(),
      items: robotLocalProgress().items.map((item, index) =>
        index === 2 ? { ...item, sequence: 9 } : item,
      ),
    },
    {
      ...robotLocalProgress(),
      items: [
        {
          kind: "POSTCONDITION",
          sequence: 1,
          expected_effect: "located_in($item,$destination)",
          passed: true,
        },
      ],
      version: "1",
    },
    {
      ...robotLocalProgress(),
      items: [
        {
          kind: "SAFE_STOP",
          sequence: 1,
          cancellation_id: CANCEL_REQUEST_ID,
          evidence_ref: `fixture://${EXECUTION_ID}/robot_b/safe-stop/${CANCEL_REQUEST_ID}`,
        },
      ],
      version: "1",
    },
  ];

  for (const progress of invalidProgress) {
    assert.throws(() =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: { kind: "RUNNING", cursor: "1", progress },
      }),
    );
  }
});

test("live Procedure Inspector replaces the complete active progress snapshot", () => {
  const first = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: { kind: "RUNNING", cursor: "1", progress: robotLocalProgress() },
  });
  const replacement = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "RUNNING",
      cursor: "1",
      progress: emptyRobotLocalProgress(),
    },
  });

  assert.ok(first.includes("inspect_item"));
  assert.ok(replacement.includes("Durable progress version <code>0</code>"));
  assert.ok(replacement.includes("No robot-local progress items"));
  assert.doesNotMatch(replacement, /inspect_item|identity_verified/);
});

test("live Procedure Inspector announces active progress independently of lifecycle cursor", () => {
  const running = procedureSessionAnnouncement({
    execution_id: EXECUTION_ID,
    state: {
      kind: "RUNNING",
      cursor: "1",
      progress: robotLocalProgress(),
    },
  });
  const cancelRequested = procedureSessionAnnouncement({
    execution_id: EXECUTION_ID,
    state: {
      kind: "CANCEL_REQUESTED",
      cursor: "2",
      cancel_request_id: CANCEL_REQUEST_ID,
      progress: robotLocalProgress(),
    },
  });

  assert.match(running, /cursor 1/);
  assert.match(running, /progress version 3 contains 4 items/i);
  assert.match(cancelRequested, /cursor 2/);
  assert.match(cancelRequested, /progress version 3 contains 4 items/i);
});

test("live Procedure Inspector renders every lifecycle state without inventing an Outcome", () => {
  const running = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "RUNNING",
      cursor: "9007199254740993",
      progress: emptyRobotLocalProgress(),
    },
  });
  const cancelRequested = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "CANCEL_REQUESTED",
      cursor: "2",
      cancel_request_id: CANCEL_REQUEST_ID,
      progress: emptyRobotLocalProgress(),
    },
  });
  const cancelPendingRuntimeAck = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "CANCEL_REQUESTED",
      cursor: "1",
      cancel_request_id: CANCEL_REQUEST_ID,
      progress: emptyRobotLocalProgress(),
    },
  });
  const reconciliation = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: { kind: "RECONCILIATION_REQUIRED", cursor: "0" },
  });
  const terminal = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: { kind: "TERMINAL", cursor: "0", receipt: robotBRun() },
  });

  assert.ok(running.includes("RUNNING"));
  assert.ok(running.includes("9007199254740993"));
  assert.ok(cancelRequested.includes("CANCEL_REQUESTED"));
  assert.ok(cancelRequested.includes(CANCEL_REQUEST_ID));
  assert.ok(cancelRequested.includes("SAFE STOP NOT YET VERIFIED"));
  assert.match(
    cancelPendingRuntimeAck,
    /Cursor 1 means the latest robot-local observation still precedes STOP_REQUESTED/,
  );
  assert.ok(reconciliation.includes("RECONCILIATION_REQUIRED"));
  assert.ok(reconciliation.includes("START REMAINS UNCONFIRMED"));
  for (const nonterminal of [
    running,
    cancelRequested,
    cancelPendingRuntimeAck,
    reconciliation,
  ]) {
    assert.ok(nonterminal.includes(EXECUTION_ID));
    assert.doesNotMatch(nonterminal, /class="run-outcome"|FINAL STATUS/);
  }
  assert.doesNotMatch(cancelRequested, /CANCELLED/);

  assert.ok(terminal.includes("TERMINAL"));
  assert.ok(terminal.includes("TERMINAL CURSOR <code>0</code>"));
  assert.ok(terminal.includes(`class="run-outcome"`));
  assert.ok(terminal.includes(OUTCOME_ID));
  assert.ok(terminal.includes("SUCCEEDED"));

  const completedAfterCancel = robotBRun();
  completedAfterCancel.capability =
    "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  completedAfterCancel.adapter_id = "engram-sim/process-fixture";
  completedAfterCancel.adapter_version = "v4";
  completedAfterCancel.outcome.evidence_refs = PROCESS_EVIDENCE_REFS;
  const completionWon = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "TERMINAL",
      cursor: "2",
      cancel_request_id: CANCEL_REQUEST_ID,
      receipt: completedAfterCancel,
    },
  });
  assert.ok(completionWon.includes(CANCEL_REQUEST_ID));
  assert.ok(
    completionWon.includes("verified terminal receipt remains authoritative"),
  );
  assert.ok(completionWon.includes("SUCCEEDED"));
});

test("live Procedure Inspector enforces terminal process lifecycle cursors", () => {
  const processRun = robotBRun();
  processRun.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  processRun.adapter_id = "engram-sim/process-fixture";
  processRun.adapter_version = "v4";
  processRun.outcome.evidence_refs = PROCESS_EVIDENCE_REFS;

  for (const status of ["SUCCEEDED", "FAILED", "OUTCOME_UNKNOWN"]) {
    const receipt = structuredClone(processRun);
    receipt.status = status;
    receipt.outcome.status = status;
    assert.doesNotThrow(() =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: { kind: "TERMINAL", cursor: "2", receipt },
      }),
    );
    for (const cursor of ["0", "3"]) {
      assert.throws(
        () =>
          renderProcedureSession({
            execution_id: EXECUTION_ID,
            state: { kind: "TERMINAL", cursor, receipt },
          }),
        new RegExp(`Terminal ${status} process-fixture cursor must be 2`),
      );
    }
  }
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: {
          kind: "TERMINAL",
          cursor: "2",
          cancel_request_id: CANCEL_REQUEST_ID,
          receipt: cancelledProcessRun(),
        },
      }),
    /Terminal CANCELLED process-fixture cursor must be 3/,
  );
});

test("live Procedure Inspector keeps durable cancellation intent visible during reconciliation", () => {
  const reconciliation = renderProcedureSession({
    execution_id: EXECUTION_ID,
    state: {
      kind: "RECONCILIATION_REQUIRED",
      cursor: "0",
      cancel_request_id: CANCEL_REQUEST_ID,
    },
  });

  assert.ok(reconciliation.includes(CANCEL_REQUEST_ID));
  assert.match(reconciliation, /central cancellation intent is durable/i);
  assert.match(
    reconciliation,
    /runtime acknowledgement and the execution start state remain unconfirmed/i,
  );
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: {
          kind: "RECONCILIATION_REQUIRED",
          cursor: "0",
          cancel_request_id: "not-a-cancellation-uuid",
        },
      }),
    /state\.cancel_request_id must be a canonical UUIDv7/,
  );
});

test("live Procedure Inspector rejects cancellation state without its durable request ID", () => {
  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: {
          kind: "CANCEL_REQUESTED",
          cursor: "2",
          progress: emptyRobotLocalProgress(),
        },
      }),
    /CANCEL_REQUESTED state must carry its exact cancel_request_id/,
  );
});

test("live Procedure Inspector rejects a terminal session whose receipt and Outcome disagree", () => {
  const receipt = robotBRun();
  receipt.outcome.status = "CANCELLED";

  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: { kind: "TERMINAL", cursor: "0", receipt },
      }),
    /outcome\.status must match the procedure run status/,
  );
});

test("live Procedure Inspector rejects missing or noncanonical reconnect cursors", async () => {
  for (const afterCursor of [undefined, "01", "-1", "18446744073709551616"]) {
    await assert.rejects(
      reconnectProcedureRun("http://127.0.0.1:8081/", {
        executionId: EXECUTION_ID,
        afterCursor,
      }),
      /cursor.*canonical unsigned 64-bit decimal string/i,
    );
  }

  assert.throws(
    () =>
      renderProcedureSession({
        execution_id: EXECUTION_ID,
        state: { kind: "TERMINAL", receipt: robotBRun() },
      }),
    /cursor.*canonical unsigned 64-bit decimal string/i,
  );
});

test("live Procedure Inspector rejects safe and unsafe numeric wire cursors", async () => {
  for (const cursor of [1, Number.MAX_SAFE_INTEGER + 1]) {
    await assert.rejects(
      reconnectProcedureRun(
        "http://127.0.0.1:8081/",
        { executionId: EXECUTION_ID, afterCursor: cursor },
        async () => {
          throw new Error("numeric cursor reached fetch");
        },
      ),
      /cursor.*canonical unsigned 64-bit decimal string/i,
    );
    assert.throws(
      () =>
        renderProcedureSession({
          execution_id: EXECUTION_ID,
          state: {
            kind: "RUNNING",
            cursor,
            progress: emptyRobotLocalProgress(),
          },
        }),
      /cursor.*canonical unsigned 64-bit decimal string/i,
    );
  }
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
  run.adapter_version = "v4";
  run.outcome.evidence_refs = PROCESS_EVIDENCE_REFS;

  const html = renderProcedureRun(run);

  assert.ok(html.includes("OUT-OF-PROCESS SIMULATED TWO-EMBODIMENT PILOT"));
  assert.ok(html.includes("engram-sim/process-fixture"));
  assert.ok(html.includes("v4"));
  assert.ok(html.includes("SOFTWARE FIXTURE — NOT A REAL ROBOT"));
  assert.ok(html.includes("SYNTHETIC EVIDENCE REFERENCES"));
  for (const reference of PROCESS_EVIDENCE_REFS) {
    assert.ok(
      html.includes(reference),
      `missing fixture reference: ${reference}`,
    );
  }
  assert.ok(!html.includes("EXTERNAL ROBOT-LOCAL PROCESS"));

  run.adapter_version = "v0";
  assert.throws(
    () => renderProcedureRun(run),
    /engram-sim\/process-fixture@v4/,
  );
});

test("live Procedure Inspector distinguishes robot-local recovery from central replay", () => {
  const recovered = robotBRun(false, true);
  recovered.capability = "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  recovered.adapter_id = "engram-sim/process-fixture";
  recovered.adapter_version = "v4";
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
  run.adapter_version = "v4";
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
  run.adapter_version = "v4";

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
