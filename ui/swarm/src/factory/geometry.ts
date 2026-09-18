import * as THREE from "three";

export const mat = (color: number, metalness = 0.15, roughness = 0.62) =>
  new THREE.MeshStandardMaterial({ color, metalness, roughness });
export const materials = {
  ivory: mat(0xe5e4d8, 0.35, 0.36),
  graphite: mat(0x2e393c, 0.65, 0.36),
  steel: mat(0x9babae, 0.8, 0.27),
  concrete: mat(0xb2afa0, 0.02, 0.93),
  orange: mat(0xcb5c2e, 0.15, 0.42),
  glass: mat(0x234857, 0.62, 0.24),
  rubber: mat(0x182023, 0, 0.92),
};
export type Vec3 = [number, number, number];
export function box(
  parent: THREE.Object3D,
  size: Vec3,
  position: Vec3,
  material: THREE.Material,
  id?: string,
) {
  const mesh = new THREE.Mesh(new THREE.BoxGeometry(...size), material);
  mesh.position.set(...position);
  mesh.castShadow = mesh.receiveShadow = true;
  if (id) {
    mesh.name = id;
    mesh.userData.sensorObjectId = id;
  }
  parent.add(mesh);
  return mesh;
}
export function cylinder(
  parent: THREE.Object3D,
  radius: number,
  height: number,
  position: Vec3,
  material: THREE.Material,
) {
  const mesh = new THREE.Mesh(
    new THREE.CylinderGeometry(radius, radius, height, 24),
    material,
  );
  mesh.position.set(...position);
  mesh.castShadow = mesh.receiveShadow = true;
  parent.add(mesh);
  return mesh;
}

/** Authored rolled-steel profile, retaining the former column's outer envelope. */
export function column(
  parent: THREE.Object3D,
  size: Vec3,
  position: Vec3,
  material: THREE.Material,
  id?: string,
) {
  const [w, h, d] = size;
  const flange = Math.min(w, d) * 0.075;
  const web = flange * 0.8;
  const profile = new THREE.Shape();
  const outline = [
    [-w / 2, -d / 2],
    [w / 2, -d / 2],
    [w / 2, -d / 2 + flange],
    [web / 2, -d / 2 + flange],
    [web / 2, d / 2 - flange],
    [w / 2, d / 2 - flange],
    [w / 2, d / 2],
    [-w / 2, d / 2],
    [-w / 2, d / 2 - flange],
    [-web / 2, d / 2 - flange],
    [-web / 2, -d / 2 + flange],
    [-w / 2, -d / 2 + flange],
  ];
  outline.forEach(([x, y], i) =>
    i ? profile.lineTo(x, y) : profile.moveTo(x, y),
  );
  profile.closePath();
  const geometry = new THREE.ExtrudeGeometry(profile, {
    depth: h,
    bevelEnabled: false,
    steps: 1,
  });
  geometry.rotateX(-Math.PI / 2);
  geometry.translate(0, -h / 2, 0);
  const mesh = new THREE.Mesh(geometry, material);
  mesh.position.set(...position);
  mesh.castShadow = mesh.receiveShadow = true;
  if (id) {
    mesh.name = id;
    mesh.userData.sensorObjectId = id;
  }
  parent.add(mesh);
  return mesh;
}
export function beam(
  parent: THREE.Object3D,
  a: Vec3,
  b: Vec3,
  width: number,
  material: THREE.Material,
) {
  const av = new THREE.Vector3(...a),
    bv = new THREE.Vector3(...b);
  const mesh = box(
    parent,
    [width, av.distanceTo(bv), width],
    av.clone().add(bv).multiplyScalar(0.5).toArray(),
    material,
  );
  mesh.quaternion.setFromUnitVectors(
    new THREE.Vector3(0, 1, 0),
    bv.sub(av).normalize(),
  );
  return mesh;
}
export function edge(
  parent: THREE.Object3D,
  geometry: THREE.BufferGeometry,
  color = 0x62777c,
  opacity = 1,
) {
  const mesh = new THREE.LineSegments(
    new THREE.EdgesGeometry(geometry, 20),
    new THREE.LineBasicMaterial({ color, transparent: true, opacity }),
  );
  mesh.userData.sensorIgnore = true;
  parent.add(mesh);
  return mesh;
}

