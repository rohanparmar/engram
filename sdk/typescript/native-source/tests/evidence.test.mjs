import assert from "node:assert/strict";
import { test } from "node:test";
import * as client from "../client.js";

const importId = "01950000-0000-7000-8000-000000000601";
const eventId = "01950000-0000-7000-8000-000000000602";
const memory = "synthetic-memory-capability-0123456789";
const evidence = "synthetic-evidence-capability-0123456789";
function example() {
  return {
    contract_version: "engram.native-source-evidence/draft-v1",
    import_id: importId,
    checked_at: {
      seconds: "1700000000",
      nanos: 101,
      rfc3339: "2023-11-14T22:13:20.000000101Z",
    },
    canonical_observations_available: false,
    semantic_media_decoded: false,
    request_sha256: "12".repeat(32),
    source_policy_sha256: "34".repeat(32),
    event_id: eventId,
    event_wire_sha256: "56".repeat(32),
    reference_ordinal: "0",
    evidence_id: "01950000-0000-7000-8000-000000000603",
    selector_profile: "mcap-log-time-channel-order-half-open-v0",
    content_sha256: "78".repeat(32),
    file_bytes: "4096",
    privacy_class: "SITE_INTERNAL",
    topic: "/camera/left",
    selection: {
      start_time_ns: "9007199254740993",
      end_time_exclusive_ns: "18446744073709551615",
      frame_start: null,
      frame_end_exclusive: null,
    },
    messages: [
      {
        message_ordinal: "0",
        channel_message_ordinal: "0",
        channel_id: "65535",
        log_time_ns: "9007199254740993",
        publish_time_ns: "18446744073709551615",
      },
    ],
  };
}

test("source evidence SDK retains exact selector metadata under two distinct capability headers", async () => {
  const report = example();
  const received = await client.readNativeSourceEvidence(
    "http://127.0.0.1:8766",
    importId,
    eventId,
    "0",
    memory,
    evidence,
    async (url, options) => {
      assert.equal(
        url,
        `http://127.0.0.1:8766/v1/homewalk/imports/${importId}/evidence/${eventId}/0`,
      );
      assert.equal(options.headers["X-Engram-Memory-Capability"], memory);
      assert.equal(options.headers["X-Engram-Evidence-Capability"], evidence);
      assert.equal(options.cache, "no-store");
      assert.equal(options.redirect, "error");
      assert.ok(options.signal instanceof AbortSignal);
      return new Response(JSON.stringify(report));
    },
  );
  assert.deepEqual(received, report);
});

test("source evidence refuses wrong selector correlations and undeclared private fields", async () => {
  const variants = [
    (r) => {
      r.import_id = eventId;
    },
    (r) => {
      r.event_id = importId;
    },
    (r) => {
      r.reference_ordinal = "1";
    },
    (r) => {
      r.locator = "/private/capture.mcap";
    },
    (r) => {
      r.messages[0].sensor_metadata = { private: true };
    },
    (r) => {
      r.selection.private = true;
    },
    (r) => {
      r.checked_at.private = true;
    },
    (r) => {
      r.canonical_observations_available = true;
    },
    (r) => {
      r.semantic_media_decoded = true;
    },
    (r) => {
      r.messages[0].channel_id = "65536";
    },
    (r) => {
      r.messages[0].channel_id = "01";
    },
    (r) => {
      r.messages[0].log_time_ns = 9007199254740993;
    },
    (r) => {
      r.file_bytes = "18446744073709551616";
    },
    (r) => {
      r.content_sha256 = "AB".repeat(32);
    },
    (r) => {
      delete r.selection.frame_start;
    },
    (r) => {
      r.messages = Array(257).fill(r.messages[0]);
    },
    (r) => {
      r.topic = "é".repeat(2049);
    },
    (r) => {
      r.checked_at.nanos = 102;
    },
    (r) => {
      r.evidence_id = ` ${r.evidence_id}`;
    },
  ];
  for (const change of variants) {
    const payload = example();
    change(payload);
    await assert.rejects(
      client.readNativeSourceEvidence(
        "http://127.0.0.1",
        importId,
        eventId,
        "0",
        memory,
        evidence,
        async () => new Response(JSON.stringify(payload)),
      ),
    );
  }
});

test("source evidence refuses malformed selection or either credential before network access", async () => {
  let requests = 0;
  const fetcher = async () => {
    requests++;
    return new Response(JSON.stringify(example()));
  };
  for (const [i, e, ordinal, m, ev] of [
    [importId, eventId, "00", memory, evidence],
    [importId, eventId, 0, memory, evidence],
    [importId, eventId, "256", memory, evidence],
    [` ${importId}`, eventId, "0", memory, evidence],
    [importId, eventId, "0", "short", evidence],
    [importId, eventId, "0", memory, "short"],
  ])
    await assert.rejects(
      client.readNativeSourceEvidence(
        "http://127.0.0.1",
        i,
        e,
        ordinal,
        m,
        ev,
        fetcher,
      ),
    );
  assert.equal(requests, 0);
});

