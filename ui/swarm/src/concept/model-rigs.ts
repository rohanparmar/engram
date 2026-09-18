import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

/** Presentation kinematics only; this module does not simulate robot dynamics. */
export interface RobotRig {
  /** Y-up local frame. Go2 faces +Z; dimensions remain source meters. */
  object: THREE.Group;
  /** Desired attachment position in object-local coordinates. */
  aim?(target: THREE.Vector3): void;
  /** Accumulated travel in meters, independent of frame rate and wall time. */
  gait?(travel: number): void;
  endEffector?: THREE.Object3D;
}

type Joint = {
  object: THREE.Object3D;
  axis: THREE.Vector3;
  home: number;
  min: number;
  max: number;
  angle: number;
};

function joint(model: THREE.Object3D, name: string): Joint {
  const object = model.getObjectByName(name);
  if (!object || object.userData.kind !== "revolute-joint")
    throw new Error(`Robot asset is missing joint ${name}`);
  const { axis, homeRadians, rangeRadians } = object.userData;
  if (
    !Array.isArray(axis) ||
    axis.length !== 3 ||
    !axis.every(Number.isFinite) ||
    !Number.isFinite(homeRadians) ||
    !Array.isArray(rangeRadians) ||
    rangeRadians.length !== 2 ||
    !rangeRadians.every(Number.isFinite)
  )
    throw new Error(`Robot asset has invalid joint metadata: ${name}`);
  return {
    object,
    axis: new THREE.Vector3().fromArray(axis).normalize(),
    home: homeRadians,
    min: rangeRadians[0],
    max: rangeRadians[1],
    angle: homeRadians,
  };
}

function pose(j: Joint, angle: number): void {
  j.angle = THREE.MathUtils.clamp(angle, j.min, j.max);
  j.object.quaternion.setFromAxisAngle(j.axis, j.angle);
}

