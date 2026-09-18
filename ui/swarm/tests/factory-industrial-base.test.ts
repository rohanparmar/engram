import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import * as THREE from "three";
import { loadIndustrialBase } from "../src/concept/industrial-base.ts";

test("industrial base preserves ivory paint after the actual GLB loader roundtrip", async (t) => {
  const bytes = await readFile(
    new URL(
      "../public/assets/concept/robots/husky-a300.glb.gz",
      import.meta.url,
    ),
  );
  t.mock.method(globalThis, "fetch", async () => new Response(bytes));
  const base = await loadIndustrialBase();
  const enamel: THREE.MeshStandardMaterial[] = [];
  base.object.traverse((object) => {
    if (!(object instanceof THREE.Mesh)) return;
    const materials = Array.isArray(object.material)
      ? object.material
      : [object.material];
    for (const material of materials) {
      if (
        material instanceof THREE.MeshStandardMaterial &&
        material.name === "engram-enamel"
      )
        enamel.push(material);
    }
  });
  assert.equal(enamel.length, 1, "the authored top plate must be present");
  assert.equal(enamel[0].color.getHexString(), "e7e5dc");
  assert.equal(
    enamel[0].vertexColors,
    false,
    "source blue vertex colors must not tint the ivory enamel",
  );
});
