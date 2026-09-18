import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { SparkRenderer, SplatMesh } from "@sparkjsdev/spark";
import { Robot, box, label, colors } from "./robots.ts";
import { validateLocalGlb } from "./local-glb.ts";
import type { SandboxJob, SandboxSnapshot } from "./sandbox.ts";
import {
  jobs,
  sample,
  smooth,
  clamp,
  type SceneStatus,
  type WorkerId,
} from "./scenario.ts";
export type { SceneStatus } from "./scenario.ts";

type Part = {
  mesh: THREE.Object3D;
  ghost: THREE.Object3D;
  target: THREE.Vector3;
  stock: THREE.Vector3;
};
const V = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);
const homes: Record<string, THREE.Vector3> = {
  C1: V(-7.3, 0, 4.8),
  C2: V(7.3, 0, 4.8),
  A1: V(-3.8, 0, 5.7),
  L1: V(3.8, 0, 5.7),
  I1: V(0, 0, -4.6),
  S1: V(7, 0, -3.5),
  C3: V(8.5, 0, -5.2),
};

/** A separate authored concept scene. This class never opens a backend session. */
export class ConceptWorld {
  readonly scene = new THREE.Scene();
  readonly renderer = new THREE.WebGLRenderer({
    antialias: true,
    alpha: false,
  });
  readonly camera = new THREE.PerspectiveCamera(42, 1, 0.1, 1000);
  readonly controls: OrbitControls;
  readonly environment = new THREE.Group();
  readonly importedFrame = new THREE.Group();
  readonly floor = new THREE.Group();
  readonly robots = new Map<string, Robot>();
  readonly parts = new Map<string, Part>();
  readonly paths = new Map<string, THREE.Line>();
  readonly barrier = new THREE.Group();
  readonly scanner: THREE.Mesh;
  readonly resize: ResizeObserver;
  readonly spark: SparkRenderer;
  private time = 0;
  private sandbox?: SandboxSnapshot;
  private ghosts = true;
  readonly initialized: Promise<void>;
  private disposed = false;
  private importSequence = 0;
  private world?: SplatMesh;
  private collider?: THREE.Group;
  private readonly targetCamera = V(17, 17, 21);
  private readonly targetLook = V(0, 0, 0);
  private transition = 0;

