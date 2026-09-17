#!/usr/bin/env node
// Offline adapter of trusted native geometry metadata to immutable standard GLB.
import { open, writeFile } from "node:fs/promises";
import { constants } from "node:fs";
import { createHash } from "node:crypto";
import * as THREE from "three";
import { GLTFExporter } from "three/addons/exporters/GLTFExporter.js";

const [input, output] = process.argv.slice(2);
if (!input?.startsWith("/") || !output?.startsWith("/"))
  throw new Error(
    "usage: export-robot-visuals.mjs /absolute/trusted-native.json /absolute/robot-visuals.glb",
  );
const handle = await open(
  input,
  constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK,
);
let raw;
try {
  const info = await handle.stat();
  if (!info.isFile() || info.size > 2 * 1024 * 1024)
    throw new Error("native metadata must be a bounded regular file");
  const buffer = Buffer.alloc(2 * 1024 * 1024 + 1);
  let size = 0;
  while (size < buffer.length) {
    const result = await handle.read(buffer, size, buffer.length - size);
    if (!result.bytesRead) break;
    size += result.bytesRead;
  }
  if (size > 2 * 1024 * 1024) throw new Error("native metadata size limit");
  raw = buffer.subarray(0, size);
} finally {
  await handle.close();
}
const data = JSON.parse(raw);
if (
  data.schema_version !== "engram.swarm-demo/mujoco-robot-visuals.v1" ||
  data.units !== "m" ||
  data.up_axis !== "Z" ||
  data.quaternion_order !== "xyzw" ||
  !Array.isArray(data.geometries) ||
  data.geometries.length > 512
)
  throw new Error("invalid native visual metadata");
for (const key of [
  "source_model_sha256",
  "source_profile_sha256",
  "source_static_recipe_sha256",
])
  if (!/^[0-9a-f]{64}$/.test(data[key]))
    throw new Error("missing native hash provenance");
const scene = new THREE.Scene();
const root = new THREE.Group();
root.name = "body-visuals";
root.rotation.x = -Math.PI / 2;
scene.add(root);
const bodies = new Map();
for (const row of data.geometries) {
  const p = row.local_pose;
  if (
    !/^[A-Za-z0-9_.:-]{1,128}$/.test(row.body_name) ||
    row.size_m.length !== 3 ||
    p.quaternion_xyzw.length !== 4 ||
    row.rgba.length !== 4 ||
    [
      ...row.size_m,
      p.x_m,
      p.y_m,
      p.z_m,
      ...p.quaternion_xyzw,
      ...row.rgba,
    ].some((n) => !Number.isFinite(n)) ||
    Math.abs(Math.hypot(...p.quaternion_xyzw) - 1) > 1e-6
  )
    throw new Error("invalid native geometry row");
  const s = row.size_m;
  let geometry;
  if (row.kind === "box" && s.every((n) => n > 0))
    geometry = new THREE.BoxGeometry(2 * s[0], 2 * s[1], 2 * s[2]);
  else if (row.kind === "sphere" && s[0] > 0)
    geometry = new THREE.SphereGeometry(s[0], 24, 16);
  else if (row.kind === "cylinder" && s[0] > 0 && s[1] > 0) {
    geometry = new THREE.CylinderGeometry(s[0], s[0], 2 * s[1], 32);
    geometry.rotateX(Math.PI / 2); // Three cylinder Y axis -> native intrinsic Z.
  } else throw new Error(`unsupported native geometry: ${row.kind}`);
  let body = bodies.get(row.body_name);
  if (!body) {
    body = new THREE.Group();
    body.name = row.body_name;
    body.userData = { bodyName: row.body_name };
    root.add(body);
    bodies.set(row.body_name, body);
  }
  const material = new THREE.MeshStandardMaterial({
    color: new THREE.Color(...row.rgba.slice(0, 3)),
    opacity: row.rgba[3],
    roughness: 0.7,
    metalness: 0.15,
  });
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = row.name;
  mesh.position.set(p.x_m, p.y_m, p.z_m);
  mesh.quaternion.fromArray(p.quaternion_xyzw);
  mesh.userData = { nativeGeometry: row };
  body.add(mesh);
}
const meshes = data.meshes ?? [];
if (!Array.isArray(meshes) || meshes.length > 28)
  throw new Error("native CAD mesh count limit");
const cookingPins = {
  source_construction_sha256: "sourceConstructionSha256",
  source_stock_sha256: "sourceStockSha256",
  source_design_manifest_sha256: "sourceDesignManifestSha256",
  source_construction_code_sha256: "sourceConstructionCodeSha256",
};
if (meshes.length)
  for (const key of Object.keys(cookingPins))
    if (!/^[0-9a-f]{64}$/.test(data[key]))
      throw new Error("missing native CAD cooking provenance");
