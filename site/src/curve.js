/*
 * The curve that runs through the whole page (the reference site had a chain): a glowing
 * tube through points taken from the layout, drawn as the visitor scrolls. It leaves the
 * logo's ring, becomes the chart of a typical day, weaves between the screenshots and ends
 * under the last sentence.
 */
import * as THREE from 'three';
import { clamp } from './shapes.js';

const RADIAL = 10;
const CORE = 3.4;
const GLOW = 16;

const glowVertex = /* glsl */ `
varying vec3 vNormalView;
varying vec3 vView;
varying vec3 vColor;
void main() {
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vNormalView = normalize(normalMatrix * normal);
  vView = normalize(-mv.xyz);
  vColor = color;
  gl_Position = projectionMatrix * mv;
}`;

const glowFragment = /* glsl */ `
uniform float uOpacity;
varying vec3 vNormalView;
varying vec3 vView;
varying vec3 vColor;
void main() {
  float facing = abs(dot(normalize(vNormalView), normalize(vView)));
  float a = pow(facing, 2.4) * uOpacity;
  gl_FragColor = vec4(vColor * a, 1.0);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}`;

export function createCurve(scene, { glowMap }) {
  // Brighter than white on purpose: the bloom (threshold 1) only catches the curve,
  // never the screenshots.
  const coreMaterial = new THREE.MeshBasicMaterial({ vertexColors: true });
  coreMaterial.color.setScalar(4);
  const glowMaterial = new THREE.ShaderMaterial({
    uniforms: { uOpacity: { value: 0.55 } },
    vertexShader: glowVertex,
    fragmentShader: glowFragment,
    vertexColors: true,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
  });

  const head = new THREE.Group();
  const halo = new THREE.Sprite(
    new THREE.SpriteMaterial({ map: glowMap, blending: THREE.AdditiveBlending, depthWrite: false, transparent: true }),
  );
  halo.scale.set(120, 120, 1);
  const dot = new THREE.Mesh(new THREE.SphereGeometry(6, 24, 16), new THREE.MeshBasicMaterial({ color: 0xffffff }));
  dot.material.color.setScalar(3);
  head.add(halo, dot);
  head.visible = false;
  scene.add(head);

  const dotGeometry = new THREE.SphereGeometry(1, 16, 12);
  let core = null;
  let glow = null;
  let spaced = [];
  let colors = null;
  let reveal = null;
  let segments = 0;
  let shown = 0;
  let introLimit = 0;
  let markers = [];

  function dispose() {
    for (const mesh of [core, glow]) {
      if (!mesh) continue;
      scene.remove(mesh);
      mesh.geometry.dispose();
    }
    for (const marker of markers) if (marker.mesh) scene.remove(marker.mesh);
    markers = [];
  }

  /** How many steps of the curve are drawn once the page is scrolled to `scroll`. */
  function countAt(scroll) {
    let lo = 0;
    let hi = reveal.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (reveal[mid] <= scroll) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }

  function nearest(point) {
    let best = 0;
    let bestDistance = Infinity;
    for (let i = 0; i < spaced.length; i++) {
      const d = spaced[i].distanceToSquared(point);
      if (d < bestDistance) {
        bestDistance = d;
        best = i;
      }
    }
    return best;
  }

  /**
   * points: Vector3 in world units (1 unit = 1 CSS pixel at z = 0).
   * colorAt(point) → linear [r, g, b]. H: viewport height. maxScroll: page scroll range.
   * marks: [{ point, size?, element? }]: dots that pop and elements that light up when
   * the curve reaches them.
   */
  function build(points, { colorAt, H, maxScroll, fade = 170, marks = [], thin = false }) {
    dispose();
    // On a phone the text fills the width: a finer line that glows less.
    const radius = thin ? CORE * 0.75 : CORE;
    const glowRadius = thin ? GLOW * 0.7 : GLOW;
    glowMaterial.uniforms.uOpacity.value = thin ? 0.38 : 0.55;
    const path = new THREE.CatmullRomCurve3(points, false, 'centripetal');
    segments = Math.round(clamp(path.getLength() / 6, 300, 5000));
    spaced = path.getSpacedPoints(segments);

    colors = new Float32Array((segments + 1) * (RADIAL + 1) * 3);
    let along = 0;
    for (let i = 0; i <= segments; i++) {
      if (i) along += spaced[i].distanceTo(spaced[i - 1]);
      const [r, g, b] = colorAt(spaced[i]);
      const k = clamp(along / fade) ** 2;
      for (let j = 0; j <= RADIAL; j++) {
        const o = (i * (RADIAL + 1) + j) * 3;
        colors[o] = r * k;
        colors[o + 1] = g * k;
        colors[o + 2] = b * k;
      }
    }
    const colorAttribute = new THREE.BufferAttribute(colors, 3);
    const coreGeometry = new THREE.TubeGeometry(path, segments, radius, RADIAL, false);
    const glowGeometry = new THREE.TubeGeometry(path, segments, glowRadius, RADIAL, false);
    coreGeometry.setAttribute('color', colorAttribute);
    glowGeometry.setAttribute('color', colorAttribute);
    core = new THREE.Mesh(coreGeometry, coreMaterial);
    glow = new THREE.Mesh(glowGeometry, glowMaterial);
    core.frustumCulled = glow.frustumCulled = false;
    glow.renderOrder = 2;
    scene.add(core, glow);

    // When each step appears: as its height comes into view, and one pixel of scroll draws
    // at most nine of length (so the flat runs, like the chart, draw as you scroll too).
    reveal = new Float32Array(segments + 1);
    let previous = -Infinity;
    for (let i = 0; i <= segments; i++) {
      const pageY = -spaced[i].y;
      const step = i ? spaced[i].distanceTo(spaced[i - 1]) * 0.11 : 0;
      previous = Math.max(i ? previous + step : -Infinity, pageY - H * 0.68);
      reveal[i] = previous;
    }
    const last = reveal[segments];
    const limit = Math.max(1, maxScroll - 4);
    if (last > limit) {
      const k = limit / last;
      for (let i = 0; i <= segments; i++) if (reveal[i] > 0) reveal[i] *= k;
    }
    introLimit = countAt(0);

    markers = marks.map((mark) => {
      const index = nearest(mark.point);
      let mesh = null;
      if (mark.size) {
        mesh = new THREE.Mesh(dotGeometry, new THREE.MeshBasicMaterial());
        const o = index * (RADIAL + 1) * 3;
        mesh.material.color.setRGB(colors[o] * 2.6, colors[o + 1] * 2.6, colors[o + 2] * 2.6);
        mesh.position.copy(mark.point);
        mesh.scale.setScalar(0.001);
        mesh.userData.size = mark.size;
        scene.add(mesh);
      }
      return { index, mesh, element: mark.element ?? null, on: false };
    });
    shown = Math.min(shown, segments);
  }

  /** intro: null after the intro, else 0..1 (the curve grows out of the ring). */
  function update(scroll, intro, now) {
    if (!core) return;
    let target = countAt(scroll);
    if (intro !== null) target = Math.min(target, introLimit * intro);
    shown += (target - shown) * 0.14;
    if (Math.abs(target - shown) < 0.02) shown = target;
    const count = Math.min(segments, Math.floor(shown));
    core.geometry.setDrawRange(0, count * RADIAL * 6);
    glow.geometry.setDrawRange(0, count * RADIAL * 6);

    head.visible = count > 2;
    if (head.visible) {
      const i = Math.min(count, segments);
      head.position.copy(spaced[i]);
      const o = i * (RADIAL + 1) * 3;
      halo.material.color.setRGB(colors[o], colors[o + 1], colors[o + 2]);
      const done = count >= segments;
      const pulse = 1 + (done ? 0.28 : 0.1) * Math.sin(now * (done ? 0.0035 : 0.008));
      halo.scale.setScalar((done ? 150 : 110) * pulse);
      dot.scale.setScalar(done ? 1.25 : 1);
    }

    for (const marker of markers) {
      const on = count >= marker.index;
      if (marker.mesh) {
        const goal = on ? marker.mesh.userData.size : 0.001;
        const s = marker.mesh.scale.x + (goal - marker.mesh.scale.x) * 0.18;
        marker.mesh.scale.setScalar(s);
      }
      if (on !== marker.on) {
        marker.on = on;
        marker.element?.classList.toggle('is-on', on);
      }
    }
  }

  return {
    build,
    update,
    get done() {
      return reveal !== null && shown >= segments;
    },
  };
}
