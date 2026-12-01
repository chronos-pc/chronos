/*
 * The background: the app's night look (Épure sombre, #121212), drawn by one full-screen
 * shader behind everything. During the intro a warm light glows behind the lotus.
 */
import * as THREE from 'three';

const vertexShader = /* glsl */ `
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}`;

const fragmentShader = /* glsl */ `
uniform vec2 uRes;
uniform vec2 uGlowAt;
uniform float uGlow;
uniform float uTime;
varying vec2 vUv;

float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

void main() {
  float aspect = uRes.x / uRes.y;
  vec2 p = vec2(vUv.x * aspect, vUv.y);
  vec2 g = vec2(uGlowAt.x * aspect, uGlowAt.y);
  float d2 = dot(p - g, p - g);
  vec3 color = vec3(0.0061);
  color += vec3(1.0, 0.82, 0.72) * uGlow * 0.022 * exp(-d2 / 0.06);
  color += vec3(0.72, 0.66, 1.0) * uGlow * 0.008 * exp(-d2 / 0.4);
  vec2 q = vUv - 0.5;
  color *= 1.0 - dot(q, q) * 0.5;
  gl_FragColor = vec4(color, 1.0);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
  gl_FragColor.rgb += (hash(gl_FragCoord.xy + fract(uTime)) - 0.5) / 255.0;
}`;

export function createAurora(scene) {
  const uniforms = {
    uRes: { value: new THREE.Vector2(1, 1) },
    uGlowAt: { value: new THREE.Vector2(0.5, 0.6) },
    uGlow: { value: 0 },
    uTime: { value: 0 },
  };
  const mesh = new THREE.Mesh(
    new THREE.PlaneGeometry(2, 2),
    new THREE.ShaderMaterial({ uniforms, vertexShader, fragmentShader, depthTest: false, depthWrite: false }),
  );
  mesh.frustumCulled = false;
  mesh.renderOrder = -10;
  scene.add(mesh);

  /** glow: 0..1; x, y: where it shines, 0..1 from the bottom left of the screen. */
  function update(now, W, H, glow = 0, x = 0.5, y = 0.6) {
    uniforms.uTime.value = now / 1000;
    uniforms.uRes.value.set(W, H);
    uniforms.uGlow.value = glow;
    uniforms.uGlowAt.value.set(x, y);
  }

  return { update };
}
