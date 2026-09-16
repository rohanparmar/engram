import { bytesHex } from "./presentation.ts";

export type SceneAsset = {
  path: string;
  kind: string;
  sha256: string;
  size_bytes: number;
  rights: { status: string; redistribution_allowed: boolean };
};
export type ScenePackage = {
  schema_version: string;
  asset_schema_version: string;
  scene_id: string;
  source_kind: string;
  units: string;
  up_axis: string;
  assets: SceneAsset[];
  view_from_scene: {
    position_m: [number, number, number];
    quaternion_xyzw: [number, number, number, number];
  };
  work_zones: {
    id: string;
    center: {
      position_m: [number, number, number];
      quaternion_xyzw: [number, number, number, number];
    };
    half_extents_m: [number, number, number];
  }[];
};
export async function sha256(data: ArrayBuffer): Promise<string> {
  return Array.from(
    new Uint8Array(await crypto.subtle.digest("SHA-256", data)),
    (n) => n.toString(16).padStart(2, "0"),
  ).join("");
}
export function sceneAssetBase(sceneSha256: string): string {
  return `/v0/swarm/assets/${bytesHex(sceneSha256, 32)}/`;
}
async function readLocal(url: string, maximum: number): Promise<ArrayBuffer> {
  const response = await fetch(url, {
    credentials: "same-origin",
    redirect: "error",
    cache: "force-cache",
  });
  if (!response.ok || !response.body)
    throw new Error(`asset unavailable (${response.status})`);
  const reader = response.body.getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > maximum) throw new Error("asset size limit");
      chunks.push(value);
    }
  } finally {
    await reader.cancel();
  }
  const bytes = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.length;
  }
  return bytes.buffer;
}
export async function loadScenePackage(sceneSha256: string): Promise<{
  manifest: ScenePackage;
  read: (asset: SceneAsset) => Promise<ArrayBuffer>;
}> {
  const base = sceneAssetBase(sceneSha256);
  const data = await readLocal(`${base}scene-package.json`, 1048576);
  if ((await sha256(data)) !== bytesHex(sceneSha256, 32))
    throw new Error("scene manifest hash mismatch");
  const m = JSON.parse(
    new TextDecoder("utf-8", { fatal: true }).decode(data),
  ) as ScenePackage;
  if (
    m.schema_version !== "engram.swarm-demo/scene.v1" ||
    m.asset_schema_version !== "engram.swarm-demo/asset.v1" ||
    m.units !== "m" ||
    m.up_axis !== "Z" ||
    !["AUTHORED", "GENERATED", "MIXED_DECLARED"].includes(m.source_kind) ||
    !Array.isArray(m.assets) ||
    m.assets.length > 128
  )
    throw new Error("unsupported scene package");
  let total = 0;
  for (const a of m.assets) {
    if (
      typeof a.path !== "string" ||
      !a.path.split("/").every((p) => /^[A-Za-z0-9][A-Za-z0-9_.-]*$/.test(p)) ||
      !/^[0-9a-f]{64}$/.test(a.sha256) ||
      !Number.isSafeInteger(a.size_bytes) ||
      a.size_bytes < 0 ||
      a.size_bytes > 128 * 1024 ** 2 ||
      a.rights?.status !== "PERMITTED" ||
      a.rights?.redistribution_allowed !== true
    )
      throw new Error("invalid/unpermitted scene asset");
    total += a.size_bytes;
  }
  if (
    new Set(m.assets.map((a) => a.path.toLowerCase())).size !==
      m.assets.length ||
    total > 256 * 1024 ** 2
  )
    throw new Error("scene asset limit/conflict");
  const read = async (asset: SceneAsset) => {
    if (!m.assets.includes(asset)) throw new Error("unlisted scene asset");
    const bytes = await readLocal(base + asset.path, asset.size_bytes);
    if (
      bytes.byteLength !== asset.size_bytes ||
      (await sha256(bytes)) !== asset.sha256
    )
      throw new Error(`asset hash mismatch: ${asset.path}`);
    return bytes;
  };
  return { manifest: m, read };
}
