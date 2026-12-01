import '@fontsource-variable/inter';
import '@fontsource-variable/archivo/wdth.css';
import 'lenis/dist/lenis.css';
import './style.css';
import Lenis from 'lenis';
import { version } from '../../package.json';
import iconUrl from '../../src/assets/app-icon.svg?url';
import { ICONS } from '../../src/lib/icons.ts';
import { CALLOUTS, DAY, HOURS } from './data.js';
import { playScramble, prepareScramble, showScramble } from './text.js';

/**
 * Where the buttons lead (empty: the button says the download is coming). Every GitHub
 * release carries a copy of the installer under this fixed name, so the link always gives
 * the latest version.
 */
const DOWNLOADS = {
  windows: 'https://github.com/chronos-pc/chronos/releases/latest/download/Chronos_x64-setup.exe',
};

const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
const root = document.documentElement;
root.classList.add('js');
if ('scrollRestoration' in history) history.scrollRestoration = 'manual';
window.scrollTo(0, 0);

// ---- Static content built from the app's own data ----
// The logo as it looks on Windows: the white lotus on its dark tile.
document.getElementById('favicon').href = iconUrl;
document.querySelectorAll('.brand-logo, .fallback-logo').forEach((el) => (el.innerHTML = `<img src="${iconUrl}" alt="" />`));
document.querySelectorAll('[data-version]').forEach((el) => (el.textContent = version));

