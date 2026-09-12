import assert from "node:assert/strict";
import { test } from "node:test";
import * as client from "../client.js";

const id = "01950000-0000-7000-8000-000000000601";
const assertion = "01950000-0000-7000-8000-000000000602";
const time = {
  seconds: "1700000000",
  nanos: 123,
  rfc3339: "2023-11-14T22:13:20.000000123Z",
};
const report = {
  contract_version: "engram.native-human-teaching-read/draft-v1",
  import_id: id,
  assertion_event_id: assertion,
  claim_id: id,
  subject_entity_id: id,
  predicate: "normal_location",
  place_entity_id: id,
  claim_status: "PROPOSED",
  proposer_type: "HUMAN",
  source_event_id: assertion,
  proposed_by_actor_id: id,
  valid_from: time,
  valid_until: null,
  recorded_at: time,
  initial_confidence: 0,
  initial_confidence_ieee754_hex: "0000000000000000",
  independently_observed: false,
  source_evidence: [
    {
      event_id: id,
      reference_ordinal: 0,
      evidence_path: `/v1/homewalk/imports/${id}/evidence/${id}/0`,
    },
  ],
};

test("teaching client preserves attribution and exact correlation; denied reads have no cached result", async () => {
  let calls = 0;
  const fetcher = async (url, options) => {
    calls++;
    assert.equal(
      url,
      `http://127.0.0.1:8766/v1/homewalk/imports/${id}/human-teachings/${assertion}`,
    );
    assert.equal(options.cache, "no-store");
    assert.equal(options.redirect, "error");
    return calls === 1
      ? Response.json(report)
      : new Response("private error", { status: 403 });
  };
  const args = [
    "http://127.0.0.1:8766",
    id,
    assertion,
    "synthetic-memory-capability-0123456789",
    fetcher,
  ];
  assert.deepEqual(await client.readNativeHumanTeaching(...args), report);
  await assert.rejects(client.readNativeHumanTeaching(...args), /unavailable/);
  assert.equal(calls, 2);
});

test("teaching validation rejects promoted truth, substituted source, times, and evidence paths", () => {
  assert.deepEqual(
    client.validateNativeHumanTeaching(report, id, assertion),
    report,
  );
  const signedZero = {
    ...report,
    initial_confidence_ieee754_hex: "8000000000000000",
  };
  assert.deepEqual(client.validateNativeHumanTeaching(signedZero), signedZero);
  for (const change of [
    { independently_observed: true },
    { proposer_type: "MODEL" },
    { claim_status: "VERIFIED" },
    { source_event_id: id },
    { valid_from: { ...time, nanos: 0 } },
    {
      valid_until: {
        seconds: "1699999999",
        nanos: 0,
        rfc3339: "2023-11-14T22:13:19Z",
      },
    },
    { source_evidence: [] },
    { initial_confidence: 1.1 },
    { initial_confidence_ieee754_hex: "3ff0000000000000" },
    {
      source_evidence: [
        {
          ...report.source_evidence[0],
          evidence_path: "https://example.com/leak",
        },
      ],
    },
    { arbitrary_answer: "retained chat" },
  ])
    assert.throws(() =>
      client.validateNativeHumanTeaching(
        { ...report, ...change },
        id,
        assertion,
      ),
    );
});
