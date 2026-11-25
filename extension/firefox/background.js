/*
 * Temps d'écran: tells the desktop app which website is in front.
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

const state = {
  port: null,
  /** The app answered the last connection. */
  connected: false,
  /** Last domain reported, for the popup. */
  domain: null,
  focusedWindow: browser.windows.WINDOW_ID_NONE,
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
    state.port.postMessage({ domain, audible });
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
    if (message && message.ok) state.connected = true;
  });
  port.onDisconnect.addListener(() => {
    state.port = null;
    state.connected = false;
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
  (_tabId, _changeInfo, tab) => {
    if (tab.active && tab.windowId === state.focusedWindow) report();
  },
  { properties: ['url', 'audible', 'mutedInfo'] },
);

// The popup asks how things are going.
browser.runtime.onMessage.addListener((message) => {
  if (message === 'status') {
    return Promise.resolve({ connected: state.connected, domain: state.domain });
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
