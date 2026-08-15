import assert from "node:assert/strict";
import test from "node:test";

import {
  createLatestRequestGate,
  loadLatestRobotRegistry,
  loadRobotRegistry,
  renderRobotRegistry,
} from "../app/robots/app.js";

const ROBOT_ID = "01989abc-0000-7000-8000-000000000005";
const CAPABILITY = "local-memory-inspector-capability-0123456789";

function fixture() {
  return {
    contract_version: "engram.inspector-robot-index/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    integrity_profile: "UNVERIFIED_DRAFT",
    robots: [
      {
        robot_id: ROBOT_ID,
        active_manifest_version: "2",
        activation_generation: "2",
        manifest_storage_sha256: "ab".repeat(32),
        declared_content_hash: "cd".repeat(32),
        integrity_verified: false,
        signature_present: false,
        embodiment_family: "mobile-manipulator",
        issued_at: {
          seconds: "1700000000",
          nanos: 0,
          rfc3339: "2023-11-14T22:13:20.000000000Z",
        },
        registered_at: {
          seconds: "1700000001",
          nanos: 0,
          rfc3339: "2023-11-14T22:13:21.000000000Z",
        },
        sensors: [
          {
            capability_id: "front-camera",
            modality: "rgb",
            coordinate_frames: ["base"],
            status: "AVAILABLE",
            maximum_privacy_class: "SITE_INTERNAL",
          },
        ],
        effectors: [],
        skills: [
          {
            skill_name: "pick",
            versions: ["1"],
            adapter_id: "pick-adapter",
            certificate_present: false,
            status: "AVAILABLE",
          },
        ],
        frames: [
          {
            frame_id: "base",
            parent_frame_id: null,
            transform_present: false,
            transform_evidence_present: false,
          },
        ],
        privacy_classes: ["SITE_INTERNAL"],
        local_model_capabilities: ["object-detection"],
        network: {
          public_cloud_available: false,
          site_network_available: true,
          estimated_upstream_bytes_per_second: "1000",
          estimated_downstream_bytes_per_second: "2000",
          supported_transports: ["grpc"],
        },
        offline_capabilities_defined: false,
        safety_profile: {
          profile_id: "site-safe",
          version: "1",
          protected_effect_classes: ["contact"],
          hard_stop_conditions: ["estop"],
          declared_content_hash: "ef".repeat(32),
        },
      },
    ],
  };
}

test("robot registry uses the memory capability and no query parameters", async () => {
  const requests = [];
  const receipt = await loadRobotRegistry(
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

  assert.equal(receipt.robots[0].robot_id, ROBOT_ID);
  assert.deepEqual(requests, [
    {
      url: "http://127.0.0.1:8081/v1/robots",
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

test("robot registry renders active capabilities and honest Draft gaps", () => {
  const html = renderRobotRegistry(fixture());
  assert.match(html, /mobile-manipulator/);
  assert.match(html, /front-camera/);
  assert.match(html, /pick-adapter/);
  assert.match(html, /UNVERIFIED DRAFT/);
  assert.match(html, /Offline semantics not defined/);
  assert.match(html, /activation generation 2/i);
});

test("robot registry rejects fabricated integrity and malformed envelopes", () => {
  const forged = fixture();
  forged.robots[0].integrity_verified = true;
  assert.throws(() => renderRobotRegistry(forged), /integrity/i);
  const oversized = fixture();
  oversized.robots = Array.from({ length: 257 }, () => fixture().robots[0]);
  assert.throws(() => renderRobotRegistry(oversized), /bounded/i);
});

test("robot registry preserves exact uint64 strings and rejects remote capability targets", async () => {
  const maximum = fixture();
  maximum.robots[0].activation_generation = "18446744073709551615";
  maximum.robots[0].network.estimated_upstream_bytes_per_second =
    "18446744073709551615";
  assert.match(renderRobotRegistry(maximum), /18446744073709551615/);

  for (const base of [
    "https://api.example.com",
    "https://localhost.evil.example",
    "http://operator@localhost:8081",
  ]) {
    await assert.rejects(
      loadRobotRegistry(base, CAPABILITY, async () => {
        throw new Error("remote fetch must not run");
      }),
      /loopback|credentials/i,
    );
  }
});

test("an older overlapping response cannot replace the latest registry", async () => {
  let resolveFirst;
  let resolveSecond;
  const firstResponse = new Promise((resolve) => {
    resolveFirst = resolve;
  });
  const secondResponse = new Promise((resolve) => {
    resolveSecond = resolve;
  });
  const fetchImpl = (url) =>
    url.includes(":8081") ? firstResponse : secondResponse;
  const response = (body) => ({
    ok: true,
    status: 200,
    async json() {
      return body;
    },
  });
  const requests = createLatestRequestGate();
  const firstSequence = requests.next();
  const first = loadLatestRobotRegistry(
    requests,
    firstSequence,
    "http://127.0.0.1:8081",
    CAPABILITY,
    fetchImpl,
  );
  const secondSequence = requests.next();
  const second = loadLatestRobotRegistry(
    requests,
    secondSequence,
    "http://127.0.0.1:8082",
    CAPABILITY,
    fetchImpl,
  );

  const latest = fixture();
  latest.robots[0].active_manifest_version = "latest";
  resolveSecond(response(latest));
  assert.equal((await second).robots[0].active_manifest_version, "latest");
  resolveFirst(response(fixture()));
  assert.equal(await first, null);
});
