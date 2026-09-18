import * as THREE from "three";
import {
  FactoryWorld,
  SENSOR_EYE,
  SENSOR_TARGET,
  EARLY_EYE,
  EARLY_TARGET,
} from "./world.ts";
import { mix, progress, smooth } from "./state.ts";
import type { FactoryPlan, Vec3 } from "./geometry.ts";
import { createFeedback, serializeObservation } from "./sensing.ts";

const blend = (a: Vec3, b: Vec3, p: number): Vec3 =>
  a.map((v, i) => mix(v, b[i], smooth(p))) as Vec3;
const params = new URLSearchParams(location.search);
const study = params.has("study");
const studySource = (t: number) => {
  const keys = [
    [0, 39],
    [2, 43],
    [3.5, 44.8],
    [5, 47],
    [8, 53],
    [10, 57],
    [12, 61],
  ];
  for (let i = 1; i < keys.length; i++)
    if (t <= keys[i][0])
      return mix(
        keys[i - 1][1],
        keys[i][1],
        progress(t, keys[i - 1][0], keys[i][0]),
      );
  return 61;
};
const v1Url = new URL(
  "../../../../demo/swarm/concept-factory/plan-v1.json",
  import.meta.url,
);
const v2Url = new URL(
  "../../../../demo/swarm/concept-factory/plan-v2.json",
  import.meta.url,
);

