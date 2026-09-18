import type * as THREE from "three";
import { BokehPass } from "three/addons/postprocessing/BokehPass.js";

/** Director-camera focus only; never a sensor-depth transformation. The distant
 * splat image stays in the color buffer, while its unavailable mesh depth is
 * treated as far background. Collision proxies must not invent a focus surface. */
export class MeshDepthOfField extends BokehPass {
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
