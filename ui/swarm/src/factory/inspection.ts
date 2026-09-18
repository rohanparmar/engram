import { BoxGeometry, Group, Mesh, MeshBasicMaterial } from "three";
import type { Object3D, PerspectiveCamera } from "three";
import type { FactoryPlan } from "./geometry.ts";
import { captureObservation } from "./sensing.ts";
import type { CaptureConfig, Observation, Point3 } from "./sensing.ts";

export interface IntendedBox {
  center: Point3;
  size: Point3;
  revisionId: string;
  sourceSha256: string;
}

export interface InspectionSample {
  pixelIndex: number;
  point: Point3;
  nearestSurfacePoint: Point3;
  distance: number;
}

export interface InspectionMeasurement {
  schema: "engram.synthetic-inspection.v1";
  source: "synthetic-geometry-raycast";
  coverage: "visible-first-surfaces-only";
  units: "metres";
  objectId: string;
  intended: IntendedBox;
  observation: Observation;
  samples: InspectionSample[];
  summary: {
    sampleCount: number;
    min: number;
    max: number;
    mean: number;
    rms: number;
  };
}

function closestSurface(point: Point3, min: Point3, max: Point3): Point3 {
  const closest = point.map((v, axis) =>
    Math.max(min[axis], Math.min(max[axis], v)),
  ) as Point3;
  if (closest.some((v, axis) => v !== point[axis])) return closest;
  // A point inside a solid is not on its surface. Retain its penetration distance.
  let distance = Infinity;
  let nearestAxis = 0;
  let nearestFace = min[0];
  for (let axis = 0; axis < 3; axis++)
    for (const face of [min[axis], max[axis]]) {
      const gap = Math.abs(point[axis] - face);
      if (gap < distance) {
        distance = gap;
        nearestAxis = axis;
        nearestFace = face;
      }
    }
  closest[nearestAxis] = nearestFace;
  return closest;
}

/** Measures only current visible samples against the caller's retained axis-aligned CAD box.
 * Known synthetic camera poses are not independently estimated localization; no pass/fail is inferred.
 */
export function measureInspection(
  scene: Object3D,
  camera: PerspectiveCamera,
  objectId: string,
  intended: IntendedBox,
  timestamp: number,
  config?: CaptureConfig,
): InspectionMeasurement {
  if (
    !objectId ||
    !intended.revisionId ||
    !/^[0-9a-f]{64}$/.test(intended.sourceSha256) ||
    intended.center.length !== 3 ||
    intended.size.length !== 3 ||
    !intended.center.every(Number.isFinite) ||
    !intended.size.every((v) => Number.isFinite(v) && v > 0)
  ) {
    throw new Error("INVALID_INSPECTION_TARGET");
  }
  const min = intended.center.map(
    (v, axis) => v - intended.size[axis] / 2,
  ) as Point3;
  const max = intended.center.map(
    (v, axis) => v + intended.size[axis] / 2,
  ) as Point3;
  if (![...min, ...max].every(Number.isFinite))
    throw new Error("INVALID_INSPECTION_TARGET");
  const observation = captureObservation(scene, camera, timestamp, config);
  const samples: InspectionSample[] = [];
  observation.worldPoints.forEach((point, pixelIndex) => {
    if (!point || observation.objectIds[pixelIndex] !== objectId) return;
    const nearestSurfacePoint = closestSurface(point, min, max);
    const distance = Math.hypot(
      ...point.map((v, axis) => v - nearestSurfacePoint[axis]),
    );
    if (!Number.isFinite(distance))
      throw new Error("INVALID_INSPECTION_SAMPLE");
    samples.push({
      pixelIndex,
      point: [...point],
      nearestSurfacePoint,
      distance,
    });
  });
  if (!samples.length) throw new Error("UNOBSERVED_INSPECTION_TARGET");
  const summary = {
    sampleCount: samples.length,
    min: Infinity,
    max: 0,
    mean: 0,
    rms: 0,
  };
  for (const { distance } of samples) {
    summary.min = Math.min(summary.min, distance);
    summary.max = Math.max(summary.max, distance);
    summary.mean += distance;
    summary.rms += distance * distance;
  }
  summary.mean /= samples.length;
  summary.rms = Math.sqrt(summary.rms / samples.length);
  if (!Object.values(summary).every(Number.isFinite)) {
    throw new Error("INVALID_INSPECTION_SUMMARY");
  }
  return {
    schema: "engram.synthetic-inspection.v1",
    source: "synthetic-geometry-raycast",
    coverage: "visible-first-surfaces-only",
    units: "metres",
    objectId,
    intended: {
      ...intended,
      center: [...intended.center],
      size: [...intended.size],
    },
    observation,
    samples,
    summary,
  };
}

