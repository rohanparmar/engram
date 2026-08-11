import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  canReverseHumanMerge,
  createLatestRequestGate,
  identityControlAvailability,
  openIdentityHypothesis,
  renderIdentityReceipt,
  renderMergeCandidateOptions,
  renderIdentityWorkflow,
  reverseIdentityMerge,
  submitIdentityReview,
} from "../app/identity-workflow.js";

const HYPOTHESIS_ID = "01990000-0000-7000-8000-000000000101";
const OBSERVED_ENTITY_ID = "01990000-0000-7000-8000-000000000102";
const TWIN_A_ID = "01990000-0000-7000-8000-000000000103";
const TWIN_B_ID = "01990000-0000-7000-8000-000000000104";
const OBSERVATION_EVENT_ID = "01990000-0000-7000-8000-000000000105";
const EVIDENCE_A_ID = "01990000-0000-7000-8000-000000000106";
const EVIDENCE_B_ID = "01990000-0000-7000-8000-000000000107";
const CAPABILITY = "identity-review-capability-01234567890123456789";
const RESOLUTION_ID = "01990000-0000-7000-8000-000000000108";
const RESOLUTION_EVENT_ID = "01990000-0000-7000-8000-000000000109";
const MERGE_ID = "01990000-0000-7000-8000-000000000110";
const ACTOR_ID = "01990000-0000-7000-8000-000000000111";
const CLAIM_ID = "01990000-0000-7000-8000-000000000112";
const SPLIT_ID = "01990000-0000-7000-8000-000000000113";
const COMPENSATION_EVENT_ID = "01990000-0000-7000-8000-000000000114";
const RECORDED_AT = "2026-08-12T09:10:11.123456789Z";

function unresolvedTwinFixture() {
  return {
    contract_version: "engram.identity-review/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-identity-capability/v1",
    hypothesis: {
      hypothesis_id: HYPOTHESIS_ID,
      observed_entity_id: OBSERVED_ENTITY_ID,
      observation_event_id: OBSERVATION_EVENT_ID,
      proposed_by_actor_id: ACTOR_ID,
      status: "UNRESOLVED",
      immutable: true,
      recorded_at: RECORDED_AT,
      candidates: [
        { kind: "ENTITY", entity_id: TWIN_A_ID, probability: 0.45 },
        { kind: "ENTITY", entity_id: TWIN_B_ID, probability: 0.44 },
        { kind: "NEW_ENTITY", probability: 0.11 },
      ],
      evidence_segment_ids: [EVIDENCE_A_ID, EVIDENCE_B_ID],
    },
    resolution: null,
    merge: null,
    split: null,
    receipt: null,
  };
}

function reviewedFixture(outcome, candidateEntityId = null) {
  const payload = unresolvedTwinFixture();
  payload.resolution = {
    resolution_id: RESOLUTION_ID,
    resolution_event_id: RESOLUTION_EVENT_ID,
    outcome,
    candidate_entity_id: candidateEntityId,
    reason: "Human review recorded an explicit outcome.",
    actor_id: ACTOR_ID,
    recorded_at: RECORDED_AT,
  };
  if (outcome === "MERGE_EXISTING_ENTITY") {
    payload.merge = {
      merge_id: MERGE_ID,
      decision_basis: "HUMAN",
      resolution_id: RESOLUTION_ID,
      source_entity_ids: [OBSERVED_ENTITY_ID],
      target_entity_id: candidateEntityId,
      source_event_id: RESOLUTION_EVENT_ID,
      actor_id: ACTOR_ID,
      confidence: 0.44,
      affected_claim_ids: [CLAIM_ID],
      recorded_at: RECORDED_AT,
    };
  }
  payload.receipt = {
    operation: "REVIEW",
    disposition: "APPLIED",
    record_id: RESOLUTION_ID,
  };
  return payload;
}

