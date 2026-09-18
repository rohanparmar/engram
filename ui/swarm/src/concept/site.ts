import * as THREE from "three";
import { RGBELoader } from "three/addons/loaders/RGBELoader.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { box } from "./robots.ts";

const material = (color: number, roughness = 0.8) =>
  new THREE.MeshStandardMaterial({ color, roughness });

/** A dressed local staging yard; replaced visually when a user imports a world. */
export async function buildIndustrialSite(
  floor: THREE.Group,
  barrier: THREE.Group,
  renderer: THREE.WebGLRenderer,
): Promise<THREE.Texture> {
  const concrete = material(0x96988e);
  box(floor, [100, 0.2, 100], [0, -0.1, 0], concrete);
  const chalk = material(0xddd7c7),
    orange = material(0xce692e),
    graphite = material(0x3e4444);
  // Painted site boundaries, parking bays and pedestrian route.
  for (const x of [-12.2, 12.2])
    box(floor, [0.09, 0.004, 28], [x, 0.003, 1], chalk);
  for (const z of [-11, 13])
    box(floor, [24.4, 0.004, 0.09], [0, 0.003, z], chalk);
  for (const x of [-6.1, 6.1])
    for (let z = -8; z < 12; z += 1.5)
      box(floor, [0.055, 0.004, 0.75], [x, 0.004, z], chalk);
  for (const x of [-10, -8, 8, 10]) {
    for (const z of [-5.8, -3.8])
      box(floor, [1.6, 0.004, 0.05], [x, 0.004, z], chalk);
    box(floor, [0.05, 0.004, 2], [x - 0.8, 0.004, -4.8], chalk);
  }
  // Expansion joints stay coplanar with the continuous concrete apron.
  const joint = material(0x909487);
  for (let x = -40; x <= 40; x += 5)
    box(floor, [0.012, 0.001, 90], [x, 0.001, 0], joint);
  for (let z = -40; z <= 40; z += 5)
    box(floor, [90, 0.001, 0.012], [0, 0.001, z], joint);
  // A practical industrial backdrop, away from the work envelope.
  box(floor, [42, 7, 10], [0, 3.5, -22], material(0xc7c3b8));
  box(floor, [42, 0.25, 10.5], [0, 7.06, -22], graphite);
  for (let x = -20; x <= 20; x += 1.2)
    box(floor, [0.065, 6.8, 0.045], [x, 3.5, -16.97], material(0xb1afa7));
  for (const x of [-12, 0, 12]) {
    box(floor, [6, 4.8, 0.08], [x, 2.4, -16.9], graphite);
    for (let y = 0.25; y < 4.8; y += 0.35)
      box(floor, [5.9, 0.025, 0.03], [x, y, -16.84], material(0x677071));
    box(floor, [6.4, 0.2, 0.22], [x, 4.95, -16.75], orange);
    for (const side of [-3.25, 3.25])
      box(floor, [0.2, 1.05, 0.2], [x + side, 0.525, -16.3], orange);
  }
  // Containers and pallet stacks establish scale without crowding the action.
  for (const [x, z, color] of [
    [19, -9, 0x566763],
    [-20, -10, 0x737a7b],
  ] as const) {
    box(floor, [2.5, 2.5, 6], [x, 1.25, z], material(color));
    for (let i = -2.8; i < 3; i += 0.25)
      for (const side of [-1, 1])
        box(
          floor,
          [0.045, 2.35, 0.055],
          [x + side * 1.27, 1.25, z + i],
          material(color),
        );
    box(floor, [2.6, 0.08, 6.1], [x, 2.53, z], graphite);
  }
  const wood = material(0x9c7b52);
  for (const [x, z] of [
    [-16, 5],
    [16, 6],
    [17, 3],
  ])
    for (let level = 0; level < 4; level++) {
      for (const dx of [-0.48, 0, 0.48])
        box(floor, [0.1, 0.12, 0.95], [x + dx, 0.06 + level * 0.16, z], wood);
      for (let dz = -0.44; dz <= 0.44; dz += 0.22)
        box(floor, [1.2, 0.04, 0.16], [x, 0.14 + level * 0.16, z + dz], wood);
    }
  // Charging posts sit behind their wheel parking spaces.
  for (const x of [8, 10]) {
    box(floor, [0.42, 1.05, 0.22], [x, 0.525, -5.95], graphite);
    box(floor, [0.25, 0.2, 0.015], [x, 0.82, -5.83], material(0x85a19c));
  }
  const loader = new THREE.TextureLoader();
  const [diffuse, normal, arm, hdr, block] = await Promise.all([
    loader.loadAsync("/assets/concept/site/concrete_floor_diff_1k.jpg"),
    loader.loadAsync("/assets/concept/site/concrete_floor_nor_gl_1k.jpg"),
    loader.loadAsync("/assets/concept/site/concrete_floor_arm_1k.jpg"),
    new RGBELoader().loadAsync(
      "/assets/concept/site/overcast_industrial_courtyard_1k.hdr",
    ),
    new GLTFLoader().loadAsync(
      "/assets/concept/site/concrete_road_barrier/concrete_road_barrier_1k.gltf",
    ),
  ]);
  for (const texture of [diffuse, normal, arm]) {
    texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
    texture.repeat.set(24, 24);
    texture.anisotropy = renderer.capabilities.getMaxAnisotropy();
  }
  diffuse.colorSpace = THREE.SRGBColorSpace;
  diffuse.dispose();
  concrete.normalMap = normal;
  concrete.normalScale.set(0.35, 0.35);
  concrete.roughnessMap = arm;
  concrete.metalnessMap = arm;
  concrete.needsUpdate = true;
  block.scene.traverse((object) => {
    if (object instanceof THREE.Mesh) {
      object.castShadow = true;
      object.receiveShadow = true;
    }
  });
  const bounds = new THREE.Box3().setFromObject(block.scene);
  block.scene.position.y = -bounds.min.y;
  barrier.add(block.scene);
  barrier.position.set(-6.7, 0, 1.6);
  barrier.rotation.y = -0.4;
  barrier.visible = false;
  const pmrem = new THREE.PMREMGenerator(renderer);
  const environment = pmrem.fromEquirectangular(hdr).texture;
  hdr.dispose();
  pmrem.dispose();
  return environment;
}

