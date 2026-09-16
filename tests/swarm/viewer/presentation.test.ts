import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  decodeSnapshot,
  SnapshotStream,
} from "../../../ui/swarm/src/presentation.ts";

const mission = "01955000-0000-7000-8000-000000000001";
const id = (last: number) =>
  Buffer.from(`0195500000007000800000000000000${last}`, "hex").toString(
    "base64",
  );
function frame() {
  return {
    schemaVersion: "engram.swarm-demo/presentation.v1",
    scope: {
      tenantId: id(2),
      siteId: id(3),
      missionId: id(1),
      runId: id(4),
      purpose: "SIMULATED",
    },
    time: {
      runId: id(4),
      epoch: "0",
      tick: "0",
      dtNumerator: 1,
      dtDenominator: 240,
    },
    mode: "RUN_MODE_DETERMINISTIC",
    sceneSha256: Buffer.alloc(32, 0xab).toString("base64"),
    configurationSha256: Buffer.alloc(32, 0xcd).toString("base64"),
    presentationSequence: "1",
    cursor: "1",
    bodies: [{ bodyName: "robot_01", pose: { xM: 1, qw: 1 } }],
    missionPhase: "MISSION_PHASE_READY",
    simulatedBodyCount: 1,
    activeRobotCount: 1,
    parkedRobotCount: 0,
    logicalAgentCount: 1,
    activeModelCalls: 0,
    sourceKind: "SOURCE_KIND_AUTHORED",
    energyMultiplier: 1,
    wearMultiplier: 1,
    events: [],
  };
}

test("canonical snapshot correlates its UUID bytes to the route and fills protobuf scalar defaults", () => {
  const snapshot = decodeSnapshot(JSON.stringify(frame()), mission);
  assert.equal(snapshot.bodies[0].pose.yM, 0);
  assert.equal(snapshot.bodies[0].pose.qw, 1);
  assert.equal(
    snapshot.sceneSha256,
    "q6urq6urq6urq6urq6urq6urq6urq6urq6urq6urq6s=",
  );
  assert.throws(
    () =>
      decodeSnapshot(
        JSON.stringify(frame()),
        "01955000-0000-7000-8000-000000000099",
      ),
    /scope/,
  );
});

test("newer physics tick at the same durable cursor advances, reordered data does not", () => {
  const stream = new SnapshotStream(mission);
  const initial = frame();
  assert.equal(stream.accept(JSON.stringify(initial)).status, "accepted");
  const moving = structuredClone(initial);
  moving.time.tick = "20";
  moving.presentationSequence = "2";
  moving.bodies[0].pose.xM = 2;
  assert.equal(stream.accept(JSON.stringify(moving)).status, "accepted");
  assert.equal(stream.accept(JSON.stringify(initial)).status, "discarded");
  assert.equal(stream.current?.bodies[0].pose.xM, 2);
  const restarted = structuredClone(initial);
  restarted.time.epoch = "1";
  restarted.presentationSequence = "3";
  restarted.cursor = "2";
  assert.equal(stream.accept(JSON.stringify(restarted)).status, "reset");
  assert.equal(stream.accept(JSON.stringify(moving)).status, "discarded");
  const gap = structuredClone(restarted);
  gap.cursor = "90"; // Every event is a full snapshot; a cursor jump is safe.
  gap.presentationSequence = "4";
  assert.equal(stream.accept(JSON.stringify(gap)).status, "accepted");
  assert.equal(stream.current?.cursor, "90");
});

