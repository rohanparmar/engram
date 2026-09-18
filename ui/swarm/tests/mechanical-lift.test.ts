import assert from "node:assert/strict";
import test from "node:test";
import * as THREE from "three";
import { MechanicalLift } from "../src/concept/mechanical-lift.ts";

test("lift carries the unchanged arm mounting height on rigid links and grounded wheels", () => {
  const lift = new MechanicalLift();
  // Actual arm mounting heights at pickup, peak, and placement, then rewind.
  for (const height of [0.66, 2.52, 2.16, 0.66]) {
    lift.setHeight(height);
    lift.root.updateMatrixWorld(true);
    assert.equal(lift.mount.getWorldPosition(new THREE.Vector3()).y, height);
    const links: THREE.Mesh[] = [];
    const axles: THREE.Vector3[] = [];
    lift.root.traverse((part) => {
      if (part.name === "scissor-link") links.push(part as THREE.Mesh);
      if (part.name === "scissor-axle")
        axles.push(part.getWorldPosition(new THREE.Vector3()));
    });
    assert.equal(links.length, 8);
    for (const link of links) {
      const a = link.localToWorld(new THREE.Vector3(0, 0, -0.59));
      const b = link.localToWorld(new THREE.Vector3(0, 0, 0.59));
      assert.ok(Math.abs(a.distanceTo(b) - 1.18) < 1e-12);
      assert.deepEqual(link.scale.toArray(), [1, 1, 1]);
      for (const endpoint of [a, b])
        assert.ok(
          axles.some(
            (axle) =>
              Math.hypot(endpoint.y - axle.y, endpoint.z - axle.z) < 1e-12,
          ),
          "each rigid link stays pinned to a cross axle",
        );
    }
    for (const wheel of lift.wheels) {
      const bounds = new THREE.Box3().setFromObject(wheel);
      assert.ok(Math.abs(bounds.min.y) < 1e-7);
    }
    const envelope = new THREE.Box3().setFromObject(lift.root);
    assert.ok(envelope.max.y <= height + 1e-7);
    assert.ok(envelope.min.y >= -1e-7);
    assert.ok(envelope.max.z - envelope.min.z < 1.9);
  }
});

test("invalid mounting heights cannot distort the mechanism or move its previous attachment", () => {
  const lift = new MechanicalLift();
  lift.setHeight(2.52);
  lift.root.updateMatrixWorld(true);
  const before = lift.root.toJSON();
  for (const height of [Number.NaN, Infinity, -1, 0.65, 2.71]) {
    assert.throws(() => lift.setHeight(height), RangeError);
    lift.root.updateMatrixWorld(true);
    assert.deepEqual(lift.root.toJSON(), before);
  }
});

test("hydraulic members keep their length and overlap throughout the lift stroke", () => {
  const lift = new MechanicalLift();
  const cylinders: THREE.Mesh<THREE.CylinderGeometry>[] = [];
  lift.root.traverse((part) => {
    if (
      part instanceof THREE.Mesh &&
      part.geometry instanceof THREE.CylinderGeometry
    )
      cylinders.push(part);
  });
  const barrel = cylinders.find(
    (part) => part.geometry.parameters.radiusTop === 0.047,
  )!;
  const rod = cylinders.find(
    (part) => part.geometry.parameters.radiusTop === 0.024,
  )!;
  for (let step = 0; step <= 51; step++) {
    lift.setHeight(0.66 + step * 0.04);
    lift.root.updateMatrixWorld(true);
    const endpoints = (part: THREE.Mesh<THREE.CylinderGeometry>) =>
      [-1, 1].map((sign) =>
        part.localToWorld(
          new THREE.Vector3(0, (sign * part.geometry.parameters.height) / 2, 0),
        ),
      );
    const [barrelStart, barrelEnd] = endpoints(barrel);
    const [rodStart, rodEnd] = endpoints(rod);
    assert.ok(
      Math.abs(barrelStart.distanceTo(barrelEnd) - 0.4) < 1e-12,
      "barrel is a rigid 0.40 m body",
    );
    assert.ok(
      Math.abs(rodStart.distanceTo(rodEnd) - 0.4) < 1e-12,
      "rod is a rigid 0.40 m member",
    );
    const axis = barrelEnd.clone().sub(barrelStart).normalize();
    const overlap = barrelEnd.clone().sub(rodStart).dot(axis);
    assert.ok(
      overlap > 0.1 && overlap < 0.4,
      "rod remains housed in the barrel",
    );
    assert.ok(rodStart.clone().sub(barrelStart).cross(axis).length() < 1e-12);
    const shaft = lift.root.getObjectByName("actuator-center-shaft");
    assert.ok(shaft, "actuator connects to a physical cross-shaft");
    assert.ok(
      rodEnd.distanceTo(shaft.getWorldPosition(new THREE.Vector3())) < 1e-12,
    );
  }
});
