import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { SparkRenderer, SplatMesh } from "@sparkjsdev/spark";
import { loadScenePackage } from "./assets.ts";
import {
  applyProbeVolume,
  setProbeVolume,
  setProbesEnabled,
} from "./probes.ts";
import type { Snapshot } from "./presentation.ts";

// Source presentation choices (Spark, camera, DPR cap, shadow receiver) are
// adapted from the pinned reference; attribution and exact delta: ../NOTICE.md.
export class SwarmViewer {
  readonly renderer = new THREE.WebGLRenderer({ antialias: false });
  readonly scene = new THREE.Scene();
  readonly camera = new THREE.PerspectiveCamera(48, 1, 0.05, 250);
  readonly controls: OrbitControls;
  readonly content = new THREE.Group();
  readonly bodies = new Map<string, THREE.Object3D>();
  readonly sun = new THREE.DirectionalLight(0xffead0, 1.5);
  readonly colliderDebug = new THREE.Group();
  readonly axes = new THREE.AxesHelper(2);
  readonly host: HTMLElement;
  splat: SplatMesh | undefined;
  loaded = false;
  bodyVisuals = false;
  frames = 0;
  readonly resize: ResizeObserver;
  constructor(host: HTMLElement) {
    this.host = host;
    this.scene.background = new THREE.Color(0x101b25);
    this.scene.add(
      this.content,
      new THREE.AmbientLight(0xffffff, 0.18),
      new THREE.HemisphereLight(0xdceaf2, 0x364755, 0.35),
    );
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 1.5));
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    host.append(this.renderer.domElement);
    this.renderer.domElement.setAttribute(
      "aria-label",
      "Read-only Gaussian worksite and authoritative body poses",
    );
    this.camera.position.set(23, 24, 28);
    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.target.set(0, 0, 0);
    this.controls.enableDamping = true;
    this.controls.minDistance = 2;
    this.controls.maxDistance = 90;
    this.controls.maxPolarAngle = Math.PI * 0.48;
    this.controls.update();
    this.sun.position.set(-8, 24, 8);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(2048, 2048);
    this.sun.shadow.camera.left = this.sun.shadow.camera.bottom = -23;
    this.sun.shadow.camera.right = this.sun.shadow.camera.top = 23;
    this.sun.shadow.camera.near = 1;
    this.sun.shadow.camera.far = 70;
    this.sun.shadow.bias = -0.0003;
    this.sun.shadow.normalBias = 0.015;
    this.scene.add(this.sun, this.sun.target);
    this.scene.add(
      new SparkRenderer({
        renderer: this.renderer,
        coneFov0: 120,
        coneFov: 160,
        coneFoveate: 0.5,
      }),
    );
    this.content.add(this.colliderDebug, this.axes);
    this.colliderDebug.visible = this.axes.visible = false;
    this.resize = new ResizeObserver(() => {
      this.renderer.setSize(host.clientWidth, host.clientHeight);
      this.camera.aspect = host.clientWidth / Math.max(host.clientHeight, 1);
      this.camera.updateProjectionMatrix();
    });
    this.resize.observe(host);
    this.renderer.setAnimationLoop(() => {
      // Only spectator camera damping changes per render. All mission body poses
      // arrive through applySnapshot; there is no dt-driven body update.
      this.controls.update();
      this.renderer.render(this.scene, this.camera);
      this.frames++;
    });
  }
  async load(snapshot: Snapshot): Promise<void> {
    const { manifest, read } = await loadScenePackage(snapshot.sceneSha256);
    if (`SOURCE_KIND_${manifest.source_kind}` !== snapshot.sourceKind)
      throw new Error("scene provenance mismatch");
    const transform = manifest.view_from_scene;
    if (
      transform.position_m.length !== 3 ||
      transform.quaternion_xyzw.length !== 4 ||
      [...transform.position_m, ...transform.quaternion_xyzw].some(
        (n) => !Number.isFinite(n),
      ) ||
      Math.abs(Math.hypot(...transform.quaternion_xyzw) - 1) > 1e-6
    )
      throw new Error("invalid scene transform");
    this.content.position.fromArray(transform.position_m);
    this.content.quaternion.fromArray(transform.quaternion_xyzw);
    this.content.updateMatrixWorld(true);
    const one = (kind: string, path?: string) => {
      const entries = manifest.assets.filter(
        (a) => a.kind === kind && (!path || a.path === path),
      );
      if (entries.length !== 1)
        throw new Error(`scene requires one ${path ?? kind}`);
      return entries[0];
    };
    const [splatBytes, colliderBytes, probeBytes] = await Promise.all([
      read(one("SPLAT_RAD")),
      read(one("MESH_GLB", "collider.glb")),
      read(one("LIGHT_PROBES")),
    ]);
    setProbeVolume(probeBytes, this.content.matrixWorld.clone().invert());
    this.splat = new SplatMesh({
      fileBytes: splatBytes,
      fileName: "world.rad",
      nonLod: true,
      enableLod: false,
    });
    this.content.add(this.splat);
    const gltf = await new GLTFLoader().parseAsync(colliderBytes, "");
    // glTF's standard Y-up world -> canonical scene Z-up; the manifest's
    // T_view_from_scene then applies once to every source and dynamic object.
    gltf.scene.rotateX(Math.PI / 2);
    gltf.scene.traverse((object) => {
      if (
        !(object instanceof THREE.Mesh) ||
        object.material instanceof THREE.ShadowMaterial
      )
        return;
      object.geometry.computeVertexNormals();
      object.material = new THREE.MeshBasicMaterial({
        colorWrite: false,
        side: THREE.DoubleSide,
        polygonOffset: true,
        polygonOffsetFactor: 2,
        polygonOffsetUnits: 2,
      });
      object.castShadow = false;
      const catcher = new THREE.Mesh(
        object.geometry,
        new THREE.ShadowMaterial({
          opacity: 0.3,
          depthWrite: false,
          side: THREE.DoubleSide,
        }),
      );
      catcher.receiveShadow = true;
      catcher.renderOrder = 1000;
      object.add(catcher);
    });
    this.content.add(gltf.scene);
    gltf.scene.updateMatrixWorld(true);
    gltf.scene.traverse((object) => {
      if (
        !(object instanceof THREE.Mesh) ||
        object.material instanceof THREE.ShadowMaterial
      )
        return;
      const wire = new THREE.LineSegments(
        new THREE.EdgesGeometry(object.geometry),
        new THREE.LineBasicMaterial({
          color: 0x8ae8e0,
          transparent: true,
          opacity: 0.6,
        }),
      );
      wire.applyMatrix4(
        this.content.matrixWorld.clone().invert().multiply(object.matrixWorld),
      );
      this.colliderDebug.add(wire);
    });
    for (const zone of manifest.work_zones) {
      const canvas = document.createElement("canvas");
      canvas.width = 768;
      canvas.height = 128;
      const ctx = canvas.getContext("2d")!;
      ctx.font = "500 44px sans-serif";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillStyle = "#d2e0e4";
      ctx.fillText(zone.id.replaceAll("-", " ").toUpperCase(), 384, 64);
      const texture = new THREE.CanvasTexture(canvas);
      texture.colorSpace = THREE.SRGBColorSpace;
      const label = new THREE.Mesh(
        new THREE.PlaneGeometry(
          Math.min(zone.half_extents_m[0] * 1.8, 5),
          0.65,
        ),
        new THREE.MeshBasicMaterial({
          map: texture,
          transparent: true,
          depthWrite: false,
          side: THREE.DoubleSide,
        }),
      );
      label.position.fromArray(zone.center.position_m);
      label.position.z += 0.035;
      label.quaternion.fromArray(zone.center.quaternion_xyzw);
      label.renderOrder = 1100;
      this.content.add(label);
    }
    const fixedVisual = manifest.assets.find(
      (a) => a.kind === "MESH_GLB" && a.path === "fixed-visuals.glb",
    );
    if (fixedVisual) {
      const fixed = await new GLTFLoader().parseAsync(
        await read(fixedVisual),
        "",
      );
      fixed.scene.rotateX(Math.PI / 2);
      fixed.scene.traverse((object) => {
        if (object instanceof THREE.Mesh)
          object.castShadow = object.receiveShadow = true;
      });
      this.content.add(fixed.scene);
    }
    const visual = manifest.assets.find(
      (a) => a.kind === "MESH_GLB" && a.path === "robot-visuals.glb",
    );
    if (visual) {
      const model = await new GLTFLoader().parseAsync(await read(visual), "");
      // Visual bundle nodes contain exact body-local geometry in Z-up. Their
      // authored root converts the document to standard glTF Y-up only.
      const root = model.scene.getObjectByName("body-visuals");
      if (!root) throw new Error("body visual mapping missing");
      for (const node of [...root.children]) {
        // glTFLoader sanitizes punctuation in node names; exact native names are
        // preserved explicitly in the immutable node extras.
        node.name = node.userData.bodyName;
        if (
          typeof node.name !== "string" ||
          this.bodies.has(node.name) ||
          !/^[A-Za-z0-9_.:-]+$/.test(node.name)
        )
          throw new Error("invalid body visual name");
        root.remove(node);
        this.content.add(node);
        this.bodies.set(node.name, node);
        node.visible = false;
        node.traverse((object) => {
          if (object instanceof THREE.Mesh) {
            object.castShadow = object.receiveShadow = true;
            const materials = Array.isArray(object.material)
              ? object.material
              : [object.material];
            for (const material of materials)
              if (material instanceof THREE.MeshStandardMaterial)
                applyProbeVolume(material);
          }
        });
      }
      this.bodyVisuals = true;
    }
    await this.splat.initialized;
    this.loaded = true;
    this.host.dataset.gaussians = String(
      this.splat.splats?.getNumSplats() ??
        this.splat.packedSplats?.numSplats ??
        0,
    );
    this.host.dataset.assetState = "verified";
    this.host.dataset.sceneId = manifest.scene_id;
  }
  applySnapshot(snapshot: Snapshot): void {
    // Validate the complete registered-name set before touching any visible pose.
    if (this.bodyVisuals)
      for (const body of snapshot.bodies) {
        if (!this.bodies.has(body.bodyName))
          throw new Error(
            `body absent from immutable visual model: ${body.bodyName}`,
          );
      }
    for (const object of this.bodies.values()) object.visible = false;
    for (const { bodyName, pose } of snapshot.bodies) {
      let object = this.bodies.get(bodyName);
      if (!object) {
        object = new THREE.AxesHelper(0.35);
        object.name = bodyName;
        this.content.add(object);
        this.bodies.set(bodyName, object);
      }
      object.visible = true;
      object.position.set(pose.xM, pose.yM, pose.zM);
      object.quaternion.set(pose.qx, pose.qy, pose.qz, pose.qw);
    }
    this.host.dataset.poseTick = snapshot.time.tick;
    this.host.dataset.poseEpoch = snapshot.time.epoch;
    this.host.dataset.bodyVisuals = this.bodyVisuals
      ? "exact-mjcf"
      : "pose-markers-only";
  }
  quality(value: string): void {
    this.renderer.setPixelRatio(
      value === "economy" ? 1 : Math.min(devicePixelRatio, 1.5),
    );
    this.renderer.setSize(this.host.clientWidth, this.host.clientHeight);
  }
  shadows(enabled: boolean): void {
    this.renderer.shadowMap.enabled = enabled;
    this.sun.castShadow = enabled;
  }
  probes(enabled: boolean): void {
    setProbesEnabled(enabled);
  }
  dispose(): void {
    this.renderer.setAnimationLoop(null);
    this.resize.disconnect();
    this.controls.dispose();
    this.splat?.dispose();
    this.renderer.dispose();
  }
}
