# Publier une nouvelle version de Chronos

Les Chronos installés vérifient chaque jour s'il existe une nouvelle version. Ils lisent pour cela le fichier `latest.json` de la page des versions du projet. Chaque installateur est signé avec la clé privée du projet : un fichier qui n'est pas signé par cette clé est refusé.

## La page des versions

Le projet est sur https://github.com/chronos-pc/chronos. Depuis la 0.8.7, `ENDPOINT` (dans `src-tauri/src/updates.rs`) pointe vers le dernier `latest.json` publié :

```rust
pub const ENDPOINT: Option<&str> = Some("https://github.com/chronos-pc/chronos/releases/latest/download/latest.json");
```

Les versions plus anciennes ne cherchent pas de mises à jour : il faut installer la 0.8.7 (ou plus récente) une fois à la main.

## À chaque version

1. Augmente le numéro de version dans `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` et `package.json`.
2. Construis la version signée :

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "<chemin de la clé privée>"; npm run release -- --notes "Ce qui change" --base https://github.com/chronos-pc/chronos/releases/download
```

3. Sur GitHub, crée une nouvelle « Release » nommée `v<version>` (par exemple `v0.8.7`) sur le commit de cette version. Joins-y trois fichiers du dossier `src-tauri/target/release/bundle/nsis/` : `Chronos_<version>_x64-setup.exe`, `latest.json`, et une copie de l'installateur nommée `Chronos_x64-setup.exe` (le bouton « Télécharger » du site pointe vers ce nom, dans la dernière version).

```powershell
Copy-Item "Chronos_<version>_x64-setup.exe" "Chronos_x64-setup.exe"
gh release create v<version> "Chronos_<version>_x64-setup.exe" latest.json Chronos_x64-setup.exe --repo chronos-pc/chronos --title "Chronos <version>" --notes "Ce qui change"
```

Dans les 24 heures, chaque Chronos installé voit la nouvelle version. Il l'installe tout seul au démarrage de Windows, ou la propose si l'installation automatique est coupée dans Réglages.

## La clé privée

- Sans elle, plus aucune mise à jour automatique n'est possible : les Chronos installés refuseraient un installateur signé par une autre clé.
- Garde-en une copie en lieu sûr (clé USB, gestionnaire de mots de passe). Ne la mets jamais dans le dépôt ni sur une page publique.
- La clé publique, elle, est dans `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) : elle peut être publique.
