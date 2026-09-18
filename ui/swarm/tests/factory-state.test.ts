import assert from "node:assert/strict";
import test from "node:test";
import {
  factoryState,
  componentState,
  batteryState,
  corridorConstructionState,
  hallFrontSetout,
  serviceTransferState,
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

test("service load arrives on the carrier and retains receiving support", () => {
  for (let t = 61; t < 63; t += 0.01) {
    const s = serviceTransferState(t);
    assert.ok(
      Math.abs(s.load.position[2] - s.original.position[2] - 1.22) < 1e-9,
    );
    assert.ok(Math.abs(s.load.position[1] - 0.08 - 0.78) < 1e-9);
  }
  for (const t of [63, 63.25, 63.5, 64]) {
    const before = serviceTransferState(t - 1e-6).load;
    const after = serviceTransferState(t + 1e-6).load;
    assert.ok(
      Math.hypot(...before.position.map((v, i) => v - after.position[i])) <
        0.001,
    );
    assert.ok(before.supports.some((id) => after.supports.includes(id)));
  }
});

test("service carrier chassis and jig legs do not intersect during exchange", () => {
  type Body = { position: number[]; yaw: number };
  function overlap(a: Body, b: Body, bHalf = [0.4, 0.61]) {
    const axes = (v: Body) => [
      [Math.cos(v.yaw), -Math.sin(v.yaw)],
      [Math.sin(v.yaw), Math.cos(v.yaw)],
    ];
    const aa = axes(a),
      ba = axes(b),
      delta = [b.position[0] - a.position[0], b.position[2] - a.position[2]];
    const dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1];
    return [...aa, ...ba].every(
      (axis) =>
        Math.abs(dot(delta, axis)) <
        0.4 * Math.abs(dot(aa[0], axis)) +
          0.61 * Math.abs(dot(aa[1], axis)) +
          bHalf[0] * Math.abs(dot(ba[0], axis)) +
          bHalf[1] * Math.abs(dot(ba[1], axis)),
    );
  }
  for (let t = 61; t <= 66; t += 0.005) {
    const s = serviceTransferState(t);
    assert.ok(!overlap(s.original, s.replacement), `carrier chassis at ${t}`);
    for (const x of [-108.65, -107.35])
      for (const body of [s.original, s.replacement])
        assert.ok(
          !overlap(body, { position: [x, 0, 122], yaw: 0 }, [0.075, 0.45]),
          `jig leg at ${t}`,
        );
  }
});

test("service carrier forks, masts and jig caps remain disjoint through supported exchange", () => {
  type Body = { position: number[]; yaw: number };
  type Part = { center: number[]; half: number[] };
  // Dimensions of the existing courier mesh: forks, mast rails and crossbars.
  const parts: Part[] = [
    { center: [0, 0.22, 0], half: [0.4, 0.045, 0.61] },
    { center: [0, 0.34, 0], half: [0.38, 0.14, 0.59] },
    { center: [0, 0.505, 0], half: [0.33, 0.0275, 0.54] },
    { center: [0, 0.86, -0.28], half: [0.29, 0.075, 0.035] },
    { center: [0, 1.45, -0.43], half: [0.29, 0.0425, 0.045] },
    ...[-0.25, 0.25].flatMap((x) => [
      { center: [x, 0.91, -0.43], half: [0.0275, 0.525, 0.0375] },
      { center: [x, 0.7575, 0.92], half: [0.0375, 0.0225, 1.05] },
    ]),
  ];
  function transform(body: Body, part: Part) {
    const c = Math.cos(body.yaw),
      s = Math.sin(body.yaw),
      [x, y, z] = part.center;
    return {
      center: [
        body.position[0] + c * x + s * z,
        y,
        body.position[2] - s * x + c * z,
      ],
      axes: [
        [c, -s],
        [s, c],
      ],
      half: part.half,
    };
  }
  function penetrates(
    a: ReturnType<typeof transform>,
    b: ReturnType<typeof transform>,
  ) {
    if (Math.abs(a.center[1] - b.center[1]) >= a.half[1] + b.half[1] - 1e-9)
      return false;
    const delta = [b.center[0] - a.center[0], b.center[2] - a.center[2]];
    const dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1];
    return [...a.axes, ...b.axes].every(
      (axis) =>
        Math.abs(dot(delta, axis)) + 1e-9 <
        a.half[0] * Math.abs(dot(a.axes[0], axis)) +
          a.half[2] * Math.abs(dot(a.axes[1], axis)) +
          b.half[0] * Math.abs(dot(b.axes[0], axis)) +
          b.half[2] * Math.abs(dot(b.axes[1], axis)),
    );
  }
  const caps = [-108.65, -107.35].map((x) =>
    transform(
      { position: [x, 0, 122], yaw: 0 },
      { center: [0, 0.74, 0], half: [0.15, 0.04, 0.5] },
    ),
  );
  for (let i = 0; i <= 2200; i++) {
    const t = 61 + i / 200,
      state = serviceTransferState(t);
    const original = parts.map((p) => transform(state.original, p));
    const replacement = parts.map((p) => transform(state.replacement, p));
    for (const a of original)
      for (const b of replacement)
        assert.ok(!penetrates(a, b), `carrier parts intersect at ${t}`);
    for (const body of [...original, ...replacement])
      for (const cap of caps)
        assert.ok(
          !penetrates(body, cap),
          `carrier part intersects receiving jig at ${t}`,
        );
  }
});
