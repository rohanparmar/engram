import assert from "node:assert/strict";
import test from "node:test";

import {
  buildEventEvidenceUrl,
  buildEventsUrl,
  createLatestRequestGate,
  openEventEvidence,
  renderEvidenceResult,
  renderEventTimeline,
} from "../app/events/app.js";

test("Inspector renders an exact event-to-evidence contract", async () => {
  const apiBase = "http://127.0.0.1:8081/";
  const eventId = "018f3f77-89ab-7def-8abc-0123456789ad";
  const evidenceId = "018f3f77-89ab-7def-8abc-0123456789ae";
  const evidenceCapability = "local-inspector-evidence-capability-0123456789";

  assert.equal(
    buildEventsUrl(apiBase, {
      robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
      bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
      afterSequence: "9007199254740993",
    }),
    "http://127.0.0.1:8081/v1/events?robot_id=018f3f77-89ab-7def-8abc-0123456789ab&boot_id=018f3f77-89ab-7def-8abc-0123456789ac&after_sequence=9007199254740993",
  );
  assert.equal(
    buildEventEvidenceUrl(
      apiBase,
      eventId,
      "0",
    ),
    "http://127.0.0.1:8081/v1/events/018f3f77-89ab-7def-8abc-0123456789ad/evidence/0",
  );
  assert.throws(
    () =>
      buildEventEvidenceUrl(
        apiBase,
        "018F3F77-89AB-7DEF-8ABC-0123456789AD",
        "0",
      ),
    /canonical UUID/,
  );
  assert.throws(
    () =>
      buildEventEvidenceUrl(
        apiBase,
        "018f3f77-89ab-7def-8abc-0123456789ad",
        "01",
      ),
    /reference ordinal/,
  );
  assert.throws(
    () =>
      buildEventEvidenceUrl(
        apiBase,
        "018f3f77-89ab-7def-8abc-0123456789ad",
        "256",
      ),
    /reference ordinal/,
  );

  const requests = [];
  const resolved = {
    event_id: eventId,
    reference_ordinal: "0",
    evidence_id: evidenceId,
    selector_profile: "mcap-log-time-channel-order-half-open-v0",
    content_sha256:
      "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
    file_bytes: "857",
    privacy_class: "SENSITIVE_PERSONAL",
    topic: "/camera/image",
    selection: {
      start_time_ns: "1700000000000000101",
      end_time_exclusive_ns: null,
      frame_start: null,
      frame_end_exclusive: null,
    },
    messages: [],
  };
  assert.deepEqual(
    await openEventEvidence(
      apiBase,
      eventId,
      "0",
      evidenceId,
      evidenceCapability,
      async (url, options) => {
        requests.push({ url, options });
        return {
          ok: true,
          status: 200,
          async json() {
            return resolved;
          },
        };
      },
    ),
    resolved,
  );
  assert.deepEqual(requests, [
    {
      url: `http://127.0.0.1:8081/v1/events/${eventId}/evidence/0`,
      options: {
        headers: {
          Accept: "application/json",
          "X-Engram-Evidence-Capability": evidenceCapability,
        },
      },
    },
  ]);
  await assert.rejects(
    openEventEvidence(
      apiBase,
      eventId,
      "0",
      evidenceId,
      evidenceCapability,
      async () => ({
        ok: true,
        status: 200,
        async json() {
          return {
            ...resolved,
            evidence_id: "018f3f77-89ab-7def-8abc-0123456789af",
          };
        },
      }),
    ),
    /does not match the requested signed reference/,
  );

  const evidenceRequests = createLatestRequestGate();
  const earlierRequest = evidenceRequests.next();
  const latestRequest = evidenceRequests.next();
  assert.equal(evidenceRequests.isCurrent(earlierRequest), false);
  assert.equal(evidenceRequests.isCurrent(latestRequest), true);

  const timeline = renderEventTimeline([
    {
      event_id: eventId,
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
  assert.match(
    timeline,
    /data-event-id="018f3f77-89ab-7def-8abc-0123456789ad"/,
  );
  assert.match(timeline, /data-reference-ordinal="0"/);
  assert.match(
    timeline,
    /data-evidence-id="018f3f77-89ab-7def-8abc-0123456789ae"/,
  );
  assert.doesNotMatch(timeline, /data-log-time-ns|data-file|data-topic/);

  const evidence = renderEvidenceResult({
    event_id: eventId,
    reference_ordinal: "0",
    evidence_id: evidenceId,
    selector_profile: "mcap-log-time-channel-order-half-open-v0",
    content_sha256:
      "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
    file_bytes: "857",
    privacy_class: "SENSITIVE_PERSONAL",
    topic: "/camera/image",
    selection: {
      start_time_ns: "1700000000000000101",
      end_time_exclusive_ns: null,
      frame_start: null,
      frame_end_exclusive: null,
    },
    messages: [
      {
        message_ordinal: "1",
        channel_message_ordinal: "1",
        channel_id: "1",
        log_time_ns: "1700000000000000101",
        publish_time_ns: "1700000000000000102",
        sequence: "10",
        data_byte_sha256:
          "89d903bc35dede724fd52c51437ff5fd4c393c1f30293403b5d6c2f7ad0aa4c5",
      },
    ],
  });

  assert.match(evidence, /\/camera\/image/);
  assert.match(evidence, new RegExp(eventId));
  assert.match(evidence, /018f3f77-89ab-7def-8abc-0123456789ae/);
  assert.match(evidence, /mcap-log-time-channel-order-half-open-v0/);
  assert.match(evidence, /SENSITIVE_PERSONAL/);
  assert.match(evidence, /Start time/);
  assert.match(evidence, /End time \(exclusive\)/);
  assert.match(evidence, /857 bytes/);
  assert.match(evidence, /Message ordinal 1/);
  assert.match(evidence, /Channel ordinal 1/);
  assert.match(evidence, /Channel 1/);
  assert.match(evidence, /1700000000000000101 ns/);
  assert.match(
    evidence,
    /24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187/,
  );
  assert.doesNotMatch(evidence, /Sequence 10|Payload SHA-256|89d903bc/);
  assert.doesNotMatch(evidence, /1,700,000,000,000,000,000/);
});
