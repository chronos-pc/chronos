'use strict';

/**
 * Firefox names the extension API `browser`, Chromium browsers `chrome`: same calls.
 * Opera also has a `browser` object of its own, so Firefox is told by an API only it has.
 */
const isFirefox = typeof globalThis.browser?.runtime?.getBrowserInfo === 'function';
const ext = isFirefox ? globalThis.browser : globalThis.chrome;
/** The browser's language: French or English (_locales). */
const message = (key, ...values) => ext.i18n.getMessage(key, values.map(String)) || key;
for (const element of document.querySelectorAll('[data-i18n]')) element.textContent = message(element.dataset.i18n);
document.documentElement.lang = ext.i18n.getUILanguage().startsWith('fr') ? 'fr' : 'en';

const params = new URLSearchParams(location.search);
const domain = params.get('domain') ?? '';
const original = params.get('url') ?? '';

const title = document.getElementById('title');
const reason = document.getElementById('reason');
const status = document.getElementById('status');
const unlock = document.getElementById('unlock');
const close = document.getElementById('close');

if (domain) {
  title.textContent = message('pausedDomain', domain);
  document.title = message('pausedTab', domain);
}

/** The pause as the app describes it: { reason, wait (minutes), unlockAt (unix seconds) }. */
let pause = null;
/** "Débloquer" was clicked: waiting for the app's answer. */
let asked = false;

/** 42 → "0:42". */
function clockOf(seconds) {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

/** The unblock button: right away, after a wait, counting down (grey), then done (blue). */
function render() {
  if (!pause) return; // the site is free again: the extension gives the page back
  reason.textContent = pause.reason;
  const wait = pause.wait ?? 0;
  if (pause.unlockAt) {
    const left = Math.max(0, Math.ceil(pause.unlockAt - Date.now() / 1000));
    unlock.disabled = true;
    unlock.classList.toggle('waiting', left > 0);
    unlock.classList.toggle('ready', left === 0);
    unlock.textContent = left > 0 ? message('unlockIn', clockOf(left)) : message('unlocked');
  } else if (asked) {
    unlock.textContent = message('unlocking');
  } else {
    unlock.disabled = false;
    unlock.classList.remove('waiting', 'ready');
    unlock.textContent = wait > 0 ? message('unlockAfter', wait) : message('unlock');
  }
}

/** Asks the extension for the pause again (the app updates it: a wait started, a block lifted). */
function refresh() {
  ext.runtime
    .sendMessage({ type: 'pause', domain })
    .then((next) => {
      if (next) {
        pause = next;
        if (next.unlockAt) asked = false;
      } else if (!pause) {
        reason.textContent = message('paused');
      }
      render();
    })
    .catch(() => {});
}
refresh();
setInterval(refresh, 1000);

unlock.addEventListener('click', () => {
  asked = true;
  unlock.textContent = message('unlocking');
  status.textContent = '';
  ext.runtime
    .sendMessage({ type: 'snooze', domain, minutes: 5 })
    .then((sent) => {
      if (!sent) {
        asked = false;
        render();
        status.textContent = message('appSilent');
      }
      // Otherwise the app answers with the wait (or lifts the pause at once): the extension
      // brings the page back as soon as the pause is gone.
    })
    .catch(() => {
      asked = false;
      render();
      status.textContent = message('appSilent');
    });
});

close.addEventListener('click', () => {
  ext.tabs
    .getCurrent()
    .then((tab) => ext.tabs.remove(tab.id))
    .catch(() => {
      // Last tab of the window, or not allowed: go somewhere neutral instead.
      location.href = isFirefox ? 'about:home' : 'about:blank';
    });
});

// Keep the original address around in case the user wants to come back by hand.
if (/^https?:/.test(original)) close.title = original;