export function makeContainer(
  parent: THREE.Object3D,
  x: number,
  z: number,
  color = 0x9dada9,
) {
  const g = new THREE.Group();
  g.position.set(x, 0, z);
  parent.add(g);
  const paint = mat(color, 0.35, 0.66);
  box(g, [12.2, 2.8, 2.45], [0, 1.4, 0], paint);
  for (let i = 0; i < 37; i++)
    for (const side of [-1, 1])
      box(
        g,
        [0.045, 2.48, 0.085],
        [-5.75 + i * 0.32, 1.39, side * 1.24],
        paint,
      );
  for (const x1 of [-6.05, 6.05])
    for (const z1 of [-1.2, 1.2])
      box(g, [0.14, 2.85, 0.14], [x1, 1.43, z1], materials.steel);
  return g;
}

export interface FactoryPlan {
  revision_id: string;
  halls: { id: string; center_m: Vec3; size_m: Vec3 }[];
  solar: { id: string; center_m: Vec3; size_m: Vec3 }[];
  inspection: { id: string; center_m: Vec3; size_m: Vec3 };
  footing: { id: string; center_m: Vec3; size_m: Vec3 };
  corridor: {
    id: string;
    width_m: number;
    height_m: number;
    path_xz_m: [number, number][];
  };
  junction: { id: string; position_xz_m: [number, number]; size_m: Vec3 };
  [key: string]: unknown;
}

export function hall(
  parent: THREE.Object3D,
  spec: FactoryPlan["halls"][number],
) {
  const root = new THREE.Group();
  root.name = spec.id;
  parent.add(root);
  const [x, , z] = spec.center_m,
    [w, h, d] = spec.size_m;
  const phases: { object: THREE.Object3D; at: number }[] = [];
  const add = (object: THREE.Object3D, at: number) => {
    phases.push({ object, at });
    return object;
  };
  add(
    box(root, [w + 1.2, 0.24, d + 1.2], [x, 0.1, z], materials.concrete),
    0.01,
  );
  for (let row = 0; row <= 6; row++) {
    const zz = z - d / 2 + (row * d) / 6;
    for (const s of [-1, 1]) {
      add(
        column(
          root,
          [0.5, h, 0.5],
          [x + s * (w / 2 - 0.3), h / 2, zz],
          materials.graphite,
        ),
        0.08 + row * 0.05,
      );
      add(
        box(
          root,
          [1.1, 0.2, 1.1],
          [x + s * (w / 2 - 0.3), 0.23, zz],
          materials.steel,
        ),
        0.05,
      );
    }
    add(
      box(root, [w, 0.55, 0.28], [x, h - 0.3, zz], materials.graphite),
      0.24 + row * 0.04,
    );
    add(
      box(root, [w, 0.18, 0.2], [x, h - 2.1, zz], materials.graphite),
      0.24 + row * 0.04,
    );
    for (let col = 0; col < 8; col++)
      add(
        beam(
          root,
          [x - w / 2 + (col * w) / 8, h - (col % 2 ? 0.3 : 2.1), zz],
          [x - w / 2 + ((col + 1) * w) / 8, h - (col % 2 ? 2.1 : 0.3), zz],
          0.11,
          materials.steel,
        ),
        0.28 + row * 0.04,
      );
  }
  for (let i = 0; i < 12; i++) {
    const zz = z - d / 2 + ((i + 0.5) * d) / 12;
    // Overlapping sheet edges close the roof and wall seams after installation.
    add(
      box(
        root,
        [w + 0.6, 0.16, d / 12 + 0.015],
        [x, h + 0.02, zz],
        materials.ivory,
      ),
      0.65 + i * 0.017,
    );
    for (const s of [-1, 1]) {
      add(
        box(
          root,
          [0.16, h, d / 12 + 0.015],
          [x + (s * w) / 2, h / 2, zz],
          materials.ivory,
        ),
        0.7 + i * 0.015,
      );
      add(
        box(
          root,
          [0.2, 0.5, d / 12 - 0.12],
          [x + (s * w) / 2, 3.1, zz],
          materials.graphite,
        ),
        0.7 + i * 0.015,
      );
    }
  }
  for (const side of [-1, 1]) {
    add(
      box(
        root,
        [w, h - 2.8, 0.15],
        [x, (h - 2.8) / 2, z + (side * d) / 2],
        materials.ivory,
      ),
      0.92,
    );
    add(
      box(
        root,
        [w, 1.2, 0.18],
        [x, h - 2.2, z + side * (d / 2 + 0.08)],
        materials.glass,
      ),
      0.94,
    );
    add(
      box(
        root,
        [w, 1.6, 0.2],
        [x, h - 0.8, z + side * (d / 2 + 0.08)],
        materials.ivory,
      ),
      0.95,
    );
    for (const door of [-1, 1]) {
      add(
        box(
          root,
          [5.2, 5.2, 0.2],
          [x + door * 10, 2.6, z + side * (d / 2 + 0.1)],
          materials.graphite,
        ),
        0.93,
      );
      for (const post of [-1, 1])
        add(
          cylinder(
            root,
            0.12,
            1.2,
            [x + door * 10 + post * 3, 0.6, z + side * (d / 2 + 1)],
            materials.orange,
          ),
          0.94,
        );
    }
  }
  for (let i = 0; i < 8; i++) {
    const xx = x - 15 + (i % 4) * 10,
      zz = z - 12 + Math.floor(i / 4) * 24;
    add(box(root, [3.2, 1.4, 4], [xx, h + 0.8, zz], materials.steel), 0.96);
    for (let j = 0; j < 2; j++)
      add(
        cylinder(
          root,
          0.85,
          0.15,
          [xx, h + 1.56, zz - 1 + j * 2],
          materials.graphite,
        ),
        0.96,
      );
  }
  return {
    root,
    update(p: number) {
      for (const piece of phases) piece.object.visible = p >= piece.at;
    },
  };
}

