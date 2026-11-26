'use strict';

/** Firefox names the extension API `browser`, Chrome and Edge `chrome`: same calls. */
const ext = globalThis.browser ?? globalThis.chrome;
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

ext.runtime
  .sendMessage({ type: 'pause', domain })
  .then((pause) => {
    reason.textContent = pause ? pause.reason : message('paused');
  })
  .catch(() => {});

unlock.addEventListener('click', () => {
  unlock.textContent = message('unlocking');
  status.textContent = '';
  ext.runtime
    .sendMessage({ type: 'snooze', domain, minutes: 5 })
    .then((sent) => {
      if (!sent) {
        unlock.textContent = message('unlock');
        status.textContent = message('appSilent');
      }
      // Otherwise the extension brings the page back as soon as the app confirms.
    })
    .catch(() => {
      unlock.textContent = message('unlock');
      status.textContent = message('appSilent');
    });
});

close.addEventListener('click', () => {
  ext.tabs
    .getCurrent()
    .then((tab) => ext.tabs.remove(tab.id))
    .catch(() => {
      // Last tab of the window, or not allowed: go somewhere neutral instead.
      location.href = globalThis.browser ? 'about:home' : 'about:blank';
    });
});

// Keep the original address around in case the user wants to come back by hand.
if (/^https?:/.test(original)) close.title = original;
