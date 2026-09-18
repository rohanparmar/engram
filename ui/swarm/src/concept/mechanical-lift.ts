import * as THREE from "three";

const LINK_LENGTH = 1.18;
const PIVOT_HEIGHT = 0.53;
const PLATE_THICKNESS = 0.07;
const ivory = new THREE.MeshStandardMaterial({
  color: 0xd8d8cc,
  roughness: 0.38,
  metalness: 0.24,
});
const graphite = new THREE.MeshStandardMaterial({
  color: 0x303a3e,
  roughness: 0.43,
  metalness: 0.65,
});
const steel = new THREE.MeshStandardMaterial({
  color: 0x9ba6a8,
  roughness: 0.25,
  metalness: 0.84,
});
const orange = new THREE.MeshStandardMaterial({
  color: 0xba561e,
  roughness: 0.46,
  metalness: 0.25,
});
const rubber = new THREE.MeshStandardMaterial({
  color: 0x202625,
  roughness: 0.88,
});

function mesh(
  parent: THREE.Object3D,
  geometry: THREE.BufferGeometry,
  material: THREE.Material,
  position: number[],
) {
  const part = new THREE.Mesh(geometry, material);
  part.position.set(position[0], position[1], position[2]);
  part.castShadow = part.receiveShadow = true;
  parent.add(part);
  return part;
}

function box(
  parent: THREE.Object3D,
  size: number[],
  position: number[],
  material: THREE.Material,
) {
  return mesh(
    parent,
    new THREE.BoxGeometry(size[0], size[1], size[2]),
    material,
    position,
  );
}

/** Authored mobile lift, meters/Y-up. Fixed scissor links, no payload/stability claim.
 * Replace the old chassis/pedestal and attach the existing arm to `mount`.
 * `setHeight` preserves that arm's mounting origin; it does not solve arm IK,
 * move the robot, or alter material custody. Wheels rotate about local X.
 * Stabilizer shoes remain retracted: this choreography rolls during the lift.
 */
export class MechanicalLift {
  readonly root = new THREE.Group();
  readonly mount = new THREE.Group();
  readonly wheels: THREE.Group[] = [];
  readonly wheelRadius = 0.23;
  private readonly links: {
    part: THREE.Mesh;
    stage: number;
    direction: number;
  }[] = [];
  private readonly axles: { part: THREE.Mesh; level: number; end: number }[] =
    [];
  private readonly centers: { part: THREE.Mesh; stage: number }[] = [];
  private readonly actuatorBody: THREE.Mesh;
  private readonly actuatorRod: THREE.Mesh;

