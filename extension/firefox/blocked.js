'use strict';

const params = new URLSearchParams(location.search);
const domain = params.get('domain') ?? '';
const original = params.get('url') ?? '';

const title = document.getElementById('title');
const reason = document.getElementById('reason');
const status = document.getElementById('status');
const unlock = document.getElementById('unlock');
const close = document.getElementById('close');

if (domain) {
  title.textContent = `${domain} est en pause`;
  document.title = `${domain} · en pause`;
}

browser.runtime
  .sendMessage({ type: 'pause', domain })
  .then((pause) => {
    reason.textContent = pause ? pause.reason : 'En pause';
  })
  .catch(() => {});

unlock.addEventListener('click', () => {
  unlock.textContent = 'Déblocage…';
  status.textContent = '';
  browser.runtime
    .sendMessage({ type: 'snooze', domain, minutes: 5 })
    .then((sent) => {
      if (!sent) {
        unlock.textContent = 'Débloquer 5 minutes';
        status.textContent = "L'appli Temps d'écran ne répond pas. Ouvre-la, puis réessaie.";
      }
      // Otherwise the extension brings the page back as soon as the app confirms.
    })
    .catch(() => {
      unlock.textContent = 'Débloquer 5 minutes';
      status.textContent = "L'appli Temps d'écran ne répond pas. Ouvre-la, puis réessaie.";
    });
});

close.addEventListener('click', () => {
  browser.tabs
    .getCurrent()
    .then((tab) => browser.tabs.remove(tab.id))
    .catch(() => {
      // Last tab of the window, or not allowed: go somewhere neutral instead.
      location.href = 'about:home';
    });
});

// Keep the original address around in case the user wants to come back by hand.
if (/^https?:/.test(original)) close.title = original;
