import * as THREE from "three";
import { EffectComposer } from "three/addons/postprocessing/EffectComposer.js";
import { RenderPass } from "three/addons/postprocessing/RenderPass.js";
import { MeshAmbientOcclusion } from "./mesh-ao.ts";
import { MeshDepthOfField } from "./mesh-depth-of-field.ts";
import { OutputPass } from "three/addons/postprocessing/OutputPass.js";
import { RGBELoader } from "three/addons/loaders/RGBELoader.js";
import { Robot } from "../concept/robots.ts";
import { INDUSTRIAL_CARRIER_SUPPORT_Z } from "../concept/industrial-carrier.ts";
import { loadFactoryWorldAsset } from "./world-asset.ts";
import {
  createCorridorBuild,
  createCorridorJunction,
  corridorHandlingPose,
} from "./corridor-build.ts";
import { createFleet } from "./fleet.ts";
import {
  box,
  beam,
  cylinder,
  column,
  corridor,
  edge,
  hall,
  makeContainer,
  mat,
  materials as m,
  type FactoryPlan,
  type Vec3,
} from "./geometry.ts";
import {
  batteryState,
  batteryServiceState,
  BATTERY_SERVICE,
  serviceTransferState,
  componentState,
  corridorConstructionState,
  factoryState,
  hallFrontSetout,
  mix,
  progress,
  smooth,
} from "./state.ts";
import {
  measureInspection,
  measureCorridorInspection,
  type InspectionMeasurement,
  type CorridorInspectionMeasurement,
} from "./inspection.ts";
import { captureObservation, SharedMap, type Observation } from "./sensing.ts";

export const SENSOR_EYE: Vec3 = [-28, 1.6, 94];
export const SENSOR_TARGET: Vec3 = [-12, 1.2, 80];
export const EARLY_EYE: Vec3 = [-34, 1.6, 78];
export const EARLY_TARGET: Vec3 = [-12, 1.2, 78];
const colorRamp = [
  0x26346a, 0x2878a7, 0x39aea1, 0xbacf70, 0xf3ba5a, 0xbc4e35,
].map((c) => new THREE.Color(c));
export function depthColor(depth: number) {
  const scaled =
    THREE.MathUtils.clamp((depth - 1) / 34, 0, 1) * (colorRamp.length - 1);
  const i = Math.min(colorRamp.length - 2, Math.floor(scaled));
  return colorRamp[i].clone().lerp(colorRamp[i + 1], scaled - i);
}

export class FactoryWorld {
  worldAsset?: Awaited<ReturnType<typeof loadFactoryWorldAsset>>;
  readonly scene = new THREE.Scene();
  readonly physical = new THREE.Group();
  readonly data = new THREE.Group();
  readonly camera = new THREE.PerspectiveCamera(42, 16 / 9, 0.2, 1100);
  readonly planCamera = new THREE.OrthographicCamera(
    -64.8889,
    64.8889,
    36.5,
    -36.5,
    0.2,
    1100,
  );
  planProjection = false;
  private currentTime = 0;
  readonly sensor = new THREE.PerspectiveCamera(60, 16 / 9, 0.2, 60);
  readonly renderer = new THREE.WebGLRenderer({
    antialias: true,
    alpha: false,
    preserveDrawingBuffer: true,
  });
  readonly composer: EffectComposer;
  readonly ssao: MeshAmbientOcclusion;
  readonly depthOfField: MeshDepthOfField;
  readonly fleet: ReturnType<typeof createFleet>;
  readonly heroes: Record<string, Robot> = {};
  inspectionBefore!: InspectionMeasurement;
  inspectionAfter!: InspectionMeasurement;
  corridorInspection!: CorridorInspectionMeasurement;
  readonly corridorInspectionPoints = new THREE.Group();
  readonly inspectionClouds: THREE.Points[] = [];
  observation!: Observation;
  earlyObservation!: Observation;
  earlyPoints!: THREE.Points;
  private depthSource = "";
  readonly map = new SharedMap(0.4);
  points!: THREE.Points;
  voxels!: THREE.InstancedMesh;
  readonly poses = new THREE.Group();
  readonly cad = new THREE.Group();
  readonly cadV1 = new THREE.Group();
  readonly cadV2 = new THREE.Group();
  readonly depthCanvas = document.createElement("canvas");
  readonly depthOverlay = document.createElement("canvas");
  readonly hallRigs: ReturnType<typeof hall>[] = [];
  readonly solarRigs: THREE.Group[] = [];
  readonly component = new THREE.Group();
  readonly serviceLoad = new THREE.Group();
  readonly batteryUsed = new THREE.Group();
  readonly batterySpare = new THREE.Group();
  readonly batteryFork = new THREE.Group();
  readonly batteryLatch = new THREE.Group();
  readonly inspectPart = new THREE.Group();
  readonly inspectReference = new THREE.Group();
  readonly inspectionPoints = new THREE.Group();
  readonly footing: THREE.Mesh;
  readonly oldMark: ReturnType<typeof corridor>;
  readonly newMark: ReturnType<typeof corridor>;
  readonly setoutMark: ReturnType<typeof corridor>;
  readonly build: ReturnType<typeof createCorridorBuild>;
  readonly junction: THREE.Mesh;
  readonly completedCorridor = new THREE.Group();
  readonly sun = new THREE.DirectionalLight(0xffdfb1, 3.0);
  readonly initialized: Promise<void>;
  private readonly sky = new THREE.Color(0xb5c2c1);
  private readonly dark = new THREE.Color(0x121d23);
  private readonly originalPath: [number, number][];
  private readonly changedPath: [number, number][];
  private readonly soil: THREE.MeshStandardMaterial;

