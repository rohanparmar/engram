import assert from "node:assert/strict";
import test from "node:test";
import {
  BoxGeometry,
  Group,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  PerspectiveCamera,
  PlaneGeometry,
  Raycaster,
  Scene,
  Vector2,
  Vector3,
} from "three";
import {
  captureObservation,
  createFeedback,
  observationPositions,
  serializeObservation,
  SharedMap,
} from "../src/factory/sensing.ts";

function box(
  scene: Scene,
  id: string,
  center: [number, number, number],
  size: [number, number, number],
) {
  const mesh = new Mesh(new BoxGeometry(...size), new MeshBasicMaterial());
  mesh.name = id;
  mesh.position.set(...center);
  scene.add(mesh);
  return mesh;
}

test("calibrated samples match literal Three raycasts for rotated and instanced first surfaces", () => {
  const scene = new Scene();
  box(scene, "back-wall", [0, 1, -12], [40, 30, 1]);
  const rotated = box(scene, "rotated", [-1, 0.7, -4], [2, 3, 1]);
  rotated.rotation.set(0.1, 0.6, 0.2);
  const instances = new InstancedMesh(
    new BoxGeometry(1.5, 2, 1.1),
    new MeshBasicMaterial(),
    3,
  );
  instances.name = "stock";
  instances.position.set(0.7, 0.1, -0.5);
  instances.rotation.y = -0.3;
  instances.setMatrixAt(0, new Matrix4().makeTranslation(1, 1, -5));
  instances.setMatrixAt(1, new Matrix4().makeTranslation(-3, 0, -8));
  instances.setMatrixAt(2, new Matrix4().makeTranslation(0, 3, -7));
  scene.add(instances);
  for (let i = 0; i < 28; i++) {
    const mesh = box(
      scene,
      `scattered-${i}`,
      [-5 + (i % 7) * 1.7, -2 + Math.floor(i / 7) * 1.4, -7 - (i % 4)],
      [0.7, 0.9, 0.5],
    );
    mesh.rotation.set(i * 0.013, i * 0.11, -i * 0.017);
  }
  // The sensor starts inside this rotated sheet's conservative AABB, not its solid.
  const sheet = box(scene, "diagonal-sheet", [0, 0.5, -4], [14, 0.8, 0.15]);
  sheet.rotation.y = Math.PI / 4;
  const camera = new PerspectiveCamera(65, 29 / 17, 0.2, 60);
  camera.position.set(0.2, 0.6, 1.2);
  camera.lookAt(0, 0.8, -5);
  const observation = captureObservation(scene, camera, 43, {
    width: 29,
    height: 17,
  });
  const ray = new Raycaster();
  const cameraFromWorld = camera.matrixWorld.clone().invert();
  for (let v = 0; v < 17; v++)
    for (let u = 0; u < 29; u++) {
      ray.setFromCamera(
        new Vector2((2 * (u + 0.5)) / 29 - 1, 1 - (2 * (v + 0.5)) / 17),
        camera,
      );
      const hit = ray.intersectObjects(scene.children, true)[0];
      const i = v * 29 + u;
      assert.ok(hit, `baseline pixel ${i}`);
      assert.equal(
        observation.objectIds[i],
        hit.instanceId === undefined
          ? hit.object.name
          : `${hit.object.name}:instance-${hit.instanceId}`,
      );
      assert.equal(
        observation.depth[i],
        -hit.point.clone().applyMatrix4(cameraFromWorld).z,
      );
      assert.ok(
        new Vector3(...observation.worldPoints[i]!).distanceTo(hit.point) <
          1e-10,
      );
    }
});

