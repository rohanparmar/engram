// Runtime shader adapted from isaac-mason/scifi-fetch-quest at
// 187b94b209011b53b9a7fe8ea231b0a95f4a7956, src/light-probes.ts (MIT).
// Its SH shader derives from Three.js (MIT). See ../NOTICE.md.
// Added canonical Z-up lookup transform; omitted bake/debug/game code.
import * as THREE from "three";
const uniforms = {
  probesSH: { value: null as THREE.Data3DTexture | null },
  probesMin: { value: new THREE.Vector3() },
  probesMax: { value: new THREE.Vector3() },
  probesResolution: { value: new THREE.Vector3() },
  probesIntensity: { value: 1 },
  probesEnabled: { value: 1 },
  sceneFromView: { value: new THREE.Matrix4() },
};
export function setProbeVolume(
  data: ArrayBuffer,
  sceneFromView: THREE.Matrix4,
): THREE.Data3DTexture {
  const file = JSON.parse(new TextDecoder().decode(data));
  const r = file.resolution;
  if (
    file.version !== 2 ||
    !Array.isArray(r) ||
    r.length !== 3 ||
    r.some((n: number) => !Number.isInteger(n) || n < 2 || n > 128)
  )
    throw new Error("invalid probe resolution");
  const count = r[0] * r[1] * 7 * (r[2] + 2) * 4;
  if (
    count > 4_000_000 ||
    typeof file.atlas !== "string" ||
    file.atlas.length > count * 6
  )
    throw new Error("probe atlas size");
  const bytes = Uint8Array.from(atob(file.atlas), (c) => c.charCodeAt(0));
  if (bytes.length !== count * 4) throw new Error("probe atlas length");
  const values = new Float32Array(bytes.buffer);
  if (values.some((n) => !Number.isFinite(n)))
    throw new Error("invalid probe coefficient");
  for (const key of ["min", "max"])
    if (
      !Array.isArray(file.boundingBox?.[key]) ||
      file.boundingBox[key].length !== 3 ||
      file.boundingBox[key].some((n: number) => !Number.isFinite(n))
    )
      throw new Error("invalid probe bounds");
  if (
    file.boundingBox.min.some(
      (n: number, i: number) => n >= file.boundingBox.max[i],
    )
  )
    throw new Error("empty probe bounds");
  const texture = new THREE.Data3DTexture(values, r[0], r[1], 7 * (r[2] + 2));
  texture.format = THREE.RGBAFormat;
  texture.type = THREE.FloatType;
  texture.minFilter = texture.magFilter = THREE.LinearFilter;
  texture.generateMipmaps = false;
  texture.needsUpdate = true;
  uniforms.probesSH.value?.dispose();
  uniforms.probesSH.value = texture;
  uniforms.probesMin.value.fromArray(file.boundingBox.min);
  uniforms.probesMax.value.fromArray(file.boundingBox.max);
  uniforms.probesResolution.value.fromArray(r);
  uniforms.sceneFromView.value.copy(sceneFromView);
  return texture;
}
export function setProbesEnabled(enabled: boolean): void {
  uniforms.probesEnabled.value = enabled ? 1 : 0;
}
const PARS_GLSL = /* glsl */ `
uniform highp sampler3D probesSH;
uniform vec3 probesMin;
uniform vec3 probesMax;
uniform vec3 probesResolution;
uniform float probesIntensity;
uniform float probesEnabled;
uniform mat4 sceneFromView;

// Sample the packed 3D SH atlas at a world position and evaluate L2 irradiance along
// worldNormal. The 9 vec3 coefficients are packed across 7 RGBA sub-volumes stacked on Z,
// each padded by 1 slice at both ends (see packProbeAtlas above).
vec3 getProbeVolumeIrradiance( vec3 worldPos, vec3 worldNormal ) {

    worldPos = (sceneFromView * vec4(worldPos, 1.0)).xyz;
    worldNormal = mat3(sceneFromView) * worldNormal;
    vec3 res = probesResolution;
    vec3 gridRange = probesMax - probesMin;
    vec3 resMinusOne = res - 1.0;
    vec3 probeSpacing = gridRange / resMinusOne;

    // Offset the sample along the normal by half a probe spacing (matches three).
    vec3 samplePos = worldPos + worldNormal * probeSpacing * 0.5;
    vec3 uvw = clamp( ( samplePos - probesMin ) / gridRange, 0.0, 1.0 );

    // Remap to texel centres of the probe grid.
    uvw = uvw * resMinusOne / res + 0.5 / res;

    float nz           = res.z;
    float paddedSlices = nz + 2.0;
    float atlasDepth   = 7.0 * paddedSlices;
    float uvZBase      = uvw.z * nz + 1.0;

    vec4 s0 = texture( probesSH, vec3( uvw.xy, ( uvZBase                     ) / atlasDepth ) );
    vec4 s1 = texture( probesSH, vec3( uvw.xy, ( uvZBase +       paddedSlices ) / atlasDepth ) );
    vec4 s2 = texture( probesSH, vec3( uvw.xy, ( uvZBase + 2.0 * paddedSlices ) / atlasDepth ) );
    vec4 s3 = texture( probesSH, vec3( uvw.xy, ( uvZBase + 3.0 * paddedSlices ) / atlasDepth ) );
    vec4 s4 = texture( probesSH, vec3( uvw.xy, ( uvZBase + 4.0 * paddedSlices ) / atlasDepth ) );
    vec4 s5 = texture( probesSH, vec3( uvw.xy, ( uvZBase + 5.0 * paddedSlices ) / atlasDepth ) );
    vec4 s6 = texture( probesSH, vec3( uvw.xy, ( uvZBase + 6.0 * paddedSlices ) / atlasDepth ) );

    // Unpack 9 vec3 SH coefficients (must mirror packProbeAtlas's SUBVOLUME_LANES).
    vec3 c0 = s0.xyz;
    vec3 c1 = vec3( s0.w, s1.xy );
    vec3 c2 = vec3( s1.zw, s2.x );
    vec3 c3 = s2.yzw;
    vec3 c4 = s3.xyz;
    vec3 c5 = vec3( s3.w, s4.xy );
    vec3 c6 = vec3( s4.zw, s5.x );
    vec3 c7 = s5.yzw;
    vec3 c8 = s6.xyz;

    // Evaluate L2 irradiance.
    float x = worldNormal.x, y = worldNormal.y, z = worldNormal.z;

    vec3 result = c0 * 0.886227;
    result += c1 * 2.0 * 0.511664 * y;
    result += c2 * 2.0 * 0.511664 * z;
    result += c3 * 2.0 * 0.511664 * x;
    result += c4 * 2.0 * 0.429043 * x * y;
    result += c5 * 2.0 * 0.429043 * y * z;
    result += c6 * ( 0.743125 * z * z - 0.247708 );
    result += c7 * 2.0 * 0.429043 * x * z;
    result += c8 * 0.429043 * ( x * x - y * y );

    return max( result, vec3( 0.0 ) );

}
`;