  constructor(
    readonly v1: FactoryPlan,
    readonly v2: FactoryPlan,
    readonly v2Hash: string,
    readonly worldAssetUrl?: string,
  ) {
    this.scene.background = this.sky.clone();
    this.scene.fog = new THREE.Fog(this.sky, 240, 1050);
    this.scene.add(this.physical, this.data, this.cad);
    this.data.userData.sensorIgnore = this.cad.userData.sensorIgnore = true;
    this.cad.add(this.cadV1, this.cadV2);
    this.physical.name = "factory-authored-world";
    this.renderer.setSize(window.innerWidth, window.innerHeight);
    this.renderer.setPixelRatio(1);
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 0.85;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    document.body.prepend(this.renderer.domElement);
    const target = new THREE.WebGLRenderTarget(
      window.innerWidth,
      window.innerHeight,
      { type: THREE.HalfFloatType, samples: 4 },
    );
    this.composer = new EffectComposer(this.renderer, target);
    this.composer.addPass(new RenderPass(this.scene, this.camera));
    this.ssao = new MeshAmbientOcclusion(
      this.scene,
      this.camera,
      window.innerWidth,
      window.innerHeight,
      16,
    );
    this.ssao.kernelRadius = 0.55;
    this.ssao.minDistance = 0.0001;
    this.ssao.maxDistance = 0.012;
    this.composer.addPass(this.ssao);
    this.depthOfField = new MeshDepthOfField(this.scene, this.camera, {
      focus: 8,
      aperture: 0.00065,
      maxblur: 0.004,
    });
    this.composer.addPass(this.depthOfField);
    this.composer.addPass(new OutputPass());
    const hemi = new THREE.HemisphereLight(0xb9d1dd, 0x74664c, 0.7);
    this.scene.add(hemi, this.sun, this.sun.target);
    this.sun.position.set(-65, 60, 45);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(4096, 4096);
    this.sun.shadow.bias = -0.00035;
    this.sun.shadow.normalBias = 0.025;
    Object.assign(this.sun.shadow.camera, {
      left: -120,
      right: 120,
      top: 120,
      bottom: -120,
      near: 1,
      far: 380,
    });
    this.soil = mat(0xa5a08b, 0, 0.99);
    box(
      this.physical,
      [600, 0.2, 440],
      [0, -0.1, 80],
      this.soil,
      "site-ground",
    );
    if (worldAssetUrl) {
      const backing = new THREE.Mesh(
        new THREE.PlaneGeometry(1800, 1400),
        this.soil,
      );
      backing.rotation.x = -Math.PI / 2;
      backing.position.y = -0.22;
      backing.name = "authored-distant-ground-backing";
      this.physical.add(backing);
    } else this.makeLandscape();
    this.makeInfrastructure();
    for (const spec of v1.halls) this.hallRigs.push(hall(this.physical, spec));
    for (const spec of v1.solar) {
      const rig = new THREE.Group();
      this.physical.add(rig);
      this.solarRigs.push(rig);
      const [x, y, z] = spec.center_m,
        [w, , d] = spec.size_m;
      for (const dx of [-w * 0.34, w * 0.34])
        for (const dz of [-d * 0.32, d * 0.32])
          cylinder(
            rig,
            0.075,
            Math.max(0.5, y),
            [x + dx, y / 2, z + dz],
            m.steel,
          );
      const panel = new THREE.Group();
      panel.position.set(x, Math.max(1.1, y), z);
      panel.rotation.x = 0.2;
      rig.add(panel);
      box(panel, [w, 0.08, d], [0, 0, 0], m.steel);
      for (let ix = 0; ix < 4; ix++)
        for (let iz = 0; iz < 3; iz++) {
          box(
            panel,
            [w / 4 - 0.055, 0.016, d / 3 - 0.055],
            [
              -w / 2 + ((ix + 0.5) * w) / 4,
              0.049,
              -d / 2 + ((iz + 0.5) * d) / 3,
            ],
            m.glass,
          );
        }
    }
    this.footing = box(
      this.physical,
      v1.footing.size_m,
      v1.footing.center_m,
      m.concrete.clone(),
      v1.footing.id,
    );
    // Surface details are authored world solids, not added sensor evidence.
    for (const x of [-14.1, -9.9])
      for (const z of [77.9, 82.1]) {
        cylinder(this.physical, 0.06, 0.3, [x, 2.52, z], m.graphite).name =
          "footing-anchor-bolt";
        box(
          this.physical,
          [0.25, 0.025, 0.25],
          [x, 2.42, z],
          m.steel,
          "footing-anchor-plate",
        );
      }
    box(
      this.physical,
      [7, 3, 9],
      [-23, 1.5, 78],
      mat(0x9aa6a1, 0.18, 0.72),
      "staging-occluder-01",
    );
    // Tied bundles and banded faces make the staging occlusion physically readable.
    for (const x of [-25.3, -20.7])
      box(
        this.physical,
        [0.065, 3.04, 9.05],
        [x, 1.52, 78],
        m.graphite,
        "staging-band",
      );
    for (let i = 0; i < 9; i++)
      box(
        this.physical,
        [7.02, 0.035, 9.03],
        [-23, 0.22 + i * 0.32, 78],
        m.steel,
        "staging-seam",
      );
    this.originalPath = v1.corridor.path_xz_m;
    this.changedPath = v2.corridor.path_xz_m;
    this.oldMark = corridor(
      this.physical,
      this.originalPath,
      0.12,
      mat(0xeee6ad),
      0.015,
    );
    this.newMark = corridor(
      this.physical,
      this.changedPath.slice(1, -1),
      0.14,
      mat(0xf0e5b6),
      0.02,
    );
    this.setoutMark = corridor(
      this.physical,
      hallFrontSetout(v1.halls[4]),
      0.08,
      mat(0xf0e5b6),
      0.012,
    );
    this.build = createCorridorBuild(
      {
        path: this.changedPath,
        width: v2.corridor.width_m,
        height: v2.corridor.height_m,
        revisionId: v2.revision_id,
      },
      { material: m.concrete, bedHeight: 0.78 },
    );
    this.physical.add(this.build.root, this.completedCorridor);
    this.junction = createCorridorJunction(
      v2.junction,
      v2.revision_id,
      m.concrete,
    );
    this.physical.add(this.junction);
    for (const span of this.build.unchangedSpans)
      box(
        this.completedCorridor,
        span.size,
        span.center,
        m.concrete,
        "corridor-completed-unchanged",
      );
    this.fleet = createFleet(this.scene);
    for (const [id, type] of Object.entries({
      "hero-carrier-a": "C1",
      "hero-carrier-b": "C2",
      "hero-lift-a": "A1",
      "hero-lift-b": "L1",
      "hero-surveyor": "I1",
      "hero-marker": "C3",
      "hero-service": "S1",
      "hero-fastener": "A2",
    })) {
      const variant =
        id === "hero-carrier-a"
          ? "industrial-carrier"
          : id === "hero-lift-a" ||
              id === "hero-lift-b" ||
              id === "hero-fastener"
            ? "mechanical-lift"
            : id === "hero-service" ||
                id === "hero-carrier-b" ||
                id === "hero-marker"
              ? "industrial-base"
              : "default";
      const robot = new Robot(type, variant);
      robot.root.name = id;
      robot.text.visible = robot.ring.visible = false;
      robot.root.userData.sensorObjectId = id;
      this.physical.add(robot.root);
      this.heroes[id] = robot;
    }
    cylinder(
      this.heroes["hero-marker"].root,
      0.025,
      0.52,
      [0, 0.275, 0.85],
      m.steel,
    );
    box(
      this.heroes["hero-marker"].root,
      [0.06, 0.02, 0.06],
      [0, 0.01, 0.85],
      m.ivory,
      "setout-chalk-tip",
    );
    const surveyMast = this.heroes["hero-surveyor"].root;
    cylinder(surveyMast, 0.035, 1.1, [0, 1.01, 0], m.steel);
    box(
      surveyMast,
      [0.18, 0.12, 0.1],
      [0, 1.6, 0],
      m.graphite,
      "survey-depth-camera",
    );
    this.makeHeroAssembly();
    this.makeService();
    this.makeInspection();
    this.makeCad();
    this.sensor.position.set(...SENSOR_EYE);
    this.sensor.lookAt(...SENSOR_TARGET);
    this.sensor.updateMatrixWorld(true);
    this.initialized = Promise.all([
      this.loadEnvironment(),
      worldAssetUrl ? this.loadWorldAsset(worldAssetUrl) : Promise.resolve(),
      ...Object.values(this.heroes).map((r) => r.initialized),
    ]).then(() => {
      this.update(6);
      this.data.visible = this.cad.visible = false;
      this.sensor.position.set(...EARLY_EYE);
      this.sensor.lookAt(...EARLY_TARGET);
      this.sensor.updateMatrixWorld(true);
      this.earlyObservation = captureObservation(this.scene, this.sensor, 6, {
        width: 320,
        height: 180,
        near: 0.2,
        far: 60,
      });
      this.map.integrate(this.earlyObservation);
      this.earlyPoints = this.cloud(this.earlyObservation);
      this.data.add(this.earlyPoints);
      this.update(43);
      this.sensor.position.set(...SENSOR_EYE);
      this.sensor.lookAt(...SENSOR_TARGET);
      this.sensor.updateMatrixWorld(true);
      this.data.visible = this.cad.visible = false;
      // Capture the rendered physical world at its recorded film timestamp.
      console.info("factory sensor capture started");
      this.observation = captureObservation(this.scene, this.sensor, 43, {
        width: 320,
        height: 180,
        near: 0.2,
        far: 60,
      });
      this.map.integrate(this.observation);
      console.info("factory sensor capture and map complete");
      const points: number[] = [],
        colors: number[] = [];
      this.observation.worldPoints.forEach((p, i) => {
        if (!p) return;
        points.push(...p);
        colors.push(...depthColor(this.observation.depth[i]!).toArray());
      });
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute(
        "position",
        new THREE.Float32BufferAttribute(points, 3),
      );
      geometry.setAttribute(
        "color",
        new THREE.Float32BufferAttribute(colors, 3),
      );
      this.points = new THREE.Points(
        geometry,
        new THREE.PointsMaterial({
          size: 3.8,
          vertexColors: true,
          sizeAttenuation: false,
          transparent: true,
          opacity: 1,
          toneMapped: false,
        }),
      );
      this.data.add(this.points);
      const cells = this.map
        .cells()
        .filter(
          (c) => c.state === "occupied" && c.objectIds.includes(v1.footing.id),
        );
      this.voxels = new THREE.InstancedMesh(
        new THREE.BoxGeometry(0.37, 0.37, 0.37),
        new THREE.MeshBasicMaterial({
          color: 0xa5c7b5,
          transparent: true,
          opacity: 0.22,
          depthWrite: false,
        }),
        cells.length,
      );
      const matrix = new THREE.Matrix4();
      cells.forEach((c, i) =>
        this.voxels.setMatrixAt(i, matrix.makeTranslation(...c.center)),
      );
      this.data.add(this.voxels, this.poses);
      const poseCamera = this.sensor.clone();
      poseCamera.far = 2;
      poseCamera.updateProjectionMatrix();
      const frustum = new THREE.CameraHelper(poseCamera);
      frustum.material = new THREE.LineBasicMaterial({
        color: 0x879f9d,
        transparent: true,
        opacity: 0.35,
      });
      this.poses.add(frustum);
      const inspectionCamera = new THREE.PerspectiveCamera(32, 16 / 9, 0.1, 12);
      inspectionCamera.position.set(-44, 2.25, 68.2);
      inspectionCamera.lookAt(...this.v2.inspection.center_m);
      inspectionCamera.updateMatrixWorld(true);
      const target = {
        center: this.v2.inspection.center_m,
        size: this.v2.inspection.size_m,
        revisionId: this.v2.revision_id,
        sourceSha256: this.v2Hash,
      };
      this.update(76);
      this.inspectionBefore = measureInspection(
        this.scene,
        inspectionCamera,
        this.v2.inspection.id,
        target,
        76,
        { width: 320, height: 180, near: 0.1, far: 12 },
      );
      this.update(78.2);
      this.inspectionAfter = measureInspection(
        this.scene,
        inspectionCamera,
        this.v2.inspection.id,
        target,
        78.2,
        { width: 320, height: 180, near: 0.1, far: 12 },
      );
      for (const measurement of [this.inspectionBefore, this.inspectionAfter]) {
        const positions: number[] = [],
          colors: number[] = [];
        for (const sample of measurement.samples) {
          positions.push(...sample.point);
          const c = new THREE.Color(0x91c9bd).lerp(
            new THREE.Color(0xd78a5b),
            Math.min(1, sample.distance / 0.16),
          );
          colors.push(...c.toArray());
        }
        const geometry = new THREE.BufferGeometry();
        geometry.setAttribute(
          "position",
          new THREE.Float32BufferAttribute(positions, 3),
        );
        geometry.setAttribute(
          "color",
          new THREE.Float32BufferAttribute(colors, 3),
        );
        const cloud = new THREE.Points(
          geometry,
          new THREE.PointsMaterial({
            size: 2.5,
            sizeAttenuation: false,
            vertexColors: true,
            toneMapped: false,
            depthTest: false,
          }),
        );
        this.inspectionClouds.push(cloud);
        this.inspectionPoints.add(cloud);
      }
      // Reobserve the completed V2 corridor from the existing survey mast at 81s.
      this.update(81);
      const survey = this.heroes["hero-surveyor"].root;
      survey.updateMatrixWorld(true);
      const corridorCamera = new THREE.PerspectiveCamera(60, 16 / 9, 0.2, 60);
      corridorCamera.position.copy(
        survey.localToWorld(new THREE.Vector3(0, 1.6, 0)),
      );
      const forward = new THREE.Vector3(0, 0, 1).transformDirection(
        survey.matrixWorld,
      );
      corridorCamera.lookAt(
        corridorCamera.position.x + forward.x * 24,
        0.08,
        corridorCamera.position.z + forward.z * 24,
      );
      this.corridorInspection = measureCorridorInspection(
        this.scene,
        corridorCamera,
        this.v2,
        this.v2Hash,
        [
          ...this.build.segments.map((piece) => piece.id),
          "corridor-completed-unchanged",
          this.v2.junction.id,
        ],
        81,
        { width: 320, height: 180, near: 0.2, far: 60 },
      );
      const positions: number[] = [],
        corridorColors: number[] = [];
      const changed = this.v2.corridor.path_xz_m.slice(1, -1);
      const minX =
        Math.min(...changed.map((p) => p[0])) - this.v2.corridor.width_m / 2;
      const maxX =
        Math.max(...changed.map((p) => p[0])) + this.v2.corridor.width_m / 2;
      const minZ =
        Math.min(...changed.map((p) => p[1])) - this.v2.corridor.width_m / 2;
      const maxZ =
        Math.max(...changed.map((p) => p[1])) + this.v2.corridor.width_m / 2;
      this.corridorInspection.samples.forEach((sample, i) => {
        if (
          i % 3 ||
          sample.point[0] < minX ||
          sample.point[0] > maxX ||
          sample.point[2] < minZ ||
          sample.point[2] > maxZ
        )
          return;
        positions.push(...sample.point);
        corridorColors.push(
          ...new THREE.Color(0x24585b)
            .lerp(
              new THREE.Color(0xb9582e),
              sample.distance === null
                ? 1
                : Math.min(1, sample.distance / 0.16),
            )
            .toArray(),
        );
      });
      const corridorGeometry = new THREE.BufferGeometry();
      corridorGeometry.setAttribute(
        "position",
        new THREE.Float32BufferAttribute(positions, 3),
      );
      corridorGeometry.setAttribute(
        "color",
        new THREE.Float32BufferAttribute(corridorColors, 3),
      );
      this.corridorInspectionPoints.add(
        new THREE.Points(
          corridorGeometry,
          new THREE.PointsMaterial({
            size: 3.2,
            sizeAttenuation: false,
            vertexColors: true,
            toneMapped: false,
            depthTest: true,
            depthWrite: false,
          }),
        ),
      );
      this.corridorInspectionPoints.visible = false;
      this.data.add(this.corridorInspectionPoints);
      this.update(43);
      this.makeDepthImage(this.observation);
      this.depthOverlay.style.cssText =
        "position:absolute;inset:0;width:100%;height:100%;pointer-events:none;display:none";
      document.body.append(this.depthOverlay);
    });
  }

