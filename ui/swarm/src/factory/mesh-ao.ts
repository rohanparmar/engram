import type * as THREE from "three";
import { SSAOPass } from "three/addons/postprocessing/SSAOPass.js";

/** Contact shading for physical meshes only. The preceding RenderPass keeps
 * the complete splat image; splats and invisible sensor colliders cannot supply
 * mesh normals to Three's pinned 0.184 SSAOPass. */
export class MeshAmbientOcclusion extends SSAOPass {
  readonly exclude: THREE.Object3D[] = [];

  override render(
    renderer: THREE.WebGLRenderer,
    writeBuffer: THREE.WebGLRenderTarget,
    readBuffer: THREE.WebGLRenderTarget,
    deltaTime: number,
    maskActive: boolean,
  ) {
    const visibility = this.exclude.map((object) => object.visible);
    try {
      for (const object of this.exclude) object.visible = false;
      super.render(renderer, writeBuffer, readBuffer, deltaTime, maskActive);
    } finally {
      this.exclude.forEach((object, i) => (object.visible = visibility[i]));
    }
  }
}
