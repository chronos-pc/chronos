# Temps d'écran *(nom provisoire)*

Une application Windows open source pour voir où passe ton temps, logiciel par logiciel et site par site, et mettre en pause ce qui te distrait.

> En développement. Déjà là : le suivi des logiciels, le temps par site dans Firefox, les catégories et les blocages (toujours, par horaires, par quota, mode Focus). À venir : la publication.

## Ce qu'elle fera

- Mesurer le temps passé dans chaque logiciel, avec une pause automatique quand tu n'utilises pas ton PC.
- Mesurer le temps passé sur chaque site grâce à une extension Firefox (le domaine seulement, jamais les pages).
- Mettre en pause des sites et des logiciels : toute la journée, par plages horaires, avec des quotas, ou en mode Focus.
- Garder toutes les données sur ton PC. Rien n'est envoyé ailleurs.

## Développer

Prérequis : [Node.js](https://nodejs.org), [Rust](https://rustup.rs) et les Microsoft C++ Build Tools.

```powershell
npm install
npm run tauri dev     # lance l'application en mode développement
npm run check         # vérifie le code de l'interface
npm run tauri build   # crée l'installateur Windows
```

L'interface est en Svelte 5 dans `src/`, le cœur natif en Rust (Tauri 2) dans `src-tauri/`.
Toutes les couleurs, tailles et animations sont définies dans `src/styles/tokens.css`.

## Extension Firefox

L'extension (dossier `extension/firefox/`) indique à l'application le site affiché : son nom de domaine seulement, jamais l'adresse complète ni le contenu des pages. Elle communique uniquement avec l'application installée sur le PC, par la messagerie native de Firefox.

Pour l'essayer : dans Firefox, ouvre `about:debugging#/runtime/this-firefox`, clique sur « Charger un module complémentaire temporaire… » et choisis `extension/firefox/manifest.json`. L'application (version 0.2 ou plus récente) doit avoir été lancée au moins une fois.

## Licence

[MIT](LICENSE)