// Injected after <lights_fragment_begin>, where geometryPosition/geometryNormal are view-space.
// Reconstructs world-space position/normal (inverse-view, transform inlined) and adds the
// volume's irradiance where three adds a global light probe's.
const IRRADIANCE_ADD = /* glsl */ `
{
    vec3 probeWorldPos = ( ( vec4( geometryPosition, 1.0 ) - viewMatrix[ 3 ] ) * viewMatrix ).xyz;
    vec3 probeWorldNormal = normalize( ( vec4( geometryNormal, 0.0 ) * viewMatrix ).xyz );
    irradiance += getProbeVolumeIrradiance( probeWorldPos, probeWorldNormal ) * probesIntensity * probesEnabled;
}
`;

// Inject probe-volume sampling into an existing MeshStandardMaterial so it picks up the volume's
// irradiance on top of whatever fill lights it already sees. Injected sources are identical, so
// instances that share defines share one compiled program.
export function applyProbeVolume(material: THREE.MeshStandardMaterial): void {
  material.onBeforeCompile = (shader) => {
    shader.uniforms.sceneFromView = uniforms.sceneFromView;
    shader.uniforms.probesSH = uniforms.probesSH;
    shader.uniforms.probesMin = uniforms.probesMin;
    shader.uniforms.probesMax = uniforms.probesMax;
    shader.uniforms.probesResolution = uniforms.probesResolution;
    shader.uniforms.probesIntensity = uniforms.probesIntensity;
    shader.uniforms.probesEnabled = uniforms.probesEnabled;
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <lights_pars_begin>",
        `#include <lights_pars_begin>\n${PARS_GLSL}`,
      )
      .replace(
        "#include <lights_fragment_begin>",
        `#include <lights_fragment_begin>\n${IRRADIANCE_ADD}`,
      );
  };
}
