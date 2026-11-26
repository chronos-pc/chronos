# Chronos

Une application Windows open source pour voir où passe ton temps, logiciel par logiciel et site par site, mettre en pause ce qui te distrait, et noter ce que tu as à faire.

> En développement. Déjà là : le suivi des logiciels et des sites, les blocages, les tâches avec Focus, l'objectif du jour, les rappels, le bilan de la semaine, cinq styles de couleurs et la synchronisation chiffrée. À venir : la mise en ligne du serveur et la publication.

## Ce qu'elle fait

- Mesurer le temps passé dans chaque logiciel, avec une pause automatique quand tu n'utilises pas ton PC.
- Mesurer le temps passé sur chaque site grâce à une extension pour Firefox, Chrome, Edge et Brave (le domaine seulement, jamais les pages).
- Mettre en pause des sites et des logiciels : toute la journée, par plages horaires, avec des quotas, ou en mode Focus.
- Noter des tâches, les valider d'un clic, et lancer un Focus de 25 minutes sur l'une d'elles.
- Se fixer un objectif de temps d'écran par jour, recevoir des rappels de pause et un bilan chaque semaine.
- Synchroniser tâches, blocages et objectif entre plusieurs PC avec un compte, chiffré de bout en bout (le serveur ne peut rien lire).
- Créer ses propres activités (nom et couleur) et choisir celles qui comptent dans l'objectif du jour.
- Afficher le logo de chaque site, téléchargé une seule fois depuis le site lui-même (désactivable).
- Utiliser l'application en français ou en anglais.
- Garder les données sur ton PC. Avec un compte, seule une copie chiffrée part sur le serveur de synchronisation (dossier `server/`).

## Développer

Prérequis : [Node.js](https://nodejs.org), [Rust](https://rustup.rs) et les Microsoft C++ Build Tools.

```powershell
npm install
npm run dev:app       # lance l'application en mode développement
npm run check         # vérifie le code de l'interface
npm run tauri build   # crée l'installateur Windows
```

L'interface est en Svelte 5 dans `src/`, le cœur natif en Rust (Tauri 2) dans `src-tauri/`.
Les tailles et les animations sont définies dans `src/styles/tokens.css`, les couleurs de chaque style dans `src/styles/themes.css`.

## Extension pour navigateur

L'extension indique à l'application le site affiché : son nom de domaine seulement, jamais l'adresse complète ni le contenu des pages. Elle communique uniquement avec l'application installée sur le PC, par la messagerie native du navigateur. Le même code sert pour Firefox (`extension/firefox/`) et pour Chrome, Edge et Brave (`extension/chromium/`).

Pour l'installer : dans Chronos, ouvre Réglages → Navigateurs, puis suis les étapes indiquées pour ton navigateur. Pour faire signer la version Firefox, consulte [docs/publier-extensions.md](docs/publier-extensions.md).

## Synchronisation

Le dossier `server/` contient le petit serveur de synchronisation des comptes. Il ne reçoit que des données chiffrées sur le PC. Pour le lancer ou le mettre en ligne, consulte [server/README.md](server/README.md).

## Licence

[MIT](LICENSE)
