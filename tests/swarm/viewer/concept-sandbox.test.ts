import assert from "node:assert/strict";
import test from "node:test";
import { Sandbox } from "../../../ui/swarm/src/concept/sandbox.ts";

test("sandbox starts with a plan and builds the original 28 parts in dependency order", () => {
  const sandbox = new Sandbox();
  const initial = sandbox.snapshot();
  assert.equal(initial.elapsed, 0);
  assert.equal(initial.status.phaseIndex, 0);
  assert.equal(initial.totalParts, 28);
  assert.equal(initial.jobs.filter((job) => job.state !== "waiting").length, 0);
  const first = sandbox.next();
  assert.equal(first.elapsed, 8);
  assert.deepEqual(
    first.jobs.filter((job) => job.state === "complete").map((job) => job.part),
    ["solar-01.base", "solar-03.base"],
  );
  assert.equal(
    first.jobs.find((job) => job.part === "solar-01.panel")?.state,
    "waiting",
  );
  const complete = sandbox.advance(1000);
  assert.equal(complete.complete, true);
  assert.equal(complete.elapsed, 120);
  assert.equal(complete.status.partsPlaced, 28);
  assert.equal(complete.status.progress, 1);
  assert.equal(complete.status.phaseIndex, 5);
});

test("unavailable robots hold their reserved task while the other front continues", () => {
  const sandbox = new Sandbox();
  sandbox.advance(2);
  sandbox.setWorkerAvailable("A1", false);
  const paused = sandbox.advance(6);
  assert.equal(
    paused.jobs.find((job) => job.part === "solar-01.base")?.progress,
    0.25,
  );
  assert.equal(
    paused.jobs.find((job) => job.part === "solar-03.base")?.state,
    "complete",
  );
  assert.equal(
    paused.status.workers.find((worker) => worker.id === "C1")?.status,
    "Holding",
  );
  assert.equal(paused.status.phaseIndex, 3);
  sandbox.setWorkerAvailable("A1", true);
  assert.equal(
    sandbox.advance(6).jobs.find((job) => job.part === "solar-01.base")?.state,
    "complete",
  );
  sandbox.setWorkerAvailable("I1", false);
  const before = sandbox.snapshot();
  const after = sandbox.advance(3);
  assert.equal(after.supportTime.I1, before.supportTime.I1);
  assert.equal(after.supportTime.S1, before.supportTime.S1 + 3);
});

test("a west-lane incident holds delivery, permits east work, and detour resumes custody", () => {
  const sandbox = new Sandbox();
  sandbox.setRoute("blocked");
  const boundary = sandbox.next();
  assert.ok(Math.abs(boundary.elapsed - 1.12) < 1e-10);
  const held = sandbox.advance(10);
  assert.equal(
    held.jobs.find((job) => job.part === "solar-01.base")?.progress,
    0.14,
  );
  assert.equal(
    held.jobs.find((job) => job.part === "solar-03.base")?.state,
    "complete",
  );
  assert.equal(
    held.status.workers.find((worker) => worker.id === "C1")?.status,
    "Holding",
  );
  const detour = sandbox.setRoute("detour");
  assert.equal(detour.elapsed, held.elapsed);
  assert.equal(
    detour.jobs.find((job) => job.part === "solar-01.base")?.detourFrom,
    0.14,
  );
  const resumed = sandbox.advance(2);
  assert.ok(
    resumed.jobs.find((job) => job.part === "solar-01.base")!.progress > 0.14,
  );
  const complete = sandbox.advance(1000);
  assert.equal(complete.status.partsPlaced, 28);
  assert.equal(
    complete.jobs.find((job) => job.part === "solar-02.base")?.detourFrom,
    0.14,
  );
});

test("scope, courier assignment, and reset produce a fresh selected plan", () => {
  const sandbox = new Sandbox({ scope: "solar", swapCouriers: true });
  assert.equal(sandbox.snapshot().totalParts, 16);
  assert.equal(
    sandbox.snapshot().jobs.find((job) => job.part === "solar-01.base")
      ?.courier,
    "C2",
  );
  assert.equal(
    sandbox.snapshot().jobs.find((job) => job.part === "solar-03.base")
      ?.courier,
    "C1",
  );
  const solar = sandbox.advance(1000);
  assert.equal(solar.status.partsPlaced, 16);
  assert.equal(solar.status.progress, 1);
  assert.equal(solar.elapsed, 78);
  sandbox.setRoute("blocked");
  sandbox.setWorkerAvailable("L1", false);
  const reset = sandbox.reset();
  assert.equal(reset.totalParts, 16);
  assert.equal(reset.elapsed, 0);
  assert.equal(reset.route, "direct");
  assert.deepEqual(reset.unavailable, []);
  assert.equal(
    reset.jobs.some((job) => job.progress !== 0),
    false,
  );
  sandbox.reset({ scope: "racks", swapCouriers: false });
  const racks = sandbox.advance(1000);
  assert.equal(racks.totalParts, 12);
  assert.equal(racks.elapsed, 42);
  assert.equal(racks.status.partsPlaced, 12);
});

