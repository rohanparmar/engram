import assert from "node:assert/strict";
import test from "node:test";

import {
  createLatestRequestGate,
  loadLatestRobotManifestHistory,
  loadRobotManifestHistory,
  loadLatestRobotRegistry,
  loadRobotRegistry,
  renderRobotManifestHistory,
  renderRobotRegistry,
} from "../app/robots/app.js";

const ROBOT_ID = "01989abc-0000-7000-8000-000000000005";
const CAPABILITY = "local-memory-inspector-capability-0123456789";

function fixture() {
  return {
    contract_version: "engram.inspector-robot-index/draft-v1",
    authority_evaluated: false,
    runtime_capability_evaluated: false,
    connectivity_status_available: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    declaration_profile: "RETAINED_MANIFEST_DECLARATIONS",
    projection_profile: "BOUNDED_SAFE_MANIFEST_PROJECTION",
    projection_omissions: [
      "SOFTWARE_VERSIONS",
      "SENSOR_LIMITS",
      "EFFECTOR_LIMITS",
      "PAYLOAD_AND_REACH_LIMITS",
      "SKILL_PROCEDURE_IDS",
      "FRAME_TRANSFORM_VALUES",
      "SIGNATURE_CERTIFICATE_AND_EVIDENCE_BYTES",
    ],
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

function historyFixture() {
  const first = structuredClone(fixture().robots[0]);
  delete first.active_manifest_version;
  delete first.robot_id;
  first.manifest_version = "1";
  first.activation_generation = "1";
  first.active_at_read = false;
  first.activated_at = first.registered_at;
  first.change_from_previous_activation = null;
  first.skills = [];

  const second = structuredClone(fixture().robots[0]);
  delete second.active_manifest_version;
  delete second.robot_id;
  second.manifest_version = "2";
  second.activation_generation = "2";
  second.active_at_read = true;
  second.activated_at = second.registered_at;
  second.change_from_previous_activation = {
    previous_manifest_version: "1",
    compatibility_kind: "ADDITIVE",
    changed_domains: ["SKILLS"],
    invalidates_bindings: true,
    invalidates_compiled_memory: true,
    requires_immediate_activation: false,
    may_require_operator_approval: true,
    classification_only: true,
  };

  return {
    contract_version: "engram.inspector-robot-manifest-history/draft-v1",
    authority_evaluated: false,
    activation_approval_evaluated: false,
    runtime_capability_evaluated: false,
    connectivity_status_available: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    declaration_profile: "RETAINED_MANIFEST_DECLARATIONS",
    projection_profile: "BOUNDED_SAFE_MANIFEST_PROJECTION",
    projection_omissions: [
      "SOFTWARE_VERSIONS",
      "SENSOR_LIMITS",
      "EFFECTOR_LIMITS",
      "PAYLOAD_AND_REACH_LIMITS",
      "SKILL_PROCEDURE_IDS",
      "FRAME_TRANSFORM_VALUES",
      "SIGNATURE_CERTIFICATE_AND_EVIDENCE_BYTES",
    ],
    integrity_profile: "UNVERIFIED_DRAFT",
    scope_interpretation: "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
    diff_basis: "RECOMPUTED_WITH_CURRENT_DRAFT_CLASSIFIER",
    diff_recorded_at_activation: false,
    robot_id: ROBOT_ID,
    active_manifest_version_at_read: "2",
    active_activation_generation_at_read: "2",
    versions: [first, second],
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
  assert.match(html, /sensor limits/i);
  assert.match(html, /effector limits/i);
  assert.match(
    html,
    new RegExp(`aria-label="Load retained history for robot ${ROBOT_ID}"`),
  );
});

test("robot registry rejects fabricated integrity and malformed envelopes", () => {
  const forged = fixture();
  forged.robots[0].integrity_verified = true;
  assert.throws(() => renderRobotRegistry(forged), /integrity/i);
  const oversized = fixture();
  oversized.robots = Array.from({ length: 257 }, () => fixture().robots[0]);
  assert.throws(() => renderRobotRegistry(oversized), /bounded/i);
  const inventedRuntime = fixture();
  inventedRuntime.runtime_status = "ONLINE";
  assert.throws(
    () => renderRobotRegistry(inventedRuntime),
    /unexpected fields/i,
  );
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

test("manifest history uses a capability header and a query-free UUID path", async () => {
  const requests = [];
  const history = await loadRobotManifestHistory(
    "http://127.0.0.1:8081/",
    ROBOT_ID,
    CAPABILITY,
    async (url, options) => {
      requests.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return historyFixture();
        },
      };
    },
  );

  assert.equal(history.versions.length, 2);
  assert.deepEqual(requests, [
    {
      url: `http://127.0.0.1:8081/v1/robots/${ROBOT_ID}/manifest-history`,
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

test("manifest history renders immutable versions and conservative adjacent diffs", () => {
  const history = historyFixture();
  const inactive = structuredClone(history.versions[1]);
  inactive.manifest_version = "never-activated";
  inactive.activation_generation = null;
  inactive.active_at_read = false;
  inactive.activated_at = null;
  inactive.change_from_previous_activation = null;
  history.versions.push(inactive);
  const html = renderRobotManifestHistory(history);
  assert.match(html, /v1/);
  assert.match(html, /v2/);
  assert.match(html, /ACTIVE/);
  assert.match(html, /ADDITIVE/);
  assert.match(html, /SKILLS/);
  assert.match(html, /classification signal only/i);
  assert.match(html, /not activation approval/i);
  assert.match(html, /UNVERIFIED DRAFT/);
  assert.match(html, /Never activated/);
  assert.match(html, /not applicable and was not computed/i);
});

test("manifest history rejects fabricated authority, broken chains, and unbounded results", () => {
  const approved = historyFixture();
  approved.activation_approval_evaluated = true;
  assert.throws(() => renderRobotManifestHistory(approved), /approval/i);

  const broken = historyFixture();
  broken.versions[1].change_from_previous_activation.previous_manifest_version =
    "wrong";
  assert.throws(() => renderRobotManifestHistory(broken), /previous/i);

  const oversized = historyFixture();
  oversized.versions = Array.from(
    { length: 257 },
    () => historyFixture().versions[0],
  );
  assert.throws(() => renderRobotManifestHistory(oversized), /bounded/i);

  const inventedAuthority = historyFixture();
  inventedAuthority.activation_authority = "APPROVED";
  assert.throws(
    () => renderRobotManifestHistory(inventedAuthority),
    /unexpected fields/i,
  );
});

test("manifest history requires the active-at-read token to name the final activation", () => {
  const history = historyFixture();
  const third = structuredClone(history.versions[1]);
  third.manifest_version = "3";
  third.activation_generation = "3";
  third.active_at_read = false;
  third.change_from_previous_activation.previous_manifest_version = "2";
  history.versions.push(third);

  assert.throws(() => renderRobotManifestHistory(history), /final activation/i);
});

test("manifest history escapes hostile retained declaration text", () => {
  const history = historyFixture();
  history.versions[0].manifest_version = '<img src=x onerror="alert(1)">';
  history.versions[1].change_from_previous_activation.previous_manifest_version =
    history.versions[0].manifest_version;
  history.versions[1].skills[0].skill_name = "<script>alert(1)</script>";
  const html = renderRobotManifestHistory(history);
  assert.doesNotMatch(html, /<img src=x/);
  assert.doesNotMatch(html, /<script>alert/);
  assert.match(html, /&lt;img/);
  assert.match(html, /&lt;script&gt;/);
});

test("manifest history accepts only bounded printable-ASCII Core tokens", () => {
  const maximum = historyFixture();
  maximum.versions[0].manifest_version = "a".repeat(256);
  maximum.versions[1].change_from_previous_activation.previous_manifest_version =
    maximum.versions[0].manifest_version;
  assert.doesNotThrow(() => renderRobotManifestHistory(maximum));

  for (const token of [
    "a".repeat(257),
    "camera-\u202Espoofed",
    "camera\nspoofed",
  ]) {
    const invalid = historyFixture();
    invalid.versions[0].sensors[0].capability_id = token;
    assert.throws(
      () => renderRobotManifestHistory(invalid),
      /1 to 256 UTF-8 bytes of printable ASCII/i,
    );
  }
});

test("manifest history requires canonical UTC text matching exact seconds and nanos", () => {
  const exact = historyFixture();
  exact.versions[0].registered_at = {
    seconds: "1700000001",
    nanos: 123_456_789,
    rfc3339: "2023-11-14T22:13:21.123456789Z",
  };
  assert.doesNotThrow(() => renderRobotManifestHistory(exact));

  for (const timestamp of [
    {
      seconds: "1700000001",
      nanos: -1,
      rfc3339: "2023-11-14T22:13:21.000000000Z",
    },
    {
      seconds: "1700000001",
      nanos: 1_000_000_000,
      rfc3339: "2023-11-14T22:13:21.000000000Z",
    },
    {
      seconds: "1700000001",
      nanos: 0,
      rfc3339: "2023-11-14T23:13:21.000000000+01:00",
    },
    {
      seconds: "1700000001",
      nanos: 0,
      rfc3339: "2023-11-14T22:13:22.000000000Z",
    },
    {
      seconds: "253402300800",
      nanos: 0,
      rfc3339: "9999-12-31T23:59:59.000000000Z",
    },
  ]) {
    const invalid = historyFixture();
    invalid.versions[0].registered_at = timestamp;
    assert.throws(
      () => renderRobotManifestHistory(invalid),
      /canonical RFC 3339 UTC/i,
    );
  }
});

test("an older robot history response cannot replace a newer robot selection", async () => {
  const secondRobotId = "01989abc-0000-7000-8000-000000000006";
  let resolveFirst;
  let resolveSecond;
  const firstResponse = new Promise((resolve) => {
    resolveFirst = resolve;
  });
  const secondResponse = new Promise((resolve) => {
    resolveSecond = resolve;
  });
  const response = (body) => ({
    ok: true,
    status: 200,
    async json() {
      return body;
    },
  });
  const fetchImpl = (url) =>
    url.includes(ROBOT_ID) ? firstResponse : secondResponse;
  const requests = createLatestRequestGate();
  const firstSequence = requests.next();
  const first = loadLatestRobotManifestHistory(
    requests,
    firstSequence,
    "http://127.0.0.1:8081",
    ROBOT_ID,
    CAPABILITY,
    fetchImpl,
  );
  const secondSequence = requests.next();
  const second = loadLatestRobotManifestHistory(
    requests,
    secondSequence,
    "http://127.0.0.1:8081",
    secondRobotId,
    CAPABILITY,
    fetchImpl,
  );

  const latest = historyFixture();
  latest.robot_id = secondRobotId;
  resolveSecond(response(latest));
  assert.equal((await second).robot_id, secondRobotId);
  resolveFirst(response(historyFixture()));
  assert.equal(await first, null);
});
