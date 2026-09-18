import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";
import { loadRobotRig, type RobotRig } from "./model-rigs.ts";
import { loadIndustrialBase } from "./industrial-base.ts";
import { MechanicalLift } from "./mechanical-lift.ts";
import { loadIndustrialCarrier } from "./industrial-carrier.ts";

const metal = new THREE.MeshStandardMaterial({
  color: 0x697178,
  metalness: 0.72,
  roughness: 0.38,
});
const dark = new THREE.MeshStandardMaterial({
  color: 0x23282a,
  metalness: 0.3,
  roughness: 0.64,
});
const tire = new THREE.MeshStandardMaterial({
  color: 0x11191e,
  roughness: 0.9,
});
export const colors: Record<string, number> = {
  C1: 0xdc662c,
  C2: 0x416875,
  A1: 0xdc662c,
  L1: 0x416875,
  I1: 0x546355,
  S1: 0x64747a,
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

/** Authored concept hardware. Models preserve fixed link lengths; no physical control. */
export class Robot {
  readonly root = new THREE.Group();
  readonly tool = new THREE.Group();
  readonly wheels: THREE.Object3D[] = [];
  readonly ring: THREE.Mesh;
  readonly text: THREE.Sprite;
  readonly initialized: Promise<void>;
  private rig?: RobotRig;
  private readonly pedestal = new THREE.Group();
  private readonly lift = new THREE.Group();
  private readonly mechanism?: MechanicalLift;
  private carrier?: Awaited<ReturnType<typeof loadIndustrialCarrier>>;
  private pendingAim = new THREE.Vector3(0, 1.1, 0.55);
  constructor(
    readonly id: string,
    variant:
      | "default"
      | "industrial-base"
      | "mechanical-lift"
      | "industrial-carrier" = "default",
  ) {
    const industrialBase = variant === "industrial-base";
    const mechanicalLift = variant === "mechanical-lift";
    const industrialCarrier = variant === "industrial-carrier";
    let baseParts: THREE.Object3D[] = [];
    const courier = id.startsWith("C");
    if (industrialCarrier && !courier)
      throw new Error("Industrial carrier requires a carrier identity");
    if (mechanicalLift && (industrialBase || courier || id === "I1"))
      throw new Error("Mechanical lift requires a dedicated arm robot chassis");
    const paint = new THREE.MeshStandardMaterial({
      color: 0xeb692b,
      metalness: 0.18,
      roughness: 0.42,
    });
    const enamel = new THREE.MeshStandardMaterial({
      color: 0xe7e5dc,
      metalness: 0.2,
      roughness: 0.38,
    });
    if (id !== "I1" && !industrialCarrier) {
      if (!mechanicalLift) {
        const width = courier ? 0.76 : 0.88;
        const length = courier ? 1.18 : 1.0;
        const shell = new THREE.Mesh(
          new RoundedBoxGeometry(width, 0.28, length, 3, 0.06),
          enamel,
        );
        shell.position.y = 0.34;
        shell.castShadow = true;
        shell.receiveShadow = true;
        this.root.add(shell);
        box(this.root, [width + 0.04, 0.09, length + 0.04], [0, 0.22, 0], dark);
        box(
          this.root,
          [width - 0.1, 0.055, length - 0.1],
          [0, 0.505, 0],
          paint,
        );
        for (const x of [-width / 2, width / 2])
          for (const z of [-length * 0.31, length * 0.31]) {
            const wheel = new THREE.Mesh(
              new THREE.CylinderGeometry(0.18, 0.18, 0.12, 32),
              tire,
            );
            wheel.geometry.rotateZ(Math.PI / 2);
            wheel.position.set(x, 0.18, z);
            wheel.castShadow = true;
            this.root.add(wheel);
            this.wheels.push(wheel);
            const hub = new THREE.Mesh(
              new THREE.CylinderGeometry(0.085, 0.085, 0.125, 24),
              metal,
            );
            hub.geometry.rotateZ(Math.PI / 2);
            wheel.add(hub);
            for (let i = 0; i < 6; i++) {
              const spoke = box(wheel, [0.13, 0.018, 0.14], [0, 0, 0], metal);
              spoke.rotation.x = (i * Math.PI) / 3;
            }
          }
        // Recessed lidar, bumper sensors, ventilation and identification plate.
        const sensor = new THREE.Mesh(
          new THREE.CylinderGeometry(0.09, 0.09, 0.07, 24),
          dark,
        );
        sensor.position.set(0, 0.565, length * 0.3);
        this.root.add(sensor);
        for (const x of [-0.25, 0.25])
          box(
            this.root,
            [0.09, 0.025, 0.018],
            [x, 0.36, length / 2 + 0.011],
            new THREE.MeshStandardMaterial({
              color: 0xffdc83,
              emissive: 0xffbc61,
              emissiveIntensity: 0.6,
            }),
          );
        for (let i = 0; i < 6; i++)
          box(
            this.root,
            [0.012, 0.065, 0.18],
            [-0.18 + i * 0.072, 0.405, -length / 2 - 0.002],
            dark,
          );

        baseParts = [...this.root.children];
      }
      if (courier) {
        for (const x of [-0.25, 0.25]) {
          box(this.root, [0.055, 1.05, 0.075], [x, 0.91, -0.43], metal);
          box(this.root, [0.018, 0.94, 0.02], [x, 0.92, -0.375], dark);
          box(this.tool, [0.075, 0.045, 2.1], [x, -0.0225, -0.3], metal);
        }
        box(this.root, [0.58, 0.085, 0.09], [0, 1.45, -0.43], paint);
        box(this.tool, [0.58, 0.15, 0.07], [0, 0.08, -1.5], enamel);
        this.tool.position.set(0, 0.78, 1.22);
        this.root.add(this.tool);
      } else {
        if (mechanicalLift) {
          this.mechanism = new MechanicalLift();
          this.lift = this.mechanism.mount;
          this.root.add(this.mechanism.root);
          this.wheels.push(...this.mechanism.wheels);
        } else {
          box(
            this.root,
            [0.45, industrialBase ? 0.28 : 0.16, 0.45],
            [0, industrialBase ? 0.54 : 0.6, 0],
            metal,
          );
          for (const x of [-0.125, 0.125]) {
            box(this.pedestal, [0.055, 1, 0.12], [x, 0.5, 0], metal);
            box(this.root, [0.085, 0.22, 0.16], [x, 0.54, 0], dark);
          }
          const piston = new THREE.Mesh(
            new THREE.CylinderGeometry(0.035, 0.035, 1, 24),
            metal,
          );
          piston.position.set(0, 0.5, 0.04);
          this.pedestal.add(piston);
          box(this.lift, [0.38, 0.045, 0.35], [0, -0.0225, 0], dark);
          this.pedestal.position.y = 0.65;
          this.root.add(this.pedestal, this.lift);
        }
        // The gripper is attached to the actual articulated model endpoint below.
        box(this.tool, [0.14, 0.06, 0.11], [0, 0.035, 0], dark);
        for (const x of [-0.07, 0.07])
          box(this.tool, [0.025, 0.1, 0.08], [x, -0.035, 0], metal);
        this.root.add(this.tool);
      }
    }
    this.ring = new THREE.Mesh(
      new THREE.RingGeometry(0.68, 0.695, 64),
      new THREE.MeshBasicMaterial({
        color: colors[id],
        transparent: true,
        opacity: 0.3,
        side: THREE.DoubleSide,
      }),
    );
    this.ring.rotation.x = -Math.PI / 2;
    this.ring.position.y = 0.008;
    this.root.add(this.ring);
    this.text = label(id, "#faf7ee", 0.65);
    this.text.position.y = id === "I1" ? 0.75 : 1.9;
    this.root.add(this.text);
    const armReady =
      id === "I1" || !courier
        ? this.loadModel(id === "I1" ? "go2" : "ur5e")
        : Promise.resolve();
    this.initialized = Promise.all([
      armReady,
      industrialBase ? this.loadBase(baseParts) : Promise.resolve(),
      industrialCarrier ? this.loadCarrier() : Promise.resolve(),
    ]).then(() => undefined);
  }
  private async loadCarrier(): Promise<void> {
    this.carrier = await loadIndustrialCarrier();
    this.root.add(this.carrier.object, this.tool);
    this.wheels.push(...this.carrier.wheels);
    this.root.updateMatrixWorld(true);
    this.tool.position.copy(
      this.root.worldToLocal(
        this.carrier.tool.getWorldPosition(new THREE.Vector3()),
      ),
    );
  }
  setCarrierMotion(travel: number, steering = 0): void {
    this.carrier?.setTravel(travel);
    this.carrier?.setSteering(steering);
  }
  private async loadBase(previous: THREE.Object3D[]): Promise<void> {
    const base = await loadIndustrialBase();
    this.root.remove(...previous);
    this.root.add(base.object);
    this.wheels.splice(0, this.wheels.length, ...base.wheels);
  }
  private async loadModel(kind: "ur5e" | "go2"): Promise<void> {
    this.rig = await loadRobotRig(kind);
    const colorsByMaterial: Record<string, number> =
      kind === "go2"
        ? { white: 0x424c50, gray: 0x8a9494, metal: 0x6c7578, black: 0x151b1d }
        : {
            urblue: 0x659ab7,
            linkgray: 0xb2b9b7,
            jointgray: 0x4c575c,
            black: 0x20272a,
          };
    this.rig.object.traverse((object) => {
      if (
        object instanceof THREE.Mesh &&
        object.material instanceof THREE.MeshStandardMaterial
      ) {
        const color = colorsByMaterial[object.material.name];
        if (color !== undefined) object.material.color.setHex(color);
        object.material.roughness = 0.4;
        object.material.metalness =
          object.material.name === "metal" ? 0.65 : 0.25;
      }
    });
    if (kind === "go2") this.root.add(this.rig.object);
    else {
      this.lift.add(this.rig.object);
      this.aim(this.pendingAim);
    }
  }
  aim(local: THREE.Vector3): void {
    this.pendingAim.copy(local);
    if (!this.rig?.aim) return;
    const height = Math.max(0.66, local.y - 0.38);
    if (this.mechanism) this.mechanism.setHeight(height);
    else {
      this.lift.position.y = height;
      this.pedestal.scale.y = Math.max(0.015, height - 0.65);
    }
    this.root.updateMatrixWorld(true);
    this.rig.aim(local.clone().sub(this.lift.position));
    if (this.rig.endEffector) {
      this.root.updateMatrixWorld(true);
      this.tool.position.copy(
        this.root.worldToLocal(
          this.rig.endEffector.getWorldPosition(new THREE.Vector3()),
        ),
      );
    }
    this.text.position.y = Math.max(1.9, height + 0.8);
  }
  move(position: THREE.Vector3, yaw: number, _time: number): void {
    this.root.position.copy(position);
    this.root.rotation.y = yaw;
    if (this.carrier) return; // The authored path supplies signed odometry explicitly.
    // Position-derived phase is seek-safe and remains still when a robot is parked.
    const phase = this.mechanism
      ? position.x * Math.sin(yaw) + position.z * Math.cos(yaw)
      : position.x + position.z * 1.07;
    this.wheels.forEach((wheel) => {
      wheel.rotation.x = this.mechanism
        ? phase / this.mechanism.wheelRadius
        : -phase / 0.18;
    });
    this.rig?.gait?.(phase);
  }
}