test("joint panel placements reserve both manipulators and wait for both to be available", () => {
  const sandbox = new Sandbox({ scope: "solar", swapCouriers: false });
  sandbox.advance(48);
  sandbox.setWorkerAvailable("L1", false);
  const held = sandbox.advance(30);
  assert.equal(held.status.partsPlaced, 12);
  assert.equal(
    held.jobs.some((job) => job.joint && job.state !== "waiting"),
    false,
  );
  sandbox.setWorkerAvailable("L1", true);
  const lifting = sandbox.advance(1);
  assert.deepEqual(
    lifting.jobs.filter((job) => job.state === "active").map((job) => job.part),
    ["solar-01.panel"],
  );
  assert.match(
    lifting.status.workers.find((worker) => worker.id === "A1")!.task,
    /solar-01.panel/,
  );
  assert.match(
    lifting.status.workers.find((worker) => worker.id === "L1")!.task,
    /solar-01.panel/,
  );
  sandbox.setWorkerAvailable("L1", false);
  const paused = sandbox.advance(10);
  assert.equal(
    paused.jobs.find((job) => job.part === "solar-01.panel")?.progress,
    lifting.jobs.find((job) => job.part === "solar-01.panel")?.progress,
  );
});

test("clearing a mid-delivery obstruction preserves work and next cannot advance a fully held fleet", () => {
  const sandbox = new Sandbox();
  sandbox.advance(2);
  const original = sandbox.setRoute("blocked");
  assert.equal(
    original.jobs.find((job) => job.part === "solar-01.base")?.progress,
    0.25,
  );
  sandbox.setWorkerAvailable("L1", false);
  const held = sandbox.snapshot();
  assert.deepEqual(sandbox.next(), held);
  assert.deepEqual(sandbox.advance(Number.NaN), held);
  assert.deepEqual(sandbox.advance(-100), held);
  assert.deepEqual(sandbox.advance(Number.POSITIVE_INFINITY), held);
  const cleared = sandbox.setRoute("direct");
  assert.equal(cleared.elapsed, 2);
  assert.equal(
    cleared.jobs.find((job) => job.part === "solar-01.base")?.detourFrom,
    undefined,
  );
  assert.equal(
    sandbox.next().jobs.find((job) => job.part === "solar-01.base")?.state,
    "complete",
  );
});

test("snapshot data cannot mutate the sandbox and completed work stops its clock", () => {
  const sandbox = new Sandbox();
  const snapshot = sandbox.snapshot();
  snapshot.jobs[0].progress = 1;
  snapshot.jobs[0].state = "complete";
  snapshot.unavailable.push("C1");
  snapshot.supportTime.I1 = 999;
  snapshot.status.workers[0].task = "Injected";
  snapshot.status.messages[0].text = "Injected";
  assert.equal(sandbox.snapshot().jobs[0].progress, 0);
  assert.equal(sandbox.snapshot().unavailable.length, 0);
  assert.equal(sandbox.snapshot().supportTime.I1, 0);
  assert.notEqual(sandbox.snapshot().status.workers[0].task, "Injected");
  assert.notEqual(sandbox.snapshot().status.messages[0].text, "Injected");
  const complete = sandbox.advance(1000);
  assert.deepEqual(sandbox.advance(1000), complete);
  assert.deepEqual(sandbox.next(), complete);
});

test("detours begin at the interrupted delivery pose and stay stable across later route changes", () => {
  const sandbox = new Sandbox();
  sandbox.advance(2);
  sandbox.setRoute("blocked");
  const detour = sandbox.setRoute("detour");
  assert.equal(
    detour.jobs.find((job) => job.part === "solar-01.base")?.detourFrom,
    0.25,
  );
  sandbox.advance(1);
  sandbox.setRoute("direct");
  assert.equal(
    sandbox.snapshot().jobs.find((job) => job.part === "solar-01.base")
      ?.detourFrom,
    0.25,
  );
});

test("frame-sized advances preserve dependency order and exclusive worker reservations", () => {
  const sandbox = new Sandbox();
  for (let frame = 0; frame < 500; frame++) {
    const snapshot = sandbox.advance(0.25);
    const active = snapshot.jobs.filter((job) => job.state === "active");
    const reserved = active.flatMap((job) =>
      job.joint ? [job.worker, job.courier, "L1"] : [job.worker, job.courier],
    );
    assert.equal(reserved.length, new Set(reserved).size);
    if (active.some((job) => job.joint)) {
      assert.equal(
        snapshot.jobs.filter(
          (job) =>
            job.part.startsWith("solar") &&
            !job.joint &&
            job.state === "complete",
        ).length,
        12,
      );
      assert.equal(active.length, 1);
    }
    if (active.some((job) => job.part.startsWith("rack")))
      assert.equal(
        snapshot.jobs.filter((job) => job.joint && job.state === "complete")
          .length,
        4,
      );
  }
  assert.equal(sandbox.snapshot().elapsed, 120);
  assert.equal(sandbox.snapshot().status.partsPlaced, 28);
  assert.equal(sandbox.snapshot().status.workers[0].status, "Complete");
});
