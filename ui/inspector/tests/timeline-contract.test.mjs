import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  buildExactEventUrl,
  buildEventEvidenceUrl,
  buildRerunOpenUrl,
  buildEventsUrl,
  createLatestRequestGate,
  parseExactEventTarget,
  openExactEvent,
  openEventEvidence,
  openEventInRerun,
  openTimelinePage,
  renderExactEvent,
  renderEvidenceResult,
  renderEventTimeline,
  renderRerunOpenReceipt,
} from "../app/events/app.js";

test("Inspector isolates a canonical exact Event URL target from timeline mode", () => {
  const eventId = "018f3f77-89ab-7def-8abc-0123456789ad";

  assert.equal(parseExactEventTarget(""), null);
  assert.deepEqual(
    parseExactEventTarget(`?event_id=${eventId}&evidence_ordinal=0`),
    { eventId, evidenceOrdinal: "0" },
  );
  assert.deepEqual(parseExactEventTarget(`?event_id=${eventId}`), {
    eventId,
    evidenceOrdinal: null,
  });
  assert.equal(
    buildExactEventUrl("http://127.0.0.1:8081/", eventId),
    `http://127.0.0.1:8081/v1/events/${eventId}`,
  );

  for (const search of [
    "?evidence_ordinal=0",
    `?event_id=${eventId}&event_id=${eventId}`,
    `?event_id=${eventId}&evidence_ordinal=0&evidence_ordinal=1`,
    `?event_id=${eventId}&evidence_ordinal=01`,
    `?event_id=${eventId}&evidence_ordinal=256`,
    "?event_id=018F3F77-89AB-7DEF-8ABC-0123456789AD",
  ]) {
    assert.throws(() => parseExactEventTarget(search), /exact Event target/i);
  }
});

