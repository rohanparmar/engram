import assert from "node:assert/strict";
import test from "node:test";
import * as THREE from "three";
import { corridor, hall, materials } from "../src/factory/geometry.ts";

test("completed halls close their exterior while unfinished frames stay open", () => {
  const scene = new THREE.Group();
  const building = hall(scene, {
    id: "hall-test",
    center_m: [0, 7, 0],
    size_m: [40, 14, 48],
  });
  const exteriorHit = (origin: number[], direction: number[]) => {
    scene.updateMatrixWorld(true);
    const visible: THREE.Object3D[] = [];
    scene.traverse((object) => {
      if (object instanceof THREE.Mesh && object.visible) visible.push(object);
    });
    return (
      new THREE.Raycaster(
        new THREE.Vector3(...origin),
        new THREE.Vector3(...direction),
        0,
        1.2,
      ).intersectObjects(visible, false).length > 0
    );
  };
  building.update(0.6);
  assert.equal(exteriorHit([0, 1.2, 25], [0, 0, -1]), false);
  assert.equal(exteriorHit([21, 0.25, 3], [-1, 0, 0]), false);
  building.update(1);
  for (const side of [-1, 1]) {
    for (const x of [-19.2, -10, 0, 10, 19.2]) {
      for (const y of [0.3, 1.2, 5.5, 11.8, 13.2]) {
        assert.ok(
          exteriorHit([x, y, side * 25], [0, 0, -side]),
          `open end façade x=${x}, y=${y}, side=${side}`,
        );
      }
    }
    for (const z of [-22, -20, 3, 20, 22]) {
      for (const y of [0.25, 7, 13.8]) {
        assert.ok(
          exteriorHit([side * 21, y, z], [-side, 0, 0]),
          `open side façade z=${z}, y=${y}`,
        );
      }
    }
  }
  for (const z of [-20, -4, 4, 20]) {
    assert.ok(
      exteriorHit([3, 15, z], [0, -1, 0]),
      `roof panel seam open at z=${z}`,
    );
  }
});

test("corridor square caps match CAD bounds through a partial reveal", () => {
  const scene = new THREE.Group();
  const road = corridor(
    scene,
    [
      [-31, 80],
      [-31, 92],
      [1, 92],
    ],
    4,
    materials.concrete,
    0.16,
  );
  const bounds = (index: number) => {
    scene.updateMatrixWorld(true);
    return new THREE.Box3().setFromObject(road.root.children[index]);
  };
  const expectXZ = (index: number, expected: number[]) => {
    const box = bounds(index);
    [box.min.x, box.max.x, box.min.z, box.max.z].forEach((value, i) =>
      assert.ok(
        Math.abs(value - expected[i]) < 1e-6,
        `${value} != ${expected[i]}`,
      ),
    );
  };
  road.reveal(1);
  assert.ok(Math.abs(bounds(0).min.y) < 1e-8);
  assert.ok(Math.abs(bounds(0).max.y - 0.16) < 1e-8);
  expectXZ(0, [-33, -29, 78, 94]);
  expectXZ(1, [-33, 3, 90, 94]);
  road.reveal(6 / 44);
  expectXZ(0, [-33, -29, 78, 88]);
  assert.equal(road.root.children[1].visible, false);
  road.reveal(0);
  assert.ok(road.root.children.every((child) => !child.visible));
  road.reveal(1);
  expectXZ(0, [-33, -29, 78, 94]);
  expectXZ(1, [-33, 3, 90, 94]);
});
