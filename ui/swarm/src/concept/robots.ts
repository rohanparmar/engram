import * as THREE from "three";

const metal = new THREE.MeshStandardMaterial({
  color: 0x465660,
  metalness: 0.72,
  roughness: 0.38,
});
const dark = new THREE.MeshStandardMaterial({
  color: 0x192329,
  metalness: 0.3,
  roughness: 0.64,
});
const tire = new THREE.MeshStandardMaterial({
  color: 0x11191e,
  roughness: 0.9,
});
export const colors: Record<string, number> = {
  C1: 0x75d8bf,
  C2: 0x72bada,
  A1: 0xf4c978,
  L1: 0xe69c6e,
  I1: 0xc6a4e9,
  S1: 0x7ea0ff,
  C3: 0x627078,
};

export function box(
  parent: THREE.Object3D,
  size: number[],
  position: number[],
  material: THREE.Material,
): THREE.Mesh {
  const mesh = new THREE.Mesh(
    new THREE.BoxGeometry(size[0], size[1], size[2]),
    material,
  );
  mesh.position.set(position[0], position[1], position[2]);
  mesh.castShadow = mesh.receiveShadow = true;
  parent.add(mesh);
  return mesh;
}

export function label(
  text: string,
  color = "#d2e1e6",
  width = 2.4,
): THREE.Sprite {
  const canvas = document.createElement("canvas");
  canvas.width = 512;
  canvas.height = 96;
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = "rgba(10,20,27,.9)";
  ctx.beginPath();
  ctx.roundRect(4, 4, 504, 88, 14);
  ctx.fill();
  ctx.font = "500 38px ui-monospace, monospace";
  ctx.fillStyle = color;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(text, 256, 49);
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  const sprite = new THREE.Sprite(
    new THREE.SpriteMaterial({
      map: texture,
      transparent: true,
      depthTest: false,
    }),
  );
  sprite.scale.set(width, (width * 96) / 512, 1);
  sprite.renderOrder = 10;
  return sprite;
}

export class Robot {
  readonly root = new THREE.Group();
  readonly tool = new THREE.Group();
  readonly arm: THREE.Mesh[] = [];
  readonly wheels: THREE.Mesh[] = [];
  readonly ring: THREE.Mesh;
  readonly text: THREE.Sprite;
  constructor(readonly id: string) {
    const paint = new THREE.MeshStandardMaterial({
      color: colors[id],
      metalness: 0.38,
      roughness: 0.4,
    });
    const glow = new THREE.MeshStandardMaterial({
      color: colors[id],
      emissive: colors[id],
      emissiveIntensity: 0.5,
    });
    const courier = id.startsWith("C");
    const width = courier ? 0.64 : 0.72;
    const length = courier ? 0.96 : 0.84;
    box(this.root, [width, 0.24, length], [0, 0.28, 0], dark);
    box(this.root, [width - 0.07, 0.13, length - 0.08], [0, 0.46, 0], paint);
    box(this.root, [width + 0.035, 0.08, 0.07], [0, 0.28, length / 2], metal);
    for (const x of [-width / 2, width / 2])
      for (const z of [-length * 0.31, length * 0.31]) {
        const wheel = new THREE.Mesh(
          new THREE.CylinderGeometry(0.19, 0.19, 0.13, 20),
          tire,
        );
        wheel.rotation.z = Math.PI / 2;
        wheel.position.set(x, 0.2, z);
        wheel.castShadow = true;
        this.root.add(wheel);
        this.wheels.push(wheel);
        const hub = new THREE.Mesh(
          new THREE.CylinderGeometry(0.075, 0.075, 0.145, 16),
          metal,
        );
        hub.rotation.z = Math.PI / 2;
        hub.position.copy(wheel.position);
        this.root.add(hub);
      }
    for (const x of [-0.21, 0.21])
      box(this.root, [0.08, 0.045, 0.035], [x, 0.43, length / 2], glow);
    if (courier) {
      for (const x of [-0.24, 0.24]) {
        box(this.root, [0.06, 0.82, 0.08], [x, 0.91, -0.29], metal);
        box(this.tool, [0.07, 0.045, 0.76], [x, 0, 0.2], metal);
      }
      box(this.root, [0.54, 0.08, 0.09], [0, 1.33, -0.29], paint);
      box(this.tool, [0.56, 0.09, 0.08], [0, 0, -0.16], metal);
      this.tool.position.y = 0.65;
      this.root.add(this.tool);
    } else if (id === "I1") {
      box(this.root, [0.1, 0.76, 0.1], [0, 0.93, 0], metal);
      box(this.tool, [0.4, 0.18, 0.2], [0, 0, 0], paint);
      box(this.tool, [0.3, 0.045, 0.03], [0, 0, 0.11], glow);
      this.tool.position.y = 1.35;
      this.root.add(this.tool);
    } else {
      box(this.root, [0.35, 0.17, 0.35], [0, 0.6, 0], metal);
      for (let i = 0; i < 2; i++) {
        const segment = new THREE.Mesh(
          new THREE.CylinderGeometry(0.075, 0.09, 1, 14),
          i ? paint : metal,
        );
        segment.castShadow = true;
        this.root.add(segment);
        this.arm.push(segment);
      }
      box(this.tool, [0.2, 0.09, 0.16], [0, 0, 0], dark);
      for (const x of [-0.12, 0.12])
        box(this.tool, [0.045, 0.18, 0.12], [x, -0.06, 0], metal);
      this.root.add(this.tool);
      this.aim(new THREE.Vector3(0, 1.2, 0.5));
    }
    this.ring = new THREE.Mesh(
      new THREE.RingGeometry(0.61, 0.64, 48),
      new THREE.MeshBasicMaterial({
        color: colors[id],
        transparent: true,
        opacity: 0.55,
        side: THREE.DoubleSide,
      }),
    );
    this.ring.rotation.x = -Math.PI / 2;
    this.ring.position.y = 0.018;
    this.root.add(this.ring);
    this.text = label(id, new THREE.Color(colors[id]).getStyle(), 0.85);
    this.text.position.y = 1.75;
    this.root.add(this.text);
  }
  aim(local: THREE.Vector3): void {
    if (!this.arm.length) return;
    const shoulder = new THREE.Vector3(0, 0.68, 0);
    const elbow = new THREE.Vector3(
      local.x * 0.3,
      Math.max(1.35, local.y + 0.3),
      local.z * 0.25,
    );
    for (const [i, from, to] of [
      [0, shoulder, elbow],
      [1, elbow, local],
    ] as const) {
      const delta = new THREE.Vector3().subVectors(to, from);
      this.arm[i].position.copy(from).add(to).multiplyScalar(0.5);
      this.arm[i].scale.y = delta.length();
      this.arm[i].quaternion.setFromUnitVectors(
        new THREE.Vector3(0, 1, 0),
        delta.normalize(),
      );
    }
    this.tool.position.copy(local);
  }
  move(position: THREE.Vector3, yaw: number, time: number): void {
    this.root.position.copy(position);
    this.root.rotation.y = yaw;
    this.wheels.forEach((wheel) => {
      wheel.rotation.x = -time * 3;
    });
  }
}
