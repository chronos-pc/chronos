/*
 * Temps d'écran: tells the desktop app which website is in front, and shows a pause
 * page on the websites the user chose to pause.
 * Only the domain is sent (youtube.com): never the full address, the page title or
 * anything from the page. Nothing leaves the computer: the app runs locally and is
 * reached through native messaging.
 */
'use strict';

/** Native app name, registered by the desktop app (src-tauri/src/bridge.rs). */
const HOST = 'com.tempsecran.bridge';
/** The app forgets a tab after 15 s without news: report well before that. */
const HEARTBEAT_MS = 5000;
/** When the app is not installed yet, try again from time to time. */
const RETRY_MS = 30000;
const PAUSE_PAGE = browser.runtime.getURL('blocked.html');

const state = {
  port: null,
  /** The app answered the last connection. */
  connected: false,
  /** Last domain reported, for the popup. */
  domain: null,
  focusedWindow: browser.windows.WINDOW_ID_NONE,
  /** Websites paused right now: [{ domain, reason, until }], sent by the app. */
  blocked: [],
};

/** "https://www.youtube.com/watch?v=…" → "youtube.com"; browser pages → null. */
function domainOf(url) {
  try {
    const { protocol, hostname } = new URL(url);
    if (protocol !== 'http:' && protocol !== 'https:') return null;
    return hostname.replace(/^(www|m)\./, '') || null;
  } catch {
    return null;
  }
}

/** The pause covering a domain (subdomains included), if any. */
function pauseFor(domain) {
  if (!domain) return null;
  return state.blocked.find((site) => domain === site.domain || domain.endsWith(`.${site.domain}`)) ?? null;
}

function isPausePage(url) {
  return typeof url === 'string' && url.startsWith(PAUSE_PAGE);
}

/** Replaces a paused website by the pause page (private windows are left alone). */
function guard(tab) {
  if (!tab || tab.incognito || !tab.url || isPausePage(tab.url)) return;
  const pause = pauseFor(domainOf(tab.url));
  if (!pause) return;
  const page = `${PAUSE_PAGE}?domain=${encodeURIComponent(pause.domain)}&url=${encodeURIComponent(tab.url)}`;
  browser.tabs.update(tab.id, { url: page }).catch(() => {});
}

/** After the list changed: pause newly paused tabs, give back the ones lifted. */
async function guardAll() {
  const tabs = await browser.tabs.query({}).catch(() => []);
  for (const tab of tabs) {
    if (!isPausePage(tab.url)) {
      guard(tab);
      continue;
    }
    const params = new URL(tab.url).searchParams;
    const domain = params.get('domain');
    const original = params.get('url');
    if (domain && !pauseFor(domain) && original && /^https?:/.test(original)) {
      browser.tabs.update(tab.id, { url: original }).catch(() => {});
    }
  }
}

async function activeTab() {
  if (state.focusedWindow === browser.windows.WINDOW_ID_NONE) return null;
  const [tab] = await browser.tabs.query({ active: true, windowId: state.focusedWindow });
  return tab ?? null;
}

async function report() {
  if (!state.port) return;
  const tab = await activeTab().catch(() => null);
  // Private windows are never reported.
  const domain = tab && !tab.incognito ? domainOf(tab.url) : null;
  const audible = Boolean(tab && tab.audible && !(tab.mutedInfo && tab.mutedInfo.muted));
  state.domain = domain;
  try {
    state.port.postMessage({ type: 'tab', domain, audible });
  } catch {
    // The connection closed meanwhile: onDisconnect takes care of reconnecting.
  }
}

function connect() {
  let port;
  try {
    port = browser.runtime.connectNative(HOST);
  } catch {
    setTimeout(connect, RETRY_MS);
    return;
  }
  state.port = port;
  port.onMessage.addListener((message) => {
    if (!message) return;
    if (message.ok) state.connected = true;
    if (message.type === 'blocked' && Array.isArray(message.sites)) {
      state.blocked = message.sites;
      guardAll();
    }
  });
  port.onDisconnect.addListener(() => {
    state.port = null;
    state.connected = false;
    // Without the app, nothing is paused any more.
    state.blocked = [];
    setTimeout(connect, RETRY_MS);
  });
  report();
}

browser.windows.onFocusChanged.addListener((windowId) => {
  state.focusedWindow = windowId;
  report();
});

browser.tabs.onActivated.addListener(({ windowId }) => {
  if (windowId === state.focusedWindow) report();
});

browser.tabs.onUpdated.addListener(
  (_tabId, changeInfo, tab) => {
    if (changeInfo.url) guard(tab);
    if (tab.active && tab.windowId === state.focusedWindow) report();
  },
  { properties: ['url', 'audible', 'mutedInfo'] },
);

// Questions from the popup and the pause page.
browser.runtime.onMessage.addListener((message) => {
  if (message === 'status') {
    return Promise.resolve({ connected: state.connected, domain: state.domain, paused: state.blocked.length });
  }
  if (message && message.type === 'pause') {
    return Promise.resolve(pauseFor(message.domain));
  }
  if (message && message.type === 'snooze' && state.port) {
    // The app lifts the pause, then sends the new list: guardAll gives the page back.
    state.port.postMessage({ type: 'snooze', domain: message.domain, minutes: message.minutes ?? 5 });
    return Promise.resolve(true);
  }
  return undefined;
});

browser.windows
  .getLastFocused()
  .then((window) => {
    if (window.focused) state.focusedWindow = window.id;
  })
  .catch(() => {})
  .finally(connect);

setInterval(report, HEARTBEAT_MS);