function reversedFixture() {
  const payload = reviewedFixture("MERGE_EXISTING_ENTITY", TWIN_B_ID);
  payload.split = {
    split_id: SPLIT_ID,
    compensates_merge_id: MERGE_ID,
    source_entity_id: TWIN_B_ID,
    target_entity_ids: [OBSERVED_ENTITY_ID],
    source_event_id: COMPENSATION_EVENT_ID,
    actor_id: ACTOR_ID,
    affected_claim_ids: [CLAIM_ID],
    recorded_at: "2026-08-12T09:15:11.123456789Z",
  };
  payload.receipt = {
    operation: "REVERSE_MERGE",
    disposition: "APPLIED",
    record_id: SPLIT_ID,
  };
  return payload;
}

function reversedAutomaticFixture() {
  const payload = unresolvedTwinFixture();
  payload.merge = {
    merge_id: MERGE_ID,
    decision_basis: "AUTOMATIC",
    resolution_id: null,
    source_entity_ids: [OBSERVED_ENTITY_ID],
    target_entity_id: TWIN_A_ID,
    source_event_id: RESOLUTION_EVENT_ID,
    actor_id: ACTOR_ID,
    confidence: 0.45,
    affected_claim_ids: [CLAIM_ID],
    recorded_at: RECORDED_AT,
  };
  payload.split = {
    split_id: SPLIT_ID,
    compensates_merge_id: MERGE_ID,
    source_entity_id: TWIN_A_ID,
    target_entity_ids: [OBSERVED_ENTITY_ID],
    source_event_id: COMPENSATION_EVENT_ID,
    actor_id: ACTOR_ID,
    affected_claim_ids: [CLAIM_ID],
    recorded_at: "2026-08-12T09:15:11.123456789Z",
  };
  return payload;
}

test("ambiguous twins remain unresolved with every candidate and NEW_ENTITY visible", async () => {
  const calls = [];
  const payload = await openIdentityHypothesis(
    "http://127.0.0.1:8081",
    HYPOTHESIS_ID,
    CAPABILITY,
    async (url, options) => {
      calls.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return unresolvedTwinFixture();
        },
      };
    },
  );

  assert.equal(
    calls[0].url,
    `http://127.0.0.1:8081/v1/identity-hypotheses/${HYPOTHESIS_ID}`,
  );
  assert.deepEqual(calls[0].options.headers, {
    Accept: "application/json",
    "X-Engram-Identity-Capability": CAPABILITY,
  });
  assert.doesNotMatch(calls[0].url, /capability/i);

  const rendered = renderIdentityWorkflow(payload);
  assert.match(rendered, /UNRESOLVED/);
  assert.match(rendered, new RegExp(TWIN_A_ID));
  assert.match(rendered, /0\.45/);
  assert.match(rendered, new RegExp(TWIN_B_ID));
  assert.match(rendered, /0\.44/);
  assert.match(rendered, /NEW ENTITY/);
  assert.match(rendered, /0\.11/);
  assert.match(rendered, new RegExp(EVIDENCE_A_ID));
  assert.match(rendered, new RegExp(EVIDENCE_B_ID));
  assert.doesNotMatch(rendered, /checked/);
  assert.doesNotMatch(rendered, /selected/);
});

test("remain unresolved posts an explicit review without an Entity candidate", async () => {
  const calls = [];
  const receipt = reviewedFixture("REMAIN_UNRESOLVED");
  const result = await submitIdentityReview(
    "http://127.0.0.1:8081",
    HYPOTHESIS_ID,
    CAPABILITY,
    {
      resolution_id: RESOLUTION_ID,
      resolution_event_id: RESOLUTION_EVENT_ID,
      outcome: "REMAIN_UNRESOLVED",
      reason: "The twins remain visually indistinguishable.",
    },
    async (url, options) => {
      calls.push({ url, options });
      return {
        ok: true,
        status: 201,
        async json() {
          return receipt;
        },
      };
    },
  );

  assert.deepEqual(result, receipt);
  assert.equal(
    calls[0].url,
    `http://127.0.0.1:8081/v1/identity-hypotheses/${HYPOTHESIS_ID}:review`,
  );
  assert.equal(calls[0].options.method, "POST");
  assert.equal(
    calls[0].options.headers["X-Engram-Identity-Capability"],
    CAPABILITY,
  );
  assert.deepEqual(JSON.parse(calls[0].options.body), {
    resolution_id: RESOLUTION_ID,
    resolution_event_id: RESOLUTION_EVENT_ID,
    outcome: "REMAIN_UNRESOLVED",
    reason: "The twins remain visually indistinguishable.",
  });
  assert.doesNotMatch(calls[0].options.body, /candidate_entity_id/);
  assert.doesNotMatch(calls[0].url, /capability/i);
  assert.doesNotMatch(calls[0].options.body, /capability/i);
});

