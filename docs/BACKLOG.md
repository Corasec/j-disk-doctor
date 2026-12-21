# Backlog

Priorités : **P0** indispensable au MVP · **P1** V1 · **P2** plus tard.
Statuts : ⬜ à faire · 🔄 en cours · ✅ fait · 🟡 décision requise (voir [DECISIONS.md](DECISIONS.md)).

**Règle transverse : tests clairs.** Une tâche de code n'est terminée qu'avec ses tests. Chaque test porte un nom qui décrit le comportement attendu, en français (ex. `un_chemin_protege_n_est_jamais_propose`), et suit la structure *préparer / agir / vérifier*. Les comportements de sécurité (panier, corbeille, chemins protégés, revérification avant action) sont testés en priorité. Détail dans [CONTRIBUTING.md](../CONTRIBUTING.md).

## Jalons

> **Ordre décidé le 2026-12-13 :** la publication de la v0.1.0 (E11-3) est la **toute dernière tâche**. D'abord : rangement des téléchargements de l'audit, E1-5 (essai réel avec `sudo`), E4-17, E9-3 (mis de côté), E9-2 (fait), M5 (E8, fait), E9-5 et E9-6 (clos, D-104), E9-8 (sans Mac d'abord, D-105).

| Jalon | Contenu | But |
|---|---|---|
| **M0 · Cadrage** | Scope, décisions, backlog, dépôt git | ✅ fait |
| **M1 · Socle** | Squelette Cargo, scanner + index, interface TUI de base (navigation, souris) | Scanner le disque entier et voir les chiffres · ✅ fait |
| **M2 · MVP nettoyage** | Explorateur, gros fichiers, caches, panier + corbeille, journal | Premier vrai gain d'espace en sécurité · ✅ fait |
| **M3 · Dev, Docker & Applications** | Inventaire environnement dev, cartographie projets, Docker, logiciels et jeux installés (E10) | Supprimer les toolchains, caches et applis inutilisés · ✅ fait |
| **M4 · Doublons** | Recherche et résolution des doublons | Nettoyer Downloads & données perso · ✅ tâches P1 faites (E7-1 à E7-3, E7-6, E7-7) ; E7-4, E7-8 et E7-9 faits ; E7-5 fait (D-44) · ✅ fait |
| **M5 · Snapshot & Migration** | Sauvegarde de l'essentiel, script de réinstallation | Changer de machine sans douleur |

---

## E0 · Cadrage et socle technique

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E0-1 | Rédiger scope, décisions, backlog ; initialiser le dépôt | P0 | ✅ |
| E0-2 | Choisir la stack | P0 | ✅ D-10 (Rust + Ratatui) |
| E0-3 | Décider des droits de scan du disque entier | P0 | ✅ D-11 |
| E0-4 | Installer la toolchain Rust (rustup, stable, clippy, rustfmt) | P0 | ✅ rustc 1.100.1 |
| E0-5 | Maquettes texte des écrans principaux, validées avant le code ([MAQUETTES.md](MAQUETTES.md)) | P0 | ✅ |
| E0-6 | Squelette Cargo : binaire `jdd`, sous-commandes (`jdd` = interface, `jdd scan`), clippy, rustfmt, tests | P0 | ✅ |
| E0-7 | Base de l'interface : boucle d'événements, thème, couche « zones cliquables » (clic, molette, survol) | P0 | ✅ (double-clic ajouté avec E2-1) |
| E0-8 | CI (fmt + clippy + tests) | P1 | ✅ d'abord GitHub Actions ; depuis D-98 (2026-12-13), **CI locale** `scripts/ci-locale.sh` (niveaux rapide et complet, crochet `pre-push` sur `main`) ; publication locale (`scripts/publier.sh`, `ci/publication-locale`) |

## E1 · Scanner et index

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E1-1 | Parcours du disque entier sans traverser les autres FS (`/proc`, `/sys`, snaps montés, réseau) | P0 | ✅ `jdd scan [chemin]` |
| E1-2 | Index SQLite : chemin, taille apparente et réelle, mtime, atime, inode, propriétaire, type | P0 | ✅ (D-21, D-22) |
| E1-3 | Tailles agrégées par dossier + date du fichier le plus récent | P0 | ✅ (exact à l'octet par rapport à `du`) |
| E1-4 | Progression en direct pendant le scan (scan dans un fil séparé, interface rafraîchie) | P0 | ✅ touche `r`, jauge, annulation avec Échap |
| E1-5 | Gestion des zones illisibles (liste + `sudo jdd scan --privileged` en lecture seule, index rendu à l'utilisateur) | P0 | ✅ essai réel avec `sudo` par l'utilisateur le 2026-12-13 (scan privilégié de 27 s, index rendu à son compte, rien laissé à root) |
| E1-6 | Liens physiques comptés une seule fois ; liens symboliques non suivis | P0 | ✅ |
| E1-7 | Rescan incrémental (seulement ce qui a changé) | P1 | ✅ D-47 : rescan ciblé `R` (Explorateur, Treemap) greffé dans l'index, et automatique après la corbeille ; pas de rescan global par les dates des dossiers (faux pour les fichiers qui grossissent) ; index v5 |
| E1-8 | Historique des scans + graphique d'évolution de l'espace | P1 | ✅ D-48 : `historique.sqlite`, une mesure par scan complet (partitions et 300 plus gros dossiers), sous-onglet « Évolution » de l'onglet Journal (graphique, liste, ce qui a grossi ou diminué, espace libéré avec jdd) ; index v6 |
| E1-9 | Exclusions configurables | P1 | ✅ D-38 : dossiers jamais parcourus (`[scan] exclusions` des préférences, chemins des règles avec `*`), `e` dans l'Explorateur et la Treemap, liste dans la fenêtre Réglages, « ⊘ exclu » sans taille, appliquées par les trois scans ; index v4 |
| E1-10 | Avertir que `atime` est peu fiable (montage `relatime`) | P1 | ✅ D-49 : fiches selon le montage (« à un jour près », « inconnu » en noatime), lecture des fichiers avec `O_NOATIME`, section « Bon à savoir » de l'aide |
| E1-11 | Avertir quand un scan normal (`r`) va remplacer l'index d'un scan privilégié : les zones réservées à root redeviendront illisibles (constaté à l'essai d'E1-5) | P2 | ✅ fenêtre « Remplacer le scan privilégié ? » (`Fenetre::RemplacerPrivilegie`, `App::demander_scan`), « Annuler » choisi au départ ; `tests/scan_privilegie.rs`, scénario `scan_privilegie` |

## E2 · Explorateur et gros fichiers

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E2-1 | Tableau triable des dossiers avec navigation (fil d'Ariane) | P0 | ✅ clavier, double-clic, clic droit, tri par en-tête, mode `d` |
| E2-2 | Treemap interactive | P0 | ✅ fait : disposition « squarified », même dossier et même sélection que l'Explorateur, clic pour entrer, clic droit pour remonter, couleur par risque, par contenu (8 couleurs, légende) ou par ancienneté, petits éléments regroupés, % et un niveau de sous-dossiers en mode détaillé (D-92) ; bande en bas de l'Explorateur (`t`) |
| E2-3 | Fiche d'un élément : taille, dates, nb fichiers, catégorie, risque, explication | P0 | ✅ risque, famille, c'est quoi, on perd, récupérer, méthode ; alerte si le dossier contient un protégé |
| E2-4 | Top des plus gros fichiers avec filtres (type, âge, taille, emplacement) | P0 | ✅ onglet 3 : les 5 000 plus gros de l'index, filtres type/taille/âge cliquables, tri, panier ; filtre d'emplacement à faire |
| E2-5 | Classification par type (vidéo, archive, ISO, APK, image disque, BDD…) | P0 | ✅ d'après l'extension (`types.rs`) |
| E2-6 | Ouvrir dans le gestionnaire de fichiers | P1 | ✅ `O` : montre l'élément dans son dossier (sélectionné via D-Bus `FileManager1`, sinon dossier ouvert) ; `o` : ouvre avec l'application par défaut ; Explorateur, Treemap, Gros fichiers, Doublons |
| E2-7 | Répartition de l'espace par catégorie (graphique) | P1 | ✅ D-50 : totaux par type au scan (index v7), usages reconnus (caches, Dev, corbeille, données d'applis) puis types de fichiers ; fiche de l'Explorateur et fenêtre `g` |

## E3 · Caches d'applications

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E3-1 | Format de règles TOML (D-24) : chemins et motifs, risque, textes, méthode, processus à fermer ; règles intégrées + règles utilisateur (S-12) | P0 | ✅ guide : `docs/REGLES.md` |
| E3-2 | Règles initiales : Chrome/Firefox, npm, yarn, pip, typescript, playwright, miniatures, corbeille | P0 | ✅ plus pnpm, Composer, Cargo, Go, Electron ; éléments protégés (clés, profils, système) ; la corbeille est protégée (vidée par E4-7) |
| E3-3 | Règles dev : Gradle, Android (AVD, system-images), Expo, node-gyp | P0 | ✅ `android.toml` : SDK (`~/Android/*`), images système, NDK et outils, émulateurs « à vérifier » ; cache Android, Expo (sans la connexion), nvm, démon Gradle régénérables |
| E3-4 | Règles système : apt, journald, snap (anciennes révisions), flatpak | P1 | ✅ `systeme.toml` : apt, dnf, pacman, zypper, journald, snap, flatpak (commandes officielles) ; rapports de plantage ; fichier d'échange protégé |
| E3-5 | Règles IDE : VS Code, JetBrains | P1 | ✅ VS Code / VSCodium, JetBrains et Android Studio |
| E3-6 | Analyse de `~/.config` : séparer configs et caches d'applis | P1 | ✅ A et B (D-45 : motif `**`, caches Chromium/Electron à toute profondeur, flatpak et snap, fiche « Contenu reconnu ») ; C (D-46 : restes d'applis désinstallées, sous-onglet Restes de l'onglet Applis) |
| E3-7 | Utiliser la commande officielle de nettoyage quand elle existe | P1 | ✅ `x` dans l'Explorateur et les Caches : confirmation, interface en pause, `sudo` dans le terminal, espace mesuré, journal (D-13, S-10, S-15) |
| E3-8 | Commandes sudo affichées à copier | P1 | ✅ affichées dans la fiche (D-13) |
| E3-10 | Bouton « copier la commande » vers le presse-papiers : Wayland (`wl-copy`), X11 (`xclip` / `xsel`), séquence OSC 52 pour les terminaux distants (SSH) ; nécessaire pour les règles de l'utilisateur (S-15) et S-11 | P1 | ✅ D-41 : touche `C`, bouton `[Copier]` des confirmations ; règles (dont personnelles), Dev, Applis, sélection Docker ; scénario « copier » de `scripts/essai-terminal.sh` (OSC 52 vérifié par le tampon de tmux) ; essai réel avec `wl-copy` / `xclip` à faire par l'utilisateur |
| E3-11 | Noter le texte de la commande dans le journal (aujourd'hui : dossier, résultat, espace gagné ; la commande seulement en cas d'échec) | P2 | ✅ D-51 : colonne `commande`, réussie ou non, montrée sous l'action dans le Journal |
| E3-12 | Copie par OSC 52 : dire franchement qu'elle peut être ignorée par le terminal (GNOME Terminal / VTE l'ignore) et conseiller `wl-clipboard` ou `xclip`, au lieu de « envoyée au terminal » | P2 | ✅ `Environnement::vte` (`VTE_VERSION`, hors SSH) → « Copie sans doute ignorée… » ; ailleurs « Copie demandée (OSC 52), sans garantie… » avec Ctrl+Maj+V ; README ; tests unitaires et scénario `copier_commande` (variante VTE) |
| E3-9 | Onglet Caches : caches régénérables groupés par famille, total sans double compte, ajout au panier en un geste | P0 | ✅ onglet 4 ; les caches à commande officielle montrent leur commande |

## E4 · Panier, actions, sécurité

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E4-1 | Panier global avec total récupérable, en mémoire pour la session (D-27) | P0 | ✅ cases, total dans le titre, fenêtre, confirmation (« Annuler » choisi au départ), compte rendu |
| E4-2 | Mise à la corbeille (spec freedesktop) | P0 | ✅ renommage + `.trashinfo`, restaurable depuis le gestionnaire de fichiers ; le cache `directorysizes` n'est pas tenu (facultatif) |
| E4-3 | Chemins protégés (`~/.ssh`, `~/.gnupg`, chemins système critiques…) | P0 | ✅ par les règles `protege` ; refusés au panier, ainsi que les dossiers qui en contiennent |
| E4-4 | Protection des dépôts git avec travail non commité / non poussé | P0 | ✅ modifications, fichiers non suivis, stash, branche jamais poussée, commits non poussés ; git lancé en lecture seule ; dépôt *qui contient* l'élément vérifié aussi, dossiers ignorés par git admis avec avertissement (D-64) |
| E4-5 | Journal des actions | P0 | ✅ `journal.sqlite` privé, une ligne par élément (fait ou refusé, avec la raison) ; sans journal, rien n'est exécuté. Onglet Journal : les 500 dernières actions |
| E4-9 | Refuser de lancer l'interface en root (D-11) ; seul `jdd scan --privileged` y est autorisé | P0 | ✅ |
| E4-10 | Index privé et écriture sans suivre de lien (S-2, S-3) | P0 | ✅ |
| E4-11 | Vérifier l'identité (disque, inode, pas de lien) juste avant d'agir ; schéma d'index v2 (S-4) | P0 | ✅ (un ancien index v1 demande un nouveau scan) |
| E4-12 | Suppression sans traverser de point de montage (S-5) ; dossier contenant un protégé refusé (S-6) | P0 | ✅ |
| E4-13 | Espace libéré honnête : liens physiques, instantanés, corbeille non vidée (S-7) | P0 | ✅ corbeille non vidée annoncée ; à la suppression, seuls les fichiers sans autre nom sont comptés libérés, et btrfs/ZFS préviennent des instantanés |
| E4-14 | Corbeille sur la même partition, `.Trash-<uid>` (S-8) | P0 | ✅ aussi `.Trash/<uid>` partagé (bit collant) ; testé sur `/dev/shm` |
| E4-15 | Détection des fichiers ouverts par un processus (S-9) | P1 | ✅ fichiers ouverts, dossier de travail, programmes « fermer avant » |
| E4-16 | Commandes en liste d'arguments, commandes à copier échappées (S-10, S-11) | P0 | ✅ listes d'arguments sans shell (E3-7) ; tout affichage d'une commande passe par `commande::texte_shell` (testé en la repassant à `sh`) ; une règle dont la commande contient un caractère de contrôle est refusée |
| E4-17 | Identité renforcée (S-4) : enregistrer aussi la date de naissance des fichiers et dossiers (`statx`, champ `btime`) et la comparer avant d'agir, car un numéro d'inode libéré peut être redonné à un nouveau fichier. À explorer : systèmes qui ne la fournissent pas (anciens noyaux, certains FUSE/NFS) → repli sur l'identité actuelle | P2 | 💡 à explorer |
| E4-6 | Raccourci « libérer l'espace maintenant » : vider de la corbeille ce que l'exécution vient d'y mettre (D-12) | P1 | ✅ depuis le compte rendu (`l`), confirmation séparée, identité revérifiée, journal |
| E4-7 | Vue corbeille : taille, restauration, vidage | P1 | ✅ corbeille (`c`, depuis tous les onglets, D-63) : corbeille personnelle et celles des disques locaux et amovibles ; restaurer sans jamais écraser, supprimer un élément, tout vider (confirmations) ; tailles mesurées à l'ouverture |
| E4-8 | Mode simulation (affiche ce qui serait fait) | P1 | ✅ D-43 : `s` ou `[Simuler]` dans le panier ; mêmes vérifications que l'exécution, corbeille cherchée sans rien créer ; rien déplacé ni noté ; scénario « simulation » de `scripts/essai-terminal.sh` |

## E5 · Environnement de développement

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E5-1 | Détection des projets (dépôts git) | P0 | ✅ D-15 : tous les projets de l'index (`.git` ou repère noté au scan, schéma v3), le plus haut en cas d'imbrication ; `dev/projets.rs` |
| E5-2 | Fiche projet : dernier commit, état git, dossiers régénérables et leur taille | P0 | ✅ sous-onglet Projets (onglet 5) : activité, état git analysé en arrière-plan (lecture seule), dossiers régénérables reconnus selon le projet (node_modules, .next…, target, venv, build Gradle/Dart, vendor Composer, CACHEDIR.TAG) |
| E5-3 | Inventaire Node : versions nvm, paquets globaux npm/yarn | P0 | ✅ nvm, fnm, volta, n, nodenv (+ asdf, mise, proto) ; version par défaut ; paquets globaux de chaque version ; `dev/outils.rs` |
| E5-4 | Inventaire Android : platforms, build-tools, system-images, NDK, AVD | P0 | ✅ noms et commandes `sdkmanager`, racines `$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, `~/Android/Sdk`, `/opt/android-sdk`… ; AVD (`avdmanager`) |
| E5-5 | Inventaire Gradle : distributions wrapper, caches | P0 | ✅ distributions du wrapper, caches par version (+ Gradle de SDKMAN) |
| E5-6 | Inventaire Python : versions, pipx, venvs disséminés | P0 | ✅ pyenv, uv, conda, pipx, poetry, pipenv ; venv isolés (`pyvenv.cfg` hors projet, hors gestionnaire, hors cache) |
| E5-7 | Inventaire Java (JDK) et autres gestionnaires (cargo, go, composer…) | P1 | ✅ SDKMAN (Java, Gradle, Maven, Kotlin…), `~/.jdks`, JDK système (lecture seule), rustup, Go (`~/sdk`, goenv, gvm), Ruby (rbenv, rvm, ruby-install), Flutter (fvm), .NET, asdf, mise, proto |
| E5-8 | Extraction des besoins par projet : Node, Gradle, compileSdk/buildTools/NDK, Python, images Docker | P0 | ✅ `.nvmrc`, `.node-version`, `package.json` (engines, volta), `.python-version`, `pyproject.toml`, `rust-toolchain(.toml)`, `gradle-wrapper.properties`, `build.gradle(.kts)` du projet et de ses modules (compileSdk, buildToolsVersion, ndkVersion, toolchain Java), `pom.xml`, `.tool-versions`, `.sdkmanrc` ; `dev/besoins.rs`. Images Docker : avec l'onglet Docker (E6) |
| E5-9 | Vue croisée « outil/version → projets utilisateurs » | P0 | ✅ colonne Projets des outils installés, fiche « utilisée par » (avec la demande et le fichier) ; fiche projet « outils demandés » → version installée ou ⚠ pas installé |
| E5-10 | Vue « installé mais utilisé par aucun projet » | P0 | ✅ sous-onglet Inutilisés (règles prudentes D-32) ; images système Android jugées par leurs émulateurs ; `x` lance la commande officielle si son programme est dans le PATH, sinon Espace : panier puis corbeille ; `dev/inutilises.rs` |
| E5-11 | Projets inactifs : proposer de supprimer `node_modules`, `venv`, `build`… | P0 | ✅ dossiers régénérables au panier (un ou tous ceux d'un projet), jamais si le travail git n'est pas poussé ni si le dossier est suivi par git ; projets inactifs (6 mois sans activité) mis en avant, tri `s` « inactifs d'abord » |
| E5-12 | Commande de réinstallation affichée pour chaque élément supprimé | P1 | ✅ D-42 : commande exacte selon le projet (verrou Node, outil Python, Gradle, Flutter/Dart, Composer, Cargo), attachée à l'entrée au panier depuis n'importe quel onglet ; réinstallation des versions d'outils ; fiche Dev, compte rendu, « Espace libéré », bilan, Journal ; `C` la copie ; scénario « recréer » de `scripts/essai-terminal.sh` ; reste les paquets des Applis |

## E6 · Docker

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E6-1 | Inventaire images, conteneurs, volumes, build cache avec tailles | P0 | ✅ onglet Docker, une seule commande `system df -v` (docker, sinon podman), lue dans un autre fil ; jamais les fichiers (règle protégée `/var/lib/docker`…) ; `docker/mod.rs` |
| E6-2 | Règle « garder le dernier tag par dépôt » (tri par date, configurable) | P0 | ✅ 1 tag gardé par défaut ; `g` (sous-onglet Images) : 1, 2, 3 ou 5, statuts recalculés aussitôt, une image devenue gardée sort de la sélection ; réglage pour la session (persistance : E9-9) |
| E6-3 | Images utilisées par aucun conteneur ni aucun projet (lien avec E5-8) | P1 | ✅ images utilisées par un conteneur (même arrêté) ou citées par un projet (`FROM` des Dockerfile, `image:` des fichiers compose) gardées, avec la raison |
| E6-4 | Conteneurs arrêtés, volumes orphelins (🟠) | P1 | ✅ « ▲ à vérifier », jamais cochés d'office ; `container rm` / `volume rm` sans `--force` ; seconde confirmation nommant chaque volume avec sa taille |
| E6-5 | Nettoyage du build cache avec rétention | P0 | ✅ `builder prune --all --filter until=…h`, rétention 1, 7 (défaut), 30, 90 jours, estimation affichée ; Docker seulement (BuildKit) |

## E7 · Doublons

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E7-1 | Recherche : taille → hash partiel → hash complet | P1 | ✅ `doublons.rs` : xxh3-128, fichiers de l'index (≥ 1 Mo), fichiers modifiés depuis le scan écartés ; seules les données de l'utilisateur sont examinées (pas le système, toutes distributions ; pas les dossiers cachés : applications, outils, corbeilles, instantanés ; pas les données snap par révision, les zones décrites par une règle, les dépôts git, les outils installés) |
| E7-2 | Prise en compte des liens physiques | P1 | ✅ un seul nom par identité (périphérique, inode) |
| E7-3 | Suggestion de l'exemplaire à garder | P1 | ✅ protégé, dossier de référence (XDG `user-dirs.dirs` compris), hors dossiers de passage, chemin court, plus ancien ; la raison est donnée |
| E7-4 | Dossiers entièrement dupliqués | P2 | ✅ `doublons/dossiers.rs` : signature de l'index (fichiers, sous-dossiers, taille cumulés, ≥ 10 Mo), puis arborescence et contenu vérifiés (petits fichiers compris) ; mêmes exclusions, jamais un dossier *dans* un projet ; gain recalculé sans les liens physiques ; dossier entier au panier, recomparé octet par octet avant la corbeille ; ses fichiers ne sont pas proposés à part |
| E7-9 | Dossiers presque identiques (ex. ancien et nouveau site) : part du contenu commune, liste des fichiers propres à chacun ; décision manuelle, sans garantie automatique | P2 | ✅ `doublons/presque.rs` : paires trouvées par vote des gros fichiers de même nom et même taille (racines à des profondeurs différentes, descente vers les sous-dossiers de même nom), **60 % de contenu commun de chaque côté** ; fichiers classés identique / déplacé / modifié / propre ; section « Dossiers presque identiques » de l'onglet Doublons (maquette 8b), fiche et liste complète des pertes (`d`) ; un seul des deux dossiers au panier ; confirmation annonçant la perte ; avant la corbeille, revérification complète (dossiers inchangés, aucun fichier nouveau, fichiers conservés identiques octet par octet dans l'autre version) |
| E7-5 | Images similaires (non identiques) | P2 | ✅ D-44 : moteur (`src/doublons/images.rs`, `empreintes.rs`, `tests/images.rs`) ; section « Images similaires » de l'onglet Doublons, touche `i` (`tests/onglet_doublons.rs`) ; scénario « images » de `scripts/essai-terminal.sh` (`examples/images_factices.rs`) |
| E7-10 | Petits fichiers en double (16 Ko à 1 Mo, hors de l'index), AUDIT D-2 | P2 | ✅ D-65 : touche `f`, fenêtre qui prévient de la durée, relecture du dossier personnel en arrière-plan (annulable), mêmes exclusions et même vérification avant la corbeille ; section à part, résultats pour la session |
| E7-6 | Onglet Doublons (maquette 8) : groupes et gain possible, copies ajoutées au panier ; le panier refuse de retirer tous les exemplaires d'un groupe | P1 | ✅ recherche en arrière-plan lancée par bouton (annulable, Échap), groupes dépliables triés par gain, ★ exemplaire gardé (Entrée ou double-clic sur une copie pour le changer, le panier suit), Espace sur un groupe = toutes ses copies ; **[Tout au panier] (`A`)** : les copies de tous les groupes (★ gardés), puis « Libérer » dans le panier ; fiche avec la raison du choix et **la liste complète des copies à supprimer** (chemins entiers, état au panier ; dates avec `d`) ; dans la liste, chemins coupés au milieu |
| E7-8 | Ouvrir une copie (application par défaut, `xdg-open` / `gio open`) ou son dossier pour la vérifier avant de la supprimer ; voir aussi E2-6 | P2 | ✅ `o` sur un groupe : **toutes ses copies s'ouvrent** (★ en premier, 8 au plus) pour les comparer ; `o` sur une copie : celle-là ; `O` : son dossier ; jamais d'exécution (S-16) |
| E7-7 | Juste avant la mise à la corbeille d'une copie, l'exemplaire gardé existe toujours et son contenu est encore identique (comparaison octet par octet), sinon la copie est laissée en place (S-14) | P1 | ✅ dans `corbeille::mettre` ; le panier refuse aussi tout ajout qui emporterait l'exemplaire gardé |

## E8 · Snapshot & Migration

Objectif : transporter son environnement de travail d'un PC à l'autre avec une copie de fichier ou un script. Les données lourdes (multimédia) sont hors sujet. Besoin dans [SCOPE.md](SCOPE.md), module 8 ; conception dans [SNAPSHOT.md](SNAPSHOT.md) (D-16, D-17, D-102). Branches, dans l'ordre : `docs/snapshot-decisions`, `feat/snapshot-inventaire` (E8-3), `feat/snapshot-configs` (E8-2 sans `/etc` ni secrets), `feat/snapshot-archive` (E8-4, fait le 2026-12-14), `feat/snapshot-secrets` (fait le 2026-12-14), `feat/restauration-plan` (E8-5, E8-6, fait le 2026-12-14), `feat/restauration-execution` (E8-7, fait le 2026-12-15), `feat/snapshot-etc` (`/etc` modifié, fait le 2026-12-15). **M5 terminé.**

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E8-1 | Choisir stockage et chiffrement des secrets | P2 | ✅ D-16 : archive `.tar.gz` locale, secrets exclus par défaut, `age` avec `--secrets` |
| E8-2 | Inventaire « à sauvegarder » : dotfiles, `~/.config` utile, SSH/GPG, systemd/crontab perso, `/etc` modifié | P2 | ✅ `feat/snapshot-configs` (2026-12-14, D-102) : règles de sauvegarde (`src/snapshot/integrees/sauvegarde.toml`, ~25 règles, et celles de l'utilisateur), `src/snapshot/configs.rs`, parties « Fichiers de configuration », « Secrets » et « À décider » de `jdd snapshot --list`, dconf et crontab en texte, `tests/snapshot_configs.rs`, essai réel sur 9 distributions ; puis `feat/snapshot-etc` (2026-12-15) : `src/snapshot/etc.rs` (fichiers de `/etc` livrés par un paquet et modifiés, d'après l'empreinte d'origine de dpkg, pacman, apk, portage ou rpm ; ajoutés sous un endroit suivi ; autres comptés), règles `/etc` fournies (garder, secret, jamais), `configs/etc/` dans l'archive, étape de restauration qui les dépose dans `~/etc-de-<machine>/` (jamais dans `/etc`), `JDD_RACINE_SYSTEME`, `tests/snapshot_etc.rs`, scénario `snapshot_etc`, `scripts/essai-distros.sh` |
| E8-3 | Inventaire « à lister » : dépôts git (URL/branche), apt manuel, snap, flatpak, nvm + npm globaux, pipx, extensions VS Code, SDK Android, images Docker | P2 | ✅ D-102 : `jdd snapshot --list`, `src/snapshot/` (manifeste TOML, paquets à la main, dnf/zypper pour rpm, dépôts git par parcours parallèle et sans identifiants, outils de l'index, cargo, extensions, images d'un registre), `tests/snapshot_inventaire.rs` ; `fix/snapshot-portabilite` (D-103) : montages d'après la table (btrfs), zones de logiciels sautées, VS Code en flatpak, essai réel sur 7 distributions (`scripts/essai-distros.sh`) |
| E8-4 | Création du snapshot (archive des configs + manifeste) | P2 | ✅ `feat/snapshot-archive` (2026-12-14) : `jdd snapshot [--output]`, `src/snapshot/archive.rs` (`tar` + `flate2`), archive en 600, jamais de remplacement (`-2`, `-3`…), `LISEZMOI.txt`/`README.txt`, `configs/home/`, `configs/texte/`, `manifeste.toml` avec la liste des fichiers (droits, empreinte xxh3), `tests/snapshot_archive.rs`, essai réel sur 9 distributions (`tar` GNU et BusyBox) ; `feat/snapshot-secrets` (2026-12-14, D-16) : `jdd snapshot --secrets`, `src/snapshot/secrets.rs` (crate `age`), `src/snapshot/phrase.rs` (saisie sans écho), `secrets.age` avec `manifeste-secrets.toml`, scénario `snapshot_secrets`, `scripts/essai-age.sh` (outil `age` officiel) |
| E8-5 | Détection du nouveau système (distribution, version, architecture) | P2 | ✅ `feat/restauration-plan` (2026-12-14, D-17) : `src/restauration/machine.rs` (`Famille` par `ID` puis `ID_LIKE`, système atomique par `/run/ostree-booted`, paquets déjà installés par les lecteurs de l'onglet Applis, `applis::paquets::lire_tous`, programmes présents) |
| E8-6 | Génération du script de restauration adapté | P2 | ✅ `feat/restauration-plan` (2026-12-14, D-17) : `jdd restore <archive>` (plan, rien n'est lancé) et `--script <fichier>` (`sh` POSIX, jamais de remplacement, 700), `src/restauration/` (`construire`, `script::PRELUDE`, `afficher`), manifeste traité comme non sûr (`nom_sur`, `chemin_du_home`, archive vérifiée : `..`, chemin absolu, élément sous un lien), empreinte SHA-256 vérifiée par le script, `tests/restauration.rs` (sh, dash, bash, BusyBox), scénario `restauration_plan`, `scripts/essai-restauration.sh` (quatre paires de distributions) |
| E8-7 | Exécution manuelle étape par étape ou automatique | P2 | ✅ `feat/restauration-execution` (2026-12-15, D-17) : `jdd restore <archive>` exécute étape par étape (« t » pour tout le reste, pas de mode sans question), `--plan` montre seulement ; `src/restauration/execution.rs` (`executer`, `Pose` par la corbeille de jdd et le journal, `ouvrir_archive`, `Reprise` sous l'empreinte SHA-256 dans les données de jdd), secrets déchiffrés par jdd (`phrase::demander_pour_ouvrir`), ligne « snapshot » au Journal ; `tests/restauration_execution.rs`, scénario `restauration_execution`, `PAR=jdd scripts/essai-restauration.sh` |

## E10 · Applications

Reconnaître les logiciels et jeux installés, et la bonne méthode pour les enlever (D-25, SCOPE module 9). Après les règles (E3), avec le même mécanisme.

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E10-1 | Gestionnaires de paquets : quel paquet possède ce fichier (dpkg, rpm, pacman, apk), snaps, flatpaks, Nix ; selon ce qui est présent sur la machine | P1 | ✅ inventaire (onglet 9, sous-onglet Paquets, D-34) ; quel paquet possède un fichier : fiche de l'Explorateur et refus au panier (S-13, D-36), aussi pour portage, xbps, Slackware et eopkg ; inventaire des paquets de portage (Gentoo), xbps (Void) et des paquets ajoutés à l'image sur un système atomique (rpm-ostree) le 2026-12-14 (`feat/paquets-gentoo-void-ostree`, D-103) ; Slackware et eopkg toujours sans inventaire |
| E10-2 | Jeux : Steam (manifestes), Lutris, Heroic, Bottles, préfixes Wine, itch, Minecraft | P1 | ✅ lecture (Steam : toutes les bibliothèques, dernière partie ; versions flatpak et snap des lanceurs) ; restes des jeux Steam désinstallés (`compatdata`, `shadercache` sans manifeste ; raccourcis hors Steam et bibliothèques débranchées exclus), au panier (D-35) |
| E10-3 | Applications installées à la main : exécutable ELF `+x` + ressources, lanceurs `.desktop`, AppImage | P1 | ✅ `/opt`, `~/Applications`, `~/.local/opt`, `~/opt` (dossier contenant un programme), AppImage (nom ou signature), programmes visés par un lanceur sans paquet ; jamais ce qu'un paquet possède |
| E10-4 | Traces liées à une appli : lanceur, `~/.config/<appli>`, `~/.cache/<appli>`, proposées avec elle | P1 | ✅ trouvées et affichées (nom réduit ou nom + version, dossiers d'éditeur, données snap et flatpak) ; proposées avec elle : `→` déplie l'appli sur ses traces, chacune avec sa case du panier (D-35) |
| E10-5 | Méthode de suppression affichée : désinstaller (commande officielle ou lanceur) ou corbeille ; raison de l'identification | P1 | ✅ `x` : commande officielle (fenêtre de confirmation, `sudo` dans le terminal), puis le paquet reste affiché « désinstallé » avec ses traces non cochées ; Steam par `steam://uninstall/<id>` ; autres lanceurs : indication ; à la main : `Espace` met le dossier, son lanceur du menu et les caches ● au panier, configuration et données ▲ à cocher une à une (D-35) |

## E9 · Confort

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E9-1 | Thème sombre / clair | P1 | ✅ D-52 : automatique (fond du terminal, OSC 11), sombre, clair, sans couleur (`NO_COLOR`), réglage `affichage.theme` |
| E9-2 | Scans planifiés et alerte « disque presque plein » | P2 | ✅ D-100, D-101 : `jdd check` (espace libre, notification, sans répétition), `jdd schedule` (minuteries systemd de l'utilisateur, ou lignes crontab), `jdd scan --scheduled` ; seuil dans les Réglages ; alerte au lancement de l'interface ; `tests/planification.rs`, scénario `alerte` |
| E9-3 | Export des rapports (CSV / Markdown) | P2 | ⏸ mis de côté le 2026-12-13 : aucun besoin constaté (Journal et Évolution gardent déjà la trace) ; à reprendre si le besoin apparaît à l'usage |
| E9-4 | Défilement horizontal quand le contenu dépasse la largeur (noms et chemins tronqués, fiche, tableaux) : Maj+molette, Maj+←/→, indicateur « ◂ ▸ » ; option à activer ou non, pour s'adapter aux petits écrans | P1 | ✅ `Maj+←/→`, Maj+molette, molette horizontale, `Maj+Début` ; toutes les lignes d'un bloc, colonnes de taille et de risque fixes ; repères `◂ ▸` cliquables en tête de la barre ; remise à zéro en changeant de vue ; chemins coupés au milieu (`~/.cache/…/fichier`) ; réglage pour l'activer ou non : fenêtre Réglages (E9-9) |
| E9-5 | Personnalisation de l'affichage : densité (compacte / aérée), largeur de la fiche, colonnes affichées, couleurs, symboles Unicode ou ASCII. La police et sa taille appartiennent au terminal (l'outil ne peut pas les changer) : l'aide indiquera comment zoomer (Ctrl + / Ctrl −) | P3 | ✅ clos le 2026-12-16 (D-104) : déjà couvert. Densité : modes épuré et détaillé ; largeur de la fiche et colonnes : automatiques selon la largeur (D-39, D-62) ; couleurs : thème (D-52) ; police, taille et zoom : affaire du terminal, rien dans l'aide. Symboles ASCII ⏸ mis de côté : aucun besoin constaté (console texte lisible, L4-6 ; langue non UTF-8 déjà signalée, D-83) |
| E9-6 | Profils de personnalisation enregistrés (ex. « portable », « grand écran ») et bascule rapide (touche ou `jdd --profil grand-ecran`) ; choix automatique possible selon la taille du terminal | P3 | ✅ clos le 2026-12-16 (D-104) : sans objet, la mise en page s'adapte d'elle-même à la taille du terminal (D-39, D-61, D-62), essayée à 80×24, 120×32 et 200×50 |
| E9-7 | Langue de l'interface : **français et anglais** uniquement. Textes regroupés dans un catalogue, choix par réglage ou selon `LANG` ; les fiches des règles TOML ont aussi leur version anglaise | P2 | ✅ fait (D-97) : socle fait (`feat/langue-socle` : `src/textes/`, réglage « langue », `format` et ligne de commande dans les deux langues) ; cadre fait (`feat/anglais-cadre` : barres, onglets, accueil, fenêtres, aide, Réglages, préférences, erreurs, messages généraux, `jdd scan`) ; explorateur fait (`feat/anglais-explorateur` : Explorateur, Gros fichiers, Treemap, Répartition, ouverture `o`/`O`) ; Caches et Dev faits (`feat/anglais-caches-dev` : onglets, fiches, messages, raisons de refus du panier, état git) ; Docker et Applis faits (`feat/anglais-docker-applis` : onglets, fiches, confirmation et compte rendu du nettoyage Docker, raisons et méthodes des applis, relues au changement de langue) ; Journal fait (`feat/anglais-journal` : Actions, Évolution, fenêtres de la commande officielle) ; Doublons fait (`feat/anglais-doublons` : accueil, recherches, liste, fiches, petits fichiers, images similaires, vérifications avant la corbeille) ; panier et corbeille faits (`feat/anglais-panier` : fenêtre du panier, simulation, confirmation, compte rendu, libération, vue Corbeille, restauration, raisons d'un blocage) ; règles faites (`feat/anglais-regles` : sous-table `[regle.en]` dans chaque règle fournie, famille et méthode traduites à l'affichage, erreurs de chargement des règles et des chemins) ; audit en anglais fait (`fix/audit-anglais` : textes restés en français, erreurs techniques, guillemets droits, accueil des Doublons à 80×24) ; `README.en.md` fait (`docs/readme-anglais`) |
| E9-9 | Fichier de préférences (`$XDG_CONFIG_HOME/j-disk-doctor/`) : retenir d’une session à l’autre les réglages (tags Docker gardés, rétention du build cache, défilement, tris et filtres) | P2 | ✅ D-37 : `preferences.toml` (TOML, XDG), enregistré à chaque changement, écriture sûre ; fichier abîmé jamais réécrit ; valeur hors bornes → défaut + message ; fenêtre Réglages (`,`) |
| E9-10 | Ergonomie selon la taille du terminal (petit portable, grand écran) | P1 | ✅ D-39 : colonnes secondaires effacées à 80 colonnes, nom borné et fiche élargie sur grand écran, onglets abrégés, barre du bas qui garde `?`, `q` et le message ; essais à 80×24, 120×32, 200×50 |
| E9-11 | Molette dans les fenêtres superposées (panier, corbeille, Réglages, comptes rendus, confirmations) | P1 | ✅ D-40 : la molette déplace la ligne choisie ou fait défiler le texte ; texte long des fenêtres défilable au clavier, avec indication de ce qui reste ; scénario « molette » de `scripts/essai-terminal.sh` (80×24, 120×32, 200×50) |
| E9-12 | Molette dans toutes les listes des onglets | P1 | ✅ trouvé en vérifiant toutes les vues (2026-12-09) : la molette ne faisait rien dans les listes Dev, Docker et Applis ni dans la Treemap, ni au-dessus de la colonne des cases à cocher ; elle déplace maintenant la sélection partout (Treemap : bloc suivant ou précédent) ; tests par onglet et scénario « molette des listes » de `scripts/essai-terminal.sh` (80×24, 120×32, 200×50) |
| E9-8 | Version macOS : voir D-30 et D-105 (couche `plateforme`, corbeille macOS, clones APFS, règles `~/Library`) | P3 | 🔄 plan validé le 2026-12-16 (D-105) : d'abord **sans Mac**, 9 branches dans cet ordre : `fix/copies-partagees` (✅ D-106 : Linux btrfs/XFS ; APFS déplacé dans `feat/macos-socle`), `ci/cible-macos` (✅ D-107 : compilation par `zig`, tâche `macos`, corbeille refusée sur Mac), `refactor/plateforme` (✅ D-108 : coutures, refus francs sur macOS, carte et `tests/coutures.rs`), `feat/macos-socle` (✅ D-109 : volumes, scan de `/`, `open`, `pbcopy`, `osascript`, launchd, clones APFS ; `docs/ESSAI-MACOS.md`), `feat/macos-corbeille` (✅ D-110 : `~/.Trash` et `.Trashes/<uid>`, restauration par jdd, `lsof`/`ps`, seulement avec `JDD_ESSAI_MACOS=1`), `feat/macos-regles` (✅ D-111 : `chemins_macos` dans les règles communes, `integrees/macos.toml` chargé seulement sur macOS), `feat/macos-applis` (✅ D-112 : `.app` par leur `Info.plist`, Homebrew aussi sous Linux, `x` montre dans le Finder), `feat/macos-restes` (✅ D-113 : traces et restes dans `~/Library` par identifiant de bundle ou nom, `src/applis/bibliotheque.rs`), `ci/binaires-macos` (avec `docs/ESSAI-MACOS.md` complétée) ; ensuite, plan d'action pour un contributeur avec un Mac (essai réel, branches d'adaptation) |

## E11 · Fin de projet

| ID | Tâche | Prio | Statut |
|---|---|---|---|
| E11-1 | **Test de parcours utilisateur** de bout en bout, « casquette de testeur » : premier lancement, scan, chaque onglet, panier, corbeille, restauration, petits et grands écrans, souris et clavier | P1 | ✅ parcours fait le 2026-12-09 (`docs/AUDIT.md`, `scripts/dossier-factice.sh`) ; A-, C-, D-4, D-1 et D-2 corrigés ; D-3 décidé (seuil gardé, annoncé) : parcours terminé |
| E11-2 | **Audit** : ce qui aurait échappé pendant la conception (sécurité, cas limites, systèmes de fichiers, distributions, terminaux, messages d'erreur, performance sur gros disques ; test instable de `tests/commandes.rs` sur le presse-papiers) | P1 | ✅ fait : huit lots (suppressions, plantages, messages, cycle de vie, portabilité, performance, tests, dépendances), constats et corrections dans `docs/AUDIT.md` § E11-2 ; L4-3 et L7-7 faits en E11-3 |
| E11-3 | **Publication** : **d'abord réécrire l'historique git** (`git filter-repo`) pour en retirer les anciens chemins et noms de dossiers réels de la machine de développement (laissés tant que le dépôt est privé, décision du 2026-12-08 ; **décidé le 2026-12-11 : à la toute fin, historique corrigé poussé sur un nouveau dépôt**, le dépôt reste privé d'ici là ; analyse dans `docs/AUDIT.md` § Réécriture de l'historique) ; où et comment distribuer (GitHub Releases, binaire statique musl, paquets .deb/.rpm, AUR, Flatpak ?), licence, signature des binaires | P1 | 🟡 décidé le 2026-12-11 : licence MIT OU Apache-2.0 (D-93), binaires glibc 2.28 + musl pour x86_64 et aarch64 (D-94), GitHub Releases avec sommes (D-95 ; attestations abandonnées avec Actions, D-98) ; **historique réécrit et projet renommé J Disk Doctor** (D-96), nouveau dépôt `j-disk-doctor` ; licence faite (`docs/licence`, D-93) ; binaires compilés et essayés (`ci/binaires`, D-94) ; publication par étiquette en Release brouillon (`ci/publication`, `CHANGELOG.md`) ; `install.sh` fait (`feat/install-sh`), en anglais aussi (`feat/install-anglais`) ; reste : dépôt à rendre public, puis v0.1.0 |
| E11-4 | **Installation et mise à jour** pour une large gamme de distributions : commande de téléchargement et d'installation, commande de mise à jour (`jdd --mise-a-jour` ou gestionnaire de paquets), désinstallation propre | P1 | ✅ fait le 2026-12-11 (D-95) : `install.sh` (installation sans sudo, `--mise-a-jour`, `--desinstaller`, `--systeme`), joint à chaque Release ; essayé sur debian, alma 8, ubuntu, alpine, busybox (`scripts/essai-install.sh`) ; première vraie installation depuis GitHub à vérifier quand le dépôt sera public |
| E11-5 | **Relecture « portabilité » des fonctions déjà faites** (D-103) : chaque module repassé avec la liste de `CONTRIBUTING.md` § Portabilité (distributions, systèmes de fichiers, environnement), essais sur de vrais systèmes en conteneurs quand c'est possible ; constats dans `docs/AUDIT.md`, corrigés branche par branche après discussion | P1 | ⬜ à planifier avec l'utilisateur |
