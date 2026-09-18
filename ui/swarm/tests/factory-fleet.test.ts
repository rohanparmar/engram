import assert from "node:assert/strict";
import test from "node:test";
import * as THREE from "three";
import { createFleet } from "../src/factory/fleet.ts";

test("the authored fleet registers 2048 distinct robots, reserving eight heroes", () => {
  const scene = new THREE.Scene();
  const existingWorld = new THREE.Group();
  scene.add(existingWorld);
  const fleet = createFleet(scene);
  assert.equal(fleet.registry.length, 2048);
  assert.equal(new Set(fleet.registry.map((robot) => robot.id)).size, 2048);
  assert.deepEqual(
    fleet.registry.slice(0, 8).map((robot) => robot.id),
    [
      "hero-carrier-a",
      "hero-carrier-b",
      "hero-lift-a",
      "hero-lift-b",
      "hero-surveyor",
      "hero-marker",
      "hero-service",
      "hero-fastener",
    ],
  );
  assert.equal(
    fleet.registry.filter((robot) => robot.rendering === "instanced").length,
    2040,
  );
  assert.ok(scene.children.length > 0);
  fleet.dispose();
  fleet.dispose();
  assert.deepEqual(scene.children, [existingWorld]);
});

test("hall workers form mixed crews around shared supported construction parts", () => {
  const fleet = createFleet(new THREE.Scene());
  fleet.update(53);
  const interior = fleet.registry
    .slice(8)
    .filter(({ pose }) =>
      [-84, -28, 28, 84].some((x) =>
        [-42, 35].some(
          (z) => Math.abs(pose.x - x) < 19 && Math.abs(pose.z - z) < 23,
        ),
      ),
    );
  assert.ok(
    interior.length >= 600,
    `only ${interior.length} workers inside halls`,
  );
  assert.ok(fleet.workpieces.length >= 160);
  for (const part of fleet.workpieces) {
    const crew = fleet.registry.filter(
      (robot) => robot.workpieceId === part.id,
    );
    assert.ok(crew.some((robot) => robot.role === "lift"));
    assert.ok(crew.some((robot) => robot.role === "fastener"));
    assert.ok(new Set(crew.map((robot) => robot.role)).size >= 4);
    assert.ok(part.supportIds.length >= 2);
    assert.ok(
      crew.every(
        (robot) =>
          Math.hypot(
            robot.pose.x - part.position.x,
            robot.pose.z - part.position.z,
          ) < 5,
      ),
    );
  }
  fleet.dispose();
});

test("the visible machines rest on the floor and keep their allocated lanes clear", () => {
  const scene = new THREE.Scene();
  const fleet = createFleet(scene);
  let lowest = Infinity;
  const matrix = new THREE.Matrix4();
  scene.traverse((object) => {
    if (!(object instanceof THREE.InstancedMesh)) return;
    const positions = object.geometry.getAttribute("position");
    for (let instance = 0; instance < object.count; instance++) {
      object.getMatrixAt(instance, matrix);
      const m = matrix.elements;
      for (let vertex = 0; vertex < positions.count; vertex++) {
        // Measure vertices: a rotated cylinder's conservative AABB can extend
        // below its actual contact surface and is not a ground-contact test.
        lowest = Math.min(
          lowest,
          m[1] * positions.getX(vertex) +
            m[5] * positions.getY(vertex) +
            m[9] * positions.getZ(vertex) +
            m[13],
        );
      }
    }
  });
  assert.ok(Math.abs(lowest) < 0.001, `lowest geometry is at ${lowest}`);
  const sampleTimes = [
    ...Array.from({ length: 361 }, (_, index) => index / 4),
    3.7,
    23.9,
    47.1,
  ];
  for (const time of sampleTimes) {
    fleet.update(time);
    const robots = fleet.registry.slice(8);
    const boxes = robots
      .map(({ id, pose }) => {
        assert.ok(
          Object.values(pose).every(Number.isFinite),
          `${id} at ${time}`,
        );
        const hx =
          Math.abs(Math.cos(pose.yaw)) * 0.73 +
          Math.abs(Math.sin(pose.yaw)) * 0.84;
        const hz =
          Math.abs(Math.sin(pose.yaw)) * 0.73 +
          Math.abs(Math.cos(pose.yaw)) * 0.84;
        const box = {
          id,
          x0: pose.x - hx,
          x1: pose.x + hx,
          z0: pose.z - hz,
          z1: pose.z + hz,
        };
        assert.ok(
          box.x0 >= -300 && box.x1 <= 300 && box.z0 >= -140 && box.z1 <= 300,
          `${id} left the authored site floor at ${time}`,
        );
        assert.ok(
          box.x1 <= -40 || box.x0 >= 15 || box.z1 <= 65 || box.z0 >= 110,
          `${id} entered the protected hero corridor at ${time}`,
        );
        for (const hallX of [-84, -28, 28, 84]) {
          for (const hallZ of [-42, 35]) {
            const clears = (x: number, z: number, hx: number, hz: number) =>
              box.x1 <= x - hx ||
              box.x0 >= x + hx ||
              box.z1 <= z - hz ||
              box.z0 >= z + hz;
            for (const side of [-1, 1]) {
              assert.ok(
                clears(hallX + side * 20, hallZ, 0.1, 24),
                `${id} intersects a side wall at ${time}`,
              );
              assert.ok(
                clears(hallX, hallZ + side * 24, 20, 0.1),
                `${id} intersects an end wall at ${time}`,
              );
              for (let row = 0; row <= 6; row++) {
                assert.ok(
                  clears(hallX + side * 19.7, hallZ - 24 + row * 8, 0.55, 0.55),
                  `${id} intersects a column base at ${time}`,
                );
              }
            }
          }
        }
        return box;
      })
      .sort((a, b) => a.x0 - b.x0);
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length && boxes[j].x0 < boxes[i].x1; j++) {
        assert.ok(
          boxes[i].z1 <= boxes[j].z0 || boxes[i].z0 >= boxes[j].z1,
          `${boxes[i].id} overlaps ${boxes[j].id} at ${time}`,
        );
      }
    }
  }
  fleet.dispose();
});