function icon(name, size = 16) {
  return `<svg viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;
}

function buildChart() {
  const chart = document.querySelector('[data-chart]');
  const span = DAY.end - DAY.start;
  const grid = chart.querySelector('.chart-grid');
  for (const [minutes, label] of [
    [15, '15 min'],
    [30, '30 min'],
    [45, '45 min'],
    [60, '1 h'],
  ]) {
    const line = document.createElement('span');
    line.style.top = `${(1 - minutes / DAY.max) * 100}%`;
    line.innerHTML = `<b>${label}</b>`;
    grid.append(line);
  }
  const axis = chart.querySelector('.chart-x');
  for (const hour of HOURS) {
    const mark = document.createElement('span');
    mark.style.left = `${((hour - DAY.start) / span) * 100}%`;
    mark.textContent = `${hour % 24} h`;
    axis.append(mark);
  }
  const n = DAY.values.length;
  for (const callout of CALLOUTS) {
    const el = document.createElement('div');
    el.className = 'callout';
    el.dataset.index = String(callout.index);
    const at = callout.index / (n - 1);
    el.style.left = `${at * 100}%`;
    // Bubbles near an edge lean inward, so they never stick out of the page.
    el.style.setProperty('--shift', `${Math.round(15 + 70 * at)}%`);
    el.style.top = `${(1 - DAY.values[callout.index] / DAY.max) * 100}%`;
    el.style.setProperty('--c', callout.color);
    el.style.setProperty('--tile', callout.tile);
    el.innerHTML = `<i>${icon(callout.icon, 15)}</i><span><b>${callout.app}</b> ${callout.time}</span><small>${callout.hour}</small>`;
    chart.append(el);
  }
}

function fitWordmark() {
  const word = document.querySelector('.wordmark');
  const inner = word.querySelector('.wm-inner');
  word.style.fontSize = '100px';
  const natural = inner.getBoundingClientRect().width;
  const available = word.clientWidth;
  if (natural > 0) word.style.fontSize = `${Math.floor((100 * available) / natural) - 0.5}px`;
}

buildChart();
document.querySelectorAll('[data-scramble]').forEach(prepareScramble);

// ---- Toast ----
const toast = document.querySelector('.toast');
let toastTimer = 0;
function say(text) {
  toast.textContent = text;
  toast.classList.add('is-on');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => toast.classList.remove('is-on'), 3800);
}

document.querySelectorAll('[data-download]').forEach((link) => {
  const url = DOWNLOADS[link.dataset.download];
  if (url) {
    link.href = url;
    return;
  }
  link.addEventListener('click', (event) => {
    event.preventDefault();
    say('Le téléchargement arrive bientôt : la page GitHub de Chronos est en préparation.');
  });
});

// ---- Smooth scrolling ----
const lenis = reduced ? null : new Lenis({ autoRaf: false, lerp: 0.085, wheelMultiplier: 0.95 });
lenis?.stop();
document.querySelectorAll('a[href^="#"]').forEach((link) => {
  const id = link.getAttribute('href');
  if (id.length < 2 || link.hasAttribute('data-download')) return;
  link.addEventListener('click', (event) => {
    const target = document.querySelector(id);
    if (!target) return;
    event.preventDefault();
    if (lenis) lenis.scrollTo(target, { offset: 0, duration: 1.8 });
    else target.scrollIntoView({ behavior: reduced ? 'auto' : 'smooth' });
  });
});

// ---- Reveals ----
const reveal = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add('is-in');
      reveal.unobserve(entry.target);
    }
  },
  { rootMargin: '0px 0px -10% 0px', threshold: 0.1 },
);
const scramble = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      scramble.unobserve(entry.target);
      if (reduced) showScramble(entry.target);
      else playScramble(entry.target);
    }
  },
  { rootMargin: '0px 0px -12% 0px', threshold: 0.2 },
);
function startObservers() {
  document.querySelectorAll('.reveal').forEach((el) => reveal.observe(el));
  document.querySelectorAll('[data-scramble]').forEach((el) => scramble.observe(el));
}

// ---- Preview of a feature, following the pointer ----
let movePreview = () => {};
if (matchMedia('(hover: hover) and (pointer: fine)').matches) {
  const preview = document.querySelector('.feat-preview');
  const at = { x: 0, y: 0, tx: 0, ty: 0 };
  document.querySelectorAll('.feat').forEach((feature) => {
    feature.addEventListener('pointerenter', () => {
      preview.src = `${import.meta.env.BASE_URL}captures/${feature.dataset.img}.webp`;
      preview.classList.add('is-on');
    });
    feature.addEventListener('pointerleave', () => preview.classList.remove('is-on'));
  });
  window.addEventListener(
    'pointermove',
    (event) => {
      at.tx = event.clientX;
      at.ty = event.clientY;
    },
    { passive: true },
  );
  movePreview = () => {
    at.x += (at.tx - at.x) * 0.16;
    at.y += (at.ty - at.y) * 0.16;
    const tilt = Math.max(-8, Math.min(8, (at.tx - at.x) * 0.06));
    preview.style.transform = `translate(${at.x + 28}px, ${at.y - 110}px) rotate(${tilt}deg)`;
  };
}

// ---- Start ----
function revealHero() {
  document.body.classList.remove('is-loading');
  document.body.classList.add('is-ready');
  lenis?.start();
  startObservers();
}

await Promise.all([
  document.fonts.load('800 40px "Archivo Variable"'),
  document.fonts.load('300 40px "Archivo Variable"'),
  document.fonts.load('500 16px "Inter Variable"'),
]).catch(() => {});
await document.fonts.ready;
fitWordmark();

let world = null;
try {
  const { createWorld } = await import('./world.js');
  world = createWorld({ canvas: document.querySelector('.scene'), reduced, version });
  world.layout();
} catch (error) {
  console.warn('Pas de 3D :', error);
  root.classList.add('no-webgl');
  world = null;
}

// The bar: a dark fade once the page has moved, hidden while scrolling down.
const nav = document.querySelector('.nav');
let lastScroll = 0;
function updateNav(scroll) {
  nav.classList.toggle('is-scrolled', scroll > 40);
  const delta = scroll - lastScroll;
  if (Math.abs(delta) > 4) {
    nav.classList.toggle('is-hidden', delta > 0 && scroll > window.innerHeight * 0.6);
    lastScroll = scroll;
  }
}

function loop(time) {
  lenis?.raf(time);
  const scroll = window.scrollY;
  world?.frame(time, scroll);
  updateNav(scroll);
  movePreview();
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);

if (world && !reduced) {
  const skip = () => world.finishIntro();
  const events = ['wheel', 'touchstart', 'keydown', 'pointerdown'];
  events.forEach((name) => window.addEventListener(name, skip, { once: true, passive: true }));
  await world.playIntro(revealHero);
  events.forEach((name) => window.removeEventListener(name, skip));
} else {
  world?.skipIntro();
  revealHero();
}

// ---- Layout changes ----
let lastWidth = root.clientWidth;
let lastViewport = root.clientHeight;
let lastHeight = document.documentElement.scrollHeight;
let resizeTimer = 0;
window.addEventListener('resize', () => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    fitWordmark();
    // A phone's address bar showing or hiding only changes the height a little.
    if (root.clientWidth !== lastWidth || Math.abs(root.clientHeight - lastViewport) > 120) {
      lastWidth = root.clientWidth;
      lastViewport = root.clientHeight;
      world?.layout();
    } else {
      world?.size();
    }
  }, 120);
});
new ResizeObserver(() => {
  const height = document.documentElement.scrollHeight;
  if (Math.abs(height - lastHeight) < 2) return;
  lastHeight = height;
  world?.layout();
}).observe(document.body);

const logoSpot = document.querySelector('.logo-spot');
logoSpot.addEventListener('click', () => world?.burst());
logoSpot.addEventListener('pointerenter', () => world?.shine());