test("large static mesh sampling preserves exact triangles, draw range and source geometry", () => {
  for (const indexed of [true, false]) {
    const scene = new Scene();
    const source = new PlaneGeometry(30, 20, 60, 40);
    const geometry = indexed ? source : source.toNonIndexed();
    const count = geometry.index?.count ?? geometry.attributes.position.count;
    geometry.setDrawRange(6, count - 18);
    const terrain = new Mesh(geometry, new MeshBasicMaterial());
    terrain.name = "dense-surface";
    terrain.position.z = -10;
    terrain.rotation.set(0.13, -0.21, 0.08);
    const parent = new Group();
    parent.scale.set(1.4, 0.85, 1.1);
    parent.rotation.y = 0.16;
    parent.add(terrain);
    scene.add(parent);
    box(scene, "occluder", [0, 0, -5], [2, 2, 1]);
    const originalPositions = Array.from(geometry.attributes.position.array);
    const originalIndex = geometry.index && Array.from(geometry.index.array);
    const camera = new PerspectiveCamera(60, 19 / 13, 0.2, 60);
    const observation = captureObservation(scene, camera, 43, {
      width: 19,
      height: 13,
    });
    const ray = new Raycaster();
    for (let v = 0; v < 13; v++)
      for (let u = 0; u < 19; u++) {
        ray.setFromCamera(
          new Vector2((2 * (u + 0.5)) / 19 - 1, 1 - (2 * (v + 0.5)) / 13),
          camera,
        );
        const hit = ray.intersectObjects(scene.children, true)[0];
        const i = v * 19 + u;
        assert.equal(observation.objectIds[i], hit?.object.name ?? null);
        assert.equal(observation.depth[i], hit ? -hit.point.z : null);
        if (hit)
          assert.ok(
            new Vector3(...observation.worldPoints[i]!).distanceTo(hit.point) <
              1e-10,
          );
      }
    assert.deepEqual(
      Array.from(geometry.attributes.position.array),
      originalPositions,
    );
    assert.deepEqual(
      geometry.index && Array.from(geometry.index.array),
      originalIndex,
    );
    assert.deepEqual(geometry.drawRange, { start: 6, count: count - 18 });
    assert.equal(scene.children.length, 2);
  }
});

test("metric optical depth unprojects a known plane through the recorded camera pose", () => {
  const scene = new Scene();
  box(scene, "wall", [10, 2, -8], [100, 30, 2]);
  const camera = new PerspectiveCamera(90, 3, 0.2, 60);
  camera.position.set(10, 2, 3);
  const observation = captureObservation(scene, camera, 43, {
    width: 3,
    height: 1,
  });
  assert.equal(observation.timestamp, 43);
  observation.depth.forEach((depth) =>
    assert.ok(depth !== null && Math.abs(depth - 10) < 1e-10),
  );
  assert.deepEqual(observation.objectIds, ["wall", "wall", "wall"]);
  const expected = [
    [-10, 2, -7],
    [10, 2, -7],
    [30, 2, -7],
  ];
  observation.worldPoints.forEach((point, i) =>
    point?.forEach((v, j) => assert.ok(Math.abs(v - expected[i][j]) < 1e-10)),
  );
  assert.ok(Math.abs(observation.camera.fx - 0.5) < 1e-12);
  assert.equal(observation.camera.depthConvention, "optical-axis");
});

test("a scaled camera is refused rather than labeling nonmetric depth as metres", () => {
  const camera = new PerspectiveCamera(60, 1, 0.2, 60);
  camera.scale.set(2, 2, 2);
  assert.throws(
    () => captureObservation(new Scene(), camera, 0),
    /INVALID_CAMERA/,
  );
});

test("nearest surfaces occlude even when too near; hidden and ignored meshes do not return", () => {
  const scene = new Scene();
  const near = box(scene, "too-near", [0, 0, -0.1], [2, 2, 0.1]);
  box(scene, "wall", [0, 0, -4], [4, 4, 2]);
  const camera = new PerspectiveCamera(60, 1, 0.2, 60);
  const config = { width: 1, height: 1 };
  assert.deepEqual(captureObservation(scene, camera, 0, config).depth, [null]);
  const hidden = new Group();
  hidden.visible = false;
  scene.add(hidden);
  hidden.add(near);
  assert.deepEqual(captureObservation(scene, camera, 1, config).objectIds, [
    "wall",
  ]);
  scene.add(near);
  near.userData.sensorIgnore = true;
  assert.deepEqual(captureObservation(scene, camera, 2, config).depth, [3]);
  assert.deepEqual(
    captureObservation(scene, camera, 3, { ...config, far: 2 }).depth,
    [null],
  );
  assert.throws(
    () => captureObservation(scene, camera, NaN),
    /INVALID_CAPTURE_CONFIG/,
  );
  assert.throws(
    () => captureObservation(scene, camera, 0, { width: 0 }),
    /INVALID_CAPTURE_CONFIG/,
  );
  assert.throws(
    () => captureObservation(scene, camera, 0, { far: Infinity }),
    /INVALID_CAPTURE_CONFIG/,
  );
});

