'use strict';

const dot = document.getElementById('dot');
const status = document.getElementById('status');
const detail = document.getElementById('detail');

function show(connected, domain) {
  dot.classList.toggle('on', connected);
  if (connected) {
    status.textContent = "Connecté à l'appli";
    detail.textContent = domain
      ? `Le temps passé sur ${domain} est compté.`
      : "Cette page n'est pas un site : elle compte comme Firefox.";
  } else {
    status.textContent = 'Appli introuvable';
    detail.textContent =
      "Installe Temps d'écran (version 0.2 ou plus récente) et lance-la une fois. L'extension se reconnecte toute seule.";
  }
}

browser.runtime
  .sendMessage('status')
  .then(({ connected, domain }) => show(connected, domain))
  .catch(() => show(false, null));
