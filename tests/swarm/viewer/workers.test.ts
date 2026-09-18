import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  decodeSnapshot,
  SnapshotStream,
} from "../../../ui/swarm/src/presentation.ts";
import { workerDetails } from "../../../ui/swarm/src/hud/workers.ts";

const cases = JSON.parse(
  readFileSync(
    new URL("../contracts/goldens/cases.json", import.meta.url),
    "utf8",
  ),
);
const baseline = cases.cases.find(
  (value: any) => value.name === "presentation-config",
).json;
const hex = Buffer.from(baseline.scope.missionId, "base64").toString("hex");
const mission = `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
const id = (value: number) =>
  Buffer.from(
    `01955000000070008000${value.toString(16).padStart(12, "0")}`,
    "hex",
  ).toString("base64");
function frame() {
  const value = structuredClone(baseline);
  value.workers = ["A1", "C1", "C2", "I1", "L1", "S1", "C3"].map(
    (name, index) => ({
      telemetry: {
        robotId: id(index + 10),
        robotName: name,
        role: "declared-role",
        parkedReplacement: name === "C3",
      },
      workerActorId: id(index + 30),
    }),
  );
  return value;
}
function next(value: any) {
  const result = structuredClone(value);
  result.presentationSequence = String(
    BigInt(result.presentationSequence) + 1n,
  );
  return result;
}

test("legacy snapshots expose no invented worker readings; message presence distinguishes empty custody", () => {
  assert.deepEqual(
    decodeSnapshot(JSON.stringify(baseline), mission).workers,
    [],
  );
  const raw = frame();
  raw.workers[0].telemetry.custody = {};
  const value = decodeSnapshot(JSON.stringify(raw), mission);
  assert.equal(value.workers.length, 7);
  assert.equal(
    value.workers.filter((w) => w.telemetry.parkedReplacement).length,
    1,
  );
  assert.deepEqual(value.workers[0].telemetry.custody, {
    attachedPartName: "",
    supportedPartName: "",
  });
  assert.equal(value.workers[1].telemetry.custody, undefined);
  assert.equal(value.workers[0].telemetry.energy, undefined);
});

test("measured energy, native service and canonical peer responsibility remain separate", () => {
  const raw = frame();
  raw.workers[0].telemetry.energy = {
    packName: "pack-A1",
    socFraction: 0.6,
    socErrorFraction: 0.02,
    voltageV: 48,
    currentA: -1,
  };
  raw.workers[0].telemetry.service = {
    executionId: "exchange-1",
    phase: "UNKNOWN",
    reason: "STOP_REQUESTED",
  };
  raw.workers[2].taskName = "solar-04.base";
  raw.workers[2].taskStatus = "OUTCOME_UNKNOWN";
  raw.workers[2].taskOwnerRobotId = raw.workers[0].telemetry.robotId;
  raw.workers[2].assignmentFence = "9";
  const value = decodeSnapshot(JSON.stringify(raw), mission);
  assert.equal(value.workers[0].telemetry.energy?.socFraction, 0.6);
  assert.equal(value.workers[0].telemetry.energy?.currentA, -1);
  assert.equal(value.workers[0].telemetry.service?.phase, "UNKNOWN");
  assert.equal(
    value.workers.find((w) => w.telemetry.robotName === "C2")?.taskStatus,
    "OUTCOME_UNKNOWN",
  );
});

test("worker decoding refuses invalid identities, invented health, unbound tasks and invalid sensor values", () => {
  for (const mutate of [
    (v: any) => v.workers.push(structuredClone(v.workers[0])),
    (v: any) =>
      (v.workers[1].telemetry.robotId = v.workers[0].telemetry.robotId),
    (v: any) =>
      (v.workers[1].telemetry.robotName = v.workers[0].telemetry.robotName),
    (v: any) => (v.workers[0].telemetry.health = "HEALTHY"),
    (v: any) => (v.workers[0].telemetry.parkedReplacement = "false"),
    (v: any) =>
      (v.workers[0].telemetry.energy = {
        packName: "pack-A1",
        socFraction: 1.01,
      }),
    (v: any) =>
      (v.workers[0].telemetry.energy = {
        packName: "pack-A1",
        socErrorFraction: -0.1,
      }),
    (v: any) =>
      (v.workers[0].telemetry.energy = {
        packName: "pack-A1",
        voltageV: "Infinity",
      }),
    (v: any) => (v.workers[0].taskStatus = "VERIFIED"),
    (v: any) =>
      Object.assign(v.workers[0], {
        taskName: "task",
        taskStatus: "RUNNING",
        taskOwnerRobotId: id(99),
        assignmentFence: "1",
      }),
    (v: any) =>
      Object.assign(v.workers[0], {
        taskName: "task",
        taskStatus: "RUNNING",
        taskOwnerRobotId: v.workers[0].telemetry.robotId,
      }),
  ]) {
    const raw = frame();
    mutate(raw);
    assert.throws(() => decodeSnapshot(JSON.stringify(raw), mission));
  }
});

test("paused physics cannot mutate telemetry while canonical work requires a new cursor", () => {
  const initial = frame();
  const stream = new SnapshotStream(mission);
  stream.accept(JSON.stringify(initial));
  const task = next(initial);
  Object.assign(task.workers[0], {
    taskName: "rack-01.base",
    taskStatus: "RUNNING",
    taskOwnerRobotId: initial.workers[0].telemetry.robotId,
    assignmentFence: "3",
  });
  assert.throws(() => stream.accept(JSON.stringify(task)), /cursor/);
  task.cursor = String(BigInt(task.cursor) + 1n);
  assert.equal(stream.accept(JSON.stringify(task)).status, "accepted");
  const changed = next(task);
  changed.cursor = String(BigInt(changed.cursor) + 1n);
  changed.workers[0].telemetry.energy = {
    packName: "pack-A1",
    socFraction: 0.4,
  };
  assert.throws(() => stream.accept(JSON.stringify(changed)), /physics/);
  changed.time.tick = String(BigInt(changed.time.tick) + 1n);
  assert.equal(stream.accept(JSON.stringify(changed)).status, "accepted");
  const renamed = next(changed);
  renamed.time.tick = String(BigInt(renamed.time.tick) + 1n);
  renamed.workers[0].telemetry.role = "new-role";
  assert.throws(() => stream.accept(JSON.stringify(renamed)), /identity/);
  assert.equal(stream.current?.workers[0].telemetry.role, "declared-role");
});

test("worker cards keep unavailable, zero, observed empty and UNKNOWN visibly distinct", () => {
  const raw = frame();
  raw.workers[0].telemetry.energy = {
    packName: "pack-A1",
    socFraction: 0,
    socErrorFraction: 0.02,
    voltageV: 48,
    voltageErrorV: 0.2,
    currentA: -1,
    currentErrorA: 0.05,
  };
  raw.workers[0].telemetry.custody = {};
  raw.workers[0].telemetry.service = {
    executionId: "exchange-1",
    phase: "UNKNOWN",
    reason: "STOP_REQUESTED",
  };
  Object.assign(raw.workers[2], {
    taskName: "solar-04.base",
    taskStatus: "OUTCOME_UNKNOWN",
    taskOwnerRobotId: raw.workers[0].telemetry.robotId,
    assignmentFence: "9",
  });
  const roster = decodeSnapshot(JSON.stringify(raw), mission).workers;
  const a1 = workerDetails(roster[0], roster);
  assert.equal(a1.energy, "0.0% ± 2.0 pp · estimate");
  assert.equal(a1.electrical, "pack-A1 · 48.0 ± 0.2 V · -1.00 ± 0.05 A");
  assert.equal(a1.custody, "No cargo observed");
  assert.equal(a1.service, "Native UNKNOWN · STOP_REQUESTED");
  assert.equal(a1.health, "Unavailable — no public diagnostic");
  const c2 = workerDetails(
    roster.find((w) => w.telemetry.robotName === "C2")!,
    roster,
  );
  assert.equal(c2.energy, "Unavailable");
  assert.equal(c2.custody, "Unavailable");
  assert.equal(c2.service, "Unavailable");
  assert.equal(c2.owner, "A1 · fence 9");
  assert.equal(c2.status, "outcome unknown");
  assert.match(c2.actor, /^[0-9a-f-]{36}$/);
  assert.equal(
    workerDetails(
      roster.find((w) => w.telemetry.robotName === "C3")!,
      roster,
    ).parked,
    true,
  );
});

test("worker cards display actual attachment and support separately and never infer success", () => {
  const raw = frame();
  raw.workers[0].telemetry.custody = { attachedPartName: "solar-04.base" };
  raw.workers[2].telemetry.custody = { supportedPartName: "solar-04.base" };
  raw.workers[5].telemetry.service = {
    executionId: "exchange-1",
    phase: "COMPLETED",
  };
  delete raw.workers[5].workerActorId;
  const roster = decodeSnapshot(JSON.stringify(raw), mission).workers;
  assert.equal(
    workerDetails(roster[0], roster).custody,
    "Attached: solar-04.base",
  );
  assert.equal(
    workerDetails(
      roster.find((w) => w.telemetry.robotName === "C2")!,
      roster,
    ).custody,
    "Supported: solar-04.base",
  );
  const service = workerDetails(
    roster.find((w) => w.telemetry.robotName === "S1")!,
    roster,
  );
  assert.equal(service.service, "Native COMPLETED");
  assert.equal(service.task, "No current reservation");
  assert.equal(service.status, "");
  assert.equal(service.actor, "Unavailable");
});