  private async loadWorldAsset(url: string) {
    this.worldAsset = await loadFactoryWorldAsset(
      url,
      location.href,
      this.renderer,
    );
    this.physical.add(this.worldAsset.frame);
    this.scene.add(this.worldAsset.spark);
    // Keep contact shading on the robots and constructed pad. The appearance
    // and sensor-only collider are excluded only from the AO normals pass.
    this.ssao.exclude.push(this.worldAsset.frame, this.worldAsset.spark);
    this.depthOfField.exclude.push(
      this.worldAsset.frame,
      this.worldAsset.spark,
    );
  }

  private makeLandscape() {
    const terrain = new THREE.PlaneGeometry(1800, 1400, 160, 100);
    terrain.rotateX(-Math.PI / 2);
    const pos = terrain.attributes.position;
    for (let i = 0; i < pos.count; i++) {
      const x = pos.getX(i),
        z = pos.getZ(i);
      const ridge = Math.max(0, -z - 155) / 70;
      const h =
        Math.max(0, Math.min(1, ridge)) *
          (28 + 13 * Math.sin(x / 91) + 8 * Math.sin(x / 37 + z / 60)) +
        Math.max(0, Math.abs(x) - 330) / 45;
      pos.setY(i, h - 0.22);
    }
    terrain.computeVertexNormals();
    const hills = new THREE.Mesh(terrain, this.soil);
    hills.receiveShadow = true;
    hills.name = "temporary-authored-ridge";
    this.physical.add(hills);
    // Sparse erosion stones outside the work pad; deterministic authored landscape.
    const rock = new THREE.InstancedMesh(
      new THREE.IcosahedronGeometry(1, 1),
      mat(0x888777, 0, 1),
      400,
    );
    const dummy = new THREE.Object3D();
    for (let i = 0; i < 400; i++) {
      const a = i * 2.39996,
        r = 315 + (i % 37) * 7;
      dummy.position.set(Math.sin(a) * r, 0.2, Math.cos(a) * r + 60);
      dummy.scale.set(
        0.4 + (i % 7) * 0.24,
        0.3 + (i % 5) * 0.16,
        0.6 + (i % 9) * 0.15,
      );
      dummy.rotation.set(0, a, 0.12);
      dummy.updateMatrix();
      rock.setMatrixAt(i, dummy.matrix);
    }
    rock.name = "terrain-stones";
    this.physical.add(rock);
  }
  private makeInfrastructure() {
    const road = mat(0x737c78, 0, 0.96);
    box(
      this.physical,
      [12, 0.025, 310],
      [-143, 0.035, 80],
      road,
      "entrance-road",
    );
    box(
      this.physical,
      [400, 0.025, 12],
      [40, 0.035, 150],
      road,
      "service-road",
    );
    box(
      this.physical,
      [12, 0.025, 190],
      [120, 0.035, -10],
      road,
      "solar-service-road",
    );
    box(
      this.physical,
      [248, 0.025, 12],
      [-2, 0.035, -4],
      road,
      "hall-access-road",
    );
    for (let i = 0; i < 48; i++)
      box(
        this.physical,
        [0.13, 0.008, 2],
        [-143, 0.055, -65 + i * 6.1],
        mat(0xd9d7c4),
        "road-marking",
      );
    for (let i = 0; i < 4; i++)
      makeContainer(
        this.physical,
        -117 + i * 14,
        111,
        i % 2 ? 0x7e9191 : 0xb8bbaa,
      );
    for (let i = 0; i < 16; i++) {
      const x = -122 + (i % 4) * 9,
        z = 91 + Math.floor(i / 4) * 4;
      for (let j = 0; j < 4; j++)
        box(
          this.physical,
          [6.8, 0.16, 1.4],
          [x, 0.15 + j * 0.19, z],
          j % 2 ? m.steel : m.ivory,
          "stock-bundle",
        );
      for (const s of [-1, 1])
        box(
          this.physical,
          [0.06, 0.86, 1.45],
          [x + s * 2.4, 0.46, z],
          m.graphite,
          "stock-strap",
        );
    }
    for (const id of [
      "entrance-road",
      "service-road",
      "solar-service-road",
      "hall-access-road",
    ]) {
      const road = this.physical.getObjectByName(id);
      if (road) road.castShadow = false;
    }
    box(
      this.physical,
      [36, 0.015, 16],
      [-107, -0.002, 132],
      m.concrete,
      "service-pad",
    );
    for (let i = 0; i < 8; i++) {
      const x = -121 + i * 4;
      box(
        this.physical,
        [0.5, 1.5, 0.7],
        [x, 0.82, 137],
        m.ivory,
        "charger-cabinet",
      );
      box(
        this.physical,
        [0.3, 0.17, 0.05],
        [x, 1.2, 136.62],
        m.graphite,
        "charger-screen",
      );
      for (const s of [-1, 1])
        cylinder(
          this.physical,
          0.055,
          0.85,
          [x + s * 0.8, 0.45, 136.7],
          m.orange,
        );
    }
  }
  private makeHeroAssembly() {
    this.physical.add(this.component);
    this.component.name = "structural-module-hero-01";
    box(this.component, [3.8, 0.18, 0.8], [0, 0, 0], m.steel);
    box(this.component, [3.76, 0.018, 0.76], [0, 0.089, 0], m.ivory);
    for (const x of [-1.86, -0.64, 0.64, 1.86])
      for (const z of [-0.406, 0.406]) {
        const bolt = cylinder(
          this.component,
          0.022,
          0.015,
          [x, 0, z],
          m.graphite,
        );
        bolt.rotation.x = Math.PI / 2;
      }
    for (const x of [-1.7, 1.7])
      box(this.component, [0.16, 0.025, 0.83], [x, 0.107, 0], m.orange);
    for (const x of [-48.6, -47.4]) {
      column(
        this.physical,
        [0.15, 2.3, 0.22],
        [x, 1.15, 66.5],
        m.graphite,
        "assembly-jig",
      );
      for (const side of [-1, 1])
        beam(
          this.physical,
          [x + side * 0.25, 0.12, 66.05],
          [x, 2.25, 66.5],
          0.045,
          m.steel,
        );
      for (const side of [-1, 1])
        beam(
          this.physical,
          [x + side * 0.25, 0.12, 66.95],
          [x, 2.25, 66.5],
          0.045,
          m.steel,
        );
      box(
        this.physical,
        [0.8, 0.1, 1.1],
        [x, 2.35, 66.5],
        m.steel,
        "assembly-jig",
      );
      box(
        this.physical,
        [0.65, 0.1, 1.5],
        [x, 0.05, 66.5],
        m.concrete,
        "assembly-jig-base",
      );
    }
  }
  private makeService() {
    this.physical.add(
      this.serviceLoad,
      this.batteryUsed,
      this.batterySpare,
      this.batteryFork,
      this.batteryLatch,
    );
    box(this.serviceLoad, [1.8, 0.16, 0.8], [0, 0, 0], m.ivory);
    this.serviceLoad.name = "service-component-02";
    for (const x of [-108.8, -107.2]) {
      box(
        this.physical,
        [0.15, 0.7, 0.9],
        [x, 0.35, 122],
        m.graphite,
        "transfer-jig",
      );
      box(
        this.physical,
        [0.3, 0.08, 1],
        [x, 0.74, 122],
        m.steel,
        "transfer-jig",
      );
    }
    const tray = this.heroes["hero-carrier-a"].root;
    for (const x of [-0.15, 0.15])
      box(
        tray,
        [0.05, 0.045, 0.54],
        [x, 0.24, -0.99],
        m.steel,
        "battery-tray-mount",
      );
    box(
      tray,
      [0.48, 0.035, 0.45],
      [0, 0.2675, -1.21],
      m.steel,
      "external-battery-tray",
    );
    for (const [offset, width] of [
      [-0.2025, 0.075],
      [0, 0.15],
      [0.2025, 0.075],
    ])
      box(
        tray,
        [width, 0.035, 0.45],
        [offset, 0.3025, -1.21],
        m.steel,
        "external-battery-tray",
      );
    for (const x of [-0.24, 0.24])
      box(
        tray,
        [0.03, 0.24, 0.45],
        [x, 0.405, -1.21],
        m.graphite,
        "external-battery-guide",
      );
    for (const [g, id] of [
      [this.batteryUsed, "battery-used-01"],
      [this.batterySpare, "battery-spare-02"],
    ] as const) {
      g.name = id;
      box(g, [0.42, 0.22, 0.32], [0, 0, 0], m.graphite);
      box(g, [0.4, 0.035, 0.29], [0, 0.125, 0], m.orange);
      for (const x of [-0.14, 0.14])
        box(g, [0.035, 0.08, 0.03], [x, 0.03, -0.17], m.steel);
    }
    for (const x of [-111.2, -108.8]) {
      box(
        this.physical,
        [0.65, 0.2745, 0.6],
        [x, 0.14275, 129.6],
        m.ivory,
        "battery-charging-slot",
      );
      // Receiving rails support the pack with clear channels for both fork tines.
      for (const [offset, width] of [
        [-0.245, 0.16],
        [0, 0.15],
        [0.245, 0.16],
      ])
        box(
          this.physical,
          [width, 0.04, 0.6],
          [x + offset, 0.3, 129.6],
          m.ivory,
          "battery-charging-slot",
        );
      for (const side of [-1, 1])
        box(
          this.physical,
          // Inset guide ends to avoid coplanar faces with the receiving body.
          [0.05, 0.36, 0.59],
          [x + side * 0.28, 0.36, 129.6],
          m.graphite,
          "battery-slot-guide",
        );
    }
    for (const x of [-0.12, 0.12])
      box(this.batteryFork, [0.055, 0.025, 0.4], [x, -0.124058, 0.13], m.steel);
    box(this.batteryFork, [0.42, 0.025, 0.07], [0, -0.124058, 0.34], m.steel);
    box(this.batteryLatch, [0.36, 0.045, 0.04], [0, 0, 0], m.steel);
  }
  private makeInspection() {
    this.physical.add(this.inspectPart);
    this.inspectPart.name = this.v2.inspection.id;
    this.inspectPart.userData.sensorObjectId = this.v2.inspection.id;
    box(
      this.physical,
      [0.5, 1.9, 0.5],
      [-42, 0.95, 67],
      m.graphite,
      "inspection-fixed-post",
    );
    box(
      this.inspectPart,
      this.v2.inspection.size_m,
      [0, 0, 0],
      m.steel,
      this.v2.inspection.id,
    );
    for (const x of [-0.44, 0.44])
      cylinder(
        this.inspectPart,
        0.045,
        0.075,
        [x, 0.125, 0],
        m.graphite,
      ).userData.sensorObjectId = "inspection-bracket-bolt";
    const ref = box(
      this.inspectReference,
      this.v2.inspection.size_m,
      [0, 0, 0],
      new THREE.MeshBasicMaterial({
        color: 0xaed1c2,
        transparent: true,
        opacity: 0.12,
        depthWrite: false,
      }),
    );
    edge(this.inspectReference, ref.geometry, 0xb7dfd0);
    this.inspectReference.position.set(...this.v2.inspection.center_m);
    this.data.add(this.inspectReference, this.inspectionPoints);
  }
  private makeCad() {
    const white = new THREE.LineBasicMaterial({
      color: 0xc5d5d7,
      transparent: true,
      opacity: 0.75,
    });
    for (const spec of this.v1.halls) {
      const geom = new THREE.BoxGeometry(...spec.size_m);
      const lines = new THREE.LineSegments(
        new THREE.EdgesGeometry(geom),
        white,
      );
      lines.position.set(...spec.center_m);
      this.cad.add(lines);
    }
    for (const spec of this.v1.solar) {
      const geom = new THREE.BoxGeometry(...spec.size_m);
      const lines = new THREE.LineSegments(
        new THREE.EdgesGeometry(geom),
        new THREE.LineBasicMaterial({
          color: 0x557886,
          transparent: true,
          opacity: 0.65,
        }),
      );
      lines.position.set(...spec.center_m);
      this.cad.add(lines);
    }
    const footing = box(
      this.cad,
      this.v1.footing.size_m,
      this.v1.footing.center_m,
      new THREE.MeshBasicMaterial({
        color: 0x8b9c95,
        transparent: true,
        opacity: 0.12,
      }),
    );
    edge(footing, footing.geometry, 0xc8d2c7);
    for (const [group, plan, color] of [
      [this.cadV1, this.v1, 0xae8070],
      [this.cadV2, this.v2, 0xd3dabb],
    ] as const) {
      const c = corridor(
        group,
        plan.corridor.path_xz_m,
        plan.corridor.width_m,
        new THREE.MeshBasicMaterial({
          color,
          transparent: true,
          opacity: 0.035,
          depthWrite: false,
        }),
        plan.corridor.height_m,
      );
      c.root.children.forEach((child) => {
        if (child instanceof THREE.Mesh)
          edge(child, child.geometry, color, 0.9);
      });
      const junction = createCorridorJunction(
        plan.junction,
        plan.revision_id,
        new THREE.MeshBasicMaterial({ color, wireframe: true }),
      );
      group.add(junction);
      junction.userData.sensorIgnore = true;
    }
    const grid = new THREE.GridHelper(360, 36, 0x405158, 0x273a42);
    grid.position.set(30, -0.02, 20);
    this.cad.add(grid);
  }
  private cloud(observation: Observation) {
    const positions: number[] = [],
      colors: number[] = [];
    observation.worldPoints.forEach((p, i) => {
      if (p) {
        positions.push(...p);
        colors.push(...depthColor(observation.depth[i]!).toArray());
      }
    });
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
    g.setAttribute("color", new THREE.Float32BufferAttribute(colors, 3));
    return new THREE.Points(
      g,
      new THREE.PointsMaterial({
        size: 1.6,
        sizeAttenuation: false,
        vertexColors: true,
        toneMapped: false,
      }),
    );
  }
  useObservation(early: boolean) {
    if (this.points) this.points.visible = !early;
    if (this.earlyPoints) this.earlyPoints.visible = early;
    const key = early ? "early" : "discovery";
    if (this.depthSource !== key) {
      this.makeDepthImage(early ? this.earlyObservation : this.observation);
      this.depthSource = key;
    }
  }
  private makeDepthImage(o: Observation) {
    this.depthCanvas.width = this.depthOverlay.width = o.camera.width;
    this.depthCanvas.height = this.depthOverlay.height = o.camera.height;
    const ctx = this.depthCanvas.getContext("2d")!,
      im = ctx.createImageData(o.camera.width, o.camera.height);
    o.depth.forEach((d, i) => {
      const c = (
        d === null ? this.dark.clone() : depthColor(d)
      ).convertLinearToSRGB();
      im.data[i * 4] = Math.round(c.r * 255);
      im.data[i * 4 + 1] = Math.round(c.g * 255);
      im.data[i * 4 + 2] = Math.round(c.b * 255);
      im.data[i * 4 + 3] = 255;
    });
    ctx.putImageData(im, 0, 0);
    this.depthOverlay.getContext("2d")!.drawImage(this.depthCanvas, 0, 0);
  }
  private async loadEnvironment() {
    const loader = new THREE.TextureLoader();
    const [
      diffuse,
      normal,
      rough,
      concreteNormal,
      concreteDiffuse,
      concreteRough,
      hdr,
    ] = await Promise.all([
      loader.loadAsync("/assets/concept/site/gravelly_sand_diff_1k.jpg"),
      loader.loadAsync("/assets/concept/site/gravelly_sand_nor_gl_1k.jpg"),
      loader.loadAsync("/assets/concept/site/gravelly_sand_arm_1k.jpg"),
      loader.loadAsync("/assets/concept/site/concrete_floor_nor_gl_1k.jpg"),
      loader.loadAsync("/assets/concept/site/concrete_floor_diff_1k.jpg"),
      loader.loadAsync("/assets/concept/site/concrete_floor_arm_1k.jpg"),
      new RGBELoader().loadAsync(
        "/assets/concept/site/overcast_industrial_courtyard_1k.hdr",
      ),
    ]);
    diffuse.colorSpace = concreteDiffuse.colorSpace = THREE.SRGBColorSpace;
    for (const tex of [
      diffuse,
      normal,
      rough,
      concreteNormal,
      concreteDiffuse,
      concreteRough,
    ]) {
      tex.wrapS = tex.wrapT = THREE.RepeatWrapping;
      tex.anisotropy = 8;
    }
    // Authored 2.48 m tile scale is shared by pad, backing and terrain; UVs
    // derive from physical coordinates rather than stretching a map per box.
    this.physical.updateMatrixWorld(true);
    const surfacePoint = new THREE.Vector3();
    const surfaceNormal = new THREE.Vector3();
    this.physical.traverse((object) => {
      if (!(object instanceof THREE.Mesh)) return;
      const ground = object.material === this.soil;
      if (!ground && object.material !== m.concrete && object !== this.footing)
        return;
      const positions = object.geometry.attributes.position;
      const normals = object.geometry.attributes.normal;
      const uv = object.geometry.attributes.uv;
      const scale = ground ? 2.48 : 3;
      for (let i = 0; i < positions.count; i++) {
        surfacePoint
          .fromBufferAttribute(positions, i)
          .applyMatrix4(object.matrixWorld);
        surfaceNormal
          .fromBufferAttribute(normals, i)
          .transformDirection(object.matrixWorld);
        if (ground || Math.abs(surfaceNormal.y) > 0.5)
          uv.setXY(i, surfacePoint.x / scale, surfacePoint.z / scale);
        else if (Math.abs(surfaceNormal.x) > 0.5)
          uv.setXY(i, surfacePoint.z / scale, surfacePoint.y / scale);
        else uv.setXY(i, surfacePoint.x / scale, surfacePoint.y / scale);
      }
      uv.needsUpdate = true;
    });
    this.soil.color.setHex(0xd5cec2);
    this.soil.map = diffuse;
    this.soil.normalMap = normal;
    this.soil.normalScale.set(0.45, 0.45);
    this.soil.roughnessMap = rough;
    this.soil.needsUpdate = true;
    const material = this.footing.material as THREE.MeshStandardMaterial;
    for (const concrete of [m.concrete, material]) {
      concrete.map = concreteDiffuse;
      concrete.normalMap = concreteNormal;
      concrete.normalScale.set(0.18, 0.18);
      concrete.roughnessMap = concreteRough;
      concrete.needsUpdate = true;
    }
    m.concrete.color.setHex(0xd5d5ce);
    material.color.set(0xa5aaa5);
    const pmrem = new THREE.PMREMGenerator(this.renderer);
    this.scene.environment = pmrem.fromEquirectangular(hdr).texture;
    this.scene.environmentIntensity = 0.55;
    hdr.dispose();
    pmrem.dispose();
  }