test("source evidence retains empty and point selections without inventing bounds", () => {
  const report = example();
  report.messages = [];
  report.selection = {
    start_time_ns: "0",
    end_time_exclusive_ns: null,
    frame_start: null,
    frame_end_exclusive: null,
  };
  report.reference_ordinal = "255";
  report.topic = "é".repeat(2048);
  report.file_bytes = "18446744073709551615";
  assert.deepEqual(client.validateNativeSourceEvidence(report), report);
});

test("source evidence transport refuses malformed UTF8, oversized bodies and upstream errors without echoing credentials", async () => {
  for (const response of [
    new Response(Uint8Array.of(0xff)),
    new Response(" ".repeat(1_048_577)),
    new Response(memory + evidence, { status: 403 }),
  ]) {
    await assert.rejects(
      client.readNativeSourceEvidence(
        "http://127.0.0.1",
        importId,
        eventId,
        "0",
        memory,
        evidence,
        async () => response,
      ),
      (error) =>
        !error.message.includes(memory) && !error.message.includes(evidence),
    );
  }
});

test("evidence reader rejects shaped metadata outside signed selection or physical channel order", async () => {
  const variants = [
    (r) => {
      r.topic = "/camera\u0000left";
    },
    (r) => {
      r.topic = "/camera\u0085left";
    },
    (r) => {
      r.selection.start_time_ns = null;
    },
    (r) => {
      r.selection.end_time_exclusive_ns = r.selection.start_time_ns;
    },
    (r) => {
      r.selection.frame_end_exclusive = "1";
    },
    (r) => {
      r.selection.frame_start = "2";
      r.selection.frame_end_exclusive = "1";
    },
    (r) => {
      r.messages[0].log_time_ns = "9007199254740992";
    },
    (r) => {
      r.messages[0].log_time_ns = r.selection.end_time_exclusive_ns;
    },
    (r) => {
      r.selection.end_time_exclusive_ns = null;
      r.messages[0].log_time_ns = "9007199254740994";
    },
    (r) => {
      r.selection.frame_start = "1";
    },
    (r) => {
      r.selection.frame_start = "0";
      r.selection.frame_end_exclusive = "1";
      r.messages[0].channel_message_ordinal = "1";
    },
    (r) => {
      r.messages.push({ ...r.messages[0] });
    },
    (r) => {
      r.messages.push({ ...r.messages[0], message_ordinal: "1" });
    },
    (r) => {
      r.messages.push({
        ...r.messages[0],
        message_ordinal: "1",
        channel_message_ordinal: "1",
        channel_id: "1",
      });
    },
    (r) => {
      r.messages[0].message_ordinal = "2";
      r.messages.push({
        ...r.messages[0],
        message_ordinal: "1",
        channel_message_ordinal: "1",
      });
    },
  ];
  for (const change of variants) {
    const payload = example();
    change(payload);
    await assert.rejects(
      client.readNativeSourceEvidence(
        "http://127.0.0.1",
        importId,
        eventId,
        "0",
        memory,
        evidence,
        async () => new Response(JSON.stringify(payload)),
      ),
    );
  }
});

test("evidence reader accepts exact point/frame selectors and nonmonotonic log time in physical message order", () => {
  const point = example();
  point.selection.end_time_exclusive_ns = null;
  point.selection.frame_start = "0";
  assert.deepEqual(client.validateNativeSourceEvidence(point), point);
  const report = example();
  report.messages[0].log_time_ns = "9007199254740995";
  report.messages.push({
    ...report.messages[0],
    message_ordinal: "2",
    channel_message_ordinal: "1",
    log_time_ns: "9007199254740993",
  });
  assert.deepEqual(client.validateNativeSourceEvidence(report), report);
});

test("evidence topic cannot silently replace unpaired Unicode surrogates", () => {
  const report = example();
  report.topic = "/camera/\ud800";
  assert.throws(() => client.validateNativeSourceEvidence(report));
});

test("evidence checked-at accepts every consistent UTC fractional precision", () => {
  for (let digits = 0; digits <= 9; digits++) {
    const report = example();
    const fraction = "123456789".slice(0, digits);
    report.checked_at = {
      seconds: "1700000000",
      nanos: Number(fraction.padEnd(9, "0")),
      rfc3339: `2023-11-14T22:13:20${digits ? "." + fraction : ""}Z`,
    };
    assert.deepEqual(client.validateNativeSourceEvidence(report), report);
    report.checked_at.nanos++;
    assert.throws(() => client.validateNativeSourceEvidence(report));
  }
});