test("invalid numbers, unbound bytes, unknown fields and changed immutable scope fail closed", () => {
  for (const change of [
    (v: any) => {
      v.time.epoch = "-1";
    },
    (v: any) => {
      v.time.tick = "18446744073709551616";
    },
    (v: any) => {
      v.sceneSha256 = "bad";
    },
    (v: any) => {
      v.configurationSha256 = "bad";
    },
    (v: any) => {
      delete v.configurationSha256;
    },
    (v: any) => {
      v.presentationSequence = "0";
    },
    (v: any) => {
      delete v.presentationSequence;
    },
    (v: any) => {
      v.mode = "RUN_MODE_UNSPECIFIED";
    },
    (v: any) => {
      v.bodies[0].pose.qw = 2;
    },
    (v: any) => {
      v.activeRobotCount = -1;
    },
    (v: any) => {
      v.energyMultiplier = 0;
    },
    (v: any) => {
      v.bodies.push(v.bodies[0]);
    },
    (v: any) => {
      v.time.runId = id(8);
    },
    (v: any) => {
      v.qpos = [1, 2, 3];
    },
  ]) {
    const value = frame();
    change(value);
    assert.throws(() => decodeSnapshot(JSON.stringify(value), mission));
  }
  const stream = new SnapshotStream(mission);
  stream.accept(JSON.stringify(frame()));
  const changed = frame();
  changed.scope.siteId = id(8);
  assert.throws(() => stream.accept(JSON.stringify(changed)), /identity/);
  assert.equal(stream.current?.scope.siteId, id(3));
});

test("a full paused heartbeat proves connection liveness without advancing simulation", () => {
  const stream = new SnapshotStream(mission);
  stream.accept(JSON.stringify(frame()));
  assert.equal(stream.accept(JSON.stringify(frame())).status, "heartbeat");
  assert.equal(stream.current?.time.tick, "0");
  const stale = frame();
  stale.cursor = "0";
  assert.equal(stream.accept(JSON.stringify(stale)).status, "discarded");
});

test("publisher sequence admits paused call counts and rejects invented poses, phases or identity", () => {
  const stream = new SnapshotStream(mission);
  const initial = frame();
  stream.accept(JSON.stringify(initial));
  const active = frame();
  active.presentationSequence = "2";
  active.activeModelCalls = 2;
  active.logicalAgentCount = 3;
  assert.equal(stream.accept(JSON.stringify(active)).status, "accepted");
  assert.equal(stream.current?.activeModelCalls, 2);
  assert.equal(stream.current?.time.tick, "0");
  assert.equal(stream.current?.cursor, "1");
  assert.equal(stream.accept(JSON.stringify(initial)).status, "discarded");
  const reused = structuredClone(active);
  reused.activeModelCalls = 0;
  assert.throws(() => stream.accept(JSON.stringify(reused)), /sequence/);
  for (const mutate of [
    (v: any) => {
      v.bodies[0].pose.xM = 2;
    },
    (v: any) => {
      v.missionPhase = "MISSION_PHASE_COMPLETE";
    },
    (v: any) => {
      v.configurationSha256 = Buffer.alloc(32, 0xef).toString("base64");
    },
    (v: any) => {
      v.energyMultiplier = 2;
    },
    (v: any) => {
      v.wearMultiplier = 2;
    },
  ]) {
    const invalid = structuredClone(active);
    invalid.presentationSequence = "3";
    mutate(invalid);
    assert.throws(() => stream.accept(JSON.stringify(invalid)));
    assert.equal(stream.current?.presentationSequence, "2");
  }
  const phase = structuredClone(active);
  phase.presentationSequence = "3";
  phase.cursor = "2";
  phase.missionPhase = "MISSION_PHASE_RUNNING";
  assert.equal(stream.accept(JSON.stringify(phase)).status, "accepted");
  // A newly bootstrapped session owns a new decoder and can start at one.
  const freshSession = new SnapshotStream(mission);
  assert.equal(freshSession.accept(JSON.stringify(initial)).status, "accepted");
});

test("display decoder accepts the canonical presentation response golden without uint64 rounding", () => {
  const cases = JSON.parse(
    readFileSync(
      new URL("../contracts/goldens/cases.json", import.meta.url),
      "utf8",
    ),
  );
  const wire = cases.cases.find(
    (value: any) => value.name === "presentation-config",
  ).json;
  const hex = Buffer.from(wire.scope.missionId, "base64").toString("hex");
  const route = `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
  const decoded = decodeSnapshot(JSON.stringify(wire), route);
  assert.equal(decoded.cursor, "9007199254740993");
  assert.equal(decoded.presentationSequence, "9007199254740993");
  assert.equal(decoded.activeModelCalls, 0);
  assert.equal(decoded.bodies[0].bodyName, "C1/base");
  const historical = cases.cases.find(
    (value: any) => value.name === "presentation-snapshot",
  ).json;
  assert.throws(() => decodeSnapshot(JSON.stringify(historical), route));
});
