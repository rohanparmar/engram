import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { SparkRenderer, SplatMesh } from "@sparkjsdev/spark";
import { Robot, colors } from "./robots.ts";
import { buildIndustrialSite, styleCadComponent } from "./site.ts";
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
  targetRotation: THREE.Quaternion;
  stockRotation: THREE.Quaternion;
  support: THREE.Vector3;
  stockSize: THREE.Vector3;
  gripLeft: THREE.Vector3;
  gripRight: THREE.Vector3;
};
const V = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);
const homes: Record<string, THREE.Vector3> = {
  C1: V(-8.5, 0, 1),
  C2: V(8.5, 0, 1),
  A1: V(-3.8, 0, 5.7),
  L1: V(3.8, 0, 5.7),
  I1: V(0, 0, -8),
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
  private cinema = false;
  readonly initialized: Promise<void>;
  private disposed = false;
  private importSequence = 0;
  private world?: SplatMesh;
  private collider?: THREE.Group;
  private readonly targetCamera = V(17, 17, 21);
  private readonly targetLook = V(0, 0, 0);
  private transition = 0;

  constructor(readonly host: HTMLElement) {
    this.scene.background = new THREE.Color(0xd6d7d2);
    this.scene.fog = new THREE.Fog(0xd6d7d2, 45, 110);
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 1.5));
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 0.95;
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
    this.scene.add(new THREE.HemisphereLight(0xe5edee, 0x827361, 1.05));
    const sun = new THREE.DirectionalLight(0xffedd3, 2.5);
    sun.position.set(-12, 22, 9);
    sun.castShadow = true;
    sun.shadow.mapSize.set(4096, 4096);
    Object.assign(sun.shadow.camera, {
      left: -20,
      right: 20,
      top: 20,
      bottom: -20,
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
    const siteReady = this.buildSite();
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
      if (this.cinema) {
        for (const path of this.paths.values()) path.visible = false;
      }
      this.renderer.render(this.scene, this.camera);
    });
    this.initialized = Promise.all([
      siteReady,
      this.loadCad(),
      ...[...this.robots.values()].map((robot) => robot.initialized),
    ])
      .then(() => {
        if (this.disposed) {
          this.disposeObject(this.scene);
          return;
        }
        this.renderScene();
        host.dataset.ready = "true";
      })
      .catch((error) => {
        host.dataset.ready = "error";
        this.dispose();
        throw error;
      });
  }

  private async buildSite(): Promise<void> {
    const texture = await buildIndustrialSite(
      this.floor,
      this.barrier,
      this.renderer,
    );
    if (this.disposed) {
      texture.dispose();
      return;
    }
    this.scene.environment = texture;
    this.scene.environmentIntensity = 0.7;
  }

  /** Direct, deterministic camera placement for full-frame film captures. */
  setCameraPose(position: number[], target: number[], fov = 42): void {
    this.transition = 0;
    this.camera.position.fromArray(position);
    this.controls.target.fromArray(target);
    this.camera.fov = fov;
    this.camera.updateProjectionMatrix();
    this.camera.lookAt(this.controls.target);
    this.controls.update();
    this.renderer.render(this.scene, this.camera);
  }

  setCinema(on: boolean): void {
    this.cinema = on;
    for (const robot of this.robots.values()) {
      robot.text.visible = !on;
      robot.ring.visible = !on;
    }
    for (const path of this.paths.values()) path.visible = !on;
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
    for (const job of jobs) {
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
      styleCadComponent(mesh, job.part);
      const target = mesh.position.clone();
      const targetRotation = mesh.quaternion.clone();
      mesh.position.set(0, 0, 0);
      const targetBounds = new THREE.Box3().setFromObject(mesh);
      const targetCenter = targetBounds.getCenter(V(0, 0, 0));
      const inset = Math.min(
        0.1,
        (targetBounds.max.x - targetBounds.min.x) * 0.15,
      );
      const gripLeft = mesh.worldToLocal(
        V(targetBounds.min.x + inset, targetCenter.y, targetCenter.z),
      );
      const gripRight = mesh.worldToLocal(
        V(targetBounds.max.x - inset, targetCenter.y, targetCenter.z),
      );
      const upright = targetBounds.getSize(V(0, 0, 0));
      // Store long members flat, on their narrowest face, before picking them up.
      if (upright.x < upright.y && upright.x <= upright.z)
        mesh.quaternion.premultiply(
          new THREE.Quaternion().setFromAxisAngle(V(0, 0, 1), Math.PI / 2),
        );
      else if (upright.z < upright.y)
        mesh.quaternion.premultiply(
          new THREE.Quaternion().setFromAxisAngle(V(1, 0, 0), Math.PI / 2),
        );
      const stockRotation = mesh.quaternion.clone();
      const bounds = new THREE.Box3().setFromObject(mesh);
      const stockSize = bounds.getSize(V(0, 0, 0));
      const support = bounds.getCenter(V(0, 0, 0));
      support.y = bounds.min.y;
      const stock = V(0, 0, 0);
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
      this.parts.set(job.part, {
        mesh,
        ghost,
        target,
        stock,
        targetRotation,
        stockRotation,
        support,
        stockSize,
        gripLeft,
        gripRight,
      });
    }
    // Earlier loads sit at the front; removing them clears later pickup routes.
    // A 1.8m row aisle leaves room behind a load for the carrier and its wheels.
    for (const east of [false, true]) {
      const stockParts = jobs
        .filter((job) => (job.courier === "C2") === east)
        .map((job) => this.parts.get(job.part)!);
      const startX = east ? 6.6 : -11;
      let x = 0,
        z = 2.8,
        rowDepth = 0;
      for (const part of stockParts) {
        if (x > 0 && x + part.stockSize.x > 4.4) {
          x = 0;
          z += rowDepth + 1.8;
          rowDepth = 0;
        }
        part.stock
          .set(startX + x + part.stockSize.x / 2, 0, z + part.stockSize.z / 2)
          .sub(part.support);
        x += part.stockSize.x + 0.3;
        rowDepth = Math.max(rowDepth, part.stockSize.z);
      }
    }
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
    const up = V(0, 1, 0);
    for (const id of ["C1", "C2"]) this.robots.get(id)!.tool.position.y = 0.78;
    const grips = (part: Part): [THREE.Vector3, THREE.Vector3] => {
      part.mesh.updateMatrixWorld(true);
      return [
        part.mesh.localToWorld(part.gripLeft.clone()),
        part.mesh.localToWorld(part.gripRight.clone()),
      ];
    };
    const stand = (point: THREE.Vector3, peer: THREE.Vector3) => {
      const outward = point.clone().sub(peer).setY(0);
      if (outward.lengthSq() < 0.0001) outward.set(1, 0, 0);
      return point
        .clone()
        .add(outward.normalize().multiplyScalar(0.55))
        .setY(0);
    };
    const face = (position: THREE.Vector3, point: THREE.Vector3) =>
      Math.atan2(point.x - position.x, point.z - position.z);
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
        part.mesh.quaternion.copy(part.stockRotation);
        continue;
      }
      if (live ? live.state === "complete" : t >= job.end) {
        part.mesh.position.copy(part.target);
        part.mesh.quaternion.copy(part.targetRotation);
        const [left, right] = grips(part);
        positions[job.worker] = stand(left, right);
        headings[job.worker] = face(positions[job.worker], left);
        positions[job.courier] = homes[job.courier].clone();
        if (job.joint) {
          positions.L1 = stand(right, left);
          headings.L1 = face(positions.L1, right);
        }
        continue;
      }
      const courier = job.courier;
      const robot = this.robots.get(courier)!;
      const stockCenter = part.stock.clone().add(part.support);
      const lift = stockCenter.clone();
      lift.y = 0.78;
      // Racks load from behind; their front lane contains completed solar bases.
      const rack = job.part.startsWith("rack-");
      const loadingSide = rack ? -1 : 1;
      const outsideX = stockCenter.x < 0 ? -12.8 : 12.8;
      const handoff = V(part.target.x, 0.78, part.target.z + loadingSide * 1.6);
      motionTime[courier] = p * (job.end - job.start);
      motionTime[job.worker] = motionTime[courier];
      if (job.joint) motionTime.L1 = motionTime[courier];
      // Enter and leave the load from the front, clear of both side grippers.
      const approach = handoff.clone().add(V(0, 0, loadingSide * 2.2));
      const route = [
        lift.clone(),
        lift.clone().add(V(0, 0, -1.6)),
        approach,
        handoff.clone(),
      ];
      if (rack)
        route.splice(
          2,
          0,
          V(outsideX, 0.78, lift.z - 1.6),
          V(outsideX, 0.78, approach.z),
        );
      let curve = new THREE.CatmullRomCurve3(route);
      const angleAt = (path: THREE.CatmullRomCurve3, progress: number) => {
        const tangent = path.getTangent(progress);
        return Math.atan2(tangent.x, tangent.z);
      };
      const pickupHeading = angleAt(curve, 0);
      const detourFrom = live?.detourFrom;
      let heldHeading = pickupHeading;
      if (detourFrom !== undefined) {
        const progress = smooth((detourFrom - 0.14) / 0.34);
        const anchor = curve.getPoint(progress);
        heldHeading = angleAt(curve, progress);
        curve = new THREE.CatmullRomCurve3(
          rack
            ? [anchor, V(outsideX, 0.78, approach.z), approach, handoff]
            : [
                anchor,
                V(-9.8, 0.78, -1.5),
                V(handoff.x, 0.78, -1.5),
                approach,
                handoff,
              ],
        );
      }
      const deliveryProgress = clamp(
        (p - (detourFrom ?? 0.14)) / (0.48 - (detourFrom ?? 0.14)),
      );
      const delivery = curve.getPoint(smooth(deliveryProgress));
      let deliveryHeading = angleAt(curve, smooth(deliveryProgress));
      if (detourFrom !== undefined) {
        // Start a changed route at the held pose, including its orientation.
        const turn = Math.atan2(
          Math.sin(deliveryHeading - heldHeading),
          Math.cos(deliveryHeading - heldHeading),
        );
        deliveryHeading = heldHeading + turn * smooth(deliveryProgress / 0.2);
      }
      const carryRotation = (heading: number) =>
        new THREE.Quaternion()
          .setFromAxisAngle(up, heading - pickupHeading)
          .multiply(part.stockRotation);
      const carryOrigin = (socket: THREE.Vector3, heading: number) =>
        socket
          .clone()
          .sub(
            part.support.clone().applyAxisAngle(up, heading - pickupHeading),
          );
      const carrierOrigin = (socket: THREE.Vector3, heading: number) =>
        socket
          .clone()
          .sub(robot.tool.position.clone().applyAxisAngle(up, heading));
      const endHeading = angleAt(curve, 1);
      if (p < 0.14) {
        // Approach with lowered forks, then lift while cargo rests on the socket.
        const raised = smooth((p - 0.07) / 0.07);
        robot.tool.position.y = 0.78 * raised;
        const socket = stockCenter.clone().lerp(lift, raised);
        positions[courier] = positions[courier]
          .clone()
          .lerp(carrierOrigin(socket, pickupHeading), smooth(p / 0.07));
        headings[courier] = pickupHeading;
        part.mesh.position.copy(carryOrigin(socket, pickupHeading));
        part.mesh.quaternion.copy(part.stockRotation);
      } else if (p < 0.48) {
        positions[courier] = carrierOrigin(delivery, deliveryHeading);
        headings[courier] = deliveryHeading;
        part.mesh.position.copy(carryOrigin(delivery, deliveryHeading));
        part.mesh.quaternion.copy(carryRotation(deliveryHeading));
      } else {
        const returnStart = carrierOrigin(handoff, endHeading);
        const returning = smooth((p - 0.48) / 0.45);
        const returnRoute = [
          returnStart,
          returnStart.clone().add(V(0, 0, loadingSide * 2)),
          homes[courier],
        ];
        if (rack)
          returnRoute.splice(2, 0, V(homes[courier].x, 0, returnStart.z - 2));
        const returnCurve = new THREE.CatmullRomCurve3(returnRoute);
        positions[courier] = returnCurve.getPoint(returning);
        const returnHeading = angleAt(returnCurve, returning);
        const turn = Math.atan2(
          Math.sin(returnHeading - endHeading),
          Math.cos(returnHeading - endHeading),
        );
        headings[courier] = endHeading + turn * smooth(returning / 0.25);
        const raised = part.target.clone().add(V(0, 0.35, 0));
        const placing = smooth((p - 0.48) / 0.37);
        part.mesh.position
          .copy(carryOrigin(handoff, endHeading))
          .lerp(raised, placing);
        part.mesh.quaternion
          .copy(carryRotation(endHeading))
          .slerp(part.targetRotation, placing);
        if (p > 0.85)
          part.mesh.position
            .copy(raised)
            .lerp(part.target, smooth((p - 0.85) / 0.15));
      }
      const gripPoints = grips(part);
      if (p < 0.48) {
        const rotation = carryRotation(endHeading);
        const origin = carryOrigin(handoff, endHeading);
        gripPoints[0]
          .copy(part.gripLeft)
          .multiply(part.mesh.scale)
          .applyQuaternion(rotation)
          .add(origin);
        gripPoints[1]
          .copy(part.gripRight)
          .multiply(part.mesh.scale)
          .applyQuaternion(rotation)
          .add(origin);
      }
      // Reserve the waiting pose before delivery starts, clear of the carrier.
      positions[job.worker] = positions[job.worker]
        .clone()
        .lerp(stand(gripPoints[0], gripPoints[1]), smooth(p / 0.14));
      headings[job.worker] = face(positions[job.worker], gripPoints[0]);
      if (p >= 0.48) targets.set(job.worker, gripPoints[0]);
      if (job.joint) {
        positions.L1 = positions.L1.clone().lerp(
          stand(gripPoints[1], gripPoints[0]),
          smooth(p / 0.14),
        );
        headings.L1 = face(positions.L1, gripPoints[1]);
        if (p >= 0.48) targets.set("L1", gripPoints[1]);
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
      const inspectionTime =
        frame?.supportTime.I1 ?? Math.max(0, Math.min(t, 155) - 130);
      motionTime.I1 = inspectionTime;
      motionTime.S1 = elapsed;
      if (frame) {
        // Keep support motion outside the loading fronts and material yards.
        positions.I1 = V(Math.sin(inspectionTime * 0.07) * 5, 0, 8.3);
        headings.I1 =
          Math.cos(inspectionTime * 0.07) >= 0 ? Math.PI / 2 : -Math.PI / 2;
      } else if (t >= 130) {
        positions.I1 = V(-5 + smooth(inspectionTime / 25) * 10, 0, 6.8);
        headings.I1 = Math.PI / 2;
      }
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
        if (id !== "I1") positions[id].lerp(homes[id], smooth((t - 155) / 7));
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
      : t >= 130 && t < 155;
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
    this.scene.environment?.dispose();
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}