test("Inspector opens one exact Event with only the memory capability and targets one signed Evidence ordinal", async () => {
  const eventId = "018f3f77-89ab-7def-8abc-0123456789ad";
  const firstEvidenceId = "018f3f77-89ab-7def-8abc-0123456789ae";
  const targetEvidenceId = "018f3f77-89ab-7def-8abc-0123456789af";
  const memoryCapability = "local-inspector-memory-capability-0123456789";
  const event = {
    admission_scope: "local-development-only",
    event_id: eventId,
    tenant_id: "018f3f77-89ab-7def-8abc-0123456789a1",
    site_id: "018f3f77-89ab-7def-8abc-0123456789a2",
    source_actor_id: "018f3f77-89ab-7def-8abc-0123456789a3",
    robot_id: "018f3f77-89ab-7def-8abc-0123456789ab",
    robot_boot_id: "018f3f77-89ab-7def-8abc-0123456789ac",
    source_sequence: "9007199254740993",
    event_type: "engram.evidence.observed",
    schema_version: "1.0.0",
    observed_at_ns: "1700000000000000101",
    recorded_at_ns: "1700000000000000202",
    clock_uncertainty_ms: "4",
    causal_parent_ids: [],
    content_hash:
      "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
    signature: {
      algorithm: "Ed25519",
      key_id: "11".repeat(16),
      value: "22".repeat(64),
      signed_at_ns: "1700000000000000202",
    },
    privacy_class: "PRIVACY_CLASS_SITE_INTERNAL",
    retention_class: "RETENTION_CLASS_TASK_WINDOW",
    trace_id: "0123456789abcdef0123456789abcdef",
    evidence_refs: [
      {
        reference_ordinal: 0,
        exact_mcap_available: false,
        evidence_id: firstEvidenceId,
        start_time_ns: "1700000000000000101",
        end_time_ns: "1700000000000000102",
        frame_start: null,
        frame_end: null,
        coordinate_frame: "camera_link",
        channel_or_topic: "/camera/image",
        transcript_span: "",
      },
      {
        reference_ordinal: 1,
        exact_mcap_available: true,
        evidence_id: targetEvidenceId,
        start_time_ns: "1700000000000000201",
        end_time_ns: "1700000000000000202",
        frame_start: null,
        frame_end: null,
        coordinate_frame: "camera_link",
        channel_or_topic: "/camera/depth",
        transcript_span: "",
      },
    ],
  };
  const envelope = {
    contract_version: "engram.inspector-event-detail/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    rerun_available: true,
    event,
  };
  const calls = [];

  assert.deepEqual(
    await openExactEvent(
      "http://127.0.0.1:8081/",
      eventId,
      "1",
      memoryCapability,
      async (url, options) => {
        calls.push({ url, options });
        return {
          ok: true,
          status: 200,
          async json() {
            return envelope;
          },
        };
      },
    ),
    envelope,
  );
  assert.deepEqual(calls, [
    {
      url: `http://127.0.0.1:8081/v1/events/${eventId}`,
      options: {
        headers: {
          Accept: "application/json",
          "X-Engram-Memory-Capability": memoryCapability,
        },
      },
    },
  ]);
  assert.doesNotMatch(calls[0].url, /capability/i);

  const rendered = renderExactEvent(envelope, eventId, "1");
  assert.match(rendered, /Exact immutable Event/);
  assert.match(rendered, new RegExp(eventId));
  assert.match(rendered, /data-reference-ordinal="1"/);
  assert.match(
    rendered,
    /data-evidence-id="018f3f77-89ab-7def-8abc-0123456789af"/,
  );
  assert.equal((rendered.match(/data-exact-target="true"/g) || []).length, 1);
  assert.equal((rendered.match(/aria-current="true"/g) || []).length, 1);
  assert.match(rendered, /Requested signed Evidence reference/);
  assert.match(rendered, /Exact MCAP unavailable/);
  assert.equal((rendered.match(/class="rerun-ref"/g) || []).length, 1);
  assert.match(rendered, /Open exact selection in Rerun/);
  assert.match(rendered, new RegExp(firstEvidenceId));
  assert.equal((rendered.match(/<button/g) || []).length, 2);
  const hubBacked = renderExactEvent(
    { ...envelope, rerun_available: false },
    eventId,
    "1",
  );
  assert.match(hubBacked, /data-evidence-id=/);
  assert.doesNotMatch(hubBacked, /class="rerun-ref"/);
  assert.doesNotMatch(hubBacked, /Open exact selection in Rerun/);
  const priorServerEnvelope = { ...envelope };
  delete priorServerEnvelope.rerun_available;
  const priorServer = renderExactEvent(priorServerEnvelope, eventId, "1");
  assert.match(priorServer, /data-evidence-id=/);
  assert.doesNotMatch(priorServer, /class="rerun-ref"/);
  assert.doesNotMatch(renderExactEvent(envelope, eventId), /data-exact-target/);
  assert.doesNotThrow(() =>
    renderExactEvent(
      { ...envelope, event: { ...event, signature: null } },
      eventId,
    ),
  );

  for (const invalidEnvelope of [
    { ...envelope, event: { ...event, event_id: firstEvidenceId } },
    {
      ...envelope,
      event: { ...event, evidence_refs: event.evidence_refs.slice(0, 1) },
    },
    { ...envelope, access_profile: "engram.other-capability/v1" },
    { ...envelope, authority_evaluated: true },
    { ...envelope, rerun_available: "yes" },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          event.evidence_refs[0],
          { ...event.evidence_refs[1], reference_ordinal: 2 },
        ],
      },
    },
    { ...envelope, event: { ...event, admission_scope: "production" } },
    { ...envelope, event: { ...event, trace_id: "not-a-wire-trace" } },
    { ...envelope, event: { ...event, tenant_id: "not-a-uuid" } },
    { ...envelope, event: { ...event, robot_boot_id: null } },
    { ...envelope, event: { ...event, source_sequence: "01" } },
    { ...envelope, event: { ...event, event_type: "" } },
    { ...envelope, event: { ...event, schema_version: " draft" } },
    { ...envelope, event: { ...event, observed_at_ns: 42 } },
    {
      ...envelope,
      event: { ...event, recorded_at_ns: "253402300800000000000" },
    },
    {
      ...envelope,
      event: { ...event, clock_uncertainty_ms: "4294967296" },
    },
    { ...envelope, event: { ...event, content_hash: "AA".repeat(32) } },
    { ...envelope, event: { ...event, trace_id: "0".repeat(32) } },
    {
      ...envelope,
      event: { ...event, privacy_class: "PRIVACY_CLASS_UNKNOWN" },
    },
    {
      ...envelope,
      event: { ...event, retention_class: "RETENTION_CLASS_UNKNOWN" },
    },
    {
      ...envelope,
      event: {
        ...event,
        signature: { ...event.signature, algorithm: "unknown" },
      },
    },
    {
      ...envelope,
      event: {
        ...event,
        signature: {
          ...event.signature,
          signed_at_ns: "1700000000000000304",
        },
      },
    },
    { ...envelope, event: { ...event, causal_parent_ids: [eventId] } },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          {
            ...event.evidence_refs[0],
            start_time_ns: null,
            end_time_ns: "1700000000000000102",
          },
          event.evidence_refs[1],
        ],
      },
    },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          {
            ...event.evidence_refs[0],
            start_time_ns: "1700000000000000102",
            end_time_ns: "1700000000000000101",
          },
          event.evidence_refs[1],
        ],
      },
    },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          { ...event.evidence_refs[0], frame_start: null, frame_end: "1" },
          event.evidence_refs[1],
        ],
      },
    },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          { ...event.evidence_refs[0], frame_start: "2", frame_end: "1" },
          event.evidence_refs[1],
        ],
      },
    },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          { ...event.evidence_refs[0], coordinate_frame: " camera_link" },
          event.evidence_refs[1],
        ],
      },
    },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          event.evidence_refs[0],
          { ...event.evidence_refs[1], exact_mcap_available: false },
        ],
      },
    },
    {
      ...envelope,
      event: {
        ...event,
        evidence_refs: [
          { ...event.evidence_refs[0], exact_mcap_available: null },
          event.evidence_refs[1],
        ],
      },
    },
  ]) {
    await assert.rejects(
      openExactEvent(
        "http://127.0.0.1:8081/",
        eventId,
        "1",
        memoryCapability,
        async () => ({
          ok: true,
          status: 200,
          async json() {
            return invalidEnvelope;
          },
        }),
      ),
      /exact Event|signed Evidence|access_profile|authority/i,
    );
  }

  let invalidTargetRequested = false;
  assert.throws(
    () =>
      openExactEvent(
        "http://127.0.0.1:8081/",
        eventId,
        "01",
        memoryCapability,
        async () => {
          invalidTargetRequested = true;
        },
      ),
    /signed Evidence ordinal/i,
  );
  assert.equal(invalidTargetRequested, false);
});

