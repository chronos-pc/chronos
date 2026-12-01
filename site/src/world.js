/*
 * The 3D layer: one fixed canvas behind the page, whose camera follows the scroll so that
 * at depth 0 one unit is one CSS pixel of the page. Objects are placed from the layout of
 * the page (placeholders measured with getBoundingClientRect), so text and 3D stay
 * together at every size.
 *
 * Intro: a lotus bud opens into a full flower, turns to face the visitor, and its petals
 * dissolve into sparks that draw the logo (the white lotus on its dark tile); then the
 * curve grows out of the bottom of the lotus like a stem.
 */
import * as THREE from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
import { TILE } from '../../src/lib/logo.ts';
import { createAurora } from './aurora.js';
import { createBadge } from './badge.js';
import { ramp } from './color.js';
import { createCurve } from './curve.js';
import { CURVE_STOPS, DAY } from './data.js';
import { createLogo, LOTUS_Z, lotusPoints } from './logo3d.js';
import { BLOOM_END, createLotus } from './lotus.js';
import { createPanels } from './panels.js';
import { createParticles } from './particles.js';
import { clamp, easeOut, glowTexture, shadowTexture } from './shapes.js';

const $ = (selector) => document.querySelector(selector);
const lerp = (a, b, t) => a + (b - a) * t;
const easeInOut = (t) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);

/** In development, `?slow=4` plays the intro four times slower (to check it frame by frame). */
const SLOW = import.meta.env.DEV ? Number(new URLSearchParams(location.search).get('slow')) || 1 : 1;

/** Intro timing, in seconds. */
const BUD = 0.6; // the bud rises into view
const BLOOM_START = 0.3; // the outer petals start to open
const HOLD = 0.45; // fully open, before turning into the logo

