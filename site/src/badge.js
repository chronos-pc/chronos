/*
 * The "fiche" at the end of the page: Chronos's badge, hanging from a strap like a
 * conference badge, with the 3D logo in its middle. A verlet rope holds it: it swings in
 * when the section comes into view, follows the pointer when grabbed, can be thrown, and a
 * tap flips it over to its back.
 */
import * as THREE from 'three';
import { TILE } from '../../src/lib/logo.ts';
import { createLogo, FRONT } from './logo3d.js';
import { canvasTexture, clamp, makeCanvas, roundedRectShape } from './shapes.js';

const CARD_W = 300;
const CARD_H = 420;
const CARD_R = 24;
const DEPTH = 5;
const BEVEL = 2;
const FACE = DEPTH / 2 + BEVEL;
/** From the end of the strap to the top edge of the card. */
const TOP = 24;
const SLOT = { y: 20, w: 58, h: 10 };
const SEGMENTS = 18;
const SAMPLES = 64;
const GRAVITY = 2600;
const STEP = 1 / 120;
const STRAP = 26;
const BAR_COLORS = ['#5ee6c0', '#ff6fae', '#a88bff'];

const DISPLAY = '"Archivo Variable", "Arial Black", sans-serif';
const TEXT = '"Inter Variable", "Segoe UI", sans-serif';

function displayFont(g, weight, size) {
  g.font = `${weight} expanded ${size}px ${DISPLAY}`;
  if ('fontStretch' in g) g.fontStretch = 'expanded';
}

function textFont(g, weight, size) {
  g.font = `${weight} ${size}px ${TEXT}`;
  if ('fontStretch' in g) g.fontStretch = 'normal';
}

/** Letter-spaced text (canvas letterSpacing is not everywhere yet). */
function spacedText(g, text, x, y, spacing, align = 'left') {
  const chars = [...text];
  const widths = chars.map((ch) => g.measureText(ch).width);
  const total = widths.reduce((a, b) => a + b, 0) + spacing * (chars.length - 1);
  let cx = align === 'center' ? x - total / 2 : align === 'right' ? x - total : x;
  const previous = g.textAlign;
  g.textAlign = 'left';
  chars.forEach((ch, i) => {
    g.fillText(ch, cx, y);
    cx += widths[i] + spacing;
  });
  g.textAlign = previous;
}

function slotPath(g) {
  g.beginPath();
  g.roundRect(CARD_W / 2 - SLOT.w / 2, SLOT.y - SLOT.h / 2, SLOT.w, SLOT.h, SLOT.h / 2);
}

/** Glass background shared by both faces, with the slot cut out. */
function cardBase(g, tint) {
  g.save();
  g.beginPath();
  g.roundRect(0, 0, CARD_W, CARD_H, CARD_R);
  g.clip();
  const base = g.createLinearGradient(0, 0, 0, CARD_H);
  base.addColorStop(0, '#2a2a33');
  base.addColorStop(1, '#0c0c11');
  g.fillStyle = base;
  g.fillRect(0, 0, CARD_W, CARD_H);
  const glow = (x, y, r, color) => {
    const gradient = g.createRadialGradient(x, y, 0, x, y, r);
    gradient.addColorStop(0, color);
    gradient.addColorStop(1, 'rgba(0,0,0,0)');
    g.fillStyle = gradient;
    g.fillRect(0, 0, CARD_W, CARD_H);
  };
  glow(CARD_W * 0.92, CARD_H * 0.95, CARD_H * 0.75, tint);
  glow(CARD_W * 0.02, 0, CARD_H * 0.55, 'rgba(94,230,192,0.11)');
  glow(CARD_W * 0.3, CARD_H * 0.04, CARD_H * 0.5, 'rgba(255,255,255,0.07)');
  g.restore();
  const rim = g.createLinearGradient(0, 0, CARD_W, CARD_H);
  rim.addColorStop(0, 'rgba(255,255,255,0.42)');
  rim.addColorStop(0.45, 'rgba(255,255,255,0.05)');
  rim.addColorStop(1, 'rgba(255,255,255,0.2)');
  g.strokeStyle = rim;
  g.lineWidth = 1.5;
  g.beginPath();
  g.roundRect(0.75, 0.75, CARD_W - 1.5, CARD_H - 1.5, CARD_R - 0.75);
  g.stroke();
  g.save();
  g.globalCompositeOperation = 'destination-out';
  slotPath(g);
  g.fill();
  g.restore();
  g.strokeStyle = 'rgba(255,255,255,0.25)';
  g.lineWidth = 1;
  slotPath(g);
  g.stroke();
}

