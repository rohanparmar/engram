import {
  Box3,
  BufferGeometry,
  Frustum,
  InstancedMesh,
  Matrix4,
  Mesh,
  Raycaster,
  Vector2,
  Vector3,
} from "three";
import type { Intersection, Object3D, PerspectiveCamera } from "three";

export type Point3 = [number, number, number];
export interface Observation {
  schema: "engram.synthetic-observation.v1";
  source: "synthetic-geometry-raycast";
  frame: "factory-world";
  units: "metres";
  worldAxes: "x-right,y-up,z-front";
  timestamp: number;
  camera: {
    width: number;
    height: number;
    fx: number;
    fy: number;
    cx: number;
    cy: number;
    near: number;
    far: number;
    worldFromCamera: number[];
    axes: "x-right,y-up,z-backward";
    depthConvention: "optical-axis";
  };
  // Row-major pixel centers; null means no valid return, never measured free.
  depth: (number | null)[];
  worldPoints: (Point3 | null)[];
  objectIds: (string | null)[];
}

export interface CaptureConfig {
  width?: number;
  height?: number;
  near?: number;
  far?: number;
}

function objectId(object: Object3D, instanceId?: number): string | null {
  let name: string | null = null;
  for (let node: Object3D | null = object; node; node = node.parent) {
    name ??= node.name || null;
    const id = node.userData.sensorObjectId;
    if (typeof id === "string" && id.length > 0) {
      return instanceId === undefined ? id : `${id}:instance-${instanceId}`;
    }
  }
  return name === null || instanceId === undefined
    ? name
    : `${name}:instance-${instanceId}`;
}

type Candidate = {
  mesh: Mesh;
  bounds: Box3;
  order: number;
  triangleOrder?: number[];
};
type RayTree = { bounds: Box3 } & (
  { leaves: Candidate[] } | { left: RayTree; right: RayTree }
);

function buildRayTree(candidates: Candidate[]): RayTree | null {
  if (!candidates.length) return null;
  const bounds = new Box3();
  for (const candidate of candidates) bounds.union(candidate.bounds);
  if (candidates.length <= 8) return { bounds, leaves: candidates };
  const size = bounds.getSize(new Vector3());
  const axis =
    size.x >= size.y && size.x >= size.z ? "x" : size.y >= size.z ? "y" : "z";
  candidates.sort(
    (a, b) =>
      a.bounds.min[axis] +
        a.bounds.max[axis] -
        b.bounds.min[axis] -
        b.bounds.max[axis] || a.order - b.order,
  );
  const middle = Math.floor(candidates.length / 2);
  return {
    bounds,
    left: buildRayTree(candidates.slice(0, middle))!,
    right: buildRayTree(candidates.slice(middle))!,
  };
}