test("assembly crews preserve logistics aisles and perform distinct work instead of parking in rows", () => {
  const fleet = createFleet(new THREE.Scene());
  fleet.update(52);
  const before = new Map(fleet.registry.map((r) => [r.id, { ...r.pose }]));
  fleet.update(53);
  const tasks = new Set(fleet.workpieces.map((part) => part.task));
  assert.deepEqual(
    tasks,
    new Set([
      "frame-assembly",
      "duct-fabrication",
      "solar-assembly",
      "service-overhaul",
    ]),
  );
  for (const x of [-84, -28, 28, 84])
    for (const z of [-42, 35]) {
      const interior = fleet.registry
        .slice(8)
        .filter(
          ({ pose }) => Math.abs(pose.x - x) < 19 && Math.abs(pose.z - z) < 23,
        );
      assert.ok(
        interior.length >= 72 && interior.length <= 88,
        "retain substantial crews but leave working space",
      );
      for (const { id, pose } of interior) {
        const halfWidth =
          Math.abs(Math.cos(pose.yaw)) * 0.73 +
          Math.abs(Math.sin(pose.yaw)) * 0.84;
        assert.ok(
          Math.abs(pose.x - x) - halfWidth >= 4.5,
          `${id} blocks the hall's nine-metre logistics aisle`,
        );
      }
    }
  const supplyingCrews = fleet.registry.filter(
    (r) =>
      r.workpieceId &&
      r.role === "carrier" &&
      Math.hypot(
        r.pose.x - before.get(r.id)!.x,
        r.pose.z - before.get(r.id)!.z,
      ) > 0.001,
  );
  assert.ok(
    supplyingCrews.length >= 80,
    "material feeders must approach/dwell/retract within crew work envelopes",
  );
  fleet.dispose();
});

test("background work continues through revision and seeking reproduces the visible fleet", () => {
  const scene = new THREE.Scene();
  const fleet = createFleet(scene);
  fleet.update(52);
  const before = fleet.registry.slice(8).map(({ pose }) => ({ ...pose }));
  const partsBefore = fleet.workpieces.map(({ position }) => position.y);
  fleet.update(53);
  const moving = fleet.registry
    .slice(8)
    .filter(
      ({ pose }, index) =>
        Math.hypot(pose.x - before[index].x, pose.z - before[index].z) > 0.001,
    );
  assert.ok(
    moving.length >= 32,
    `only ${moving.length} background robots continued`,
  );
  assert.ok(
    fleet.workpieces.filter(
      ({ position }, index) =>
        Math.abs(position.y - partsBefore[index]) > 0.001,
    ).length > 100,
    "unaffected lift crews must continue working during the local CAD revision",
  );
  const expectedRegistry = JSON.stringify(fleet.registry);
  const expectedWorkpieces = JSON.stringify(fleet.workpieces);
  const visibleMatrices = () => {
    const result: Buffer[] = [];
    scene.traverse((object) => {
      if (object instanceof THREE.InstancedMesh) {
        const array = object.instanceMatrix.array;
        assert.ok(
          array.every(Number.isFinite),
          `${object.name} has a non-finite transform`,
        );
        result.push(
          Buffer.from(
            array.buffer.slice(
              array.byteOffset,
              array.byteOffset + array.byteLength,
            ),
          ),
        );
      }
    });
    return result;
  };
  const expectedMatrices = visibleMatrices();
  for (const time of [90, 0, 43, 12.8, 53]) fleet.update(time);
  assert.equal(JSON.stringify(fleet.registry), expectedRegistry);
  assert.equal(JSON.stringify(fleet.workpieces), expectedWorkpieces);
  visibleMatrices().forEach((buffer, index) =>
    assert.ok(buffer.equals(expectedMatrices[index])),
  );
  fleet.dispose();
});

test("background fabrication stays at low workbench height without adding per-robot draws", () => {
  const scene = new THREE.Scene();
  const fleet = createFleet(scene);
  for (let time = 0; time <= 90; time += 0.5) {
    fleet.update(time);
    for (const part of fleet.workpieces) {
      assert.ok(
        part.position.y >= 1 && part.position.y <= 2.1,
        `${part.id} rises above the low fabrication zone at ${time}: ${part.position.y}`,
      );
    }
  }
  const meshes = scene.getObjectByName("authored-background-fleet")!.children;
  assert.ok(meshes.length <= 20, "background detail must remain GPU instanced");
  assert.ok(meshes.every((mesh) => mesh instanceof THREE.InstancedMesh));
  fleet.dispose();
});