function frontTexture(version) {
  const S = 2;
  const [canvas, g] = makeCanvas(CARD_W * S, CARD_H * S);
  g.scale(S, S);
  cardBase(g, 'rgba(197,107,255,0.3)');
  g.textBaseline = 'alphabetic';
  g.fillStyle = 'rgba(235,235,245,0.62)';
  textFont(g, 700, 9.5);
  spacedText(g, 'CHRONOS', 22, 56, 2.6);
  g.fillStyle = 'rgba(235,235,245,0.4)';
  textFont(g, 600, 9.5);
  spacedText(g, `N° ${version}`, CARD_W - 22, 56, 1.2, 'right');

  g.textAlign = 'center';
  g.fillStyle = '#f5f5f7';
  displayFont(g, 800, 33);
  g.fillText('Chronos', CARD_W / 2, 300);
  g.fillStyle = 'rgba(235,235,245,0.62)';
  textFont(g, 500, 13);
  g.fillText("Gardien de ton temps d'écran", CARD_W / 2, 324);

  g.fillStyle = 'rgba(255,255,255,0.1)';
  g.fillRect(22, 344, CARD_W - 44, 1);
  const facts = [
    ['PLATEFORME', 'Windows'],
    ['PRIX', 'Gratuit'],
    ['LICENCE', 'MIT'],
  ];
  g.textAlign = 'left';
  facts.forEach(([label, value], i) => {
    const x = 22 + i * ((CARD_W - 44) / 3);
    g.fillStyle = 'rgba(235,235,245,0.4)';
    textFont(g, 700, 7.5);
    spacedText(g, label, x, 364, 1.4);
    g.fillStyle = '#f5f5f7';
    textFont(g, 600, 12.5);
    g.fillText(value, x, 381);
  });

  // A day of use as a little bar code, in the activities' colors.
  let seed = 11;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  g.globalAlpha = 0.85;
  for (let x = 22, i = 0; x < CARD_W - 24; x += 4.2, i++) {
    const day = Math.sin((i / 60) * Math.PI) ** 0.6;
    const h = 2 + day * (4 + random() * 9);
    g.fillStyle = BAR_COLORS[Math.floor(random() * BAR_COLORS.length)];
    g.fillRect(x, 404 - h, 2.2, h);
  }
  g.globalAlpha = 1;
  return canvasTexture(canvas);
}

function backTexture() {
  const S = 2;
  const [canvas, g] = makeCanvas(CARD_W * S, CARD_H * S);
  g.scale(S, S);
  cardBase(g, 'rgba(94,230,192,0.22)');
  g.textAlign = 'center';
  g.textBaseline = 'alphabetic';
  g.fillStyle = 'rgba(235,235,245,0.5)';
  textFont(g, 700, 9);
  spacedText(g, 'NOTRE MISSION', CARD_W / 2, 78, 2.2, 'center');
  g.fillStyle = '#f5f5f7';
  displayFont(g, 800, 25);
  ['TRAQUONS', 'TES MAUVAISES', 'HABITUDES.'].forEach((line, i) => g.fillText(line, CARD_W / 2, 132 + i * 31));

  // A week, hour by hour (like the app's heatmap).
  const cols = 24;
  const rows = 7;
  const cell = 7.6;
  const gap = 2;
  const width = cols * (cell + gap) - gap;
  const x0 = (CARD_W - width) / 2;
  const y0 = 236;
  let seed = 5;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const awake = c >= 8 && c <= 23 ? Math.sin(((c - 8) / 15) * Math.PI) : 0;
      const level = clamp(awake * (0.35 + random() * 0.8) * (r >= 5 ? 1.2 : 1));
      g.fillStyle = `rgba(94,230,192,${(0.07 + level * 0.85).toFixed(3)})`;
      g.beginPath();
      g.roundRect(x0 + c * (cell + gap), y0 + r * (cell + gap), cell, cell, 2);
      g.fill();
    }
  }
  g.fillStyle = 'rgba(235,235,245,0.4)';
  textFont(g, 500, 10.5);
  g.fillText('Une semaine, heure par heure', CARD_W / 2, 322);
  g.fillStyle = 'rgba(255,255,255,0.1)';
  g.fillRect(22, 352, CARD_W - 44, 1);
  g.fillStyle = 'rgba(235,235,245,0.55)';
  textFont(g, 600, 10);
  spacedText(g, 'OPEN SOURCE · LICENCE MIT', CARD_W / 2, 386, 1.6, 'center');
  return canvasTexture(canvas);
}

