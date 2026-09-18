/** Convert the pinned, locally downloaded A300 visual meshes; no dynamics. */
import { createServer } from "node:http";
import { readFile, writeFile, mkdir, realpath } from "node:fs/promises";
import { resolve, extname, sep } from "node:path";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    source: { type: "string" },
    output: { type: "string" },
    playwright: { type: "string" },
  },
});
if (!values.source || !values.output || !values.playwright)
  throw new Error(
    "Required: --source SOURCE_DIRECTORY --output OUTPUT_DIRECTORY --playwright PATH_TO_INDEX_MJS",
  );
const source = resolve(values.source),
  output = resolve(values.output);
const three = await realpath(
  new URL("../../../ui/swarm/node_modules/three/", import.meta.url),
);
const manifest = JSON.parse(
  await readFile(resolve(source, "source-manifest.json"), "utf8"),
);
if (manifest.revision !== "726d7fba367f18e53899d3ac03f0b276380ae847")
  throw new Error("Unexpected source revision");
for (const f of manifest.files) {
  const path = resolve(source, f.path);
  if (!path.startsWith(source + sep)) throw new Error("Unsafe source path");
  const bytes = await readFile(path);
  if (
    bytes.length !== f.size ||
    createHash("sha256").update(bytes).digest("hex") !== f.sha256
  )
    throw new Error(`Source hash mismatch: ${f.path}`);
}
const server = createServer(async (req, res) => {
  try {
    if (req.url === "/") {
      res.setHeader("Content-Type", "text/html");
      res.end(
        '<script type="importmap">{"imports":{"three":"/three/build/three.module.js","three/addons/":"/three/examples/jsm/"}}</script>',
      );
      return;
    }
    const root = req.url.startsWith("/three/") ? three : source;
    const path = resolve(
      root,
      decodeURIComponent(req.url.replace(/^\/(three|source)\//, "")),
    );
    if (!path.startsWith(root + sep)) throw new Error("Unsafe path");
    res.setHeader(
      "Content-Type",
      extname(path) === ".js" ? "text/javascript" : "application/octet-stream",
    );
    res.end(await readFile(path));
  } catch {
    res.statusCode = 404;
    res.end();
  }
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const { chromium } = await import(resolve(values.playwright));
const browser = await chromium.launch({ channel: "chrome", headless: true });
try {
  const page = await browser.newPage({
    viewport: { width: 1600, height: 1000 },
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/`);
  const result = await page.evaluate(async () => {
    const T = await import("three");
    const { ColladaLoader } =
      await import("three/addons/loaders/ColladaLoader.js");
    const { STLLoader } = await import("three/addons/loaders/STLLoader.js");
    const { GLTFExporter } =
      await import("three/addons/exporters/GLTFExporter.js");
    const { mergeVertices } =
      await import("three/addons/utils/BufferGeometryUtils.js");
    const prefix = "/source/clearpath_platform_description/meshes/a300/";
    const root = new T.Group();
    root.name = "husky-a300-native-visual";
    const sourceFrame = new T.Group();
    root.add(sourceFrame);
    const rubber = new T.MeshStandardMaterial({
      name: "rubber",
      color: 0x22272b,
      roughness: 0.92,
    });
    const graphite = new T.MeshStandardMaterial({
      name: "graphite",
      color: 0x343b3e,
      metalness: 0.55,
      roughness: 0.45,
    });
    async function dae(path, parent, position = [0, 0, 0], yaw = 0, paint) {
      const text = await (await fetch(prefix + path)).text();
      const group = new ColladaLoader().parse(text, prefix).scene;
      // ColladaLoader adds a Z-up conversion; the complete assembly converts once below.
      group.rotation.set(0, 0, yaw);
      group.position.fromArray(position);
      parent.add(group);
      group.traverse((o) => {
        if (!o.isMesh) return;
        const mats = Array.isArray(o.material) ? o.material : [o.material];
        const converted = mats.map(
          (m) =>
            new T.MeshStandardMaterial({
              name: paint === undefined ? m.name : "engram-enamel",
              color: paint ?? m.color,
              roughness: 0.48,
              metalness: 0.35,
            }),
        );
        o.material = Array.isArray(o.material) ? converted : converted[0];
      });
    }
    const stlCache = new Map();
    async function stl(path, parent, position, yaw = 0, material = graphite) {
      if (!stlCache.has(path)) {
        const data = await (await fetch(prefix + path)).arrayBuffer();
        stlCache.set(path, mergeVertices(new STLLoader().parse(data)));
      }
      const mesh = new T.Mesh(stlCache.get(path), material);
      mesh.position.fromArray(position);
      mesh.rotation.z = yaw;
      parent.add(mesh);
      return mesh;
    }
    await dae("chassis.dae", sourceFrame);
    // These meshes already include their fixed URDF mounting offsets.
    await dae("attachments/top_plate.dae", sourceFrame, [0, 0, 0], 0, 0xe7e5dc);
    await dae("attachments/bumper.dae", sourceFrame);
    await dae("attachments/bumper.dae", sourceFrame, [0, 0, 0], Math.PI);
    const wheelPivots = [];
    for (const side of ["left", "right"]) {
      const sign = side === "left" ? 1 : -1;
      const yaw = side === "right" ? Math.PI : 0;
      const suspensionY = sign * (0.192 + 0.0159);
      await stl(
        "drivetrain/suspension_spacer.stl",
        sourceFrame,
        [0, sign * 0.192, 0.03763],
        yaw,
      );
      await stl(
        "drivetrain/suspension_beam.stl",
        sourceFrame,
        [0, suspensionY, 0.03763],
        yaw,
      );
      for (const [end, x] of [
        ["front", 0.256],
        ["rear", -0.256],
      ]) {
        const motorY = suspensionY + 0.0095;
        await stl(
          "drivetrain/motor.stl",
          sourceFrame,
          [x, motorY, 0.02913],
          side === "left" ? Math.PI : 0,
        );
        const pivot = new T.Group();
        pivot.name = `${end}_${side}_wheel`;
        pivot.position.set(x, motorY + sign * 0.0655, 0.02913);
        sourceFrame.add(pivot);
        await stl(
          `drivetrain/wheels/outdoor_${side}.stl`,
          pivot,
          [0, 0, 0],
          yaw,
          rubber,
        );
        wheelPivots.push(pivot);
      }
    }
    // Metric source X-forward/Z-up -> film Z-forward/Y-up. No nonuniform scaling.
    sourceFrame.rotation.set(-Math.PI / 2, 0, 0);
    sourceFrame.quaternion.premultiply(
      new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), -Math.PI / 2),
    );
    root.updateMatrixWorld(true);
    const nativeBounds = new T.Box3().setFromObject(root);
    sourceFrame.position.y -= nativeBounds.min.y;
    root.updateMatrixWorld(true);
    // Bake the fixed source transform, retaining independent X-axis wheel pivots.
    const baked = new T.Group();
    baked.name = root.name;
    const wheels = new Map(wheelPivots.map((p) => [p, new T.Group()]));
    for (const [p, g] of wheels) {
      g.name = p.name;
      p.getWorldPosition(g.position);
      baked.add(g);
    }
    const bakedGeometries = new Map();
    root.traverse((o) => {
      if (!o.isMesh) return;
      const rotationScale = o.matrixWorld.clone();
      rotationScale.setPosition(0, 0, 0);
      const geometryKey =
        o.geometry.uuid +
        ":" +
        rotationScale.elements.map((v) => v.toFixed(8)).join(",");
      if (!bakedGeometries.has(geometryKey)) {
        const geometry = o.geometry.clone().applyMatrix4(rotationScale);
        // Sub-micrometer vertex rounding reduces transport size without decimation.
        for (const name of ["position", "normal"]) {
          const attribute = geometry.attributes[name];
          const precision = name === "position" ? 1e6 : 1e5;
          if (attribute)
            for (let i = 0; i < attribute.array.length; i++)
              attribute.array[i] =
                Math.round(attribute.array[i] * precision) / precision;
        }
        geometry.computeBoundingBox();
        bakedGeometries.set(geometryKey, geometry);
      }
      const mesh = new T.Mesh(bakedGeometries.get(geometryKey), o.material);
      o.getWorldPosition(mesh.position);
      const parent = wheels.get(o.parent);
      if (parent) mesh.position.sub(parent.position);
      mesh.name = o.name;
      mesh.castShadow = mesh.receiveShadow = true;
      (parent ?? baked).add(mesh);
    });
    const bounds = new T.Box3().setFromObject(baked);
    const wheelData = [...wheels.values()].map((p) => ({
      name: p.name,
      position: p.position.toArray(),
      axis: [1, 0, 0],
    }));
    let triangles = 0;
    baked.traverse((o) => {
      if (o.isMesh)
        triangles +=
          (o.geometry.index?.count ?? o.geometry.attributes.position.count) / 3;
    });
    const info = {
      units: "meters",
      axes: "Y-up, +Z-forward, wheel roll about local X",
      wheelRadius: 0.1651,
      visualTireRadius: 0.168,
      wheelPivots: wheelData,
      bounds: { min: bounds.min.toArray(), max: bounds.max.toArray() },
      triangles,
      positionPrecisionMeters: 1e-6,
      normalPrecision: 1e-5,
      sourceRevision: "726d7fba367f18e53899d3ac03f0b276380ae847",
      provenance:
        "Manufacturer visual geometry; authored presentation materials. No contact dynamics, controller or payload qualification.",
    };
    baked.userData = info;
    const binary = await new GLTFExporter().parseAsync(baked, { binary: true });
    const encoded = await new Promise((resolve) => {
      const f = new FileReader();
      f.onload = () => resolve(f.result.split(",")[1]);
      f.readAsDataURL(new Blob([binary]));
    });
    // A local render verifies that the converted geometry is visible and assembled.
    const scene = new T.Scene();
    scene.background = new T.Color(0xc4c4bb);
    scene.add(baked, new T.HemisphereLight(0xe9f0ff, 0x555146, 3));
    const key = new T.DirectionalLight(0xffffff, 5);
    key.position.set(-3, 5, 4);
    scene.add(key);
    const floor = new T.Mesh(
      new T.PlaneGeometry(8, 8),
      new T.MeshStandardMaterial({ color: 0x787974, roughness: 0.9 }),
    );
    floor.rotation.x = -Math.PI / 2;
    floor.position.y = -0.001;
    scene.add(floor);
    const camera = new T.PerspectiveCamera(35, 1.6, 0.01, 100);
    camera.position.set(1.5, 1.1, 1.8);
    camera.lookAt(0, 0.23, 0);
    const renderer = new T.WebGLRenderer({ antialias: true });
    renderer.setSize(1600, 1000);
    renderer.setPixelRatio(1);
    renderer.outputColorSpace = T.SRGBColorSpace;
    renderer.toneMapping = T.ACESFilmicToneMapping;
    renderer.render(scene, camera);
    document.body.style.margin = "0";
    document.body.append(renderer.domElement);
    return { encoded, info };
  });
  await mkdir(output, { recursive: true });
  const binary = Buffer.from(result.encoded, "base64"),
    compressed = gzipSync(binary, { level: 9 });
  result.info.encodedBytes = binary.length;
  result.info.compressedBytes = compressed.length;
  result.info.encodedSha256 = createHash("sha256").update(binary).digest("hex");
  result.info.compressedSha256 = createHash("sha256")
    .update(compressed)
    .digest("hex");
  await writeFile(resolve(output, "husky-a300.glb.gz"), compressed);
  await writeFile(
    resolve(output, "husky-a300-manifest.json"),
    JSON.stringify({ ...result.info, sources: manifest }, null, 2) + "\n",
  );
  await writeFile(
    resolve(output, "husky-a300-LICENSE.txt"),
    await readFile(resolve(source, "LICENSE")),
  );
  await page.screenshot({ path: resolve(output, "husky-a300-preview.png") });
  console.log(JSON.stringify(result.info, null, 2));
} finally {
  await browser.close();
  await new Promise((r) => server.close(r));
}