for (const row of meshes) {
  const p = row.local_pose;
  const finite = (values, size) =>
    Array.isArray(values) &&
    values.length === size &&
    values.every((n) => Number.isFinite(n) && Number.isFinite(Math.fround(n)));
  if (
    !/^[A-Za-z0-9_.:-]{1,128}$/.test(row.name) ||
    !/^[A-Za-z0-9_.:-]{1,128}$/.test(row.body_name) ||
    bodies.has(row.body_name) ||
    bodies.size >= 512 ||
    !p ||
    !finite([p.x_m, p.y_m, p.z_m], 3) ||
    !finite(p.quaternion_xyzw, 4) ||
    Math.abs(Math.hypot(...p.quaternion_xyzw) - 1) > 1e-6 ||
    !finite(row.rgba, 4) ||
    row.rgba.some((n) => n < 0 || n > 1) ||
    !Array.isArray(row.vertices_m) ||
    row.vertices_m.length < 3 ||
    row.vertices_m.length > 8192 ||
    !row.vertices_m.every((v) => finite(v, 3)) ||
    !Array.isArray(row.triangles) ||
    row.triangles.length < 1 ||
    row.triangles.length > 16384 ||
    !row.triangles.every(
      (t) =>
        Array.isArray(t) &&
        t.length === 3 &&
        t.every(
          (i) => Number.isInteger(i) && i >= 0 && i < row.vertices_m.length,
        ),
    )
  )
    throw new Error("invalid native CAD mesh row");
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute(
    "position",
    new THREE.Float32BufferAttribute(row.vertices_m.flat(), 3),
  );
  geometry.setIndex(row.triangles.flat());
  geometry.computeVertexNormals();
  const material = new THREE.MeshStandardMaterial({
    color: new THREE.Color(...row.rgba.slice(0, 3)),
    opacity: row.rgba[3],
    roughness: 0.7,
    metalness: 0.15,
  });
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = row.name;
  mesh.position.set(p.x_m, p.y_m, p.z_m);
  mesh.quaternion.fromArray(p.quaternion_xyzw);
  mesh.userData = { nativeMeshName: row.name };
  const body = new THREE.Group();
  body.name = row.body_name;
  body.userData = { bodyName: row.body_name };
  body.add(mesh);
  root.add(body);
  bodies.set(row.body_name, body);
}
// GLTFExporter only needs this standard FileReader operation for its own binary
// buffer Blob. No files, URLs, browser globals or external resources are read.
globalThis.FileReader = class {
  async readAsDataURL(blob) {
    this.result = `data:application/octet-stream;base64,${Buffer.from(await blob.arrayBuffer()).toString("base64")}`;
    this.onloadend?.();
  }
};
const doc = await new GLTFExporter().parseAsync(scene, {
  binary: false,
  onlyVisible: false,
  trs: true,
});
if (
  doc.buffers?.length !== 1 ||
  !doc.buffers[0].uri.startsWith("data:application/octet-stream;base64,")
)
  throw new Error("unexpected GLTF exporter buffers");
const binary = Buffer.from(doc.buffers[0].uri.split(",")[1], "base64");
delete doc.buffers[0].uri;
doc.asset.extras = {
  schemaVersion: "engram.swarm-demo/mujoco-robot-visuals.v1",
  sourceModelSha256: data.source_model_sha256,
  sourceProfileSha256: data.source_profile_sha256,
  sourceStaticRecipeSha256: data.source_static_recipe_sha256,
  sourceVisualMetadataSha256: createHash("sha256").update(raw).digest("hex"),
  units: "m",
  bodyLocalUpAxis: "Z",
  curvedPrimitiveSegments: 32,
};
if (meshes.length)
  for (const [key, label] of Object.entries(cookingPins))
    doc.asset.extras[label] = data[key];
const json = Buffer.from(JSON.stringify(doc));
const jsonPadded = Buffer.concat([
  json,
  Buffer.alloc((4 - (json.length % 4)) % 4, 32),
]);
const binPadded = Buffer.concat([
  binary,
  Buffer.alloc((4 - (binary.length % 4)) % 4),
]);
const header = Buffer.alloc(20);
header.write("glTF");
header.writeUInt32LE(2, 4);
header.writeUInt32LE(28 + jsonPadded.length + binPadded.length, 8);
header.writeUInt32LE(jsonPadded.length, 12);
header.write("JSON", 16);
const binHeader = Buffer.alloc(8);
binHeader.writeUInt32LE(binPadded.length);
binHeader.write("BIN\0", 4);
const glb = Buffer.concat([header, jsonPadded, binHeader, binPadded]);
await writeFile(output, glb);
console.log(
  JSON.stringify({
    output,
    bodies: bodies.size,
    geometries: data.geometries.length,
    sha256: createHash("sha256").update(glb).digest("hex"),
    sourceModelSha256: data.source_model_sha256,
  }),
);
