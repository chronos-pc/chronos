/*
 * The logo in 3D: the app's icon as it looks on Windows (src/assets/app-icon.svg), a dark
 * glass tile with beveled edges and the white lotus of src/lib/logo.ts on its face, with a
 * soft glow. The tile and the lotus can appear separately (the intro builds the lotus out
 * of the petals of the blooming flower), and a band of light can sweep over the lotus.
 */
import * as THREE from 'three';
import { LOTUS, LOTUS_BOTTOM, LOTUS_TOP, SIZE, TILE } from '../../src/lib/logo.ts';
import { canvasTexture, clamp, easeOutBack, makeCanvas, roundedRectShape } from './shapes.js';

const HALF = SIZE / 2;
const BEVEL = 18;
const DEPTH = 60;
/** z of the tile's flat face, in logo units. */
export const FRONT = DEPTH / 2 + BEVEL;
/** Where the lotus layer sits, in logo units. */
export const LOTUS_Z = FRONT + 3;

/** White at the tip of the middle petal, light greys further down (as scripts/make-icon.ts). */
const FLOWER_STOPS = [
  [0, '#ffffff'],
  [0.6, '#ececf0'],
  [1, '#c4c4ca'],
];

function flowerFill(g) {
  const gradient = g.createLinearGradient(0, LOTUS_TOP, 0, LOTUS_BOTTOM);
  for (const [at, color] of FLOWER_STOPS) gradient.addColorStop(at, color);
  return gradient;
}

/** The tile's face: the icon's dark gradient and its soft shine. */
function tileTexture(res) {
  const [canvas, g] = makeCanvas(res, res);
  g.scale(res / SIZE, res / SIZE);
  const x = TILE.x + BEVEL;
  const y = TILE.y + BEVEL;
  const s = TILE.size - 2 * BEVEL;
  g.beginPath();
  g.roundRect(x, y, s, s, TILE.radius - BEVEL);
  g.clip();
  const base = g.createLinearGradient(0, y, 0, y + s);
  base.addColorStop(0, 'rgba(36,36,42,0.96)');
  base.addColorStop(1, 'rgba(8,8,10,0.98)');
  g.fillStyle = base;
  g.fillRect(x, y, s, s);
  const shine = g.createRadialGradient(x + 0.28 * s, y + 0.1 * s, 0, x + 0.28 * s, y + 0.1 * s, 0.85 * s);
  shine.addColorStop(0, 'rgba(255,255,255,0.14)');
  shine.addColorStop(1, 'rgba(255,255,255,0)');
  g.fillStyle = shine;
  g.fillRect(x, y, s, s);
  return canvasTexture(canvas);
}

/** The white lotus and its glow, on a transparent square. */
function lotusTexture(res) {
  const [canvas, g] = makeCanvas(res, res);
  g.scale(res / SIZE, res / SIZE);
  const path = new Path2D(LOTUS);
  g.fillStyle = flowerFill(g);
  g.save();
  g.filter = `blur(${Math.max(4, Math.round(22 * (res / SIZE)))}px)`;
  g.globalAlpha = 0.38;
  g.fill(path, 'evenodd');
  g.restore();
  g.fill(path, 'evenodd');
  return canvasTexture(canvas);
}

/**
 * `count` random points inside the lotus (even-odd fill), in logo units centered on the
 * tile (x right, y up). The intro sends the petals' sparks there.
 */
export function lotusPoints(count) {
  const res = 512;
  const [, g] = makeCanvas(res, res);
  g.scale(res / SIZE, res / SIZE);
  g.fillStyle = '#ffffff';
  g.fill(new Path2D(LOTUS), 'evenodd');
  const alpha = g.getImageData(0, 0, res, res).data;
  const inside = [];
  for (let y = 0; y < res; y++) {
    for (let x = 0; x < res; x++) if (alpha[(y * res + x) * 4 + 3] > 127) inside.push(x, y);
  }
  const points = new Float32Array(count * 2);
  const k = SIZE / res;
  for (let i = 0; i < count; i++) {
    const j = ((Math.random() * inside.length) / 2) | 0;
    points[2 * i] = (inside[2 * j] + Math.random()) * k - HALF;
    points[2 * i + 1] = HALF - (inside[2 * j + 1] + Math.random()) * k;
  }
  return points;
}