test("Inspector opens only one exact signed Evidence ordinal in ephemeral native Rerun", async () => {
  const eventId = "018f3f77-89ab-7def-8abc-0123456789ad";
  const capability = "local-inspector-memory-capability-0123456789";
  const receipt = {
    contract_version: "engram.inspector-rerun-open/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-evidence-capability/v1",
    status: "LAUNCHED",
    viewer_profile: "engram.rerun-native-loopback-ephemeral/v1",
    evidence_profile: "EXACT_SIGNED_MCAP_RAW_ONLY",
    semantic_media_decoded: false,
  };
  const calls = [];

  assert.equal(
    buildRerunOpenUrl("http://127.0.0.1:8081/", eventId, "1"),
    `http://127.0.0.1:8081/v1/events/${eventId}/evidence/1:open-rerun`,
  );
  assert.deepEqual(
    await openEventInRerun(
      "http://127.0.0.1:8081/",
      eventId,
      "1",
      capability,
      async (url, options) => {
        calls.push({ url, options });
        return {
          ok: true,
          status: 200,
          async json() {
            return receipt;
          },
        };
      },
    ),
    receipt,
  );
  assert.deepEqual(calls, [
    {
      url: `http://127.0.0.1:8081/v1/events/${eventId}/evidence/1:open-rerun`,
      options: {
        method: "POST",
        headers: {
          Accept: "application/json",
          "X-Engram-Evidence-Capability": capability,
        },
      },
    },
  ]);
  assert.doesNotMatch(calls[0].url, /capability|mcap|path=/i);
  assert.match(renderRerunOpenReceipt(receipt), /Rerun launch accepted/i);
  assert.match(renderRerunOpenReceipt(receipt), /raw exact MCAP/i);
  assert.match(renderRerunOpenReceipt(receipt), /does not claim.*video.*3D/i);

  for (const ordinal of ["01", "256", "-1"]) {
    assert.throws(
      () => buildRerunOpenUrl("http://127.0.0.1:8081/", eventId, ordinal),
      /signed Evidence ordinal/i,
    );
  }
  for (const hostile of [
    { ...receipt, source_path: "/private/source.mcap" },
    { ...receipt, viewer_profile: "persistent" },
    { ...receipt, evidence_profile: "VIDEO_AND_3D" },
    { ...receipt, semantic_media_decoded: true },
    { ...receipt, authority_evaluated: true },
  ]) {
    await assert.rejects(
      openEventInRerun(
        "http://127.0.0.1:8081/",
        eventId,
        "1",
        capability,
        async () => ({
          ok: true,
          status: 200,
          async json() {
            return hostile;
          },
        }),
      ),
      /Rerun open receipt/i,
    );
  }
});

