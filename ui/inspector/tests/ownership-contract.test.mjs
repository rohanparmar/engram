import assert from "node:assert/strict";
import test from "node:test";

import {
  projectOwnership,
  refreshOwnership,
  renderOwnershipTrace,
} from "../app/ownership/app.js";

const SUBJECT_ID = "01930000-0000-7000-8000-000000000601";
const ALICE_ID = "01930000-0000-7000-8000-000000000602";
const BOB_ID = "01930000-0000-7000-8000-000000000603";
const ALICE_CLAIM_ID = "01930000-0000-7000-8000-000000000701";
const BOB_CLAIM_ID = "01930000-0000-7000-8000-000000000702";
const BELIEF_ID = "01930000-0000-7000-8000-000000000801";
const ALICE_EVENT_ID = "01930000-0000-7000-8000-000000000401";
const BOB_EVENT_ID = "01930000-0000-7000-8000-000000000402";
const WORLD_AT = "2026-08-15T12:34:56.123456789Z";

function response(body, ok = true, status = 200) {
  return {
    ok,
    status,
    async json() {
      return body;
    },
  };
}

function projectedOwnership() {
  return {
    outcome: "PROJECTED",
    subject: {
      entity_id: SUBJECT_ID,
      display_name: "Blue mug",
      status: "ACTIVE",
    },
    belief: {
      belief_id: BELIEF_ID,
      predicate: "owned_by",
      status: "PROVISIONAL",
      selected_owner: { entity_id: BOB_ID, display_name: "Bob" },
      alternative_owners: [{ entity_id: ALICE_ID, display_name: "Alice" }],
      probability: "0.91",
      valid_from: "2026-08-10T09:00:00.000000001Z",
      valid_to: null,
      computed_at: "2026-08-15T12:34:56.123456780Z",
      projection_version: "engram-state/ownership-projector-v0",
      adjudicator_version: "engram-state/ownership-adjudicator-v0",
    },
    claims: [
      {
        claim_id: ALICE_CLAIM_ID,
        owner: { entity_id: ALICE_ID, display_name: "Alice" },
        valid_from: "2026-08-01T09:00:00.000000001Z",
        valid_to: "2026-08-10T09:00:00.000000001Z",
        recorded_at: "2026-08-12T08:00:00.000000004Z",
        source_event_id: ALICE_EVENT_ID,
        initial_confidence: "0.82",
        relationship: "CONTRADICTS",
        verdict: "SUPPORT",
        reason_codes: ["SUPERSEDED_AT_LATER_WORLD_TIME"],
      },
      {
        claim_id: BOB_CLAIM_ID,
        owner: { entity_id: BOB_ID, display_name: "Bob" },
        valid_from: "2026-08-10T09:00:00.000000001Z",
        valid_to: null,
        recorded_at: "2026-08-10T09:00:00.000000003Z",
        source_event_id: BOB_EVENT_ID,
        initial_confidence: "0.94",
        relationship: "SUPPORTS",
        verdict: "SUPPORT",
        reason_codes: ["VALID_OWNERSHIP_TRANSFER"],
      },
    ],
    history: [
      {
        status: "PROVISIONAL",
        selected_owner: { entity_id: ALICE_ID, display_name: "Alice" },
        alternative_owners: [],
        valid_from: "2026-08-01T09:00:00.000000001Z",
        valid_to: "2026-08-10T09:00:00.000000001Z",
        supporting_claim_ids: [ALICE_CLAIM_ID],
        contradicting_claim_ids: [],
      },
      {
        status: "PROVISIONAL",
        selected_owner: { entity_id: BOB_ID, display_name: "Bob" },
        alternative_owners: [{ entity_id: ALICE_ID, display_name: "Alice" }],
        valid_from: "2026-08-10T09:00:00.000000001Z",
        valid_to: null,
        supporting_claim_ids: [BOB_CLAIM_ID],
        contradicting_claim_ids: [ALICE_CLAIM_ID],
      },
    ],
  };
}

