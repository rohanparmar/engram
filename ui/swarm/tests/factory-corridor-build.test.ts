import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { Box3, Mesh, MeshBasicMaterial, Vector3 } from "three";
import { OBB } from "three/addons/math/OBB.js";
import {
  createCorridorBuild,
  createCorridorJunction,
  corridorHandlingPose,
} from "../src/factory/corridor-build.ts";
import { loadRobotRig } from "../src/concept/model-rigs.ts";
import { Group, Matrix4 } from "three";
import { MechanicalLift } from "../src/concept/mechanical-lift.ts";
import { corridorConstructionState } from "../src/factory/state.ts";

const plan = JSON.parse(
  readFileSync(
    new URL(
      "../../../demo/swarm/concept-factory/plan-v2.json",
      import.meta.url,
    ),
    "utf8",
  ),
);
const input = {
  path: plan.corridor.path_xz_m as [number, number][],
  width: plan.corridor.width_m as number,
  height: plan.corridor.height_m as number,
  revisionId: plan.revision_id as string,
};
const near = (a: number, b: number) =>
  assert.ok(Math.abs(a - b) < 1e-6, `${a} != ${b}`);

test("the corridor lift translates along its fixed wheel direction within each authored placement", () => {
  const build = createCorridorBuild(input, { bedHeight: 0.78 });
  let previous: { index: number; center: Vector3 } | null = null;
  for (let frame = 1710; frame < 1812; frame++) {
    build.update(
      corridorConstructionState(frame / 30, build.segments.length).progress,
    );
    const piece = build.activePose!;
    const pose = corridorHandlingPose(piece).lift;
    const center = new Vector3(...pose.center);
    // The edit jumps to a later completed-work state at 59.3, not a drive between sites.
    if (previous?.index === piece.index) {
      const velocity = center.clone().sub(previous.center).multiplyScalar(30);
      const axle = new Vector3(Math.cos(pose.yaw), 0, -Math.sin(pose.yaw));
      assert.ok(
        Math.abs(velocity.dot(axle)) < 1e-8,
        `lateral wheel slide at ${frame / 30}s`,
      );
    }
    previous = { index: piece.index, center };
  }
  build.dispose();
});

test("the actual mechanical lift clears the active and completed CAD slabs at every construction frame", () => {
  const build = createCorridorBuild(input, { bedHeight: 0.78 });
  const lift = new MechanicalLift();
  const meshes: Mesh[] = [];
  lift.root.traverse((part) => {
    if (part instanceof Mesh) meshes.push(part);
  });
  const intersections: { frame: number; part: string; slab: string }[] = [];
  for (let frame = 1710; frame < 1830; frame++) {
    build.update(
      corridorConstructionState(frame / 30, build.segments.length).progress,
    );
    if (!build.activePose) continue;
    const handling = corridorHandlingPose(build.activePose);
    lift.root.position.set(...handling.lift.center);
    lift.root.rotation.y = handling.lift.yaw;
    lift.setHeight(Math.max(0.66, handling.lift.localGrip[1] - 0.38));
    lift.root.updateMatrixWorld(true);
    build.root.updateMatrixWorld(true);
    for (const part of meshes) {
      part.geometry.computeBoundingBox();
      const a = new OBB()
        .fromBox3(part.geometry.boundingBox!)
        .applyMatrix4(part.matrixWorld);
      for (const { mesh: slab } of build.segments) {
        if (!slab.visible) continue;
        slab.geometry.computeBoundingBox();
        const b = new OBB()
          .fromBox3(slab.geometry.boundingBox!)
          .applyMatrix4(slab.matrixWorld);
        if (a.intersectsOBB(b, 1e-10))
          intersections.push({
            frame,
            part: part.name || part.geometry.type,
            slab: slab.name,
          });
      }
    }
  }
  assert.equal(
    intersections.length,
    0,
    JSON.stringify(intersections.slice(0, 4)),
  );
  build.dispose();
});

test("the physical junction uses the accepted CAD extent and rests at ground level", () => {
  const junction = createCorridorJunction(
    plan.junction,
    plan.revision_id,
    new MeshBasicMaterial(),
  );
  const bounds = new Box3().setFromObject(junction);
  assert.deepEqual(junction.position.toArray(), [1, 0.08, 80]);
  for (const [value, expected] of [
    [bounds.min.x, -2],
    [bounds.max.x, 4],
    [bounds.min.y, 0],
    [bounds.max.y, 0.16],
    [bounds.min.z, 77],
    [bounds.max.z, 83],
  ])
    near(value, expected);
  assert.equal(junction.userData.sensorObjectId, "corridor-junction");
  assert.equal(junction.userData.revisionId, "factory-v2");
  assert.equal(junction.userData.sensorIgnore, undefined);
});

