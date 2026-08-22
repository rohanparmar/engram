import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  clearReceipt,
  evidenceTargetUrl,
  loadModelProposal,
  renderModelTrace,
  renderProposal,
  validateModelProposal,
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
      claim_materialization: "PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED",
      direct_belief_materialization_allowed: false,
    },
    durable_disposition: "PROPOSED",
    run: {
      event_id: MODEL_EVENT_ID,
      source_actor_id: "019c8f20-0000-7000-8000-000000000032",
      observed_at_ns: "1787321600123000000",
      recorded_at_ns: "1787321601456000000",
      trace_id: "44".repeat(16),
      content_blake3: "55".repeat(32),
      input_sha256: "ba".repeat(32),
      privacy_class: "SITE_INTERNAL",
    },
    model: {
      registry_id: "019c8f20-0000-7000-8000-000000000010",
      model_id: "smolvlm-local",
      version: "72e986006ef53e37cdd3f6d4241c90b0f01df376+llama.cpp-b10567",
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

test("model proposal reads reject a response for a different requested Event", async () => {
  const mismatched = fixture();
  mismatched.run.event_id = SOURCE_EVENT_ID;
  await assert.rejects(
    () =>
      loadModelProposal(
        "http://127.0.0.1:8081/",
        CAPABILITY,
        MODEL_EVENT_ID,
        async () => ({
          ok: true,
          status: 200,
          async json() {
            return mismatched;
          },
        }),
      ),
    /run\.event_id does not match requested Model-run Event ID/,
  );
});

test("prompt contracts are exact and model evidence remains full-frame", () => {
  for (const field of [
    "run_contract_version",
    "output_contract_version",
    "event_schema_version",
  ]) {
    const malformed = fixture();
    malformed.prompt[field] = "wrong-version";
    assert.throws(() => validateModelProposal(malformed));
  }

  for (const field of ["x_min_ppm", "y_min_ppm", "x_max_ppm", "y_max_ppm"]) {
    const malformed = fixture();
    malformed.output.claims[0].evidence_region[field] = field.endsWith(
      "min_ppm",
    )
      ? 1
      : 999999;
    assert.throws(() => validateModelProposal(malformed));
  }
});

test("timestamps and uint64 values stay exact bounded decimal strings", () => {
  for (const value of ["-62135596800000000000", "253402300799999999999"]) {
    const boundary = fixture();
    boundary.run.observed_at_ns = value;
    assert.doesNotThrow(() => validateModelProposal(boundary));
  }
  for (const value of ["-62135596800000000001", "253402300800000000000"]) {
    const outside = fixture();
    outside.run.observed_at_ns = value;
    assert.throws(() => validateModelProposal(outside));
  }

  for (const value of ["01", "-0", "+1", "1e3", "1".repeat(22), 1]) {
    const malformed = fixture();
    malformed.run.observed_at_ns = value;
    assert.throws(() => validateModelProposal(malformed));
  }

  for (const value of ["01", "-1", "1".repeat(21), 1, null]) {
    const malformed = fixture();
    malformed.usage.prompt_tokens = value;
    assert.throws(() => validateModelProposal(malformed));
  }
  const uint64Boundary = fixture();
  uint64Boundary.usage.prompt_tokens = "18446744073709551615";
  assert.doesNotThrow(() => validateModelProposal(uint64Boundary));
  const uint64Overflow = fixture();
  uint64Overflow.usage.prompt_tokens = "18446744073709551616";
  assert.throws(() => validateModelProposal(uint64Overflow));
});

test("Evidence selectors enforce backend time/frame pairing, ordering, and strings", () => {
  for (const mutate of [
    (value) => {
      value.evidence.start_time_ns = null;
    },
    (value) => {
      value.evidence.start_time_ns = "1787321601000000001";
    },
    (value) => {
      value.evidence.frame_start = null;
    },
    (value) => {
      value.evidence.frame_start = "30";
    },
  ]) {
    const malformed = fixture();
    mutate(malformed);
    assert.throws(() => validateModelProposal(malformed));
  }

  const openTime = fixture();
  openTime.evidence.end_time_ns = null;
  assert.doesNotThrow(() => validateModelProposal(openTime));
  const openFrame = fixture();
  openFrame.evidence.frame_end = null;
  assert.doesNotThrow(() => validateModelProposal(openFrame));

  for (const field of ["coordinate_frame", "channel_or_topic"]) {
    for (const invalid of [null, false, 0, undefined]) {
      const malformed = fixture();
      malformed.evidence[field] = invalid;
      assert.throws(() => validateModelProposal(malformed));
    }
    const empty = fixture();
    empty.evidence[field] = "";
    assert.doesNotThrow(() => validateModelProposal(empty));
    const oversized = fixture();
    oversized.evidence[field] = "x".repeat(257);
    assert.throws(() => validateModelProposal(oversized));
  }
});

test("proposal rendering cannot visually conflate model output with Belief", () => {
  const html = renderProposal(fixture());
  assert.match(html, />PROPOSED</);
  assert.match(html, /NOT A BELIEF/);
  assert.match(
    html,
    /No accepted Belief is asserted by this model-run receipt/,
  );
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
    assert.match(
      html,
      new RegExp(expected.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
    );
  }
  assert.match(html, /Prompt SHA-256/);
  assert.match(html, /Schema SHA-256/);
  assert.match(html, /Safety filters/);
});

test("only the run Event integrity field is BLAKE3-256", () => {
  const html = renderModelTrace(fixture());
  assert.match(html, /Event content BLAKE3-256/);
  assert.doesNotMatch(html, /Event content SHA-256/);
  for (const expected of [
    "Input SHA-256",
    "Output SHA-256",
    "Model SHA-256",
    "Prompt SHA-256",
    "Schema SHA-256",
  ]) {
    assert.match(html, new RegExp(expected));
  }

  const malformed = fixture();
  malformed.run.content_sha256 = "55".repeat(32);
  assert.throws(() => validateModelProposal(malformed));
  const invalidDigest = fixture();
  invalidDigest.run.content_blake3 = "not-a-digest";
  assert.throws(() => validateModelProposal(invalidDigest), /BLAKE3-256/);
});

test("truth tokens distinguish proposed, empty, and quarantined output", () => {
  const proposed = fixture();
  assert.match(
    renderProposal(proposed),
    /PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED/,
  );

  const empty = fixture();
  empty.output.claims = [];
  empty.truth_boundary.claim_materialization = "NO_CANDIDATE_CLAIMS";
  assert.doesNotThrow(() => validateModelProposal(empty));
  assert.match(renderProposal(empty), /NO_CANDIDATE_CLAIMS/);

  const quarantined = fixture();
  quarantined.durable_disposition = "QUARANTINED_CALIBRATION_DOMAIN";
  quarantined.truth_boundary.claim_materialization = "QUARANTINED_NO_CLAIM";
  assert.doesNotThrow(() => validateModelProposal(quarantined));
  assert.match(renderProposal(quarantined), /QUARANTINED_NO_CLAIM/);

  const legacy = fixture();
  legacy.truth_boundary.claim_materialization =
    "MATERIALIZED_AS_PROPOSED_CLAIM";
  assert.throws(() => validateModelProposal(legacy));
});

test("bounded JSON receipts reject more than 256 properties", () => {
  const hostileReceipt = Object.fromEntries(
    Array.from({ length: 257 }, (_, index) => [`k${index}`, index]),
  );

  const hostileSampling = fixture();
  hostileSampling.prompt.sampling_parameters = hostileReceipt;
  assert.throws(() => validateModelProposal(hostileSampling));

  const hostileSafety = fixture();
  hostileSafety.safety_filters = hostileReceipt;
  assert.throws(() => validateModelProposal(hostileSafety));
});

test("clearReceipt removes stale rendered output without requiring browser globals", () => {
  const results = { innerHTML: "<article>stale receipt</article>" };
  clearReceipt(results);
  assert.equal(results.innerHTML, "");
});

test("evidence jump retains only the exact signed Event and ordinal", () => {
  assert.equal(
    evidenceTargetUrl(fixture()),
    `../events/?event_id=${SOURCE_EVENT_ID}&evidence_ordinal=0`,
  );
});

test("reference-only evidence jump opens the signed source Event without an ordinal", () => {
  const referenceOnly = fixture();
  referenceOnly.evidence.exact_mcap_available = false;
  assert.equal(
    evidenceTargetUrl(referenceOnly),
    `../events/?event_id=${SOURCE_EVENT_ID}`,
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
  assert.match(
    overview,
    /What did the model propose—and why is it not truth\?/,
  );
});
