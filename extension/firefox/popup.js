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

const dot = document.getElementById('dot');
const status = document.getElementById('status');
const detail = document.getElementById('detail');

function show(connected, domain, paused) {
  dot.classList.toggle('on', connected);
  if (connected) {
    status.textContent = message('connected');
    const counted = domain
      ? message('counted', domain)
      : message('notASite');
    const pauses = paused === 1 ? message('pausedOne') : paused > 1 ? message('pausedMany', paused) : '';
    detail.textContent = counted + pauses;
  } else {
    status.textContent = message('appMissing');
    detail.textContent = message('installApp');
  }
}

ext.runtime
  .sendMessage('status')
  .then(({ connected, domain, paused }) => show(connected, domain, paused ?? 0))
  .catch(() => show(false, null, 0));