test("ownership Inspector projects, refreshes, and preserves uncertainty", async () => {
  const expected = projectedOwnership();
  const projectionCalls = [];
  const projected = await projectOwnership(
    "http://127.0.0.1:8081/",
    { subjectEntityId: SUBJECT_ID, worldAt: WORLD_AT },
    async (url, options) => {
      projectionCalls.push({ url, options });
      return response(expected);
    },
  );

  assert.deepEqual(projected, expected);
  assert.equal(projectionCalls.length, 1);
  assert.equal(
    projectionCalls[0].url,
    "http://127.0.0.1:8081/v1/ownership:project",
  );
  assert.equal(projectionCalls[0].options.method, "POST");
  assert.deepEqual(projectionCalls[0].options.headers, {
    Accept: "application/json",
    "Content-Type": "application/json",
  });
  assert.equal(
    projectionCalls[0].options.body,
    JSON.stringify({ subject_entity_id: SUBJECT_ID, world_at: WORLD_AT }),
  );

  const persistedCalls = [];
  const refreshed = await refreshOwnership(
    "http://127.0.0.1:8081/",
    SUBJECT_ID,
    async (url, options) => {
      persistedCalls.push({ url, options });
      return response(expected);
    },
  );
  assert.deepEqual(refreshed, expected);
  assert.deepEqual(persistedCalls, [
    {
      url: `http://127.0.0.1:8081/v1/ownership/${SUBJECT_ID}`,
      options: { method: "GET", headers: { Accept: "application/json" } },
    },
  ]);

  const rendered = renderOwnershipTrace(projected);
  for (const exact of [
    "Why does Engram believe this?",
    "Blue mug",
    "Alice",
    "Bob",
    BELIEF_ID,
    ALICE_CLAIM_ID,
    BOB_CLAIM_ID,
    ALICE_EVENT_ID,
    BOB_EVENT_ID,
    "2026-08-01T09:00:00.000000001Z",
    "2026-08-12T08:00:00.000000004Z",
    "2026-08-15T12:34:56.123456780Z",
    "engram-state/ownership-projector-v0",
    "engram-state/ownership-adjudicator-v0",
    "VALID OWNERSHIP TRANSFER",
    "SUPERSEDED AT LATER WORLD TIME",
    "EVENT",
    "CLAIM",
    "BELIEF",
  ]) {
    assert.match(
      rendered,
      new RegExp(exact.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
    );
  }
  assert.ok(rendered.includes(`href="../events/?event_id=${BOB_EVENT_ID}"`));
  assert.match(rendered, /Alice[\s\S]*Bob/);
  assert.doesNotMatch(rendered, /Aug 10|12:34 PM|0\.9[^14]/);

  const disputed = renderOwnershipTrace({
    ...expected,
    outcome: "DISPUTED",
    belief: {
      ...expected.belief,
      status: "DISPUTED",
      selected_owner: null,
      alternative_owners: [
        { entity_id: ALICE_ID, display_name: "Alice" },
        { entity_id: BOB_ID, display_name: "Bob" },
      ],
      probability: null,
    },
    claims: expected.claims.map((claim) => ({
      ...claim,
      relationship: "CONTRADICTS",
      verdict: "UNKNOWN",
      reason_codes: ["CONFLICTING_ACTIVE_OWNERSHIP"],
    })),
    history: [
      {
        status: "DISPUTED",
        selected_owner: null,
        alternative_owners: [
          { entity_id: ALICE_ID, display_name: "Alice" },
          { entity_id: BOB_ID, display_name: "Bob" },
        ],
        valid_from: "2026-08-10T09:00:00.000000001Z",
        valid_to: null,
        supporting_claim_ids: [],
        contradicting_claim_ids: [ALICE_CLAIM_ID, BOB_CLAIM_ID],
      },
    ],
  });
  assert.match(disputed, /Disputed/);
  assert.match(disputed, /No single owner selected/);
  assert.match(disputed, /Alice/);
  assert.match(disputed, /Bob/);
  assert.match(disputed, /CONFLICTING ACTIVE OWNERSHIP/);
  assert.doesNotMatch(disputed, /Selected owner[\s\S]*<strong>Alice/);

  const unknown = renderOwnershipTrace({
    outcome: "UNKNOWN",
    subject: {
      entity_id: SUBJECT_ID,
      display_name: "Unresolved mug",
      status: "UNRESOLVED",
    },
    belief: {
      ...expected.belief,
      status: "UNKNOWN",
      selected_owner: null,
      alternative_owners: [],
      probability: null,
      valid_from: null,
      valid_to: null,
    },
    claims: [],
    history: [],
  });
  assert.match(unknown, /Unknown/);
  assert.match(unknown, /No owner selected/);
  assert.match(unknown, /No claims returned/);
  assert.match(unknown, /No ownership history/);
});
