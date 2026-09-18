import * as THREE from "three";
import { ConceptWorld } from "./world.ts";

export const FILM_DURATION = 36;
if (new URLSearchParams(location.search).get("capture") === "1")
  document.querySelector<HTMLElement>("#disclosure")!.hidden = true;
const world = new ConceptWorld(document.querySelector<HTMLElement>("#world")!);
const ease = (t: number) => {
  const x = THREE.MathUtils.clamp(t, 0, 1);
  return x * x * (3 - 2 * x);
};
const center = (name: string) =>
  new THREE.Box3()
    .setFromObject(world.parts.get(name)!.mesh)
    .getCenter(new THREE.Vector3());
let ghosts = true;
function seek(t: number): void {
  if (!Number.isFinite(t)) return;
  t = THREE.MathUtils.clamp(t, 0, FILM_DURATION);
  const cad = t >= 3 && t < 9;
  if (ghosts !== cad) {
    ghosts = cad;
    world.setGhosts(cad);
  }
  let time: number, eye: THREE.Vector3, look: THREE.Vector3;
  if (t < 3) {
    time = 165;
    const a = 0.6 + t * 0.035;
    eye = new THREE.Vector3(Math.sin(a) * 22, 13, Math.cos(a) * 22);
    look = new THREE.Vector3(0, 0.7, 0);
  } else if (t < 9) {
    time = (t - 3) * 4;
    eye = new THREE.Vector3(0, 24, 0.01);
    look = new THREE.Vector3(0, 0, 0);
  } else if (t < 15) {
    time = 75.65 + ((t - 9) / 6) * 2.95;
    eye = new THREE.Vector3();
    look = new THREE.Vector3();
  } else if (t < 23) {
    time = 78.6 + ((t - 15) / 8) * 3.9;
    eye = new THREE.Vector3();
    look = new THREE.Vector3();
  } else if (t < 28) {
    // Establish the blockage, then cut to the loaded carrier on its new route.
    time = t < 24.2 ? 105 + (t - 23) * 2.5 : 113 + ((t - 24.2) / 3.8) * 2.5;
    eye = new THREE.Vector3(-13, 7, 10);
    look = new THREE.Vector3(-5, 0.6, 1.5);
  } else if (t < 32) {
    time = 147 + (t - 28) * 1.5;
    eye = new THREE.Vector3();
    look = new THREE.Vector3();
  } else {
    time = 165;
    const p = ease((t - 32) / 4);
    eye = new THREE.Vector3(13 + p * 2, 10 + p * 2, 18 + p * 2);
    look = new THREE.Vector3(0, 0.8, 0);
  }
  world.setTime(time);
  world.setCinema(true);
  world.scanner.visible = false;
  if (t >= 9 && t < 15) {
    look = center("solar-01.panel");
    eye.copy(look).add(new THREE.Vector3(4.2, 3.8, 5.5));
    look.y = Math.max(0.65, look.y - 0.1);
  }
  if (t >= 15 && t < 23) {
    look = center("solar-01.panel");
    const p = (t - 15) / 8;
    eye.copy(look).add(new THREE.Vector3(4.8 - p * 0.7, 2.5, 5.6));
    look.y -= 0.5;
  }
  if (t >= 28 && t < 32) {
    look = world.robots
      .get("I1")!
      .root.position.clone()
      .add(new THREE.Vector3(0, 0.3, 0));
    eye.copy(look).add(new THREE.Vector3(2.8, 1.5, 3.6));
  }
  if (t >= 24.2 && t < 28) {
    look = world.robots.get("C1")!.tool.getWorldPosition(new THREE.Vector3());
    eye.copy(look).add(new THREE.Vector3(-5.5, 5.5, 8.5));
  }
  world.setCameraPose(
    eye.toArray(),
    look.toArray(),
    t >= 28 && t < 32 ? 36 : 42,
  );
}
world.initialized
  .then(() => {
    world.renderer.setPixelRatio(1);
    world.controls.enableDamping = false;
    window.engramFilm = { seek, duration: FILM_DURATION, world };
    seek(Number(new URLSearchParams(location.search).get("t") ?? 0));
    document.body.dataset.ready = "true";
  })
  .catch((error) => {
    document.querySelector("#error")!.textContent = String(error);
    document.body.dataset.ready = "error";
  });
declare global {
  interface Window {
    engramFilm: {
      seek: (time: number) => void;
      duration: number;
      world: ConceptWorld;
    };
  }
}