function meshCandidates(mesh: Mesh, order: number): Candidate[] {
  const animated =
    (mesh as Mesh & { isSkinnedMesh?: boolean }).isSkinnedMesh ||
    mesh.morphTargetInfluences?.some((value) => value !== 0);
  const geometry = mesh.geometry;
  const position = geometry.attributes.position;
  const index = geometry.index;
  const count = index?.count ?? position?.count ?? 0;
  const start = Math.max(0, geometry.drawRange.start);
  const end = Math.min(
    count,
    geometry.drawRange.start + geometry.drawRange.count,
  );
  if (
    animated ||
    Array.isArray(mesh.material) ||
    end - start < 2048 * 3 ||
    start % 3 ||
    end % 3
  ) {
    let bounds: Box3;
    if (animated) bounds = new Box3().setFromObject(mesh, true);
    else {
      if (!geometry.boundingBox) geometry.computeBoundingBox();
      bounds = geometry.boundingBox!.clone().applyMatrix4(mesh.matrixWorld);
    }
    return [{ mesh, order, bounds: bounds.expandByScalar(1e-8) }];
  }
  // Large static single-material meshes (notably terrain) retain their exact original triangles.
  // Only private CPU raycast leaves are created; no rendered geometry or GPU buffers are changed.
  const triangles: { offset: number; bounds: Box3; center: Vector3 }[] = [];
  const vertex = new Vector3();
  for (let offset = start; offset < end; offset += 3) {
    const bounds = new Box3();
    for (let corner = 0; corner < 3; corner++) {
      const i = index ? index.getX(offset + corner) : offset + corner;
      bounds.expandByPoint(vertex.fromBufferAttribute(position, i));
    }
    triangles.push({ offset, bounds, center: bounds.getCenter(new Vector3()) });
  }
  const result: Candidate[] = [];
  const split = (items: typeof triangles) => {
    const localBounds = new Box3();
    for (const triangle of items) localBounds.union(triangle.bounds);
    if (items.length > 128) {
      const size = localBounds.getSize(new Vector3());
      const axis =
        size.x >= size.y && size.x >= size.z
          ? "x"
          : size.y >= size.z
            ? "y"
            : "z";
      items.sort(
        (a, b) => a.center[axis] - b.center[axis] || a.offset - b.offset,
      );
      const middle = Math.floor(items.length / 2);
      split(items.slice(0, middle));
      split(items.slice(middle));
      return;
    }
    items.sort((a, b) => a.offset - b.offset);
    const leafGeometry = new BufferGeometry();
    for (const [name, attribute] of Object.entries(geometry.attributes))
      leafGeometry.setAttribute(name, attribute);
    leafGeometry.setIndex(
      items.flatMap(({ offset }) =>
        [0, 1, 2].map((corner) =>
          index ? index.getX(offset + corner) : offset + corner,
        ),
      ),
    );
    leafGeometry.boundingBox = localBounds.clone().expandByScalar(1e-8);
    // Keep the original sphere test identical, including under nonuniform parent transforms.
    // The tight local leaf box and world AABB provide the additional conservative pruning.
    if (!geometry.boundingSphere) geometry.computeBoundingSphere();
    leafGeometry.boundingSphere = geometry.boundingSphere!.clone();
    const leaf = new Mesh(leafGeometry, mesh.material);
    leaf.matrixWorld.copy(mesh.matrixWorld);
    leaf.matrixAutoUpdate = false;
    leaf.layers.mask = mesh.layers.mask;
    leaf.userData.sensorObjectId = objectId(mesh);
    result.push({
      mesh: leaf,
      order,
      triangleOrder: items.map(({ offset }) => offset / 3),
      bounds: localBounds
        .clone()
        .applyMatrix4(mesh.matrixWorld)
        .expandByScalar(1e-8),
    });
  };
  split(triangles);
  return result;
}

/** Bounds only prune work. Every retained surface is still Three's exact mesh intersection. */
function nearestSurface(
  root: RayTree | null,
  ray: Raycaster,
): Intersection | undefined {
  let nearest: Intersection | undefined;
  let order = Infinity;
  let triangleOrder = Infinity;
  const boxPoint = new Vector3();
  const hits: Intersection[] = [];
  const distance = (bounds: Box3) => {
    // Ray.intersectBox returns the exit when inside, which is not a safe lower bound.
    if (bounds.containsPoint(ray.ray.origin)) return 0;
    return ray.ray.intersectBox(bounds, boxPoint)
      ? boxPoint.distanceTo(ray.ray.origin)
      : Infinity;
  };
  const visit = (node: RayTree, entry: number) => {
    if (entry > (nearest?.distance ?? ray.far) + 1e-8) return;
    if ("leaves" in node) {
      for (const candidate of node.leaves) {
        if (distance(candidate.bounds) > (nearest?.distance ?? ray.far) + 1e-8)
          continue;
        hits.length = 0;
        ray.intersectObject(candidate.mesh, false, hits);
        for (const hit of hits) {
          const material = (hit.object as Mesh).material;
          if (
            !(
              Array.isArray(material)
                ? material[hit.face?.materialIndex ?? 0]
                : material
            )?.visible
          )
            continue;
          const triangle =
            candidate.triangleOrder?.[hit.faceIndex ?? 0] ?? hit.faceIndex ?? 0;
          if (
            !nearest ||
            hit.distance < nearest.distance ||
            (hit.distance === nearest.distance &&
              (candidate.order < order ||
                (candidate.order === order && triangle < triangleOrder)))
          ) {
            nearest = hit;
            order = candidate.order;
            triangleOrder = triangle;
          }
        }
      }
    } else {
      const left = distance(node.left.bounds),
        right = distance(node.right.bounds);
      if (left <= right) {
        visit(node.left, left);
        visit(node.right, right);
      } else {
        visit(node.right, right);
        visit(node.left, left);
      }
    }
  };
  if (root) visit(root, distance(root.bounds));
  return nearest;
}

