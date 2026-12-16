# Périmètre et principes

## Contexte

Cible : une machine de développeur (web, mobile, conteneurs…) dont le disque est presque plein.

Ordres de grandeur typiques relevés au cadrage (2026-12-04), avec des noms de dossiers d'exemple :

| Zone | Taille | Nature |
|---|---|---|
| Docker build cache (`/var/lib/docker`) | ~45 Go | régénérable |
| `~/Archives` (sauvegardes de téléphone, photos) | 30 Go | données perso |
| `~/Downloads` | 26 Go | données perso, doublons probables |
| `~/Android` + `~/.android` + `~/.gradle` | ~37 Go | SDK, AVD, caches : en partie régénérable |
| `~/.config` | 13 Go | configs + caches d'applis mêlés |
| `~/.cache` | 8,4 Go | régénérable (Chrome, yarn, pip, playwright, typescript…) |
| `~/.npm`, `~/.nvm`, `~/.expo` | ~7 Go | caches et toolchains dev |
| `~/projets` (`node_modules`, `venv`) | ~5,5 Go | régénérable, surtout projets inactifs |

Ces ordres de grandeur servent de cas d'usage pour valider l'outil.

## Principes non négociables

1. **Rien de perdu par erreur** : aucune suppression directe. Tout passe par un **panier** revu puis confirmé.
2. **Corbeille par défaut** (spécification freedesktop, restaurable). La suppression définitive est une option explicite.
3. **Expliquer avant d'agir** : chaque élément proposé indique ce que c'est, ce qu'on perd, comment le régénérer.
4. **Niveaux de risque** visibles partout : `● régén.` (vert) · `▲ vérif.` (orange) · `■ protégé` (rouge). Forme, couleur et mot à la fois (voir `MAQUETTES.md`).
5. **Chemins protégés** jamais proposés (`~/.ssh`, `~/.gnupg`, dépôts git avec travail non poussé, etc.). Dans un dépôt git, la règle est la même dans tous les onglets (D-64) : un élément **ignoré par git et sans fichier suivi** ne contient aucun travail et peut partir, avec un avertissement si le dépôt a du travail non poussé ; tout autre élément d'un dépôt (ou qui en contient un) attend que ce dépôt soit commité et poussé.
6. **Journal** de toutes les actions (quoi, quand, taille, destination).
7. **Lecture seule par défaut** : scanner ne modifie rien. Les actions système (sudo) sont d'abord proposées sous forme de commandes.
8. **100 % local** : aucune donnée ne sort de la machine ; interface terminal, sans serveur réseau.
9. **Autonome** : l'outil fait le travail comme si aucun script externe n'existait (ex. il gère Docker lui-même, indépendamment des scripts de nettoyage que l'utilisateur aurait déjà).
10. **Portable** : fonctionne sur toute distribution Linux, quels que soient le matériel, les systèmes de fichiers et l'environnement (D-23). La machine de développement n'est qu'un cas de test parmi d'autres.

## Règles de sécurité techniques

Ce que les principes impliquent dans le code. Validées le 2026-12-07. Chaque règle est couverte par un test au moment où la partie concernée est codée.

| # | Règle | Statut |
|---|---|---|
| S-1 | **Noms de fichiers neutralisés à l'affichage** : caractères de contrôle et séquences d'échappement remplacés (`format::nom_affichable`) | ✅ |
| S-2 | **Index privé** : dossier `0700`, fichier `0600`. Il liste tout le disque, y compris `/root` après un scan privilégié | ✅ |
| S-3 | **Écriture sans suivre de lien** : en scan privilégié, root écrit par rapport au descripteur d'un dossier vérifié (`openat`, `O_NOFOLLOW`, `O_EXCL`, `fchown`) | ✅ |
| S-4 | **Identité vérifiée avant d'agir** : avant toute action, le numéro de disque et d'inode doit être celui du scan, et le chemin ne doit pas être devenu un lien. Demande d'enregistrer ces numéros pour les dossiers aussi (schéma v2) | ✅ schéma v2, `corbeille::mettre` ; revérifiée juste avant et juste après le renommage, chemin ouvert sans suivre de lien, identité exigée aussi au vidage depuis la vue Corbeille (D-67). Un numéro d'inode libéré peut être redonné à un nouveau fichier : la **date de naissance** (`btime`, `statx`), enregistrée au scan (index v8), est revérifiée elle aussi (E4-17, D-99) ; là où le système de fichiers ne la donne pas (NFS, beaucoup de FUSE, noyau d'avant 4.11), repli sur le disque et l'inode |
| S-5 | **Jamais de traversée de point de montage** pendant une suppression (équivalent de `rm --one-file-system`) | ✅ un élément qui contient un point de montage (ou en est un) est laissé en place ; au vidage aussi, montages *bind* compris (même numéro de disque : table des montages relue, puis `statx`, D-66) |
| S-6 | **Un dossier qui contient un élément protégé** ne peut pas aller au panier en entier | ✅ |
| S-7 | **Espace libéré annoncé honnêtement** : rien pour un fichier qui a d'autres noms (liens physiques) ou qui est dans un instantané btrfs/ZFS ; rien tant que la corbeille n'est pas vidée | ✅ avertissement « corbeille » ; à la suppression, liens physiques non comptés, instantanés btrfs/ZFS signalés |
| S-8 | **Corbeille sur la même partition** (`$racine/.Trash-<uid>` selon freedesktop) : jamais de copie vers une autre partition | ✅ simple renommage (`renameat`, sans écraser) ; corbeilles ouvertes sans suivre les liens et refusées si elles appartiennent à un autre |
| S-9 | **Fichiers en cours d'utilisation** : vérifier dans `/proc` qu'aucun processus ne les tient ouverts ; une règle peut demander de fermer une appli avant | ✅ `/proc/*/fd` et `/proc/*/cwd` (nos programmes ; ceux des autres sont illisibles sans root), `fermer_avant` sur `/proc/*/comm` |
| S-10 | **Commandes jamais passées au shell** : une commande est une liste d'arguments, affichée et confirmée avant exécution. L'outil ne la lance jamais en root lui-même : si elle commence par `sudo`, c'est `sudo` qui demande le mot de passe dans le terminal, l'outil ne le voit pas | ✅ `commande.rs` (E3-7) |
| S-11 | **Commandes à copier correctement échappées** : un nom comme `x; rm -rf ~` ne doit jamais devenir une commande | ✅ `commande::texte_shell` (apostrophes, valable sous sh, bash, zsh, fish) ; caractère de contrôle dans la commande d'une règle : règle refusée |
| S-12 | **Règles de l'utilisateur fiables** : un fichier de règles qui n'appartient pas à l'utilisateur, ou que d'autres peuvent modifier, est ignoré. Les règles fournies sont intégrées au binaire. Un fichier modifiable par le seul groupe principal de l'utilisateur est accepté (umask 002) | ✅ |
| S-14 | **Doublons : jamais le dernier exemplaire.** Au moins une copie de chaque groupe est toujours gardée ; juste avant d'agir, l'exemplaire gardé doit exister et avoir encore le même contenu (nouveau hash), sinon rien ne bouge | ✅ panier (`GardeMenace`) et mise à la corbeille (comparaison octet par octet) |
| S-15 | **Seules les commandes des règles fournies sont lancées** depuis l'outil ; celles des règles de l'utilisateur sont seulement affichées, à copier. Le programme lancé est le chemin absolu trouvé à la vérification. Pendant la commande, Ctrl+C l'arrête elle, pas l'outil | ✅ E3-7 |
| S-13 | **Fichiers gérés par un gestionnaire de paquets** (apt, dnf, pacman, snap, flatpak…) : jamais supprimés à la main, seulement désinstallés par la commande officielle | ✅ D-36 : zones des gestionnaires en règles « à désinstaller », fichiers des paquets refusés au panier (`applis/proprietaires.rs`) |
| S-16 | **Ouvrir n'exécute jamais rien** : `o` ouvre un fichier avec l'application par défaut (`xdg-open`, sinon `gio open`, sinon `kde-open`), sans shell ; un exécutable, un script ou un lanceur (`.desktop`, `.exe`, `.sh`, `.AppImage`…) n'est jamais ouvert, seulement montré dans son dossier ; un lien symbolique n'est pas suivi ; sans session graphique, rien n'est lancé. Seule exception (D-35) : le lien `steam://uninstall/<numéro>` (que des chiffres), Steam demandant lui-même confirmation | ✅ `ouvrir.rs` |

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
Base de règles déclarative (TOML, D-24), chaque règle = chemin(s), description, risque, commande de régénération, commande de nettoyage officielle si elle existe (`npm cache clean`, `pip cache purge`…).
Cibles initiales : navigateurs, npm, yarn, pnpm, pip, Gradle, Android (AVD, system-images), Expo, playwright, typescript, miniatures, corbeille, snap (anciennes révisions), flatpak (runtimes inutilisés), apt, journald, IDE (VS Code, JetBrains).

#### 4. Doublons
Groupement par taille → hash partiel → hash complet. Prise en compte des liens physiques. Suggestion de l'exemplaire à garder (plus récent, dossier de référence, chemin le plus court). Les copies vont au panier, jamais le dernier exemplaire, et l'exemplaire gardé est revérifié juste avant d'agir (S-14).

**Images similaires** (E7-5, D-44) : la même photo redimensionnée, recompressée, convertie ou pivotée. Empreinte perceptuelle (dHash), seuil strict, toujours « à vérifier », rien de coché d'office ; l'image la mieux définie est gardée ; avant la corbeille, les deux images sont redécodées et doivent encore se ressembler.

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
Parcourir les projets (où qu'ils soient, voir D-15) et extraire ce que chacun utilise :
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

> **Besoin exprimé par l'utilisateur (2026-12-07)** : en changeant de PC, retrouver facilement son environnement de travail et ses outils habituels avec **une simple copie de fichier ou un script**. Le but est de transporter le *setup*, pas les données : les fichiers multimédias et lourds seront copiés à part, plus tard. Conception validée le 2026-12-13 : [SNAPSHOT.md](SNAPSHOT.md) (D-16, D-17, D-102).

- **Sauvegardé** : configurations (dotfiles, `~/.config` utile, clés SSH/GPG chiffrées), unités systemd/crontab personnelles, fichiers `/etc` personnalisés.
- **Seulement listé** (re-téléchargeable) : dépôts git (URL + branche → commandes `git clone`), paquets apt installés manuellement, snaps, flatpaks, versions nvm et paquets npm globaux, outils pipx, extensions VS Code, SDK Android, images Docker.
- **Restauration** : détection du nouveau système (distribution, version, architecture), génération d'un script de réinstallation adapté, exécution manuelle étape par étape ou automatique.

#### 9. Applications
Reconnaître ce qui est installé et proposer **la bonne méthode** pour l'enlever (D-25). Demande de l'utilisateur (2026-12-07).

| Origine | Reconnue par | Méthode |
|---|---|---|
| Gestionnaires de paquets : apt/dpkg, dnf/rpm, rpm-ostree, zypper, pacman, apk, portage, xbps, snap, flatpak, Nix | Leurs bases de fichiers installés | Désinstaller par la commande officielle (à copier si sudo). Jamais de suppression manuelle (S-13) |
| Lanceurs de jeux : Steam, Lutris, Heroic (Epic/GOG), Bottles, préfixes Wine, itch, Minecraft | Leurs fichiers (ex. `appmanifest_*.acf` de Steam : nom, taille, identifiant) | Désinstaller par le lanceur |
| Installé à la main : archive dans `/opt` ou `~/Applications`, AppImage, programme rendu exécutable (`+x`) | Exécutable Linux (signature ELF) avec ses bibliothèques et ressources ; lanceur `.desktop` qui pointe dessus ; signature AppImage | Corbeille pour le dossier, avec les traces proposées à côté : lanceur, `~/.config/<appli>` (▲ vérif.), `~/.cache/<appli>` (● régén.) |

L'identification est une déduction : l'outil affiche toujours ce qu'il a compris et pourquoi (« un lanceur du menu pointe vers ce dossier »).

## Hors périmètre (pour l'instant)
- Windows. macOS : préparé sans Mac (D-105), essai réel à venir.
- Nettoyage de machines distantes.
