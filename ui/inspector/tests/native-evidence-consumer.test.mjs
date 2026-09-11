import assert from "node:assert/strict";
import test from "node:test";
import * as ui from "../app/memory-inspector.js";

const IMPORT = "01950000-0000-7000-8000-000000000601";
const EVENT = "01950000-0000-7000-8000-000000000602";
const MEMORY = "synthetic-memory-capability-0123456789";
const EVIDENCE = "synthetic-native-evidence-capability-0123456789";
function report() {
  return {
    contract_version: "engram.native-source-evidence/draft-v1",
    import_id: IMPORT,
    checked_at: {
      seconds: "1700000000",
      nanos: 101,
      rfc3339: "2023-11-14T22:13:20.000000101Z",
    },
    canonical_observations_available: false,
    semantic_media_decoded: false,
    request_sha256: "12".repeat(32),
    source_policy_sha256: "34".repeat(32),
    event_id: EVENT,
    event_wire_sha256: "56".repeat(32),
    reference_ordinal: "0",
    evidence_id: "01950000-0000-7000-8000-000000000603",
    selector_profile: "mcap-log-time-channel-order-half-open-v0",
    content_sha256: "78".repeat(32),
    file_bytes: "4096",
    privacy_class: "SITE_INTERNAL",
    topic: "/camera/<left>",
    selection: {
      start_time_ns: "9007199254740993",
      end_time_exclusive_ns: null,
      frame_start: null,
      frame_end_exclusive: null,
    },
    messages: [
      {
        message_ordinal: "0",
        channel_message_ordinal: "0",
        channel_id: "1",
        log_time_ns: "9007199254740993",
        publish_time_ns: "9007199254740993",
      },
    ],
  };
}

test("native metadata renders exact selector and explicitly undecoded evidence", () => {
  const html = ui.renderNativeSourceEvidence(report());
  assert.match(html, /9007199254740993/);
  assert.match(html, /semantic_media_decoded/);
  assert.match(html, /false/);
  assert.match(html, /&lt;left&gt;/);
  assert.doesNotMatch(html, /href=|src=/);
  assert.throws(() =>
    ui.renderNativeSourceEvidence({ ...report(), locator: "private" }),
  );
});

test("explicit metadata action uses separate credentials and clears late replies on every scope change", async () => {
  class Element extends EventTarget {
    value = "";
    innerHTML = "";
    textContent = "";
    dataset = {};
    attrs = {};
    setAttribute(k, v) {
      this.attrs[k] = v;
    }
  }
  const ids = [
    "native-import-id",
    "native-evidence-capability",
    "native-evidence-status",
    "native-evidence-results",
    "native-measurements-results",
    "native-measurements-button",
    "native-identity-form",
  ];
  const nodes = Object.fromEntries(ids.map((id) => [id, new Element()]));
  nodes["native-import-id"].value = IMPORT;
  nodes["native-evidence-capability"].value = EVIDENCE;
  const api = new Element();
  api.value = "http://127.0.0.1:8081";
  const memory = new Element();
  memory.value = MEMORY;
  const pending = [];
  ui.setupNativeSourceEvidence(
    api,
    memory,
    { querySelector: (s) => nodes[s.slice(1)] },
    (url, options) =>
      new Promise((resolve) => pending.push({ url, options, resolve })),
  );
  assert.equal(pending.length, 0);
  const button = new Element();
  button.dataset = {
    nativeEvidenceEvent: EVENT,
    nativeEvidenceOrdinal: "0",
    nativeEvidenceImport: IMPORT,
  };
  button.closest = () => button;
  const click = () => {
    const event = new Event("click");
    Object.defineProperty(event, "target", { value: button });
    nodes["native-measurements-results"].dispatchEvent(event);
  };
  for (const input of [
    api,
    memory,
    nodes["native-import-id"],
    nodes["native-evidence-capability"],
  ]) {
    click();
    const request = pending.at(-1);
    assert.equal(request.options.headers["X-Engram-Memory-Capability"], MEMORY);
    assert.equal(
      request.options.headers["X-Engram-Evidence-Capability"],
      EVIDENCE,
    );
    input.dispatchEvent(new Event("input"));
    assert.equal(request.options.signal.aborted, true);
    request.resolve(new Response(JSON.stringify(report())));
    await new Promise((resolve) => setImmediate(resolve));
    assert.equal(nodes["native-evidence-results"].innerHTML, "");
  }
  click();
  pending.at(-1).resolve(new Response(JSON.stringify(report())));
  await new Promise((resolve) => setImmediate(resolve));
  assert.match(nodes["native-evidence-results"].innerHTML, /9007199254740993/);
  nodes["native-measurements-button"].dispatchEvent(new Event("click"));
  assert.equal(nodes["native-evidence-results"].innerHTML, "");
  click();
  pending.at(-1).resolve(new Response("private error body", { status: 403 }));
  await new Promise((resolve) => setImmediate(resolve));
  assert.match(
    nodes["native-evidence-results"].innerHTML,
    /Evidence metadata unavailable/,
  );
  assert.doesNotMatch(
    nodes["native-evidence-results"].innerHTML,
    /private error body|9007199254740993/,
  );
  const count = pending.length;
  button.dataset.nativeEvidenceImport = EVENT;
  click();
  assert.equal(pending.length, count);
  assert.equal(nodes["native-evidence-results"].innerHTML, "");
});
