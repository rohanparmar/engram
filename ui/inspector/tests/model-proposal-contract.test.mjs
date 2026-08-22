import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  evidenceTargetUrl,
  loadModelProposal,
  renderModelTrace,
  renderProposal,
} from "../app/proposals/app.js";

const MODEL_EVENT_ID = "019c8f20-0000-7000-8000-000000000021";
const SOURCE_EVENT_ID = "019c8f20-0000-7000-8000-000000000020";
const SUBJECT_ID = "019c8f20-0000-7000-8000-000000000002";
const OBJECT_ID = "019c8f20-0000-7000-8000-000000000001";
const CAPABILITY = "local-memory-inspector-capability-0123456789";

function fixture() {
  return {
    contract_version: "engram.inspector-model-proposal/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
    truth_boundary: {
      model_output_kind: "PROPOSAL",
      belief_status: "NOT_A_BELIEF",
      claim_materialization: "MATERIALIZED_AS_PROPOSED_CLAIM",
      direct_belief_materialization_allowed: false,
    },
    durable_disposition: "PROPOSED",
    run: {
      event_id: MODEL_EVENT_ID,
      source_actor_id: "019c8f20-0000-7000-8000-000000000032",
      observed_at_ns: "1787321600123000000",
      recorded_at_ns: "1787321601456000000",
      trace_id: "44".repeat(16),
      content_sha256: "55".repeat(32),
      input_sha256: "ba".repeat(32),
      privacy_class: "SITE_INTERNAL",
    },
    model: {
      registry_id: "019c8f20-0000-7000-8000-000000000010",
      model_id: "smolvlm-local",
      version:
        "72e986006ef53e37cdd3f6d4241c90b0f01df376+llama.cpp-b10567",
      model_sha256: "9d".repeat(32),
      vision_projector_sha256: "d1".repeat(32),
      content_sha256: "63".repeat(32),
      serving_runtime: "llama.cpp-b10567",
      calibration_domain: "visual-relation-demo",
    },
    prompt: {
      run_contract_version: "engram.model-proposal-run/v1",
      output_contract_version: "engram.vlm-proposal-batch/v1",
      event_schema_version: "draft-0001",
      template_id: "vlm-claim-proposals-v1",
      prompt_sha256: "7f".repeat(32),
      schema_sha256: "5b".repeat(32),
      sampling_parameters: { temperature: 0 },
    },
    output: {
      sha256: "26".repeat(32),
      claims: [
        {
          subject_entity_id: SUBJECT_ID,
          predicate: "supports",
          object_entity_id: OBJECT_ID,
          confidence_ppm: 850000,
          alternatives: [],
          evidence_region: {
            x_min_ppm: 0,
            y_min_ppm: 0,
            x_max_ppm: 1000000,
            y_max_ppm: 1000000,
          },
          status: "PROPOSED",
        },
      ],
    },
    evidence: {
      event_id: SOURCE_EVENT_ID,
      reference_ordinal: 0,
      evidence_id: "019c8f20-0000-7000-8000-000000000040",
      start_time_ns: "1787321600000000000",
      end_time_ns: "1787321601000000000",
      frame_start: "0",
      frame_end: "29",
      coordinate_frame: "camera_optical",
      channel_or_topic: "/camera/rgb",
      transcript_span: "",
      exact_mcap_available: true,
      rerun_available: true,
    },
    usage: {
      prompt_tokens: "128",
      completion_tokens: "32",
      media_units: "1",
      latency_us: "125000",
      cost_microusd: "0",
      cache_status: "MISS",
    },
    safety_filters: { enabled: true },
    policy: {
      epoch: "1",
      sha256: "a3".repeat(32),
    },
  };
}

