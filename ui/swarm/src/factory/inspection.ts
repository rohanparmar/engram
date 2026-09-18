import type { Object3D, PerspectiveCamera } from "three";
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
