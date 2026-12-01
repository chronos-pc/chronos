/*
 * The intro's lotus: four crowns of petals that open one after the other, outer first,
 * around a glowing golden heart (seed pod and stamens), with pollen rising and rings
 * spreading on the water. Units: the outer petals are about one unit long; the caller
 * places and scales the group (world units are CSS pixels).
 *
 * `sample(count)` gives points on the petals as they are now (world space) with their
 * colors: the intro turns them into the sparks that build the logo.
 */
import * as THREE from 'three';
import { mix } from './color.js';
import { canvasTexture, clamp, easeOutBack, makeCanvas } from './shapes.js';

/** Crowns of petals, outer first: count, size, where they start, how far they open. */
const CROWNS = [
  { n: 12, length: 0.95, width: 0.34, radius: 0.2, height: -0.03, closed: 0.18, open: 1.48, cup: 0.42, delay: 0.0, offset: Math.PI / 12 },
  { n: 10, length: 0.82, width: 0.31, radius: 0.17, height: 0.0, closed: 0.13, open: 1.1, cup: 0.46, delay: 0.26, offset: 0 },
  { n: 8, length: 0.66, width: 0.26, radius: 0.14, height: 0.03, closed: 0.09, open: 0.74, cup: 0.52, delay: 0.52, offset: Math.PI / 8 },
  { n: 6, length: 0.46, width: 0.19, radius: 0.105, height: 0.05, closed: 0.05, open: 0.36, cup: 0.58, delay: 0.78, offset: Math.PI / 6 },
];
/** Seconds a crown takes to open. */
const OPENING = 1.45;
/** When the flower is fully open (seconds after the start of the bloom). */
export const BLOOM_END = CROWNS[CROWNS.length - 1].delay + OPENING + 0.15;

/** Petal colors from the base (0) to the tip (1): cream, white, then pink. */
const PETAL_STOPS = [
  [0, '#f4efd2'],
  [0.16, '#fff8f1'],
  [0.55, '#fff1f5'],
  [0.82, '#ffc3da'],
  [1, '#ff8dbb'],
];

function petalColor(v) {
  for (let i = 0; i < PETAL_STOPS.length - 1; i++) {
    const [p0, c0] = PETAL_STOPS[i];
    const [p1, c1] = PETAL_STOPS[i + 1];
    if (v <= p1) return mix(c0, c1, (v - p0) / (p1 - p0));
  }
  return mix(PETAL_STOPS[3][1], PETAL_STOPS[4][1], 1);
}

/** Painted petal: the color ramp, pinker edges and fine veins running to the tip. */
function petalTexture() {
  const W = 256;
  const H = 512;
  const [canvas, g] = makeCanvas(W, H);
  const ramp = g.createLinearGradient(0, H, 0, 0);
  for (const [at, color] of PETAL_STOPS) ramp.addColorStop(at, color);
  g.fillStyle = ramp;
  g.fillRect(0, 0, W, H);
  const edges = g.createLinearGradient(0, 0, W, 0);
  edges.addColorStop(0, 'rgba(255,128,180,0.45)');
  edges.addColorStop(0.22, 'rgba(255,128,180,0)');
  edges.addColorStop(0.78, 'rgba(255,128,180,0)');
  edges.addColorStop(1, 'rgba(255,128,180,0.45)');
  g.fillStyle = edges;
  g.fillRect(0, 0, W, H);
  g.strokeStyle = 'rgba(255,255,255,0.35)';
  g.lineWidth = 1.4;
  for (let k = -7; k <= 7; k++) {
    g.beginPath();
    g.moveTo(W / 2 + k * 3, H);
    g.bezierCurveTo(W / 2 + k * 15, H * 0.62, W / 2 + k * 12, H * 0.25, W / 2 + k * 2, 6);
    g.stroke();
  }
  return canvasTexture(canvas);
}

/** Width of a petal along its length (0 at the base, 1 at the tip): a pointed oval. */
function widthAt(v) {
  if (v < 0.55) return 0.3 + 0.7 * Math.sin((v / 0.55) * (Math.PI / 2));
  const s = (v - 0.55) / 0.45;
  return Math.cos(s * (Math.PI / 2)) ** 1.15;
}

/**
 * One petal, standing on its base: +Y along it, +Z across it, -X toward the heart of
 * the flower (its inside is hollow like a spoon, its tip curls in a little).
 */
