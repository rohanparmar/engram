import assert from "node:assert/strict";
import test from "node:test";
import {
  BoxGeometry,
  Mesh,
  MeshBasicMaterial,
  PerspectiveCamera,
  Scene,
} from "three";
import {
  measureInspection,
  measureCorridorInspection,
} from "../src/factory/inspection.ts";

test("actual bracket correction reduces sampled CAD surface residual from the same calibrated view", () => {
  const scene = new Scene();
  const bracket = new Mesh(
    new BoxGeometry(1.2, 0.18, 0.5),
    new MeshBasicMaterial(),
  );
  bracket.name = "inspection-bracket-01";
  bracket.position.x = 0.16;
  scene.add(bracket);
  const camera = new PerspectiveCamera(1, 9 / 7, 0.01, 10);
  camera.position.set(4, 0, 0);
  camera.lookAt(0, 0, 0);
  const intended = {
    center: [0, 0, 0] as [number, number, number],
    size: [1.2, 0.18, 0.5] as [number, number, number],
    revisionId: "factory-v2",
    sourceSha256: "a".repeat(64),
  };
  const config = { width: 9, height: 7, near: 0.01, far: 10 };
  const before = measureInspection(
    scene,
    camera,
    bracket.name,
    intended,
    76.4,
    config,
  );
  const retained = JSON.stringify(before);
  bracket.position.x = 0;
  const after = measureInspection(
    scene,
    camera,
    bracket.name,
    intended,
    78,
    config,
  );
  assert.equal(before.summary.sampleCount, 63);
  assert.equal(after.summary.sampleCount, 63);
  assert.ok(Math.abs(before.summary.min - 0.16) < 1e-6);
  assert.ok(Math.abs(before.summary.max - 0.16) < 1e-6);
  assert.ok(after.summary.max < 1e-6);
  assert.ok(before.summary.rms > after.summary.rms + 0.159);
  assert.deepEqual(before.observation.camera, after.observation.camera);
  assert.equal(before.observation.timestamp, 76.4);
  assert.equal(after.observation.timestamp, 78);
  assert.equal(JSON.stringify(before), retained);
  assert.equal(after.intended.revisionId, "factory-v2");
  assert.equal(after.coverage, "visible-first-surfaces-only");
});

test("sampled surfaces inside the intended solid retain their penetration residual", () => {
  const scene = new Scene();
  const part = new Mesh(new BoxGeometry(1, 1, 1), new MeshBasicMaterial());
  part.name = "undersize-part";
  scene.add(part);
  const camera = new PerspectiveCamera(30, 1, 0.2, 10);
  camera.position.set(4, 0, 0);
  camera.lookAt(0, 0, 0);
  const result = measureInspection(
    scene,
    camera,
    part.name,
    {
      center: [0, 0, 0],
      size: [2, 2, 2],
      revisionId: "factory-v2",
      sourceSha256: "b".repeat(64),
    },
    76.4,
    { width: 1, height: 1 },
  );
  assert.equal(result.summary.sampleCount, 1);
  assert.ok(Math.abs(result.summary.max - 0.5) < 1e-12);
  assert.ok(Math.abs(result.samples[0].nearestSurfacePoint[0] - 1) < 1e-12);
  assert.throws(
    () =>
      measureInspection(
        scene,
        camera,
        part.name,
        {
          center: [1e200, 0, 0],
          size: [2, 2, 2],
          revisionId: "factory-v2",
          sourceSha256: "b".repeat(64),
        },
        76.4,
        { width: 1, height: 1 },
      ),
    /INVALID_INSPECTION_SUMMARY/,
  );
});

test("corner residual is the Euclidean distance to the intended surface", () => {
  const scene = new Scene();
  const part = new Mesh(new BoxGeometry(2, 2, 2), new MeshBasicMaterial());
  part.name = "offset-corner";
  part.position.set(1, 1, 1);
  scene.add(part);
  const camera = new PerspectiveCamera(30, 1, 0.2, 10);
  camera.position.set(4, 4, 4);
  camera.lookAt(0, 0, 0);
  const result = measureInspection(
    scene,
    camera,
    part.name,
    {
      center: [0, 0, 0],
      size: [2, 2, 2],
      revisionId: "factory-v2",
      sourceSha256: "b".repeat(64),
    },
    76.4,
    { width: 1, height: 1 },
  );
  assert.ok(Math.abs(result.summary.max - Math.sqrt(3)) < 1e-12);
  assert.deepEqual(result.samples[0].nearestSurfacePoint, [1, 1, 1]);
});

test("an occluded target refuses measurement rather than reporting a zero residual", () => {
  const scene = new Scene();
  const target = new Mesh(new BoxGeometry(1, 1, 1), new MeshBasicMaterial());
  target.name = "target";
  scene.add(target);
  const occluder = new Mesh(new BoxGeometry(1, 4, 4), new MeshBasicMaterial());
  occluder.name = "other-part";
  occluder.position.x = 2;
  scene.add(occluder);
  const camera = new PerspectiveCamera(30, 1, 0.2, 10);
  camera.position.set(4, 0, 0);
  camera.lookAt(0, 0, 0);
  assert.throws(
    () =>
      measureInspection(
        scene,
        camera,
        target.name,
        {
          center: [0, 0, 0],
          size: [1, 1, 1],
          revisionId: "factory-v2",
          sourceSha256: "b".repeat(64),
        },
        76.4,
        { width: 3, height: 3 },
      ),
    /UNOBSERVED_INSPECTION_TARGET/,
  );
});

