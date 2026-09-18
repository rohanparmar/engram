import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import * as THREE from "three";
import { loadIndustrialCarrier } from "../src/concept/industrial-carrier.ts";

// The real GLB is parsed. Node has no image decoder; texture appearance is
// checked separately in the browser, while this seam verifies the actual rig.
async function fixture(t: test.TestContext, httpDecoded = false) {
  let bytes = await readFile(
    new URL(
      "../public/assets/concept/robots/industrial-forklift.glb.gz",
      import.meta.url,
    ),
  );
  if (httpDecoded) {
    const { gunzipSync } = await import("node:zlib");
    bytes = gunzipSync(bytes);
  }
  const originalFetch = globalThis.fetch;
  t.mock.method(globalThis, "fetch", async (url, options) =>
    String(url).endsWith("industrial-forklift.glb.gz")
      ? new Response(bytes)
      : originalFetch(url, options),
  );
  const globals = globalThis as unknown as Record<string, unknown>;
  for (const [name, value] of Object.entries({
    self: globalThis,
    createImageBitmap: async () => ({ width: 1, height: 1, close() {} }),
  })) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, name);
    Object.defineProperty(globalThis, name, {
      configurable: true,
      writable: true,
      value,
    });
    t.after(() => {
      if (previous) Object.defineProperty(globalThis, name, previous);
      else delete globals[name];
    });
  }
  return loadIndustrialCarrier();
}

test("native forklift wheels touch the ground and retain full-scale dimensions", async (t) => {
  const carrier = await fixture(t);
  const size = new THREE.Box3()
    .setFromObject(carrier.object)
    .getSize(new THREE.Vector3());
  assert.ok(Math.abs(size.x - 1.1352524) < 0.0001);
  assert.ok(Math.abs(size.z - 3.1685532) < 0.0001);
  assert.ok(size.y > 2.1 && size.y < 2.4);
  assert.equal(carrier.wheels.length, 4);
  for (const wheel of carrier.wheels) {
    assert.ok(Math.abs(new THREE.Box3().setFromObject(wheel).min.y) < 0.00001);
  }
  let triangles = 0;
  carrier.object.traverse((object) => {
    if (object instanceof THREE.Mesh)
      triangles += object.geometry.index!.count / 3;
  });
  assert.equal(
    triangles,
    12294,
    "11,734 retained source triangles plus 560 authored retrofit triangles",
  );
});

test("fork deck moves rigidly along its mast while the chassis and custody frame stay fixed", async (t) => {
  const carrier = await fixture(t);
  const chassis = carrier.object.getObjectByName("chassis")!;
  const before = new THREE.Box3().setFromObject(chassis);
  const carriage = carrier.object.getObjectByName(
    "fork-carriage",
  ) as THREE.Mesh;
  const geometryBefore = Array.from(
    carriage.geometry.attributes.position.array,
  );
  carrier.setDeckHeight(0.78);
  carrier.object.updateMatrixWorld(true);
  assert.ok(
    carrier.tool
      .getWorldPosition(new THREE.Vector3())
      .distanceTo(new THREE.Vector3(0, 0.78, 1.6848948)) < 0.00001,
  );
  carrier.setDeckHeight(0.9);
  assert.deepEqual(new THREE.Box3().setFromObject(chassis), before);
  assert.deepEqual(
    Array.from(carriage.geometry.attributes.position.array),
    geometryBefore,
  );
  assert.deepEqual(
    carriage.scale.toArray(),
    [1, 1, 1],
    "no stretching of a fork or mast",
  );
  for (const invalid of [0.1, 1.01, NaN, Infinity])
    assert.throws(() => carrier.setDeckHeight(invalid));
  assert.equal(
    carriage.position.y,
    0.9,
    "an invalid request must not alter the accepted pose",
  );
});

test("forward travel uses each actual tyre radius and is independent of seek order", async (t) => {
  const carrier = await fixture(t);
  const positions = carrier.wheels.map((wheel) => wheel.position.toArray());
  carrier.setTravel(1.7889256);
  assert.ok(Math.abs(carrier.wheels[0].rotation.x - Math.PI * 2) < 0.00001);
  assert.ok(Math.abs(carrier.wheels[2].rotation.x - 7.5092636) < 0.0001);
  const expected = carrier.wheels.map((wheel) => wheel.rotation.x);
  carrier.setTravel(-10);
  carrier.setTravel(1.7889256);
  assert.deepEqual(
    carrier.wheels.map((wheel) => wheel.rotation.x),
    expected,
  );
  assert.deepEqual(
    carrier.wheels.map((wheel) => wheel.position.toArray()),
    positions,
  );
  assert.throws(() => carrier.setTravel(NaN));
});

test("a modified carrier asset is rejected before it can replace the reviewed machinery", async (t) => {
  const { gunzipSync, gzipSync } = await import("node:zlib");
  const compressed = await readFile(
    new URL(
      "../public/assets/concept/robots/industrial-forklift.glb.gz",
      import.meta.url,
    ),
  );
  const altered = gunzipSync(compressed);
  altered[altered.length - 1] ^= 1;
  t.mock.method(
    globalThis,
    "fetch",
    async () => new Response(gzipSync(altered)),
  );
  await assert.rejects(loadIndustrialCarrier(), /integrity/);
});

test("rear steering turns the rear tyres about their knuckles without steering the front axle", async (t) => {
  const carrier = await fixture(t);
  const frontBefore = carrier.wheels[0].getWorldPosition(new THREE.Vector3());
  const rearBefore = carrier.wheels[2].getWorldPosition(new THREE.Vector3());
  carrier.setSteering(0.3);
  assert.ok(
    carrier.wheels[0]
      .getWorldPosition(new THREE.Vector3())
      .distanceTo(frontBefore) < 1e-8,
  );
  assert.ok(
    carrier.wheels[2]
      .getWorldPosition(new THREE.Vector3())
      .distanceTo(rearBefore) > 0.02,
  );
  carrier.setSteering(0);
  assert.ok(
    carrier.wheels[2]
      .getWorldPosition(new THREE.Vector3())
      .distanceTo(rearBefore) < 1e-8,
  );
  assert.throws(() => carrier.setSteering(1));
});

test("the carrier loads when HTTP gzip decoding returns the exact reviewed GLB bytes", async (t) => {
  const carrier = await fixture(t, true);
  assert.equal(carrier.wheels.length, 4);
  assert.ok(
    carrier.tool
      .getWorldPosition(new THREE.Vector3())
      .distanceTo(new THREE.Vector3(0, 0.78, 1.6848948)) < 0.00001,
  );
});

test("transparent HTTP decoding does not admit a same-size altered GLB", async (t) => {
  const { gunzipSync } = await import("node:zlib");
  const decoded = gunzipSync(
    await readFile(
      new URL(
        "../public/assets/concept/robots/industrial-forklift.glb.gz",
        import.meta.url,
      ),
    ),
  );
  decoded[decoded.length - 1] ^= 1;
  t.mock.method(globalThis, "fetch", async () => new Response(decoded));
  await assert.rejects(loadIndustrialCarrier(), /integrity: unreviewed asset/);
});