  update(t: number) {
    this.currentTime = t;
    const state = factoryState(t);
    this.hallRigs.forEach((h, i) =>
      h.update(Math.max(0, state.hallProgress - i * 0.003)),
    );
    this.solarRigs.forEach((s, i) => (s.visible = t >= 19 + i * 0.65));
    this.fleet.update(t);
    const fleetGroup = this.scene.getObjectByName("authored-background-fleet");
    if (fleetGroup) fleetGroup.visible = t >= 19;
    this.component.position.set(...componentState(t).position);
    this.component.visible = t >= 19;
    const carrier = this.heroes["hero-carrier-a"];
    if (carrier) {
      const z =
        t < 31
          ? mix(74.78, 68.5, smooth(progress(t, 23, 28))) +
            INDUSTRIAL_CARRIER_SUPPORT_Z
          : mix(68.5, 74.78, smooth(progress(t, 31.2, 36))) +
            INDUSTRIAL_CARRIER_SUPPORT_Z;
      carrier.move(new THREE.Vector3(-48, 0, z), Math.PI, t);
      carrier.setCarrierMotion(74.78 + INDUSTRIAL_CARRIER_SUPPORT_Z - z);
      for (const [id, x] of [
        ["hero-lift-a", -49.7],
        ["hero-lift-b", -46.3],
      ] as const) {
        const r = this.heroes[id];
        const p = componentState(t).position;
        r.move(
          new THREE.Vector3(
            x,
            0,
            t < 33 ? 68.1 : mix(68.1, 66.1, smooth(progress(t, 33, 35))),
          ),
          0,
          t,
        );
        r.aim(
          new THREE.Vector3(
            0,
            t < 30.8 ? 0.9 : p[1] + 0.05,
            mix(0.4, 0.1, smooth(progress(t, 36.5, 37.2))),
          ),
        );
      }
      const survey = this.heroes["hero-surveyor"];
      const q = smooth(progress(t, 39, 42.5)),
        retreat = smooth(progress(t, 47, 53));
      survey.move(
        new THREE.Vector3(
          mix(mix(-34, -28, q), -37, retreat),
          0,
          mix(mix(78, 94, q), 100, retreat),
        ),
        t < 39 ? Math.PI / 2 : Math.atan2(16, -14),
        t,
      );
      const marker = this.heroes["hero-marker"];
      const marking = t < 19 ? this.setoutMark : this.newMark;
      const markingProgress =
        t < 19 ? progress(t, 16, 19) : progress(t, 53, 57);
      const pp = marking.point(markingProgress);
      const before = marking.point(Math.max(0, markingProgress - 1e-5));
      const after = marking.point(Math.min(1, markingProgress + 1e-5));
      const markingYaw = Math.atan2(after[0] - before[0], after[2] - before[2]);
      marker.move(
        new THREE.Vector3(
          pp[0] - 0.85 * Math.sin(markingYaw),
          0,
          pp[2] - 0.85 * Math.cos(markingYaw),
        ),
        markingYaw,
        t,
      );
      marker.root.visible = (t >= 16 && t < 19) || (t >= 52 && t < 61);
      this.heroes["hero-carrier-b"].move(
        new THREE.Vector3(-9, 0, 90),
        -Math.PI / 2,
        t,
      );
      this.heroes["hero-service"].move(
        new THREE.Vector3(-110, 0, 130),
        Math.PI,
        t,
      );
      this.heroes["hero-fastener"].move(
        new THREE.Vector3(-42, 0, 68),
        Math.PI,
        t,
      );
      if (t >= 61) {
        const transfer = serviceTransferState(t);
        carrier.move(
          new THREE.Vector3(...transfer.original.position),
          transfer.original.yaw,
          t,
        );
        carrier.setCarrierMotion(
          transfer.original.travel,
          transfer.original.steering,
        );
        this.heroes["hero-carrier-b"].move(
          new THREE.Vector3(...transfer.replacement.position),
          transfer.replacement.yaw,
          t,
        );
        this.heroes["hero-carrier-b"].wheels.forEach((wheel) => {
          wheel.rotation.x = transfer.replacement.travel / 0.18;
        });
        this.serviceLoad.position.set(...transfer.load.position);
      }
    }
    this.serviceLoad.visible = t >= 61;
    const bs = batteryState(t);
    this.batteryUsed.position.set(...bs.used.position);
    this.batterySpare.position.set(...bs.spare.position);
    if (t < BATTERY_SERVICE.extract[0]) {
      carrier.root.updateMatrixWorld(true);
      this.batteryUsed.position.copy(
        carrier.root.localToWorld(new THREE.Vector3(0, 0.43, -1.25)),
      );
    }
    const batteryService = batteryServiceState(t);
    const service = this.heroes["hero-service"];
    if (service && t >= 65) {
      service.move(
        new THREE.Vector3(...batteryService.position),
        batteryService.yaw,
        t,
      );
      service.root.updateMatrixWorld(true);
      service.aim(
        service.root.worldToLocal(new THREE.Vector3(...batteryService.target)),
      );
      // Signed rolling distance, including opposed wheel motion during pivots.
      service.wheels.forEach((wheel) => {
        wheel.rotation.x =
          (batteryService.travel -
            wheel.position.x * (batteryService.yaw - Math.PI)) /
          0.18;
      });
    }
    if (service) {
      service.root.updateMatrixWorld(true);
      service.tool.getWorldPosition(this.batteryFork.position);
    }
    this.batteryFork.visible = true;
    this.batteryLatch.position.set(-110, 0.49, 129.42);
    this.batteryLatch.rotation.y =
      (-smooth(progress(t, ...BATTERY_SERVICE.unlatch)) * Math.PI) / 2 +
      (smooth(progress(t, ...BATTERY_SERVICE.latch)) * Math.PI) / 2;
    if (t >= BATTERY_SERVICE.depart[0])
      this.batterySpare.position.z =
        129.25 - mix(0, 1.5, smooth(progress(t, ...BATTERY_SERVICE.depart)));
    this.inspectPart.position.set(
      this.v2.inspection.center_m[0] +
        mix(0.16, 0, smooth(progress(t, 76.5, 78))),
      this.v2.inspection.center_m[1],
      this.v2.inspection.center_m[2],
    );
    const fastener = this.heroes["hero-fastener"];
    if (fastener) fastener.aim(new THREE.Vector3(0, 2.15, 0.75));
    this.oldMark.root.visible = t >= 15 && t < 53;
    this.oldMark.reveal(progress(t, 15, 19));
    this.newMark.root.visible = t >= 53;
    this.newMark.reveal(state.revisedMarked);
    this.completedCorridor.visible = t >= 19;
    this.setoutMark.root.visible = t >= 16;
    this.setoutMark.reveal(progress(t, 16, 19));
    const construction = corridorConstructionState(
      t,
      this.build.segments.length,
    );
    this.build.root.visible = t >= 57;
    this.build.update(construction.progress);
    this.junction.visible = construction.shot === "complete";
    if (t >= 57 && this.build.activePose) {
      const pose = this.build.activePose!;
      const handling = corridorHandlingPose(pose);
      const carrier = this.heroes["hero-carrier-b"];
      carrier.move(
        new THREE.Vector3(...handling.carrier.center),
        handling.carrier.yaw,
        t,
      );
      const lift = this.heroes["hero-lift-a"];
      lift.move(
        new THREE.Vector3(...handling.lift.center),
        handling.lift.yaw,
        t,
      );
      lift.aim(new THREE.Vector3(...handling.lift.localGrip));
    }
    for (const [id, r] of Object.entries(this.heroes)) {
      r.text.visible = false;
      r.ring.visible = false;
      const record = this.fleet.registry.find((x) => x.id === id);
      if (record)
        record.pose = {
          x: r.root.position.x,
          y: r.root.position.y,
          z: r.root.position.z,
          yaw: r.root.rotation.y,
        };
    }
  }