test("carrier unloads outward and the receiving lift stays on the opposite side of each piece", () => {
  const build = createCorridorBuild(input, { bedHeight: 0.78 });
  for (const index of [0, 26, 51])
    for (const fraction of [0, 0.2, 0.4, 0.7, 0.999]) {
      build.update((index + fraction) / build.segments.length);
      const piece = build.activePose!;
      const handling = corridorHandlingPose(piece);
      const carrierDirection = new Vector3(
        Math.sin(handling.carrier.yaw),
        0,
        Math.cos(handling.carrier.yaw),
      );
      const deck = new Vector3(...handling.carrier.center).addScaledVector(
        carrierDirection,
        1.22,
      );
      near(deck.x, piece.carrierCenter[0]);
      near(deck.z, piece.carrierCenter[2]);
      const transfer = new Vector3(...build.segments[index].center).sub(
        new Vector3(...piece.carrierCenter),
      );
      transfer.y = 0;
      assert.ok(
        carrierDirection.dot(transfer) > 0,
        "unload forward, away from carrier body and mast",
      );
      const grip = new Vector3(...handling.lift.localGrip)
        .applyMatrix4(new Matrix4().makeRotationY(handling.lift.yaw))
        .add(new Vector3(...handling.lift.center));
      for (let axis = 0; axis < 3; axis++)
        near(grip.toArray()[axis], handling.gripPoint[axis]);
      assert.ok(
        new Vector3(...handling.carrier.center).distanceTo(
          new Vector3(...handling.lift.center),
        ) > 2.5,
        "robot bodies remain separate",
      );
      const edgeOffset = grip.clone().sub(new Vector3(...piece.center));
      edgeOffset.y = 0;
      near(edgeOffset.dot(carrierDirection), 1.02);
      near(
        edgeOffset.dot(new Vector3(-carrierDirection.z, 0, carrierDirection.x)),
        1.075,
      );
      // The existing gripper fingers extend .085 m below their attachment and .04 m toward the edge.
      near(grip.y - 0.085, 2 * piece.center[1] - piece.supportContactY - 0.02);
    }
  build.dispose();
});

test("the actual pinned lift rig maintains finger engagement throughout supported transfer and lowering", async (t) => {
  const previousFetch = globalThis.fetch;
  globalThis.fetch = async () =>
    new Response(
      readFileSync(
        new URL("../public/assets/concept/robots/ur5e.glb.gz", import.meta.url),
      ),
    );
  let rig;
  try {
    rig = await loadRobotRig("ur5e");
  } finally {
    globalThis.fetch = previousFetch;
  }
  const base = new Group(),
    mast = new Group();
  base.add(mast);
  mast.add(rig.object);
  const build = createCorridorBuild(input, { bedHeight: 0.78 });
  let maximumGap = 0;
  let minimumEngagement = Infinity;
  for (const index of [0, 26, 51])
    for (let sample = 0; sample <= 100; sample++) {
      const fraction = (sample / 100) * 0.99999;
      build.update((index + fraction) / build.segments.length);
      const handling = corridorHandlingPose(build.activePose!);
      base.position.set(...handling.lift.center);
      base.rotation.y = handling.lift.yaw;
      // Robot.aim's unchanged actual pedestal rule, then the pinned rig solver.
      mast.position.y = Math.max(0.66, handling.lift.localGrip[1] - 0.38);
      base.updateMatrixWorld(true);
      rig.aim!(new Vector3(...handling.lift.localGrip).sub(mast.position));
      base.updateMatrixWorld(true);
      const actual = rig.endEffector!.getWorldPosition(new Vector3());
      const gap = actual.distanceTo(new Vector3(...handling.gripPoint));
      maximumGap = Math.max(maximumGap, gap);
      assert.ok(
        gap < 0.003,
        `piece ${index} fraction ${fraction} grip gap ${gap}`,
      );
      // Robot's inner finger is a .025 x .1 x .08 m box at [.07,-.035,0].
      // Use the solved endpoint, not the requested target, to check its contact.
      const finger = new Box3(
        new Vector3(0.0575, -0.085, -0.04),
        new Vector3(0.0825, 0.015, 0.04),
      ).applyMatrix4(
        new Matrix4().makeRotationY(handling.lift.yaw).setPosition(actual),
      );
      const slab = new Box3().setFromObject(build.segments[index].mesh);
      for (const axis of ["x", "y", "z"] as const) {
        const engagement =
          Math.min(finger.max[axis], slab.max[axis]) -
          Math.max(finger.min[axis], slab.min[axis]);
        minimumEngagement = Math.min(minimumEngagement, engagement);
        assert.ok(
          engagement > 0.004,
          `piece ${index} fraction ${fraction} finger engagement ${axis} ${engagement}`,
        );
      }
    }
  t.diagnostic(
    `303 pinned rig poses: maximum endpoint error ${maximumGap} m; minimum finger engagement ${minimumEngagement} m`,
  );
  build.dispose();
});

