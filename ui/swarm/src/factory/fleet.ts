import * as THREE from "three";
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js";

/** Authored concept instances, not independently executing agents. */
export type RobotRole =
  "carrier" | "lift" | "fastener" | "surveyor" | "service";
export interface RobotRecord {
  id: string;
  role: RobotRole;
  rendering: "hero" | "instanced";
  worksite: string;
  pose: { x: number; y: number; z: number; yaw: number };
  activity: string;
  workpieceId?: string;
}

export interface WorkpieceRecord {
  id: string;
  task: CrewTask;
  position: { x: number; y: number; z: number };
  yaw: number;
  supportIds: string[];
}

type Color = "ivory" | "graphite" | "metal" | "orange" | "blue";
type Shape = "box" | "rounded" | "wheel" | "disc";
type Motion =
  | "fixed"
  | "wheel"
  | "mast"
  | "tool"
  | "fasten"
  | "scanner"
  | "deck"
  | "arm-lower"
  | "arm-upper"
  | "elbow";
type Part = {
  shape: Shape;
  color: Color;
  at: [number, number, number];
  size: [number, number, number];
  motion: Motion;
  matrix: THREE.Matrix4;
};
type Bay = {
  x: number;
  z: number;
  yaw: number;
  phase: number;
  supplyLane: boolean;
  crewIndex: number;
};
export type CrewTask =
  "frame-assembly" | "duct-fabrication" | "solar-assembly" | "service-overhaul";
type Crew = {
  x: number;
  z: number;
  yaw: number;
  phase: number;
  hall: boolean;
  task: CrewTask;
};
const tasks = {
  "frame-assembly": { height: 1.45, stroke: 0.38, period: 24 },
  "duct-fabrication": { height: 1.28, stroke: 0.28, period: 30 },
  "solar-assembly": { height: 1.1, stroke: 0.22, period: 18 },
  "service-overhaul": { height: 1.08, stroke: 0.16, period: 36 },
} satisfies Record<
  CrewTask,
  { height: number; stroke: number; period: number }
>;
const roles: RobotRole[] = [
  "carrier",
  "fastener",
  "lift",
  "surveyor",
  "service",
];
const heroRoles: RobotRole[] = [
  "carrier",
  "carrier",
  "lift",
  "lift",
  "surveyor",
  "fastener",
  "service",
  "fastener",
];
const heroIds = [
  "hero-carrier-a",
  "hero-carrier-b",
  "hero-lift-a",
  "hero-lift-b",
  "hero-surveyor",
  "hero-marker",
  "hero-service",
  "hero-fastener",
];