function petalGeometry({ length, width, cup }) {
  const SU = 14;
  const SV = 26;
  const positions = [];
  const uvs = [];
  const index = [];
  for (let j = 0; j <= SV; j++) {
    const v = j / SV;
    const w = widthAt(v) * width;
    const hollow = 0.35 + 0.65 * Math.sin(Math.PI * Math.min(1, v * 1.15));
    for (let i = 0; i <= SU; i++) {
      const u = (i / SU) * 2 - 1;
      const x = -cup * width * u * u * hollow - 0.07 * length * v ** 3 + 0.03 * length * Math.sin(Math.PI * v);
      positions.push(x, v * length, u * w);
      uvs.push(u * 0.5 + 0.5, v);
    }
  }
  for (let j = 0; j < SV; j++) {
    for (let i = 0; i < SU; i++) {
      const a = j * (SU + 1) + i;
      const b = a + SU + 1;
      index.push(a, b, a + 1, a + 1, b, b + 1);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  // Areas of the triangles, to spread the sparks evenly.
  const p = geometry.attributes.position;
  const A = new THREE.Vector3();
  const B = new THREE.Vector3();
  const C = new THREE.Vector3();
  const areas = new Float32Array(index.length / 3);
  let total = 0;
  for (let t = 0; t < areas.length; t++) {
    A.fromBufferAttribute(p, index[3 * t]);
    B.fromBufferAttribute(p, index[3 * t + 1]);
    C.fromBufferAttribute(p, index[3 * t + 2]);
    total += B.sub(A).cross(C.sub(A)).length() / 2;
    areas[t] = total;
  }
  geometry.userData = { areas, total };
  return geometry;
}

/** The top of the seed pod: yellow green with its round holes. */
function podTexture() {
  const [canvas, g] = makeCanvas(256, 256);
  const base = g.createRadialGradient(128, 128, 10, 128, 128, 128);
  base.addColorStop(0, '#e9ef9a');
  base.addColorStop(1, '#b7c450');
  g.fillStyle = base;
  g.fillRect(0, 0, 256, 256);
  g.fillStyle = 'rgba(92,104,30,0.75)';
  const holes = [[128, 128]];
  for (let k = 0; k < 7; k++) holes.push([128 + 58 * Math.cos((k / 7) * Math.PI * 2), 128 + 58 * Math.sin((k / 7) * Math.PI * 2)]);
  for (let k = 0; k < 13; k++) holes.push([128 + 100 * Math.cos((k / 13) * Math.PI * 2 + 0.2), 128 + 100 * Math.sin((k / 13) * Math.PI * 2 + 0.2)]);
  for (const [x, y] of holes) {
    g.beginPath();
    g.arc(x, y, 11, 0, Math.PI * 2);
    g.fill();
  }
  return canvasTexture(canvas);
}

export function createLotus(scene, { glowMap }) {
  const group = new THREE.Group();
  const flower = new THREE.Group();
  group.add(flower);
  group.visible = false;
  scene.add(group);

  const map = petalTexture();
  const petalMaterial = new THREE.MeshPhysicalMaterial({
    map,
    emissiveMap: map,
    color: new THREE.Color(0.66, 0.66, 0.66),
    emissive: new THREE.Color(1, 1, 1),
    emissiveIntensity: 0.035,
    envMapIntensity: 0.45,
    roughness: 0.5,
    metalness: 0,
    sheen: 0.35,
    sheenColor: new THREE.Color('#ffd3e6'),
    sheenRoughness: 0.45,
    side: THREE.DoubleSide,
    transparent: true,
  });

  // ---- Petals ----
  const petals = [];
  CROWNS.forEach((crown, c) => {
    const geometry = petalGeometry(crown);
    for (let i = 0; i < crown.n; i++) {
      const yaw = new THREE.Group();
      yaw.rotation.y = -(crown.offset + (i / crown.n) * Math.PI * 2 + (Math.random() - 0.5) * 0.08);
      const tilt = new THREE.Group();
      tilt.position.set(crown.radius, crown.height, 0);
      const mesh = new THREE.Mesh(geometry, petalMaterial);
      const s = 0.94 + Math.random() * 0.1;
      mesh.scale.set(1.25, s, s);
      tilt.add(mesh);
      yaw.add(tilt);
      flower.add(yaw);
      petals.push({
        crown: c,
        tilt,
        mesh,
        size: s,
        delay: crown.delay + Math.random() * 0.12,
        extra: (Math.random() - 0.5) * 0.08,
        seed: Math.random() * 6.28,
      });
    }
  });

  // ---- Heart: seed pod, stamens, warm light ----
  const podSide = new THREE.MeshStandardMaterial({
    color: '#c3cf5c',
    roughness: 0.55,
    emissive: '#8f9d33',
    emissiveIntensity: 0.35,
    transparent: true,
  });
  const podTop = new THREE.MeshStandardMaterial({
    map: podTexture(),
    roughness: 0.6,
    emissive: '#d4dd6a',
    emissiveIntensity: 0.45,
    transparent: true,
  });
  const pod = new THREE.Mesh(new THREE.CylinderGeometry(0.105, 0.08, 0.1, 40), [podSide, podTop, podSide]);
  pod.position.y = 0.075;
  flower.add(pod);

  const STAMENS = 72;
  const gold = new THREE.MeshStandardMaterial({ color: '#ffd77a', emissive: '#ffb53d', emissiveIntensity: 0.9, roughness: 0.4, transparent: true });
  const filaments = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.0035, 0.0035, 1, 5), gold, STAMENS);
  const anthers = new THREE.InstancedMesh(new THREE.SphereGeometry(0.011, 8, 6), gold, STAMENS);
  flower.add(filaments, anthers);
  const stamens = Array.from({ length: STAMENS }, (_, i) => ({
    angle: (i / STAMENS) * Math.PI * 2 + Math.random() * 0.1,
    length: 0.1 + Math.random() * 0.035,
    lean: Math.random() * 0.25,
  }));

  // No falloff: world units are pixels, the light only has to warm the petals.
  const light = new THREE.PointLight('#ffcf94', 0, 0, 0);
  light.position.y = 0.25;
  flower.add(light);
  const heartGlow = new THREE.Sprite(
    new THREE.SpriteMaterial({ map: glowMap, color: '#ffc983', blending: THREE.AdditiveBlending, depthWrite: false, transparent: true }),
  );
  heartGlow.position.y = 0.14;
  flower.add(heartGlow);

  // ---- Pollen rising above the flower ----
  const POLLEN = 140;
  const pollenSeeds = new Float32Array(POLLEN * 4);
  for (let i = 0; i < POLLEN; i++) {
    pollenSeeds.set([Math.random() * 6.28, Math.sqrt(Math.random()) * 0.75, Math.random(), 0.04 + Math.random() * 0.08], i * 4);
  }
  const pollenPositions = new Float32Array(POLLEN * 3);
  const pollenGeometry = new THREE.BufferGeometry();
  pollenGeometry.setAttribute('position', new THREE.BufferAttribute(pollenPositions, 3));
  const pollen = new THREE.Points(
    pollenGeometry,
    new THREE.PointsMaterial({
      map: glowMap,
      color: '#ffe2a6',
      size: 6,
      sizeAttenuation: false,
      transparent: true,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    }),
  );
  pollen.frustumCulled = false;
  flower.add(pollen);

  // ---- Rings on the water ----
  const rings = [0.15, 0.75, 1.35].map((start) => {
    const ring = new THREE.Mesh(
      new THREE.RingGeometry(0.985, 1, 128),
      new THREE.MeshBasicMaterial({ color: '#ffe9f2', transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide }),
    );
    ring.rotation.x = -Math.PI / 2;
    ring.position.y = -0.05;
    ring.userData.start = start;
    flower.add(ring);
    return ring;
  });

  let fade = 1;
  const m = new THREE.Matrix4();
  const q = new THREE.Quaternion();
  const up = new THREE.Vector3(0, 1, 0);
  const dir = new THREE.Vector3();
  const base = new THREE.Vector3();
  const at = new THREE.Vector3();
  const scale = new THREE.Vector3();

  /** The bloom, `t` seconds after it started (negative: still a closed bud). */
  function setBloom(t, now) {
    for (const petal of petals) {
      const crown = CROWNS[petal.crown];
      const k = clamp((t - petal.delay) / OPENING);
      const e = easeOutBack(k, 1.05);
      const sway = k >= 1 ? Math.sin(now * 0.0011 + petal.seed) * 0.018 : 0;
      petal.tilt.rotation.z = -(crown.closed + (crown.open + petal.extra - crown.closed) * e + sway);
      petal.mesh.scale.x = 1.25 - 0.25 * Math.min(1, e);
    }
    const open = clamp(t / BLOOM_END);
    // Stamens lean out as the heart opens.
    stamens.forEach((s, i) => {
      const lean = 0.15 + (0.55 + s.lean) * open;
      dir.set(Math.sin(lean) * Math.cos(s.angle), Math.cos(lean), Math.sin(lean) * Math.sin(s.angle));
      base.set(0.1 * Math.cos(s.angle), 0.05, 0.1 * Math.sin(s.angle));
      q.setFromUnitVectors(up, dir);
      const len = s.length * (0.4 + 0.6 * open);
      m.compose(at.copy(base).addScaledVector(dir, len / 2), q, scale.set(1, len, 1));
      filaments.setMatrixAt(i, m);
      m.compose(at.copy(base).addScaledVector(dir, len), q, scale.set(1, 1.9, 1));
      anthers.setMatrixAt(i, m);
    });
    filaments.instanceMatrix.needsUpdate = true;
    anthers.instanceMatrix.needsUpdate = true;
    // Warm light from the heart.
    light.intensity = 0.45 * open * fade;
    heartGlow.material.opacity = (0.15 + 0.3 * open) * fade;
    heartGlow.scale.setScalar(0.45 + 0.25 * open);
    // Pollen drifting up.
    for (let i = 0; i < POLLEN; i++) {
      const [a, r, phase, speed] = pollenSeeds.subarray(i * 4, i * 4 + 4);
      const h = (phase + (now / 1000) * speed) % 1;
      pollenPositions[i * 3] = Math.cos(a + h * 2) * r * (0.6 + h * 0.6);
      pollenPositions[i * 3 + 1] = 0.12 + h * 0.9;
      pollenPositions[i * 3 + 2] = Math.sin(a + h * 2) * r * (0.6 + h * 0.6);
    }
    pollenGeometry.attributes.position.needsUpdate = true;
    pollen.material.opacity = clamp((t - 0.8) / 1.2) * 0.7 * fade;
    for (const ring of rings) {
      const k = clamp((t - ring.userData.start) / 2.4);
      ring.visible = k > 0 && k < 1;
      const r = 0.35 + 1.0 * (1 - (1 - k) ** 2);
      ring.scale.set(r, r, 1);
      ring.material.opacity = 0.2 * (1 - k) * fade;
    }
  }

  /** Everything from visible (1) to gone (0). */
  function setFade(o) {
    fade = clamp(o);
    petalMaterial.opacity = fade;
    podSide.opacity = podTop.opacity = gold.opacity = fade;
    group.visible = fade > 0.002;
  }

  /** Points on the petals as they are now, in world space, with linear colors. */
  function sample(count) {
    group.updateMatrixWorld(true);
    const positions = new Float32Array(count * 3);
    const colors = new Float32Array(count * 3);
    const weights = [];
    let total = 0;
    for (const petal of petals) {
      total += petal.mesh.geometry.userData.total * petal.size * petal.size;
      weights.push(total);
    }
    const a = new THREE.Vector3();
    const b = new THREE.Vector3();
    const c = new THREE.Vector3();
    const p = new THREE.Vector3();
    for (let k = 0; k < count; k++) {
      // A few sparks come from the golden heart.
      if (Math.random() < 0.07) {
        const angle = Math.random() * Math.PI * 2;
        const r = Math.random() * 0.13;
        p.set(Math.cos(angle) * r, 0.08 + Math.random() * 0.1, Math.sin(angle) * r).applyMatrix4(flower.matrixWorld);
        positions.set([p.x, p.y, p.z], k * 3);
        colors.set([1, 0.62, 0.2], k * 3);
        continue;
      }
      const pick = Math.random() * total;
      let lo = 0;
      let hi = weights.length - 1;
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if (weights[mid] < pick) lo = mid + 1;
        else hi = mid;
      }
      const mesh = petals[lo].mesh;
      const { areas, total: area } = mesh.geometry.userData;
      const t = Math.random() * area;
      let tlo = 0;
      let thi = areas.length - 1;
      while (tlo < thi) {
        const mid = (tlo + thi) >> 1;
        if (areas[mid] < t) tlo = mid + 1;
        else thi = mid;
      }
      const index = mesh.geometry.index.array;
      const position = mesh.geometry.attributes.position;
      const uv = mesh.geometry.attributes.uv;
      let u = Math.random();
      let v = Math.random();
      if (u + v > 1) {
        u = 1 - u;
        v = 1 - v;
      }
      const ia = index[3 * tlo];
      const ib = index[3 * tlo + 1];
      const ic = index[3 * tlo + 2];
      a.fromBufferAttribute(position, ia);
      b.fromBufferAttribute(position, ib);
      c.fromBufferAttribute(position, ic);
      p.copy(a)
        .addScaledVector(b.sub(a), u)
        .addScaledVector(c.sub(a), v)
        .applyMatrix4(mesh.matrixWorld);
      positions.set([p.x, p.y, p.z], k * 3);
      const along = uv.getY(ia) + (uv.getY(ib) - uv.getY(ia)) * u + (uv.getY(ic) - uv.getY(ia)) * v;
      colors.set(petalColor(clamp(along)), k * 3);
    }
    return { positions, colors };
  }

  return { group, flower, setBloom, setFade, sample };
}
