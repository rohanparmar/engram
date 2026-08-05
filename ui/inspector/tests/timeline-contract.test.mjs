import assert from "node:assert/strict";
import test from "node:test";

import {
  buildEventsUrl,
  buildEvidenceUrl,
  renderEvidenceResult,
  renderEventTimeline,
} from "../app/events/app.js";

test("Inspector renders an exact event-to-evidence contract", () => {
  const apiBase = "http://127.0.0.1:8081/";

  assert.equal(
    buildEventsUrl(apiBase, {
      robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
      bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
      afterSequence: "9007199254740993",
    }),
    "http://127.0.0.1:8081/v1/events?robot_id=018f3f77-89ab-7def-8abc-0123456789ab&boot_id=018f3f77-89ab-7def-8abc-0123456789ac&after_sequence=9007199254740993",
  );
  assert.equal(
    buildEvidenceUrl(
      apiBase,
      "fixtures/synthetic exact.mcap",
      "1700000000000000101",
    ),
    "http://127.0.0.1:8081/v1/evidence/lookup?file=fixtures%2Fsynthetic+exact.mcap&log_time_ns=1700000000000000101",
  );

  const timeline = renderEventTimeline([
    {
      event_id: "018f3f77-89ab-7def-8abc-0123456789ad",
      robot_id: "018f3f77-89ab-7def-8abc-0123456789ab",
      robot_boot_id: "018f3f77-89ab-7def-8abc-0123456789ac",
      source_sequence: "9007199254740993",
      event_type: "engram.evidence.observed",
      schema_version: "1.0.0",
      observed_at_ns: "1700000000000000101",
      recorded_at_ns: "1700000000000000202",
      clock_uncertainty_ms: "4",
      content_hash:
        "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
      signature: {
        algorithm: "Ed25519",
        key_id: "11".repeat(32),
        value: "22".repeat(64),
        signed_at_ns: "1700000000000000303",
      },
      privacy_class: "PRIVACY_CLASS_SITE_INTERNAL",
      retention_class: "RETENTION_CLASS_TASK_WINDOW",
      evidence_refs: [
        {
          evidence_id: "018f3f77-89ab-7def-8abc-0123456789ae",
          start_time_ns: "1700000000000000101",
          end_time_ns: "1700000000000000102",
          frame_start: "10",
          frame_end: "11",
          coordinate_frame: "camera_link",
          channel_or_topic: "/camera/image",
          transcript_span: "",
        },
      ],
    },
  ]);

  for (const expected of [
    "Sequence 9007199254740993",
    "engram.evidence.observed",
    "Schema 1.0.0",
    "1700000000000000101 ns",
    "1700000000000000202 ns",
    "Clock uncertainty 4 ms",
    "Hash present",
    "Signature present · Ed25519 · not locally verified",
    "Signature key",
    "1111111111111111111111111111111111111111111111111111111111111111",
    "1700000000000000303 ns",
    "SITE INTERNAL",
    "TASK WINDOW",
    "Evidence 018f3f77-89ab-7def-8abc-0123456789ae",
    "/camera/image",
  ]) {
    assert.match(
      timeline,
      new RegExp(expected.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
    );
  }
  assert.match(timeline, /data-log-time-ns="1700000000000000101"/);

  const evidence = renderEvidenceResult({
    file: {
      relative_path: "fixtures/synthetic exact.mcap",
      file_bytes: "857",
      byte_integrity_sha256:
        "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
    },
    messages: [
      {
        message_ordinal: "1",
        channel_message_ordinal: "1",
        channel_id: "1",
        sequence: "10",
        log_time_ns: "1700000000000000101",
        publish_time_ns: "1700000000000000102",
        data_bytes: "15",
        data_byte_sha256:
          "89d903bc35dede724fd52c51437ff5fd4c393c1f30293403b5d6c2f7ad0aa4c5",
      },
    ],
  });

  assert.match(evidence, /fixtures\/synthetic exact\.mcap/);
  assert.match(evidence, /857 bytes/);
  assert.match(evidence, /Sequence 10/);
  assert.match(evidence, /1700000000000000101 ns/);
  assert.doesNotMatch(evidence, /1,700,000,000,000,000,000/);
});
