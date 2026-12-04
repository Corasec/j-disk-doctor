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

## 🟡 Ouvertes

### D-10 · Stack technique *(bloquante pour démarrer le code)*
| Option | Pour | Contre |
|---|---|---|
| **A. Appli web locale : Python FastAPI + React (Vite)** *(recommandée)* | Python excellent pour le parcours disque et le hash ; stack déjà maîtrisée (Django, React) ; treemap et graphiques faciles en web | Deux langages ; nécessite Node ≥ 20 pour le build du front |
| B. Electron | Une vraie appli de bureau | Très lourd, paradoxal pour un outil qui libère de l'espace |
| C. Tauri (Rust + web) | Léger, appli de bureau | Rust non installé, courbe d'apprentissage |
| D. Interface terminal (TUI, Python Textual) | Léger, pas de navigateur | Pas de vraie treemap ni graphiques riches |

Prérequis si A : passer à Node 22 via `nvm install 22` (Node 18 installé, plus maintenu).

### D-11 · Droits pour scanner tout le disque
Certaines zones (`/var/lib/docker`, `/root`, `/var/log`…) ne sont lisibles qu'en root.
- **A.** Appli lancée en utilisateur ; zones illisibles signalées, avec option de lancer *seulement le scanner* via `sudo` (lecture seule) *(recommandée)*
- B. Toute l'appli en root : simple mais dangereux (une interface web root)
- C. Helper privilégié via polkit/pkexec pour des opérations précises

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
