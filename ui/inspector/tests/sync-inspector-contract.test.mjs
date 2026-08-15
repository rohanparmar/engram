import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import {
  createLatestRequestGate,
  loadLatestSyncIndex,
  loadSyncIndex,
  renderSyncIndex,
} from "../app/sync/app.js";

const CAPABILITY = "local-memory-inspector-capability-0123456789";
const ROBOT_ID = "01989abc-0000-7000-8000-000000000005";
const BOOT_ID = "01989abc-0000-7000-8000-000000000006";

function exactTime(seconds) {
  return {
    seconds: String(seconds),
    nanos: 0,
    rfc3339: "2023-11-14T22:13:20.000000000Z",
  };
}

function fixture() {
  return {
    contract_version: "engram.inspector-sync-index/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    observation_profile: "PERSISTED_HUB_FACTS_ONLY",
    receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
    connectivity_status_available: false,
    edge_runtime_status_available: false,
    controls_available: false,
    robots: [
      {
        robot_id: ROBOT_ID,
        connectivity_status: "UNKNOWN",
        edge_event_backlog_status: "NOT_REPORTED",
        edge_evidence_backlog_status: "NOT_REPORTED",
        edge_disk_status: "NOT_REPORTED",
        degraded_mode_status: "NOT_REPORTED",
        policy_version_status: "NOT_REPORTED",
        model_version_status: "NOT_REPORTED",
        artifact_update_hint_status: "NOT_REPORTED",
        controls_available: false,
        active_manifest: {
          active_manifest_version: "2",
          activation_generation: "18446744073709551615",
          registered_at: exactTime(1_700_000_000),
          integrity_verified: false,
        },
        boots: [
          {
            robot_boot_id: BOOT_ID,
            active_session_id: "01989abc-0000-7000-8000-000000000007",
            active_session_epoch: "18446744073709551615",
            session_count: "2",
            selected_protocol_version: "engram.sync.v1",
            active_session_opened_at: exactTime(1_700_000_000),
            head_updated_at: exactTime(1_700_000_001),
            cursor_receipt_id: "01989abc-0000-7000-8000-000000000008",
            resolved_through_source_sequence: "0",
            durable_watermark: "9",
            durable_beyond_contiguous_prefix: true,
            event_batch_operation_count: "3",
            event_results: {
              accepted: "1",
              duplicate: "1",
              rejected: "1",
              quarantined: "1",
            },
            event_result_reason_detail_status: "NOT_INCLUDED",
            latest_result_persisted_at: exactTime(1_700_000_002),
            evidence: {
              ticket_count: "3",
              upload_observation_count: "2",
              durability_receipt_count: "1",
              tickets_without_upload_observation_count: "1",
              uploads_without_durability_receipt_count: "1",
              latest_ticket_issued_at: exactTime(1_700_000_003),
              latest_upload_verified_at: exactTime(1_700_000_004),
              latest_durability_persisted_at: exactTime(1_700_000_005),
            },
          },
        ],
      },
    ],
  };
}

test("sync Inspector uses only the in-memory capability and the bounded route", async () => {
  const requests = [];
  const envelope = await loadSyncIndex(
    "http://127.0.0.1:8081/",
    CAPABILITY,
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

  assert.equal(
    envelope.robots[0].boots[0].active_session_epoch,
    String(2n ** 64n - 1n),
  );
  assert.deepEqual(requests, [
    {
      url: "http://127.0.0.1:8081/v1/sync",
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

test("sync Inspector renders Hub facts and explicit source gaps without liveness claims", () => {
  const html = renderSyncIndex(fixture());
  assert.match(html, /LOCAL DEVELOPMENT ONLY/);
  assert.match(html, /Connectivity unknown/);
  assert.match(html, /not a heartbeat/i);
  assert.match(html, /18446744073709551615/);
  assert.match(html, /Hub-local contiguous sequence/);
  assert.match(html, /Tickets without upload observation/);
  assert.match(html, /Detailed Event error reasons.+NOT INCLUDED/s);
  assert.match(html, /Retry unavailable/);
  assert.match(html, /Pause unavailable/);
  assert.doesNotMatch(html, /robot online|last seen/i);
});

test("sync Inspector rejects fabricated authority, liveness, controls, and malformed exact values", () => {
  for (const mutate of [
    (value) => {
      value.authority_evaluated = true;
    },
    (value) => {
      value.connectivity_status_available = true;
    },
    (value) => {
      value.robots[0].connectivity_status = "ONLINE";
    },
    (value) => {
      value.robots[0].controls_available = true;
    },
    (value) => {
      value.robots[0].boots[0].active_session_epoch = "01";
    },
  ]) {
    const invalid = fixture();
    mutate(invalid);
    assert.throws(
      () => renderSyncIndex(invalid),
      /authority|connectivity|control|uint64/i,
    );
  }
});

test("sync Inspector escapes hostile stored text and rejects remote capability targets", async () => {
  const hostile = fixture();
  hostile.robots[0].boots[0].selected_protocol_version =
    '<img src=x onerror="boom">';
  const html = renderSyncIndex(hostile);
  assert.doesNotMatch(html, /<img/);
  assert.match(html, /&lt;img/);

  await assert.rejects(
    loadSyncIndex("https://api.example.com", CAPABILITY, async () => {
      throw new Error("remote fetch must not run");
    }),
    /loopback/i,
  );
});

test("an older overlapping sync response cannot replace the latest projection", async () => {
  let resolveFirst;
  let resolveSecond;
  const firstResponse = new Promise((resolve) => {
    resolveFirst = resolve;
  });
  const secondResponse = new Promise((resolve) => {
    resolveSecond = resolve;
  });
  const requests = createLatestRequestGate();
  const response = (body) => ({
    ok: true,
    status: 200,
    async json() {
      return body;
    },
  });
  const firstSequence = requests.next();
  const first = loadLatestSyncIndex(
    requests,
    firstSequence,
    "http://127.0.0.1:8081",
    CAPABILITY,
    (url) => (url.includes(":8081") ? firstResponse : secondResponse),
  );
  const secondSequence = requests.next();
  const second = loadLatestSyncIndex(
    requests,
    secondSequence,
    "http://127.0.0.1:8082",
    CAPABILITY,
    (url) => (url.includes(":8081") ? firstResponse : secondResponse),
  );

  const latest = fixture();
  latest.robots[0].boots[0].active_session_epoch = "3";
  resolveSecond(response(latest));
  assert.equal((await second).robots[0].boots[0].active_session_epoch, "3");
  resolveFirst(response(fixture()));
  assert.equal(await first, null);
});

test("contract-valid long diagnostic versions wrap instead of clipping", async () => {
  const envelope = fixture();
  envelope.robots[0].active_manifest.active_manifest_version = "m".repeat(256);
  envelope.robots[0].boots[0].selected_protocol_version = "p".repeat(128);
  assert.match(renderSyncIndex(envelope), new RegExp(`m{256}|p{128}`));

  const css = await readFile(
    new URL("../app/sync/styles.css", import.meta.url),
    "utf8",
  );
  assert.match(css, /\.sync-(?:robot|boot) dd[^}]*overflow-wrap:\s*anywhere/s);
});