test("model proposal read uses only the memory capability and exact Event path", async () => {
  const requests = [];
  const receipt = await loadModelProposal(
    "http://127.0.0.1:8081/",
    CAPABILITY,
    MODEL_EVENT_ID,
    async (url, options) => {
      requests.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return fixture();
        },
      };
    },
  );

  assert.equal(receipt.run.event_id, MODEL_EVENT_ID);
  assert.deepEqual(requests, [
    {
      url: `http://127.0.0.1:8081/v1/model-proposals/${MODEL_EVENT_ID}`,
      options: {
        method: "GET",
        headers: {
          Accept: "application/json",
          "X-Engram-Memory-Capability": CAPABILITY,
        },
      },
    },
  ]);
});

test("proposal rendering cannot visually conflate model output with Belief", () => {
  const html = renderProposal(fixture());
  assert.match(html, />PROPOSED</);
  assert.match(html, /NOT A BELIEF/);
  assert.match(html, /No accepted Belief is asserted by this model-run receipt/);
  assert.match(html, /85\.0000%/);
  assert.match(html, /No alternatives returned by this bounded model profile/);
  assert.match(html, new RegExp(SUBJECT_ID));
  assert.match(html, new RegExp(OBJECT_ID));
  assert.match(html, /Open exact source Evidence/);
});

test("model trace renders identity, prompt, schema, runtime, usage, cost, and status", () => {
  const html = renderModelTrace(fixture());
  for (const expected of [
    "smolvlm-local",
    "llama.cpp-b10567",
    "vlm-claim-proposals-v1",
    "engram.model-proposal-run/v1",
    "engram.vlm-proposal-batch/v1",
    "draft-0001",
    "125,000 µs",
    "128 prompt",
    "32 completion",
    "0 µUSD",
    "MISS",
    "visual-relation-demo",
    "PROPOSED",
  ]) {
    assert.match(html, new RegExp(expected.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  }
  assert.match(html, /Prompt SHA-256/);
  assert.match(html, /Schema SHA-256/);
  assert.match(html, /Safety filters/);
});

test("evidence jump retains only the exact signed Event and ordinal", () => {
  assert.equal(
    evidenceTargetUrl(fixture()),
    `../events/?event_id=${SOURCE_EVENT_ID}&evidence_ordinal=0`,
  );
});

test("rendering rejects any receipt that weakens the Proposal versus Belief boundary", () => {
  for (const mutate of [
    (value) => {
      value.truth_boundary.belief_status = "BELIEF";
    },
    (value) => {
      value.truth_boundary.direct_belief_materialization_allowed = true;
    },
    (value) => {
      value.output.claims[0].status = "ACCEPTED";
    },
    (value) => {
      value.output.claims[0].alternatives.push({
        object_entity_id: "019c8f20-0000-7000-8000-000000000003",
        confidence_ppm: 1,
      });
    },
    (value) => {
      value.truth_boundary.unexpected = true;
    },
  ]) {
    const malformed = fixture();
    mutate(malformed);
    assert.throws(() => renderProposal(malformed));
    assert.throws(() => renderModelTrace(malformed));
  }
});

test("Models and Proposals views are reachable and name their distinct semantics", () => {
  const models = readFileSync(
    new URL("../app/models/index.html", import.meta.url),
    "utf8",
  );
  const proposals = readFileSync(
    new URL("../app/proposals/index.html", import.meta.url),
    "utf8",
  );
  const overview = readFileSync(
    new URL("../index.html", import.meta.url),
    "utf8",
  );
  assert.match(models, /ENGRAM \/ MODEL TRACE/);
  assert.match(models, /data-model-proposal-view="models"/);
  assert.match(proposals, /ENGRAM \/ PROPOSAL INSPECTOR/);
  assert.match(proposals, /data-model-proposal-view="proposals"/);
  assert.match(proposals, /PROPOSED is not BELIEF/);
  assert.match(overview, /href="\.\/app\/models\/"/);
  assert.match(overview, /href="\.\/app\/proposals\/"/);
  assert.match(overview, /What did the model propose—and why is it not truth\?/);
});