function strapTexture() {
  const [canvas, g] = makeCanvas(64, 512);
  const bg = g.createLinearGradient(0, 0, 64, 0);
  bg.addColorStop(0, '#3a2a6a');
  bg.addColorStop(0.14, '#15151b');
  bg.addColorStop(0.86, '#15151b');
  bg.addColorStop(1, '#3a2a6a');
  g.fillStyle = bg;
  g.fillRect(0, 0, 64, 512);
  g.fillStyle = 'rgba(197,107,255,0.9)';
  g.fillRect(5, 0, 2, 512);
  g.fillRect(57, 0, 2, 512);
  g.save();
  g.translate(32, 0);
  g.rotate(Math.PI / 2);
  g.fillStyle = 'rgba(245,245,247,0.9)';
  displayFont(g, 800, 21);
  g.textBaseline = 'middle';
  for (let y = 34; y < 512; y += 256) spacedText(g, 'CHRONOS', y, 1, 4);
  g.restore();
  const texture = canvasTexture(canvas);
  texture.wrapT = THREE.RepeatWrapping;
  return texture;
}

function cardShape() {
  const shape = roundedRectShape(CARD_W - 2 * BEVEL, CARD_H - 2 * BEVEL, CARD_R - BEVEL);
  // The bevel grows the outline and shrinks holes: make the hole bigger by as much.
  const hw = SLOT.w / 2 + BEVEL;
  const hh = SLOT.h / 2 + BEVEL;
  const y = CARD_H / 2 - SLOT.y;
  const hole = new THREE.Path();
  hole.moveTo(-hw + hh, y - hh);
  hole.lineTo(hw - hh, y - hh);
  hole.absarc(hw - hh, y, hh, -Math.PI / 2, Math.PI / 2, false);
  hole.lineTo(-hw + hh, y + hh);
  hole.absarc(-hw + hh, y, hh, Math.PI / 2, Math.PI * 1.5, false);
  shape.holes.push(hole);
  return shape;
}