/** Add legible photovoltaic cells while keeping the canonical CAD geometry. */
export function styleCadComponent(object: THREE.Object3D, name: string): void {
  object.traverse((child) => {
    if (!(child instanceof THREE.Mesh)) return;
    if (name.endsWith(".panel")) {
      const canvas = document.createElement("canvas");
      canvas.width = 768;
      canvas.height = 512;
      const ctx = canvas.getContext("2d")!;
      ctx.fillStyle = "#929f9e";
      ctx.fillRect(0, 0, 768, 512);
      for (let x = 0; x < 12; x++)
        for (let y = 0; y < 8; y++) {
          const left = 10 + x * 62.3,
            top = 10 + y * 61.5;
          ctx.fillStyle = (x + y) % 3 === 0 ? "#182c43" : "#21384f";
          ctx.fillRect(left, top, 59, 58);
          ctx.strokeStyle = "#708395";
          ctx.lineWidth = 0.55;
          for (let i = 1; i < 8; i++) {
            ctx.beginPath();
            ctx.moveTo(left, top + i * 7);
            ctx.lineTo(left + 59, top + i * 7);
            ctx.stroke();
          }
          ctx.fillStyle = "#8f9eaa";
          ctx.fillRect(left + 19, top, 0.8, 58);
          ctx.fillRect(left + 39, top, 0.8, 58);
        }
      const texture = new THREE.CanvasTexture(canvas);
      texture.colorSpace = THREE.SRGBColorSpace;
      // CAD buffers may not have UVs. Map their two broadest local axes.
      const geometry = child.geometry.clone();
      geometry.computeBoundingBox();
      const size = geometry.boundingBox!.getSize(new THREE.Vector3());
      const axes = [0, 1, 2].sort(
        (a, b) => size.getComponent(b) - size.getComponent(a),
      );
      const pos = geometry.getAttribute("position");
      const uv = new Float32Array(pos.count * 2);
      for (let i = 0; i < pos.count; i++)
        for (let n = 0; n < 2; n++) {
          const a = axes[n];
          uv[i * 2 + n] =
            (pos.getComponent(i, a) -
              geometry.boundingBox!.min.getComponent(a)) /
            size.getComponent(a);
        }
      geometry.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
      child.geometry = geometry;
      child.material = new THREE.MeshStandardMaterial({
        map: texture,
        color: 0xffffff,
        metalness: 0.35,
        roughness: 0.3,
      });
    } else
      child.material = new THREE.MeshStandardMaterial({
        color: name.includes("tray") ? 0x555f61 : 0x9da5a4,
        metalness: 0.52,
        roughness: 0.42,
      });
    child.castShadow = child.receiveShadow = true;
  });
}