/** Compare registered first-return rays with independent V2 CAD solids. This is
 * a visible-surface geometric residual, not all-site or physical acceptance.
 * Missing reference rays are retained as unmatched, never counted as zero error.
 */
export function measureCorridorInspection(
  scene: Object3D,
  camera: PerspectiveCamera,
  plan: Pick<FactoryPlan, "revision_id" | "corridor" | "junction">,
  sourceSha256: string,
  targetObjectIds: string[],
  timestamp: number,
  config?: CaptureConfig,
) {
  const path = plan.corridor.path_xz_m;
  const width = plan.corridor.width_m,
    height = plan.corridor.height_m;
  if (
    !plan.revision_id ||
    !/^[0-9a-f]{64}$/.test(sourceSha256) ||
    !targetObjectIds.length ||
    targetObjectIds.some((id) => !id) ||
    path.length < 2 ||
    path.some((p) => p.length !== 2 || !p.every(Number.isFinite)) ||
    ![width, height, ...plan.junction.size_m].every(
      (v) => Number.isFinite(v) && v > 0,
    ) ||
    plan.junction.position_xz_m.length !== 2 ||
    !plan.junction.position_xz_m.every(Number.isFinite)
  )
    throw new Error("INVALID_CORRIDOR_INSPECTION_TARGET");
  const reference = new Group();
  const material = new MeshBasicMaterial();
  const add = (center: Point3, size: Point3, id: string) => {
    const mesh = new Mesh(new BoxGeometry(...size), material);
    mesh.position.set(...center);
    mesh.name = id;
    reference.add(mesh);
  };
  let expected: Observation;
  try {
    path.slice(1).forEach((b, i) => {
      const a = path[i];
      if ((a[0] === b[0]) === (a[1] === b[1]))
        throw new Error("INVALID_CORRIDOR_INSPECTION_TARGET");
      add(
        [(a[0] + b[0]) / 2, height / 2, (a[1] + b[1]) / 2],
        [Math.abs(b[0] - a[0]) + width, height, Math.abs(b[1] - a[1]) + width],
        `CAD-span-${i}`,
      );
    });
    add(
      [
        plan.junction.position_xz_m[0],
        plan.junction.size_m[1] / 2,
        plan.junction.position_xz_m[1],
      ],
      plan.junction.size_m,
      plan.junction.id,
    );
    expected = captureObservation(reference, camera, timestamp, config);
  } finally {
    reference.children.forEach((object) => (object as Mesh).geometry.dispose());
    material.dispose();
  }
  const observation = captureObservation(scene, camera, timestamp, config);
  const ids = new Set(targetObjectIds);
  const samples: {
    pixelIndex: number;
    objectId: string;
    point: Point3;
    intendedPoint: Point3 | null;
    distance: number | null;
  }[] = [];
  observation.worldPoints.forEach((point, i) => {
    const objectId = observation.objectIds[i];
    if (!point || !objectId || !ids.has(objectId)) return;
    const intendedPoint = expected.worldPoints[i];
    const distance = intendedPoint
      ? Math.hypot(...point.map((v, axis) => v - intendedPoint[axis]))
      : null;
    if (distance !== null && !Number.isFinite(distance))
      throw new Error("INVALID_INSPECTION_SAMPLE");
    samples.push({
      pixelIndex: i,
      objectId,
      point: [...point],
      intendedPoint: intendedPoint ? [...intendedPoint] : null,
      distance,
    });
  });
  if (!samples.length) throw new Error("UNOBSERVED_INSPECTION_TARGET");
  const distances = samples.flatMap((sample) =>
    sample.distance === null ? [] : [sample.distance],
  );
  return {
    schema: "engram.synthetic-corridor-inspection.v1" as const,
    source: "synthetic-geometry-raycast" as const,
    coverage: "visible-first-surfaces-only" as const,
    comparison: "registered-camera-ray-residual" as const,
    units: "metres" as const,
    intended: {
      revisionId: plan.revision_id,
      sourceSha256,
      corridor: structuredClone(plan.corridor),
      junction: structuredClone(plan.junction),
    },
    targetObjectIds: [...targetObjectIds],
    observedObjectIds: [...new Set(samples.map((sample) => sample.objectId))],
    observation,
    samples,
    summary: {
      observedCount: samples.length,
      sampleCount: distances.length,
      unmatchedObservedCount: samples.length - distances.length,
      min: distances.length
        ? distances.reduce((a, b) => Math.min(a, b), Infinity)
        : null,
      max: distances.length
        ? distances.reduce((a, b) => Math.max(a, b), 0)
        : null,
      mean: distances.length
        ? distances.reduce((a, b) => a + b, 0) / distances.length
        : null,
      rms: distances.length
        ? Math.sqrt(distances.reduce((a, b) => a + b * b, 0) / distances.length)
        : null,
    },
  };
}
export type CorridorInspectionMeasurement = ReturnType<
  typeof measureCorridorInspection
>;