export function corridor(
  parent: THREE.Object3D,
  path: [number, number][],
  width: number,
  material: THREE.Material,
  height: number,
) {
  const g = new THREE.Group();
  parent.add(g);
  const segments: {
    mesh: THREE.Mesh;
    length: number;
    start: number;
    a: [number, number];
    b: [number, number];
  }[] = [];
  let total = 0;
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1],
      b = path[i],
      length = Math.hypot(b[0] - a[0], b[1] - a[1]);
    // The native CAD corridor extends half its width beyond both endpoints.
    const mesh = box(
      g,
      [width, height, length + width],
      [(a[0] + b[0]) / 2, height / 2, (a[1] + b[1]) / 2],
      material,
    );
    mesh.rotation.y = Math.atan2(b[0] - a[0], b[1] - a[1]);
    segments.push({ mesh, length, start: total, a, b });
    total += length;
  }
  return {
    root: g,
    total,
    point(fraction: number): Vec3 {
      const distance = Math.max(0, Math.min(1, fraction)) * total;
      const seg =
        segments.find((s) => s.start + s.length >= distance) ??
        segments[segments.length - 1];
      const p = Math.min(1, (distance - seg.start) / seg.length);
      return [
        seg.a[0] + (seg.b[0] - seg.a[0]) * p,
        height,
        seg.a[1] + (seg.b[1] - seg.a[1]) * p,
      ];
    },
    reveal(fraction: number) {
      for (const s of segments) {
        const p = Math.max(
          0,
          Math.min(1, (fraction * total - s.start) / s.length),
        );
        s.mesh.visible = p > 0;
        s.mesh.scale.z = (s.length * p + width) / (s.length + width);
        s.mesh.position.x = s.a[0] + ((s.b[0] - s.a[0]) * p) / 2;
        s.mesh.position.z = s.a[1] + ((s.b[1] - s.a[1]) * p) / 2;
      }
    },
  };
}
