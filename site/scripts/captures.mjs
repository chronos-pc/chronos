// Screenshots of the app for the website, taken from the UI dev server (example data from
// src/lib/mock.ts, never the owner's real data) with Microsoft Edge in headless mode.
//
//   1. In the repository root: npm run dev   (UI on http://localhost:1420)
//   2. In site/: npm run captures
//
// Writes site/public/captures/<view>.webp in the site's style (Épure sombre, the app's night
// look; CHRONOS_STYLE=<id> for another) and dashboard-<style>.webp for every style.

import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const URL = process.env.CHRONOS_UI ?? 'http://localhost:1420/';
const EDGE = process.env.EDGE ?? 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
const PORT = 9333;
const WIDTH = 1240;
const HEIGHT = 820;
const SCALE = 2;
const OUT = join(dirname(fileURLToPath(import.meta.url)), '..', 'public', 'captures');

// Same order as src/lib/views.ts.
const VIEWS = ['dashboard', 'blocks', 'tasks', 'history', 'trends', 'settings'];
// Same ids as src/lib/theme.ts.
const STYLES = ['aurore', 'mono', 'ocean', 'crepuscule', 'foret', 'epure', 'epure-sombre'];
const MAIN = process.env.CHRONOS_STYLE ?? 'epure-sombre';

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

async function pageSocket() {
  for (let i = 0; i < 50; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      const page = list.find((target) => target.type === 'page');
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      /* Edge is still starting */
    }
    await sleep(200);
  }
  throw new Error('Edge did not open its debugging port');
}

function connect(url) {
  const ws = new WebSocket(url);
  let next = 1;
  const waiting = new Map();
  ws.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    const pending = waiting.get(message.id);
    if (!pending) return;
    waiting.delete(message.id);
    if (message.error) pending.reject(new Error(message.error.message));
    else pending.resolve(message.result);
  });
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = next++;
      waiting.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  return new Promise((resolve) => ws.addEventListener('open', () => resolve({ send, close: () => ws.close() })));
}

const profile = mkdtempSync(join(tmpdir(), 'chronos-captures-'));
const edge = spawn(
  EDGE,
  [
    '--headless=new',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${profile}`,
    '--hide-scrollbars',
    '--force-color-profile=srgb',
    '--mute-audio',
    `--window-size=${WIDTH},${HEIGHT}`,
    'about:blank',
  ],
  { stdio: 'ignore' },
);

try {
  const cdp = await connect(await pageSocket());
  await cdp.send('Page.enable');
  await cdp.send('Emulation.setDeviceMetricsOverride', {
    width: WIDTH,
    height: HEIGHT,
    deviceScaleFactor: SCALE,
    mobile: false,
  });
  await cdp.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
  mkdirSync(OUT, { recursive: true });

  const evaluate = (expression) => cdp.send('Runtime.evaluate', { expression, awaitPromise: true });
  const open = async (style) => {
    await cdp.send('Page.navigate', { url: URL });
    await sleep(1200);
    await evaluate(`localStorage.setItem('theme', '${style}'); localStorage.setItem('lang', 'fr');`);
    await cdp.send('Page.reload', { ignoreCache: true });
    await sleep(3500);
  };
  const shoot = async (name) => {
    // The header says "example data" in a plain browser: show what the real app says.
    await evaluate(`(() => {
      const line = document.querySelector('.sub');
      if (!line || !line.lastChild) return;
      line.lastChild.textContent = 'Suivi actif · Visual Studio Code';
      line.title = line.lastChild.textContent;
      line.querySelector('.dot')?.classList.add('on');
    })()`);
    await sleep(150);
    const { data } = await cdp.send('Page.captureScreenshot', { format: 'webp', quality: 90 });
    writeFileSync(join(OUT, `${name}.webp`), Buffer.from(data, 'base64'));
    console.log('saved', name);
  };

  await open(MAIN);
  for (const [index, view] of VIEWS.entries()) {
    await evaluate(`document.querySelectorAll('nav .item')[${index}].click()`);
    await sleep(view === 'trends' ? 3500 : 2200);
    await shoot(view);
  }
  for (const style of STYLES) {
    await open(style);
    await shoot(`dashboard-${style}`);
  }
  cdp.close();
} finally {
  edge.kill();
  await sleep(500);
  rmSync(profile, { recursive: true, force: true });
}