test("52 fixed pieces plus unchanged capped runs exactly partition the accepted V2 corridor", () => {
  const build = createCorridorBuild(input);
  build.update(1);
  assert.equal(build.segments.length, 52);
  assert.equal(build.completedCount, 52);
  assert.equal(build.activePose, null);
  assert.deepEqual(
    build.unchangedSpans.map((s) => s.bounds),
    [
      { minX: -132, maxX: -29, minZ: 78, maxZ: 82 },
      { minX: -1, maxX: 132, minZ: 78, maxZ: 82 },
    ],
  );
  const boxes = build.segments.map((s) => {
    assert.equal(s.mesh.visible, true);
    assert.deepEqual(s.mesh.scale.toArray(), [1, 1, 1]);
    assert.deepEqual(s.mesh.position.toArray(), s.center);
    const bounds = new Box3().setFromObject(s.mesh);
    const size = bounds.getSize(new Vector3());
    near(size.x, 2);
    near(size.y, 0.16);
    near(size.z, 2);
    near(bounds.min.y, 0);
    return bounds;
  });
  // Independent 1 m cell sweep: these are the actual five capped CAD solids.
  // Every interior cell must have one owner, not merely the same aggregate area.
  let area = 0;
  for (let x = -133; x < 133; x++)
    for (let z = 77; z < 95; z++) {
      const px = x + 0.5,
        pz = z + 0.5;
      const cad =
        (px >= -132 && px < -29 && pz >= 78 && pz < 82) ||
        (px >= -33 && px < -29 && pz >= 78 && pz < 94) ||
        (px >= -33 && px < 3 && pz >= 90 && pz < 94) ||
        (px >= -1 && px < 3 && pz >= 78 && pz < 94) ||
        (px >= -1 && px < 132 && pz >= 78 && pz < 82);
      const owners =
        boxes.filter((b) => b.containsPoint(new Vector3(px, 0.08, pz))).length +
        build.unchangedSpans.filter(
          (s) =>
            px > s.bounds.minX &&
            px < s.bounds.maxX &&
            pz > s.bounds.minZ &&
            pz < s.bounds.maxZ,
        ).length;
      assert.equal(owners, Number(cad), `coverage at ${px},${pz}`);
      area += Number(cad);
    }
  assert.equal(area, 1152);
  near(area * input.height, 184.32);
  assert.equal(new Set(build.segments.map((s) => s.id)).size, 52);
  assert.equal(new Set(build.segments.map((s) => s.mesh.geometry)).size, 1);
  build.dispose();
});

