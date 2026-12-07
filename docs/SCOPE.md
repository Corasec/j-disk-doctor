# Périmètre et principes

## Contexte

Machine de développeur dont le disque est presque plein au moment du cadrage (2026-12-04).
L'utilisateur est développeur (web, mobile, conteneurs).

Photographie initiale (dossier personnel uniquement, hors `/var`) :

| Zone | Taille | Nature |
|---|---|---|
| Docker build cache (`/var/lib/docker`) | ~45 Go | régénérable |
| `~/Archives` | 30 Go | données perso |
| `~/Downloads` | 26 Go | données perso, doublons probables |
| `~/Android` + `~/.android` + `~/.gradle` | ~37 Go | SDK, AVD, caches : en partie régénérable |
| `~/.config` | 13 Go | configs + caches d'applis mêlés |
| `~/.cache` | 8,4 Go | régénérable (Chrome, yarn, pip, playwright, typescript…) |
| `~/.npm`, `~/.nvm`, `~/.expo` | ~7 Go | caches et toolchains dev |
| `~/projets-dev` (`node_modules`, `venv`) | ~5,5 Go | régénérable, surtout projets inactifs |

Ces chiffres servent de cas de test réel pour valider l'outil.

## Principes non négociables

1. **Rien de perdu par erreur** : aucune suppression directe. Tout passe par un **panier** revu puis confirmé.
2. **Corbeille par défaut** (spécification freedesktop, restaurable). La suppression définitive est une option explicite.
3. **Expliquer avant d'agir** : chaque élément proposé indique ce que c'est, ce qu'on perd, comment le régénérer.
4. **Niveaux de risque** visibles partout : 🟢 régénérable · 🟠 à vérifier · 🔴 important / protégé.
5. **Chemins protégés** jamais proposés (`~/.ssh`, `~/.gnupg`, dépôts git avec travail non poussé, etc.).
6. **Journal** de toutes les actions (quoi, quand, taille, destination).
7. **Lecture seule par défaut** : scanner ne modifie rien. Les actions système (sudo) sont d'abord proposées sous forme de commandes.
8. **100 % local** : aucune donnée ne sort de la machine ; interface terminal, sans serveur réseau.
9. **Autonome** : l'outil fait le travail comme si aucun script externe n'existait (ex. il gère Docker lui-même, indépendamment de `~/nettoyage-docker.sh`).
10. **Portable** : fonctionne sur toute distribution Linux, quels que soient le matériel, les systèmes de fichiers et l'environnement (D-23). La machine de développement n'est qu'un cas de test parmi d'autres.

## Périmètre

### Scan
- **Tout le disque** (`/`), pas seulement le dossier personnel. Ne pas traverser les autres systèmes de fichiers (`/proc`, `/sys`, montages réseau, snaps montés) sauf choix explicite.
- Index persistant (date de modification, d'accès, taille réelle sur disque, inode pour les liens physiques, propriétaire).
- Historique des scans pour suivre l'évolution de l'espace.

### Modules

#### 1. Explorateur
Treemap + tableau triable, navigation par dossier. Pour chaque dossier : taille, nombre de fichiers, date du fichier le plus récent (« est-ce encore vivant ? »).

#### 2. Gros fichiers et dossiers
Filtres : type (vidéo, archive, ISO, APK/AAB, image disque, base de données…), âge, taille minimale, emplacement.

#### 3. Caches d'applications
Base de règles déclarative (YAML), chaque règle = chemin(s), description, risque, commande de régénération, commande de nettoyage officielle si elle existe (`npm cache clean`, `pip cache purge`…).
Cibles initiales : navigateurs, npm, yarn, pnpm, pip, Gradle, Android (AVD, system-images), Expo, playwright, typescript, miniatures, corbeille, snap (anciennes révisions), flatpak (runtimes inutilisés), apt, journald, IDE (VS Code, JetBrains).

#### 4. Doublons
Groupement par taille → hash partiel → hash complet. Prise en compte des liens physiques. Suggestion de l'exemplaire à garder (plus récent, dossier de référence, chemin le plus court).

#### 5. Environnement de développement *(module phare)*
Deux volets :

**a. Inventaire des outils et paquets installés**
- Node : versions nvm, paquets npm/yarn globaux, caches npm/yarn
- Python : versions installées, pipx, paquets utilisateur, venvs disséminés
- Android : SDK platforms, build-tools, system-images, NDK, émulateurs (AVD)
- Gradle : distributions du wrapper (`~/.gradle/wrapper/dists`), caches
- Java : JDK installés
- Expo / React Native : caches
- Docker : images, conteneurs, volumes, build cache
- Autres gestionnaires détectés (cargo, go, composer…)

**b. Cartographie projets → dépendances**
Parcourir les projets (`~/projets-dev` et autres dossiers configurables) et extraire ce que chacun utilise :
- version Node (`.nvmrc`, `.node-version`, `engines` dans `package.json`)
- version Gradle (`gradle-wrapper.properties`), `compileSdk`, `buildToolsVersion`, NDK (`build.gradle`)
- version Python (`pyvenv.cfg`, `.python-version`, `pyproject.toml`)
- images Docker (`Dockerfile` `FROM`, `docker-compose*.yml` `image:`)
- dossiers régénérables du projet (`node_modules`, `venv`, `build`, `.gradle`, `dist`…)
- activité du projet : date du dernier commit, état git (non commité, non poussé)

**Résultat attendu** : pour chaque outil/version installé, la liste des projets qui l'utilisent, et une vue **« installé mais utilisé par aucun projet »** → candidats à la suppression.

#### 6. Docker
Géré nativement par l'outil : images (garder le dernier tag par dépôt, configurable), images non utilisées, conteneurs arrêtés, volumes orphelins (🟠 : peuvent contenir des données), build cache.

#### 7. Panier, actions et journal
Panier global, total récupérable, revue, confirmation, exécution avec progression, journal consultable, restauration depuis la corbeille.

#### 8. Snapshot & Migration *(phase ultérieure)*
Sauvegarder **uniquement l'essentiel** et rendre une nouvelle machine opérationnelle rapidement.

> **Besoin exprimé par l'utilisateur (2026-12-07)** : en changeant de PC, retrouver facilement son environnement de travail et ses outils habituels avec **une simple copie de fichier ou un script**. Le but est de transporter le *setup*, pas les données : les fichiers multimédias et lourds seront copiés à part, plus tard. Les détails seront discutés au moment d'attaquer le module (D-16, D-17).

- **Sauvegardé** : configurations (dotfiles, `~/.config` utile, clés SSH/GPG chiffrées), unités systemd/crontab personnelles, fichiers `/etc` personnalisés.
- **Seulement listé** (re-téléchargeable) : dépôts git (URL + branche → commandes `git clone`), paquets apt installés manuellement, snaps, flatpaks, versions nvm et paquets npm globaux, outils pipx, extensions VS Code, SDK Android, images Docker.
- **Restauration** : détection du nouveau système (distribution, version, architecture), génération d'un script de réinstallation adapté, exécution manuelle étape par étape ou automatique.

## Hors périmètre (pour l'instant)
- Windows / macOS.
- Nettoyage de machines distantes.
- Détection d'images *similaires* (non identiques) : à envisager plus tard.
