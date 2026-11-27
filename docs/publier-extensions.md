# Publier les extensions

L'extension existe en deux versions qui partagent le même code :

- `extension/firefox/` pour Firefox ;
- `extension/chromium/` pour Chrome, Edge et Brave.

Après chaque modification du code dans `extension/firefox/`, copie-le dans l'autre dossier :

```powershell
npm run ext:sync
```

## Firefox : faire signer l'extension par Mozilla

Une extension non signée disparaît à chaque fermeture de Firefox. Une fois signée, elle reste installée pour de bon. La signature « non listée » ne publie rien sur le site de Mozilla : tu reçois simplement un fichier `.xpi` signé. C'est gratuit et sans carte bancaire.

### Par le site de Mozilla (le plus simple)

1. Prépare le fichier à envoyer :

```powershell
npm run ext:build:firefox
```

   Il arrive dans `dist/extensions/` (par exemple `chronos-0.6.0.zip`).
2. Crée un compte sur [addons.mozilla.org](https://addons.mozilla.org/developers/) (une adresse e-mail suffit), puis accepte l'accord des développeurs.
3. Clique sur « Soumettre un nouveau module », puis choisis **« Sur votre propre site »** (non listé).
4. Envoie le fichier `.zip`. Si on te demande le code source, réponds que ce n'est pas nécessaire : l'extension est en JavaScript lisible, sans étape de construction.
5. La vérification automatique prend en général quelques minutes. Télécharge ensuite le fichier `.xpi` signé et glisse-le dans une fenêtre de Firefox.

Pour une nouvelle version : augmente le numéro dans `extension/firefox/manifest.json`, puis envoie le nouveau fichier depuis la page de l'extension (« Envoyer une nouvelle version »).

### Par le terminal (avec des clés d'API)

1. Crée un compte développeur sur [addons.mozilla.org](https://addons.mozilla.org/developers/).
2. Ouvre la page [Gérer les clés d'API](https://addons.mozilla.org/developers/addon/api/key/) et génère des identifiants. Tu obtiens un « émetteur JWT » (il commence par `user:`) et un « secret JWT ». Garde-les pour toi : ne les mets jamais dans un fichier du projet.
3. Dans PowerShell, dans le dossier du projet, colle tes deux identifiants à la place des valeurs entre guillemets :

```powershell
$env:WEB_EXT_API_KEY = "user:00000000:000"; $env:WEB_EXT_API_SECRET = "ton-secret"; npm run ext:sign:firefox
```

4. Au bout de quelques minutes, le fichier signé arrive dans `dist/extensions/`. Glisse-le dans une fenêtre de Firefox pour l'installer.

Chaque nouvelle version doit avoir un numéro plus grand dans `extension/firefox/manifest.json` avant d'être signée.

## Chrome et Edge

Pour l'instant, l'extension se charge en « mode développeur », depuis Réglages → Navigateurs dans Chronos. Elle reste installée même après un redémarrage.

Pour la publier sur le Chrome Web Store (frais d'inscription unique de 5 $) ou sur le site des modules Edge (gratuit), il faudra :

- envoyer une archive du dossier `extension/chromium/` ;
- ajouter l'identifiant donné par la boutique dans `allowed_origins` (fichier `src-tauri/src/bridge.rs`), à côté de celui du mode développeur.