/** Synthetic first-surface geometry samples, not a localization or canonical-memory claim. */
export function captureObservation(
  scene: Object3D,
  camera: PerspectiveCamera,
  timestamp: number,
  config: CaptureConfig = {},
): Observation {
  const { width = 160, height = 90, near = 0.2, far = 60 } = config;
  if (
    !Number.isFinite(timestamp) ||
    timestamp < 0 ||
    !Number.isInteger(width) ||
    !Number.isInteger(height) ||
    width < 1 ||
    height < 1 ||
    width * height > 1_048_576 ||
    !Number.isFinite(near) ||
    !Number.isFinite(far) ||
    near <= 0 ||
    far <= near
  ) {
    throw new Error("INVALID_CAPTURE_CONFIG");
  }
  scene.updateMatrixWorld(true);
  camera.updateWorldMatrix(true, false);
  camera.updateProjectionMatrix();
  const projection = camera.projectionMatrix.elements;
  const fx = (width * projection[0]) / 2;
  const fy = (height * projection[5]) / 2;
  const cx = (width * (1 - projection[8])) / 2;
  const cy = (height * (1 + projection[9])) / 2;
  const axes = [0, 1, 2].map((column) =>
    new Vector3().setFromMatrixColumn(camera.matrixWorld, column),
  );
  if (
    ![fx, fy, cx, cy, ...camera.matrixWorld.elements].every(Number.isFinite) ||
    fx <= 0 ||
    fy <= 0 ||
    axes.some((axis) => Math.abs(axis.lengthSq() - 1) > 1e-8) ||
    Math.abs(axes[0].dot(axes[1])) > 1e-8 ||
    Math.abs(axes[0].dot(axes[2])) > 1e-8 ||
    Math.abs(axes[1].dot(axes[2])) > 1e-8 ||
    Math.abs(camera.matrixWorld.determinant() - 1) > 1e-8
  ) {
    throw new Error("INVALID_CAMERA");
  }
  const observation: Observation = {
    schema: "engram.synthetic-observation.v1",
    source: "synthetic-geometry-raycast",
    frame: "factory-world",
    units: "metres",
    worldAxes: "x-right,y-up,z-front",
    timestamp,
    camera: {
      width,
      height,
      fx,
      fy,
      cx,
      cy,
      near,
      far,
      worldFromCamera: [...camera.matrixWorld.elements],
      axes: "x-right,y-up,z-backward",
      depthConvention: "optical-axis",
    },
    depth: Array(width * height).fill(null),
    worldPoints: Array(width * height).fill(null),
    objectIds: Array(width * height).fill(null),
  };
  const cameraFromWorld = new Matrix4().copy(camera.matrixWorld).invert();
  const frustum = new Frustum().setFromProjectionMatrix(
    new Matrix4().multiplyMatrices(camera.projectionMatrix, cameraFromWorld),
    camera.coordinateSystem,
    camera.reversedDepth,
  );
  // Retain too-near occluders. Range validation rejects their return after the first hit.
  frustum.planes[5].constant += camera.near + 1e-8;
  frustum.planes[4].constant += far - camera.far + 1e-8;
  const meshes: Mesh[] = [];
  const instanceMatrix = new Matrix4();
  scene.traverseVisible((object) => {
    if (!(object instanceof Mesh) || !object.layers.test(camera.layers)) return;
    for (let node: Object3D | null = object; node; node = node.parent) {
      if (node.userData.sensorIgnore === true) return;
    }
    if (object instanceof InstancedMesh) {
      // Expand once for capture, sharing geometry/material; do not test every instance per pixel.
      for (let i = 0; i < object.count; i++) {
        const candidate = new Mesh(object.geometry, object.material);
        candidate.layers.mask = object.layers.mask;
        object.getMatrixAt(i, instanceMatrix);
        candidate.matrixWorld.multiplyMatrices(
          object.matrixWorld,
          instanceMatrix,
        );
        candidate.matrixAutoUpdate = false;
        candidate.userData.sensorObjectId = objectId(object, i);
        if (frustum.intersectsObject(candidate)) meshes.push(candidate);
      }
    } else if (frustum.intersectsObject(object)) meshes.push(object);
  });
  const tree = buildRayTree(meshes.flatMap(meshCandidates));
  const ray = new Raycaster();
  ray.layers.mask = camera.layers.mask;
  const pixel = new Vector2();
  const point = new Vector3();
  const forward = camera.getWorldDirection(new Vector3());
  for (let v = 0; v < height; v++) {
    for (let u = 0; u < width; u++) {
      pixel.set((2 * (u + 0.5)) / width - 1, 1 - (2 * (v + 0.5)) / height);
      ray.setFromCamera(pixel, camera);
      ray.far = far / ray.ray.direction.dot(forward) + 1e-8;
      // Do not skip too-near occluders to fabricate a valid return behind them.
      const hit = nearestSurface(tree, ray);
      if (!hit) continue;
      const depth = -point.copy(hit.point).applyMatrix4(cameraFromWorld).z;
      const id = objectId(hit.object, hit.instanceId);
      if (!Number.isFinite(depth) || depth < near || depth > far || !id)
        continue;
      // Derive displayed world points from recorded metric depth/intrinsics, not hit.point.
      point
        .set(
          ((u + 0.5 - cx) * depth) / fx,
          (-(v + 0.5 - cy) * depth) / fy,
          -depth,
        )
        .applyMatrix4(camera.matrixWorld);
      if (!point.toArray().every(Number.isFinite)) continue;
      const index = v * width + u;
      observation.depth[index] = depth;
      observation.worldPoints[index] = point.toArray() as Point3;
      observation.objectIds[index] = id;
    }
  }
  return observation;
}