function partsFor(role: RobotRole | CrewTask): Part[] {
  const parts: Part[] = [];
  const add = (
    color: Color,
    at: Part["at"],
    size: Part["size"],
    shape: Shape = "box",
    motion: Motion = "fixed",
  ) => {
    const matrix = new THREE.Matrix4().compose(
      new THREE.Vector3(...at),
      new THREE.Quaternion(),
      new THREE.Vector3(...size),
    );
    parts.push({ color, at, size, shape, motion, matrix });
  };
  if (role in tasks) {
    const benchHeight = tasks[role as CrewTask].height;
    for (const x of [-0.95, 0.95]) {
      add("graphite", [x, 0.075, 0], [0.8, 0.15, 0.9]);
      add(
        "graphite",
        [x, (benchHeight - 0.05) / 2, 0],
        [0.18, benchHeight - 0.35, 0.18],
      );
      add("metal", [x, 1.93, 0], [0.12, 0.45, 0.12], "disc", "mast");
      add("graphite", [x, 2.215, 0], [0.58, 0.12, 1.12], "box", "mast");
      add("orange", [x, 2.225, 0.55], [0.28, 0.055, 0.025], "box", "mast");
    }
    // One shared structural cassette, continuously supported by the two jigs
    // and the opposing lift forks. The crew's tools follow this same stroke.
    if (role === "frame-assembly") {
      // Open steel frame: weld/fasten stations surround a shared fabrication jig.
      for (const z of [-0.5, 0.5])
        add("metal", [0, 2.365, z], [4.8, 0.18, 0.2], "box", "mast");
      for (const x of [-2.3, 0, 2.3])
        add("metal", [x, 2.365, 0], [0.2, 0.18, 1.2], "box", "mast");
    } else if (role === "solar-assembly") {
      add("metal", [0, 2.365, 0], [3.3, 0.18, 1.2], "box", "mast");
      add("blue", [0, 2.465, 0], [3.12, 0.02, 1.06], "box", "mast");
      for (const x of [-1.04, -0.52, 0, 0.52, 1.04])
        add("metal", [x, 2.478, 0], [0.015, 0.006, 1.06], "box", "mast");
    } else if (role === "duct-fabrication") {
      // Open folded duct, with ribs and a visible cavity rather than a flat panel.
      add("metal", [0, 2.365, 0], [3.3, 0.18, 1.2], "box", "mast");
      for (const z of [-0.56, 0.56])
        add("metal", [0, 2.63, z], [3.3, 0.36, 0.07], "box", "mast");
      for (const x of [-1.4, -0.7, 0, 0.7, 1.4])
        add("graphite", [x, 2.465, 0], [0.045, 0.035, 1.17], "box", "mast");
    } else {
      add("graphite", [0, 2.365, 0], [3.3, 0.18, 1.2], "box", "mast");
      for (const x of [-1.2, -0.6, 0, 0.6, 1.2]) {
        add("blue", [x, 2.415, 0], [0.5, 0.08, 0.82], "box", "mast");
        add("orange", [x, 2.465, 0.36], [0.2, 0.02, 0.08], "box", "mast");
      }
    }
    return parts;
  }
  // Low fabricated chassis with small replaceable panels, not a white cart.
  add("graphite", [0, 0.43, 0], [1.04, 0.24, 1.48], "rounded");
  add("graphite", [0, 0.61, -0.12], [0.98, 0.2, 1.18], "rounded");
  for (const x of [-0.49, 0.49])
    add("ivory", [x, 0.61, -0.2], [0.045, 0.19, 0.84], "rounded");
  add("metal", [0, 0.735, 0], [1.02, 0.05, 1.3]);
  for (const x of [-0.59, 0.59]) {
    for (const z of [-0.47, 0.47]) {
      add("graphite", [x, 0.255, z], [0.18, 0.51, 0.51], "wheel", "wheel");
      add("metal", [x * 1.06, 0.255, z], [0.195, 0.31, 0.31], "wheel", "wheel");
      add(
        "graphite",
        [x * 1.08, 0.255, z],
        [0.2, 0.14, 0.14],
        "wheel",
        "wheel",
      );
      // A shallow tread bar makes actual wheel rotation visible at crew scale.
      add("graphite", [x, 0.255, z], [0.2, 0.48, 0.08], "box", "wheel");
    }
  }
  for (const z of [-0.78, 0.78]) {
    add("graphite", [0, 0.43, z], [1.12, 0.13, 0.12]);
    for (const x of [-0.37, 0.37])
      add("orange", [x, 0.58, z * 0.86], [0.13, 0.035, 0.035]);
  }
  add("blue", [0, 0.59, 0.668], [0.22, 0.055, 0.045]);

  if (role === "carrier") {
    // The panel stays supported by the lift deck throughout its bay cycle.
    add("graphite", [0, 0.88, 0], [0.88, 0.12, 1.2], "box", "deck");
    for (const x of [-0.39, 0.39])
      add("orange", [x, 0.98, 0], [0.09, 0.14, 1.25], "box", "deck");
    add("metal", [0, 1.1, 0], [0.99, 0.1, 1.27], "box", "deck");
    for (const x of [-0.28, 0, 0.28])
      add("graphite", [x, 1.16, 0], [0.06, 0.035, 1.16], "box", "deck");
    add("ivory", [0, 0.86, -0.58], [0.65, 0.14, 0.15], "rounded");
  } else if (role === "lift") {
    for (const x of [-0.33, 0.33]) {
      add("graphite", [x, 0.98, -0.4], [0.14, 0.58, 0.16]);
      add("metal", [x, 1.87, -0.4], [0.07, 0.65, 0.09], "box", "mast");
      add("metal", [x, 2.13, 0.13], [0.1, 0.12, 1.14], "box", "mast");
    }
    add("ivory", [0, 0.82, -0.49], [0.78, 0.24, 0.34], "rounded");
    add("metal", [0, 2.22, 0.25], [1.02, 0.11, 1.0], "box", "mast");
  } else if (role === "fastener") {
    add("graphite", [0, 0.79, -0.22], [0.42, 0.12, 0.42], "disc");
    add("metal", [0, 0.82, -0.22], [0.3, 0.2, 0.3], "wheel");
    add("ivory", [0, 0, 0], [0.14, 1.25, 0.14], "disc", "arm-lower");
    add("graphite", [0, 0, 0], [0.12, 1.25, 0.12], "disc", "arm-upper");
    add("metal", [0, 0, 0], [0.21, 0.25, 0.25], "wheel", "elbow");
    add("graphite", [0, 2.84, 1.25], [0.22, 0.2, 0.2], "rounded", "fasten");
    add("metal", [0, 2.65, 1.25], [0.075, 0.3, 0.075], "disc", "fasten");
  } else if (role === "surveyor") {
    add("metal", [0, 1.02, 0], [0.075, 0.56, 0.075], "disc");
    add("ivory", [0, 1.32, 0], [0.35, 0.15, 0.27], "rounded");
    add("blue", [0, 1.32, 0.15], [0.26, 0.07, 0.045]);
    add("graphite", [0, 1.46, 0], [0.23, 0.13, 0.23], "disc", "scanner");
    add("orange", [0.08, 1.46, 0], [0.055, 0.025, 0.1], "box", "scanner");
  } else {
    add("ivory", [0, 0.9, -0.28], [0.86, 0.28, 0.54], "rounded");
    add("blue", [0, 0.92, 0.02], [0.55, 0.12, 0.03]);
    for (const x of [-0.31, 0, 0.31]) {
      add("graphite", [x, 1.03, 0.45], [0.25, 0.36, 0.39]);
      add("orange", [x, 1.2, 0.45], [0.1, 0.025, 0.1]);
    }
    add("metal", [0, 1.35, 0.45], [0.84, 0.08, 0.44], "box", "tool");
  }
  return parts;
}