  constructor(readonly host: HTMLElement) {
    this.scene.background = new THREE.Color(0x0a151c);
    this.scene.fog = new THREE.FogExp2(0x0a151c, 0.012);
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 1.5));
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1.35;
    this.renderer.domElement.setAttribute(
      "aria-label",
      "Scripted concept: robots assembling a solar workcell inside an imported environment",
    );
    host.append(this.renderer.domElement);
    this.camera.position.copy(this.targetCamera);
    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.07;
    this.controls.maxPolarAngle = Math.PI * 0.485;
    this.controls.minDistance = 3;
    this.controls.maxDistance = 130;
    this.controls.target.copy(this.targetLook);
    this.controls.addEventListener("start", () => {
      this.transition = 0;
    });
    this.scene.add(new THREE.HemisphereLight(0xd2ecff, 0x26362f, 2.1));
    const sun = new THREE.DirectionalLight(0xffe5bd, 3.4);
    sun.position.set(-8, 18, 10);
    sun.castShadow = true;
    sun.shadow.mapSize.set(2048, 2048);
    Object.assign(sun.shadow.camera, {
      left: -16,
      right: 16,
      top: 13,
      bottom: -13,
      near: 1,
      far: 60,
    });
    sun.shadow.bias = -0.0003;
    sun.shadow.normalBias = 0.025;
    this.spark = new SparkRenderer({
      renderer: this.renderer,
      lodSplatScale: 0.8,
    });
    this.scene.add(sun, this.spark);
    this.scene.add(this.environment, this.floor, this.barrier);
    this.environment.add(this.importedFrame);
    this.buildSite();
    for (const id of Object.keys(homes)) {
      const robot = new Robot(id);
      robot.move(homes[id], 0, 0);
      this.robots.set(id, robot);
      this.scene.add(robot.root);
      if (id !== "C3") {
        const path = new THREE.Line(
          new THREE.BufferGeometry(),
          new THREE.LineDashedMaterial({
            color: colors[id],
            dashSize: 0.16,
            gapSize: 0.1,
            transparent: true,
            opacity: 0.43,
          }),
        );
        this.scene.add(path);
        this.paths.set(id, path);
      }
    }
    this.scanner = new THREE.Mesh(
      new THREE.RingGeometry(0.12, 1.5, 64),
      new THREE.MeshBasicMaterial({
        color: 0xc6a4e9,
        transparent: true,
        opacity: 0.12,
        side: THREE.DoubleSide,
        depthWrite: false,
      }),
    );
    this.scanner.rotation.x = -Math.PI / 2;
    this.scene.add(this.scanner);
    this.resize = new ResizeObserver(() => {
      const width = Math.max(1, host.clientWidth),
        height = Math.max(1, host.clientHeight);
      this.renderer.setSize(width, height);
      this.camera.aspect = width / height;
      this.camera.updateProjectionMatrix();
    });
    this.resize.observe(host);
    this.renderer.setAnimationLoop(() => {
      if (this.transition > 0) {
        this.camera.position.lerp(this.targetCamera, 0.065);
        this.controls.target.lerp(this.targetLook, 0.065);
        this.transition--;
      }
      this.controls.update();
      this.renderer.render(this.scene, this.camera);
    });
    this.initialized = this.loadCad().catch((error) => {
      host.dataset.ready = "error";
      this.dispose();
      throw error;
    });
  }

  private buildSite(): void {
    const concrete = new THREE.MeshStandardMaterial({
      color: 0x25333a,
      roughness: 0.96,
      metalness: 0.05,
    });
    box(this.floor, [22, 0.18, 16], [0, -0.12, 0], concrete);
    const grid = new THREE.GridHelper(22, 44, 0x4b6973, 0x30454f);
    grid.position.y = -0.023;
    this.floor.add(grid);
    const line = new THREE.MeshBasicMaterial({
      color: 0x87b6b6,
      transparent: true,
      opacity: 0.22,
    });
    for (const x of [-10.6, 10.6])
      box(this.floor, [0.025, 0.012, 15.2], [x, 0.006, 0], line);
    for (const z of [-7.6, 7.6])
      box(this.floor, [21.2, 0.012, 0.025], [0, 0.006, z], line);
    for (const [text, x, z] of [
      ["MATERIALS / WEST", -7.3, 6.8],
      ["MATERIALS / EAST", 7.3, 6.8],
      ["SERVICE BAY", 7.0, -6.0],
      ["SOLAR WORKCELL", 0, -6.2],
    ] as const) {
      const sign = label(text, "#79949f", text === "SOLAR WORKCELL" ? 3 : 2.7);
      sign.position.set(x, 0.15, z);
      this.floor.add(sign);
    }
    const charge = new THREE.MeshStandardMaterial({
      color: 0x364d55,
      metalness: 0.6,
      roughness: 0.45,
    });
    for (const x of [6.5, 8.2]) {
      box(this.floor, [0.9, 0.12, 1.5], [x, 0.04, -4.6], charge);
      box(this.floor, [0.55, 1.3, 0.28], [x, 0.69, -5.25], charge);
      box(
        this.floor,
        [0.34, 0.09, 0.035],
        [x, 1.08, -5.09],
        new THREE.MeshBasicMaterial({ color: 0x79dcb1 }),
      );
    }
    const amber = new THREE.MeshStandardMaterial({
      color: 0xe2a154,
      roughness: 0.6,
    });
    box(this.barrier, [2.0, 0.22, 0.13], [0, 0.7, 0], amber);
    for (const x of [-0.75, 0.75])
      box(this.barrier, [0.09, 0.8, 0.12], [x, 0.4, 0], charge);
    for (let i = -3; i <= 3; i++)
      box(
        this.barrier,
        [0.1, 0.24, 0.015],
        [i * 0.24, 0.7, 0.08],
        charge,
      ).rotation.z = -0.45;
    const notice = label("OBSTRUCTION", "#efb06b", 2.2);
    notice.position.y = 1.3;
    this.barrier.add(notice);
    this.barrier.position.set(-6.7, 0, 1.6);
    this.barrier.rotation.y = -0.4;
    this.barrier.visible = false;
  }

  private async loadCad(): Promise<void> {
    const cadUrl = new URL(
      "../../../../demo/swarm/cad/design-v1/export/construction.glb",
      import.meta.url,
    ).href;
    const gltf = await new GLTFLoader().loadAsync(cadUrl);
    if (this.disposed) {
      this.disposeObject(gltf.scene);
      return;
    }
    gltf.scene.scale.setScalar(1.8);
    gltf.scene.position.set(-4.8, 0.015, -0.1);
    gltf.scene.updateMatrixWorld(true);
    const ghostMaterial = new THREE.LineBasicMaterial({
      color: 0x78dcc9,
      transparent: true,
      opacity: 0.22,
      depthWrite: false,
    });
    for (const [i, job] of jobs.entries()) {
      const source = gltf.scene.getObjectByName(
        THREE.PropertyBinding.sanitizeNodeName(job.part),
      );
      if (!source) throw new Error(`Missing CAD component: ${job.part}`);
      const mesh = source.clone();
      source.matrixWorld.decompose(mesh.position, mesh.quaternion, mesh.scale);
      mesh.traverse((child) => {
        if (!(child instanceof THREE.Mesh)) return;
        child.castShadow = child.receiveShadow = true;
        child.material = Array.isArray(child.material)
          ? child.material.map((m) => m.clone())
          : child.material.clone();
        for (const mat of Array.isArray(child.material)
          ? child.material
          : [child.material]) {
          if (mat instanceof THREE.MeshStandardMaterial) {
            mat.metalness = 0.55;
            mat.roughness = 0.4;
          }
        }
      });
      const target = mesh.position.clone();
      const east = job.courier === "C2";
      const stock = V(
        (east ? 8.0 : -8.0) + (i % 2) * 0.65,
        0.08 + Math.floor(i / 8) * 0.08,
        2.9 + (i % 4) * 0.65,
      );
      const ghost = new THREE.Group();
      source.traverse((child) => {
        if (!(child instanceof THREE.Mesh)) return;
        const edge = new THREE.LineSegments(
          new THREE.EdgesGeometry(child.geometry, 18),
          ghostMaterial,
        );
        child.matrixWorld.decompose(edge.position, edge.quaternion, edge.scale);
        ghost.add(edge);
      });
      this.scene.add(mesh, ghost);
      this.parts.set(job.part, { mesh, ghost, target, stock });
    }
    this.host.dataset.ready = "true";
    this.setTime(this.time);
  }

  setTime(seconds: number): SceneStatus {
    this.sandbox = undefined;
    this.time = Math.max(
      0,
      Math.min(165, Number.isFinite(seconds) ? seconds : 0),
    );
    return this.renderScene();
  }

  setSandbox(snapshot: SandboxSnapshot): SceneStatus {
    this.sandbox = snapshot;
    return this.renderScene();
  }

  private renderScene(): SceneStatus {
    const frame = this.sandbox;
    const t = frame?.elapsed ?? this.time;
    const status = frame?.status ?? sample(t);
    const positions = Object.fromEntries(
      Object.entries(homes).map(([id, value]) => [id, value.clone()]),
    );
    const headings: Record<string, number> = {};
    const targets = new Map<string, THREE.Vector3>();
    this.paths.forEach((path) => {
      path.visible = false;
    });
    // Completed poses provide the starting positions for current reservations.
    // A held west job can outlive later east jobs, so active poses go last.
    const visibleJobs = frame
      ? [...frame.jobs].sort(
          (a, b) => Number(a.state === "active") - Number(b.state === "active"),
        )
      : jobs;
    if (frame)
      this.parts.forEach((part) => {
        part.mesh.visible = false;
        part.ghost.visible = false;
      });
    const motionTime: Record<string, number> = {};
    for (const job of visibleJobs) {
      const part = this.parts.get(job.part);
      if (!part) continue;
      const live = frame ? (job as SandboxJob) : undefined;
      const p =
        live?.progress ?? clamp((t - job.start) / (job.end - job.start));
      part.ghost.visible =
        this.ghosts &&
        (frame !== undefined || t >= Math.min(18, jobs.indexOf(job) * 0.5));
      part.mesh.visible = frame !== undefined || t >= 20;
      if (live ? live.state === "waiting" : t < job.start) {
        part.mesh.position.copy(part.stock);
        continue;
      }
      const handoff = V(part.target.x, 0.78, part.target.z + 1.6);
      const work = V(part.target.x - 0.78, 0, part.target.z + 0.7);
      if (live ? live.state === "complete" : t >= job.end) {
        part.mesh.position.copy(part.target);
        positions[job.worker] = work;
        headings[job.worker] = Math.PI / 2;
        positions[job.courier] = homes[job.courier].clone();
        if (job.joint) {
          positions.L1 = V(part.target.x + 0.78, 0, part.target.z + 0.7);
          headings.L1 = -Math.PI / 2;
        }
        continue;
      }
      const lift = part.stock.clone();
      lift.y = 0.78;
      motionTime[job.courier] = p * (job.end - job.start);
      motionTime[job.worker] = motionTime[job.courier];
      if (job.joint) motionTime.L1 = motionTime[job.courier];
      const route = [lift.clone(), handoff.clone()];
      if (!frame && t >= 112 && job.courier === "C1")
        route.splice(1, 0, V(-9.8, 0.78, -0.8));
      let curve = new THREE.CatmullRomCurve3(
        route.length === 2
          ? [route[0], route[0].clone().lerp(route[1], 0.5), route[1]]
          : route,
      );
      const detourFrom = live?.detourFrom;
      if (detourFrom !== undefined) {
        const anchor = curve.getPoint(smooth((detourFrom - 0.14) / 0.34));
        curve = new THREE.CatmullRomCurve3([
          anchor,
          V(-9.8, 0.78, -0.8),
          handoff,
        ]);
      }
      const deliveryProgress = clamp(
        (p - (detourFrom ?? 0.14)) / (0.48 - (detourFrom ?? 0.14)),
      );
      const delivery = curve.getPoint(smooth(deliveryProgress));
      const courier = job.courier;
      if (p < 0.14) {
        part.mesh.position.copy(part.stock).lerp(lift, smooth(p / 0.14));
        positions[courier] = positions[courier]
          .clone()
          .lerp(V(lift.x, 0, lift.z - 0.15), smooth(p / 0.14));
      } else if (p < 0.48) {
        part.mesh.position.copy(delivery);
        positions[courier] = V(delivery.x, 0, delivery.z - 0.15);
        const tangent = curve.getTangent(smooth(deliveryProgress));
        headings[courier] = Math.atan2(tangent.x, tangent.z);
      } else {
        positions[courier] = V(handoff.x, 0, handoff.z - 0.15).lerp(
          homes[courier],
          smooth((p - 0.48) / 0.45),
        );
        headings[courier] = Math.atan2(
          homes[courier].x - handoff.x,
          homes[courier].z - handoff.z,
        );
        const raised = part.target.clone();
        raised.y += 0.35;
        part.mesh.position
          .copy(handoff)
          .lerp(raised, smooth((p - 0.48) / 0.37));
        if (p > 0.85)
          part.mesh.position
            .copy(raised)
            .lerp(part.target, smooth((p - 0.85) / 0.15));
      }
      const assemblyStart = V(handoff.x - 0.78, 0, handoff.z + 0.12);
      positions[job.worker] = positions[job.worker]
        .clone()
        .lerp(assemblyStart, smooth(p / 0.45));
      if (p > 0.48)
        positions[job.worker] = assemblyStart
          .clone()
          .lerp(work, smooth((p - 0.48) / 0.37));
      headings[job.worker] = Math.PI / 2;
      if (p >= 0.45)
        targets.set(job.worker, part.mesh.position.clone().add(V(0, 0.15, 0)));
      if (job.joint) {
        const peerStart = V(handoff.x + 0.78, 0, handoff.z + 0.12);
        positions.L1 = positions.L1.clone().lerp(peerStart, smooth(p / 0.45));
        if (p > 0.48)
          positions.L1 = peerStart.lerp(
            V(work.x + 1.56, 0, work.z),
            smooth((p - 0.48) / 0.37),
          );
        headings.L1 = -Math.PI / 2;
        if (p >= 0.45)
          targets.set("L1", part.mesh.position.clone().add(V(0, 0.15, 0)));
      }
      const line = this.paths.get(courier)!;
      line.geometry.setFromPoints(
        curve.getPoints(35).map((point) => V(point.x, 0.025, point.z)),
      );
      line.computeLineDistances();
      line.visible = true;
    }
    if (frame || t >= 25) {
      const elapsed = frame?.supportTime.S1 ?? Math.min(t, 155) - 25;
      const inspectionTime = frame?.supportTime.I1 ?? elapsed;
      const angle = inspectionTime * 0.07;
      motionTime.I1 = inspectionTime;
      motionTime.S1 = elapsed;
      positions.I1 = V(Math.sin(angle) * 5.8, 0, -Math.cos(angle) * 3.9 - 0.7);
      headings.I1 = angle + Math.PI / 2;
      positions.S1 = V(
        7 + Math.sin(elapsed * 0.05) * 0.75,
        0,
        -3.5 + Math.sin(elapsed * 0.1) * 0.8,
      );
      headings.S1 = -Math.PI / 2;
    }
    this.barrier.visible = frame
      ? frame.route !== "direct"
      : t >= 105 && t < 155;
    if (!frame && t >= 155)
      for (const id of Object.keys(positions))
        positions[id].lerp(homes[id], smooth((t - 155) / 7));
    for (const [id, robot] of this.robots) {
      robot.move(
        positions[id],
        headings[id] ?? 0,
        frame ? (motionTime[id] ?? 0) : t >= 25 && t < 162 ? t : 0,
      );
      const goal = targets.get(id);
      if (goal) {
        robot.root.updateMatrixWorld(true);
        robot.aim(robot.root.worldToLocal(goal));
      } else robot.aim(V(0, 1.2, 0.4));
      robot.ring.visible = id !== "C3" && (frame !== undefined || t >= 20);
    }
    this.scanner.visible = frame
      ? t > 0 && !frame.complete && !frame.unavailable.includes("I1")
      : t >= 25 && t < 155;
    this.scanner.position.copy(positions.I1).add(V(0, 0.027, 0));
    this.scanner.scale.setScalar(
      0.5 + (((frame?.supportTime.I1 ?? t) * 0.4) % 1) * 0.5,
    );
    return status;
  }

  setCamera(name: "overview" | "cad" | "handoff" | "service"): void {
    const cameras = {
      overview: [V(17, 17, 21), V(0, 0, 0)],
      cad: [V(0, 26, 0.01), V(0, 0, 0)],
      handoff: [V(6, 6, 12), V(-1, 0.8, 2.2)],
      service: [V(-14, 8, 12), V(-5, 0.5, 1)],
    };
    this.targetCamera.copy(cameras[name][0]);
    this.targetLook.copy(cameras[name][1]);
    this.transition = 110;
  }
  setGhosts(on: boolean): void {
    this.ghosts = on;
    this.renderScene();
  }

  async loadWorld(file: File): Promise<void> {
    if (
      !/\.(spz|rad|ply|splat)$/i.test(file.name) ||
      file.size === 0 ||
      file.size > 512 * 1024 * 1024
    )
      throw new Error(
        "Choose a standalone SPZ, RAD, PLY or SPLAT file up to 512 MB.",
      );
    const sequence = ++this.importSequence;
    const world = new SplatMesh({
      fileBytes: await file.arrayBuffer(),
      fileName: file.name,
      lod: true,
      enableLod: true,
    });
    try {
      await world.initialized;
    } catch (error) {
      world.dispose();
      throw error;
    }
    if (this.disposed || sequence !== this.importSequence) {
      world.dispose();
      return;
    }
    if (this.world) {
      this.importedFrame.remove(this.world);
      this.world.dispose();
    }
    if (this.collider) {
      this.importedFrame.remove(this.collider);
      this.disposeObject(this.collider);
      this.collider = undefined;
    }
    this.world = world;
    this.importedFrame.add(world);
    this.floor.visible = false;
    this.scene.fog = null;
    this.host.dataset.environment = file.name;
  }

  async loadCollider(file: File): Promise<void> {
    if (
      !/\.glb$/i.test(file.name) ||
      file.size === 0 ||
      file.size > 128 * 1024 * 1024
    )
      throw new Error("Choose a self-contained GLB collider up to 128 MB.");
    const data = await file.arrayBuffer();
    validateLocalGlb(data);
    const manager = new THREE.LoadingManager();
    manager.setURLModifier((url) => {
      if (!/^(data:|blob:)/.test(url))
        throw new Error("Collider must embed all buffers and textures.");
      return url;
    });
    const gltf = await new GLTFLoader(manager).parseAsync(data, "");
    if (this.disposed) {
      this.disposeObject(gltf.scene);
      return;
    }
    const meshes: THREE.Mesh[] = [];
    const oldMaterials = new Set<THREE.Material>();
    gltf.scene.traverse((object) => {
      if (object instanceof THREE.Mesh) meshes.push(object);
    });
    for (const object of meshes) {
      (Array.isArray(object.material)
        ? object.material
        : [object.material]
      ).forEach((material) => oldMaterials.add(material));
      object.material = new THREE.MeshBasicMaterial({
        colorWrite: false,
        side: THREE.DoubleSide,
        polygonOffset: true,
        polygonOffsetFactor: 2,
        polygonOffsetUnits: 2,
      });
      const catcher = new THREE.Mesh(
        object.geometry,
        new THREE.ShadowMaterial({
          opacity: 0.3,
          depthWrite: false,
          side: THREE.DoubleSide,
        }),
      );
      catcher.receiveShadow = true;
      object.add(catcher);
    }
    this.disposeMaterials(oldMaterials);
    if (this.collider) {
      this.importedFrame.remove(this.collider);
      this.disposeObject(this.collider);
    }
    this.collider = gltf.scene;
    this.importedFrame.add(gltf.scene);
  }
  setEnvironmentTransform(
    scale: number,
    height: number,
    yawDegrees: number,
  ): void {
    if (
      ![scale, height, yawDegrees].every(Number.isFinite) ||
      scale <= 0 ||
      scale > 1000
    )
      return;
    this.environment.scale.setScalar(scale);
    this.environment.position.y = height;
    this.environment.rotation.y = (yawDegrees * Math.PI) / 180;
  }
  setEnvironmentOffset(x: number, z: number): void {
    if (![x, z].every(Number.isFinite)) return;
    this.environment.position.x = x;
    this.environment.position.z = z;
  }
  setEnvironmentFlip(on: boolean): void {
    this.importedFrame.rotation.x = on ? Math.PI : 0;
  }
  private disposeObject(root: THREE.Object3D): void {
    const geometries = new Set<THREE.BufferGeometry>(),
      materials = new Set<THREE.Material>();
    root.traverse((object) => {
      if (
        object instanceof THREE.Mesh ||
        object instanceof THREE.Line ||
        object instanceof THREE.Sprite
      ) {
        geometries.add(object.geometry);
        (Array.isArray(object.material)
          ? object.material
          : [object.material]
        ).forEach((m) => materials.add(m));
      }
    });
    geometries.forEach((g) => g.dispose());
    this.disposeMaterials(materials);
  }
  private disposeMaterials(materials: Set<THREE.Material>): void {
    const textures = new Set<THREE.Texture>();
    materials.forEach((material) => {
      Object.values(material).forEach((value) => {
        if (value instanceof THREE.Texture) textures.add(value);
      });
      material.dispose();
    });
    textures.forEach((texture) => texture.dispose());
  }
  dispose(): void {
    this.disposed = true;
    this.importSequence++;
    this.renderer.setAnimationLoop(null);
    this.resize.disconnect();
    this.controls.dispose();
    this.world?.dispose();
    this.spark.dispose();
    this.disposeObject(this.scene);
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}