const lotusVertex = /* glsl */ `
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}`;

const lotusFragment = /* glsl */ `
uniform sampler2D map;
uniform float uOpacity;
uniform float uShine;
varying vec2 vUv;
void main() {
  vec4 c = texture2D(map, vUv);
  // A diagonal band of light, from the bottom left to the top right.
  float band = 1.0 - smoothstep(0.0, 0.09, abs(vUv.x * 0.75 + vUv.y * 0.55 - uShine));
  gl_FragColor = vec4(c.rgb * (1.0 + band * 1.1), c.a * uOpacity);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}`;

export function createLogo({ faceRes = 1024, detail = 1 } = {}) {
  const group = new THREE.Group();

  // Tile: a rounded square, extruded with a bevel, in dark lacquered glass.
  const shape = roundedRectShape(TILE.size - 2 * BEVEL, TILE.size - 2 * BEVEL, TILE.radius - BEVEL);
  const tileGeometry = new THREE.ExtrudeGeometry(shape, {
    depth: DEPTH,
    bevelEnabled: true,
    bevelThickness: BEVEL,
    bevelSize: BEVEL,
    bevelSegments: Math.round(8 * detail),
    curveSegments: Math.round(36 * detail),
  });
  tileGeometry.translate(0, 0, -DEPTH / 2);
  const tileMaterial = new THREE.MeshPhysicalMaterial({
    color: 0x0e0e11,
    roughness: 0.3,
    metalness: 0.1,
    clearcoat: 0.7,
    clearcoatRoughness: 0.25,
    envMapIntensity: 0.45,
    transparent: true,
  });
  const tile = new THREE.Mesh(tileGeometry, tileMaterial);
  group.add(tile);

  const faceMaterial = new THREE.MeshBasicMaterial({ map: tileTexture(faceRes), transparent: true, depthWrite: false });
  const face = new THREE.Mesh(new THREE.PlaneGeometry(SIZE, SIZE), faceMaterial);
  face.position.z = FRONT + 0.6;
  group.add(face);

  const lotusMaterial = new THREE.ShaderMaterial({
    uniforms: { map: { value: lotusTexture(faceRes) }, uOpacity: { value: 1 }, uShine: { value: -1 } },
    vertexShader: lotusVertex,
    fragmentShader: lotusFragment,
    transparent: true,
    depthWrite: false,
  });
  const lotus = new THREE.Mesh(new THREE.PlaneGeometry(SIZE, SIZE), lotusMaterial);
  lotus.position.z = LOTUS_Z;
  group.add(lotus);

  /** The bottom of the lotus, where the page's curve leaves it (logo units). */
  const lotusBase = new THREE.Vector3(0, HALF - LOTUS_BOTTOM + 4, LOTUS_Z);

  /** Tile from invisible (0) to in place (1). */
  function setTile(p) {
    tileMaterial.opacity = p;
    faceMaterial.opacity = p;
    tile.visible = face.visible = p > 0.001;
    const s = 0.9 + 0.1 * easeOutBack(clamp(p));
    tile.scale.set(s, s, 1);
    face.scale.set(s, s, 1);
    const opaque = p >= 1;
    if (opaque === tileMaterial.transparent) {
      tileMaterial.transparent = !opaque;
      tileMaterial.needsUpdate = true;
    }
  }

  /** The white lotus from invisible (0) to shown (1). */
  function setLotus(p) {
    lotusMaterial.uniforms.uOpacity.value = clamp(p);
    lotus.visible = p > 0.001;
  }

  let shineStart = -1e9;
  /** A band of light sweeps over the lotus. */
  function shine(now) {
    if (now - shineStart > 1200) shineStart = now;
  }

  function update(now) {
    const t = (now - shineStart) / 1100;
    lotusMaterial.uniforms.uShine.value = t >= 0 && t < 1 ? -0.25 + t * 1.8 : -1;
  }

  return { group, lotusBase, setTile, setLotus, shine, update };
}
