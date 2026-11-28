# Publier une nouvelle version de Chronos

Les Chronos installés vérifient chaque jour s'il existe une nouvelle version. Ils lisent pour cela le fichier `latest.json` de la page des versions du projet. Chaque installateur est signé avec la clé privée du projet : un fichier qui n'est pas signé par cette clé est refusé.

## Une seule fois : brancher la page des versions

1. Crée le dépôt du projet sur GitHub (par exemple `chronos`).
2. Dans `src-tauri/src/updates.rs`, remplace `None` dans `ENDPOINT` par l'adresse du dernier `latest.json` :

```rust
pub const ENDPOINT: Option<&str> = Some("https://github.com/<compte>/<dépôt>/releases/latest/download/latest.json");
```

Les versions construites à partir de là vérifieront les mises à jour.

## À chaque version

1. Augmente le numéro de version dans `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` et `package.json`.
2. Construis la version signée :

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "<chemin de la clé privée>"; npm run release -- --notes "Ce qui change" --base https://github.com/<compte>/<dépôt>/releases/download
```

3. Sur GitHub, crée une nouvelle « Release » nommée `v<version>` (par exemple `v0.6.3`). Joins-y les deux fichiers du dossier `src-tauri/target/release/bundle/nsis/` : `Chronos_<version>_x64-setup.exe` et `latest.json`.

Dans les 24 heures, chaque Chronos installé voit la nouvelle version. Il l'installe tout seul au démarrage de Windows, ou la propose si l'installation automatique est coupée dans Réglages.

## La clé privée

- Sans elle, plus aucune mise à jour automatique n'est possible : les Chronos installés refuseraient un installateur signé par une autre clé.
- Garde-en une copie en lieu sûr (clé USB, gestionnaire de mots de passe). Ne la mets jamais dans le dépôt ni sur une page publique.
- La clé publique, elle, est dans `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) : elle peut être publique.