test("a low-probability human candidate is sent only after explicit selection", async () => {
  let called = false;
  await assert.rejects(
    submitIdentityReview(
      "http://127.0.0.1:8081",
      HYPOTHESIS_ID,
      CAPABILITY,
      {
        resolution_id: RESOLUTION_ID,
        resolution_event_id: RESOLUTION_EVENT_ID,
        outcome: "MERGE_EXISTING_ENTITY",
        reason: "Human review found a matching serial marking.",
      },
      async () => {
        called = true;
      },
    ),
    /candidate_entity_id.*UUIDv7/i,
  );
  assert.equal(called, false);

  const calls = [];
  const receipt = reviewedFixture("MERGE_EXISTING_ENTITY", TWIN_B_ID);
  await submitIdentityReview(
    "http://127.0.0.1:8081",
    HYPOTHESIS_ID,
    CAPABILITY,
    {
      resolution_id: RESOLUTION_ID,
      resolution_event_id: RESOLUTION_EVENT_ID,
      outcome: "MERGE_EXISTING_ENTITY",
      candidate_entity_id: TWIN_B_ID,
      reason: "Human review found a matching serial marking.",
    },
    async (url, options) => {
      calls.push({ url, options });
      return {
        ok: true,
        status: 201,
        async json() {
          return receipt;
        },
      };
    },
  );

  assert.equal(
    JSON.parse(calls[0].options.body).candidate_entity_id,
    TWIN_B_ID,
  );
  assert.equal(
    JSON.parse(calls[0].options.body).outcome,
    "MERGE_EXISTING_ENTITY",
  );
});

test("the exact human merge receipt stays visibly distinct from automatic identity", () => {
  const payload = reviewedFixture("MERGE_EXISTING_ENTITY", TWIN_B_ID);
  payload.receipt.disposition = "DUPLICATE";
  const rendered = renderIdentityReceipt(payload);

  assert.match(rendered, /DUPLICATE/);
  assert.match(rendered, /HUMAN REVIEW/);
  assert.match(rendered, new RegExp(RESOLUTION_ID));
  assert.match(rendered, new RegExp(RESOLUTION_EVENT_ID));
  assert.match(rendered, new RegExp(HYPOTHESIS_ID));
  assert.match(rendered, new RegExp(OBSERVED_ENTITY_ID));
  assert.match(rendered, new RegExp(TWIN_B_ID));
  assert.match(rendered, new RegExp(MERGE_ID));
  assert.match(rendered, /authority_evaluated: false/);
  assert.doesNotMatch(rendered, /automatic/i);
});

test("an incorrect human merge can be reversed through the exact compensating route", async () => {
  const calls = [];
  const result = await reverseIdentityMerge(
    "http://127.0.0.1:8081",
    MERGE_ID,
    CAPABILITY,
    {
      split_id: SPLIT_ID,
      compensation_event_id: COMPENSATION_EVENT_ID,
    },
    async (url, options) => {
      calls.push({ url, options });
      return {
        ok: true,
        status: 201,
        async json() {
          return reversedFixture();
        },
      };
    },
  );

  assert.deepEqual(result, reversedFixture());
  assert.equal(
    calls[0].url,
    `http://127.0.0.1:8081/v1/entity-merges/${MERGE_ID}:reverse`,
  );
  assert.deepEqual(JSON.parse(calls[0].options.body), {
    split_id: SPLIT_ID,
    compensation_event_id: COMPENSATION_EVENT_ID,
  });
  const rendered = renderIdentityWorkflow(result);
  assert.match(rendered, /REVERSE MERGE/);
  assert.match(rendered, new RegExp(MERGE_ID));
  assert.match(rendered, new RegExp(SPLIT_ID));
  assert.match(rendered, new RegExp(COMPENSATION_EVENT_ID));
  assert.match(rendered, /Human review recorded an explicit outcome/);
});