  representation(
    kind: "physical" | "depth" | "points" | "occupancy" | "cad",
    blend = 1,
  ) {
    this.useObservation(false);
    this.planProjection = false;
    const data = kind === "points" || kind === "occupancy";
    this.physical.visible = kind === "physical" || kind === "depth";
    if (this.worldAsset) this.worldAsset.spark.visible = this.physical.visible;
    // Instanced fleet lives under scene for efficient batch rendering.
    const fleetGroup = this.scene.getObjectByName("authored-background-fleet");
    if (fleetGroup)
      fleetGroup.visible = this.physical.visible && this.currentTime >= 19;
    this.data.visible = data;
    this.cad.visible = kind === "cad";
    if (this.points) {
      this.points.visible = data;
      (this.points.material as THREE.PointsMaterial).opacity =
        kind === "occupancy" ? 0.25 : 1;
    }
    if (this.voxels) this.voxels.visible = kind === "occupancy";
    this.poses.visible = data;
    this.inspectReference.visible = false;
    this.inspectionPoints.visible = false;
    this.corridorInspectionPoints.visible = false;
    this.depthOverlay.style.display = kind === "depth" ? "block" : "none";
    this.depthOverlay.style.opacity = String(blend);
    this.scene.background = this.physical.visible ? this.sky : this.dark;
    this.scene.fog = this.physical.visible
      ? new THREE.Fog(this.sky, 240, 1050)
      : null;
  }