test("the intended target requires a finite nondegenerate box and retained revision identity", () => {
  const scene = new Scene();
  const camera = new PerspectiveCamera(30, 1, 0.2, 10);
  const base = {
    center: [0, 0, 0] as [number, number, number],
    size: [1, 1, 1] as [number, number, number],
    revisionId: "factory-v2",
    sourceSha256: "b".repeat(64),
  };
  assert.throws(
    () =>
      measureInspection(
        scene,
        camera,
        "target",
        { ...base, size: [1, 0, 1] },
        76.4,
      ),
    /INVALID_INSPECTION_TARGET/,
  );
  assert.throws(
    () =>
      measureInspection(
        scene,
        camera,
        "target",
        { ...base, center: [NaN, 0, 0] },
        76.4,
      ),
    /INVALID_INSPECTION_TARGET/,
  );
  assert.throws(
    () =>
      measureInspection(
        scene,
        camera,
        "target",
        { ...base, sourceSha256: "unbound" },
        76.4,
      ),
    /INVALID_INSPECTION_TARGET/,
  );
});

test("as-built corridor measurement detects a real height error against retained V2 geometry", () => {
  const scene = new Scene();
  const part = new Mesh(new BoxGeometry(10, 0.16, 4), new MeshBasicMaterial());
  part.name = "factory-v2:corridor-piece-0001";
  part.position.y = 0.08;
  scene.add(part);
  const camera = new PerspectiveCamera(30, 11 / 9, 0.1, 20);
  camera.position.set(0, 5, 0);
  camera.up.set(0, 0, -1);
  camera.lookAt(0, 0, 0);
  const plan = {
    revision_id: "factory-v2",
    corridor: {
      id: "corridor",
      width_m: 4,
      height_m: 0.16,
      path_xz_m: [
        [-3, 0],
        [3, 0],
      ] as [number, number][],
    },
    junction: {
      id: "junction",
      position_xz_m: [8, 0] as [number, number],
      size_m: [1, 0.16, 1] as [number, number, number],
    },
  };
  const run = () =>
    measureCorridorInspection(
      scene,
      camera,
      plan,
      "c".repeat(64),
      [part.name],
      81,
      { width: 11, height: 9, near: 0.1, far: 20 },
    );
  const aligned = run();
  assert.equal(aligned.summary.sampleCount, 99);
  assert.ok(aligned.summary.max < 1e-6);
  assert.equal(aligned.summary.unmatchedObservedCount, 0);
  assert.equal(aligned.observation.timestamp, 81);
  assert.equal(aligned.intended.sourceSha256, "c".repeat(64));
  assert.equal(aligned.intended.revisionId, "factory-v2");
  const retained = JSON.stringify(aligned);
  part.position.y += 0.25;
  const offset = run();
  assert.ok(offset.summary.min >= 0.25 - 1e-6);
  assert.ok(offset.summary.rms > 0.25);
  assert.equal(JSON.stringify(aligned), retained);
});

test("corridor inspection keeps unmatched visible returns and rejects a fully occluded target", () => {
  const scene = new Scene();
  const part = new Mesh(new BoxGeometry(2, 0.16, 2), new MeshBasicMaterial());
  part.name = "completed-corridor";
  part.position.set(0, 0.08, 0);
  scene.add(part);
  const camera = new PerspectiveCamera(20, 1, 0.1, 10);
  camera.position.set(0, 5, 0);
  camera.up.set(0, 0, -1);
  camera.lookAt(0, 0, 0);
  const plan = {
    revision_id: "factory-v2",
    corridor: {
      id: "corridor",
      width_m: 2,
      height_m: 0.16,
      path_xz_m: [
        [10, 0],
        [12, 0],
      ] as [number, number][],
    },
    junction: {
      id: "junction",
      position_xz_m: [14, 0] as [number, number],
      size_m: [1, 0.16, 1] as [number, number, number],
    },
  };
  const run = () =>
    measureCorridorInspection(
      scene,
      camera,
      plan,
      "d".repeat(64),
      [part.name],
      81,
      { width: 3, height: 3, near: 0.1, far: 10 },
    );
  const unmatched = run();
  assert.equal(unmatched.summary.observedCount, 9);
  assert.equal(unmatched.summary.unmatchedObservedCount, 9);
  assert.equal(unmatched.summary.sampleCount, 0);
  assert.equal(unmatched.summary.rms, null);
  const obstacle = new Mesh(
    new BoxGeometry(4, 0.5, 4),
    new MeshBasicMaterial(),
  );
  obstacle.name = "occluding-staging";
  obstacle.position.y = 2;
  scene.add(obstacle);
  assert.throws(run, /UNOBSERVED_INSPECTION_TARGET/);
});