test("write helpers require the exact operation receipt", async () => {
  const reviewWithoutReceipt = reviewedFixture("REMAIN_UNRESOLVED");
  reviewWithoutReceipt.receipt = null;
  await assert.rejects(
    submitIdentityReview(
      "http://127.0.0.1:8081",
      HYPOTHESIS_ID,
      CAPABILITY,
      {
        resolution_id: RESOLUTION_ID,
        resolution_event_id: RESOLUTION_EVENT_ID,
        outcome: "REMAIN_UNRESOLVED",
        reason: "The twins remain visually indistinguishable.",
      },
      async () => ({
        ok: true,
        async json() {
          return reviewWithoutReceipt;
        },
      }),
    ),
    /exact REVIEW receipt/i,
  );

  const reverseWithReviewReceipt = reversedFixture();
  reverseWithReviewReceipt.receipt = {
    operation: "REVIEW",
    disposition: "APPLIED",
    record_id: RESOLUTION_ID,
  };
  await assert.rejects(
    reverseIdentityMerge(
      "http://127.0.0.1:8081",
      MERGE_ID,
      CAPABILITY,
      {
        split_id: SPLIT_ID,
        compensation_event_id: COMPENSATION_EVENT_ID,
      },
      async () => ({
        ok: true,
        async json() {
          return reverseWithReviewReceipt;
        },
      }),
    ),
    /exact REVERSE_MERGE receipt/i,
  );
});

test("the semantic Identity page is linked from the Inspector navigation", () => {
  const home = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const page = readFileSync(
    new URL("../app/identity/index.html", import.meta.url),
    "utf8",
  );

  assert.match(home, /href="\.\/app\/identity\/">Identity<\/a>/);
  assert.match(page, /<main[\s>]/);
  assert.match(page, /<h1>/);
  assert.match(page, /aria-current="page">Identity<\/a>/);
  assert.match(page, /id="identity-query-form"/);
  assert.match(page, /id="identity-review-form"/);
  assert.match(page, /id="reverse-merge-form"/);
  assert.match(page, /type="password"/);
  assert.doesNotMatch(page, /checked/);
});

test("hostile identity responses fail closed before they can imply certainty or reversibility", () => {
  const cases = [
    [
      "an envelope-level preselection",
      () => {
        const payload = unresolvedTwinFixture();
        payload.selected_candidate_entity_id = TWIN_A_ID;
        return payload;
      },
      /preselect/i,
    ],
    [
      "an invalid probability mass",
      () => {
        const payload = unresolvedTwinFixture();
        payload.hypothesis.candidates[2].probability = 0.12;
        return payload;
      },
      /sum to one/i,
    ],
    [
      "a non-merge outcome carrying a candidate",
      () => {
        const payload = reviewedFixture("REMAIN_UNRESOLVED");
        payload.resolution.candidate_entity_id = TWIN_A_ID;
        return payload;
      },
      /must not carry/i,
    ],
    [
      "human merge lineage pointing at another resolution",
      () => {
        const payload = reviewedFixture("MERGE_EXISTING_ENTITY", TWIN_B_ID);
        payload.merge.resolution_id = HYPOTHESIS_ID;
        return payload;
      },
      /does not match/i,
    ],
    [
      "a split restoring the wrong Entity",
      () => {
        const payload = reversedFixture();
        payload.split.target_entity_ids = [TWIN_A_ID];
        return payload;
      },
      /exactly compensate/i,
    ],
  ];

  for (const [label, build, expected] of cases) {
    assert.throws(() => renderIdentityWorkflow(build()), expected, label);
  }

  const hostileText = reviewedFixture("REMAIN_UNRESOLVED");
  hostileText.resolution.reason = "<img src=x onerror=alert(1)>";
  const rendered = renderIdentityWorkflow(hostileText);
  assert.match(rendered, /&lt;img src=x onerror=alert\(1\)&gt;/);
  assert.doesNotMatch(rendered, /<img/);
});