export async function loadRobotRig(kind: "ur5e" | "go2"): Promise<RobotRig> {
  const response = await fetch(`/assets/concept/robots/${kind}.glb.gz`);
  if (!response.ok)
    throw new Error(`Could not load local ${kind} model (${response.status}).`);
  // Some static servers apply Content-Encoding: gzip; fetch already decodes it.
  // Others serve this file as opaque bytes. Decode only the latter form.
  let bytes = await response.arrayBuffer();
  const header = new Uint8Array(bytes, 0, Math.min(2, bytes.byteLength));
  if (header[0] === 0x1f && header[1] === 0x8b) {
    if (typeof DecompressionStream === "undefined")
      throw new Error(
        "This browser cannot decompress the local robot assets. Use a current browser.",
      );
    bytes = await new Response(
      new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip")),
    ).arrayBuffer();
  }
  const expectedBytes = kind === "go2" ? 7202012 : 9269488;
  if (bytes.byteLength !== expectedBytes)
    throw new Error(`Local ${kind} model has an unexpected decoded size.`);
  const { scene: model } = await new GLTFLoader().parseAsync(bytes, "");
  const object = new THREE.Group();
  object.name = `${kind}-rig`;
  // GLBs deliberately retain the source MJCF's Z-up axes.
  model.rotation.x = -Math.PI / 2;
  object.add(model);
  model.traverse((child) => {
    if (child instanceof THREE.Mesh)
      child.castShadow = child.receiveShadow = true;
  });
  if (kind === "go2") {
    // Source Go2 faces +X. This second rotation makes its visual front +Z.
    model.quaternion.premultiply(
      new THREE.Quaternion().setFromAxisAngle(
        new THREE.Vector3(0, 1, 0),
        -Math.PI / 2,
      ),
    );
    const legs = ["FL", "FR", "RL", "RR"].map((prefix, index) => ({
      hip: joint(model, `${prefix}_hip_joint`),
      thigh: joint(model, `${prefix}_thigh_joint`),
      calf: joint(model, `${prefix}_calf_joint`),
      phase: index === 0 || index === 3 ? 0 : Math.PI,
    }));
    const feet: THREE.Mesh[] = [];
    model.traverse((child) => {
      if (child.name.endsWith("__foot"))
        child.traverse((part) => {
          if (part instanceof THREE.Mesh) {
            part.geometry.computeBoundingBox();
            feet.push(part);
          }
        });
    });
    if (feet.length !== 4) throw new Error("Go2 asset must contain four feet");
    const inverse = new THREE.Matrix4();
    const local = new THREE.Matrix4();
    const bounds = new THREE.Box3();
    const footBounds = new THREE.Box3();
    const gait = (travel: number): void => {
      if (!Number.isFinite(travel))
        throw new RangeError("Robot travel must be finite");
      const phase = (travel / 0.55) * Math.PI * 2;
      for (const leg of legs) {
        const step = Math.sin(phase + leg.phase);
        pose(leg.hip, leg.hip.home);
        pose(leg.thigh, leg.thigh.home + step * 0.26);
        pose(leg.calf, leg.calf.home - Math.max(0, step) * 0.3);
      }
      model.position.y = 0;
      object.updateWorldMatrix(true, true);
      inverse.copy(object.matrixWorld).invert();
      bounds.makeEmpty();
      for (const foot of feet) {
        local.multiplyMatrices(inverse, foot.matrixWorld);
        footBounds.copy(foot.geometry.boundingBox!).applyMatrix4(local);
        bounds.union(footBounds);
      }
      // Visual ground contact; this is not a contact dynamics or gait solver.
      model.position.y -= bounds.min.y;
      object.updateWorldMatrix(true, true);
    };
    gait(0);
    return { object, gait };
  }

  const joints = [
    "shoulder_pan_joint",
    "shoulder_lift_joint",
    "elbow_joint",
    "wrist_1_joint",
    "wrist_2_joint",
    "wrist_3_joint",
  ].map((name) => joint(model, name));
  // Exact site offset from the pinned ur5e.xml; no artificial link stretching.
  const endEffector = new THREE.Group();
  endEffector.name = "attachment_site";
  endEffector.position.set(0, 0.1, 0);
  endEffector.quaternion.set(1, 0, 0, -1).normalize();
  joints.at(-1)!.object.add(endEffector);
  const targetWorld = new THREE.Vector3();
  const origin = new THREE.Vector3();
  const endpoint = new THREE.Vector3();
  const axisWorld = new THREE.Vector3();
  const from = new THREE.Vector3();
  const to = new THREE.Vector3();
  const cross = new THREE.Vector3();
  const parentRotation = new THREE.Quaternion();

  return {
    object,
    endEffector,
    aim(target) {
      if (![target.x, target.y, target.z].every(Number.isFinite))
        throw new RangeError("Robot aim target must be finite");
      // Reset before solving: the same target produces the same pose after seeks.
      joints.forEach((j) => pose(j, j.home));
      object.updateWorldMatrix(true, true);
      targetWorld.copy(target);
      object.localToWorld(targetWorld);
      for (let iteration = 0; iteration < 36; iteration++) {
        for (let i = joints.length - 1; i >= 0; i--) {
          const j = joints[i];
          j.object.getWorldPosition(origin);
          endEffector.getWorldPosition(endpoint);
          j.object.parent!.getWorldQuaternion(parentRotation);
          axisWorld.copy(j.axis).applyQuaternion(parentRotation);
          from.subVectors(endpoint, origin);
          to.subVectors(targetWorld, origin);
          from.addScaledVector(axisWorld, -from.dot(axisWorld));
          to.addScaledVector(axisWorld, -to.dot(axisWorld));
          if (from.lengthSq() < 1e-12 || to.lengthSq() < 1e-12) continue;
          from.normalize();
          to.normalize();
          const delta = Math.atan2(
            axisWorld.dot(cross.crossVectors(from, to)),
            from.dot(to),
          );
          pose(j, j.angle + THREE.MathUtils.clamp(delta, -0.4, 0.4));
          object.updateWorldMatrix(true, true);
        }
        if (
          endEffector
            .getWorldPosition(endpoint)
            .distanceToSquared(targetWorld) < 1e-6
        )
          break;
      }
    },
  };
}
