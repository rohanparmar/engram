import assert from "node:assert/strict";
import test from "node:test";
import {
  factoryState,
  componentState,
  batteryState,
  corridorConstructionState,
  hallFrontSetout,
} from "../src/factory/state.ts";

test("revised construction waits for accepted CAD and keeps the observed footing", () => {
  assert.equal(factoryState(52.99).corridorRevision, "V1");
  assert.equal(factoryState(53).corridorRevision, "V2");
  assert.equal(corridorConstructionState(52.99, 52).progress, 0);
  assert.equal(corridorConstructionState(56.99, 52).progress, 0);
  assert.ok(corridorConstructionState(60, 52).progress > 0);
  assert.equal(factoryState(90).footingId, "footing-existing-01");
});

test("the first set-out follows the authored front row hall edge", () => {
  assert.deepEqual(
    hallFrontSetout({ center_m: [-84, 7, 35], size_m: [40, 14, 48] }),
    [
      [-87, 59],
      [-81, 59],
    ],
  );
  assert.deepEqual(
    hallFrontSetout({ center_m: [2, 3, 5], size_m: [4, 6, 10] }),
    [
      [0, 10],
      [4, 10],
    ],
  );
});

test("corridor work shows one placement per shot and advances other work only at explicit elapsed-time cuts", () => {
  for (const [start, end, index, shot] of [
    [57, 59.3, 0, "first-placement"],
    [59.3, 60.4, 26, "later-placement"],
  ] as const) {
    for (let i = 0; i < 100; i++) {
      const state = corridorConstructionState(
        start + ((end - start) * i) / 100,
        52,
      );
      assert.equal(state.shot, shot);
      assert.equal(Math.floor(state.progress * 52), index);
    }
    assert.ok(
      Math.abs(
        corridorConstructionState(end - 1e-7, 52).progress * 52 - (index + 1),
      ) < 1e-5,
    );
  }
  assert.equal(corridorConstructionState(60.4, 52).shot, "complete");
  assert.equal(corridorConstructionState(60.4, 52).progress, 1);
  assert.equal(corridorConstructionState(58, 52).shot, "first-placement");
  assert.throws(() => corridorConstructionState(NaN, 52));
  assert.throws(() => corridorConstructionState(58, 0));
});

test("the same component has receiving support before carrier and lift release", () => {
  assert.deepEqual(componentState(30.7).supports, ["hero-carrier-a"]);
  assert.deepEqual(componentState(30.9).supports, [
    "hero-carrier-a",
    "hero-lift-a",
    "hero-lift-b",
  ]);
  assert.deepEqual(componentState(31.1).supports, [
    "hero-lift-a",
    "hero-lift-b",
  ]);
  assert.deepEqual(componentState(36).supports, [
    "hero-lift-a",
    "hero-lift-b",
    "assembly-jig",
  ]);
  assert.deepEqual(componentState(37).supports, ["assembly-jig"]);
  for (const t of [30.8, 31, 35.8, 36.5]) {
    const before = componentState(t - 0.00001);
    const after = componentState(t + 0.00001);
    assert.equal(before.id, after.id);
    assert.ok(
      Math.hypot(...before.position.map((v, i) => v - after.position[i])) <
        0.001,
    );
  }
});

test("battery identities survive removal, charging placement and spare installation", () => {
  assert.equal(batteryState(65).used.support, "hero-carrier-a");
  assert.equal(batteryState(67).used.support, "service-fork");
  assert.equal(batteryState(68).used.support, "charging-slot-01");
  assert.equal(batteryState(68).spare.support, "charging-slot-02");
  assert.equal(batteryState(69.5).spare.support, "service-fork");
  assert.equal(batteryState(71).spare.support, "hero-carrier-a");
  assert.notEqual(batteryState(71).used.id, batteryState(71).spare.id);
});