export function serializeObservation(observation: Observation): string {
  return JSON.stringify(observation);
}

export interface MapCell {
  index: Point3;
  center: Point3;
  state: "occupied" | "free";
  timestamp: number;
  objectIds: string[];
}

/** Sparse synthetic projection: an absent cell is unknown, not free. */
export class SharedMap {
  readonly voxelSize: number;
  private readonly grid = new Map<string, MapCell>();

  constructor(voxelSize = 0.4) {
    if (!Number.isFinite(voxelSize) || voxelSize <= 0)
      throw new Error("INVALID_VOXEL_SIZE");
    this.voxelSize = voxelSize;
  }

  private index(point: Point3): Point3 {
    return point.map((v) => Math.floor(v / this.voxelSize)) as Point3;
  }

  stateAt(point: Point3): "occupied" | "free" | "unknown" {
    return this.grid.get(this.index(point).join(","))?.state ?? "unknown";
  }

  cells(): MapCell[] {
    return Array.from(this.grid.entries())
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([, cell]) => ({
        ...cell,
        index: [...cell.index],
        center: [...cell.center],
        objectIds: [...cell.objectIds],
      }));
  }

  integrate(observation: Observation): void {
    if (
      !Number.isFinite(observation.timestamp) ||
      observation.timestamp < 0 ||
      observation.camera.worldFromCamera.length !== 16 ||
      !observation.camera.worldFromCamera.every(Number.isFinite) ||
      !Number.isFinite(observation.camera.near) ||
      !Number.isFinite(observation.camera.far) ||
      observation.camera.near <= 0 ||
      observation.camera.far <= observation.camera.near ||
      observation.worldPoints.length !== observation.depth.length ||
      observation.objectIds.length !== observation.depth.length
    ) {
      throw new Error("INVALID_OBSERVATION");
    }
    const frame = new Map<string, MapCell>();
    const origin = observation.camera.worldFromCamera.slice(12, 15) as Point3;
    const set = (index: Point3, state: "free" | "occupied", id?: string) => {
      const key = index.join(",");
      const existing = frame.get(key);
      // Finite ray width is not modeled: never let a neighboring ray erase a hit in this image.
      if (existing?.state === "occupied") {
        if (id && !existing.objectIds.includes(id)) existing.objectIds.push(id);
        return;
      }
      frame.set(key, {
        index: [...index],
        center: index.map((v) => (v + 0.5) * this.voxelSize) as Point3,
        state,
        timestamp: observation.timestamp,
        objectIds: id ? [id] : [],
      });
    };
    observation.worldPoints.forEach((point, i) => {
      const depth = observation.depth[i];
      const id = observation.objectIds[i];
      if (
        !point ||
        !id ||
        depth === null ||
        !Number.isFinite(depth) ||
        !point.every(Number.isFinite) ||
        depth < observation.camera.near ||
        depth > observation.camera.far
      )
        return;
      const start = point.map(
        (v, axis) =>
          origin[axis] + ((v - origin[axis]) * observation.camera.near) / depth,
      ) as Point3;
      const index = this.index(start);
      const end = this.index(point);
      const delta = point.map((v, axis) => v - start[axis]);
      const step = delta.map(Math.sign);
      const next = delta.map((d, axis) =>
        d === 0
          ? Infinity
          : ((index[axis] + (d > 0 ? 1 : 0)) * this.voxelSize - start[axis]) /
            d,
      );
      const stride = delta.map((d) =>
        d === 0 ? Infinity : this.voxelSize / Math.abs(d),
      );
      // Grid traversal touches only cells along a measured ray, stopping at its first surface.
      while (index.some((v, axis) => v !== end[axis])) {
        set(index, "free");
        const crossing = Math.min(...next);
        for (let axis = 0; axis < 3; axis++) {
          if (next[axis] <= crossing + 1e-12) {
            index[axis] += step[axis];
            next[axis] += stride[axis];
          }
        }
      }
      set(end, "occupied", id);
    });
    for (const [key, cell] of frame) {
      if ((this.grid.get(key)?.timestamp ?? -Infinity) <= cell.timestamp) {
        cell.objectIds.sort();
        this.grid.set(key, cell);
      }
    }
  }
}

