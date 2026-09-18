import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { validateLocalGlb } from "../concept/local-glb.ts";

type Asset = { url: string; sha256: string; bytes: number };
export type FactoryWorldAssetManifest = {
  schema: "engram.factory-world-asset.v1";
  worldId: string;
  coordinates: "exported-opengl-ground-aligned";
  registration: { scale: number; position: [number, number, number] };
  collider: Asset;
  splats: Asset;
  disclosure: string;
};

/** Read a local, content-bound world without allowing nested remote resources. */
export async function readFactoryWorldAsset(input: string, base: string) {
  const origin = new URL(base).origin;
  const local = (path: string, relative: string) => {
    const url = new URL(path, relative);
    if (
      !/^https?:$/.test(url.protocol) ||
      url.origin !== origin ||
      url.username ||
      url.password
    )
      throw new Error("World assets must use same-origin HTTP URLs");
    return url.href;
  };
  const url = local(input, base);
  const response = await fetch(url, { redirect: "error" });
  if (!response.ok) throw new Error(`World manifest HTTP ${response.status}`);
  const manifest = (await response.json()) as FactoryWorldAssetManifest;
  const { registration } = manifest;
  if (
    manifest.schema !== "engram.factory-world-asset.v1" ||
    !/^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(manifest.worldId) ||
    manifest.coordinates !== "exported-opengl-ground-aligned" ||
    typeof manifest.disclosure !== "string" ||
    !manifest.disclosure.trim() ||
    !registration ||
    !Number.isFinite(registration.scale) ||
    registration.scale <= 0 ||
    registration.scale > 100 ||
    !Array.isArray(registration.position) ||
    registration.position.length !== 3 ||
    !registration.position.every(Number.isFinite)
  )
    throw new Error("Invalid factory world manifest or registration");
  const assets = [manifest.collider, manifest.splats].map((asset, i) => {
    if (
      !asset ||
      typeof asset.url !== "string" ||
      !/^[a-f0-9]{64}$/.test(asset.sha256) ||
      !Number.isInteger(asset.bytes) ||
      asset.bytes <= 0 ||
      asset.bytes > (i ? 512 : 256) * 1024 ** 2
    )
      throw new Error("Invalid world asset descriptor");
    return { ...asset, url: local(asset.url, url) };
  });
  const buffers = await Promise.all(
    assets.map(async (asset) => {
      const response = await fetch(asset.url, { redirect: "error" });
      if (!response.ok) throw new Error(`World asset HTTP ${response.status}`);
      const bytes = await response.arrayBuffer();
      const sha256 = Array.from(
        new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
        (b) => b.toString(16).padStart(2, "0"),
      ).join("");
      if (bytes.byteLength !== asset.bytes || sha256 !== asset.sha256)
        throw new Error("World asset size or SHA-256 mismatch");
      return bytes;
    }),
  );
  validateLocalGlb(buffers[0]);
  const collider = (await new GLTFLoader().parseAsync(buffers[0], "")).scene;
  const frame = new THREE.Group();
  frame.name = "world-labs-generated-landscape";
  frame.scale.setScalar(registration.scale);
  frame.position.fromArray(registration.position);
  frame.add(collider);
  frame.updateMatrixWorld(true);
  return { manifest, frame, collider, splatBytes: buffers[1] };
}

/** Splat appearance is deliberately separate from the collider used by sensors. */
export async function loadFactoryWorldAsset(
  input: string,
  base: string,
  renderer: THREE.WebGLRenderer,
) {
  const asset = await readFactoryWorldAsset(input, base);
  const {
    SparkRenderer,
    SplatMesh,
    SplatEdit,
    SplatEditSdf,
    SplatEditSdfType,
  } = await import("@sparkjsdev/spark");
  const spark = new SparkRenderer({
    renderer,
    enableLod: false,
    autoUpdate: false,
  });
  const splat = new SplatMesh({
    fileBytes: asset.splatBytes,
    fileName: "world.spz",
    nonLod: true,
    enableLod: false,
  });
  await splat.initialized;
  splat.name = "world-labs-splat-appearance";
  splat.userData.sensorIgnore = true;
  const crop = new SplatEdit({ name: "authored-sky-crop" });
  const sky = new SplatEditSdf({ type: SplatEditSdfType.BOX, opacity: 0 });
  sky.scale.set(1000, 482, 1000);
  sky.position.set(0, 500, 0);
  crop.add(sky);
  splat.add(crop);
  asset.frame.add(splat);
  asset.collider.traverse((object) => {
    if (!(object instanceof THREE.Mesh)) return;
    object.name = `world-labs-collider-${object.name}`;
    object.material = new THREE.MeshBasicMaterial({
      colorWrite: false,
      depthWrite: false,
      side: THREE.DoubleSide,
    });
  });
  return {
    ...asset,
    spark,
    splat,
    evidence: {
      manifest: asset.manifest,
      poseSource: "authored landscape fit, not estimated localization",
      sensingGeometry:
        "embedded GLB geometry beneath unchanged constructed pad",
      appearance:
        "SPZ Gaussian splats; appearance excluded from sensor sampling",
      renderCrop: {
        sourceYAbove: 18,
        reason:
          "Remove high Gaussian sky layer above the 15.989-high collider; existing authored sky remains.",
      },
    },
  };
}
