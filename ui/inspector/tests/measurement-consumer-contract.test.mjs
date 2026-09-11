import assert from "node:assert/strict";
import test from "node:test";
import * as inspector from "../app/memory-inspector.js";

const IMPORT = "01950000-0000-7000-8000-000000000990";
const EVENT = "01950000-0000-7000-8000-000000000991";
const ACTOR = "01950000-0000-7000-8000-000000000992";
const CAPABILITY = "measurement-local-test-capability-123456";
const hash = "a".repeat(64);
const time = {
  seconds: "1700000000",
  nanos: 101,
  rfc3339: "2023-11-14T22:13:20.000000101Z",
};
const artifact = (kind, name) => ({
  kind: `HOMEWALK_ARTIFACT_KIND_${kind}`,
  hash_profile: "HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES",
  artifact: { name, version: "1", content_hash: hash },
});
function report() {
  const clock = artifact("CLOCK_QUALIFICATION", "clock");
  const frame = artifact("FRAME_QUALIFICATION", "frame");
  const quality = artifact("WORLD_PROFILE", "quality");
  return {
    contract_version: "engram.native-measurement-explanation/draft-v1",
    import_id: IMPORT,
    checked_at: time,
    canonical_observations_available: false,
    validator_version: "test-validator",
    request_sha256: hash,
    world_profile_sha256: hash,
    source_policy_sha256: hash,
    installed_measurement_artifacts: { clock, frame, quality },
    candidates: [
      {
        candidate_id: "mug <left>",
        verdict: "UNKNOWN",
        reasons: [
          "CLOCK_INPUT_UNAVAILABLE",
          "NATIVE_QUALIFICATION_UNAVAILABLE",
        ],
      },
    ],
    measurement_sources: [
      {
        event_id: EVENT,
        actor_id: ACTOR,
        event_wire_sha256: hash,
        measurement_contract_version:
          "engram.homewalk-observation-measurement/v1",
        candidate: {
          source_session_id: "session",
          source_package_sha256: hash,
          imported_revision: "18446744073709551615",
          candidate_batch_event_id: EVENT,
          candidate_batch_sha256: hash,
          external_candidate_id: "mug <left>",
          candidate_sha256: hash,
        },
        source_evidence: [{ event_id: EVENT, evidence_ref_ordinal: 0 }],
        source_frame: "map",
        measured_at: time,
        measurement_valid_time: { start: time, end: null },
        clock_uncertainty_ns: null,
        subject_bounds: {
          coordinate_frame: "map",
          min_x_m: -1,
          min_y_m: 0,
          min_z_m: 0,
          max_x_m: 1,
          max_y_m: 2,
          max_z_m: 3,
        },
        reference_bounds: null,
        subject_error_bound_m: 0,
        reference_error_bound_m: null,
        clock_qualification: clock,
        frame_qualification: frame,
        quality_profile: quality,
      },
    ],
  };
}

