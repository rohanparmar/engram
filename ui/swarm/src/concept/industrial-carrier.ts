import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { validateLocalGlb } from "./local-glb.ts";

export const INDUSTRIAL_CARRIER_SUPPORT_Z = 1.6848948;

/** Authored articulation of the CC-BY-4.0 Fuel forklift; no hardware claim. */
export async function loadIndustrialCarrier() {
  const response = await fetch(
    "/assets/concept/robots/industrial-forklift.glb.gz",
    { redirect: "error" },
  );
  if (!response.ok)
    throw new Error(`Could not load industrial carrier (${response.status})`);
  let bytes = await response.arrayBuffer();
  // Vite may mark this .gz response Content-Encoding:gzip, in which case
  // fetch has already decoded it. Other static servers return the archive.
  const header = new Uint8Array(bytes, 0, Math.min(2, bytes.byteLength));
  if (header[0] === 0x1f && header[1] === 0x8b) {
    if (bytes.byteLength !== 3955131)
      throw new Error("Industrial carrier integrity: unexpected archive size");
    const archiveHash = Array.from(
      new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
      (byte) => byte.toString(16).padStart(2, "0"),
    ).join("");
    if (
      archiveHash !==
      "2c20f53d652dde8fa6209b17678a866b61095622d7fb9d6163b44e7001306681"
    )
      throw new Error("Industrial carrier integrity: unreviewed archive");
    bytes = await new Response(
      new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip")),
    ).arrayBuffer();
  }
  if (bytes.byteLength !== 4581656)
    throw new Error("Industrial carrier integrity: unexpected asset size");
  const hash = Array.from(
    new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)),
    (byte) => byte.toString(16).padStart(2, "0"),
  ).join("");
  if (
    bytes.byteLength !== 4581656 ||
    hash !== "d4e439347814fe5edf9477b3fb3aab51f22c5092742243e39b0c6238274af767"
  )
    throw new Error("Industrial carrier integrity: unreviewed asset");
  validateLocalGlb(bytes);
  const { scene: object } = await new GLTFLoader().parseAsync(bytes, "");
  const wheels = [
    "front-left-wheel",
    "front-right-wheel",
    "rear-left-wheel",
    "rear-right-wheel",
  ].map((name) => {
    const wheel = object.getObjectByName(name);
    if (!wheel) throw new Error(`Industrial carrier is missing ${name}`);
    return wheel;
  });
  const rearSteering = ["rear-left-knuckle", "rear-right-knuckle"].map(
    (name, index) => {
      const knuckle = object.getObjectByName(name);
      if (!knuckle) throw new Error(`Industrial carrier is missing ${name}`);
      const pivot = new THREE.Group();
      pivot.name = `${name}-steering`;
      pivot.position.copy(knuckle.getWorldPosition(new THREE.Vector3()));
      object.add(pivot);
      pivot.attach(knuckle);
      pivot.attach(wheels[index + 2]);
      return pivot;
    },
  );
  object.traverse((child) => {
    if (child instanceof THREE.Mesh)
      child.castShadow = child.receiveShadow = true;
  });
  const carriage = object.getObjectByName("fork-carriage");
  const tool = object.getObjectByName("load-support-anchor");
  if (!carriage || !tool)
    throw new Error("Industrial carrier is missing its load support");
  const setDeckHeight = (height: number) => {
    if (
      !Number.isFinite(height) ||
      height < 0.16618359548736802 ||
      height > 0.96
    )
      throw new RangeError(
        "Fork deck must stay within the authored 0.166184–0.96 m mast stroke",
      );
    carriage.position.y = height;
    object.updateMatrixWorld(true);
  };
  const setTravel = (signedForwardMeters: number) => {
    if (!Number.isFinite(signedForwardMeters))
      throw new RangeError("Travel must be finite");
    for (const wheel of wheels)
      wheel.rotation.x = signedForwardMeters / wheel.userData.radius;
  };
  // Authored visual steering; each rear wheel and its knuckle remain rigid.
  // The film supplies the path. This is not a vehicle dynamics controller.
  const setSteering = (radians: number) => {
    if (!Number.isFinite(radians) || Math.abs(radians) > 0.55)
      throw new RangeError("Rear steering must remain within ±0.55 radians");
    rearSteering.forEach((pivot) => {
      pivot.rotation.y = radians;
    });
    object.updateMatrixWorld(true);
  };
  setDeckHeight(0.78);
  return {
    object,
    wheels,
    wheelRadii: wheels.map((wheel) => wheel.userData.radius as number),
    steeringGroups: rearSteering,
    tool,
    setDeckHeight,
    setTravel,
    setSteering,
  };
}