export function createBadge(scene, { version, camera, hit, reduced }) {
  const group = new THREE.Group();
  const card = new THREE.Group();
  group.add(card);
  scene.add(group);

  const center = -TOP - CARD_H / 2;
  const bodyGeometry = new THREE.ExtrudeGeometry(cardShape(), {
    depth: DEPTH,
    bevelEnabled: true,
    bevelThickness: BEVEL,
    bevelSize: BEVEL,
    bevelSegments: 3,
    curveSegments: 18,
  });
  bodyGeometry.translate(0, 0, -DEPTH / 2);
  const body = new THREE.Mesh(
    bodyGeometry,
    new THREE.MeshPhysicalMaterial({
      color: 0x16161d,
      roughness: 0.3,
      metalness: 0.1,
      clearcoat: 1,
      clearcoatRoughness: 0.15,
    }),
  );
  body.position.y = center;

  const faceGeometry = new THREE.PlaneGeometry(CARD_W, CARD_H);
  const front = new THREE.Mesh(
    faceGeometry,
    new THREE.MeshBasicMaterial({ map: frontTexture(version), transparent: true, alphaTest: 0.02 }),
  );
  front.material.color.setScalar(0.9);
  front.position.set(0, center, FACE + 0.3);
  const back = new THREE.Mesh(
    faceGeometry,
    new THREE.MeshBasicMaterial({ map: backTexture(), transparent: true, alphaTest: 0.02 }),
  );
  back.material.color.setScalar(0.9);
  back.position.set(0, center, -FACE - 0.3);
  back.rotation.y = Math.PI;

  const logo = createLogo({ faceRes: 512, detail: 0.6 });
  logo.setTile(1);
  logo.setLotus(1);
  const logoScale = 138 / TILE.size;
  logo.group.scale.setScalar(logoScale);
  logo.group.position.set(0, center + 36, FACE + (FRONT + 1.5) * logoScale);

  const metal = new THREE.MeshStandardMaterial({ color: 0xd6d6de, metalness: 1, roughness: 0.24 });
  const ring = new THREE.Mesh(new THREE.TorusGeometry(8, 2.4, 12, 28), metal);
  ring.position.y = -8;
  const bar = new THREE.Mesh(new THREE.BoxGeometry(12, 30, 3), metal);
  bar.position.y = -30;
  card.add(body, front, back, logo.group, ring, bar);

  // Strap: a ribbon rebuilt every frame along the rope.
  const positions = new Float32Array((SAMPLES + 1) * 2 * 3);
  const uvs = new Float32Array((SAMPLES + 1) * 2 * 2);
  const index = [];
  for (let k = 0; k < SAMPLES; k++) {
    const a = 2 * k;
    index.push(a, a + 2, a + 1, a + 1, a + 2, a + 3);
  }
  const strapGeometry = new THREE.BufferGeometry();
  strapGeometry.setIndex(index);
  strapGeometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  strapGeometry.setAttribute('uv', new THREE.BufferAttribute(uvs, 2));
  const strap = new THREE.Mesh(
    strapGeometry,
    new THREE.MeshBasicMaterial({ map: strapTexture(), side: THREE.DoubleSide }),
  );
  strap.material.color.setScalar(0.85);
  strap.frustumCulled = false;
  scene.add(strap);

  // ---- Physics, in page pixels (y down) ----
  const rope = Array.from({ length: SEGMENTS + 1 }, () => ({ x: 0, y: 0, px: 0, py: 0 }));
  const anchor = { x: 0, y: 0 };
  let segment = 10;
  let ropeLength = 200;
  let scale = 1;
  let placed = false;
  let dropped = false;
  let spotTop = 0;
  let angle = 0;
  let angleVelocity = 0;
  let spin = 0;
  let spinVelocity = 0;
  let spinTarget = 0;
  let thrown = false;
  let accumulator = 0;
  let width = 1;
  const pointer = { x: 0, y: 0, down: 0, startX: 0, startY: 0 };
  const grab = { x: 0, y: 0 };
  let dragging = false;
  let scrollNow = 0;

  function hang(tilt = 0) {
    for (let i = 0; i <= SEGMENTS; i++) {
      const p = rope[i];
      p.x = p.px = anchor.x + Math.sin(tilt) * segment * i;
      p.y = p.py = anchor.y + Math.cos(tilt) * segment * i;
    }
    angle = tilt;
    angleVelocity = 0;
  }

  function layout(spot, W) {
    width = W;
    scale = clamp(spot.width / 360, 0.72, 1.05);
    group.scale.setScalar(scale);
    // Side by side with the text: the strap comes from above the section. Below the
    // text (narrow screens): it starts at the top of its own space.
    const above = W > 900 ? 90 : 0;
    anchor.x = spot.cx;
    anchor.y = spot.top - above;
    spotTop = spot.top;
    ropeLength = Math.max(140, spot.height + above - (TOP + CARD_H) * scale - 24);
    segment = ropeLength / SEGMENTS;
    hang(0);
    placed = true;
  }

  /** Lifts the badge to the right and lets it fall: it swings into place (away from the text). */
  function drop() {
    dropped = true;
    if (reduced) return;
    hang(0.75);
  }

  function step(dt, now) {
    for (let i = 1; i <= SEGMENTS; i++) {
      const p = rope[i];
      if (i === SEGMENTS && dragging) continue;
      const vx = (p.x - p.px) * 0.987;
      const vy = (p.y - p.py) * 0.987;
      p.px = p.x;
      p.py = p.y;
      const breeze = reduced ? 0 : Math.sin(now * 0.0007 + i * 0.25) * 14;
      p.x += vx + breeze * dt * dt;
      p.y += vy + GRAVITY * dt * dt;
    }
    const end = rope[SEGMENTS];
    if (dragging) {
      end.px = end.x;
      end.py = end.y;
      end.x += (pointer.tx - end.x) * 0.4;
      end.y += (pointer.ty - end.y) * 0.4;
    }
    for (let k = 0; k < 16; k++) {
      rope[0].x = anchor.x;
      rope[0].y = anchor.y;
      for (let i = 0; i < SEGMENTS; i++) {
        const a = rope[i];
        const b = rope[i + 1];
        const dx = b.x - a.x;
        const dy = b.y - a.y;
        const d = Math.hypot(dx, dy) || 1e-4;
        const diff = (d - segment) / d;
        const wa = i === 0 ? 0 : 1;
        const wb = i + 1 === SEGMENTS ? (dragging ? 0 : 0.3) : 1;
        const sum = wa + wb;
        if (!sum) continue;
        a.x += dx * diff * (wa / sum);
        a.y += dy * diff * (wa / sum);
        b.x -= dx * diff * (wb / sum);
        b.y -= dy * diff * (wb / sum);
      }
    }
    // The card follows the direction of the end of the strap, with some weight.
    const a = rope[SEGMENTS - 3];
    const goal = Math.atan2(end.x - a.x, end.y - a.y);
    angleVelocity += ((goal - angle) * 150 - angleVelocity * 12) * dt;
    angle += angleVelocity * dt;
    // Spin around its own axis: free after a throw, then it settles on the nearest face;
    // a tap turns it over with a spring.
    if (thrown) {
      spinVelocity *= 1 - 0.9 * dt;
      if (Math.abs(spinVelocity) < 2.4) {
        thrown = false;
        spinTarget = Math.round(spin / Math.PI) * Math.PI;
      }
    } else {
      spinVelocity += ((spinTarget - spin) * 38 - spinVelocity * 8) * dt;
    }
    spin += spinVelocity * dt;
  }

  // ---- Grab, throw, tap ----
  hit.addEventListener('pointerdown', (event) => {
    event.preventDefault();
    hit.setPointerCapture(event.pointerId);
    dragging = true;
    hit.classList.add('is-dragging');
    pointer.down = performance.now();
    pointer.startX = event.clientX;
    pointer.startY = event.clientY;
    pointer.x = event.clientX;
    pointer.y = event.clientY;
    const end = rope[SEGMENTS];
    grab.x = end.x - event.clientX;
    grab.y = end.y - (event.clientY + scrollNow);
  });
  hit.addEventListener('pointermove', (event) => {
    pointer.x = event.clientX;
    pointer.y = event.clientY;
  });
  const release = (event) => {
    if (!dragging) return;
    dragging = false;
    hit.classList.remove('is-dragging');
    const moved = Math.hypot(event.clientX - pointer.startX, event.clientY - pointer.startY);
    if (moved < 6 && performance.now() - pointer.down < 350) {
      thrown = false;
      spinTarget = Math.round(spin / Math.PI) * Math.PI + Math.PI;
      spinVelocity = 0;
    } else {
      const end = rope[SEGMENTS];
      const kick = clamp(((end.x - end.px) / STEP) * 0.0035, -14, 14);
      spinVelocity += kick;
      thrown = Math.abs(spinVelocity) > 2.4;
    }
  };
  hit.addEventListener('pointerup', release);
  hit.addEventListener('pointercancel', release);
  hit.addEventListener('pointerenter', () => logo.shine(performance.now()));

  // ---- Every frame ----
  const corner = new THREE.Vector3();
  const corners = [
    [-CARD_W / 2, -TOP + 6],
    [CARD_W / 2, -TOP + 6],
    [-CARD_W / 2, -TOP - CARD_H],
    [CARD_W / 2, -TOP - CARD_H],
  ];
  const sx = new Float32Array(SAMPLES + 1);
  const sy = new Float32Array(SAMPLES + 1);

  function sample(s) {
    const i = Math.min(SEGMENTS - 1, Math.floor(s));
    const t = s - i;
    const p0 = rope[Math.max(0, i - 1)];
    const p1 = rope[i];
    const p2 = rope[i + 1];
    const p3 = rope[Math.min(SEGMENTS, i + 2)];
    const t2 = t * t;
    const t3 = t2 * t;
    const f = (a, b, c, d) =>
      0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3);
    return [f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y)];
  }

  function update(dt, now, W, H, scroll) {
    if (!placed) return;
    scrollNow = scroll;
    if (!dropped && scroll + H > spotTop - 60) drop();
    if (dragging) {
      let tx = pointer.x + grab.x;
      let ty = pointer.y + scroll + grab.y;
      const dx = tx - anchor.x;
      const dy = ty - anchor.y;
      const d = Math.hypot(dx, dy);
      const max = ropeLength * 1.06;
      if (d > max) {
        tx = anchor.x + (dx / d) * max;
        ty = anchor.y + (dy / d) * max;
      }
      pointer.tx = tx;
      pointer.ty = ty;
    }
    accumulator += Math.min(dt, 0.05);
    while (accumulator >= STEP) {
      step(STEP, now);
      accumulator -= STEP;
    }

    const end = rope[SEGMENTS];
    group.position.set(end.x - W / 2, -end.y, 0);
    group.rotation.z = angle;
    card.rotation.y = spin;
    logo.update(now);

    // Strap along the rope, from the anchor to the ring of the clip.
    for (let k = 0; k <= SAMPLES; k++) {
      const [x, y] = sample((k / SAMPLES) * SEGMENTS);
      sx[k] = x;
      sy[k] = y;
    }
    const half = (STRAP / 2) * scale;
    let along = 0;
    for (let k = 0; k <= SAMPLES; k++) {
      const k0 = Math.max(0, k - 1);
      const k1 = Math.min(SAMPLES, k + 1);
      let tx = sx[k1] - sx[k0];
      let ty = sy[k1] - sy[k0];
      const len = Math.hypot(tx, ty) || 1;
      tx /= len;
      ty /= len;
      if (k) along += Math.hypot(sx[k] - sx[k - 1], sy[k] - sy[k - 1]);
      const nx = -ty * half;
      const ny = tx * half;
      const o = k * 6;
      positions[o] = sx[k] + nx - W / 2;
      positions[o + 1] = -(sy[k] + ny);
      positions[o + 2] = -3;
      positions[o + 3] = sx[k] - nx - W / 2;
      positions[o + 4] = -(sy[k] - ny);
      positions[o + 5] = -3;
      // Down the strap = up the texture: the word reads from top to bottom.
      const v = -along / (STRAP * scale * 8);
      uvs.set([0, v, 1, v], k * 4);
    }
    strapGeometry.attributes.position.needsUpdate = true;
    strapGeometry.attributes.uv.needsUpdate = true;

    // The invisible box that catches the pointer follows the card on screen.
    group.updateMatrixWorld(true);
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const [x, y] of corners) {
      corner.set(x, y, 0).applyMatrix4(card.matrixWorld).project(camera);
      const px = ((corner.x + 1) / 2) * W;
      const py = ((1 - corner.y) / 2) * H;
      minX = Math.min(minX, px);
      maxX = Math.max(maxX, px);
      minY = Math.min(minY, py);
      maxY = Math.max(maxY, py);
    }
    const visible = maxY > 0 && minY < H && maxX - minX > 4;
    hit.style.display = visible ? 'block' : 'none';
    if (visible) {
      hit.style.transform = `translate(${minX - 8}px, ${minY - 8}px)`;
      hit.style.width = `${maxX - minX + 16}px`;
      hit.style.height = `${maxY - minY + 16}px`;
    }
  }

  return { layout, update, drop };
}