test("candidate filtering preserves tiny near occluders, range overrides and instance identity", () => {
  const scene = new Scene();
  const tiny = box(scene, "near-occluder", [0, 0, -0.1], [0.01, 0.01, 0.01]);
  const instances = new InstancedMesh(
    new BoxGeometry(1, 1, 1),
    new MeshBasicMaterial(),
    3,
  );
  instances.name = "local-mesh-name";
  instances.setMatrixAt(0, new Matrix4().makeTranslation(100, 0, -3));
  instances.setMatrixAt(1, new Matrix4().makeTranslation(0, 0, -3));
  instances.setMatrixAt(2, new Matrix4().makeTranslation(0, 0, -90));
  const group = new Group();
  group.userData.sensorObjectId = "fleet";
  group.add(instances);
  scene.add(group);
  const camera = new PerspectiveCamera(60, 1, 0.2, 1);
  const config = { width: 1, height: 1, far: 60 };
  assert.deepEqual(captureObservation(scene, camera, 0, config).depth, [null]);
  tiny.visible = false;
  const observation = captureObservation(scene, camera, 0, config);
  assert.deepEqual(observation.objectIds, ["fleet:instance-1"]);
  assert.deepEqual(observation.worldPoints, [[0, 0, -2.5]]);
  assert.deepEqual(Array.from(observationPositions(observation)), [0, 0, -2.5]);
  assert.deepEqual(JSON.parse(serializeObservation(observation)), observation);
});

test("sensor layer selection matches the rendered camera for ordinary and instanced meshes", () => {
  const scene = new Scene();
  const wall = box(scene, "layer-two", [0, 0, -3], [2, 2, 1]);
  wall.layers.set(2);
  const camera = new PerspectiveCamera(60, 1, 0.2, 60);
  camera.layers.set(2);
  const config = { width: 1, height: 1 };
  assert.deepEqual(captureObservation(scene, camera, 0, config).objectIds, [
    "layer-two",
  ]);
  scene.remove(wall);
  const instance = new InstancedMesh(wall.geometry, wall.material, 1);
  instance.name = "layer-two-instance";
  instance.layers.set(2);
  instance.setMatrixAt(0, new Matrix4().makeTranslation(0, 0, -3));
  scene.add(instance);
  assert.deepEqual(captureObservation(scene, camera, 0, config).objectIds, [
    "layer-two-instance:instance-0",
  ]);
});

test("the specified staging box hides the footing until the sensor changes viewpoint", () => {
  const scene = new Scene();
  box(scene, "footing-existing-01", [-12, 1.2, 80], [6, 2.4, 6]);
  box(scene, "staging", [-23, 1.5, 78], [7, 3, 9]);
  box(scene, "ground", [0, -0.1, 80], [300, 0.2, 240]);
  const camera = new PerspectiveCamera(60, 160 / 90, 0.2, 60);
  camera.position.set(-34, 1.6, 78);
  camera.lookAt(-12, 1.2, 80);
  const before = captureObservation(scene, camera, 39);
  assert.equal(
    before.objectIds.filter((id) => id === "footing-existing-01").length,
    0,
  );
  camera.position.set(-28, 1.6, 94);
  camera.lookAt(-12, 1.2, 80);
  const after = captureObservation(scene, camera, 43);
  const points = after.worldPoints.filter(
    (point, i) => point && after.objectIds[i] === "footing-existing-01",
  );
  assert.ok(points.length > 100);
  assert.ok(
    points.every(
      (point) =>
        point &&
        (Math.abs(point[0] + 15) < 1e-6 || Math.abs(point[2] - 83) < 1e-6),
    ),
  );
  const map = new SharedMap();
  map.integrate(before);
  map.integrate(after);
  assert.ok(
    map.cells().some((cell) => cell.objectIds.includes("footing-existing-01")),
  );
});