test("each fixed piece transfers from the carrier bed, then lowers continuously onto its CAD pose", () => {
  const build = createCorridorBuild(input, { bedHeight: 0.9 });
  const n = build.segments.length;
  for (const index of [0, 20, 51]) {
    const piece = build.segments[index];
    build.update(index / n);
    const start = build.activePose;
    assert.ok(start);
    assert.equal(start.segmentId, piece.id);
    assert.deepEqual(start.center, [
      piece.carrierCenter[0],
      0.98,
      piece.carrierCenter[2],
    ]);
    near(start.supportContactY, 0.9);
    let previousY = Infinity;
    let previousCenter: number[] | null = null;
    for (let step = 0; step < 1000; step++) {
      const fraction = step / 1000;
      build.update((index + fraction) / n);
      const active = build.activePose;
      assert.ok(active);
      assert.equal(active.index, index);
      assert.deepEqual(piece.mesh.position.toArray(), active.center);
      assert.deepEqual(piece.mesh.scale.toArray(), [1, 1, 1]);
      near(active.supportContactY, active.center[1] - input.height / 2);
      assert.ok(active.center[1] <= previousY + 1e-10);
      if (fraction < 0.4 - 1e-9) {
        assert.equal(active.phase, "transfer");
        near(active.supportContactY, 0.9);
      } else if (fraction > 0.4 + 1e-9) {
        assert.equal(active.phase, "lowering");
        near(active.center[0], piece.center[0]);
        near(active.center[2], piece.center[2]);
      }
      if (previousCenter)
        assert.ok(
          Math.hypot(
            ...active.center.map((v, axis) => v - previousCenter![axis]),
          ) < 0.012,
          "no within-piece position jump",
        );
      previousCenter = active.center;
      previousY = active.center[1];
    }
    build.update((index + 1 - 1e-8) / n);
    const finalActive = build.activePose!;
    build.update((index + 1) / n);
    assert.ok(piece.mesh.visible);
    assert.deepEqual(piece.mesh.position.toArray(), piece.center);
    for (let axis = 0; axis < 3; axis++)
      near(finalActive.center[axis], piece.mesh.position.toArray()[axis]);
    near(finalActive.supportContactY, 0);
  }
  build.dispose();
});

test("completion is monotonic forward and an arbitrary seek reconstructs the same scene", () => {
  const build = createCorridorBuild(input);
  let previous = 0;
  for (let i = 0; i <= 200; i++) {
    build.update(i / 200);
    assert.ok(build.completedCount >= previous);
    assert.equal(
      build.segments.filter((s) => s.mesh.visible).length,
      build.completedCount + (build.activePose ? 1 : 0),
    );
    previous = build.completedCount;
  }
  const state = () =>
    JSON.stringify({
      pose: build.activePose,
      completed: build.completedCount,
      pieces: build.segments.map((s) => [
        s.mesh.visible,
        s.mesh.position.toArray(),
        s.mesh.scale.toArray(),
      ]),
    });
  build.update(0.347);
  const original = state();
  build.update(1);
  build.update(0);
  build.update(0.347);
  assert.equal(state(), original);
  assert.throws(() => build.update(NaN), /Non-finite/);
  assert.equal(
    state(),
    original,
    "invalid seek cannot partially mutate the scene",
  );
  build.dispose();
});

test("unaligned or partial tiles refuse instead of approximating the accepted path", () => {
  assert.throws(() => createCorridorBuild({ ...input, width: 3 }), /tile grid/);
  assert.throws(
    () => createCorridorBuild({ ...input, height: NaN }),
    /dimensions/,
  );
  const diagonal = input.path.map((p) => [...p] as [number, number]);
  diagonal[2][0] += 1;
  assert.throws(
    () => createCorridorBuild({ ...input, path: diagonal }),
    /axis-aligned/,
  );
  const fraction = input.path.map((p) => [...p] as [number, number]);
  fraction[2][1] = fraction[3][1] = 92.5;
  assert.throws(
    () => createCorridorBuild({ ...input, path: fraction }),
    /tile grid/,
  );
  const crossing: [number, number][] = [
    [-6, 0],
    [0, 0],
    [0, 4],
    [-4, 4],
    [-3, 4],
  ];
  assert.throws(
    () => createCorridorBuild({ ...input, path: crossing }),
    /cuts through a tile/,
  );
});

test("geometry is shared and released without disposing the renderer's supplied material", () => {
  const material = new MeshBasicMaterial();
  const build = createCorridorBuild(input, { material });
  let geometryDisposals = 0,
    materialDisposals = 0;
  build.segments[0].mesh.geometry.addEventListener(
    "dispose",
    () => geometryDisposals++,
  );
  material.addEventListener("dispose", () => materialDisposals++);
  const retainedCenter = [...build.segments[0].center];
  const callerPath = input.path.map((p) => [...p] as [number, number]);
  const isolated = createCorridorBuild({ ...input, path: callerPath });
  callerPath[1][0] = 900;
  isolated.update(1);
  assert.deepEqual(
    isolated.segments[0].mesh.position.toArray(),
    retainedCenter,
  );
  build.dispose();
  assert.equal(geometryDisposals, 1);
  assert.equal(materialDisposals, 0);
  isolated.dispose();
  material.dispose();
});
