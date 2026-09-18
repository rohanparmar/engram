import * as THREE from "three";

type Point3 = [number, number, number];
type Bounds = { minX: number; maxX: number; minZ: number; maxZ: number };

export interface CorridorBuildInput {
  path: readonly (readonly [number, number])[];
  width: number;
  height: number;
  revisionId: string;
}

export interface CorridorSpan {
  bounds: Bounds;
  center: Point3;
  size: Point3;
}

export interface CorridorPiece {
  id: string;
  center: Point3;
  heading: number;
  carrierCenter: Point3;
  mesh: THREE.Mesh<THREE.BoxGeometry>;
}

export interface CorridorPlacement {
  segmentId: string;
  index: number;
  center: Point3;
  supportContactY: number;
  heading: number;
  carrierCenter: Point3;
  phase: "transfer" | "lowering";
}

const TILE = 2;

/** Same ground-based box as the accepted native CAD junction, in world metres. */
export function createCorridorJunction(
  spec: {
    id: string;
    position_xz_m: readonly [number, number];
    size_m: readonly [number, number, number];
  },
  revisionId: string,
  material: THREE.Material,
) {
  if (
    !spec.id ||
    !revisionId ||
    spec.position_xz_m.length !== 2 ||
    spec.size_m.length !== 3 ||
    !spec.position_xz_m.every(Number.isFinite) ||
    !spec.size_m.every((v) => Number.isFinite(v) && v > 0)
  )
    throw new Error("Invalid CAD junction");
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(...spec.size_m), material);
  mesh.position.set(
    spec.position_xz_m[0],
    spec.size_m[1] / 2,
    spec.position_xz_m[1],
  );
  mesh.name = spec.id;
  mesh.userData.sensorObjectId = spec.id;
  mesh.userData.revisionId = revisionId;
  mesh.castShadow = mesh.receiveShadow = true;
  return mesh;
}

/** Opposed handling poses for existing film robots; no dynamics or authority. */
export function corridorHandlingPose(piece: CorridorPlacement) {
  const yaw = piece.heading + Math.PI / 2;
  const dx = Math.sin(yaw),
    dz = Math.cos(yaw);
  const gripPoint: Point3 = [
    piece.center[0] + dx * 1.02 - dz * 0.96,
    2 * piece.center[1] - piece.supportContactY + 0.065,
    piece.center[2] + dz * 1.02 + dx * 0.96,
  ];
  // Approach the leading outer corner: the wider lift straddles that corner
  // instead of overlapping the slab. Its short chassis axis faces the load,
  // retaining the pinned arm's .675 m reach even at ground-level placement.
  const outward = yaw - Math.PI / 4;
  const approach = Math.PI / 2,
    reach = 0.675;
  return {
    carrier: {
      center: [
        piece.carrierCenter[0] - dx * 1.22,
        0,
        piece.carrierCenter[2] - dz * 1.22,
      ] as Point3,
      yaw,
    },
    lift: {
      center: [
        gripPoint[0] + Math.sin(outward) * reach,
        0,
        gripPoint[2] + Math.cos(outward) * reach,
      ] as Point3,
      yaw: outward + Math.PI - approach,
      localGrip: [
        Math.sin(approach) * reach,
        gripPoint[1],
        Math.cos(approach) * reach,
      ] as Point3,
    },
    gripPoint,
  };
}

function cappedSpan(
  a: readonly number[],
  b: readonly number[],
  width: number,
  height: number,
): CorridorSpan {
  const bounds = {
    minX: Math.min(a[0], b[0]) - width / 2,
    maxX: Math.max(a[0], b[0]) + width / 2,
    minZ: Math.min(a[1], b[1]) - width / 2,
    maxZ: Math.max(a[1], b[1]) + width / 2,
  };
  return {
    bounds,
    center: [(a[0] + b[0]) / 2, height / 2, (a[1] + b[1]) / 2],
    size: [bounds.maxX - bounds.minX, height, bounds.maxZ - bounds.minZ],
  };
}

/** Authored, seek-safe timelapse. First/last capped runs already exist.
 * Exact 2 m square pieces partition the remaining CAD union; no scale reveal.
 * The caller supplies its existing carrier/tool, not another robot instance.
 */