export function createWorld({ canvas, reduced, version }) {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
  const coarse = matchMedia('(pointer: coarse)').matches;
  renderer.setClearColor(0x121212, 1);
  renderer.toneMapping = THREE.NeutralToneMapping;
  renderer.outputColorSpace = THREE.SRGBColorSpace;

  const scene = new THREE.Scene();
  const pmrem = new THREE.PMREMGenerator(renderer);
  scene.environment = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
  pmrem.dispose();
  const key = new THREE.DirectionalLight(0xffffff, 1.2);
  key.position.set(-0.4, 0.8, 1);
  scene.add(key);

  const camera = new THREE.PerspectiveCamera(30, 1, 10, 20000);

  let composer = null;
  let bloomPass = null;
  if (!coarse) {
    composer = new EffectComposer(renderer);
    composer.addPass(new RenderPass(scene, camera));
    bloomPass = new UnrealBloomPass(new THREE.Vector2(256, 256), 0.5, 0.45, 1);
    composer.addPass(bloomPass);
    composer.addPass(new OutputPass());
  }

  const glowMap = glowTexture();
  const aurora = createAurora(scene);
  const logo = createLogo();
  scene.add(logo.group);
  const lotus = createLotus(scene, { glowMap });
  const SPARKS = coarse ? 4500 : 9000;
  const particles = createParticles(scene, SPARKS);
  const lotusSpots = lotusPoints(SPARKS);
  const curve = createCurve(scene, { glowMap });
  const panels = createPanels(scene, { shadowMap: shadowTexture() });
  const badge = createBadge(scene, { version, camera, hit: $('.badge-hit'), reduced });

  // Screenshots: the intro waits for them before turning the flower into the logo.
  let loaded = 0;
  const manager = new THREE.LoadingManager();
  manager.onProgress = (_url, done, total) => (loaded = total ? done / total : 1);
  manager.onLoad = () => (loaded = 1);
  const loader = new THREE.TextureLoader(manager);
  const anisotropy = Math.min(8, renderer.capabilities.getMaxAnisotropy());
  const spots = [...document.querySelectorAll('.shot-spot')];
  spots.forEach((spot, i) => {
    const texture = loader.load(`${import.meta.env.BASE_URL}captures/${spot.dataset.img}.webp`);
    texture.colorSpace = THREE.SRGBColorSpace;
    texture.anisotropy = anisotropy;
    panels.add(spot, texture, i);
  });
  if (!spots.length) loaded = 1;

  // ---- Size and layout ----
  let W = 1;
  let H = 1;
  let D = 1;
  let ratio = 1;
  let docHeight = 1;
  let maxScroll = 1;
  let logoScale = 1;
  const logoBase = new THREE.Vector3();
  let heroBottom = 1;
  let spot = { cx: 0, cy: 0, width: 1, height: 1, top: 0, bottom: 1 };

  function size() {
    W = document.documentElement.clientWidth;
    H = document.documentElement.clientHeight;
    D = H / 2 / Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
    camera.aspect = W / H;
    camera.far = D + 6000;
    camera.updateProjectionMatrix();
    ratio = Math.min(window.devicePixelRatio || 1, coarse ? 1.5 : 1.75);
    renderer.setPixelRatio(ratio);
    renderer.setSize(W, H, false);
    if (composer) {
      composer.setPixelRatio(ratio);
      composer.setSize(W, H);
    }
  }

  function measure(element) {
    const r = element.getBoundingClientRect();
    const y = window.scrollY;
    return {
      left: r.left,
      right: r.right,
      top: r.top + y,
      bottom: r.bottom + y,
      width: r.width,
      height: r.height,
      cx: r.left + r.width / 2,
      cy: r.top + y + r.height / 2,
    };
  }

  /** The path of the curve, from the layout. Returns { points, marks }. */
  function path() {
    const points = [];
    const marks = [];
    const P = (x, y, z = 0) => {
      const v = new THREE.Vector3(x - W / 2, -y, z);
      points.push(v);
      return v;
    };
    const container = $('#constat .container');
    const box = measure(container);
    const pad = parseFloat(getComputedStyle(container).paddingLeft) || 16;
    const left = box.left + pad;
    const right = box.right - pad;
    // Lanes just outside the text; on a phone the margins are thin, so they hug the edges.
    const edge = W < 760 ? 7 : 18;
    const laneR = Math.min(W - edge, right + Math.max(14, (W - right) * 0.45));
    const laneL = Math.max(edge, left - Math.max(14, left * 0.45));

    // 1. Out of the bottom of the lotus, straight down like a stem, then behind the big
    // word and down the left side.
    const s = spot.width / TILE.size;
    const bx = spot.cx + logo.lotusBase.x * s;
    const by = spot.cy - logo.lotusBase.y * s;
    const bz = logo.lotusBase.z * s;
    P(bx, by, bz);
    const hero = measure($('.hero'));
    const word = measure($('.wordmark'));
    heroBottom = hero.bottom;
    if (W < 1100) {
      // Phone and tablet: the text sits under the logo, so the stem turns right at once
      // and runs down the edge of the screen to the big word (same breakpoint as the CSS).
      P(bx, spot.bottom + 6, bz);
      P(laneR - 4, spot.bottom + spot.height * 0.22, 30);
      P(laneR, word.top - 30, 30);
      P(W * 0.5, word.top + word.height * 0.55, 110);
    } else {
      P(bx, by + spot.height * 0.16, bz + 4);
      P(spot.cx - spot.width * 0.2, spot.bottom + spot.height * 0.16, 60);
      P(Math.max(laneL + 40, W * 0.2), word.top + word.height * 0.5, 110);
    }
    P(laneL, hero.bottom + H * 0.08, 40);

    // 2. Down the left margin, into the chart of a typical day.
    const head = measure($('#constat .h2'));
    const lede = measure($('#constat .lede'));
    const chart = measure($('[data-chart]'));
    P(laneL, head.top + head.height * 0.5, 0);
    P(laneL, lede.bottom + (chart.top - lede.bottom) * 0.55, 0);
    const n = DAY.values.length;
    DAY.values.forEach((value, i) => {
      const v = P(chart.left + (i / (n - 1)) * chart.width, chart.top + (1 - value / DAY.max) * chart.height, 0);
      const callout = document.querySelector(`.callout[data-index="${i}"]`);
      if (callout) marks.push({ point: v, size: 6.5, element: callout });
      else if (i % 2 === 0) marks.push({ point: v, size: 3.4 });
    });
    P(Math.min(laneR, chart.right + W * 0.035), chart.bottom + 30, 0);

    // 3. Along the features, on the right.
    const list = measure($('.feat-list'));
    P(laneR, list.top + 20, -30);
    P(laneR - 8, list.top + list.height * 0.5, -40);
    P(laneR, list.bottom - 20, -30);

    // 4. Across to the left, then through the screenshots: in front of one, behind the next.
    const apercu = measure($('#apercu .h2'));
    const apercuTop = measure($('#apercu .eyebrow')).top;
    P(W * 0.5, list.bottom + (apercuTop - list.bottom) * 0.45, 30);
    P(laneL, apercuTop - 24, 20);
    P(laneL, apercu.bottom + 24, 20);
    spots.map(measure).forEach((S, i) => {
      const z = i % 2 ? -170 : 150;
      if (i % 2 === 0) {
        P(S.left - W * 0.015, S.top + S.height * 0.18, z * 0.5);
        P(S.left + S.width * 0.5, S.top + S.height * 0.55, z);
        P(S.right + W * 0.05, S.bottom - S.height * 0.06, z * 0.4);
      } else {
        P(S.right + W * 0.015, S.top + S.height * 0.18, z * 0.5);
        P(S.right - S.width * 0.5, S.top + S.height * 0.55, z);
        P(S.left - W * 0.05, S.bottom - S.height * 0.06, z * 0.4);
      }
    });

    // 5. Down the right side, past the styles and behind the privacy cards.
    const styles = measure($('#styles .h2'));
    const row = measure($('.style-row'));
    const grid = measure($('.privacy-grid'));
    P(laneR, styles.top, 0);
    P(laneR, row.top + row.height * 0.5, -60);
    P(laneR - 6, row.bottom + 50, -40);
    P(laneR - W * 0.02, grid.top + grid.height * 0.3, -90);
    P(laneR, grid.bottom + 30, -40);

    // 6. The end: across above the last section, down the left margin, then it settles
    // under the last line of the sentence and stops after its last word.
    const phrase = measure($('.phrase'));
    const end = measure($('.phrase-end'));
    const finaleTop = measure($('#telecharger .eyebrow')).top;
    const line = end.height;
    const under = end.bottom + line * 0.22;
    P(W * 0.5, grid.bottom + (finaleTop - grid.bottom) * 0.5, 0);
    P(laneL, finaleTop - 20, 0);
    P(laneL, under - line * 0.9, 0);
    P(phrase.left + line * 0.7, under, 0);
    P(phrase.left + (end.left - phrase.left) * 0.55, under, 0);
    P(end.left + 16, under, 0);
    return { points, marks };
  }

  function layout() {
    size();
    docHeight = document.documentElement.scrollHeight;
    maxScroll = Math.max(1, docHeight - H);
    spot = measure($('.logo-spot'));
    logoScale = spot.width / TILE.size;
    logoBase.set(spot.cx - W / 2, -spot.cy, 0);
    panels.layout(measure, W, D);
    badge.layout(measure($('.badge-spot')), W);
    const { points, marks } = path();
    curve.build(points, {
      // Every color at the same brightness, so the glow stays even along the page.
      colorAt: (p) => {
        const [r, g, b] = ramp(CURVE_STOPS, clamp(-p.y / docHeight));
        const k = 0.36 / Math.max(0.05, 0.2126 * r + 0.7152 * g + 0.0722 * b);
        return [r * k, g * k, b * k];
      },
      H,
      maxScroll,
      marks,
      fade: 40,
      thin: W < 760,
    });
  }

  /** The logo's lotus points, in world space, where the logo sits now. */
  function lotusInWorld(count) {
    const out = new Float32Array(count * 3);
    const z = LOTUS_Z * logoScale + 1;
    for (let i = 0; i < count; i++) {
      out[i * 3] = logoBase.x + lotusSpots[i * 2] * logoScale;
      out[i * 3 + 1] = logoBase.y + lotusSpots[i * 2 + 1] * logoScale;
      out[i * 3 + 2] = z;
    }
    return out;
  }

  // ---- Pointer (parallax) ----
  const pointer = { x: 0, y: 0, sx: 0, sy: 0 };
  window.addEventListener(
    'pointermove',
    (event) => {
      if (event.pointerType !== 'mouse') return;
      pointer.x = (event.clientX / W) * 2 - 1;
      pointer.y = (event.clientY / H) * 2 - 1;
    },
    { passive: true },
  );

  // ---- Intro ----
  let intro = null;
  let introCurve = null;
  let glow = 0;
  let idleSince = 0;

  /** Size and place of the flower while it blooms: centered where the logo will be. */
  function bloomPose() {
    const k = Math.min(W, H) * (W < 760 ? 0.3 : 0.27);
    return { k, x: spot.cx - W / 2, y: -spot.cy - k * 0.1, z: 60 };
  }

  function playIntro(onHero) {
    logo.setTile(0);
    logo.setLotus(0);
    lotus.setFade(0);
    introCurve = 0;
    return new Promise((resolve) => {
      intro = { start: performance.now(), onHero, resolve, turnAt: null, launched: false, heroShown: false };
    });
  }

  function endIntro() {
    lotus.setFade(0);
    particles.stop();
    logo.setTile(1);
    logo.setLotus(1);
    introCurve = null;
    glow = 0;
    idleSince = performance.now();
  }

  function finishIntro() {
    if (!intro) return;
    const { resolve, onHero, heroShown } = intro;
    intro = null;
    endIntro();
    if (!heroShown) onHero();
    resolve();
  }

  function skipIntro() {
    endIntro();
  }

  function runIntro(now) {
    const elapsed = (now - intro.start) / 1000 / SLOW;
    const bloom = elapsed - BLOOM_START;
    lotus.setBloom(bloom, now);
    const from = bloomPose();
    const appear = easeOut(clamp(elapsed / BUD));
    const g = lotus.group;
    if (intro.turnAt === null) {
      g.position.set(from.x, from.y - (1 - appear) * 50, from.z);
      g.scale.setScalar(from.k * (0.72 + 0.28 * appear));
      g.rotation.set(0.5, 0.4 + elapsed * 0.12, 0);
      lotus.setFade(appear);
      glow = appear * (0.55 + 0.45 * clamp(bloom / BLOOM_END));
      // Fully open (and the screenshots ready, or too long a wait): turn into the logo.
      if (bloom > BLOOM_END + HOLD && (loaded >= 1 || elapsed > 8)) {
        intro.turnAt = now;
        intro.fromY = g.rotation.y;
      }
      return;
    }
    const t = (now - intro.turnAt) / 1000 / SLOW;
    // 1. The flower turns to face the visitor...
    const a = easeInOut(clamp(t / 0.9));
    const step = (Math.PI * 2) / 12;
    g.rotation.set(lerp(0.5, 0.2, a), lerp(intro.fromY, Math.round(intro.fromY / step) * step, a), 0);
    g.scale.setScalar(from.k * lerp(1, 0.86, a));
    g.position.set(from.x, from.y, from.z);
    glow = 1 - clamp((t - 0.2) / 1.2);
    // 2. ...and dissolves into a stream of sparks that gathers into the logo's lotus.
    if (!intro.launched && t >= 0.3) {
      intro.launched = true;
      const { positions, colors } = lotus.sample(SPARKS);
      const targets = lotusInWorld(SPARKS);
      const offsets = new Float32Array(SPARKS * 3);
      const delays = new Float32Array(SPARKS);
      const sizes = new Float32Array(SPARKS);
      for (let i = 0; i < SPARKS; i++) {
        const dx = targets[i * 3] - positions[i * 3];
        const dy = targets[i * 3 + 1] - positions[i * 3 + 1];
        const swirl = (Math.random() - 0.5) * 0.7;
        offsets[i * 3] = -dy * swirl;
        offsets[i * 3 + 1] = dx * swirl + Math.random() * 30;
        offsets[i * 3 + 2] = 40 + Math.random() * 160;
        delays[i] = Math.random() * 0.3;
        sizes[i] = 1.8 + Math.random() * 1.8;
      }
      particles.launch({ sources: positions, targets, offsets, colors, delays, sizes, duration: 1.1, settle: 0.55 }, now, SLOW);
    }
    lotus.setFade(1 - clamp((t - 0.3) / 0.5));
    // 3. The tile appears, then the lotus where the sparks land.
    logo.setTile(clamp((t - 0.75) / 0.6));
    logo.setLotus(clamp((t - 1.3) / 0.45));
    if (!intro.heroShown && t > 1.0) {
      intro.heroShown = true;
      intro.onHero();
    }
    // 4. The curve grows out of the lotus, like its stem.
    introCurve = easeOut(clamp((t - 1.6) / 1.2));
    if (!intro.shone && t > 1.75) {
      intro.shone = true;
      logo.shine(now);
    }
    if (t > 2.9) finishIntro();
  }

  // ---- Click on the logo: its lotus bursts into sparks and comes back ----
  let burstAt = -1e9;

  function burst(now) {
    if (intro || particles.busy) return;
    const n = Math.min(SPARKS, 5000);
    const sources = lotusInWorld(n);
    const offsets = new Float32Array(n * 3);
    const colors = new Float32Array(n * 3);
    const delays = new Float32Array(n);
    const sizes = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      const ox = lotusSpots[i * 2];
      const oy = lotusSpots[i * 2 + 1] + 40;
      const len = Math.hypot(ox, oy) || 1;
      const reach = (140 + Math.random() * 320) * (spot.width / 340);
      offsets[i * 3] = (ox / len + (Math.random() - 0.5) * 0.8) * reach;
      offsets[i * 3 + 1] = (oy / len + (Math.random() - 0.5) * 0.8) * reach;
      offsets[i * 3 + 2] = 40 + Math.random() * 220;
      colors.set([0.92, 0.9, 1], i * 3);
      delays[i] = Math.random() * 0.12;
      sizes[i] = 1.6 + Math.random() * 1.6;
    }
    particles.launch({ sources, targets: sources, offsets, colors, delays, sizes, duration: 1.2, settle: 0.25 }, now);
    burstAt = now;
  }

  // ---- Every frame ----
  let last = performance.now();
  let nextShine = performance.now() + 7000;

  function frame(now, scroll) {
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    pointer.sx += (pointer.x - pointer.sx) * 0.05;
    pointer.sy += (pointer.y - pointer.sy) * 0.05;

    // Camera: follows the scroll; the pointer moves it a little, with a lens shift that
    // keeps depth 0 glued to the page (only what is nearer or farther moves).
    const dx = reduced ? 0 : pointer.sx * 16;
    const dy = reduced ? 0 : -pointer.sy * 10;
    camera.position.set(dx, -(scroll + H / 2) + dy, D);
    camera.setViewOffset(W, H, -dx, dy, W, H);

    if (intro) runIntro(now);
    // A softer glow while the flower fills the screen.
    if (bloomPass) bloomPass.strength = intro ? 0.3 : 0.5;

    // The logo floats and follows the pointer once the intro is over.
    const idle = intro || reduced ? 0 : clamp((now - idleSince) / 1200);
    const out = clamp(scroll / Math.max(1, heroBottom));
    logo.group.position.copy(logoBase);
    logo.group.scale.setScalar(logoScale);
    logo.group.position.y += Math.sin(now * 0.0011) * 5 * idle;
    logo.group.rotation.set(
      (0.05 * Math.sin(now * 0.0007) + pointer.sy * 0.1 + out * 0.2) * idle,
      (0.15 * Math.sin(now * 0.00045) + pointer.sx * 0.16 + out * 0.5) * idle,
      0,
    );
    if (!intro && !reduced && now > nextShine && scroll < H) {
      logo.shine(now);
      nextShine = now + 7000;
    }
    if (!intro) {
      const b = (now - burstAt) / 1000;
      if (b < 1.6) logo.setLotus(b < 0.12 ? 1 - b / 0.12 : clamp((b - 0.95) / 0.35));
    }
    logo.update(now);
    particles.update(now, ratio, D);

    curve.update(scroll, intro ? introCurve : null, now);
    panels.update(now, scroll, H, { x: pointer.sx, y: pointer.sy }, reduced);
    badge.update(dt, now, W, H, scroll);
    aurora.update(now, W, H, glow, spot.cx / W, 1 - (spot.cy - scroll) / H);

    if (composer) composer.render();
    else renderer.render(scene, camera);
  }

  return {
    layout,
    size,
    frame,
    playIntro,
    finishIntro,
    skipIntro,
    burst: () => burst(performance.now()),
    shine: () => logo.shine(performance.now()),
    get width() {
      return W;
    },
  };
}