  async render(eye: Vec3, look: Vec3, fov = 42) {
    this.camera.aspect = window.innerWidth / window.innerHeight;
    this.camera.near = eye[1] > 50 ? 2 : 0.2;
    this.camera.far = 1100;
    this.camera.fov = fov;
    this.camera.position.set(...eye);
    this.camera.up.set(0, 1, 0);
    this.camera.lookAt(...look);
    this.camera.updateProjectionMatrix();
    const extent = eye[1] > 70 ? 190 : eye[1] > 25 ? 85 : 28;
    this.sun.target.position.set(...look);
    // Authored daylight changes at edit cuts make elapsed construction time visible.
    // These are lighting decisions, not a measured construction-duration claim.
    const t = this.currentTime;
    this.depthOfField.enabled =
      eye[1] < 15 && ((t >= 19 && t < 39) || (t >= 61 && t < 75.5));
    this.depthOfField.materialBokeh.uniforms.focus.value =
      this.camera.position.distanceTo(new THREE.Vector3(...look));
    const daylight =
      t >= 83
        ? { offset: [-72, 39, 51], color: 0xffd1a0, intensity: 3.15 }
        : t >= 75.5
          ? { offset: [-54, 56, 42], color: 0xffdfb1, intensity: 3.0 }
          : t >= 74
            ? { offset: [48, 85, 15], color: 0xfff0d5, intensity: 3.2 }
            : t >= 72
              ? { offset: [-82, 30, 53], color: 0xffc996, intensity: 3.1 }
              : t >= 60.4 && t < 61
                ? { offset: [-48, 62, 35], color: 0xffe8c9, intensity: 3.0 }
                : t >= 59.3 && t < 60.4
                  ? { offset: [-68, 42, 48], color: 0xffd5aa, intensity: 3.1 }
                  : { offset: [-65, 60, 45], color: 0xffdfb1, intensity: 3.0 };
    this.sun.position.set(
      look[0] + daylight.offset[0],
      look[1] + daylight.offset[1],
      look[2] + daylight.offset[2],
    );
    this.sun.color.setHex(daylight.color);
    this.sun.intensity = daylight.intensity;
    Object.assign(this.sun.shadow.camera, {
      left: -extent,
      right: extent,
      top: extent,
      bottom: -extent,
    });
    this.sun.shadow.camera.updateProjectionMatrix();
    if (this.planProjection) {
      this.planCamera.position.set(...eye);
      this.planCamera.up.set(0, 0.20791169081775934, -0.9781476007338057);
      this.planCamera.lookAt(...look);
      this.planCamera.updateProjectionMatrix();
      if (this.worldAsset)
        await this.worldAsset.spark.update({
          scene: this.scene,
          camera: this.planCamera,
        });
      this.renderer.render(this.scene, this.planCamera);
    } else if (this.physical.visible) {
      this.ssao.kernelRadius = eye[1] > 50 ? 2.0 : 0.55;
      if (this.worldAsset)
        await this.worldAsset.spark.update({
          scene: this.scene,
          camera: this.camera,
        });
      this.composer.render();
    } else this.renderer.render(this.scene, this.camera);
  }
}
