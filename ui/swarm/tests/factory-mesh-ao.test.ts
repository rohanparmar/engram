import assert from "node:assert/strict";
import test from "node:test";
import * as THREE from "three";
import { SSAOPass } from "three/addons/postprocessing/SSAOPass.js";
import { MeshAmbientOcclusion } from "../src/factory/mesh-ao.ts";

test("mesh AO excludes splat appearance and hidden collision proxies without losing either on the next frame", (t) => {
  const scene = new THREE.Scene();
  const frame = new THREE.Group();
  const spark = new THREE.Group();
  const mesh = new THREE.Mesh(new THREE.BoxGeometry());
  scene.add(frame, spark, mesh);
  const pass = new MeshAmbientOcclusion(
    scene,
    new THREE.PerspectiveCamera(),
    16,
    16,
    4,
  );
  pass.exclude.push(frame, spark);
  const failure = new Error("GPU context interrupted");
  t.mock.method(SSAOPass.prototype, "render", () => {
    assert.equal(frame.visible, false);
    assert.equal(spark.visible, false);
    assert.equal(mesh.visible, true);
    throw failure;
  });
  for (const visible of [true, false]) {
    frame.visible = spark.visible = visible;
    assert.throws(
      () =>
        pass.render(
          {} as THREE.WebGLRenderer,
          {} as THREE.WebGLRenderTarget,
          {} as THREE.WebGLRenderTarget,
          0,
          false,
        ),
      failure,
    );
    assert.equal(frame.visible, visible);
    assert.equal(spark.visible, visible);
  }
  pass.dispose();
});