async function boot() {
  const [v1Response, v2Response] = await Promise.all([
    fetch(v1Url),
    fetch(v2Url),
  ]);
  if (!v1Response.ok || !v2Response.ok)
    throw new Error(
      "Both retained CAD revisions are required before rendering",
    );
  const v1Bytes = await v1Response.text(),
    v2Bytes = await v2Response.text();
  const v2Hash = Array.from(
    new Uint8Array(
      await crypto.subtle.digest("SHA-256", new TextEncoder().encode(v2Bytes)),
    ),
    (b) => b.toString(16).padStart(2, "0"),
  ).join("");
  const v1 = JSON.parse(v1Bytes) as FactoryPlan,
    v2 = JSON.parse(v2Bytes) as FactoryPlan;
  const world = new FactoryWorld(
    v1,
    v2,
    v2Hash,
    params.get("world") ?? undefined,
  );
  await world.initialized;
  async function seek(time: number) {
    const t = study ? studySource(time) : THREE.MathUtils.clamp(time, 0, 90);
    world.update(t >= 6 && t < 11 ? 6 : t >= 43 && t < 47 ? 43 : t);
    world.representation("physical");
    let eye: Vec3 = [-225, 105, 264],
      look: Vec3 = [15, 0, 26],
      fov = 42;
    if (t < 4.6) {
      const p = progress(t, 0, 4.6);
      eye = blend([-225, 105, 264], [-204, 94, 244], p);
      look = [15, 0, 26];
    } else if (t < 8) {
      // The opening survey stays in the same construction-site frame.
      const p = progress(t, 4.6, 6);
      eye = blend([-39, 3.2, 87], EARLY_EYE, p);
      look = blend([-24, 0.8, 78], EARLY_TARGET, p);
      fov = mix(48, 60, smooth(p));
      if (t >= 6) {
        world.representation("depth", smooth(progress(t, 6, 6.6)));
        world.useObservation(true);
      }
    } else if (t < 11) {
      world.representation("points");
      world.useObservation(true);
      const p = progress(t, 8, 11);
      eye = blend(EARLY_EYE, [-38, 24, 111], p);
      look = EARLY_TARGET;
      fov = 60;
      world.poses.visible = false;
    } else if (t < 16) {
      world.representation("cad");
      const p = progress(t, 11, 16);
      eye = blend([-170, 200, 220], [20, 310, 25.01], p);
      look = [20, 0, 25];
      world.cadV1.visible = true;
      world.cadV2.visible = false;
    } else if (t < 19) {
      const p = progress(t, 16, 19);
      eye = blend([-91, 2.8, 66], [-85, 2.5, 66], p);
      look = blend([-87, 0.5, 59], [-81, 0.5, 59], p);
      fov = 42;
    } else if (t < 23) {
      const p = progress(t, 19, 23);
      eye = blend([-53, 2.8, 81], [-50, 3.6, 78], p);
      look = [-48, 0.9, 74.8];
      fov = 42;
    } else if (t < 28) {
      const p = progress(t, 23, 28);
      eye = blend([-55, 4, 80], [-160, 105, 212], p);
      look = blend([-48, 1, 73], [20, 1, 15], p);
      fov = 46;
    } else if (t < 39) {
      const p = progress(t, 28, 39);
      eye = blend([-53, 3.0, 73], [-52.3, 3.3, 71], p);
      look = [-48, 1.4, 67.6];
      fov = 43;
    } else if (t < 41) {
      eye = blend([-38, 3.4, 102], [-34, 3.0, 100], progress(t, 39, 41));
      look = [-21, 1, 80];
      fov = 51;
    } else if (t < 43) {
      eye = blend([-34, 3, 100], SENSOR_EYE, progress(t, 41, 43));
      look = blend([-21, 1, 80], SENSOR_TARGET, progress(t, 41, 43));
      fov = mix(51, 60, smooth(progress(t, 41, 43)));
    } else if (t < 44.8) {
      eye = SENSOR_EYE;
      look = SENSOR_TARGET;
      fov = 60;
      world.representation("depth", smooth(progress(t, 43, 43.5)));
    } else if (t < 47) {
      const p = progress(t, 45.1, 47);
      eye = blend(SENSOR_EYE, [-30, 25, 109], p);
      look = SENSOR_TARGET;
      fov = 60;
      world.representation(t < 46.1 ? "points" : "occupancy");
    } else if (t < 53) {
      world.representation("cad");
      const p = progress(t, 47, 49);
      eye = blend([-30, 25, 109], [-14, 176.066568132, 119.424104347], p);
      look = blend(SENSOR_TARGET, [-14, 0, 82], p);
      fov = mix(60, 22.93, smooth(p));
      if (t >= 49) {
        world.planProjection = true;
        eye = [-14, 176.066568132, 119.424104347];
        look = [-14, 0, 82];
      }
      world.cadV1.visible = true;
      world.cadV2.visible = t >= 49.5;
      world.cadV1.traverse((o) => {
        if (o instanceof THREE.LineSegments) {
          const mat = o.material as THREE.LineBasicMaterial;
          mat.opacity = t >= 50.2 ? 0.18 : 0.9;
        }
      });
    } else if (t < 57) {
      if (t < 53.65) {
        // Establish the accepted CAD's exact projection in the physical world.
        world.planProjection = true;
        eye = [-14, 176.066568132, 119.424104347];
        look = [-14, 0, 82];
      } else {
        const p = progress(t, 53.65, 57);
        eye = blend([-30, 18, 110], [-27, 12, 107], p);
        look = [-14, 0, 82];
        fov = 50;
      }
    } else if (t < 61) {
      // Two placements and explicit elapsed-time cuts; the footing remains a landmark.
      if (t < 59.3) {
        eye = blend([-38, 5.5, 99], [-37, 5, 97], progress(t, 57, 59.3));
        look = [-29, 0.8, 83];
        fov = 51;
      } else if (t < 60.4) {
        eye = [-25, 8, 106];
        look = [-12, 0.7, 89];
        fov = 51;
      } else {
        eye = [-27, 12, 107];
        look = [-13, 0.7, 84];
        fov = 50;
      }
    } else if (t < 65) {
      const p = progress(t, 61, 65);
      eye = blend([-112, 2.8, 126], [-113, 3.2, 127], p);
      look = [-108, 0.9, 122];
      fov = 40;
    } else if (t < 72) {
      const p = progress(t, 65, 72);
      eye = blend([-112.5, 1.6, 132], [-112, 1.5, 132.8], p);
      look = [-110, 0.5, 129.4];
      fov = 43;
    } else if (t < 74) {
      eye = [-115, 27, 89];
      look = [-25, 7, 12];
      fov = 48;
    } else if (t < 75.5) {
      eye = [132, 33, 104];
      look = [37, 7, -10];
      fov = 48;
    } else if (t < 79.5) {
      eye = blend([-44.6, 3, 70.7], [-44, 2.7, 70.3], progress(t, 75.5, 79.5));
      look = [-42, 1.8, 67];
      fov = 39;
      world.data.visible = true;
      world.points.visible = false;
      world.voxels.visible = false;
      world.poses.visible = false;
      world.inspectReference.visible = true;
      world.inspectionPoints.visible = t < 76.5 || t >= 78.2;
      world.inspectionClouds.forEach(
        (c, i) => (c.visible = i === (t < 78.2 ? 0 : 1)),
      );
    } else if (t < 83) {
      eye = blend([-35, 19, 114], [-33, 22, 111], progress(t, 79.5, 83));
      look = [-12, 0, 82];
      fov = 47;
      world.data.visible = t >= 81 && t < 82;
      world.points.visible = world.voxels.visible = world.poses.visible = false;
      world.corridorInspectionPoints.visible = world.data.visible;
    } else {
      eye = blend([-204, 94, 244], [-225, 105, 264], progress(t, 83, 88));
      look = [15, 0, 26];
      fov = 42;
    }
    // Mark is intentionally replaceable: hold the final world until approved artwork arrives.
    await world.render(eye, look, fov);
  }
  const api = {
    seek,
    duration: study ? 12 : 90,
    world,
    sourceTime: studySource,
    async exportEvidence() {
      const digest = await crypto.subtle.digest(
        "SHA-256",
        new TextEncoder().encode(v1Bytes),
      );
      const sourceWorldSha256 = Array.from(new Uint8Array(digest), (b) =>
        b.toString(16).padStart(2, "0"),
      ).join("");
      const feedback = await createFeedback(world.observation, world.map, {
        objectId: v1.footing.id,
        sourceWorldSha256,
        corridorRevisionId: v1.revision_id,
      });
      return {
        observation: serializeObservation(world.observation),
        earlyObservation: serializeObservation(world.earlyObservation),
        inspection: {
          before: world.inspectionBefore,
          after: world.inspectionAfter,
          corridor: world.corridorInspection,
        },
        feedback,
        sourceWorld: v1Bytes,
        registry: world.fleet.registry,
        worldAsset: world.worldAsset?.evidence,
        sourceWorldSha256,
      };
    },
  };
  Object.assign(window, { engramFactoryFilm: api });
  await seek(Number(params.get("t") ?? 0));
  document.body.dataset.ready = "true";
  let playing = false,
    last = 0,
    time = 0;
  window.addEventListener("keydown", (e) => {
    if (e.code === "Space") {
      playing = !playing;
      e.preventDefault();
    }
    if (e.code === "Home") {
      time = 0;
      seek(0);
    }
  });
  const tick = async (now: number) => {
    if (playing) {
      time = (time + Math.min(0.1, (now - last) / 1000)) % api.duration;
      await seek(time);
    }
    last = now;
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}
boot().catch((e) => {
  document.body.dataset.ready = "error";
  document.querySelector("#error")!.textContent = String(e?.stack ?? e);
  console.error(e);
});