test("Inspector renders an exact event-to-evidence contract", async () => {
  const apiBase = "http://127.0.0.1:8081/";
  const eventId = "018f3f77-89ab-7def-8abc-0123456789ad";
  const evidenceId = "018f3f77-89ab-7def-8abc-0123456789ae";
  const evidenceCapability = "local-inspector-evidence-capability-0123456789";
  const timelineCapability = "local-inspector-timeline-capability-0123456789";

  assert.equal(
    buildEventsUrl(apiBase, {
      robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
      bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
      mode: "record",
      eventType: "engram.evidence.observed",
      fromNs: "-9007199254740993",
      throughNs: "1700000000000000202",
      pageCursor: "snapshot/part+1==",
    }),
    "http://127.0.0.1:8081/v1/events?robot_id=018f3f77-89ab-7def-8abc-0123456789ab&boot_id=018f3f77-89ab-7def-8abc-0123456789ac&mode=record&event_type=engram.evidence.observed&from_ns=-9007199254740993&through_ns=1700000000000000202&page_cursor=snapshot%2Fpart%2B1%3D%3D",
  );
  assert.equal(
    buildEventsUrl(apiBase, {
      robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
      bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
      mode: "observed",
    }),
    "http://127.0.0.1:8081/v1/events?robot_id=018f3f77-89ab-7def-8abc-0123456789ab&boot_id=018f3f77-89ab-7def-8abc-0123456789ac&mode=observed",
  );
  assert.match(
    buildEventsUrl(apiBase, {
      robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
      bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
      mode: "observed",
      eventType: "engram.感知.observed",
    }),
    /event_type=engram\.%E6%84%9F%E7%9F%A5\.observed$/,
  );
  assert.throws(
    () =>
      buildEventsUrl(apiBase, {
        robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
        bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
        mode: "world",
      }),
    /Observed or record time/,
  );
  assert.throws(
    () =>
      buildEventsUrl(apiBase, {
        robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
        bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
        mode: "observed",
        pageCursor: "unsafe\ncursor",
      }),
    /opaque cursor/,
  );
  assert.doesNotThrow(() =>
    buildEventsUrl(apiBase, {
      robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
      bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
      mode: "observed",
      pageCursor: "x".repeat(2049),
    }),
  );
  assert.throws(
    () =>
      buildEventsUrl(apiBase, {
        robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
        bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
        mode: "observed",
        pageCursor: "x".repeat(8193),
      }),
    /8192 bytes/,
  );
  for (const [field, value] of [
    ["fromNs", "-0"],
    ["fromNs", " 1"],
    ["throughNs", "1 "],
    ["fromNs", "-62135596800000000001"],
    ["throughNs", "253402300800000000000"],
  ]) {
    assert.throws(
      () =>
        buildEventsUrl(apiBase, {
          robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
          bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
          mode: "observed",
          [field]: value,
        }),
      /canonical|Protobuf timestamp/,
    );
  }
  for (const eventType of [
    " engram.evidence.observed",
    "engram.evidence.observed\t",
  ]) {
    assert.throws(
      () =>
        buildEventsUrl(apiBase, {
          robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
          bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
          mode: "observed",
          eventType,
        }),
      /surrounding ASCII whitespace/,
    );
  }
  assert.throws(
    () =>
      buildEventsUrl(apiBase, {
        robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
        bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
        mode: "observed",
        eventType: "測".repeat(342),
      }),
    /1024 UTF-8 bytes/,
  );
  for (const robotId of [
    "018f3f77-89ab-4def-8abc-0123456789ab",
    "018f3f77-89ab-7def-7abc-0123456789ab",
  ]) {
    assert.throws(
      () =>
        buildEventsUrl(apiBase, {
          robotId,
          bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
          mode: "observed",
        }),
      /UUIDv7/,
    );
  }
  assert.throws(
    () =>
      buildEventsUrl("https://localhost.evil.example", {
        robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
        bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
        mode: "observed",
      }),
    /literal loopback/,
  );
  assert.throws(
    () => buildEventEvidenceUrl("http://operator@localhost:8081", eventId, "0"),
    /credentials/,
  );
  assert.equal(
    buildEventEvidenceUrl(apiBase, eventId, "0"),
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

  const timelinePage = {
    profile: "engram.event-replay/draft-m1-008-v1",
    authorization_profile: "engram.local-event-timeline-capability/v1",
    mode: "record",
    authority_evaluated: false,
    scope_configuration_id:
      "abababababababababababababababababababababababababababababababab",
    events: [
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
        trace_id: "trace-01920000-0000-7000-8000-000000000001",
        causal_parent_ids: ["018f3f77-89ab-7def-8abc-0123456789aa"],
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
    ],
    ambiguities: [
      {
        first_event_id: eventId,
        second_event_id: "018f3f77-89ab-7def-8abc-0123456789af",
        mode: "record",
        reason: "EQUAL_RECORDED_TIME",
        emitted_first_event_id: eventId,
        tie_breaker: "EVENT_ID",
      },
    ],
    causal_time_conflicts: [
      {
        ancestor_event_id: "018f3f77-89ab-7def-8abc-0123456789aa",
        descendant_event_id: eventId,
        mode: "record",
      },
    ],
    next_page_cursor: "must-remain-opaque+9007199254740993",
  };
  const timeline = renderEventTimeline(timelinePage, "record");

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
    "Trace ID",
    "trace-01920000-0000-7000-8000-000000000001",
    "Causal parents",
    "018f3f77-89ab-7def-8abc-0123456789aa",
    "Evidence 018f3f77-89ab-7def-8abc-0123456789ae",
    "/camera/image",
    "Record time order",
    "1 ambiguous pair",
    "Equal recorded time",
    "Stable tie-breaker: Event ID",
    "1 causal/time conflict",
    "Causal ancestor",
    "LOCAL DEVELOPMENT ONLY",
    "Privacy and retention authority was not evaluated",
    "Local scope configuration",
    "abababababababababababababababababababababababababababababababab",
    "Configuration fingerprint, not authorization",
    "engram.local-event-timeline-capability/v1",
    "Complete-snapshot diagnostics",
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
  assert.doesNotMatch(timeline, /must-remain-opaque/);
  assert.throws(
    () =>
      renderEventTimeline(
        {
          profile: "engram.event-replay/draft-m1-008-v1",
          authorization_profile: "engram.local-event-timeline-capability/v1",
          mode: "observed",
          authority_evaluated: false,
          scope_configuration_id:
            "abababababababababababababababababababababababababababababababab",
          events: [],
          ambiguities: [],
          causal_time_conflicts: [],
          next_page_cursor: null,
        },
        "record",
      ),
    /requested record time mode/,
  );
  const ambiguityReceipt = timelinePage.ambiguities[0];
  const conflictReceipt = timelinePage.causal_time_conflicts[0];
  assert.throws(
    () =>
      renderEventTimeline({
        ...timelinePage,
        authorization_profile: "engram.other-capability/v1",
      }),
    /authorization_profile/,
  );
  assert.throws(
    () =>
      renderEventTimeline({
        ...timelinePage,
        events: [],
        ambiguities: Array(2017).fill(ambiguityReceipt),
        causal_time_conflicts: [],
        next_page_cursor: null,
      }),
    /at most 2016 ambiguities/,
  );
  assert.throws(
    () =>
      renderEventTimeline({
        ...timelinePage,
        events: [],
        ambiguities: [],
        causal_time_conflicts: Array(2017).fill(conflictReceipt),
        next_page_cursor: null,
      }),
    /at most 2016 causal\/time conflicts/,
  );
  const evidenceReference = timelinePage.events[0].evidence_refs[0];
  assert.throws(
    () =>
      renderEventTimeline({
        ...timelinePage,
        events: [
          {
            ...timelinePage.events[0],
            evidence_refs: Array(257).fill(evidenceReference),
          },
        ],
        ambiguities: [],
        causal_time_conflicts: [],
        next_page_cursor: null,
      }),
    /evidence_refs must contain at most 256 references/,
  );
  assert.throws(
    () =>
      renderEventTimeline({
        ...timelinePage,
        events: Array(17).fill({
          ...timelinePage.events[0],
          evidence_refs: Array(256).fill(evidenceReference),
        }),
        ambiguities: [],
        causal_time_conflicts: [],
        next_page_cursor: null,
      }),
    /at most 4096 evidence references/,
  );
  assert.throws(
    () =>
      renderEventTimeline({
        ...timelinePage,
        ambiguities: [{ ...ambiguityReceipt, mode: "observed" }],
        causal_time_conflicts: [],
        next_page_cursor: null,
      }),
    /diagnostic mode/,
  );
  assert.throws(
    () =>
      renderEventTimeline({
        ...timelinePage,
        scope_configuration_id:
          "ABABABABABABABABABABABABABABABABABABABABABABABABABABABABABAB",
      }),
    /scope_configuration_id/,
  );

  const timelineRequests = [];
  assert.deepEqual(
    await openTimelinePage(
      apiBase,
      {
        robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
        bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
        mode: "record",
        eventType: "engram.evidence.observed",
        fromNs: "-9007199254740993",
        throughNs: "1700000000000000202",
        pageCursor: "snapshot/part+1==",
      },
      timelineCapability,
      async (url, options) => {
        timelineRequests.push({ url, options });
        return {
          ok: true,
          status: 200,
          async json() {
            return timelinePage;
          },
        };
      },
    ),
    timelinePage,
  );
  assert.deepEqual(timelineRequests, [
    {
      url: "http://127.0.0.1:8081/v1/events?robot_id=018f3f77-89ab-7def-8abc-0123456789ab&boot_id=018f3f77-89ab-7def-8abc-0123456789ac&mode=record&event_type=engram.evidence.observed&from_ns=-9007199254740993&through_ns=1700000000000000202&page_cursor=snapshot%2Fpart%2B1%3D%3D",
      options: {
        headers: {
          Accept: "application/json",
          "X-Engram-Timeline-Capability": timelineCapability,
        },
      },
    },
  ]);
  assert.doesNotMatch(timelineRequests[0].url, /capability/i);
  await assert.rejects(
    openTimelinePage(
      apiBase,
      {
        robotId: "018f3f77-89ab-7def-8abc-0123456789ab",
        bootId: "018f3f77-89ab-7def-8abc-0123456789ac",
        mode: "record",
        pageCursor: "opaque-expired-or-invalid-cursor",
      },
      timelineCapability,
      async () => ({
        ok: false,
        status: 400,
        async json() {
          return {
            error: {
              code: "ENGRAM_TIMELINE_CURSOR_REJECTED",
              message: "event timeline cursor was rejected",
              suggested_recovery:
                "Restart pagination with the same exact timeline query.",
            },
          };
        },
      }),
    ),
    /ENGRAM_TIMELINE_CURSOR_REJECTED: event timeline cursor was rejected Restart pagination with the same exact timeline query\./,
  );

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

test("Inspector exposes only observed/record filters and stable timeline states", () => {
  const document = readFileSync(
    new URL("../app/events/index.html", import.meta.url),
    "utf8",
  );
  const script = readFileSync(
    new URL("../app/events/app.js", import.meta.url),
    "utf8",
  );
  const styles = readFileSync(
    new URL("../app/events/styles.css", import.meta.url),
    "utf8",
  );

  for (const expected of [
    'id="time-mode"',
    'value="observed"',
    'value="record"',
    'id="event-type"',
    'id="from-ns"',
    'id="through-ns"',
    'id="timeline-capability"',
    'type="password"',
    'id="timeline-results"',
    'aria-busy="false"',
    'aria-live="polite"',
    'id="exact-event-form"',
    'id="exact-event-id"',
    'id="memory-capability"',
    'aria-describedby="memory-capability-note"',
  ]) {
    assert.match(document, new RegExp(expected));
  }
  assert.doesNotMatch(document, /value="world"/i);
  assert.match(document, /ephemeral native\s+Rerun/i);
  assert.match(document, /does not claim decoded video.*3D/ims);
  assert.doesNotMatch(document, /name="page_cursor"/);
  assert.match(document, /up to 64 events/i);
  assert.match(document, /local development only/i);
  assert.match(document, /authority is not evaluated/i);
  assert.match(document, /1024 UTF-8 bytes/i);

  for (const expected of [
    'querySelector("#time-mode")',
    'querySelector("#event-type")',
    'querySelector("#from-ns")',
    'querySelector("#through-ns")',
    'querySelector("#timeline-capability")',
    "openTimelinePage(",
    "payload.next_page_cursor",
    "Object.freeze(",
    "new AbortController()",
    'setAttribute("aria-busy"',
    "parseExactEventTarget(",
    "openExactEvent(",
    "renderExactEvent(",
    "activeEvidenceApiBase()",
    "resolvedExactApiBase = requestApiBase",
    "resetEvidenceSelection()",
    "target.focus(",
  ]) {
    assert.match(
      script,
      new RegExp(expected.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")),
    );
  }
  assert.doesNotMatch(
    script,
    /after-sequence|after_sequence|next_after_sequence/,
  );
  assert.match(
    script,
    /queryForm\.addEventListener\("input",[\s\S]*timelineAbortController\?\.abort\(\);[\s\S]*timelineRequests\.next\(\);/,
  );
  assert.match(
    script,
    /loadExactEventTarget\(\)[\s\S]*evidenceSelectionRequests\.next\(\);\s*resetEvidenceSelection\(\);/,
  );
  assert.match(
    script,
    /openExactEvent\([\s\S]*?exactTarget\.evidenceOrdinal,[\s\S]*?memoryCapability\.value,/,
    "the exact Event hop must use the independent memory capability",
  );
  assert.match(
    script,
    /querySelector\(\s*'\[data-exact-target="true"\]'\s*,?\s*\)/,
  );
  assert.equal(
    (
      script.match(
        /const requestSequence = evidenceSelectionRequests\.next\(\);/g,
      ) || []
    ).length,
    2,
    "Evidence resolution and Rerun opening must supersede each other through one gate",
  );
  assert.doesNotMatch(script, /evidenceRequests|rerunRequests/);
  assert.match(styles, /\.exact-evidence-target-control:focus/);
  assert.match(styles, /\.exact-target-badge/);
});