export interface Feedback {
  schema: "engram.synthetic-feedback.v1";
  event_id: string;
  type: "observed-obstacle";
  source: "synthetic-geometry-raycast";
  sourceWorldSha256: string;
  observationSha256: string;
  timestamp: number;
  frame: "factory-world";
  units: "metres";
  worldAxes: "x-right,y-up,z-front";
  objectId: string;
  corridorRevisionId: string;
  visibleSurfacePoints: Point3[];
  observedBounds: { min: Point3; max: Point3 };
  voxelSize: number;
  occupiedCells: MapCell[];
  coverage: "visible-first-surfaces-only";
}

export async function createFeedback(
  observation: Observation,
  map: SharedMap,
  binding: {
    objectId: string;
    sourceWorldSha256: string;
    corridorRevisionId: string;
  },
): Promise<Feedback> {
  if (
    !/^[0-9a-f]{64}$/.test(binding.sourceWorldSha256) ||
    !binding.objectId ||
    !binding.corridorRevisionId
  ) {
    throw new Error("INVALID_FEEDBACK_BINDING");
  }
  const visibleSurfacePoints = observation.worldPoints
    .filter(
      (point, i): point is Point3 =>
        point !== null && observation.objectIds[i] === binding.objectId,
    )
    .map((point) => [...point] as Point3);
  if (!visibleSurfacePoints.length) throw new Error("UNOBSERVED_OBJECT");
  const occupiedCells = map
    .cells()
    .filter(
      (cell) =>
        cell.state === "occupied" && cell.objectIds.includes(binding.objectId),
    );
  if (!occupiedCells.length) throw new Error("OBJECT_NOT_IN_MAP");
  const min: Point3 = [Infinity, Infinity, Infinity];
  const max: Point3 = [-Infinity, -Infinity, -Infinity];
  for (const point of visibleSurfacePoints) {
    point.forEach((v, axis) => {
      min[axis] = Math.min(min[axis], v);
      max[axis] = Math.max(max[axis], v);
    });
  }
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(serializeObservation(observation)),
  );
  const observationSha256 = Array.from(new Uint8Array(digest), (value) =>
    value.toString(16).padStart(2, "0"),
  ).join("");
  return {
    schema: "engram.synthetic-feedback.v1",
    event_id: `synthetic-obstacle-${observationSha256.slice(0, 24)}-${binding.objectId}`,
    type: "observed-obstacle",
    source: observation.source,
    ...binding,
    observationSha256,
    timestamp: observation.timestamp,
    frame: observation.frame,
    units: observation.units,
    worldAxes: observation.worldAxes,
    visibleSurfacePoints,
    observedBounds: { min, max },
    voxelSize: map.voxelSize,
    occupiedCells,
    coverage: "visible-first-surfaces-only",
  };
}

/** Compact rendering buffer; the serializable observation remains the source. */
export function observationPositions(
  observation: Observation,
  objectId?: string,
): Float32Array {
  return new Float32Array(
    observation.worldPoints.flatMap((point, i) =>
      point && (objectId === undefined || observation.objectIds[i] === objectId)
        ? point
        : [],
    ),
  );
}