test("measurement explanation preserves exact retained source values and unavailable uncertainty", async () => {
  const payload = report();
  let request;
  const result = await inspector.openNativeMeasurementReport(
    "http://127.0.0.1:8081",
    IMPORT,
    CAPABILITY,
    async (url, options) => {
      request = { url, options };
      return new Response(JSON.stringify(payload));
    },
  );
  assert.equal(
    request.url,
    `http://127.0.0.1:8081/v1/homewalk/imports/${IMPORT}/measurements`,
  );
  assert.equal(
    request.options.headers["X-Engram-Memory-Capability"],
    CAPABILITY,
  );
  assert.equal(request.options.cache, "no-store");
  assert.equal(request.options.redirect, "error");
  const html = inspector.renderNativeMeasurementReport(result);
  assert.match(html, /Uncertainty unavailable/);
  assert.match(html, /Open evidence metadata/);
  assert.match(html, /data-native-evidence-ordinal="0"/);
  assert.match(html, new RegExp(`data-native-evidence-import="${IMPORT}"`));
  assert.match(html, /18446744073709551615/);
  assert.match(html, /000000101Z/);
  assert.match(html, /mug &lt;left&gt;/);
  assert.match(html, /CLOCK_INPUT_UNAVAILABLE/);
  assert.match(html, /Installed measurement artifacts/);
  assert.match(html, /Signed source artifacts/);
  assert.match(html, /not canonical observations/);
  assert.doesNotMatch(html, /href="\.\.\/entities/);
});

test("changing import or scope clears measurements and refuses late results", async () => {
  class Element extends EventTarget {
    value = "";
    innerHTML = "";
    textContent = "";
    attrs = {};
    setAttribute(key, value) {
      this.attrs[key] = value;
    }
  }
  const elements = Object.fromEntries(
    [
      "native-measurements-button",
      "native-import-id",
      "native-measurements-status",
      "native-measurements-results",
    ].map((id) => [id, new Element()]),
  );
  const api = new Element();
  api.value = "http://127.0.0.1:8081";
  const capability = new Element();
  capability.value = CAPABILITY;
  const input = elements["native-import-id"];
  input.value = IMPORT;
  const pending = [];
  inspector.setupNativeMeasurements(
    api,
    capability,
    { querySelector: (selector) => elements[selector.slice(1)] },
    async (url, options) =>
      new Promise((resolve) => pending.push({ resolve, options })),
  );
  const button = elements["native-measurements-button"];
  const results = elements["native-measurements-results"];
  button.dispatchEvent(new Event("click"));
  assert.equal(pending.length, 1);
  input.value = EVENT;
  input.dispatchEvent(new Event("input"));
  assert.equal(pending[0].options.signal.aborted, true);
  pending[0].resolve(new Response(JSON.stringify(report())));
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(results.innerHTML, "");
  input.value = IMPORT;
  button.dispatchEvent(new Event("click"));
  pending[1].resolve(new Response(JSON.stringify(report())));
  await new Promise((resolve) => setImmediate(resolve));
  assert.match(results.innerHTML, /Uncertainty unavailable/);
  capability.dispatchEvent(new Event("input"));
  assert.equal(results.innerHTML, "");
  assert.equal(button.attrs["aria-busy"], "false");
});

test("measurement display refuses inconsistent times, malformed provenance and omitted uncertainty", () => {
  const mutations = [
    (p) => {
      p.checked_at = { ...time, seconds: 1700000000 };
    },
    (p) => {
      p.checked_at = { ...time, seconds: "1700000001" };
    },
    (p) => {
      p.checked_at = { ...time, nanos: 102 };
    },
    (p) => {
      p.checked_at = { ...time, rfc3339: "2023-02-30T22:13:20.000000101Z" };
    },
    (p) => {
      p.measurement_sources[0].clock_uncertainty_ns = 0;
    },
    (p) => {
      p.measurement_sources[0].clock_uncertainty_ns = "18446744073709551616";
    },
    (p) => {
      delete p.measurement_sources[0].clock_uncertainty_ns;
    },
    (p) => {
      p.measurement_sources[0].candidate.imported_revision = "01";
    },
    (p) => {
      p.measurement_sources[0].subject_bounds.max_x_m = Infinity;
    },
    (p) => {
      p.measurement_sources[0].subject_error_bound_m = -1;
    },
    (p) => {
      p.measurement_sources[0].measurement_valid_time.end = time;
    },
    (p) => {
      delete p.measurement_sources[0].source_evidence[0].evidence_ref_ordinal;
    },
    (p) => {
      p.measurement_sources[0].candidate.external_candidate_id = "absent";
    },
    (p) => {
      p.measurement_sources.push(p.measurement_sources[0]);
    },
    (p) => {
      p.candidates.push(p.candidates[0]);
    },
    (p) => {
      p.installed_measurement_artifacts.clock.kind =
        "HOMEWALK_ARTIFACT_KIND_WORLD_PROFILE";
    },
    (p) => {
      p.measurement_sources[0].event_wire_sha256 = "A".repeat(64);
    },
    (p) => {
      p.canonical_observations_available = true;
    },
    (p) => {
      p.installed_measurement_artifacts.extra =
        p.installed_measurement_artifacts.clock;
    },
  ];
  for (const mutate of mutations) {
    const payload = structuredClone(report());
    mutate(payload);
    assert.throws(
      () => inspector.renderNativeMeasurementReport(payload),
      undefined,
      mutate.toString(),
    );
  }
});

test("measurement transport refuses mismatched imports, malformed UTF8 and unbounded bodies", async () => {
  const open = (response) =>
    inspector.openNativeMeasurementReport(
      "http://127.0.0.1:8081",
      IMPORT,
      CAPABILITY,
      async () => response,
    );
  await assert.rejects(
    open(new Response(JSON.stringify({ ...report(), import_id: EVENT }))),
    /different import/,
  );
  await assert.rejects(
    open(new Response(new Uint8Array([0xc3, 0x28]))),
    /invalid/,
  );
  await assert.rejects(
    open(new Response('"' + "x".repeat(1_048_576) + '"')),
    /bounded/,
  );
  await assert.rejects(
    open(new Response(CAPABILITY, { status: 403 })),
    (error) =>
      /unavailable/.test(error.message) && !error.message.includes(CAPABILITY),
  );
});

test("explicit zero and maximum uncertainty remain exact and signed artifacts remain distinct", () => {
  const payload = structuredClone(report());
  payload.measurement_sources[0].clock_uncertainty_ns = "0";
  payload.measurement_sources[0].clock_qualification.artifact.content_hash =
    "b".repeat(64);
  let html = inspector.renderNativeMeasurementReport(payload);
  assert.doesNotMatch(html, /Uncertainty unavailable/);
  assert.match(html, /clock uncertainty ns<\/dt><dd><code>0<\/code>/);
  assert.match(html, new RegExp("b".repeat(64)));
  assert.match(html, new RegExp("a".repeat(64)));
  payload.measurement_sources[0].clock_uncertainty_ns = "18446744073709551615";
  html = inspector.renderNativeMeasurementReport(payload);
  assert.match(
    html,
    /clock uncertainty ns<\/dt><dd><code>18446744073709551615<\/code>/,
  );
});

test("measurement explanations preserve empty input, complete 256-item output and reject time aliases", async () => {
  const payload = report();
  payload.measurement_sources = [];
  payload.candidates[0].reasons = ["MEASUREMENT_INPUT_UNAVAILABLE"];
  assert.match(
    inspector.renderNativeMeasurementReport(payload),
    /No retained measurement inputs/,
  );
  payload.checked_at = {
    ...time,
    rfc3339: "2023-11-15T03:43:20.000000101+05:30",
  };
  assert.throws(
    () => inspector.renderNativeMeasurementReport(payload),
    /canonical/,
  );
  payload.checked_at = time;
  payload.candidates = Array.from({ length: 256 }, (_, i) => ({
    candidate_id: `candidate-${i}`,
    verdict: "UNKNOWN",
    reasons: ["NATIVE_QUALIFICATION_UNAVAILABLE"],
  }));
  const source = report().measurement_sources[0];
  payload.measurement_sources = payload.candidates.map((candidate, i) => ({
    ...source,
    event_id: `01950000-0000-7000-8000-${String(i).padStart(12, "0")}`,
    candidate: {
      ...source.candidate,
      external_candidate_id: candidate.candidate_id,
    },
  }));
  const result = await inspector.openNativeMeasurementReport(
    "http://127.0.0.1:8081",
    IMPORT,
    CAPABILITY,
    async () => new Response(JSON.stringify(payload)),
  );
  const html = inspector.renderNativeMeasurementReport(result);
  assert.equal((html.match(/Signed source artifacts/g) || []).length, 256);
  payload.measurement_sources.push(source);
  assert.throws(
    () => inspector.renderNativeMeasurementReport(payload),
    /bounded item/,
  );
});

test("measurement times require canonical UTC nanoseconds across the Protobuf range", () => {
  for (const checked of [
    { seconds: "1700000000", nanos: 0, rfc3339: "2023-11-14T22:13:20Z" },
    {
      seconds: "1700000000",
      nanos: 100000000,
      rfc3339: "2023-11-14T22:13:20.1Z",
    },
    {
      seconds: "-62167219200",
      nanos: 0,
      rfc3339: "0000-01-01T00:00:00.000000000Z",
    },
  ])
    assert.throws(
      () =>
        inspector.renderNativeMeasurementReport({
          ...report(),
          checked_at: checked,
        }),
      /canonical/,
    );
  for (const checked of [
    {
      seconds: "-62135596800",
      nanos: 0,
      rfc3339: "0001-01-01T00:00:00.000000000Z",
    },
    {
      seconds: "253402300799",
      nanos: 999999999,
      rfc3339: "9999-12-31T23:59:59.999999999Z",
    },
    {
      seconds: "-1",
      nanos: 999999999,
      rfc3339: "1969-12-31T23:59:59.999999999Z",
    },
  ])
    assert.ok(
      inspector
        .renderNativeMeasurementReport({ ...report(), checked_at: checked })
        .includes(checked.rfc3339),
    );
});

test("measurement imported revision is positive while uncertainty permits zero", () => {
  const payload = report();
  payload.measurement_sources[0].candidate.imported_revision = "0";
  assert.throws(
    () => inspector.renderNativeMeasurementReport(payload),
    /positive/,
  );
  payload.measurement_sources[0].candidate.imported_revision = "1";
  payload.measurement_sources[0].clock_uncertainty_ns = "0";
  assert.match(
    inspector.renderNativeMeasurementReport(payload),
    /clock uncertainty ns<\/dt><dd><code>0<\/code>/,
  );
});

test("complete reason codes are bounded without hiding profile mismatch UNKNOWN", () => {
  const payload = structuredClone(report());
  payload.candidates[0].reasons = Array(257).fill("CLOCK_INPUT_UNAVAILABLE");
  assert.throws(
    () => inspector.renderNativeMeasurementReport(payload),
    /reason/i,
  );
  payload.candidates[0].reasons = ["clock_input_unavailable"];
  assert.throws(
    () => inspector.renderNativeMeasurementReport(payload),
    /reason/i,
  );
  payload.candidates[0].reasons = ["MEASUREMENT_PROFILE_MISMATCH"];
  payload.measurement_sources[0].clock_qualification.artifact.content_hash =
    "b".repeat(64);
  const html = inspector.renderNativeMeasurementReport(payload);
  assert.match(html, /UNKNOWN/);
  assert.match(html, /MEASUREMENT_PROFILE_MISMATCH/);
  assert.match(html, new RegExp("a".repeat(64)));
  assert.match(html, new RegExp("b".repeat(64)));
  payload.candidates[0].reasons = Array(256).fill("CLOCK_INPUT_UNAVAILABLE");
  assert.equal(
    (
      inspector
        .renderNativeMeasurementReport(payload)
        .match(/CLOCK_INPUT_UNAVAILABLE/g) || []
    ).length,
    256,
  );
});
