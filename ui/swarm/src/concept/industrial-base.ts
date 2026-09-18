import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

/** Manufacturer mesh adapted for the authored service robot, not a hardware configuration. */
export async function loadIndustrialBase(): Promise<{
  object: THREE.Group;
  wheels: THREE.Object3D[];
  wheelRadius: number;
}> {
  const response = await fetch("/assets/concept/robots/husky-a300.glb.gz");
  if (!response.ok)
    throw new Error(
      `Could not load local industrial base (${response.status})`,
    );
  let bytes = await response.arrayBuffer();
  const header = new Uint8Array(bytes, 0, Math.min(2, bytes.byteLength));
  if (header[0] === 0x1f && header[1] === 0x8b) {
    bytes = await new Response(
      new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip")),
    ).arrayBuffer();
  }
  if (bytes.byteLength !== 20440736)
    throw new Error("Local industrial base has an unexpected decoded size");
  const { scene: object } = await new GLTFLoader().parseAsync(bytes, "");
  // The source's tire mesh radius is 0.168 m; the URDF collision radius is 0.1651 m.
  // Uniform adaptation keeps tire ground contact at this film's 0.18 m radius.
  const scale = 0.18 / 0.168;
  object.scale.setScalar(scale);
  const wheels = [
    "front_left_wheel",
    "rear_left_wheel",
    "front_right_wheel",
    "rear_right_wheel",
  ].map((name) => {
    const wheel = object.getObjectByName(name);
    if (!wheel) throw new Error(`Industrial base is missing wheel ${name}`);
    return wheel;
  });
  object.traverse((child) => {
    if (child instanceof THREE.Mesh) {
      child.castShadow = child.receiveShadow = true;
      // GLTFLoader enables source vertex colors when COLOR_0 is present. The
      // authored enamel must replace the source blue livery, not multiply it.
      const materials = Array.isArray(child.material)
        ? child.material
        : [child.material];
      for (const material of materials) {
        if (
          material instanceof THREE.MeshStandardMaterial &&
          material.name === "engram-enamel"
        ) {
          material.vertexColors = false;
          material.needsUpdate = true;
        }
      }
    }
  });
  // Preserve uniform scale while reparenting each wheel into the root frame, so
  // wheel.position is in meters for the service wheel-distance calculation.
  object.updateMatrixWorld(true);
  const normalized = new THREE.Group();
  normalized.name = "industrial-service-base";
  normalized.userData = {
    source: "Clearpath Husky A300 visual meshes",
    revision: "726d7fba367f18e53899d3ac03f0b276380ae847",
    authoredUniformScale: scale,
  };
  for (const child of [...object.children]) normalized.attach(child);
  normalized.updateMatrixWorld(true);
  const normalizedWheels = wheels.map((wheel) => {
    normalized.attach(wheel);
    return wheel;
  });
  return { object: normalized, wheels: normalizedWheels, wheelRadius: 0.18 };
}