export function createCorridorBuild(
  input: CorridorBuildInput,
  options: { material?: THREE.Material; bedHeight?: number } = {},
) {
  const { path, width, height, revisionId } = input;
  const bedHeight = options.bedHeight ?? 0.9;
  if (
    path.length < 4 ||
    !revisionId ||
    !Number.isFinite(width) ||
    width <= 0 ||
    !Number.isFinite(height) ||
    height <= 0 ||
    !Number.isFinite(bedHeight) ||
    bedHeight <= 0 ||
    path.some((p) => p.length !== 2 || p.some((n) => !Number.isFinite(n)))
  )
    throw new Error("Invalid corridor dimensions or identity");
  const spans = path.slice(1).map((b, i) => {
    const a = path[i];
    if ((a[0] === b[0]) === (a[1] === b[1]))
      throw new Error("Corridor legs must be nonzero and axis-aligned");
    return cappedSpan(a, b, width, height);
  });
  const unchangedSpans = [spans[0], spans[spans.length - 1]];
  const changed = spans.slice(1, -1);
  const origin = changed[0].bounds;
  for (const s of changed) {
    if (
      [
        (s.bounds.minX - origin.minX) / TILE,
        (s.bounds.maxX - origin.minX) / TILE,
        (s.bounds.minZ - origin.minZ) / TILE,
        (s.bounds.maxZ - origin.minZ) / TILE,
      ].some((n) => !Number.isInteger(n))
    )
      throw new Error("Changed corridor must align to the 2 m tile grid");
  }
  if (
    changed.reduce((area, s) => area + s.size[0] * s.size[2], 0) /
      (TILE * TILE) >
    10000
  )
    throw new Error("Corridor tile capacity exceeded");
  const placements: {
    center: Point3;
    heading: number;
    carrierCenter: Point3;
  }[] = [];
  const seen = new Set<string>();
  for (let leg = 0; leg < changed.length; leg++) {
    const s = changed[leg],
      a = path[leg + 1],
      b = path[leg + 2];
    const dx = Math.sign(b[0] - a[0]),
      dz = Math.sign(b[1] - a[1]);
    const centers: [number, number][] = [];
    for (let x = s.bounds.minX + TILE / 2; x < s.bounds.maxX; x += TILE)
      for (let z = s.bounds.minZ + TILE / 2; z < s.bounds.maxZ; z += TILE)
        centers.push([x, z]);
    centers.sort(
      (p, q) =>
        (p[0] - q[0]) * dx + (p[1] - q[1]) * dz || p[0] - q[0] || p[1] - q[1],
    );
    for (const [x, z] of centers) {
      let existing = false;
      for (const { bounds: r } of unchangedSpans) {
        const overlap =
          Math.max(0, Math.min(x + 1, r.maxX) - Math.max(x - 1, r.minX)) *
          Math.max(0, Math.min(z + 1, r.maxZ) - Math.max(z - 1, r.minZ));
        if (overlap !== 0 && overlap !== TILE * TILE)
          throw new Error("Unchanged corridor cuts through a tile");
        existing ||= overlap > 0;
      }
      const key = `${x},${z}`;
      if (existing || seen.has(key)) continue;
      seen.add(key);
      placements.push({
        center: [x, height / 2, z],
        heading: Math.atan2(dx, dz),
        carrierCenter: [x - dz * 3, 0, z + dx * 3],
      });
    }
  }
  if (!placements.length) throw new Error("Corridor has no changed pieces");
  const root = new THREE.Group();
  root.name = `${revisionId}:corridor-build`;
  const material =
    options.material ??
    new THREE.MeshStandardMaterial({ color: 0xabb5b0, roughness: 0.92 });
  const geometry = new THREE.BoxGeometry(TILE, height, TILE);
  const edgeGeometry = new THREE.EdgesGeometry(geometry);
  const edgeMaterial = new THREE.LineBasicMaterial({ color: 0x687a78 });
  const segments: CorridorPiece[] = placements.map((p, i) => {
    const id = `${revisionId}:corridor-piece-${String(i + 1).padStart(4, "0")}`;
    const mesh = new THREE.Mesh(geometry, material);
    mesh.name = id;
    mesh.userData.sensorObjectId = id;
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    const edges = new THREE.LineSegments(edgeGeometry, edgeMaterial);
    edges.userData.sensorIgnore = true;
    mesh.add(edges);
    root.add(mesh);
    return { ...p, id, mesh };
  });
  let completedCount = 0;
  let activePose: CorridorPlacement | null = null;
  function update(progress: number) {
    if (!Number.isFinite(progress))
      throw new Error("Non-finite corridor progress");
    const position = THREE.MathUtils.clamp(progress, 0, 1) * segments.length;
    completedCount = Math.floor(position);
    activePose = null;
    for (let i = 0; i < segments.length; i++) {
      segments[i].mesh.position.set(...segments[i].center);
      segments[i].mesh.visible = i < completedCount;
    }
    if (completedCount < segments.length) {
      const piece = segments[completedCount],
        fraction = position - completedCount;
      const transfer = THREE.MathUtils.smoothstep(fraction, 0, 0.4);
      const lower = THREE.MathUtils.smoothstep(fraction, 0.4, 1);
      // Keep the underside on the bed during transfer; the caller's existing
      // placement tool supports that underside while it lowers beside the bed.
      const center: Point3 = [
        THREE.MathUtils.lerp(piece.carrierCenter[0], piece.center[0], transfer),
        height / 2 + bedHeight * (1 - lower),
        THREE.MathUtils.lerp(piece.carrierCenter[2], piece.center[2], transfer),
      ];
      piece.mesh.visible = true;
      piece.mesh.position.set(...center);
      activePose = {
        segmentId: piece.id,
        index: completedCount,
        center,
        supportContactY: center[1] - height / 2,
        heading: piece.heading,
        carrierCenter: [...piece.carrierCenter],
        phase: fraction < 0.4 ? "transfer" : "lowering",
      };
    }
  }
  update(0);
  return {
    root,
    segments,
    unchangedSpans,
    update,
    get completedCount() {
      return completedCount;
    },
    get activePose() {
      return activePose;
    },
    dispose() {
      root.removeFromParent();
      geometry.dispose();
      edgeGeometry.dispose();
      edgeMaterial.dispose();
      if (!options.material) material.dispose();
    },
  };
}