  constructor() {
    this.root.name = "authored-mechanical-lift";
    this.root.userData = {
      provenance:
        "authored concept geometry; not a manufacturer product or dynamics qualification",
      units: "m",
      linkLength: LINK_LENGTH,
      mountingHeightRange: [0.66, 2.7],
    };
    this.mount.name = "arm-mount";
    this.root.add(this.mount);
    box(this.root, [1.22, 0.12, 1.64], [0, 0.19, 0], graphite);
    box(this.root, [1.15, 0.28, 1.54], [0, 0.3, 0], ivory);
    box(this.root, [1.22, 0.065, 1.58], [0, 0.465, 0], graphite);
    for (const side of [-1, 1]) {
      box(this.root, [0.012, 0.19, 1.1], [side * 0.58, 0.31, 0], ivory);
      box(this.root, [0.016, 0.035, 1.1], [side * 0.59, 0.42, 0], orange);
      for (let i = 0; i < 6; i++)
        box(
          this.root,
          [0.014, 0.06, 0.025],
          [side * 0.593, 0.3, -0.34 + i * 0.075],
          graphite,
        );
      for (const end of [-1, 1]) {
        const wheel = new THREE.Group();
        wheel.position.set(side * 0.65, this.wheelRadius, end * 0.54);
        this.root.add(wheel);
        this.wheels.push(wheel);
        const tire = mesh(
          wheel,
          new THREE.CylinderGeometry(
            this.wheelRadius,
            this.wheelRadius,
            0.18,
            32,
          ),
          rubber,
          [0, 0, 0],
        );
        tire.rotation.z = Math.PI / 2;
        const hub = mesh(
          wheel,
          new THREE.CylinderGeometry(0.125, 0.125, 0.19, 24),
          steel,
          [0, 0, 0],
        );
        hub.rotation.z = Math.PI / 2;
        const cap = mesh(
          wheel,
          new THREE.CylinderGeometry(0.068, 0.068, 0.2, 6),
          graphite,
          [0, 0, 0],
        );
        cap.rotation.z = Math.PI / 2;
        // Retracted screw shoes are carried above the ground, not planted while moving.
        box(
          this.root,
          [0.12, 0.1, 0.18],
          [side * 0.53, 0.28, end * 0.79],
          steel,
        );
        box(
          this.root,
          [0.18, 0.035, 0.2],
          [side * 0.53, 0.21, end * 0.79],
          graphite,
        );
      }
      box(this.root, [1.22, 0.09, 0.055], [0, 0.225, side * 0.835], rubber);
      // Slide tracks at the lower pivots and under the arm mounting deck.
      box(this.root, [0.09, 0.04, 1.3], [side * 0.43, 0.515, 0], steel);
      box(this.mount, [0.09, 0.04, 1.3], [side * 0.43, -0.075, 0], steel);
    }
    box(
      this.mount,
      [1.02, PLATE_THICKNESS, 1.4],
      [0, -PLATE_THICKNESS / 2, 0],
      ivory,
    );
    for (const end of [-1, 1])
      box(this.mount, [1.02, 0.022, 0.06], [0, -0.012, end * 0.65], orange);

    for (let stage = 0; stage < 2; stage++) {
      for (const side of [-1, 1]) {
        for (const direction of [-1, 1]) {
          const part = mesh(
            this.root,
            new THREE.BoxGeometry(0.055, 0.055, LINK_LENGTH),
            graphite,
            [side * 0.43 + direction * 0.032, 0, 0],
          );
          part.name = "scissor-link";
          this.links.push({ part, stage, direction });
        }
        const pin = mesh(
          this.root,
          new THREE.CylinderGeometry(0.052, 0.052, 0.18, 16),
          steel,
          [side * 0.43, 0, 0],
        );
        pin.rotation.z = Math.PI / 2;
        this.centers.push({ part: pin, stage });
      }
    }
    for (let level = 0; level < 3; level++) {
      for (const end of [-1, 1]) {
        const axle = mesh(
          this.root,
          new THREE.CylinderGeometry(0.037, 0.037, 1.04, 12),
          steel,
          [0, 0, 0],
        );
        axle.name = "scissor-axle";
        axle.rotation.z = Math.PI / 2;
        this.axles.push({ part: axle, level, end });
      }
    }
    const centerShaft = mesh(
      this.root,
      new THREE.CylinderGeometry(0.03, 0.03, 0.86, 16),
      steel,
      [0, 0, 0],
    );
    centerShaft.name = "actuator-center-shaft";
    centerShaft.rotation.z = Math.PI / 2;
    this.centers.push({ part: centerShaft, stage: 0 });
    this.actuatorBody = mesh(
      this.root,
      new THREE.CylinderGeometry(0.047, 0.047, 0.4, 16),
      orange,
      [0, 0, 0],
    );
    this.actuatorRod = mesh(
      this.root,
      new THREE.CylinderGeometry(0.024, 0.024, 0.4, 12),
      steel,
      [0, 0, 0],
    );
    this.setHeight(0.66);
  }

  setHeight(height: number) {
    if (!Number.isFinite(height) || height < 0.66 || height > 2.7)
      throw new RangeError(
        "Authored lift mounting height must be within 0.66–2.70 m",
      );
    this.mount.position.y = height;
    const rise = (height - PLATE_THICKNESS - PIVOT_HEIGHT) / 2;
    const span = Math.sqrt(LINK_LENGTH ** 2 - rise ** 2);
    const angle = Math.atan2(rise, span);
    for (const { part, stage, direction } of this.links) {
      part.position.y = PIVOT_HEIGHT + (stage + 0.5) * rise;
      part.rotation.x = direction * angle;
    }
    for (const { part, level, end } of this.axles) {
      part.position.y = PIVOT_HEIGHT + level * rise;
      part.position.z = (end * span) / 2;
    }
    for (const { part, stage } of this.centers)
      part.position.y = PIVOT_HEIGHT + (stage + 0.5) * rise;
    // Both members are rigid. The rod slides inside the barrel and attaches
    // to the first scissor center shaft, retaining overlap across the stroke.
    const start = new THREE.Vector3(0, PIVOT_HEIGHT, -0.45);
    const finish = new THREE.Vector3(0, PIVOT_HEIGHT + rise / 2, 0);
    const axis = finish.clone().sub(start).normalize();
    const rotation = new THREE.Quaternion().setFromUnitVectors(
      new THREE.Vector3(0, 1, 0),
      axis,
    );
    this.actuatorBody.position.copy(start).addScaledVector(axis, 0.2);
    this.actuatorBody.quaternion.copy(rotation);
    this.actuatorRod.position.copy(finish).addScaledVector(axis, -0.2);
    this.actuatorRod.quaternion.copy(rotation);
  }
}
