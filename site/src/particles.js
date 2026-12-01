/*
 * Sparks that fly from one shape to another along curved paths, computed on the GPU:
 * the intro turns the petals of the flower into the logo's lotus with them, and a click
 * on the logo throws its lotus out and brings it back.
 */
import * as THREE from 'three';

const vertexShader = /* glsl */ `
attribute vec3 aSource;
attribute vec3 aTarget;
attribute vec3 aOffset;
attribute vec3 aColor;
attribute vec2 aTiming; // delay (s), size (px)
uniform float uTime;
uniform float uDuration;
uniform float uSettle;
uniform float uPixelRatio;
uniform float uDistance;
varying vec3 vColor;
varying float vAlpha;

void main() {
  float local = uTime - aTiming.x;
  float t = clamp(local / uDuration, 0.0, 1.0);
  float e = t < 0.5 ? 4.0 * t * t * t : 1.0 - pow(-2.0 * t + 2.0, 3.0) / 2.0;
  vec3 mid = mix(aSource, aTarget, 0.5) + aOffset;
  float k = 1.0 - e;
  vec3 p = k * k * aSource + 2.0 * k * e * mid + e * e * aTarget;
  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  gl_Position = projectionMatrix * mv;
  float flight = sin(t * 3.14159);
  gl_PointSize = aTiming.y * (1.0 + flight * 0.7) * uPixelRatio * (uDistance / -mv.z);
  // Additive: thousands land on the same lotus, so each one stays dim.
  vColor = mix(aColor, vec3(1.0), smoothstep(0.25, 1.0, e)) * (0.42 + flight * 0.5);
  float appear = smoothstep(-0.02, 0.12, local);
  float settle = 1.0 - smoothstep(0.0, uSettle, local - uDuration);
  vAlpha = appear * settle;
}`;

const fragmentShader = /* glsl */ `
varying vec3 vColor;
varying float vAlpha;
void main() {
  float d = length(gl_PointCoord - 0.5);
  float a = smoothstep(0.5, 0.0, d);
  a *= a;
  gl_FragColor = vec4(vColor * a * vAlpha, 1.0);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}`;

export function createParticles(scene, capacity) {
  const geometry = new THREE.BufferGeometry();
  const attribute = (name, size) => {
    const a = new THREE.BufferAttribute(new Float32Array(capacity * size), size);
    a.setUsage(THREE.DynamicDrawUsage);
    geometry.setAttribute(name, a);
    return a;
  };
  // `position` is required by three.js; the shader reads aSource/aTarget instead.
  attribute('position', 3);
  const source = attribute('aSource', 3);
  const target = attribute('aTarget', 3);
  const offset = attribute('aOffset', 3);
  const color = attribute('aColor', 3);
  const timing = attribute('aTiming', 2);
  const uniforms = {
    uTime: { value: 0 },
    uDuration: { value: 1 },
    uSettle: { value: 0.5 },
    uPixelRatio: { value: 1 },
    uDistance: { value: 1000 },
  };
  const material = new THREE.ShaderMaterial({
    uniforms,
    vertexShader,
    fragmentShader,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });
  const points = new THREE.Points(geometry, material);
  points.frustumCulled = false;
  points.visible = false;
  points.renderOrder = 3;
  scene.add(points);

  let start = 0;
  let end = 0;
  let slow = 1;

  /**
   * sources/targets/offsets/colors: Float32Array of xyz per spark (world units);
   * delays: seconds; sizes: pixels. duration and settle in seconds.
   */
  function launch({ sources, targets, offsets, colors, delays, sizes, duration, settle = 0.5 }, now, slowdown = 1) {
    const n = Math.min(capacity, delays.length);
    source.array.set(sources.subarray(0, n * 3));
    target.array.set(targets.subarray(0, n * 3));
    offset.array.set(offsets.subarray(0, n * 3));
    color.array.set(colors.subarray(0, n * 3));
    for (let i = 0; i < n; i++) {
      timing.array[i * 2] = delays[i];
      timing.array[i * 2 + 1] = sizes[i];
    }
    for (const a of [source, target, offset, color, timing]) {
      a.needsUpdate = true;
      a.clearUpdateRanges();
    }
    geometry.setDrawRange(0, n);
    uniforms.uDuration.value = duration;
    uniforms.uSettle.value = settle;
    let last = 0;
    for (let i = 0; i < n; i++) last = Math.max(last, delays[i]);
    start = now;
    slow = slowdown;
    end = now + (last + duration + settle) * 1000 * slow;
    points.visible = true;
  }

  function update(now, pixelRatio, distance) {
    if (!points.visible) return;
    uniforms.uTime.value = (now - start) / 1000 / slow;
    uniforms.uPixelRatio.value = pixelRatio;
    uniforms.uDistance.value = distance;
    if (now > end) points.visible = false;
  }

  function stop() {
    points.visible = false;
  }

  return {
    launch,
    update,
    stop,
    get busy() {
      return points.visible;
    },
  };
}