test("feedback binds exact observation bytes and includes only visible first surfaces", async () => {
  const scene = new Scene();
  box(scene, "footing-existing-01", [0, 0, -3], [2, 2, 1]);
  const camera = new PerspectiveCamera(60, 1, 0.2, 60);
  const observation = captureObservation(scene, camera, 43, {
    width: 1,
    height: 1,
  });
  const map = new SharedMap();
  map.integrate(observation);
  const feedback = await createFeedback(observation, map, {
    objectId: "footing-existing-01",
    sourceWorldSha256: "a".repeat(64),
    corridorRevisionId: "V1",
  });
  assert.deepEqual(feedback.observedBounds, {
    min: [0, 0, -2.5],
    max: [0, 0, -2.5],
  });
  assert.deepEqual(feedback.visibleSurfacePoints, [[0, 0, -2.5]]);
  assert.equal(feedback.coverage, "visible-first-surfaces-only");
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(serializeObservation(observation)),
  );
  assert.equal(feedback.observationSha256, Buffer.from(digest).toString("hex"));
  assert.ok(
    feedback.occupiedCells.every(
      (cell) =>
        cell.state === "occupied" &&
        cell.objectIds.includes("footing-existing-01"),
    ),
  );
  await assert.rejects(
    createFeedback(observation, map, {
      objectId: "unseen",
      sourceWorldSha256: "a".repeat(64),
      corridorRevisionId: "V1",
    }),
    /UNOBSERVED_OBJECT/,
  );
});

test("only observed rays become free and unseen occupied cells survive a later view", () => {
  const scene = new Scene();
  box(scene, "footing", [0, 0, -3], [2, 2, 1]);
  const camera = new PerspectiveCamera(60, 1, 0.2, 60);
  const map = new SharedMap(0.4);
  const observation = captureObservation(scene, camera, 1, {
    width: 1,
    height: 1,
  });
  map.integrate(observation);
  assert.equal(map.stateAt([0, 0, -1]), "free");
  assert.equal(map.stateAt([0, 0, -2.5]), "occupied");
  assert.equal(map.stateAt([0, 0, -4]), "unknown");
  assert.equal(map.stateAt([2, 0, -1]), "unknown");
  camera.lookAt(0, 0, 10);
  map.integrate(captureObservation(scene, camera, 2, { width: 1, height: 1 }));
  assert.equal(map.stateAt([0, 0, -2.5]), "occupied");
  assert.equal(map.stateAt([0, 0, 1]), "unknown");
});

test("a later observed free ray clears old occupancy, and stale observations cannot restore it", () => {
  const scene = new Scene();
  const obstacle = box(scene, "moving-stock", [0, 0, -3], [2, 2, 1]);
  box(scene, "background", [0, 0, -6], [10, 10, 1]);
  const camera = new PerspectiveCamera(60, 1, 0.2, 60);
  const config = { width: 1, height: 1 };
  const map = new SharedMap();
  const before = captureObservation(scene, camera, 1, config);
  map.integrate(before);
  assert.equal(map.stateAt([0, 0, -2.5]), "occupied");
  obstacle.position.x = 10;
  map.integrate(captureObservation(scene, camera, 2, config));
  assert.equal(map.stateAt([0, 0, -2.5]), "free");
  map.integrate(before);
  assert.equal(map.stateAt([0, 0, -2.5]), "free");
  assert.equal(map.stateAt([0, 0, -7]), "unknown");
});

test("map rejects an invalid sensor transform even when no pixels returned", () => {
  const camera = new PerspectiveCamera(60, 1, 0.2, 60);
  const observation = captureObservation(new Scene(), camera, 0, {
    width: 1,
    height: 1,
  });
  observation.camera.worldFromCamera[12] = NaN;
  assert.throws(
    () => new SharedMap().integrate(observation),
    /INVALID_OBSERVATION/,
  );
});
