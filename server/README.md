# Serveur de synchronisation Chronos

Un petit serveur sans dépendance : Node.js 22.5 ou plus récent suffit. Il garde, pour chaque compte, des enregistrements que l'application a chiffrés avant de les envoyer.

Le serveur ne voit jamais :

- un mot de passe ;
- une adresse e-mail (seulement son empreinte SHA-256) ;
- un contenu (titre de tâche, nom de site, temps d'écran…).

## Lancer sur ce PC (pour essayer)

```powershell
npm run server
```

Le serveur écoute sur `http://localhost:8787` et range ses données dans `data/chronos-sync.db`. Dans Chronos, choisis Réglages → Compte, puis indique cette adresse comme serveur.

## Réglages

| Variable          | Rôle                                                   | Par défaut                                                    |
| ----------------- | ------------------------------------------------------ | ------------------------------------------------------------- |
| `PORT`            | port d'écoute                                          | `8787`                                                        |
| `DATA_DIR`        | dossier de la base de données (à sauvegarder)          | `./data`                                                      |
| `ALLOWED_ORIGINS` | origines autorisées à l'appeler, séparées par virgules | `http://tauri.localhost,tauri://localhost,http://localhost:1420` |

## Mettre en ligne

N'importe quel hébergeur capable de faire tourner Node.js 22.5+ convient, à deux conditions :

- le dossier `DATA_DIR` doit être conservé entre deux redémarrages (un disque persistant) ;
- l'adresse publique doit être en HTTPS (l'hébergeur ou un proxy comme Caddy s'en charge).

Commande de démarrage : `node server/server.mjs`.

## Vérifier

```powershell
npm run test:sync
```

Ce test démarre un serveur temporaire et simule deux PC avec la version de développement de l'application (`src-tauri/target/debug/chronos.exe`). Il vérifie l'envoi, la réception, les modifications croisées et les suppressions, puis que rien de lisible n'est stocké sur le serveur.