test("form helpers keep the latest request and expose reversal only for the exact human merge", () => {
  const gate = createLatestRequestGate();
  const first = gate.next();
  const second = gate.next();
  assert.equal(gate.isCurrent(first), false);
  assert.equal(gate.isCurrent(second), true);

  const unresolved = unresolvedTwinFixture();
  const choices = renderMergeCandidateOptions(unresolved);
  assert.match(choices, new RegExp(TWIN_A_ID));
  assert.match(choices, new RegExp(TWIN_B_ID));
  assert.doesNotMatch(choices, /NEW_ENTITY/);
  assert.doesNotMatch(choices, /checked/);
  assert.equal(canReverseHumanMerge(unresolved), false);

  const human = reviewedFixture("MERGE_EXISTING_ENTITY", TWIN_B_ID);
  assert.equal(canReverseHumanMerge(human), true);
  assert.equal(canReverseHumanMerge(reversedFixture()), false);

  const policy = unresolvedTwinFixture();
  policy.merge = {
    merge_id: MERGE_ID,
    decision_basis: "AUTOMATIC",
    resolution_id: null,
    source_entity_ids: [OBSERVED_ENTITY_ID],
    target_entity_id: TWIN_A_ID,
    source_event_id: RESOLUTION_EVENT_ID,
    actor_id: ACTOR_ID,
    confidence: 0.45,
    affected_claim_ids: [CLAIM_ID],
    recorded_at: RECORDED_AT,
  };
  assert.equal(canReverseHumanMerge(policy), false);
  assert.match(renderIdentityWorkflow(policy), /AUTOMATIC/);

  const compensatedPolicy = reversedAutomaticFixture();
  assert.equal(canReverseHumanMerge(compensatedPolicy), false);
  assert.match(renderIdentityWorkflow(compensatedPolicy), new RegExp(SPLIT_ID));
  assert.match(renderIdentityWorkflow(compensatedPolicy), /Merge lineage/);
  assert.match(renderIdentityWorkflow(compensatedPolicy), /Hypothesis status:/);
});

test("review controls stay disabled until an eligible unresolved case is loaded", () => {
  assert.deepEqual(identityControlAvailability(null), {
    reviewDisabled: true,
    reverseVisible: false,
    reverseDisabled: true,
  });
  assert.deepEqual(identityControlAvailability(unresolvedTwinFixture()), {
    reviewDisabled: false,
    reverseVisible: false,
    reverseDisabled: true,
  });
  assert.deepEqual(identityControlAvailability(reversedAutomaticFixture()), {
    reviewDisabled: true,
    reverseVisible: false,
    reverseDisabled: true,
  });
  assert.deepEqual(
    identityControlAvailability(
      reviewedFixture("MERGE_EXISTING_ENTITY", TWIN_B_ID),
      true,
    ),
    {
      reviewDisabled: true,
      reverseVisible: true,
      reverseDisabled: true,
    },
  );
});

test("Identity workflow is wired into package checks and localhost guidance", () => {
  const packageJson = JSON.parse(
    readFileSync(new URL("../../../package.json", import.meta.url), "utf8"),
  );
  const readme = readFileSync(new URL("../README.md", import.meta.url), "utf8");

  assert.match(
    packageJson.scripts["test:identity"],
    /identity-workflow-contract/,
  );
  assert.match(
    packageJson.scripts["test:identity"],
    /inspector_accessibility_contract/,
  );
  assert.match(readme, /app\/identity\//);
  assert.match(readme, /GET `\/v1\/identity-hypotheses\/\{id\}`/);
  assert.match(readme, /POST `\/v1\/identity-hypotheses\/\{id\}:review`/);
  assert.match(readme, /POST `\/v1\/entity-merges\/\{id\}:reverse`/);
  assert.match(readme, /X-Engram-Identity-Capability/);
});
