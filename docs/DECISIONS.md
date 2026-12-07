# Décisions

Format : chaque décision a un statut **🟡 ouverte** ou **✅ prise**, les options envisagées et une recommandation.

## ✅ Prises

| # | Décision | Date |
|---|---|---|
| D-01 | Nom du projet : **J Disk Doctor** (`j-disk-doctor`) | 2026-12-04 |
| D-02 | Périmètre du scan : **tout le disque**, pas seulement le dossier personnel | 2026-12-04 |
| D-03 | L'outil gère Docker **lui-même**, comme si `~/nettoyage-docker.sh` n'existait pas | 2026-12-04 |
| D-04 | Suppression : **panier + corbeille par défaut** ; jamais de suppression directe | 2026-12-04 |
| D-05 | Le module Snapshot & Migration est **reporté** après les modules de nettoyage | 2026-12-04 |
| D-10 | Stack : **Rust + Ratatui**, interface terminal (TUI) pilotable à la souris (voir détail) | 2026-12-07 |
| D-11 | Droits : appli en **utilisateur** ; seule la sous-commande de scan peut tourner en `sudo`, en lecture seule (voir détail) | 2026-12-07 |

### D-10 · Stack technique — détail
**Choix : Rust + Ratatui (TUI).** Objectifs de l'utilisateur : qualité, légèreté, interface terminal lisible et utilisable comme une vraie interface graphique (défilement, clics), et apprendre un nouveau langage.

| Option | Pour | Contre |
|---|---|---|
| **Rust + Ratatui** ✅ | Binaire unique (~5–10 Mo), démarrage instantané ; scan parallèle le plus rapide (`jwalk`) ; le compilateur oblige à traiter les erreurs (idéal pour un outil qui supprime) ; écosystème complet (`trash`, `rusqlite`, `xxhash`/`blake3`, `bollard`, `serde_yaml`) | Apprentissage exigeant ; compilation lente ; clics souris à gérer soi-même (repérer la zone cliquée) ; outillage lourd en dev (rustup ~1–1,5 Go, `target/` 1–3 Go) |
| Go + Bubble Tea | Presque aussi léger et rapide, langage simple | Moins de garanties à la compilation |
| Python + Textual | Widgets et souris les plus complets d'emblée | Lourd (interpréteur), scan 3–10× plus lent, rien de nouveau à apprendre |
| Web local (FastAPI + React), Electron, Tauri | Treemap et graphiques riches | Plus lourds ; l'utilisateur préfère le terminal |

Ce que l'on accepte en terminal : une treemap plus grossière (blocs colorés, ~20–40 rectangles lisibles) en complément du tableau, et pas d'aperçu d'images pour l'instant.
Conséquences : pas de serveur web ni de port à protéger. Il faut prévoir tôt une couche « zones cliquables » réutilisable (E0-6). Le terminal cible (GNOME Terminal) gère les couleurs 24 bits et la souris.

### D-11 · Droits pour scanner tout le disque — détail
Certaines zones (`/var/lib/docker`, `/root`, `/var/log`…) ne sont lisibles qu'en root.
- **A. ✅** L'appli (interface, panier, suppressions) tourne en utilisateur. Les zones illisibles sont signalées. Seule une sous-commande de scan (ex. `jdd scan --privileged`) peut être lancée via `sudo`, en lecture seule. Elle écrit l'index, puis rend le fichier à l'utilisateur (`chown`). L'interface n'est jamais lancée en root.
- B. Toute l'appli en root : simple mais dangereux.
- C. Helper privilégié via polkit/pkexec pour des opérations précises.

## 🟡 Ouvertes

### D-12 · Suppression définitive
Faut-il autoriser la suppression définitive (sans corbeille) pour les éléments 🟢 ?
Note : la corbeille est sur le même disque, donc mettre à la corbeille **ne libère pas d'espace** tant qu'elle n'est pas vidée.
- **A.** Corbeille par défaut + option « supprimer définitivement » pour le 🟢 avec double confirmation *(recommandée)*
- B. Corbeille uniquement, l'utilisateur vide la corbeille lui-même

### D-13 · Actions nécessitant sudo (apt, journald, snap, Docker système)
- **A.** Afficher les commandes à copier *(recommandée en V1)*
- B. Exécution via `pkexec` avec demande de mot de passe

### D-14 · Algorithme de hash pour les doublons
- **A.** `xxhash` (très rapide, non cryptographique ; suffisant après groupement par taille) *(recommandée)*
- B. `blake3` (rapide et cryptographique)
- C. `sha256` (standard, plus lent)

### D-15 · Dossiers de projets à cartographier
`~/projets-dev` par défaut. Faut-il aussi détecter automatiquement tous les dépôts git du disque (`~/Dev`, `~/Downloads`…) ?
- **A.** Détection automatique de tous les dépôts git + liste configurable *(recommandée)*
- B. Seulement les dossiers configurés

### D-16 · Stockage du snapshot (module 8)
Où stocker la sauvegarde des configs et comment protéger les secrets (clés SSH/GPG, tokens) ?
Options à étudier : archive chiffrée locale (age/gpg) sur disque externe, dépôt git privé de dotfiles (type chezmoi), stockage cloud chiffré.

### D-17 · Lancement automatique de la restauration (module 8)
Exécution manuelle étape par étape, automatique, ou les deux ? Que faire en cas d'échec d'une étape ?

### D-18 · Mode d'utilisation
- **A.** Commande à lancer à la demande qui ouvre le navigateur *(recommandée en V1)*
- B. Service permanent (systemd utilisateur) avec scans planifiés et alertes « disque presque plein »
