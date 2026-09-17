import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import test from "node:test";

const root = resolve(import.meta.dirname, "../../..");
const exporter = resolve(root, "ui/swarm/tools/export-robot-visuals.mjs");
const original = readFileSync(
  resolve(root, "demo/swarm/robots/g1-visuals.json"),
);
const sha = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

function exportVisuals(input: Buffer) {
  const dir = mkdtempSync(resolve(tmpdir(), "engram-native-visuals-"));
  try {
    const source = resolve(dir, "native.json");
    const output = resolve(dir, "visuals.glb");
    writeFileSync(source, input);
    const child = spawnSync(process.execPath, [exporter, source, output], {
      encoding: "utf8",
      timeout: 10000,
      maxBuffer: 65536,
    });
    return {
      child,
      bytes: child.status === 0 ? readFileSync(output) : Buffer.alloc(0),
    };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function glb(bytes: Buffer) {
  assert.equal(bytes.toString("ascii", 0, 4), "glTF");
  assert.equal(bytes.readUInt32LE(4), 2);
  assert.equal(bytes.readUInt32LE(8), bytes.length);
  const size = bytes.readUInt32LE(12);
  return {
    doc: JSON.parse(bytes.toString("utf8", 20, 20 + size)),
    binary: bytes.subarray(28 + size),
  };
}

test("native local CAD triangles survive GLB export with body identity and no stock pose", () => {
  const metadata = JSON.parse(original.toString());
  for (const key of [
    "source_construction_sha256",
    "source_stock_sha256",
    "source_design_manifest_sha256",
    "source_construction_code_sha256",
  ])
    metadata[key] = "a".repeat(64); // Synthetic exporter-only provenance fixture.
  const triangle = {
    name: "part.synthetic.visual",
    body_name: "part.synthetic",
    vertices_m: [
      [0, 0, 0],
      [2, 0, 0],
      [0, 3, 0],
    ],
    triangles: [[0, 1, 2]],
    local_pose: {
      x_m: 0.125,
      y_m: -0.25,
      z_m: 0.5,
      quaternion_xyzw: [0, 0, Math.SQRT1_2, Math.SQRT1_2],
    },
    rgba: [0.2, 0.4, 0.6, 1],
  };
  metadata.meshes = [triangle];
  const input = Buffer.from(JSON.stringify(metadata));
  const result = exportVisuals(input);
  assert.equal(result.child.status, 0, result.child.stderr);
  const { doc, binary } = glb(result.bytes);
  const body = doc.nodes.find(
    (n: any) => n.extras?.bodyName === "part.synthetic",
  );
  assert.ok(body, "CAD body must be present alongside the 21 robot bodies");
  assert.equal(doc.nodes.filter((n: any) => n.extras?.bodyName).length, 22);
  assert.equal(body.translation, undefined);
  assert.equal(body.rotation, undefined);
  const node = doc.nodes[body.children[0]];
  assert.deepEqual(node.translation, [0.125, -0.25, 0.5]);
  assert.deepEqual(node.rotation, triangle.local_pose.quaternion_xyzw);
  const primitive = doc.meshes[node.mesh].primitives[0];
  const positions = doc.accessors[primitive.attributes.POSITION];
  const view = doc.bufferViews[positions.bufferView];
  const offset = (view.byteOffset ?? 0) + (positions.byteOffset ?? 0);
  assert.equal(positions.count, 3);
  assert.deepEqual(
    Array.from({ length: 9 }, (_, i) => binary.readFloatLE(offset + i * 4)),
    triangle.vertices_m.flat(),
  );
  assert.equal(doc.asset.extras.sourceVisualMetadataSha256, sha(input));
});

test("the original primitive-only G1 GLB remains byte identical", () => {
  const result = exportVisuals(original);
  assert.equal(result.child.status, 0, result.child.stderr);
  assert.equal(
    sha(result.bytes),
    "d0cea70a1d1dc9fcbe3c4f3adcfc2777c47401f275ef277eb28bdd17ebb8590d",
  );
});

test("malformed CAD indices, frames, bounds, duplicate bodies and missing cooking pins refuse export", () => {
  const metadata = JSON.parse(
    readFileSync(
      resolve(
        root,
        "demo/swarm/assets/construction-worksite-v1/native-visuals.json",
      ),
      "utf8",
    ),
  );
  for (const change of [
    (v: any) => {
      v.meshes[0].triangles[0][0] = v.meshes[0].vertices_m.length;
    },
    (v: any) => {
      v.meshes[0].vertices_m[0][0] = 1e100;
    },
    (v: any) => {
      v.meshes[0].local_pose.quaternion_xyzw = [0, 0, 0, 0];
    },
    (v: any) => {
      v.meshes[0].body_name = v.geometries[0].body_name;
    },
    (v: any) => {
      v.meshes[0].rgba[0] = -1;
    },
    (v: any) => {
      v.meshes.push(v.meshes[0]);
    },
    (v: any) => {
      delete v.source_construction_code_sha256;
    },
  ]) {
    const changed = structuredClone(metadata);
    change(changed);
    const result = exportVisuals(Buffer.from(JSON.stringify(changed)));
    assert.equal(result.child.error, undefined);
    assert.equal(result.child.status, 1, result.child.stdout);
    assert.match(result.child.stderr, /native CAD/);
    assert.equal(result.bytes.length, 0);
  }
  const tooLarge = exportVisuals(Buffer.alloc(2 * 1024 * 1024 + 1, 32));
  assert.equal(tooLarge.child.status, 1);
  assert.match(tooLarge.child.stderr, /bounded regular file/);
});
