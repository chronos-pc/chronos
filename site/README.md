# Site de Chronos

Page de présentation et de téléchargement de Chronos : une seule page en français, avec une
couche 3D (Three.js) derrière le texte, dans le style nuit de l'appli (Épure sombre : fond
#121212, cartes plates, boutons blancs) ; seule la courbe est en couleur.

- **Intro** : un bouton de lotus s'ouvre en fleur (quatre couronnes de pétales, cœur doré,
  pollen, ondes sur l'eau), se tourne vers le visiteur et se dissout en étincelles qui dessinent
  le logo : le lotus blanc sur sa tuile sombre, comme l'icône Windows. Un clic, la molette ou
  une touche la passe.
- **Le logo** : un reflet de lumière le traverse de temps en temps et au survol ; un clic fait
  éclater le lotus en étincelles qui reviennent.
- **La courbe** sort du bas du lotus comme une tige et traverse toute la page en se dessinant au
  fil du défilement : elle devient le graphique d'une journée type (pics TikTok, YouTube,
  Instagram), passe devant et derrière les captures de l'appli, et finit sous la phrase
  « Traquons tes mauvaises habitudes. »
- **La fiche** (fin de page) : le badge de Chronos suspendu à sa lanière, avec le logo en 3D.
  On peut l'attraper et le lancer ; un simple clic le retourne.

En développement, `http://localhost:5180/?slow=4` joue l'intro quatre fois plus lentement.

## Commandes (dans ce dossier)

```
npm install
npm run dev        # http://localhost:5180
npm run build      # le site prêt à publier, dans dist/
npm run preview    # sert dist/ sur http://localhost:5181
```

## Captures de l'appli

`public/captures/*.webp` vient de l'interface de l'appli avec ses données d'exemple
(`src/lib/mock.ts`), jamais de vraies données. Pour les refaire :

1. à la racine du dépôt : `npm run dev` (interface sur http://localhost:1420) ;
2. ici : `npm run captures` (Microsoft Edge en arrière-plan, 1240 × 820 en 2×).

Les pages de l'appli sont prises dans le style Épure sombre (celui du site) ; le tableau de bord
l'est aussi dans chacun des sept styles. `CHRONOS_STYLE=aurore npm run captures` prend les
pages dans un autre style.

## Ce qui vient de l'appli

- Le logo : le lotus de `../src/lib/logo.ts` (tracé `LOTUS`), en blanc sur la tuile sombre comme
  l'icône Windows. Si le logo de l'appli change, le site suit (logo 3D et ses étincelles, logo
  du menu et favicon `../src/assets/app-icon.svg`). La fleur de l'intro, elle, est dessinée dans
  `src/lotus.js`.
- Les icônes des pics du graphique : `../src/lib/icons.ts`.
- Le numéro de version : `../package.json`.

## En ligne

- **Adresse** : https://chronos-pc.github.io/chronos/ (et https://chronos-pc.github.io, qui y
  renvoie). `.github/workflows/site.yml` reconstruit et republie le site à chaque envoi sur
  `main` qui le touche.
- **Téléchargement** : `DOWNLOADS` en haut de `src/main.js` pointe vers
  `releases/latest/download/Chronos_x64-setup.exe`. Chaque version publiée sur GitHub doit donc
  contenir, en plus de `Chronos_<version>_x64-setup.exe` et `latest.json`, une copie de
  l'installateur nommée `Chronos_x64-setup.exe` (voir `../docs/publier-une-version.md`).
- **Taille de l'installateur** dans `index.html` (« 4,4 Mo »), à revoir si elle change beaucoup.

## Organisation

| Fichier | Rôle |
|---|---|
| `index.html` | Le texte de la page (sections, boutons, emplacements des objets 3D) |
| `src/style.css` | Mise en page et animations CSS |
| `src/main.js` | Démarrage : polices, défilement fluide (Lenis), apparitions, boutons |
| `src/world.js` | La scène 3D : caméra calée sur le défilement, tracé de la courbe, déroulé de l'intro |
| `src/lotus.js` | La fleur de lotus de l'intro et sa floraison |
| `src/particles.js` | Les étincelles (fleur → logo, éclatement du logo au clic) |
| `src/logo3d.js` | Le logo en 3D : tuile en verre sombre, lotus blanc, reflet de lumière |
| `src/curve.js` | La courbe lumineuse et son tracé au défilement |
| `src/panels.js` | Les captures de l'appli flottant en 3D |
| `src/badge.js` | La fiche suspendue (lanière simulée, prise à la souris ou au doigt, retournement) |
| `src/aurora.js` | Le fond noir, et la lumière chaude derrière la fleur pendant l'intro |
| `src/text.js` | Les titres qui apparaissent en signes brouillés |
| `src/data.js` | La journée type du graphique et les couleurs de la courbe |

Sans WebGL, la page reste lisible : les captures et le logo s'affichent en images simples.
Avec « réduire les animations » dans Windows, il n'y a ni intro ni défilement fluide.