/** Instanced background work bays; root separately owns all eight hero meshes. */
export function createFleet(scene: THREE.Scene) {
  const group = new THREE.Group();
  group.name = "authored-background-fleet";
  scene.add(group);
  const registry: RobotRecord[] = heroIds.map((id, index) => ({
    id,
    role: heroRoles[index],
    rendering: "hero",
    worksite: "hero-corridor",
    pose: { x: 0, y: 0, z: 0, yaw: 0 },
    activity: "externally-choreographed",
  }));
  const bays: Bay[] = [];
  const crews: Crew[] = [];
  const workpieces: WorkpieceRecord[] = [];
  const addRobot = (
    x: number,
    z: number,
    yaw: number,
    worksite: string,
    role: RobotRole,
    crewIndex = -1,
  ) => {
    const index = bays.length;
    bays.push({
      x,
      z,
      yaw,
      phase: crewIndex < 0 ? 0 : crews[crewIndex].phase,
      supplyLane: crewIndex < 0,
      crewIndex,
    });
    registry.push({
      id: `fleet-${String(index + 9).padStart(4, "0")}`,
      role,
      rendering: "instanced",
      worksite,
      pose: { x, y: 0, z, yaw },
      activity: "staged",
      ...(crewIndex < 0 ? {} : { workpieceId: workpieces[crewIndex].id }),
    });
  };
  const crewLayout: [RobotRole, number, number][] = [
    ["lift", -2.25, 0],
    ["lift", 2.25, 0],
    ["fastener", 0, -1.85],
    ["fastener", 0, 1.85],
    ["carrier", -2.6, -3.1],
    ["surveyor", 2.6, -3.1],
    ["service", -2.6, 3.1],
    ["carrier", 2.6, 3.1],
  ];
  const addCrew = (
    x: number,
    z: number,
    worksite: string,
    hall = false,
    task: CrewTask = "frame-assembly",
    orientation = 0,
  ) => {
    const index = crews.length;
    const yaw = orientation;
    crews.push({ x, z, yaw, phase: ((index * 11) % 37) / 37, hall, task });
    const id = `crew-workpiece-${String(index + 1).padStart(3, "0")}`;
    const part: WorkpieceRecord = {
      id,
      task,
      position: { x, y: 2.365, z },
      yaw,
      supportIds: [`${id}-jig-a`, `${id}-jig-b`],
    };
    workpieces.push(part);
    for (const [baseRole, dx, dz] of crewLayout) {
      const role =
        task === "service-overhaul" &&
        (baseRole === "carrier" || (baseRole === "fastener" && dz > 0))
          ? "service"
          : baseRole;
      addRobot(
        x + Math.cos(yaw) * dx + Math.sin(yaw) * dz,
        z - Math.sin(yaw) * dx + Math.cos(yaw) * dz,
        yaw + Math.atan2(-dx, -dz),
        worksite,
        role,
        index,
      );
      if (role === "lift")
        part.supportIds.push(registry[registry.length - 1].id);
    }
  };
  // Two assembly lines flank a nine-metre logistics aisle in each hall.
  // The larger steel subframes make the work legible above each mixed crew.
  // Displaced crews keep their identities in separated material-fabrication yards.
  let hallIndex = 0;
  for (const z of [-42, 35])
    for (const x of [-84, -28, 28, 84]) {
      for (let row = 0; row < 5; row++)
        for (let col = 0; col < 2; col++) {
          const task: CrewTask =
            (col + hallIndex) % 3 === 0 ? "duct-fabrication" : "frame-assembly";
          addCrew(
            x + (col === 0 ? -9.5 : 9.5),
            z + (row - 2) * 9.4,
            `hall-${x}-${z}`,
            true,
            task,
            (task === "duct-fabrication" ? Math.PI / 2 : 0) +
              (row % 2) * Math.PI,
          );
        }
      hallIndex++;
    }
  // Seven distinct rear material yards, each with working room and a wide
  // logistics gap to its neighbour, rather than a continuous parked formation.
  for (let cell = 0; cell < 112; cell++)
    addCrew(
      -260 + Math.floor(cell / 16) * 80 + ((cell % 4) - 1.5) * 9.8,
      -115 + (Math.floor((cell % 16) / 4) - 1.5) * 9.8,
      "prefabrication-yard",
      false,
      cell % 3 === 0 ? "duct-fabrication" : "frame-assembly",
      Math.PI / 2,
    );
  for (let cell = 0; cell < 32; cell++)
    addCrew(
      235.5 + (cell % 2) * 11,
      -90 + Math.floor(cell / 2) * 10,
      "solar-support",
      false,
      "solar-assembly",
      cell % 2 ? Math.PI : 0,
    );
  for (const x of [117.5, 122.5])
    for (let row = 0; row < 32; row++)
      addRobot(x, -92 + row * 4.5, 0, "solar-supply-lane", "carrier");
  for (let cell = 0; cell < 23; cell++)
    addCrew(
      -185 + (cell % 3) * 12,
      90 + Math.floor(cell / 3) * 12,
      "service-reserve",
      false,
      "service-overhaul",
      ((cell % 3) * Math.PI) / 2,
    );

  const geometries: Record<Shape, THREE.BufferGeometry> = {
    box: new THREE.BoxGeometry(1, 1, 1),
    rounded: new RoundedBoxGeometry(1, 1, 1, 1, 0.1),
    wheel: new THREE.CylinderGeometry(0.5, 0.5, 1, 16).rotateZ(Math.PI / 2),
    disc: new THREE.CylinderGeometry(0.5, 0.5, 1, 12),
  };
  const materials: Record<Color, THREE.MeshStandardMaterial> = {
    ivory: new THREE.MeshStandardMaterial({
      color: 0xd8d8cd,
      roughness: 0.52,
      metalness: 0.2,
    }),
    graphite: new THREE.MeshStandardMaterial({
      color: 0x252c30,
      roughness: 0.76,
      metalness: 0.24,
    }),
    metal: new THREE.MeshStandardMaterial({
      color: 0x919c9f,
      roughness: 0.36,
      metalness: 0.78,
    }),
    orange: new THREE.MeshStandardMaterial({
      color: 0xe88c37,
      roughness: 0.46,
      metalness: 0.15,
    }),
    blue: new THREE.MeshStandardMaterial({
      color: 0x354f65,
      roughness: 0.29,
      metalness: 0.4,
    }),
  };
  const templates = Object.fromEntries(
    Array.from(
      new Set<RobotRole | CrewTask>([
        ...roles,
        ...(Object.keys(tasks) as CrewTask[]),
      ]),
      (role) => [role, partsFor(role)],
    ),
  ) as Record<RobotRole | CrewTask, Part[]>;
  const instanceRoles: (RobotRole | CrewTask)[] = [
    ...registry.slice(8).map((record) => record.role),
    ...crews.map((crew) => crew.task),
  ];
  type Batch = {
    mesh: THREE.InstancedMesh;
    entries: { robot: number; part: Part }[];
  };
  const batches = new Map<string, Batch>();
  for (let robot = 0; robot < instanceRoles.length; robot++) {
    for (const part of templates[instanceRoles[robot]]) {
      const key = `${part.shape}-${part.color}`;
      let batch = batches.get(key);
      if (!batch) {
        // Count once before allocating the fixed-size GPU instance buffer.
        const count = instanceRoles.reduce(
          (sum, role) =>
            sum +
            templates[role].filter(
              (p) => p.shape === part.shape && p.color === part.color,
            ).length,
          0,
        );
        const mesh = new THREE.InstancedMesh(
          geometries[part.shape],
          materials[part.color],
          count,
        );
        mesh.name = `fleet-${key}`;
        mesh.castShadow = true;
        mesh.receiveShadow = true;
        mesh.frustumCulled = false;
        mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
        group.add(mesh);
        batch = { mesh, entries: [] };
        batches.set(key, batch);
      }
      batch.entries.push({ robot, part });
    }
  }
  const roots = instanceRoles.map(() => new THREE.Matrix4());
  const travel = new Float64Array(instanceRoles.length);
  const cycles = new Float64Array(instanceRoles.length);
  const workingHeight = new Float64Array(instanceRoles.length);
  const scratch = new THREE.Object3D();
  const matrix = new THREE.Matrix4();
  const armStart = new THREE.Vector3(0, 0.82, -0.22);
  const armElbow = new THREE.Vector3();
  const armEnd = new THREE.Vector3();
  const armDirection = new THREE.Vector3();
  const up = new THREE.Vector3(0, 1, 0);
  let disposed = false;
  const smooth = (v: number) => v * v * (3 - 2 * v);
  const liftStroke = (cycle: number) =>
    cycle < 0.25
      ? smooth(cycle * 4)
      : cycle < 0.5
        ? 1
        : cycle < 0.75
          ? smooth((0.75 - cycle) * 4)
          : 0;

  function update(t: number) {
    if (disposed) return;
    const time = Number.isFinite(t) ? Math.max(0, Math.min(90, t)) : 0;
    const laneTime = time % 24;
    // Two spaced supply convoys advance 8m per 24s, with load/work dwells.
    // Every carrier in a lane shares progress, preserving its 4.5m headway.
    const delivery =
      Math.floor(time / 24) * 8 +
      smooth(Math.max(0, Math.min(1, (laneTime - 4) / 16))) * 8;
    for (let index = 0; index < bays.length; index++) {
      const bay = bays[index];
      const record = registry[index + 8];
      const task =
        bay.crewIndex < 0
          ? tasks["frame-assembly"]
          : tasks[crews[bay.crewIndex].task];
      const phase = (time / task.period + bay.phase) % 1;
      cycles[index] = phase;
      workingHeight[index] =
        task.height - 2.365 + liftStroke(phase) * task.stroke;
      // Crews keep a stable work envelope around one supported cassette.
      // Supply movement is deterministic and independent of the local revision.
      const distance = bay.supplyLane
        ? -delivery
        : record.role === "carrier"
          ? liftStroke(phase) * 0.5
          : 0;
      travel[index] = distance;
      record.pose.x = bay.x - Math.sin(bay.yaw) * distance;
      record.pose.z = bay.z - Math.cos(bay.yaw) * distance;
      record.pose.y = bay.supplyLane
        ? 0.025
        : crews[bay.crewIndex].hall && time >= 19
          ? 0.22
          : 0;
      record.activity = bay.supplyLane
        ? laneTime < 4
          ? "staged"
          : laneTime < 20
            ? "carrying"
            : "delivery-dwell"
        : record.role === "carrier"
          ? phase < 0.25
            ? "material-feed-retract"
            : phase < 0.5
              ? "material-feed-dwell"
              : phase < 0.75
                ? "material-feed-approach"
                : "supported-material-delivery"
          : record.role === "lift"
            ? "supported-lift"
            : record.role === "fastener"
              ? phase < 0.25 || (phase >= 0.5 && phase < 0.75)
                ? "aligning"
                : "fastening"
              : record.role === "surveyor"
                ? "surveying"
                : "servicing";
      scratch.position.set(record.pose.x, record.pose.y, record.pose.z);
      scratch.rotation.set(0, bay.yaw, 0);
      scratch.scale.set(1, 1, 1);
      scratch.updateMatrix();
      roots[index].copy(scratch.matrix);
    }
    for (let index = 0; index < crews.length; index++) {
      const crew = crews[index];
      const owner = bays.length + index;
      const task = tasks[crew.task];
      const cycle = (time / task.period + crew.phase) % 1;
      const floor = crew.hall && time >= 19 ? 0.22 : 0;
      cycles[owner] = cycle;
      workingHeight[owner] =
        task.height - 2.365 + liftStroke(cycle) * task.stroke;
      workpieces[index].position.y = floor + 2.365 + workingHeight[owner];
      scratch.position.set(crew.x, floor, crew.z);
      scratch.rotation.set(0, crew.yaw, 0);
      scratch.scale.set(1, 1, 1);
      scratch.updateMatrix();
      roots[owner].copy(scratch.matrix);
    }
    for (const { mesh, entries } of batches.values()) {
      for (let index = 0; index < entries.length; index++) {
        const { robot, part } = entries[index];
        let local = part.matrix;
        if (part.motion !== "fixed") {
          const cycle = cycles[robot];
          const stroke = liftStroke(cycle);
          scratch.position.set(...part.at);
          scratch.rotation.set(0, 0, 0);
          scratch.scale.set(...part.size);
          if (part.motion === "wheel")
            scratch.rotation.x = -travel[robot] / 0.255;
          if (part.motion === "mast")
            scratch.position.y += workingHeight[robot];
          if (part.motion === "tool") scratch.position.y -= stroke * 0.05;
          if (part.motion === "fasten") {
            const fastening = (cycle >= 0.25 && cycle < 0.5) || cycle >= 0.75;
            scratch.position.y +=
              workingHeight[robot] -
              (fastening ? Math.sin(cycle * Math.PI * 64) ** 2 * 0.045 : 0);
          }
          if (part.motion === "deck") scratch.position.y += stroke * 0.14;
          if (
            part.motion === "arm-lower" ||
            part.motion === "arm-upper" ||
            part.motion === "elbow"
          ) {
            const fastening = (cycle >= 0.25 && cycle < 0.5) || cycle >= 0.75;
            armEnd.set(
              0,
              2.84 +
                workingHeight[robot] -
                (fastening ? Math.sin(cycle * Math.PI * 64) ** 2 * 0.045 : 0),
              1.25,
            );
            armDirection.subVectors(armEnd, armStart);
            const reach = armDirection.length();
            // Two fixed 1.25m links meet the same moving tool target. These
            // authored poses are visual kinematics, not execution evidence.
            const bend = Math.sqrt(Math.max(0, 1.25 ** 2 - (reach / 2) ** 2));
            armElbow.copy(armStart).addScaledVector(armDirection, 0.5);
            armElbow.y += (armDirection.z / reach) * bend;
            armElbow.z -= (armDirection.y / reach) * bend;
            if (part.motion === "elbow") scratch.position.copy(armElbow);
            else {
              const a = part.motion === "arm-lower" ? armStart : armElbow;
              const b = part.motion === "arm-lower" ? armElbow : armEnd;
              scratch.position.copy(a).add(b).multiplyScalar(0.5);
              scratch.quaternion.setFromUnitVectors(
                up,
                armDirection.subVectors(b, a).normalize(),
              );
            }
          }
          if (part.motion === "scanner")
            scratch.rotation.y = time * 0.8 + bays[robot].phase * Math.PI * 2;
          scratch.updateMatrix();
          local = scratch.matrix;
        }
        mesh.setMatrixAt(index, matrix.multiplyMatrices(roots[robot], local));
      }
      mesh.instanceMatrix.needsUpdate = true;
    }
  }
  update(0);
  return {
    registry,
    workpieces,
    update,
    dispose() {
      if (disposed) return;
      disposed = true;
      scene.remove(group);
      for (const { mesh } of batches.values()) mesh.dispose();
      for (const geometry of Object.values(geometries)) geometry.dispose();
      for (const material of Object.values(materials)) material.dispose();
    },
  };
}
