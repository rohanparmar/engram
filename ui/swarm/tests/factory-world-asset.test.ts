import assert from "node:assert/strict";
import test from "node:test";
import { readFactoryWorldAsset } from "../src/factory/world-asset.ts";

const descriptor = { url: "terrain.glb", sha256: "0".repeat(64), bytes: 20 };
const manifest = {
  schema: "engram.factory-world-asset.v1",
  worldId: "b75cb627-797a-427d-9b2f-d4d0f552dbab",
  coordinates: "exported-opengl-ground-aligned",
  registration: { scale: 3, position: [35, -9.451221750988712, 30] },
  collider: descriptor,
  splats: { ...descriptor, url: "terrain.spz" },
  disclosure: "Authored landscape fit around an unchanged constructed pad.",
};

test("world import rejects remote asset URLs before requesting their bytes", async (t) => {
  const requested: string[] = [];
  t.mock.method(globalThis, "fetch", async (url: string) => {
    requested.push(String(url));
    return new Response(
      JSON.stringify({
        ...manifest,
        collider: { ...descriptor, url: "https://other.example/terrain.glb" },
      }),
    );
  });
  await assert.rejects(
    readFactoryWorldAsset(
      "/world/manifest.json",
      "http://127.0.0.1:5213/factory.html",
    ),
    /same-origin/,
  );
  assert.deepEqual(requested, ["http://127.0.0.1:5213/world/manifest.json"]);
});

test("world import rejects changed bytes despite a matching declared size", async (t) => {
  t.mock.method(globalThis, "fetch", async (url: string) =>
    String(url).endsWith("manifest.json")
      ? new Response(JSON.stringify(manifest))
      : new Response(new Uint8Array(20)),
  );
  await assert.rejects(
    readFactoryWorldAsset("/world/manifest.json", "http://127.0.0.1:5213/"),
    /SHA-256 mismatch/,
  );
});

test("world import rejects raw axes and nonfinite scene registration", async (t) => {
  for (const change of [
    { coordinates: "marble_raw_opencv" },
    { registration: { scale: -3, position: [0, 0, 0] } },
  ]) {
    t.mock.method(
      globalThis,
      "fetch",
      async () => new Response(JSON.stringify({ ...manifest, ...change })),
    );
    await assert.rejects(
      readFactoryWorldAsset("/world/manifest.json", "http://127.0.0.1:5213/"),
      /Invalid factory world/,
    );
  }
});

function smallGlb() {
  const json = JSON.stringify({
    asset: { version: "2.0" },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [
      { matrix: [2, 0, 0, 0, 0, -2, 0, 0, 0, 0, -2, 0, 0, 1, 0, 1], mesh: 0 },
    ],
    meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
    buffers: [{ byteLength: 36 }],
    bufferViews: [{ buffer: 0, byteLength: 36 }],
    accessors: [
      {
        bufferView: 0,
        componentType: 5126,
        count: 3,
        type: "VEC3",
        min: [0, 0, 0],
        max: [1, 0, 1],
      },
    ],
  });
  const encoded = new TextEncoder().encode(
    json.padEnd(Math.ceil(json.length / 4) * 4, " "),
  );
  const result = new ArrayBuffer(12 + 8 + encoded.length + 8 + 36),
    view = new DataView(result);
  [0x46546c67, 2, result.byteLength, encoded.length, 0x4e4f534a].forEach(
    (v, i) => view.setUint32(i * 4, v, true),
  );
  new Uint8Array(result, 20, encoded.length).set(encoded);
  view.setUint32(20 + encoded.length, 36, true);
  view.setUint32(24 + encoded.length, 0x004e4942, true);
  new Float32Array(result, 28 + encoded.length).set([
    0, 0, 0, 1, 0, 0, 0, 0, 1,
  ]);
  return result;
}

test("verified collider keeps its embedded transform and adds one authored world fit", async (t) => {
  const glb = smallGlb(),
    splats = new Uint8Array([1, 2, 3]).buffer;
  const describe = async (url: string, b: ArrayBuffer) => ({
    url,
    bytes: b.byteLength,
    sha256: Array.from(
      new Uint8Array(await crypto.subtle.digest("SHA-256", b)),
      (n) => n.toString(16).padStart(2, "0"),
    ).join(""),
  });
  const value = {
    ...manifest,
    collider: await describe("terrain.glb", glb),
    splats: await describe("terrain.spz", splats),
  };
  t.mock.method(
    globalThis,
    "fetch",
    async (url: string) =>
      new Response(
        String(url).endsWith("manifest.json")
          ? JSON.stringify(value)
          : String(url).endsWith(".glb")
            ? glb
            : splats,
      ),
  );
  const imported = await readFactoryWorldAsset(
    "/world/manifest.json",
    "http://127.0.0.1:5213/",
  );
  const mesh = imported.collider.children[0];
  const matrix = mesh.matrixWorld.elements;
  assert.deepEqual([matrix[0], matrix[5], matrix[10]], [6, -6, -6]);
  assert.deepEqual([matrix[12], matrix[14]], [35, 30]);
  assert.ok(Math.abs(matrix[13] - -6.451221750988712) < 1e-12);
  assert.equal(imported.manifest.worldId, manifest.worldId);
});
